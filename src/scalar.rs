//! Scalars that can multiply or divide a store.
//!
//! Approved scalar types are [`i64`], [`crate::Fraction`], and (behind the
//! `decimal` feature) [`rust_decimal::Decimal`]. [`ScalarFor`] is the public
//! bound that keeps a single `checked_mul` / `checked_div` name per store while
//! dispatching statically to the concrete scalar. Multiplication and division
//! are separate associated functions; there is no intermediate factor enum and
//! no boolean operation switch.

use crate::error::MoneyError;
use crate::fraction::Fraction;
use crate::round::{self, Round};
use crate::store::ratio::{self, RatioParts};
use crate::store::{Fixed, Minor, Ratio, Store};

pub(crate) mod sealed {
    pub trait Sealed {}
}

/// Supported scalar for store `R`.
///
/// Callers do not implement this trait. `checked_mul` / `checked_div` use it as
/// a bound so one method name covers every approved scalar via static dispatch.
/// Prefer UFCS at the call site: `<S as ScalarFor<R>>::mul(raw, scalar, round)`.
pub trait ScalarFor<R: Store>: Copy + sealed::Sealed {
    /// Multiply amount `a` by scalar `b`.
    fn mul(a: R::Raw, b: Self, round: Round) -> Result<R::Raw, MoneyError>;
    /// Divide amount `a` by scalar `b`.
    fn div(a: R::Raw, b: Self, round: Round) -> Result<R::Raw, MoneyError>;
}

impl sealed::Sealed for i64 {}
impl sealed::Sealed for Fraction {}

#[cfg(feature = "decimal")]
impl sealed::Sealed for rust_decimal::Decimal {}

fn mul_i64_by_i64(a: i64, b: i64, round: Round) -> Result<i64, MoneyError> {
    let neg = b < 0;
    let mag = i128::from(b).unsigned_abs();
    round::mul_div_i64(a, neg, mag, 1, round)
}

fn div_i64_by_i64(a: i64, b: i64, round: Round) -> Result<i64, MoneyError> {
    if b == 0 {
        return Err(MoneyError::DivisionByZero);
    }
    let neg = b < 0;
    let mag = i128::from(b).unsigned_abs();
    round::mul_div_i64(a, neg, 1, mag, round)
}

fn mul_i128_by_i64(a: i128, b: i64, round: Round) -> Result<i128, MoneyError> {
    let neg = b < 0;
    let mag = i128::from(b).unsigned_abs();
    round::mul_div_i128(a, neg, mag, 1, round)
}

fn div_i128_by_i64(a: i128, b: i64, round: Round) -> Result<i128, MoneyError> {
    if b == 0 {
        return Err(MoneyError::DivisionByZero);
    }
    let neg = b < 0;
    let mag = i128::from(b).unsigned_abs();
    round::mul_div_i128(a, neg, 1, mag, round)
}

fn mul_i64_by_fraction(a: i64, b: Fraction, round: Round) -> Result<i64, MoneyError> {
    let neg = b.numerator() < 0;
    let mag = b.numerator().unsigned_abs();
    let den = b.denominator();
    round::mul_div_i64(a, neg, mag, den, round)
}

fn div_i64_by_fraction(a: i64, b: Fraction, round: Round) -> Result<i64, MoneyError> {
    let neg = b.numerator() < 0;
    let mag = b.numerator().unsigned_abs();
    let den = b.denominator();
    if mag == 0 {
        return Err(MoneyError::DivisionByZero);
    }
    round::mul_div_i64(a, neg, den, mag, round)
}

fn mul_i128_by_fraction(a: i128, b: Fraction, round: Round) -> Result<i128, MoneyError> {
    let neg = b.numerator() < 0;
    let mag = b.numerator().unsigned_abs();
    let den = b.denominator();
    round::mul_div_i128(a, neg, mag, den, round)
}

fn div_i128_by_fraction(a: i128, b: Fraction, round: Round) -> Result<i128, MoneyError> {
    let neg = b.numerator() < 0;
    let mag = b.numerator().unsigned_abs();
    let den = b.denominator();
    if mag == 0 {
        return Err(MoneyError::DivisionByZero);
    }
    round::mul_div_i128(a, neg, den, mag, round)
}

