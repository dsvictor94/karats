use std::any::type_name;
use std::cmp::{Eq, Ord, PartialEq, PartialOrd};
use std::hash::Hash;
use std::marker::PhantomData;

mod brand;
#[macro_use]
mod macros;
mod mode;
mod money;
mod registry;

pub use brand::{BrandedCurrency, CurrencyGuard};
pub use mode::Rounded;
pub use registry::{currency_by_code, registered_currencies, RegisteredCurrency};

/// How amounts are rounded and the raw type used to store them (e.g. minor units in `i32`).
///
/// Each implementor is one strategy (such as [`Rounded`]) plus its [`Mode::Container`].
pub trait Mode {
    type Container: Copy + PartialEq + Eq + PartialOrd + Ord + Hash;
}

pub trait CurrencyKind {}

/// Compile-time currency metadata (`INFO`) for a [`CurrencyKind`] marker type.
pub trait StaticCurrency: CurrencyKind {
    const INFO: Currency<'static>;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Currency<'a> {
    code: &'a str,
    minor_units: u8,
}

impl<'a> Currency<'a> {
    pub const fn new(code: &'a str, minor_units: u8) -> Self {
        Self {
            code,
            minor_units,
        }
    }

    pub const fn code(self) -> &'a str {
        self.code
    }

    pub const fn minor_units(self) -> u8 {
        self.minor_units
    }
}

/// [`CurrencyGuard::try_bind`] failed because [`AnyMoney`] did not match the guard's currency.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CurrencyMismatch;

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
    <M as Mode>::Container: Copy,
{
    pub(crate) const fn with_container(value: M::Container) -> Self {
        Self {
            value,
            currency: PhantomData,
        }
    }

    pub const fn into_container(self) -> M::Container {
        self.value
    }
}

impl<C, M> std::fmt::Debug for Money<C, M>
where
    C: CurrencyKind,
    M: Mode,
    <M as Mode>::Container: std::fmt::Debug,
{
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Money")
            .field("value", &self.value)
            .field("currency", &type_name::<C>())
            .finish()
    }
}

pub struct AnyMoney<'a, M: Mode> {
    value: M::Container,
    currency: &'a Currency<'a>,
}

impl<'a, M: Mode> AnyMoney<'a, M>
where
    <M as Mode>::Container: Copy,
{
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
