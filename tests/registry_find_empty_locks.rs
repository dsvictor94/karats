//! Empty lookup must still participate in the default-lock protocol on atomic targets.

use karats::{Currency, MoneyError};

#[test]
fn find_empty_before_valid() {
    assert_eq!(Currency::find(""), Err(MoneyError::InvalidCurrency));
    assert_eq!(Currency::find("USD").unwrap().code(), "USD");
}

#[test]
fn find_valid_then_empty() {
    assert_eq!(Currency::find("JPY").unwrap().scale(), 0);
    assert_eq!(Currency::find(""), Err(MoneyError::InvalidCurrency));
}
