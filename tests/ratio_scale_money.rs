//! Scaling every store by [`karats::Ratio`] through [`Money`] and [`AnyMoney`].

#![cfg(all(feature = "std", feature = "iso"))]

use karats::{
    AnyMoney, Fixed, Minor, Money, MoneyError, Ratio, Round, StaticCurrency, define_currency,
};

define_currency!(RsUsd, "RSUSD", 2);

fn third() -> Ratio {
    Ratio::try_from_parts(1, 3).unwrap()
}

fn neg_half() -> Ratio {
    Ratio::try_from_parts(-1, 2).unwrap()
}

#[test]
fn division_by_zero_even_when_amount_is_zero() {
    let zero = Ratio::ZERO;
    assert_eq!(
        Money::<RsUsd>::from_minor(0).checked_div(zero, Round::Down),
        Err(MoneyError::DivisionByZero)
    );
    assert_eq!(
        Money::<RsUsd, Minor<i128>>::from_minor(0).checked_div(zero, Round::Down),
        Err(MoneyError::DivisionByZero)
    );
    assert_eq!(
        Money::<RsUsd, Fixed<i64, 4>>::from_raw(0).checked_div(zero, Round::Down),
        Err(MoneyError::DivisionByZero)
    );
    let c = *RsUsd::INFO;
    assert_eq!(
        AnyMoney::<Minor<i64>>::from_minor(c, 0).checked_div(zero, Round::Down),
        Err(MoneyError::DivisionByZero)
    );
}

#[test]
fn unnecessary_exact_and_inexact_minor_i64() {
    let nine = Money::<RsUsd>::from_minor(9);
    assert_eq!(
        nine.checked_mul(third(), Round::Unnecessary).unwrap().raw(),
        3
    );
    assert_eq!(
        nine.checked_div(Ratio::try_from_parts(3, 1).unwrap(), Round::Unnecessary)
            .unwrap()
            .raw(),
        3
    );
    assert_eq!(
        Money::<RsUsd>::from_minor(10).checked_mul(third(), Round::Unnecessary),
        Err(MoneyError::Inexact)
    );
}

#[test]
fn unnecessary_inexact_before_overflow_i64() {
    let four_thirds = Ratio::try_from_parts(4, 3).unwrap();
    assert_eq!(
        Money::<RsUsd>::from_raw(i64::MAX).checked_mul(four_thirds, Round::Unnecessary),
        Err(MoneyError::Inexact)
    );
    assert_eq!(
        Money::<RsUsd, Minor<i128>>::from_raw(i128::MAX)
            .checked_mul(four_thirds, Round::Unnecessary),
        Err(MoneyError::Inexact)
    );
}

#[test]
fn rounding_modes_negative_ratio_minor_i64() {
    let amount = Money::<RsUsd>::from_minor(-7);
    assert_eq!(
        amount.checked_mul(neg_half(), Round::Down).unwrap().raw(),
        3
    );
    assert_eq!(amount.checked_mul(neg_half(), Round::Up).unwrap().raw(), 4);
    assert_eq!(
        amount.checked_div(neg_half(), Round::Down).unwrap().raw(),
        14
    );
}

#[test]
fn all_integer_stores_money_and_any() {
    let c = *RsUsd::INFO;
    let ratio = Ratio::try_from_parts(2, 5).unwrap();
    let raw = 1000i64;

    let minor = Money::<RsUsd>::from_minor(raw)
        .checked_mul(ratio, Round::Down)
        .unwrap();
    assert_eq!(minor.raw(), 400);
    assert_eq!(
        AnyMoney::<Minor<i64>>::from_minor(c, raw)
            .checked_mul(ratio, Round::Down)
            .unwrap()
            .raw(),
        400
    );

    let wide = Money::<RsUsd, Minor<i128>>::from_minor(raw)
        .checked_mul(ratio, Round::Down)
        .unwrap();
    assert_eq!(wide.raw(), 400);
    assert_eq!(
        AnyMoney::<Minor<i128>>::from_minor(c, raw)
            .checked_mul(ratio, Round::Down)
            .unwrap()
            .raw(),
        400_i128
    );

    let fixed = Money::<RsUsd, Fixed<i64, 4>>::from_raw(10_000)
        .checked_mul(ratio, Round::Down)
        .unwrap();
    assert_eq!(fixed.raw(), 4_000);
    assert_eq!(
        AnyMoney::<Fixed<i64, 4>>::from_raw(c, 10_000)
            .checked_mul(ratio, Round::Down)
            .unwrap()
            .raw(),
        4_000
    );

    let fixed_w = Money::<RsUsd, Fixed<i128, 2>>::from_raw(500)
        .checked_mul(ratio, Round::Down)
        .unwrap();
    assert_eq!(fixed_w.raw(), 200);
    assert_eq!(
        AnyMoney::<Fixed<i128, 2>>::from_raw(c, 500)
            .checked_mul(ratio, Round::Down)
            .unwrap()
            .raw(),
        200_i128
    );
}

