#![cfg(all(feature = "std", feature = "iso"))]

//! Valid lookup, then empty `find`, still leaves the registry locked.

use karats::{Currency, MoneyError, define_currency};

define_currency!(AfterEmpty, "AFTZ", 2);

#[test]
fn find_valid_then_empty() {
    assert_eq!(Currency::find(""), Err(MoneyError::InvalidCurrency));
    assert_eq!(Currency::find("USD").unwrap().code(), "USD");
    assert_eq!(Currency::find("JPY").unwrap().scale(), 0);
    assert_eq!(Currency::find(""), Err(MoneyError::InvalidCurrency));
}

#[test]
#[should_panic = "karats registry already set"]
fn find_valid_then_empty_then_set_registry_panics() {
    let _ = Currency::find("JPY");
    let _ = Currency::find("");
    karats::set_registry!(AfterEmpty);
}
