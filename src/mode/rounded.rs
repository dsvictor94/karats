//! [`Rounded`] amounts are whole minor units.
//!
//! Accessors and arithmetic are generic over the container and over
//! [`CurrencyKind`](crate::CurrencyKind), so they apply to static markers and
//! to branded amounts. Supporting another integer width is a [`Mode`] impl for
//! `Rounded<NewWidth>`.

use std::marker::PhantomData;
use std::ops::{Add, Sub};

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

impl<C, T> Add for Money<C, Rounded<T>>
where
    C: CurrencyKind,
    Rounded<T>: Mode<Container = T>,
    T: Copy + Add<Output = T>,
{
    type Output = Self;

    fn add(self, rhs: Self) -> Self::Output {
        Self::from_container(self.into_container() + rhs.into_container())
    }
}

impl<C, T> Sub for Money<C, Rounded<T>>
where
    C: CurrencyKind,
    Rounded<T>: Mode<Container = T>,
    T: Copy + Sub<Output = T>,
{
    type Output = Self;

    fn sub(self, rhs: Self) -> Self::Output {
        Self::from_container(self.into_container() - rhs.into_container())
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

    #[test]
    fn adds_and_subtracts_minor_units() {
        let left = Money::<Usd, Rounded<i32>>::from_minor_units(100);
        let right = Money::<Usd, Rounded<i32>>::from_minor_units(40);
        assert_eq!((left + right).minor_units(), 140);
        assert_eq!((left - right).minor_units(), 60);
    }
}
