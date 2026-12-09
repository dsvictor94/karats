#![cfg(all(feature = "std", feature = "iso"))]

//! Case-sensitive lookup after a clean install.

use karats::{Currency, MoneyError, StaticCurrency, Usd, define_currency, set_registry_unchecked};

define_currency!(UsdLower, "usd", 2);

#[test]
fn lookup_is_case_sensitive() {
    static TABLE: &[&Currency<'static>] = &[UsdLower::INFO, Usd::INFO];
    unsafe { set_registry_unchecked(TABLE) };
    assert_eq!(Currency::find("USD").unwrap().code(), "USD");
    assert_eq!(Currency::find("usd").unwrap().code(), "usd");
    assert_eq!(Currency::find("ZZZ"), Err(MoneyError::InvalidCurrency));
}
