#![cfg(all(feature = "std", feature = "iso"))]

use karats::{Currency, define_currency};

define_currency!(UncheckedOnly, "UCHK", 2);

#[test]
fn unchecked_install() {
    // SAFETY: exclusive registry access before any lookup.
    unsafe {
        karats::set_registry_unchecked!(UncheckedOnly);
    }
    assert_eq!(Currency::find("UCHK").unwrap().code(), "UCHK");
}
