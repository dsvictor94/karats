//! Scalars that can multiply or divide a store.
//!
//! Approved scalar types are [`i64`], [`crate::Fraction`], and (behind the
//! `decimal` feature) [`rust_decimal::Decimal`]. [`ScalarFor`] is the public
//! bound that keeps a single `checked_mul` / `checked_div` name per store while
//! dispatching statically to the concrete scalar. There is no intermediate
//! factor enum: each impl reads the scalar and calls the store's mul-div path.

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
pub trait ScalarFor<R: Store>: Copy + sealed::Sealed {
    /// Multiply (`div == false`) or divide (`div == true`) `raw` by `self`.
    fn apply(self, raw: R::Raw, round: Round, div: bool) -> Result<R::Raw, MoneyError>;
}

impl sealed::Sealed for i64 {}
impl sealed::Sealed for Fraction {}

#[cfg(feature = "decimal")]
impl sealed::Sealed for rust_decimal::Decimal {}

fn scale_i64_by_i64(raw: i64, scalar: i64, round: Round, div: bool) -> Result<i64, MoneyError> {
    let neg = scalar < 0;
    let mag = i128::from(scalar).unsigned_abs();
    if div {
        if scalar == 0 {
            return Err(MoneyError::DivisionByZero);
        }
        round::mul_div_i64(raw, neg, 1, mag, round)
    } else {
        round::mul_div_i64(raw, neg, mag, 1, round)
    }
}

fn scale_i128_by_i64(raw: i128, scalar: i64, round: Round, div: bool) -> Result<i128, MoneyError> {
    let neg = scalar < 0;
    let mag = i128::from(scalar).unsigned_abs();
    if div {
        if scalar == 0 {
            return Err(MoneyError::DivisionByZero);
        }
        round::mul_div_i128(raw, neg, 1, mag, round)
    } else {
        round::mul_div_i128(raw, neg, mag, 1, round)
    }
}

fn scale_i64_by_fraction(
    raw: i64,
    scalar: Fraction,
    round: Round,
    div: bool,
) -> Result<i64, MoneyError> {
    let neg = scalar.numerator() < 0;
    let mag = scalar.numerator().unsigned_abs();
    let den = scalar.denominator();
    if div {
        if mag == 0 {
            return Err(MoneyError::DivisionByZero);
        }
        round::mul_div_i64(raw, neg, den, mag, round)
    } else {
        round::mul_div_i64(raw, neg, mag, den, round)
    }
}

fn scale_i128_by_fraction(
    raw: i128,
    scalar: Fraction,
    round: Round,
    div: bool,
) -> Result<i128, MoneyError> {
    let neg = scalar.numerator() < 0;
    let mag = scalar.numerator().unsigned_abs();
    let den = scalar.denominator();
    if div {
        if mag == 0 {
            return Err(MoneyError::DivisionByZero);
        }
        round::mul_div_i128(raw, neg, den, mag, round)
    } else {
        round::mul_div_i128(raw, neg, mag, den, round)
    }
}

fn scale_ratio_by_i64(
    raw: RatioParts,
    scalar: i64,
    round: Round,
    div: bool,
) -> Result<RatioParts, MoneyError> {
    let _ = round;
    let neg = scalar < 0;
    let mag = i128::from(scalar).unsigned_abs();
    if div {
        if scalar == 0 {
            return Err(MoneyError::DivisionByZero);
        }
        ratio::mul_parts_factor(raw, neg, 1, mag)
    } else {
        ratio::mul_parts_factor(raw, neg, mag, 1)
    }
}

fn scale_ratio_by_fraction(
    raw: RatioParts,
    scalar: Fraction,
    round: Round,
    div: bool,
) -> Result<RatioParts, MoneyError> {
    let _ = round;
    let neg = scalar.numerator() < 0;
    let mag = scalar.numerator().unsigned_abs();
    let den = scalar.denominator();
    if div {
        if mag == 0 {
            return Err(MoneyError::DivisionByZero);
        }
        ratio::mul_parts_factor(raw, neg, den, mag)
    } else {
        ratio::mul_parts_factor(raw, neg, mag, den)
    }
}

