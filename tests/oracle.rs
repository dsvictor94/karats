//! Exact-rational oracle for rounding and overflow.
//!
//! Every checked path is compared with one rounding of the true rational. An
//! `Overflow` is accepted only when that rounded integer does not fit.

use std::str::FromStr;

use karats::{Currency, Fixed, Minor, Money, MoneyError, Round, StaticCurrency, Usd};
#[cfg(feature = "rational")]
use karats::{Ratio, RatioParts};
use num_bigint::BigInt;
use num_integer::Integer;
#[cfg(feature = "rational")]
use num_rational::BigRational;
use num_traits::{Signed, ToPrimitive, Zero};
use proptest::prelude::*;

const MODES: [Round; 10] = [
    Round::HalfEven,
    Round::HalfUp,
    Round::HalfDown,
    Round::HalfCeiling,
    Round::HalfFloor,
    Round::Up,
    Round::Down,
    Round::Ceiling,
    Round::Floor,
    Round::Unnecessary,
];

fn mode_index() -> impl Strategy<Value = Round> {
    (0..MODES.len()).prop_map(|i| MODES[i])
}

/// One rounding of `numer/den` (denominator may be negative). `None` means
/// [`Round::Unnecessary`] saw a nonzero remainder.
fn round_rational(numer: BigInt, den: BigInt, round: Round) -> Result<BigInt, MoneyError> {
    if den.is_zero() {
        return Err(MoneyError::DivisionByZero);
    }
    let neg = numer.is_negative() ^ den.is_negative();
    let numer = numer.abs();
    let den = den.abs();
    let (quot, rem) = numer.div_rem(&den);
    if rem.is_zero() {
        return Ok(if neg { -quot } else { quot });
    }
    if round == Round::Unnecessary {
        return Err(MoneyError::Inexact);
    }
    let two_rem = &rem * 2u8;
    let half = two_rem.cmp(&den);
    let odd = !(&quot % 2u8).is_zero();
    let bump = match round {
        Round::Down => false,
        Round::Up => true,
        Round::Ceiling => !neg,
        Round::Floor => neg,
        Round::HalfUp => half != std::cmp::Ordering::Less,
        Round::HalfDown => half == std::cmp::Ordering::Greater,
        Round::HalfEven => {
            half == std::cmp::Ordering::Greater || (half == std::cmp::Ordering::Equal && odd)
        }
        Round::HalfCeiling => {
            if neg {
                half == std::cmp::Ordering::Greater
            } else {
                half != std::cmp::Ordering::Less
            }
        }
        Round::HalfFloor => {
            if neg {
                half != std::cmp::Ordering::Less
            } else {
                half == std::cmp::Ordering::Greater
            }
        }
        Round::Unnecessary => false,
    };
    let mag = if bump { quot + 1 } else { quot };
    Ok(if neg { -mag } else { mag })
}

fn narrow(result: Result<BigInt, MoneyError>, wide: bool) -> Result<i128, MoneyError> {
    match result {
        Err(err) => Err(err),
        Ok(value) if wide => value.to_i128().ok_or(MoneyError::Overflow),
        Ok(value) => value.to_i64().map(i128::from).ok_or(MoneyError::Overflow),
    }
}

