use karats::{currency_by_code, define_currency, StaticCurrency};

define_currency!(Aud, "AUD", 2);

#[test]
fn macro_registers_currency_for_downstream_crates() {
    assert_eq!(Aud::INFO.code(), "AUD");
    assert_eq!(Aud::INFO.minor_units(), 2);
    let found = currency_by_code("AUD").expect("AUD registered");
    assert_eq!(found, Aud::INFO);
}
