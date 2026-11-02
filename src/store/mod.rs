//! Storage formats. Users do not implement [`Store`].

use core::fmt;

use crate::error::MoneyError;
use crate::fraction::Fraction;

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

#[doc(hidden)]
pub trait StoreOps: Store {
    fn zero() -> Self::Raw;
    fn add(a: Self::Raw, b: Self::Raw) -> Result<Self::Raw, MoneyError>;
    fn sub(a: Self::Raw, b: Self::Raw) -> Result<Self::Raw, MoneyError>;
    fn neg(a: Self::Raw) -> Result<Self::Raw, MoneyError>;
    fn rem(a: Self::Raw, b: Self::Raw) -> Result<Self::Raw, MoneyError>;
    fn ratio(a: Self::Raw, b: Self::Raw) -> Result<Fraction, MoneyError>;
    fn write_amount(raw: Self::Raw, currency_scale: u8, f: &mut fmt::Formatter<'_>) -> fmt::Result;
    fn eq_value_ratio(raw: Self::Raw, currency_scale: u8) -> Result<(i128, u128), MoneyError>;
    fn is_zero(raw: Self::Raw) -> bool;
    fn signum(raw: Self::Raw) -> i8;
    fn abs(raw: Self::Raw) -> Result<Self::Raw, MoneyError>;
}
