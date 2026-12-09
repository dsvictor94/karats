#![cfg(all(feature = "std", feature = "iso"))]

//! Default ISO registry (no install).

use karats::Currency;

#[test]
fn iso_default_lookup() {
    assert_eq!(Currency::find("USD").unwrap().code(), "USD");
    assert_eq!(Currency::find("JPY").unwrap().scale(), 0);
    assert_eq!(Currency::find("ALL").unwrap().code(), "ALL");
    assert_eq!(Currency::find("TRY").unwrap().code(), "TRY");
    assert_eq!(Currency::find("XCG").unwrap().code(), "XCG");
    assert_eq!(Currency::find("ZWG").unwrap().scale(), 2);
    assert_eq!(Currency::find("BHD").unwrap().scale(), 3);
    assert_eq!(Currency::find("VUV").unwrap().scale(), 0);
    assert_eq!(
        Currency::find("CLF"),
        Err(karats::MoneyError::InvalidCurrency)
    );
    assert_eq!(
        Currency::find("ANG"),
        Err(karats::MoneyError::InvalidCurrency)
    );
    assert_eq!(
        Currency::find("BGN"),
        Err(karats::MoneyError::InvalidCurrency)
    );
    assert_eq!(
        Currency::find("ZWL"),
        Err(karats::MoneyError::InvalidCurrency)
    );
}
