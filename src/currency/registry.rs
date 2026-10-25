use super::Currency;

/// One statically defined currency registered via [`define_currency`](crate::define_currency).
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

    define_currency!(RegistryTestUsd, "USD", 2);
    define_currency!(RegistryTestEur, "EUR", 2);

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
