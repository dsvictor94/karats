//! Storage and rounding strategies for [`Money`](crate::Money).
//!
//! # Adding a mode
//!
//! Add a sibling module and implement [`Mode`]. Put that mode's constructors,
//! accessors, and arithmetic in the same file. Build values with `Money`'s
//! crate-private `from_container`. Bound the currency parameter on
//! [`CurrencyKind`](crate::CurrencyKind) so the mode works for static markers
//! and for branded amounts.
//!
//! [`Rounded`] stores whole minor units. Its arithmetic is generic over the
//! container, so another integer width is a new [`Mode`] impl for
//! `Rounded<NewWidth>`.

use std::hash::Hash;

mod rounded;

pub use rounded::Rounded;

/// How amounts are rounded and the raw type used to store them (e.g. minor units in `i32`).
///
/// Each implementor is one strategy (such as [`Rounded`]) plus its [`Mode::Container`].
/// Implement this trait in the mode's own file, together with the arithmetic
/// that strategy supports. [`Money`](crate::Money) stays independent of any one
/// strategy.
pub trait Mode {
    type Container: Copy + PartialEq + Eq + PartialOrd + Ord + Hash;
}
