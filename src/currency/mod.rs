//! Currency identity.
//!
//! [`Currency`] is runtime metadata: a code and a minor-unit scale.
//! [`CurrencyKind`] is the type parameter on [`Money`](crate::Money). A static
//! marker from [`define_currency`](crate::define_currency) implements
//! [`StaticCurrency`]. A runtime value is attached to [`Money`](crate::Money)
//! through [`crate::CurrencyGuard`] instead.

mod define;
mod registry;

pub use registry::{currency_by_code, registered_currencies, RegisteredCurrency};

/// Type-level currency used as a parameter of [`Money`](crate::Money).
pub trait CurrencyKind {}

/// Compile-time currency metadata (`INFO`) for a [`CurrencyKind`] marker type.
pub trait StaticCurrency: CurrencyKind {
    const INFO: Currency<'static>;
}

/// Code and minor-unit scale of a currency.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Currency<'a> {
    code: &'a str,
    minor_units: u8,
}

impl<'a> Currency<'a> {
    pub const fn new(code: &'a str, minor_units: u8) -> Self {
        Self { code, minor_units }
    }

    pub const fn code(self) -> &'a str {
        self.code
    }

    pub const fn minor_units(self) -> u8 {
        self.minor_units
    }
}
