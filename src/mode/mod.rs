//! Storage and rounding strategies for [`Money`](crate::Money).
//!
//! # Adding a mode
//!
//! 1. Add a sibling module and implement [`Mode`].
//! 2. Put that mode's constructors and accessors in the same file. Build values
//!    with `Money`'s crate-private `from_container`.
//! 3. Implement each math operation the mode supports under `src/ops`.
//!
//! [`Rounded`] stores whole minor units. Its arithmetic is generic over the
//! container, so another integer width is a new [`Mode`] impl for
//! `Rounded<NewWidth>`, not a new operation.

use std::hash::Hash;

mod rounded;

pub use rounded::Rounded;

/// How amounts are rounded and the raw type used to store them (e.g. minor units in `i32`).
///
/// Each implementor is one strategy (such as [`Rounded`]) plus its [`Mode::Container`].
/// Implement this trait for a new storage or rounding strategy. Arithmetic is
/// implemented separately, per mode, so [`Money`](crate::Money) itself stays
/// independent of any one strategy.
pub trait Mode {
    type Container: Copy + PartialEq + Eq + PartialOrd + Ord + Hash;
}
