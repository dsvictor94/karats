//! Merges [`karats::iso::ALL`] with test-only [`define_currency!`] markers for `set_registry`.

use std::sync::Once;

use karats::{Currency, MoneyError, set_registry};

static ONCE: Once = Once::new();

/// Installs `iso::ALL` plus `extra` as the global registry (once per test binary).
pub fn install(extra: &[&'static Currency<'static>]) {
    ONCE.call_once(|| {
        let mut table: Vec<&'static Currency<'static>> = karats::iso::ALL.to_vec();
        table.extend_from_slice(extra);
        let slice: &'static [&'static Currency<'static>] = Box::leak(table.into_boxed_slice());
        match set_registry(slice) {
            Ok(()) => {}
            Err(MoneyError::RegistryAlreadySet) => {}
            Err(err) => panic!("set_registry: {err:?}"),
        }
    });
}
