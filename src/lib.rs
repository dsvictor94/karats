use std::any::type_name;
use std::cmp::{Eq, Ord, PartialEq, PartialOrd};
use std::hash::Hash;
use std::marker::PhantomData;

mod mode;
mod money;

pub use mode::Rounded;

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

#[repr(transparent)]
#[derive(Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Money<C: CurrencyKind, M: Mode> {
    value: M::Container,
    currency: PhantomData<C>,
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