fn mul_ratio_by_i64(a: RatioParts, b: i64, _round: Round) -> Result<RatioParts, MoneyError> {
    // Ratio keeps the exact product; rounding is unused.
    let neg = b < 0;
    let mag = i128::from(b).unsigned_abs();
    ratio::mul_parts_factor(a, neg, mag, 1)
}

fn div_ratio_by_i64(a: RatioParts, b: i64, _round: Round) -> Result<RatioParts, MoneyError> {
    if b == 0 {
        return Err(MoneyError::DivisionByZero);
    }
    let neg = b < 0;
    let mag = i128::from(b).unsigned_abs();
    ratio::mul_parts_factor(a, neg, 1, mag)
}

fn mul_ratio_by_fraction(
    a: RatioParts,
    b: Fraction,
    _round: Round,
) -> Result<RatioParts, MoneyError> {
    let neg = b.numerator() < 0;
    let mag = b.numerator().unsigned_abs();
    let den = b.denominator();
    ratio::mul_parts_factor(a, neg, mag, den)
}

fn div_ratio_by_fraction(
    a: RatioParts,
    b: Fraction,
    _round: Round,
) -> Result<RatioParts, MoneyError> {
    let neg = b.numerator() < 0;
    let mag = b.numerator().unsigned_abs();
    let den = b.denominator();
    if mag == 0 {
        return Err(MoneyError::DivisionByZero);
    }
    ratio::mul_parts_factor(a, neg, den, mag)
}

impl ScalarFor<Minor<i64>> for i64 {
    fn mul(a: i64, b: Self, round: Round) -> Result<i64, MoneyError> {
        mul_i64_by_i64(a, b, round)
    }
    fn div(a: i64, b: Self, round: Round) -> Result<i64, MoneyError> {
        div_i64_by_i64(a, b, round)
    }
}
impl ScalarFor<Minor<i128>> for i64 {
    fn mul(a: i128, b: Self, round: Round) -> Result<i128, MoneyError> {
        mul_i128_by_i64(a, b, round)
    }
    fn div(a: i128, b: Self, round: Round) -> Result<i128, MoneyError> {
        div_i128_by_i64(a, b, round)
    }
}
impl<const SCALE: u8> ScalarFor<Fixed<i64, SCALE>> for i64 {
    fn mul(a: i64, b: Self, round: Round) -> Result<i64, MoneyError> {
        mul_i64_by_i64(a, b, round)
    }
    fn div(a: i64, b: Self, round: Round) -> Result<i64, MoneyError> {
        div_i64_by_i64(a, b, round)
    }
}
impl<const SCALE: u8> ScalarFor<Fixed<i128, SCALE>> for i64 {
    fn mul(a: i128, b: Self, round: Round) -> Result<i128, MoneyError> {
        mul_i128_by_i64(a, b, round)
    }
    fn div(a: i128, b: Self, round: Round) -> Result<i128, MoneyError> {
        div_i128_by_i64(a, b, round)
    }
}
impl ScalarFor<Ratio<i128>> for i64 {
    fn mul(a: RatioParts, b: Self, round: Round) -> Result<RatioParts, MoneyError> {
        mul_ratio_by_i64(a, b, round)
    }
    fn div(a: RatioParts, b: Self, round: Round) -> Result<RatioParts, MoneyError> {
        div_ratio_by_i64(a, b, round)
    }
}

