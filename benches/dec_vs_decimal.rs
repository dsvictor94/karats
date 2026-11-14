//! Release timings: `rust_decimal` mul/div versus the same operation on `Dec`.
//!
//! ```text
//! cargo bench --bench dec_vs_decimal --features decimal
//! ```
//!
//! Both sides see the same inputs. Karats uses `Round::HalfEven`, which is
//! `rust_decimal`'s tie rule. `checked_*` on `Decimal` returns `None` only on
//! overflow; the call is unwrapped so a failure shows up as a panic instead of
//! a skipped iteration.

use std::hint::black_box;
use std::time::Instant;

use karats::{Dec, Money, Round, Usd};
use rust_decimal::Decimal;

const SAMPLES: u32 = 20;
const ITERS: u32 = 2_000;

fn per_op_ns(mut body: impl FnMut()) -> u128 {
    for _ in 0..3 {
        body();
    }
    let mut total = 0u128;
    for _ in 0..SAMPLES {
        let start = Instant::now();
        body();
        total += start.elapsed().as_nanos();
    }
    total / u128::from(SAMPLES) / u128::from(ITERS)
}

fn compare(name: &str, mut karat: impl FnMut(), mut raw: impl FnMut()) {
    let karat_ns = per_op_ns(&mut karat);
    let raw_ns = per_op_ns(&mut raw);
    let ratio_x100 = karat_ns
        .saturating_mul(100)
        .checked_div(raw_ns)
        .unwrap_or(0);
    println!(
        "{name:<42} karat {karat_ns:>7} ns   decimal {raw_ns:>7} ns   karat/decimal {ratio_x100:>4}%"
    );
}

fn main() {
    println!("Dec versus rust_decimal (release, HalfEven, {SAMPLES} x {ITERS}, black_box)");

    let a = Decimal::new(125, 2); // 1.25
    let b = Decimal::new(15, 1); // 1.5
    let money = Money::<Usd, Dec>::from_decimal(a);
    compare(
        "mul exact 1.25 * 1.5",
        || {
            for _ in 0..ITERS {
                black_box(
                    black_box(money)
                        .checked_mul(black_box(b), Round::HalfEven)
                        .unwrap(),
                );
            }
        },
        || {
            for _ in 0..ITERS {
                black_box(black_box(a).checked_mul(black_box(b)).unwrap());
            }
        },
    );

    let price = Decimal::new(19_99, 2);
    let three = Decimal::new(3, 0);
    let priced = Money::<Usd, Dec>::from_decimal(price);
    compare(
        "mul exact 19.99 * 3",
        || {
            for _ in 0..ITERS {
                black_box(
                    black_box(priced)
                        .checked_mul(black_box(three), Round::HalfEven)
                        .unwrap(),
                );
            }
        },
        || {
            for _ in 0..ITERS {
                black_box(black_box(price).checked_mul(black_box(three)).unwrap());
            }
        },
    );

    let wide = Decimal::new(15, 28);
    let tenth = Decimal::new(1, 1);
    let widened = Money::<Usd, Dec>::from_decimal(wide);
    compare(
        "mul round 15e-28 * 0.1",
        || {
            for _ in 0..ITERS {
                black_box(
                    black_box(widened)
                        .checked_mul(black_box(tenth), Round::HalfEven)
                        .unwrap(),
                );
            }
        },
        || {
            for _ in 0..ITERS {
                black_box(black_box(wide).checked_mul(black_box(tenth)).unwrap());
            }
        },
    );

    let max = (1i128 << 96) - 1;
    let big = Decimal::try_from_i128_with_scale(max, 1).unwrap();
    let triple = Decimal::new(3, 0);
    let big_money = Money::<Usd, Dec>::from_decimal(big);
    compare(
        "mul shrink 96-bit * 3",
        || {
            for _ in 0..ITERS {
                black_box(
                    black_box(big_money)
                        .checked_mul(black_box(triple), Round::HalfEven)
                        .unwrap(),
                );
            }
        },
        || {
            for _ in 0..ITERS {
                black_box(black_box(big).checked_mul(black_box(triple)).unwrap());
            }
        },
    );

    let ten = Decimal::new(1000, 2); // 10.00
    let four = Decimal::new(40, 1); // 4.0
    let ten_money = Money::<Usd, Dec>::from_decimal(ten);
    compare(
        "div exact 10.00 / 4.0",
        || {
            for _ in 0..ITERS {
                black_box(
                    black_box(ten_money)
                        .checked_div(black_box(four), Round::HalfEven)
                        .unwrap(),
                );
            }
        },
        || {
            for _ in 0..ITERS {
                black_box(black_box(ten).checked_div(black_box(four)).unwrap());
            }
        },
    );

    let one = Decimal::new(1, 0);
    let eight = Decimal::new(8, 0);
    let one_money = Money::<Usd, Dec>::from_decimal(one);
    compare(
        "div exact 1 / 8",
        || {
            for _ in 0..ITERS {
                black_box(
                    black_box(one_money)
                        .checked_div(black_box(eight), Round::HalfEven)
                        .unwrap(),
                );
            }
        },
        || {
            for _ in 0..ITERS {
                black_box(black_box(one).checked_div(black_box(eight)).unwrap());
            }
        },
    );

    let three_d = Decimal::new(3, 0);
    compare(
        "div round 1 / 3",
        || {
            for _ in 0..ITERS {
                black_box(
                    black_box(one_money)
                        .checked_div(black_box(three_d), Round::HalfEven)
                        .unwrap(),
                );
            }
        },
        || {
            for _ in 0..ITERS {
                black_box(black_box(one).checked_div(black_box(three_d)).unwrap());
            }
        },
    );
}