#[cfg(feature = "decimal")]
mod decimal_store {
    use super::*;
    use karats::Dec;
    use rust_decimal::Decimal;

    #[test]
    fn division_by_zero_even_when_amount_is_zero() {
        let zero = Ratio::ZERO;
        let dec = Money::<RsUsd, Dec>::from_raw(Decimal::ZERO);
        assert_eq!(
            dec.checked_div(zero, Round::Down),
            Err(MoneyError::DivisionByZero)
        );
    }

    #[test]
    fn zero_preserves_decimal_scale() {
        let half = Ratio::try_from_parts(1, 2).unwrap();
        let zero = Money::<RsUsd, Dec>::from_raw(Decimal::new(0, 2));
        let mul = zero.checked_mul(half, Round::Down).unwrap().raw();
        assert_eq!(mul.scale(), 2);
        assert_eq!(mul.to_string(), "0.00");
        let div = zero.checked_div(half, Round::Down).unwrap().raw();
        assert_eq!(div.scale(), 2);
        assert_eq!(div.to_string(), "0.00");
        let one = Money::<RsUsd, Dec>::from_raw(Decimal::new(100, 2));
        let times_zero = one.checked_mul(Ratio::ZERO, Round::Down).unwrap().raw();
        assert_eq!(times_zero.scale(), 2);
        assert_eq!(times_zero.to_string(), "0.00");
    }

    #[test]
    fn max_coefficient_overflow_before_inexact() {
        let max = Money::<RsUsd, Dec>::from_raw(Decimal::MAX);
        let four_thirds = Ratio::try_from_parts(4, 3).unwrap();
        let three_halves = Ratio::try_from_parts(3, 2).unwrap();
        assert_eq!(
            max.checked_mul(four_thirds, Round::Unnecessary),
            Err(MoneyError::Overflow)
        );
        assert_eq!(
            max.checked_mul(three_halves, Round::Unnecessary),
            Err(MoneyError::Overflow)
        );
    }

    #[test]
    fn dec_single_rounding_exact_third() {
        let three = Money::<RsUsd, Dec>::from_raw(Decimal::new(300, 2));
        let one = three
            .checked_mul(third(), Round::Unnecessary)
            .unwrap()
            .raw();
        assert_eq!(one, Decimal::ONE);
        assert_eq!(
            AnyMoney::<Dec>::from_raw(*RsUsd::INFO, Decimal::new(300, 2))
                .checked_mul(third(), Round::Unnecessary)
                .unwrap()
                .raw(),
            Decimal::ONE
        );
    }

    #[test]
    fn dec_mul_third_matches_div_dec_style() {
        let hundred = Money::<RsUsd, Dec>::from_raw(Decimal::new(10_000, 2));
        let via_ratio = hundred.checked_mul(third(), Round::HalfUp).unwrap().raw();
        let via_scalar = hundred
            .checked_div(Decimal::new(3, 0), Round::HalfUp)
            .unwrap()
            .raw();
        assert_eq!(via_ratio, via_scalar);
    }

    #[test]
    fn dec_extreme_denominator_high_scale() {
        let tiny = Decimal::new(1, 28);
        let huge_denom = Ratio::try_from_parts(i128::MAX, u128::MAX).unwrap();
        assert!(
            Money::<RsUsd, Dec>::from_raw(tiny)
                .checked_mul(huge_denom, Round::Down)
                .is_ok()
        );
        let unit = Money::<RsUsd, Dec>::from_raw(Decimal::ONE);
        assert!(
            unit.checked_mul(Ratio::try_from_parts(1, u128::MAX).unwrap(), Round::Down)
                .is_ok()
        );
    }

    #[test]
    fn dec_almost_one_times_half_ratio() {
        let half = Ratio::try_from_parts(i128::MAX, u128::MAX).unwrap();
        let almost_one =
            Decimal::try_from_i128_with_scale(9_999_999_999_999_999_999_999_999_999_i128, 28)
                .unwrap();
        let half_up_expected =
            Decimal::try_from_i128_with_scale(4_999_999_999_999_999_999_999_999_999_i128, 28)
                .unwrap();
        let scaled = Money::<RsUsd, Dec>::from_raw(almost_one)
            .checked_mul(half, Round::HalfUp)
            .expect("high-scale decimal times ~1/2 ratio must not false-overflow");
        assert_eq!(scaled.raw(), half_up_expected);

        let one =
            Decimal::try_from_i128_with_scale(10_000_000_000_000_000_000_000_000_000_i128, 28)
                .unwrap();
        let half_exact =
            Decimal::try_from_i128_with_scale(5_000_000_000_000_000_000_000_000_000_i128, 28)
                .unwrap();
        let scaled_one = Money::<RsUsd, Dec>::from_raw(one)
            .checked_mul(half, Round::HalfUp)
            .expect("high-scale decimal times ~1/2 ratio must not false-overflow");
        assert_eq!(scaled_one.raw(), half_exact);
    }
}
