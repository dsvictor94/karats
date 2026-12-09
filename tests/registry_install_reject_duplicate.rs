#![cfg(all(feature = "std", feature = "iso"))]

use karats::{Currency, StaticCurrency, define_currency, set_registry_unchecked};

define_currency!(DupA, "DUB", 2);
define_currency!(DupB, "DUB", 2);

#[test]
#[should_panic = "duplicate currency code in registry"]
fn install_rejects_duplicate_code() {
    static TABLE: &[&Currency<'static>] = &[DupA::INFO, DupB::INFO];
    unsafe { set_registry_unchecked(TABLE) };
}
