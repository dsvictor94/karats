//! Storage formats. Users do not implement [`Store`].

use core::fmt;

use crate::error::MoneyError;
use crate::round::Round;

pub(crate) mod fixed;
pub(crate) mod minor;
pub(crate) mod ratio;

#[cfg(feature = "decimal")]
mod decimal;

pub use fixed::Fixed;
pub use minor::Minor;
pub use ratio::{Ratio, RatioParts};

#[cfg(feature = "decimal")]
pub use decimal::Dec;

mod sealed {
    pub trait Sealed {}
}

/// How an amount is stored. The raw value is the only word inside [`crate::Money`].
pub trait Store: Copy + sealed::Sealed {
    type Raw: Copy;
}

/// Zero and addition for [`crate::AnyMoney::checked_sum`]. One generic function
/// keeps `AnyMoney::checked_sum(currency, iter)` inferring the store from the
/// iterator. The arithmetic itself stays in each store module.
#[doc(hidden)]
pub trait SumRaw: Store {
    fn zero_raw() -> Self::Raw;
    fn add_raw(a: Self::Raw, b: Self::Raw) -> Result<Self::Raw, crate::error::MoneyError>;
}

/// Formatting hook for [`crate::CurrencyGuard::format_minor`], which is generic
/// over the store. Each store writes its own digits; this is not an arithmetic
/// layer.
#[doc(hidden)]
pub trait WriteAmount: Store {
    fn write_amount(raw: Self::Raw, currency_scale: u8, f: &mut fmt::Formatter<'_>) -> fmt::Result;
}

pub(crate) fn rescale_int(
    value: i128,
    from: u32,
    to: u32,
    round: Round,
) -> Result<i128, MoneyError> {
    use crate::round::round_div_u256;
    use crate::wide::{U256, mul_u128, pow10};

    if from == to || value == 0 {
        return Ok(value);
    }
    let neg = value < 0;
    let mag = value.unsigned_abs();
    if to > from {
        let exp = to - from;
        // `10^39` already exceeds `i128::MAX`, so a nonzero product cannot fit.
        if exp > 38 {
            return Err(MoneyError::Overflow);
        }
        let factor = pow10(exp)?;
        let prod = mul_u128(mag, factor.lo);
        crate::wide::fit_i128(neg, prod)
    } else {
        let exp = from - to;
        if exp > 77 {
            // `|value| < 10^exp / 2`, so the quotient is 0 and the remainder is
            // nonzero and below half. `1/4` has that same rounding decision.
            return round_div_u256(U256::from_u128(1), U256::from_u128(4), neg, round);
        }
        let factor = pow10(exp)?;
        round_div_u256(U256::from_u128(mag), factor, neg, round)
    }
}

pub(crate) fn fit_width(value: i128, into_i64: bool) -> Result<i128, MoneyError> {
    if into_i64 {
        i64::try_from(value)
            .map(i128::from)
            .map_err(|_| MoneyError::Overflow)
    } else {
        Ok(value)
    }
}

/// `cast`, `to_minor`, `to_fixed`, `to_ratio`, and `checked_eq_value` for one store.
///
/// The destination is still chosen by [`crate::cast::CastFrom`]. The methods
/// themselves are inherent on each concrete `Money` and `AnyMoney`.
macro_rules! impl_store_cast {
    ([$($gen:tt)*] $store:ty) => {
        impl<C: crate::currency::StaticCurrency, $($gen)*> crate::money::Money<C, $store> {
            pub fn cast<R2>(
                self,
                round: crate::round::Round,
            ) -> Result<crate::money::Money<C, R2>, crate::error::MoneyError>
            where
                R2: crate::store::Store + crate::cast::CastFrom<$store>,
            {
                R2::cast_from(self.minor_units(), C::INFO.scale(), round)
                    .map(crate::money::Money::from_raw)
            }

            pub fn to_minor<I>(
                self,
                round: crate::round::Round,
            ) -> Result<crate::money::Money<C, crate::store::Minor<I>>, crate::error::MoneyError>
            where
                crate::store::Minor<I>: crate::store::Store + crate::cast::CastFrom<$store>,
            {
                self.cast(round)
            }

            pub fn to_fixed<I, const SCALE: u8>(
                self,
                round: crate::round::Round,
            ) -> Result<
                crate::money::Money<C, crate::store::Fixed<I, SCALE>>,
                crate::error::MoneyError,
            >
            where
                crate::store::Fixed<I, SCALE>: crate::store::Store + crate::cast::CastFrom<$store>,
            {
                self.cast(round)
            }

            pub fn to_ratio(
                self,
            ) -> Result<crate::money::Money<C, crate::store::Ratio<i128>>, crate::error::MoneyError>
            where
                crate::store::Ratio<i128>: crate::cast::CastFrom<$store>,
            {
                self.cast(crate::round::Round::Unnecessary)
            }

            pub fn checked_eq_value<R2>(
                self,
                other: crate::money::Money<C, R2>,
            ) -> Result<bool, crate::error::MoneyError>
            where
                R2: crate::store::Store,
                crate::store::Ratio<i128>:
                    crate::cast::CastFrom<$store> + crate::cast::CastFrom<R2>,
            {
                let scale = C::INFO.scale();
                let left =
                    <crate::store::Ratio<i128> as crate::cast::CastFrom<$store>>::cast_from(
                        self.minor_units(),
                        scale,
                        crate::round::Round::Unnecessary,
                    )?;
                let right =
                    <crate::store::Ratio<i128> as crate::cast::CastFrom<R2>>::cast_from(
                        other.minor_units(),
                        scale,
                        crate::round::Round::Unnecessary,
                    )?;
                Ok(crate::store::ratio::same_value(left, right))
            }
        }

        impl<'a, $($gen)*> crate::money::AnyMoney<'a, $store> {
            pub fn cast<R2>(
                &self,
                round: crate::round::Round,
            ) -> Result<crate::money::AnyMoney<'a, R2>, crate::error::MoneyError>
            where
                R2: crate::store::Store + crate::cast::CastFrom<$store>,
            {
                R2::cast_from(*self.container(), self.currency().scale(), round).map(|raw| {
                    crate::money::AnyMoney::new(self.currency(), raw)
                })
            }
        }
    };
}

macro_rules! impl_money_mul {
    ({$($gen:tt)*} $ty:ty; $int:ty) => {
        impl<$($gen)*> core::ops::Mul<$int> for $ty {
            type Output = Self;
            fn mul(self, rhs: $int) -> Self {
                self.checked_mul_exact(rhs)
                    .expect("money multiplication overflowed")
            }
        }
        impl<$($gen)*> core::ops::Mul<$ty> for $int {
            type Output = $ty;
            fn mul(self, rhs: $ty) -> $ty {
                rhs.checked_mul_exact(self)
                    .expect("money multiplication overflowed")
            }
        }
    };
}

macro_rules! impl_money_ops {
    ({$($gen:tt)*} $ty:ty) => {
        impl<$($gen)*> core::ops::Add for $ty {
            type Output = Self;
            fn add(self, rhs: Self) -> Self {
                self.checked_add(rhs).expect("money addition overflowed")
            }
        }
        impl<$($gen)*> core::ops::Sub for $ty {
            type Output = Self;
            fn sub(self, rhs: Self) -> Self {
                self.checked_sub(rhs).expect("money subtraction overflowed")
            }
        }
        impl<$($gen)*> core::ops::Neg for $ty {
            type Output = Self;
            fn neg(self) -> Self {
                self.checked_neg().expect("money negation overflowed")
            }
        }
        impl<$($gen)*> core::ops::Div for $ty {
            type Output = crate::fraction::Fraction;
            fn div(self, rhs: Self) -> crate::fraction::Fraction {
                self.checked_ratio(rhs).expect("money division failed")
            }
        }
        $crate::store::impl_money_mul!({$($gen)*} $ty; i8);
        $crate::store::impl_money_mul!({$($gen)*} $ty; i16);
        $crate::store::impl_money_mul!({$($gen)*} $ty; i32);
        $crate::store::impl_money_mul!({$($gen)*} $ty; i64);
        $crate::store::impl_money_mul!({$($gen)*} $ty; i128);
        $crate::store::impl_money_mul!({$($gen)*} $ty; isize);
        $crate::store::impl_money_mul!({$($gen)*} $ty; u8);
        $crate::store::impl_money_mul!({$($gen)*} $ty; u16);
        $crate::store::impl_money_mul!({$($gen)*} $ty; u32);
        $crate::store::impl_money_mul!({$($gen)*} $ty; u64);
        $crate::store::impl_money_mul!({$($gen)*} $ty; u128);
        $crate::store::impl_money_mul!({$($gen)*} $ty; usize);
    };
}

pub(crate) use impl_money_mul;
pub(crate) use impl_money_ops;
pub(crate) use impl_store_cast;
