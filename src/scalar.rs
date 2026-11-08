//! Scalars that can multiply or divide a store.
//!
//! Approved scalar types are [`i64`], [`crate::Fraction`], and (behind the
//! `decimal` feature) [`rust_decimal::Decimal`]. Integer multiplication by
//! `i64` is exact on every store's lattice, or [`crate::MoneyError::Overflow`].
//! A [`crate::Fraction`] or `Decimal` always takes a rounding mode on lattice
//! stores; on [`crate::Ratio`] the product stays exact until a limb overflows.
//!
//! [`ScalarFor`] is the public bound from the design. It carries no behavior.
//! Each scalar only exposes its factor; the store module multiplies.

use crate::error::MoneyError;
use crate::fraction::Fraction;
use crate::store::{Fixed, Minor, Ratio};

pub(crate) mod sealed {
    use super::Factor;
    use crate::error::MoneyError;

    pub trait Sealed {
        /// Magnitude of this scalar. `Err` only when a decimal scale does not fit.
        fn factor(self) -> Result<Factor, MoneyError>;
    }
}

/// Implemented for each supported scalar and store pair.
///
/// Callers do not implement this trait. The methods on [`crate::Money`] use it
/// as a bound. The trait is sealed and has no methods of its own.
pub trait ScalarFor<R: crate::store::Store>: Copy + sealed::Sealed {}

/// A scalar reduced to the inputs a store can multiply by.
#[doc(hidden)]
#[derive(Clone, Copy)]
pub enum Factor {
    /// `±mag/den` with `den > 0`.
    Ratio { neg: bool, mag: u128, den: u128 },
}

/// Swap numerator and denominator when dividing by the scalar.
pub(crate) fn orient(
    neg: bool,
    mag: u128,
    den: u128,
    div: bool,
) -> Result<(bool, u128, u128), MoneyError> {
    if div {
        if mag == 0 {
            return Err(MoneyError::DivisionByZero);
        }
        // `(raw) / (mag/den) = raw * den / mag`.
        Ok((neg, den, mag))
    } else {
        Ok((neg, mag, den))
    }
}

impl sealed::Sealed for i64 {
    fn factor(self) -> Result<Factor, MoneyError> {
        let n = i128::from(self);
        Ok(Factor::Ratio {
            neg: n < 0,
            mag: n.unsigned_abs(),
            den: 1,
        })
    }
}
impl ScalarFor<Minor<i64>> for i64 {}
impl ScalarFor<Minor<i128>> for i64 {}
impl<const SCALE: u8> ScalarFor<Fixed<i64, SCALE>> for i64 {}
impl<const SCALE: u8> ScalarFor<Fixed<i128, SCALE>> for i64 {}
impl ScalarFor<Ratio<i128>> for i64 {}
#[cfg(feature = "decimal")]
impl ScalarFor<crate::store::Dec> for i64 {}

impl sealed::Sealed for Fraction {
    fn factor(self) -> Result<Factor, MoneyError> {
        Ok(Factor::Ratio {
            neg: self.numerator() < 0,
            mag: self.numerator().unsigned_abs(),
            den: self.denominator(),
        })
    }
}
impl ScalarFor<Minor<i64>> for Fraction {}
impl ScalarFor<Minor<i128>> for Fraction {}
impl<const SCALE: u8> ScalarFor<Fixed<i64, SCALE>> for Fraction {}
impl<const SCALE: u8> ScalarFor<Fixed<i128, SCALE>> for Fraction {}
impl ScalarFor<Ratio<i128>> for Fraction {}
#[cfg(feature = "decimal")]
impl ScalarFor<crate::store::Dec> for Fraction {}

#[cfg(feature = "decimal")]
mod decimal_scalar {
    use rust_decimal::Decimal;

    use super::*;
    use crate::pow10::pow10_u128;

    impl sealed::Sealed for Decimal {
        fn factor(self) -> Result<Factor, MoneyError> {
            if self.is_zero() {
                return Ok(Factor::Ratio {
                    neg: false,
                    mag: 0,
                    den: 1,
                });
            }
            Ok(Factor::Ratio {
                neg: self.is_sign_negative(),
                mag: self.mantissa().unsigned_abs(),
                den: pow10_u128(self.scale())?,
            })
        }
    }
    impl ScalarFor<Minor<i64>> for Decimal {}
    impl ScalarFor<Minor<i128>> for Decimal {}
    impl<const SCALE: u8> ScalarFor<Fixed<i64, SCALE>> for Decimal {}
    impl<const SCALE: u8> ScalarFor<Fixed<i128, SCALE>> for Decimal {}
    impl ScalarFor<Ratio<i128>> for Decimal {}
    impl ScalarFor<crate::store::Dec> for Decimal {}
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::currency::CurrencyKind;
    use crate::money::Money;
    use crate::round::Round;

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
