//! Amounts of a currency.
//!
//! [`Money`] stores a [`Mode`](crate::Mode) container and a type-level currency.
//! [`AnyMoney`] stores the same container plus a runtime
//! [`Currency`](crate::Currency).
//!
//! Methods that need the currency's code or scale, and apply to every static
//! marker, are implemented on [`Money`] here. They read
//! [`StaticCurrency::INFO`](crate::StaticCurrency::INFO) and call the behavior
//! on [`Currency`](crate::Currency). The branded counterparts live on
//! [`CurrencyGuard`](crate::CurrencyGuard). Mode arithmetic lives with the mode.

use std::any::type_name;
use std::marker::PhantomData;

use crate::currency::{Currency, CurrencyKind};
use crate::mode::Mode;

/// An amount in currency `C` stored under mode `M`.
#[repr(transparent)]
#[derive(Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Money<C: CurrencyKind, M: Mode> {
    value: M::Container,
    currency: PhantomData<C>,
}

impl<C, M> Money<C, M>
where
    C: CurrencyKind,
    M: Mode,
{
    /// Stored amount produced by a mode or an operation.
    pub(crate) const fn from_container(value: M::Container) -> Self {
        Self {
            value,
            currency: PhantomData,
        }
    }

    pub(crate) const fn container(&self) -> M::Container {
        self.value
    }

    pub const fn into_container(self) -> M::Container {
        self.value
    }
}

impl<C, M> std::fmt::Debug for Money<C, M>
where
    C: CurrencyKind,
    M: Mode,
    M::Container: std::fmt::Debug,
{
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Money")
            .field("value", &self.value)
            .field("currency", &type_name::<C>())
            .finish()
    }
}

/// An amount stored under mode `M` whose currency is chosen at runtime.
pub struct AnyMoney<'a, M: Mode> {
    value: M::Container,
    currency: &'a Currency<'a>,
}

impl<'a, M: Mode> AnyMoney<'a, M> {
    pub const fn new(currency: &'a Currency<'a>, value: M::Container) -> Self {
        Self { value, currency }
    }

    pub const fn currency(&self) -> &'a Currency<'a> {
        self.currency
    }

    pub const fn into_container(self) -> M::Container {
        self.value
    }
}

#[cfg(test)]
mod tests {
    use crate::{CurrencyKind, Money, Rounded};

    #[derive(Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
    struct Usd;
    impl CurrencyKind for Usd {}

    #[test]
    fn debug_includes_value_and_currency() {
        let amount = Money::<Usd, Rounded<i32>>::from_minor_units(42);
        let rendered = format!("{amount:?}");
        assert!(rendered.contains("42"));
        assert!(rendered.contains("Usd"));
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

        let left = Money::<Usd, Rounded<i32>>::from_minor_units(100);
        let right = Money::<Usd, Rounded<i32>>::from_minor_units(100);

        let mut hasher_left = DefaultHasher::new();
        let mut hasher_right = DefaultHasher::new();
        left.hash(&mut hasher_left);
        right.hash(&mut hasher_right);
        assert_eq!(hasher_left.finish(), hasher_right.finish());
    }
}
