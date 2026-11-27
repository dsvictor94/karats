//! Storage formats. Users do not implement [`Store`].

pub(crate) mod capability;
pub(crate) mod fixed;
pub(crate) mod minor;

#[cfg(feature = "decimal")]
pub(crate) mod decimal;

pub use fixed::Fixed;
pub use minor::Minor;

#[cfg(feature = "decimal")]
pub use decimal::Dec;

pub(crate) mod sealed {
    pub trait Sealed {
        const SCALE_CHECK: () = ();
    }
}

/// How an amount is stored. The raw value is the only word inside [`crate::Money`].
pub trait Store: Copy + sealed::Sealed {
    type Raw: Copy;
}