fn assert_same(got: Result<i128, MoneyError>, expect: Result<i128, MoneyError>) {
    match (got, expect) {
        (Ok(value), Ok(exact)) => assert_eq!(value, exact, "rounded value"),
        (Err(MoneyError::Overflow), Err(MoneyError::Overflow)) => {}
        (Err(MoneyError::Inexact), Err(MoneyError::Inexact)) => {}
        (Err(MoneyError::DivisionByZero), Err(MoneyError::DivisionByZero)) => {}
        (Err(MoneyError::Overflow), Ok(exact)) => panic!("false overflow, exact {exact}"),
        (got, expect) => panic!("got {got:?}, expect {expect:?}"),
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(80))]

    #[cfg(feature = "rational")]
    #[test]
    fn minor_i64_fraction_mul_rounds_once(
        raw in any::<i64>(),
        num in any::<i16>(),
        den in 1u32..50_000,
        round in mode_index(),
    ) {
        let money = Money::<Usd, Minor<i64>>::from_minor(raw);
        let got = money
            .checked_mul(RatioParts::new(i128::from(num), u128::from(den)).unwrap(), round)
            .map(|value| i128::from(value.minor()));
        let expect = narrow(
            round_rational(
                BigInt::from(raw) * BigInt::from(num),
                BigInt::from(den),
                round,
            ),
            false,
        );
        assert_same(got, expect);
    }

    #[test]
    fn minor_i128_near_limits_divides_without_false_overflow(
        raw in prop_oneof![Just(i128::MIN), Just(i128::MAX), any::<i128>()],
        divisor in prop_oneof![Just(-2i64), Just(2), Just(-3), Just(3), Just(i64::MIN), any::<i64>().prop_filter("nonzero", |v| *v != 0)],
        round in mode_index(),
    ) {
        let money = Money::<Usd, Minor<i128>>::from_minor(raw);
        let got = money
            .checked_div(divisor, round)
            .map(|value| value.minor());
        let expect = narrow(
            round_rational(BigInt::from(raw), BigInt::from(divisor), round),
            true,
        );
        assert_same(got, expect);
    }

    #[test]
    fn rescale_matches_one_rounding(
        value in any::<i64>(),
        pair in prop::sample::select(vec![(0u8, 2u8), (2, 0), (2, 4), (4, 2), (18, 0), (19, 0), (0, 19), (18, 2), (2, 18)]),
        round in mode_index(),
    ) {
        let (from, to) = pair;
        let got = dispatch_rescale(from, to, i128::from(value), round);
        let pow_from = BigInt::from(10).pow(u32::from(from));
        let pow_to = BigInt::from(10).pow(u32::from(to));
        let expect = narrow(
            round_rational(BigInt::from(value) * &pow_to, pow_from, round),
            true,
        );
        assert_same(got, expect);
    }

    #[cfg(feature = "rational")]
    #[test]
    fn minor_i128_fraction_mul_does_not_false_overflow(
        raw in prop_oneof![Just(i128::MIN), Just(i128::MAX), any::<i64>().prop_map(i128::from)],
        num in -24i32..24,
        den in 1u32..48,
        round in mode_index(),
    ) {
        let money = Money::<Usd, Minor<i128>>::from_minor(raw);
        let got = money
            .checked_mul(RatioParts::new(i128::from(num), u128::from(den)).unwrap(), round)
            .map(|value| value.minor());
        let expect = narrow(
            round_rational(
                BigInt::from(raw) * BigInt::from(num),
                BigInt::from(den),
                round,
            ),
            true,
        );
        assert_same(got, expect);
    }

    /// Wide numerator so `|raw| * num` can exceed `u128` while `/ den` still fits.
    #[cfg(feature = "rational")]
    #[test]
    fn minor_i64_wide_fraction_product_then_div_fits(
        raw in prop_oneof![Just(i64::MIN), Just(i64::MAX), Just(-1i64), Just(1), any::<i64>()],
        shift in 60u32..90,
        add in 0u32..7,
        round in mode_index(),
    ) {
        let num = (1i128 << shift) + i128::from(add);
        let den = 1u128 << shift;
        let money = Money::<Usd, Minor<i64>>::from_minor(raw);
        let got = money
            .checked_mul(RatioParts::new(num, den).unwrap(), round)
            .map(|value| i128::from(value.minor()));
        let expect = narrow(
            round_rational(BigInt::from(raw) * BigInt::from(num), BigInt::from(den), round),
            false,
        );
        assert_same(got, expect);
    }

    #[test]
    fn minor_i64_i64_mul_div_matches_oracle(
        raw in prop_oneof![Just(i64::MIN), Just(i64::MAX), any::<i64>()],
        scalar in prop_oneof![Just(i64::MIN), Just(-1i64), Just(0), Just(1), Just(2), any::<i64>()],
        round in mode_index(),
    ) {
        let money = Money::<Usd, Minor<i64>>::from_minor(raw);
        let got_mul = money
            .checked_mul(scalar, round)
            .map(|value| i128::from(value.minor()));
        let expect_mul = narrow(
            round_rational(BigInt::from(raw) * BigInt::from(scalar), BigInt::from(1), round),
            false,
        );
        assert_same(got_mul, expect_mul);

        let got_div = money
            .checked_div(scalar, round)
            .map(|value| i128::from(value.minor()));
        let expect_div = if scalar == 0 {
            Err(MoneyError::DivisionByZero)
        } else {
            narrow(
                round_rational(BigInt::from(raw), BigInt::from(scalar), round),
                false,
            )
        };
        assert_same(got_div, expect_div);
    }

    #[cfg(feature = "rational")]
    #[test]
    fn ratio_fraction_mul_div_stays_exact(
        n in any::<i32>(),
        d in 1u32..10_000,
        num in any::<i16>(),
        den in 1u32..10_000,
    ) {
        let money = Money::<Usd, Ratio<i128>>::from_ratio(i128::from(n), u128::from(d)).unwrap();
        let factor = RatioParts::new(i128::from(num), u128::from(den)).unwrap();
        let exact = BigRational::new(BigInt::from(n), BigInt::from(d))
            * BigRational::new(BigInt::from(num), BigInt::from(den));
        match money.checked_mul(factor, Round::Unnecessary) {
            Ok(got) => {
                let reduced = BigRational::new(
                    BigInt::from(got.parts().numerator()),
                    BigInt::from(got.parts().denominator()),
                );
                prop_assert_eq!(reduced, exact);
            }
            Err(MoneyError::Overflow) => {
                prop_assert!(
                    exact.numer().to_i128().is_none() || exact.denom().to_u128().is_none()
                );
            }
            Err(err) => panic!("unexpected {err:?}"),
        }

        if num != 0 {
            let exact_div = BigRational::new(BigInt::from(n), BigInt::from(d))
                / BigRational::new(BigInt::from(num), BigInt::from(den));
            match money.checked_div(factor, Round::Unnecessary) {
                Ok(got_div) => {
                    let reduced_div = BigRational::new(
                        BigInt::from(got_div.parts().numerator()),
                        BigInt::from(got_div.parts().denominator()),
                    );
                    prop_assert_eq!(reduced_div, exact_div);
                }
                Err(MoneyError::Overflow) => {
                    prop_assert!(
                        exact_div.numer().to_i128().is_none()
                            || exact_div.denom().to_u128().is_none()
                    );
                }
                Err(err) => panic!("unexpected {err:?}"),
            }
        }
    }

    #[test]
    fn fixed_i64_rescale_matches_one_rounding(
        value in any::<i64>(),
        pair in prop::sample::select(vec![(0u8, 2u8), (2, 0), (0, 18), (18, 0), (19, 0), (40, 0), (2, 18), (18, 2)]),
        round in mode_index(),
    ) {
        let (from, to) = pair;
        let got = dispatch_rescale_i64(from, to, value, round);
        let pow_from = BigInt::from(10).pow(u32::from(from));
        let pow_to = BigInt::from(10).pow(u32::from(to));
        let expect = narrow(
            round_rational(BigInt::from(value) * &pow_to, pow_from, round),
            false,
        );
        assert_same(got, expect);
    }

    #[test]
    fn parse_matches_one_rounding(
        neg in any::<bool>(),
        whole in 0i32..20_000,
        frac in 0u32..100_000,
        scale in 0u8..8,
        round in mode_index(),
    ) {
        let frac_digits = if frac == 0 { 0 } else { 5u32 };
        let text = if frac_digits == 0 {
            format!("{}{whole}", if neg { "-" } else { "" })
        } else {
            format!("{}{whole}.{frac:05}", if neg { "-" } else { "" })
        };
        let currency = Currency::new("ZZZ", scale).unwrap();
        let got = currency.parse(&text, round);
        let unscaled = BigInt::from(whole) * BigInt::from(10).pow(frac_digits) + BigInt::from(frac);
        let unscaled = if neg { -unscaled } else { unscaled };
        let expect = narrow(
            round_rational(unscaled * BigInt::from(10).pow(u32::from(scale)), BigInt::from(10).pow(frac_digits), round),
            false,
        );
        assert_same(got.map(i128::from), expect);
    }

    #[cfg(feature = "rational")]
    #[test]
    fn ratio_addition_matches_reduced_rational(
        n1 in any::<i64>(),
        d1 in 1u64..1_000_000,
        n2 in any::<i64>(),
        d2 in 1u64..1_000_000,
    ) {
        let left = Money::<Usd, Ratio<i128>>::from_ratio(i128::from(n1), u128::from(d1)).unwrap();
        let right = Money::<Usd, Ratio<i128>>::from_ratio(i128::from(n2), u128::from(d2)).unwrap();
        let got = left.checked_add(right);
        let exact = BigRational::new(BigInt::from(n1), BigInt::from(d1))
            + BigRational::new(BigInt::from(n2), BigInt::from(d2));
        match got {
            Ok(sum) => {
                let reduced = BigRational::new(
                    BigInt::from(sum.parts().numerator()),
                    BigInt::from(sum.parts().denominator()),
                );
                prop_assert_eq!(reduced, exact);
            }
            Err(MoneyError::Overflow) => {
                prop_assert!(
                    exact.numer().to_i128().is_none() || exact.denom().to_u128().is_none()
                );
            }
            Err(err) => panic!("unexpected {err:?}"),
        }
    }
}

