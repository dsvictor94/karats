//! Default ISO registry (no install).

use karats::Currency;

#[test]
fn iso_default_lookup() {
    assert_eq!(Currency::find("USD").unwrap().code(), "USD");
    assert_eq!(Currency::find("JPY").unwrap().scale(), 0);
    assert_eq!(Currency::find("ALL").unwrap().code(), "ALL");
    assert_eq!(Currency::find("TRY").unwrap().code(), "TRY");
}
