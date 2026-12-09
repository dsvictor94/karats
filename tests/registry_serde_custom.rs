#![cfg(all(feature = "std", feature = "iso", feature = "serde"))]

use karats::{AnyMoney, Currency, Minor, Usd, define_currency};

define_currency!(SerDeCoin, "SDC", 2);

#[test]
fn anymoney_serde_roundtrip_custom() {
    karats::set_registry!(SerDeCoin, Usd);
    let row = AnyMoney::<Minor<i64>>::from_minor(*Currency::find("SDC").unwrap(), 500);
    let json = serde_json::to_string(&row).unwrap();
    let back: AnyMoney<'static, Minor<i64>> = serde_json::from_str(&json).unwrap();
    assert_eq!(back, row);
}
