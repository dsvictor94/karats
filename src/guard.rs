//! Bind one runtime [`Currency`](crate::Currency) to a unique type so
//! [`Money`](crate::Money) can name that currency.
//!
//! Methods that need the currency's code or scale take the branded amount and
//! call the same [`Currency`](crate::Currency) behavior as the static methods
//! on [`Money`](crate::Money).

use generativity::{Guard, Id};

use crate::currency::{Currency, CurrencyKind};
use crate::mode::Mode;
use crate::money::{AnyMoney, Money};

/// Currency marker tied to a unique [`CurrencyGuard`] brand.
#[derive(Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct BrandedCurrency<'id> {
    _brand: Id<'id>,
}

impl CurrencyKind for BrandedCurrency<'_> {}

/// [`CurrencyGuard::try_bind`] failed because [`AnyMoney`] did not match the guard's currency.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CurrencyMismatch;

/// Binds one runtime [`Currency`] to a unique brand for typed [`Money`].
pub struct CurrencyGuard<'id, 'a> {
    currency: &'a Currency<'a>,
    _brand: Id<'id>,
}

impl<'id, 'a> CurrencyGuard<'id, 'a> {
    /// Consumes the unique guard, binding its brand to one currency.
    pub fn new(currency: &'a Currency<'a>, guard: Guard<'id>) -> Self {
        Self {
            currency,
            _brand: guard.into(),
        }
    }

    pub fn currency(&self) -> &'a Currency<'a> {
        self.currency
    }

    /// Amount already expressed in minor units (no rounding applied).
    pub fn from_minor_units<M: Mode>(&self, minor: M::Container) -> Money<BrandedCurrency<'id>, M> {
        Money::from_container(minor)
    }

    /// Validates currency identity once, then attaches the brand.
    pub fn try_bind<M: Mode>(
        &self,
        money: AnyMoney<'_, M>,
    ) -> Result<Money<BrandedCurrency<'id>, M>, CurrencyMismatch> {
        if money.currency() != self.currency {
            return Err(CurrencyMismatch);
        }

        Ok(self.from_minor_units(money.into_container()))
    }

    /// Only money carrying this guard's brand is accepted.
    pub fn into_any<M: Mode>(&self, money: Money<BrandedCurrency<'id>, M>) -> AnyMoney<'a, M> {
        AnyMoney::new(self.currency, money.into_container())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{AnyMoney, Currency, Rounded};

    #[test]
    fn from_minor_units_builds_branded_money() {
        let usd = Currency::new("USD", 2);
        generativity::make_guard!(guard);
        let binding = CurrencyGuard::new(&usd, guard);

        let typed = binding.from_minor_units::<Rounded<i32>>(199);
        assert_eq!(typed.minor_units(), 199);
    }

    #[test]
    fn try_bind_matches_currency() {
        let usd = Currency::new("USD", 2);
        generativity::make_guard!(guard);
        let binding = CurrencyGuard::new(&usd, guard);

        let any = AnyMoney::<Rounded<i32>>::new(&usd, 199);
        let typed = binding.try_bind(any).unwrap();
        assert_eq!(typed.minor_units(), 199);

        let back = binding.into_any(typed);
        assert_eq!(back.currency(), &usd);
        assert_eq!(back.into_container(), 199);
    }

    #[test]
    fn try_bind_rejects_mismatch() {
        let usd = Currency::new("USD", 2);
        let eur = Currency::new("EUR", 2);
        generativity::make_guard!(guard);
        let binding = CurrencyGuard::new(&usd, guard);

        let any = AnyMoney::<Rounded<i32>>::new(&eur, 100);
        assert!(binding.try_bind(any).is_err());
    }
}
