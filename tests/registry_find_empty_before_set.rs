#![cfg(all(feature = "std", feature = "iso"))]

//! Empty `find` alone must lock the registry before `set_registry!` can run.

use karats::{Currency, define_currency};

define_currency!(EmptyFirst, "EMTY", 2);

#[test]
#[should_panic = "karats registry already set"]
fn find_empty_then_set_registry_panics() {
    let _ = Currency::find("");
    karats::set_registry!(EmptyFirst);
}
