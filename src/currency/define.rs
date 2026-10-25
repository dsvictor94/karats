/// Defines a static currency marker, [`StaticCurrency::INFO`](crate::StaticCurrency::INFO), and a registry entry.
///
/// The marker implements [`CurrencyKind`](crate::CurrencyKind) and
/// [`StaticCurrency`](crate::StaticCurrency). Look it up at runtime with
/// [`currency_by_code`](crate::currency_by_code).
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

#[cfg(test)]
mod tests {
    use crate::{currency_by_code, define_currency, StaticCurrency};

    define_currency!(Xts, "XTS", 2);

    #[test]
    fn static_currency_info_is_registered() {
        assert_eq!(Xts::INFO.code(), "XTS");
        assert_eq!(Xts::INFO.minor_units(), 2);
        assert_eq!(currency_by_code("XTS"), Some(Xts::INFO));
    }
}
