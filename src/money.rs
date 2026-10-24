use std::marker::PhantomData;

use crate::{CurrencyKind, Mode, Money, Rounded};

impl<C, T> Money<C, Rounded<T>>
where
    C: CurrencyKind,
    Rounded<T>: Mode<Container = T>,
    T: Copy,
{
    /// Amount already expressed in minor units (no rounding applied).
    pub const fn from_minor_units(minor: T) -> Self {
        Self {
            value: minor,
            currency: PhantomData,
        }
    }

    /// Minor-unit amount stored in this value.
    pub const fn minor_units(&self) -> T {
        self.value
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::CurrencyKind;

    #[derive(Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
    struct Usd;
    impl CurrencyKind for Usd {}

    #[test]
    fn from_minor_units_is_exact() {
        let m = Money::<Usd, Rounded<i32>>::from_minor_units(42);
        assert_eq!(m.minor_units(), 42);
    }

    #[test]
    fn debug_includes_value_and_currency() {
        let m = Money::<Usd, Rounded<i32>>::from_minor_units(42);
        let s = format!("{m:?}");
        assert!(s.contains("42"));
        assert!(s.contains("Usd"));
    }

    #[test]
    fn orders_by_minor_units() {
        let low = Money::<Usd, Rounded<i32>>::from_minor_units(10);
        let high = Money::<Usd, Rounded<i32>>::from_minor_units(99);
        assert!(low < high);
        assert_eq!(low.cmp(&high), std::cmp::Ordering::Less);
    }

    #[test]
    fn hashes_equal_amounts() {
        use std::collections::hash_map::DefaultHasher;
        use std::hash::{Hash, Hasher};

        let a = Money::<Usd, Rounded<i32>>::from_minor_units(100);
        let b = Money::<Usd, Rounded<i32>>::from_minor_units(100);

        let mut hasher_a = DefaultHasher::new();
        let mut hasher_b = DefaultHasher::new();
        a.hash(&mut hasher_a);
        b.hash(&mut hasher_b);
        assert_eq!(hasher_a.finish(), hasher_b.finish());
    }
}
