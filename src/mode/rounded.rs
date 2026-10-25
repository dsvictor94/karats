//! [`Rounded`] amounts are whole minor units.
//!
//! The accessors below are generic over the container. The add and subtract
//! impls in `src/ops` are too. Supporting another integer width is a [`Mode`]
//! impl for `Rounded<NewWidth>`; those operations then apply unchanged.

use std::marker::PhantomData;

use super::Mode;
use crate::currency::CurrencyKind;
use crate::money::Money;

/// Rounding toward zero; amounts are stored as whole minor units in `T` ([`Mode::Container`]).
///
/// [`Mode`] is implemented only for `i32` storage today.
///
/// When converting from fractional values, rounding is **toward zero** (truncation):
/// `1.9` becomes `1`, and `-1.9` becomes `-1`.
#[derive(Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Rounded<T>(PhantomData<T>);

impl Mode for Rounded<i32> {
    type Container = i32;
}

impl<C, T> Money<C, Rounded<T>>
where
    C: CurrencyKind,
    Rounded<T>: Mode<Container = T>,
    T: Copy,
{
    /// Amount already expressed in minor units (no rounding applied).
    pub const fn from_minor_units(minor: T) -> Self {
        Self::from_container(minor)
    }

    /// Minor-unit amount stored in this value.
    pub const fn minor_units(&self) -> T {
        self.container()
    }
}

#[cfg(test)]
mod tests {
    use super::Mode;
    use crate::{CurrencyKind, Money, Rounded};

    fn assert_container<M: Mode<Container = i32>>() {}

    #[derive(Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
    struct Usd;
    impl CurrencyKind for Usd {}

    #[test]
    fn rounded_i32_stores_minor_units() {
        assert_container::<Rounded<i32>>();
    }

    #[test]
    fn from_minor_units_is_exact() {
        let amount = Money::<Usd, Rounded<i32>>::from_minor_units(42);
        assert_eq!(amount.minor_units(), 42);
        assert_eq!(amount.into_container(), 42);
    }
}
