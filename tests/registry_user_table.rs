use karats::{Currency, define_currency, iso};

define_currency!(CustomCoin, "CST", 2);

#[test]
fn iso_plus_custom_marker() {
    karats::set_registry!(..iso::ALL, CustomCoin).expect("set_registry");
    assert_eq!(Currency::find("USD").unwrap().code(), "USD");
    assert_eq!(Currency::find("CST").unwrap().code(), "CST");
}