fn dispatch_rescale_i64(from: u8, to: u8, value: i64, round: Round) -> Result<i128, MoneyError> {
    macro_rules! arm {
        ($from:literal, $to:literal) => {
            if from == $from && to == $to {
                let money = Money::<Usd, Fixed<i64, $from>>::from_fixed(value);
                return money
                    .rescale::<$to>(round)
                    .map(|out| i128::from(out.fixed()));
            }
        };
    }
    arm!(0, 0);
    arm!(0, 2);
    arm!(0, 18);
    arm!(2, 0);
    arm!(2, 18);
    arm!(18, 0);
    arm!(18, 2);
    arm!(19, 0);
    arm!(40, 0);
    let _ = (from, to, value, round);
    Ok(i128::from(value))
}

fn dispatch_rescale(from: u8, to: u8, value: i128, round: Round) -> Result<i128, MoneyError> {
    macro_rules! arm {
        ($from:literal, $to:literal) => {
            if from == $from && to == $to {
                let money = Money::<Usd, Fixed<i128, $from>>::from_fixed(value);
                return money.rescale::<$to>(round).map(|out| out.fixed());
            }
        };
    }
    arm!(0, 0);
    arm!(0, 2);
    arm!(0, 4);
    arm!(2, 0);
    arm!(2, 4);
    arm!(2, 18);
    arm!(4, 2);
    arm!(18, 2);
    arm!(18, 0);
    arm!(19, 0);
    arm!(0, 19);
    let _ = (from, to, value, round);
    Ok(value)
}

