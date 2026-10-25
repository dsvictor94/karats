//! Currency identity and the behavior that depends on it.
//!
//! [`Currency`] holds the code and the minor-unit scale. Operations that need
//! those facts are implemented on this type. A static [`Money`](crate::Money)
//! method and a [`CurrencyGuard`](crate::CurrencyGuard) method are wrappers
//! around the same [`Currency`] method.
//!
//! [`define_currency`](crate::define_currency) builds a static marker whose
//! [`StaticCurrency::INFO`] is one of these values and registers it for lookup.

/// Type-level currency used as a parameter of [`Money`](crate::Money).
///
/// Static markers and [`BrandedCurrency`](crate::BrandedCurrency) both implement
/// this trait. Mode operations bound on it so they apply to either kind.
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

/// Defines a static currency marker, [`StaticCurrency::INFO`], and a registry entry.
///
/// The marker implements [`CurrencyKind`] and [`StaticCurrency`]. Look it up at
/// runtime with [`currency_by_code`].
///
/// # Example
///
/// ```
/// use karats::{currency_by_code, define_currency, StaticCurrency};
///
/// define_currency!(Chf, "CHF", 2);
///
/// assert_eq!(Chf::INFO.minor_units(), 2);
/// assert_eq!(currency_by_code("CHF"), Some(Chf::INFO));
/// ```
#[macro_export]
macro_rules! define_currency {
    ($name:ident, $code:literal, $minor:expr) => {
        #[derive(Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub struct $name;

        impl $crate::CurrencyKind for $name {}

        impl $crate::StaticCurrency for $name {
            const INFO: $crate::Currency<'static> = $crate::Currency::new($code, $minor);
        }

        // `$crate::inventory` so callers do not take their own `inventory` dependency.
        $crate::inventory::submit! {
            $crate::RegisteredCurrency {
                info: $crate::Currency::new($code, $minor),
            }
        }
    };
}

/// One statically defined currency registered via [`define_currency`].
pub struct RegisteredCurrency {
    pub info: Currency<'static>,
}

inventory::collect!(RegisteredCurrency);

/// Returns the registered static [`Currency`] for `code`, if any.
pub fn currency_by_code(code: &str) -> Option<Currency<'static>> {
    for entry in inventory::iter::<RegisteredCurrency> {
        if entry.info.code() == code {
            return Some(entry.info);
        }
    }
    None
}

/// All registered static currencies.
pub fn registered_currencies() -> Vec<Currency<'static>> {
    let mut out = Vec::new();
    for entry in inventory::iter::<RegisteredCurrency> {
        out.push(entry.info);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::define_currency;

    define_currency!(Xts, "XTS", 2);
    define_currency!(RegistryTestUsd, "USD", 2);
    define_currency!(RegistryTestEur, "EUR", 2);

    #[test]
    fn static_currency_info_is_registered() {
        assert_eq!(Xts::INFO.code(), "XTS");
        assert_eq!(Xts::INFO.minor_units(), 2);
        assert_eq!(currency_by_code("XTS"), Some(Xts::INFO));
    }

    #[test]
    fn lookup_by_code() {
        let usd = currency_by_code("USD").expect("USD registered");
        assert_eq!(usd.code(), "USD");
        assert_eq!(usd.minor_units(), 2);

        assert_eq!(currency_by_code("GBP"), None);
    }

    #[test]
    fn lists_registered() {
        let codes: Vec<_> = registered_currencies()
            .into_iter()
            .map(|c| c.code())
            .collect();
        assert!(codes.contains(&"USD"));
        assert!(codes.contains(&"EUR"));
    }
}
