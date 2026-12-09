#![cfg(all(feature = "std", feature = "iso"))]

use karats::{Currency, define_currency};

define_currency!(FindMe, "FIND", 4);

#[test]
fn find_after_narrow_table() {
    karats::set_registry!(FindMe);
    assert_eq!(Currency::find("FIND").unwrap().scale(), 4);
    assert!(Currency::find("USD").is_err());
}
