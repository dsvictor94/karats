//! Storage formats. Users do not implement [`Store`].

pub(crate) mod fixed;
pub(crate) mod minor;

#[cfg(feature = "rational")]
pub(crate) mod dense;

#[cfg(feature = "decimal")]
pub(crate) mod decimal;

pub use fixed::Fixed;
pub use minor::Minor;

#[cfg(feature = "rational")]
pub use dense::{Dense, ratio};
#[cfg(feature = "rational")]
pub use num_rational::Ratio;

#[cfg(feature = "decimal")]
pub use decimal::Dec;

mod sealed {
    pub trait Sealed {}
}

/// How an amount is stored. The raw value is the only word inside [`crate::Money`].
pub trait Store: Copy + sealed::Sealed {
    type Raw: Copy;
}