impl ScalarFor<Minor<i64>> for Fraction {
    fn mul(a: i64, b: Self, round: Round) -> Result<i64, MoneyError> {
        mul_i64_by_fraction(a, b, round)
    }
    fn div(a: i64, b: Self, round: Round) -> Result<i64, MoneyError> {
        div_i64_by_fraction(a, b, round)
    }
}
impl ScalarFor<Minor<i128>> for Fraction {
    fn mul(a: i128, b: Self, round: Round) -> Result<i128, MoneyError> {
        mul_i128_by_fraction(a, b, round)
    }
    fn div(a: i128, b: Self, round: Round) -> Result<i128, MoneyError> {
        div_i128_by_fraction(a, b, round)
    }
}
impl<const SCALE: u8> ScalarFor<Fixed<i64, SCALE>> for Fraction {
    fn mul(a: i64, b: Self, round: Round) -> Result<i64, MoneyError> {
        mul_i64_by_fraction(a, b, round)
    }
    fn div(a: i64, b: Self, round: Round) -> Result<i64, MoneyError> {
        div_i64_by_fraction(a, b, round)
    }
}
impl<const SCALE: u8> ScalarFor<Fixed<i128, SCALE>> for Fraction {
    fn mul(a: i128, b: Self, round: Round) -> Result<i128, MoneyError> {
        mul_i128_by_fraction(a, b, round)
    }
    fn div(a: i128, b: Self, round: Round) -> Result<i128, MoneyError> {
        div_i128_by_fraction(a, b, round)
    }
}
impl ScalarFor<Ratio<i128>> for Fraction {
    fn mul(a: RatioParts, b: Self, round: Round) -> Result<RatioParts, MoneyError> {
        mul_ratio_by_fraction(a, b, round)
    }
    fn div(a: RatioParts, b: Self, round: Round) -> Result<RatioParts, MoneyError> {
        div_ratio_by_fraction(a, b, round)
    }
}

#[cfg(feature = "decimal")]
mod decimal_scalar {
    use rust_decimal::Decimal;

    use super::*;
    use crate::pow10::pow10_u128;
    use crate::store::Dec;

    fn mul_i64_by_decimal(a: i64, b: Decimal, round: Round) -> Result<i64, MoneyError> {
        if b.is_zero() {
            return Ok(0);
        }
        let neg = b.is_sign_negative();
        let mag = b.mantissa().unsigned_abs();
        let den = pow10_u128(b.scale())?;
        round::mul_div_i64(a, neg, mag, den, round)
    }

    fn div_i64_by_decimal(a: i64, b: Decimal, round: Round) -> Result<i64, MoneyError> {
        if b.is_zero() {
            return Err(MoneyError::DivisionByZero);
        }
        let neg = b.is_sign_negative();
        let mag = b.mantissa().unsigned_abs();
        let den = pow10_u128(b.scale())?;
        round::mul_div_i64(a, neg, den, mag, round)
    }

    fn mul_i128_by_decimal(a: i128, b: Decimal, round: Round) -> Result<i128, MoneyError> {
        if b.is_zero() {
            return Ok(0);
        }
        let neg = b.is_sign_negative();
        let mag = b.mantissa().unsigned_abs();
        let den = pow10_u128(b.scale())?;
        round::mul_div_i128(a, neg, mag, den, round)
    }

    fn div_i128_by_decimal(a: i128, b: Decimal, round: Round) -> Result<i128, MoneyError> {
        if b.is_zero() {
            return Err(MoneyError::DivisionByZero);
        }
        let neg = b.is_sign_negative();
        let mag = b.mantissa().unsigned_abs();
        let den = pow10_u128(b.scale())?;
        round::mul_div_i128(a, neg, den, mag, round)
    }

    fn mul_ratio_by_decimal(
        a: RatioParts,
        b: Decimal,
        _round: Round,
    ) -> Result<RatioParts, MoneyError> {
        if b.is_zero() {
            return Ok(RatioParts::new_reduced(0, 1));
        }
        let neg = b.is_sign_negative();
        let mag = b.mantissa().unsigned_abs();
        let den = pow10_u128(b.scale())?;
        ratio::mul_parts_factor(a, neg, mag, den)
    }

    fn div_ratio_by_decimal(
        a: RatioParts,
        b: Decimal,
        _round: Round,
    ) -> Result<RatioParts, MoneyError> {
        if b.is_zero() {
            return Err(MoneyError::DivisionByZero);
        }
        let neg = b.is_sign_negative();
        let mag = b.mantissa().unsigned_abs();
        let den = pow10_u128(b.scale())?;
        ratio::mul_parts_factor(a, neg, den, mag)
    }

