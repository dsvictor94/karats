//! Downstream crate: `define_currency!` without the `registry` feature (no linkme).

use karats::define_currency;

define_currency!(WasmFixture, "WASM", 2);

#[test]
fn marker_without_registry() {
    assert_eq!(WasmFixture::INFO.code(), "WASM");
    assert_eq!(WasmFixture::INFO.scale(), 2);
}