#[test]
fn regressions_for_false_overflow_and_false_ties() {
    assert_eq!(
        Money::<Usd, Minor<i64>>::from_minor(1)
            .checked_mul(i64::MIN, Round::Unnecessary)
            .unwrap()
            .minor(),
        i64::MIN
    );
    assert_eq!(
        Money::<Usd, Minor<i64>>::from_minor(-1).checked_mul(i64::MIN, Round::Down),
        Err(MoneyError::Overflow)
    );
    #[cfg(feature = "rational")]
    {
        // `|MAX| * 3` overflows i64 as a product; `/5` still fits after one rounding.
        assert_eq!(
            Money::<Usd, Minor<i64>>::from_minor(i64::MAX)
                .checked_mul(RatioParts::new(3, 5).unwrap(), Round::Down)
                .unwrap()
                .minor(),
            (i64::MAX / 5) * 3 + ((i64::MAX % 5) * 3) / 5
        );

        let min_ratio = Money::<Usd, Ratio<i128>>::from_ratio(i128::MIN, 2).unwrap();
        assert_eq!((-min_ratio).parts().numerator(), 1i128 << 126);
        assert_eq!(
            min_ratio
                .checked_sub(min_ratio)
                .unwrap()
                .parts()
                .numerator(),
            0
        );
        let ratio = Money::<Usd, Minor<i128>>::from_minor(i128::MIN)
            .checked_ratio(Money::<Usd, Minor<i128>>::from_minor(-2))
            .unwrap();
        assert_eq!(ratio.numerator(), 1i128 << 126);
        assert_eq!(ratio.denominator(), 1);

        let wide = Money::<Usd, Fixed<i128, 40>>::from_fixed(100);
        let as_ratio = wide.to_ratio().unwrap();
        assert_eq!(as_ratio.parts().numerator(), 1);
        assert_eq!(as_ratio.parts().denominator(), 10u128.pow(38));
    }

    let tiny = Money::<Usd, Fixed<i128, 80>>::from_fixed(1);
    assert_eq!(tiny.rescale::<0>(Round::Up).unwrap().fixed(), 1);
    assert_eq!(tiny.rescale::<0>(Round::Down).unwrap().fixed(), 0);
    assert_eq!(tiny.rescale::<0>(Round::Ceiling).unwrap().fixed(), 1);
    assert_eq!(tiny.rescale::<0>(Round::Floor).unwrap().fixed(), 0);
    assert_eq!(
        tiny.rescale::<0>(Round::Unnecessary).unwrap_err(),
        MoneyError::Inexact
    );

    let text = format!("1.{}", "0".repeat(80));
    let parsed = Money::<Usd, Minor<i128>>::from_str(&text).unwrap();
    assert_eq!(parsed.minor(), 100);
    let currency = *Usd::INFO;
    assert_eq!(currency.parse("0.125000001", Round::HalfEven).unwrap(), 13);
    assert_eq!(currency.parse("0.125", Round::HalfEven).unwrap(), 12);
    assert!(currency.parse("0.125000001", Round::Unnecessary).is_err());

    let min = Money::<Usd, Minor<i128>>::from_minor(i128::MIN);
    let split = min.split_array::<2>().unwrap();
    assert_eq!(split[0].minor() + split[1].minor(), i128::MIN);
}

