//! Scalars that can multiply or divide a store.
//!
//! Integer multiplication is exact on the store's lattice. A [`crate::Fraction`]
//! always takes a rounding mode. `f64` is not a scalar; see [`crate::approx`]
//! when the `approx` feature is enabled.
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
    /// Finite binary float. Only [`crate::approx::ApproxF64`] produces this.
    #[cfg(feature = "approx")]
    Approx(f64),
}

pub(crate) fn factor_i128(n: i128) -> Factor {
    Factor::Ratio {
        neg: n < 0,
        mag: n.unsigned_abs(),
        den: 1,
    }
}

pub(crate) fn factor_u128(n: u128) -> Factor {
    Factor::Ratio {
        neg: false,
        mag: n,
        den: 1,
    }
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

macro_rules! impl_scalar_for {
    ($ty:ty) => {
        impl ScalarFor<Minor<i64>> for $ty {}
        impl ScalarFor<Minor<i128>> for $ty {}
        impl<const SCALE: u8> ScalarFor<Fixed<i64, SCALE>> for $ty {}
        impl<const SCALE: u8> ScalarFor<Fixed<i128, SCALE>> for $ty {}
        impl ScalarFor<Ratio<i128>> for $ty {}
        #[cfg(feature = "decimal")]
        impl ScalarFor<crate::store::Dec> for $ty {}
    };
}

macro_rules! impl_signed {
    ($($ty:ty),+) => {$(
        impl sealed::Sealed for $ty {
            fn factor(self) -> Result<Factor, MoneyError> {
                Ok(factor_i128(i128::from(self)))
            }
        }
        impl_scalar_for!($ty);
    )+};
}

macro_rules! impl_unsigned {
    ($($ty:ty),+) => {$(
        impl sealed::Sealed for $ty {
            fn factor(self) -> Result<Factor, MoneyError> {
                Ok(factor_u128(u128::from(self)))
            }
        }
        impl_scalar_for!($ty);
    )+};
}

impl_signed!(i8, i16, i32, i64, i128);
impl_unsigned!(u8, u16, u32, u64, u128);

impl sealed::Sealed for isize {
    fn factor(self) -> Result<Factor, MoneyError> {
        Ok(factor_i128(self as i128))
    }
}
impl_scalar_for!(isize);

impl sealed::Sealed for usize {
    fn factor(self) -> Result<Factor, MoneyError> {
        Ok(factor_u128(self as u128))
    }
}
impl_scalar_for!(usize);

impl sealed::Sealed for Fraction {
    fn factor(self) -> Result<Factor, MoneyError> {
        Ok(Factor::Ratio {
            neg: self.numerator() < 0,
            mag: self.numerator().unsigned_abs(),
            den: self.denominator(),
        })
    }
}
impl_scalar_for!(Fraction);

#[cfg(feature = "decimal")]
mod decimal_scalar {
    use rust_decimal::Decimal;

    use super::*;
    use crate::wide::pow10_u128;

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
    impl_scalar_for!(Decimal);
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
