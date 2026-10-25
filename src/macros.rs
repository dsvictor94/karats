/// Defines a static currency marker, [`StaticCurrency::INFO`], and registry entry.
///
/// Lookup at runtime with [`crate::currency_by_code`].
///
/// # Example
///
/// ```ignore
/// karats::define_currency!(Usd, "USD", 2);
///
/// let _ = Usd::INFO;
/// let usd = karats::currency_by_code("USD").unwrap();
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

        ::inventory::submit! {
            $crate::registry::RegisteredCurrency {
                info: $crate::Currency::new($code, $minor),
            }
        }
    };
}
