//! Empty `find` must lock the registry before `set_registry!` can run.

use karats::{Currency, MoneyError, define_currency};

define_currency!(EmptyFirst, "EMTY", 2);

#[test]
fn find_empty_before_valid() {
    assert_eq!(Currency::find(""), Err(MoneyError::InvalidCurrency));
    assert_eq!(Currency::find("USD").unwrap().code(), "USD");
}

#[test]
#[should_panic = "karats registry already set"]
fn find_empty_then_set_registry_panics() {
    let _ = Currency::find("");
    karats::set_registry!(EmptyFirst);
}
