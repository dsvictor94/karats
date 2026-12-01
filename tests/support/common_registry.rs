//! [`karats::set_registry!`] helpers for integration tests.

use std::sync::Once;

static ONCE: std::sync::Once = std::sync::Once::new();

/// Installs `iso::ALL` plus marker types (once per test binary).
#[macro_export]
macro_rules! install_iso_plus {
    () => {
        $crate::support::common_registry::__install(|| {
            karats::set_registry!(..karats::iso::ALL).expect("set_registry")
        });
    };
    ($($marker:path),+ $(,)?) => {
        $crate::support::common_registry::__install(|| {
            karats::set_registry!(..karats::iso::ALL $(, $marker)+).expect("set_registry")
        });
    };
}

pub fn __install(f: impl FnOnce() + Send + 'static) {
    ONCE.call_once(f);
}