    fn mul_dec_by_i64(a: Decimal, b: i64, round: Round) -> Result<Decimal, MoneyError> {
        let neg = b < 0;
        let mag = i128::from(b).unsigned_abs();
        let numer = round::mul_div_i128(a.mantissa(), neg, mag, 1, round)?;
        Decimal::try_from_i128_with_scale(numer, a.scale()).map_err(|_| MoneyError::Overflow)
    }

    fn div_dec_by_i64(a: Decimal, b: i64, round: Round) -> Result<Decimal, MoneyError> {
        if b == 0 {
            return Err(MoneyError::DivisionByZero);
        }
        let neg = b < 0;
        let mag = i128::from(b).unsigned_abs();
        let numer = round::mul_div_i128(a.mantissa(), neg, 1, mag, round)?;
        Decimal::try_from_i128_with_scale(numer, a.scale()).map_err(|_| MoneyError::Overflow)
    }

    fn mul_dec_by_fraction(a: Decimal, b: Fraction, round: Round) -> Result<Decimal, MoneyError> {
        let neg = b.numerator() < 0;
        let mag = b.numerator().unsigned_abs();
        let den = b.denominator();
        let numer = round::mul_div_i128(a.mantissa(), neg, mag, den, round)?;
        Decimal::try_from_i128_with_scale(numer, a.scale()).map_err(|_| MoneyError::Overflow)
    }

    fn div_dec_by_fraction(a: Decimal, b: Fraction, round: Round) -> Result<Decimal, MoneyError> {
        let neg = b.numerator() < 0;
        let mag = b.numerator().unsigned_abs();
        let den = b.denominator();
        if mag == 0 {
            return Err(MoneyError::DivisionByZero);
        }
        let numer = round::mul_div_i128(a.mantissa(), neg, den, mag, round)?;
        Decimal::try_from_i128_with_scale(numer, a.scale()).map_err(|_| MoneyError::Overflow)
    }

    fn mul_dec_by_decimal(a: Decimal, b: Decimal, round: Round) -> Result<Decimal, MoneyError> {
        if b.is_zero() {
            return Decimal::try_from_i128_with_scale(0, a.scale())
                .map_err(|_| MoneyError::Overflow);
        }
        let neg = b.is_sign_negative();
        let mag = b.mantissa().unsigned_abs();
        let den = pow10_u128(b.scale())?;
        let numer = round::mul_div_i128(a.mantissa(), neg, mag, den, round)?;
        Decimal::try_from_i128_with_scale(numer, a.scale()).map_err(|_| MoneyError::Overflow)
    }

    fn div_dec_by_decimal(a: Decimal, b: Decimal, round: Round) -> Result<Decimal, MoneyError> {
        if b.is_zero() {
            return Err(MoneyError::DivisionByZero);
        }
        let neg = b.is_sign_negative();
        let mag = b.mantissa().unsigned_abs();
        let den = pow10_u128(b.scale())?;
        let numer = round::mul_div_i128(a.mantissa(), neg, den, mag, round)?;
        Decimal::try_from_i128_with_scale(numer, a.scale()).map_err(|_| MoneyError::Overflow)
    }

