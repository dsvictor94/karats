//! Runtime registry integration (single test to respect set-once global state).

use karats::{
    AnyMoney, Currency, Minor, MoneyError, Usd, define_currency, iso, set_registry,
    set_registry_unchecked,
};

#[path = "support/common_registry.rs"]
mod common_registry;

define_currency!(CustomCoin, "CST", 2);

#[test]
fn registry_behavior() {
    assert_eq!(Currency::find("USD").unwrap().code(), "USD");
    assert_eq!(Currency::find("JPY").unwrap().scale(), 0);
    assert!(iso::ALL.len() > 100);
    assert!(iso::ALL.iter().any(|c| c.code() == "USD"));

    common_registry::install(&[CustomCoin::INFO]);
    assert_eq!(Currency::find("USD").unwrap().code(), "USD");
    assert_eq!(Currency::find("CST").unwrap().code(), "CST");

    define_currency!(FindMe, "FIND", 4);
    static EXTRA: &[&'static Currency<'static>] = &[FindMe::INFO];
    assert!(matches!(
        set_registry(EXTRA),
        Err(MoneyError::RegistryAlreadySet) | Ok(())
    ));
    if Currency::find("FIND").is_err() {
        unsafe { set_registry_unchecked(EXTRA) };
    }
    assert_eq!(Currency::find("FIND").unwrap().scale(), 4);

    define_currency!(SerDeCoin, "SDC", 2);
    static SERDE_TABLE: &[&'static Currency<'static>] = &[SerDeCoin::INFO, Usd::INFO];
    unsafe { set_registry_unchecked(SERDE_TABLE) };
    let row = AnyMoney::<Minor<i64>>::from_minor(*Currency::find("SDC").unwrap(), 5_00);
    let json = serde_json::to_string(&row).unwrap();
    let back: AnyMoney<'static, Minor<i64>> = serde_json::from_str(&json).unwrap();
    assert_eq!(back, row);

    define_currency!(UncheckedOnly, "UCH", 0);
    static UNCHECKED: &[&'static Currency<'static>] = &[UncheckedOnly::INFO];
    unsafe { set_registry_unchecked(UNCHECKED) };
    assert_eq!(Currency::find("UCH").unwrap().code(), "UCH");
}