impl ScalarFor<Minor<i64>> for i64 {
    fn apply(self, raw: i64, round: Round, div: bool) -> Result<i64, MoneyError> {
        scale_i64_by_i64(raw, self, round, div)
    }
}
impl ScalarFor<Minor<i128>> for i64 {
    fn apply(self, raw: i128, round: Round, div: bool) -> Result<i128, MoneyError> {
        scale_i128_by_i64(raw, self, round, div)
    }
}
impl<const SCALE: u8> ScalarFor<Fixed<i64, SCALE>> for i64 {
    fn apply(self, raw: i64, round: Round, div: bool) -> Result<i64, MoneyError> {
        scale_i64_by_i64(raw, self, round, div)
    }
}
impl<const SCALE: u8> ScalarFor<Fixed<i128, SCALE>> for i64 {
    fn apply(self, raw: i128, round: Round, div: bool) -> Result<i128, MoneyError> {
        scale_i128_by_i64(raw, self, round, div)
    }
}
impl ScalarFor<Ratio<i128>> for i64 {
    fn apply(self, raw: RatioParts, round: Round, div: bool) -> Result<RatioParts, MoneyError> {
        scale_ratio_by_i64(raw, self, round, div)
    }
}

impl ScalarFor<Minor<i64>> for Fraction {
    fn apply(self, raw: i64, round: Round, div: bool) -> Result<i64, MoneyError> {
        scale_i64_by_fraction(raw, self, round, div)
    }
}
impl ScalarFor<Minor<i128>> for Fraction {
    fn apply(self, raw: i128, round: Round, div: bool) -> Result<i128, MoneyError> {
        scale_i128_by_fraction(raw, self, round, div)
    }
}
impl<const SCALE: u8> ScalarFor<Fixed<i64, SCALE>> for Fraction {
    fn apply(self, raw: i64, round: Round, div: bool) -> Result<i64, MoneyError> {
        scale_i64_by_fraction(raw, self, round, div)
    }
}
impl<const SCALE: u8> ScalarFor<Fixed<i128, SCALE>> for Fraction {
    fn apply(self, raw: i128, round: Round, div: bool) -> Result<i128, MoneyError> {
        scale_i128_by_fraction(raw, self, round, div)
    }
}
impl ScalarFor<Ratio<i128>> for Fraction {
    fn apply(self, raw: RatioParts, round: Round, div: bool) -> Result<RatioParts, MoneyError> {
        scale_ratio_by_fraction(raw, self, round, div)
    }
}

#[cfg(feature = "decimal")]
mod decimal_scalar {
    use rust_decimal::Decimal;

    use super::*;
    use crate::pow10::pow10_u128;
    use crate::store::Dec;

    fn scale_i64_by_decimal(
        raw: i64,
        scalar: Decimal,
        round: Round,
        div: bool,
    ) -> Result<i64, MoneyError> {
        if scalar.is_zero() {
            if div {
                return Err(MoneyError::DivisionByZero);
            }
            return Ok(0);
        }
        let neg = scalar.is_sign_negative();
        let mag = scalar.mantissa().unsigned_abs();
        let den = pow10_u128(scalar.scale())?;
        if div {
            round::mul_div_i64(raw, neg, den, mag, round)
        } else {
            round::mul_div_i64(raw, neg, mag, den, round)
        }
    }

    fn scale_i128_by_decimal(
        raw: i128,
        scalar: Decimal,
        round: Round,
        div: bool,
    ) -> Result<i128, MoneyError> {
        if scalar.is_zero() {
            if div {
                return Err(MoneyError::DivisionByZero);
            }
            return Ok(0);
        }
        let neg = scalar.is_sign_negative();
        let mag = scalar.mantissa().unsigned_abs();
        let den = pow10_u128(scalar.scale())?;
        if div {
            round::mul_div_i128(raw, neg, den, mag, round)
        } else {
            round::mul_div_i128(raw, neg, mag, den, round)
        }
    }

    fn scale_ratio_by_decimal(
        raw: RatioParts,
        scalar: Decimal,
        round: Round,
        div: bool,
    ) -> Result<RatioParts, MoneyError> {
        let _ = round;
        if scalar.is_zero() {
            if div {
                return Err(MoneyError::DivisionByZero);
            }
            return Ok(RatioParts::new_reduced(0, 1));
        }
        let neg = scalar.is_sign_negative();
        let mag = scalar.mantissa().unsigned_abs();
        let den = pow10_u128(scalar.scale())?;
        if div {
            ratio::mul_parts_factor(raw, neg, den, mag)
        } else {
            ratio::mul_parts_factor(raw, neg, mag, den)
        }
    }

