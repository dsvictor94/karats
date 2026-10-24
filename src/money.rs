use std::marker::PhantomData;

use crate::{CurrencyKind, Money, Rounded};

impl<C: CurrencyKind> Money<C, Rounded<i32>> {
    /// Amount already expressed in minor units (no rounding applied).
    pub const fn from_minor_units(minor: i32) -> Self {
        Self {
            value: minor,
            currency: PhantomData,
        }
    }

    /// Minor-unit amount stored in this value.
    pub const fn minor_units(&self) -> i32 {
        self.value
    }

    /// Builds from a major-unit floating-point amount, scaling by `10^minor_unit_digits`
    /// and rounding toward zero before storage.
    pub fn from_major_units(amount: f64, minor_unit_digits: u8) -> Self {
        let factor = 10_f64.powi(minor_unit_digits as i32);
        let minor = (amount * factor).trunc();
        Self::from_minor_units(minor as i32)
    }
}

impl<C: CurrencyKind> Copy for Money<C, Rounded<i32>> {}

impl<C: CurrencyKind> Clone for Money<C, Rounded<i32>> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<C: CurrencyKind> PartialEq for Money<C, Rounded<i32>> {
    fn eq(&self, other: &Self) -> bool {
        self.value == other.value
    }
}

impl<C: CurrencyKind> Eq for Money<C, Rounded<i32>> {}

impl<C: CurrencyKind> std::fmt::Debug for Money<C, Rounded<i32>> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Money")
            .field("minor_units", &self.value)
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::CurrencyKind;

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
}
