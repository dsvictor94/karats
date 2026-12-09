#![cfg(all(feature = "std", feature = "iso"))]

//! Second `set_registry` panics.

use karats::{Currency, define_currency};

define_currency!(OnceCoin, "ONCE", 2);

#[test]
#[should_panic = "karats registry already set"]
fn set_registry_twice_panics() {
    karats::set_registry!(OnceCoin);
    assert_eq!(Currency::find("ONCE").unwrap().code(), "ONCE");
    karats::set_registry!(OnceCoin);
}