    fn scale_dec_by_i64(
        raw: Decimal,
        scalar: i64,
        round: Round,
        div: bool,
    ) -> Result<Decimal, MoneyError> {
        let neg = scalar < 0;
        let mag = i128::from(scalar).unsigned_abs();
        let numer = if div {
            if scalar == 0 {
                return Err(MoneyError::DivisionByZero);
            }
            round::mul_div_i128(raw.mantissa(), neg, 1, mag, round)?
        } else {
            round::mul_div_i128(raw.mantissa(), neg, mag, 1, round)?
        };
        Decimal::try_from_i128_with_scale(numer, raw.scale()).map_err(|_| MoneyError::Overflow)
    }

    fn scale_dec_by_fraction(
        raw: Decimal,
        scalar: Fraction,
        round: Round,
        div: bool,
    ) -> Result<Decimal, MoneyError> {
        let neg = scalar.numerator() < 0;
        let mag = scalar.numerator().unsigned_abs();
        let den = scalar.denominator();
        let numer = if div {
            if mag == 0 {
                return Err(MoneyError::DivisionByZero);
            }
            round::mul_div_i128(raw.mantissa(), neg, den, mag, round)?
        } else {
            round::mul_div_i128(raw.mantissa(), neg, mag, den, round)?
        };
        Decimal::try_from_i128_with_scale(numer, raw.scale()).map_err(|_| MoneyError::Overflow)
    }

    fn scale_dec_by_decimal(
        raw: Decimal,
        scalar: Decimal,
        round: Round,
        div: bool,
    ) -> Result<Decimal, MoneyError> {
        if scalar.is_zero() {
            if div {
                return Err(MoneyError::DivisionByZero);
            }
            return Decimal::try_from_i128_with_scale(0, raw.scale())
                .map_err(|_| MoneyError::Overflow);
        }
        let neg = scalar.is_sign_negative();
        let mag = scalar.mantissa().unsigned_abs();
        let den = pow10_u128(scalar.scale())?;
        let numer = if div {
            round::mul_div_i128(raw.mantissa(), neg, den, mag, round)?
        } else {
            round::mul_div_i128(raw.mantissa(), neg, mag, den, round)?
        };
        Decimal::try_from_i128_with_scale(numer, raw.scale()).map_err(|_| MoneyError::Overflow)
    }

    impl ScalarFor<Minor<i64>> for Decimal {
        fn apply(self, raw: i64, round: Round, div: bool) -> Result<i64, MoneyError> {
            scale_i64_by_decimal(raw, self, round, div)
        }
    }
    impl ScalarFor<Minor<i128>> for Decimal {
        fn apply(self, raw: i128, round: Round, div: bool) -> Result<i128, MoneyError> {
            scale_i128_by_decimal(raw, self, round, div)
        }
    }
    impl<const SCALE: u8> ScalarFor<Fixed<i64, SCALE>> for Decimal {
        fn apply(self, raw: i64, round: Round, div: bool) -> Result<i64, MoneyError> {
            scale_i64_by_decimal(raw, self, round, div)
        }
    }
    impl<const SCALE: u8> ScalarFor<Fixed<i128, SCALE>> for Decimal {
        fn apply(self, raw: i128, round: Round, div: bool) -> Result<i128, MoneyError> {
            scale_i128_by_decimal(raw, self, round, div)
        }
    }
    impl ScalarFor<Ratio<i128>> for Decimal {
        fn apply(self, raw: RatioParts, round: Round, div: bool) -> Result<RatioParts, MoneyError> {
            scale_ratio_by_decimal(raw, self, round, div)
        }
    }
    impl ScalarFor<Dec> for i64 {
        fn apply(self, raw: Decimal, round: Round, div: bool) -> Result<Decimal, MoneyError> {
            scale_dec_by_i64(raw, self, round, div)
        }
    }
    impl ScalarFor<Dec> for Fraction {
        fn apply(self, raw: Decimal, round: Round, div: bool) -> Result<Decimal, MoneyError> {
            scale_dec_by_fraction(raw, self, round, div)
        }
    }
    impl ScalarFor<Dec> for Decimal {
        fn apply(self, raw: Decimal, round: Round, div: bool) -> Result<Decimal, MoneyError> {
            scale_dec_by_decimal(raw, self, round, div)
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
    }
}
