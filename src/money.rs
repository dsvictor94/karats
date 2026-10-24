use std::marker::PhantomData;
use std::ops::{Add, Div, Mul, Sub};

use crate::{CurrencyKind, Mode, Money, Rounded};

/// Minor units via float, truncated toward zero ([`Rounded`]).
trait MinorFromFloat: Copy {
    fn to_float(self) -> f64;
    fn from_float(v: f64) -> Self;
}

impl MinorFromFloat for i32 {
    fn to_float(self) -> f64 {
        self as f64
    }

    fn from_float(v: f64) -> Self {
        v.trunc() as Self
    }
}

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

impl<C, T> Add for Money<C, Rounded<T>>
where
    C: CurrencyKind,
    Rounded<T>: Mode<Container = T>,
    T: Copy + Add<Output = T>,
{
    type Output = Self;

    fn add(self, rhs: Self) -> Self::Output {
        Self::from_minor_units(self.value + rhs.value)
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
        Self::from_minor_units(self.value - rhs.value)
    }
}

impl<C, T> Mul<i32> for Money<C, Rounded<T>>
where
    C: CurrencyKind,
    Rounded<T>: Mode<Container = T>,
    T: Copy + Mul<i32, Output = T>,
{
    type Output = Self;

    fn mul(self, rhs: i32) -> Self::Output {
        Self::from_minor_units(self.value * rhs)
    }
}

impl<C, T> Div<i32> for Money<C, Rounded<T>>
where
    C: CurrencyKind,
    Rounded<T>: Mode<Container = T>,
    T: Copy + Div<i32, Output = T>,
{
    type Output = Self;

    fn div(self, rhs: i32) -> Self::Output {
        Self::from_minor_units(self.value / rhs)
    }
}

impl<C, T> Mul<f64> for Money<C, Rounded<T>>
where
    C: CurrencyKind,
    Rounded<T>: Mode<Container = T>,
    T: MinorFromFloat,
{
    type Output = Self;

    fn mul(self, rhs: f64) -> Self::Output {
        Self::from_minor_units(T::from_float(self.value.to_float() * rhs))
    }
}

impl<C, T> Div<f64> for Money<C, Rounded<T>>
where
    C: CurrencyKind,
    Rounded<T>: Mode<Container = T>,
    T: MinorFromFloat,
{
    type Output = Self;

    fn div(self, rhs: f64) -> Self::Output {
        Self::from_minor_units(T::from_float(self.value.to_float() / rhs))
    }
}

impl<C, T> Mul<f32> for Money<C, Rounded<T>>
where
    C: CurrencyKind,
    Rounded<T>: Mode<Container = T>,
    T: MinorFromFloat,
{
    type Output = Self;

    fn mul(self, rhs: f32) -> Self::Output {
        self * rhs as f64
    }
}

impl<C, T> Div<f32> for Money<C, Rounded<T>>
where
    C: CurrencyKind,
    Rounded<T>: Mode<Container = T>,
    T: MinorFromFloat,
{
    type Output = Self;

    fn div(self, rhs: f32) -> Self::Output {
        self / rhs as f64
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
    fn add_and_sub_minor_units() {
        let a = Money::<Usd, Rounded<i32>>::from_minor_units(100);
        let b = Money::<Usd, Rounded<i32>>::from_minor_units(40);
        assert_eq!((a + b).minor_units(), 140);
        assert_eq!((a - b).minor_units(), 60);
    }

    #[test]
    fn mul_and_div_by_scalar() {
        let price = Money::<Usd, Rounded<i32>>::from_minor_units(199);
        assert_eq!((price * 3).minor_units(), 597);
        assert_eq!((price / 2).minor_units(), 99);
    }

    #[test]
    fn mul_and_div_by_float_rounds_toward_zero() {
        let price = Money::<Usd, Rounded<i32>>::from_minor_units(199);
        assert_eq!((price * 0.5_f64).minor_units(), 99);
        assert_eq!((price * 0.5_f32).minor_units(), 99);

        let negative = Money::<Usd, Rounded<i32>>::from_minor_units(-199);
        assert_eq!((negative * 0.5_f64).minor_units(), -99);

        let hundred = Money::<Usd, Rounded<i32>>::from_minor_units(100);
        assert_eq!((hundred / 2.5_f64).minor_units(), 40);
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
