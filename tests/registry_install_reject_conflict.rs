#![cfg(all(feature = "std", feature = "iso"))]

use karats::{Currency, StaticCurrency, define_currency, set_registry_unchecked};

define_currency!(Zaa, "ZZZ", 2);
define_currency!(Zab, "ZZZ", 3);

#[test]
#[should_panic = "duplicate currency code in registry"]
fn install_rejects_conflicting_scales() {
    static TABLE: &[&Currency<'static>] = &[Zaa::INFO, Zab::INFO];
    unsafe { set_registry_unchecked(TABLE) };
}
