//! Downstream crate: `define_currency!` must compile without a direct `linkme` dependency.

use karats::define_currency;

define_currency!(DownstreamAud, "DS1", 2);

#[test]
fn macro_expansion_links_registry() {
    assert_eq!(DownstreamAud::INFO.code(), "DS1");
    assert!(karats::Currency::find("DS1").is_ok());
}
