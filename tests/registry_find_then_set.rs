//! `find` before `set_registry` must panic (default locked).

use karats::{Currency, define_currency};

define_currency!(LateCoin, "LATE", 2);

#[test]
#[should_panic = "karats registry already set or already used by a lookup"]
fn find_then_set_registry_panics() {
    let _ = Currency::find("USD").unwrap();
    karats::set_registry!(LateCoin);
}