    impl ScalarFor<Minor<i64>> for Decimal {
        fn mul(a: i64, b: Self, round: Round) -> Result<i64, MoneyError> {
            mul_i64_by_decimal(a, b, round)
        }
        fn div(a: i64, b: Self, round: Round) -> Result<i64, MoneyError> {
            div_i64_by_decimal(a, b, round)
        }
    }
    impl ScalarFor<Minor<i128>> for Decimal {
        fn mul(a: i128, b: Self, round: Round) -> Result<i128, MoneyError> {
            mul_i128_by_decimal(a, b, round)
        }
        fn div(a: i128, b: Self, round: Round) -> Result<i128, MoneyError> {
            div_i128_by_decimal(a, b, round)
        }
    }
    impl<const SCALE: u8> ScalarFor<Fixed<i64, SCALE>> for Decimal {
        fn mul(a: i64, b: Self, round: Round) -> Result<i64, MoneyError> {
            mul_i64_by_decimal(a, b, round)
        }
        fn div(a: i64, b: Self, round: Round) -> Result<i64, MoneyError> {
            div_i64_by_decimal(a, b, round)
        }
    }
    impl<const SCALE: u8> ScalarFor<Fixed<i128, SCALE>> for Decimal {
        fn mul(a: i128, b: Self, round: Round) -> Result<i128, MoneyError> {
            mul_i128_by_decimal(a, b, round)
        }
        fn div(a: i128, b: Self, round: Round) -> Result<i128, MoneyError> {
            div_i128_by_decimal(a, b, round)
        }
    }
    impl ScalarFor<Ratio<i128>> for Decimal {
        fn mul(a: RatioParts, b: Self, round: Round) -> Result<RatioParts, MoneyError> {
            mul_ratio_by_decimal(a, b, round)
        }
        fn div(a: RatioParts, b: Self, round: Round) -> Result<RatioParts, MoneyError> {
            div_ratio_by_decimal(a, b, round)
        }
    }
    impl ScalarFor<Dec> for i64 {
        fn mul(a: Decimal, b: Self, round: Round) -> Result<Decimal, MoneyError> {
            mul_dec_by_i64(a, b, round)
        }
        fn div(a: Decimal, b: Self, round: Round) -> Result<Decimal, MoneyError> {
            div_dec_by_i64(a, b, round)
        }
    }
    impl ScalarFor<Dec> for Fraction {
        fn mul(a: Decimal, b: Self, round: Round) -> Result<Decimal, MoneyError> {
            mul_dec_by_fraction(a, b, round)
        }
        fn div(a: Decimal, b: Self, round: Round) -> Result<Decimal, MoneyError> {
            div_dec_by_fraction(a, b, round)
        }
    }
    impl ScalarFor<Dec> for Decimal {
        fn mul(a: Decimal, b: Self, round: Round) -> Result<Decimal, MoneyError> {
            mul_dec_by_decimal(a, b, round)
        }
        fn div(a: Decimal, b: Self, round: Round) -> Result<Decimal, MoneyError> {
            div_dec_by_decimal(a, b, round)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::currency::CurrencyKind;
    use crate::money::Money;

    #[derive(Copy, Clone)]
    struct Marker;
    impl CurrencyKind for Marker {}

    fn minor(raw: i64) -> Money<Marker, Minor<i64>> {
        Money::from_raw(raw)
    }

    #[test]
    fn integer_mul_is_exact() {
        assert_eq!(
            minor(100)
                .checked_mul(3i64, Round::Unnecessary)
                .unwrap()
                .minor(),
            300
        );
        assert_eq!(
            minor(i64::MAX).checked_mul(2i64, Round::Down),
            Err(MoneyError::Overflow)
        );
        assert_eq!(
            minor(1)
                .checked_mul(i64::MIN, Round::Unnecessary)
                .unwrap()
                .minor(),
            i64::MIN
        );
        assert_eq!(
            minor(-1).checked_mul(i64::MIN, Round::Down),
            Err(MoneyError::Overflow)
        );
    }

    #[test]
    fn fraction_rounds() {
        let tax = Fraction::new(875, 10_000).unwrap();
        // 1999 cents * 8.75% = 174.9125 → half up 175
        assert_eq!(
            minor(1999).checked_mul(tax, Round::HalfUp).unwrap().minor(),
            175
        );
        assert_eq!(
            minor(1999).checked_mul(tax, Round::Down).unwrap().minor(),
            174
        );
        // Signs and a signed tie: -5/2 with HalfCeiling → -2, HalfFloor → -3.
        let half = Fraction::new(-5, 2).unwrap();
        assert_eq!(
            minor(1)
                .checked_mul(half, Round::HalfCeiling)
                .unwrap()
                .minor(),
            -2
        );
        assert_eq!(
            minor(1)
                .checked_mul(half, Round::HalfFloor)
                .unwrap()
                .minor(),
            -3
        );
    }
}
