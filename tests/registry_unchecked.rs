use karats::{Currency, define_currency};

define_currency!(UncheckedOnly, "UCHK", 2);

#[test]
fn unchecked_install() {
    // SAFETY: handled inside set_registry_unchecked!; no concurrent registry access.
    karats::set_registry_unchecked!(UncheckedOnly);
    assert_eq!(Currency::find("UCHK").unwrap().code(), "UCHK");
}