#[cfg(feature = "decimal")]
mod decimal_oracle {
    use super::*;
    use rust_decimal::Decimal;

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(60))]

        #[test]
        fn minor_i64_decimal_mul_rounds_once(
            raw in any::<i64>(),
            mantissa in -10_000i64..10_000,
            scale in 0u32..6,
            round in mode_index(),
        ) {
            let scalar = Decimal::try_from_i128_with_scale(i128::from(mantissa), scale).unwrap();
            let money = Money::<Usd, Minor<i64>>::from_minor(raw);
            let got = money
                .checked_mul(scalar, round)
                .map(|value| i128::from(value.minor()));
            let den = BigInt::from(10u32).pow(scale);
            let expect = narrow(
                round_rational(BigInt::from(raw) * BigInt::from(mantissa), den, round),
                false,
            );
            assert_same(got, expect);
        }

        #[cfg(feature = "rational")]
        #[test]
        fn dec_store_fraction_mul_rounds_mantissa(
            mant in -1_000_000i64..1_000_000,
            scale in 0u32..4,
            num in -50i32..50,
            den in 1u32..200,
            round in mode_index(),
        ) {
            let amount = Decimal::try_from_i128_with_scale(i128::from(mant), scale).unwrap();
            let money = Money::<Usd, karats::Dec>::from_decimal(amount);
            let factor = RatioParts::new(i128::from(num), u128::from(den)).unwrap();
            let got = money
                .checked_mul(factor, round)
                .map(|value| value.decimal().mantissa());
            let expect = narrow(
                round_rational(
                    BigInt::from(mant) * BigInt::from(num),
                    BigInt::from(den),
                    round,
                ),
                true,
            );
            assert_same(got, expect);
        }
    }
}
