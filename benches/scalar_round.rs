//! Reproducible release timings for scalar mul/div and rounding hot paths.
//!
//! ```text
//! cargo bench --bench scalar_round --features decimal
//! ```
//!
//! Three-way comparison on the same machine/inputs (release, rustc 1.85):
//! 1. base — `main` at #6 (`32de4e7`), universal `mul_div_*` engine
//! 2. pr7  — first #7 approach (`37cbda5`), shared U256 mul-div engine
//! 3. now  — specialized per store/scalar pair (this branch)
//!
//! Checkout the `src/` tree from each commit, keep this bench harness, rebuild.

use std::hint::black_box;
use std::time::Instant;

use karats::{Money, RatioParts, Round, Usd};
#[cfg(feature = "decimal")]
use rust_decimal::Decimal;

const SAMPLES: u32 = 50;
const ITERS: u32 = 20_000;

fn time_ns(name: &str, mut body: impl FnMut()) {
    // Warmup
    for _ in 0..3 {
        body();
    }
    let mut total = 0u128;
    let mut min = u128::MAX;
    for _ in 0..SAMPLES {
        let start = Instant::now();
        body();
        let ns = start.elapsed().as_nanos();
        total += ns;
        min = min.min(ns);
    }
    let avg = total / u128::from(SAMPLES);
    let per = avg / u128::from(ITERS);
    println!(
        "{name:<44} avg_batch={avg:>10} ns  min_batch={min:>10} ns  ~per_op={per:>6} ns  (n={SAMPLES}×{ITERS})"
    );
}

fn main() {
    println!("karats scalar/round bench (release, black_box, {SAMPLES} samples × {ITERS} iters)");
    println!("rustc {}", rustc_version());

    let modes = [
        Round::HalfEven,
        Round::HalfUp,
        Round::Down,
        Round::Unnecessary,
    ];

    // Common: integer mul on Minor<i64>
    time_ns("i64_mul_common Minor*3", || {
        let m = Money::<Usd>::from_minor(1_999);
        for _ in 0..ITERS {
            black_box(m.checked_mul(black_box(3i64), Round::Unnecessary).unwrap());
        }
    });

    // Common: tax fraction half-up
    let tax = RatioParts::new(875, 10_000).unwrap();
    time_ns("frac_mul_common 1999*8.75% HalfUp", || {
        let m = Money::<Usd>::from_minor(1_999);
        for _ in 0..ITERS {
            black_box(m.checked_mul(black_box(tax), Round::HalfUp).unwrap());
        }
    });

    // Common: integer div with remainder
    time_ns("i64_div_common 1999/3 HalfEven", || {
        let m = Money::<Usd>::from_minor(1_999);
        for _ in 0..ITERS {
            black_box(m.checked_div(black_box(3i64), Round::HalfEven).unwrap());
        }
    });

    // Worst-ish: i64 product needs >128-bit intermediate then fits
    // |MIN| * ((2^65+1)/2^65) — exercises wide mul/div path
    time_ns("i64_mul_wide MIN*(2^65+1)/2^65 Down", || {
        let m = Money::<Usd>::from_minor(i64::MIN);
        let f = RatioParts::new((1i128 << 65) + 1, 1u128 << 65).unwrap();
        for _ in 0..ITERS {
            black_box(m.checked_mul(black_box(f), Round::Down).unwrap());
        }
    });

    // Product overflows i64 then division brings it back (via fraction)
    time_ns("i64_mul_overflow_then_div fits", || {
        let m = Money::<Usd>::from_minor(i64::MAX);
        let f = RatioParts::new(3, 5).unwrap();
        for _ in 0..ITERS {
            black_box(m.checked_mul(black_box(f), Round::Down).unwrap());
        }
    });

    // i128 near limits
    time_ns("i128_div_near_limit MIN/3 HalfUp", || {
        let m = Money::<Usd, karats::Minor<i128>>::from_minor(i128::MIN);
        for _ in 0..ITERS {
            black_box(m.checked_div(black_box(3i64), Round::HalfUp).unwrap());
        }
    });

    time_ns("i128_frac_mul MAX*3/5 Down", || {
        let m = Money::<Usd, karats::Minor<i128>>::from_minor(i128::MAX);
        let f = RatioParts::new(3, 5).unwrap();
        for _ in 0..ITERS {
            black_box(m.checked_mul(black_box(f), Round::Down).unwrap());
        }
    });

    // Ratio exact mul (round ignored)
    time_ns("ratio_frac_mul exact", || {
        let m = Money::<Usd, karats::Ratio<i128>>::from_ratio(10, 3).unwrap();
        let f = RatioParts::new(2, 7).unwrap();
        for _ in 0..ITERS {
            black_box(m.checked_mul(black_box(f), Round::Unnecessary).unwrap());
        }
    });

    // Rounding mode micro across table-like inputs
    for round in modes {
        let label = format!("round_div_modes 5/2 {round:?}");
        time_ns(&label, || {
            let m = Money::<Usd>::from_minor(5);
            for _ in 0..ITERS {
                let _ = black_box(m.checked_div(black_box(2i64), round));
            }
        });
    }

    #[cfg(feature = "decimal")]
    {
        let d = Decimal::new(875, 4); // 0.0875
        time_ns("decimal_mul_common 1999*0.0875 HalfUp", || {
            let m = Money::<Usd>::from_minor(1_999);
            for _ in 0..ITERS {
                black_box(m.checked_mul(black_box(d), Round::HalfUp).unwrap());
            }
        });
        time_ns("decimal_div_common 1999/1.25 HalfEven", || {
            let m = Money::<Usd>::from_minor(1_999);
            let div = Decimal::new(125, 2);
            for _ in 0..ITERS {
                black_box(m.checked_div(black_box(div), Round::HalfEven).unwrap());
            }
        });
        time_ns("dec_store_mul_i64", || {
            let m = Money::<Usd, karats::Dec>::from_decimal(Decimal::new(19_99, 2));
            for _ in 0..ITERS {
                black_box(m.checked_mul(black_box(3i64), Round::Unnecessary).unwrap());
            }
        });
    }
}

fn rustc_version() -> String {
    String::from_utf8(
        std::process::Command::new("rustc")
            .arg("-V")
            .output()
            .map(|o| o.stdout)
            .unwrap_or_default(),
    )
    .unwrap_or_else(|_| "unknown".into())
    .trim()
    .to_string()
}
