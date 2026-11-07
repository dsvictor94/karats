//! Storage formats. Users do not implement [`Store`].

pub(crate) mod fixed;
pub(crate) mod minor;
pub(crate) mod ratio;

#[cfg(feature = "decimal")]
pub(crate) mod decimal;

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
