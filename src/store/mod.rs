//! Storage formats. Users do not implement [`Store`].

pub(crate) mod fixed;
pub(crate) mod minor;

#[cfg(feature = "decimal")]
pub(crate) mod decimal;

pub use fixed::Fixed;
pub use minor::Minor;

#[cfg(feature = "decimal")]
pub use decimal::Dec;

mod sealed {
    pub trait Sealed {}
}

/// How an amount is stored. The raw value is the only word inside [`crate::Money`].
pub trait Store: Copy + sealed::Sealed {
    type Raw: Copy;
    /// Store-specific compile-time validation; [`Fixed`](Fixed) checks [`SCALE`](Fixed).
    const SCALE_CHECK: () = ();
}
