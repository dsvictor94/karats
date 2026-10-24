use std::marker::PhantomData;

use crate::{CurrencyKind, Mode, Money, Rounded};

/// Converts a major-unit float into minor units (toward zero), for [`Money::from_major_units`].
trait FromScaledMajor {
    fn from_scaled_major(amount: f64, minor_unit_digits: u8) -> Self;
}

impl FromScaledMajor for i32 {
    fn from_scaled_major(amount: f64, minor_unit_digits: u8) -> Self {
        let factor = 10_f64.powi(minor_unit_digits as i32);
        (amount * factor).trunc() as Self
    }
}

impl<C, T> Money<C, Rounded<T>>
where
    C: CurrencyKind,
    Rounded<T>: Mode<Container = T>,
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

impl<C, T> Money<C, Rounded<T>>
where
    C: CurrencyKind,
    Rounded<T>: Mode<Container = T>,
    T: FromScaledMajor,
{
    /// Builds from a major-unit floating-point amount, scaling by `10^minor_unit_digits`
    /// and rounding toward zero before storage.
    pub fn from_major_units(amount: f64, minor_unit_digits: u8) -> Self {
        Self::from_minor_units(T::from_scaled_major(amount, minor_unit_digits))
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
    fn from_major_units_rounds_toward_zero() {
        let m = Money::<Usd, Rounded<i32>>::from_major_units(1.99, 2);
        assert_eq!(m.minor_units(), 199);

        let m = Money::<Usd, Rounded<i32>>::from_major_units(1.999, 2);
        assert_eq!(m.minor_units(), 199);

        let m = Money::<Usd, Rounded<i32>>::from_major_units(-1.999, 2);
        assert_eq!(m.minor_units(), -199);
    }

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
