//! Runtime currency registry: lookup table for [`Currency::find`](crate::Currency::find).
//!
//! The slot starts as [`DEFAULT`](crate::iso::ALL) (or empty without `iso`). On targets
//! with pointer atomics, the **first lookup** locks that default in place
//! (`UNSET`→`READY` without replacing the table). Call `set_registry` once, before any
//! lookup, to install a custom table instead.

use core::cell::UnsafeCell;

use crate::currency::Currency;

#[allow(clippy::redundant_static_lifetimes)]
type Table = &'static [&'static Currency<'static>];

#[cfg(feature = "iso")]
const DEFAULT: Table = crate::iso::ALL;
#[cfg(not(feature = "iso"))]
const DEFAULT: Table = &[];

#[cfg(target_has_atomic = "ptr")]
use core::sync::atomic::{AtomicU8, Ordering};

#[cfg(target_has_atomic = "ptr")]
const UNSET: u8 = 0;
#[cfg(target_has_atomic = "ptr")]
const WRITING: u8 = 1;
#[cfg(target_has_atomic = "ptr")]
const READY: u8 = 2;

#[cfg(target_has_atomic = "ptr")]
static STATE: AtomicU8 = AtomicU8::new(UNSET);

#[cfg(target_has_atomic = "ptr")]
const REGISTRY_PANIC_MSG: &str = "karats registry already set or already used by a lookup; call set_registry once, first thing in main";

struct Slot(UnsafeCell<Table>);

// SAFETY: Writers win `UNSET`→`WRITING` exclusively, publish with `Release` before readers
// observe `READY`. Readers lock the default with `UNSET`→`READY` or spin until `READY`
// while a write is in flight. `set_registry_unchecked` requires exclusive access (see Safety).
unsafe impl Sync for Slot {}

static SLOT: Slot = Slot(UnsafeCell::new(DEFAULT));

#[cfg(target_has_atomic = "ptr")]
#[cold]
#[inline(never)]
fn lock_or_wait() {
    loop {
        match STATE.compare_exchange(UNSET, READY, Ordering::Acquire, Ordering::Acquire) {
            Ok(_) | Err(READY) => return,
            Err(_) => core::hint::spin_loop(), // WRITING: install in progress
        }
    }
}

pub(crate) fn table() -> Table {
    #[cfg(target_has_atomic = "ptr")]
    if STATE.load(Ordering::Acquire) != READY {
        lock_or_wait();
    }
    // SAFETY: `READY` implies a completed install or a default lock; unchecked targets rely on Safety.
    unsafe { *SLOT.0.get() }
}

#[cfg(target_has_atomic = "ptr")]
fn validate_conflicting_scales(table: Table) {
    for (i, &left) in table.iter().enumerate() {
        for &right in &table[i + 1..] {
            if left.code() == right.code() && left.scale() != right.scale() {
                panic!("set_registry: same currency code at two different scales");
            }
        }
    }
}

/// Installs the global currency lookup table.
///
/// Must be the first registry action: any earlier [`Currency::find`] locks the default
/// table in place and this call will panic.
///
/// On targets without pointer atomics, use [`set_registry_unchecked`].
///
/// # Panics
///
/// Panics if the registry was already
/// installed or locked by a lookup.
///
/// Panics if two entries share a code at different scales. Duplicate identical
/// entries are allowed (see `set_registry!` for stricter compile-time rules).
///
/// # Examples
///
/// ```
/// use karats::{define_currency, Currency};
///
/// define_currency!(MyCoin, "MYC", 2);
/// karats::set_registry!(MyCoin);
/// assert_eq!(Currency::find("MYC").unwrap().code(), "MYC");
/// ```
///
/// Combine ISO rows and custom markers (requires feature `iso`):
///
/// ```no_run
/// # #[cfg(feature = "iso")] fn _doc() {
/// use karats::{Currency, define_currency, iso};
///
/// define_currency!(MyCoin, "MYC", 2);
/// karats::set_registry!(..iso::ALL, MyCoin);
/// assert_eq!(Currency::find("USD").unwrap().code(), "USD");
/// # }
/// ```
#[cfg(target_has_atomic = "ptr")]
#[cfg_attr(docsrs, doc(cfg(target_has_atomic = "ptr")))]
pub fn set_registry(table: Table) {
    validate_conflicting_scales(table);
    if STATE
        .compare_exchange(UNSET, WRITING, Ordering::Acquire, Ordering::Acquire)
        .is_err()
    {
        panic!("{REGISTRY_PANIC_MSG}");
    }
    // SAFETY: unique writer between `UNSET`→`WRITING` and the `READY` store.
    unsafe {
        *SLOT.0.get() = table;
    }
    STATE.store(READY, Ordering::Release);
}

/// Installs the global currency lookup table without compare-exchange locking.
///
/// # Panics
///
/// On targets with pointer atomics, panics like `set_registry` if the
/// registry is not still `UNSET` (already installed or locked by a lookup).
///
/// Conflicting codes in `table` are not undefined behavior; [`Currency::find`] may return
/// [`MoneyError::ConflictingCurrency`](crate::MoneyError::ConflictingCurrency).
///
/// # Safety
///
/// On targets **without** pointer atomics, must run before any [`Currency::find`] or other
/// registry-backed use, with no concurrent access from other threads or interrupt handlers.
/// Conflicting codes are not undefined behavior; [`Currency::find`] may return
/// [`MoneyError::ConflictingCurrency`](crate::MoneyError::ConflictingCurrency).
pub unsafe fn set_registry_unchecked(table: Table) {
    #[cfg(target_has_atomic = "ptr")]
    {
        if STATE.load(Ordering::Acquire) != UNSET {
            panic!("{REGISTRY_PANIC_MSG}");
        }
    }
    unsafe {
        *SLOT.0.get() = table;
    }
    #[cfg(target_has_atomic = "ptr")]
    STATE.store(READY, Ordering::Release);
}

pub(crate) fn find(code: &str) -> Result<&'static Currency<'static>, crate::error::MoneyError> {
    use crate::error::MoneyError;
    if code.is_empty() {
        return Err(MoneyError::InvalidCurrency);
    }
    let mut found: Option<&'static Currency<'static>> = None;
    for &entry in table() {
        if entry.code() == code {
            match found {
                None => found = Some(entry),
                Some(prev) if prev != entry => return Err(MoneyError::ConflictingCurrency),
                Some(_) => {}
            }
        }
    }
    found.ok_or(MoneyError::InvalidCurrency)
}

#[doc(hidden)]
#[allow(dead_code)]
pub mod helpers {
    use super::*;
    use crate::currency::StaticCurrency;

    /// Compile-time duplicate check for `set_registry!`.
    pub const fn assert_table_unique(table: &[&'static Currency<'static>]) {
        let len = table.len();
        let mut i = 0;
        while i < len {
            let mut j = i + 1;
            while j < len {
                let a = table[i];
                let b = table[j];
                if const_eq_str(a.code(), b.code()) {
                    if a.scale() != b.scale() {
                        panic!("set_registry!: same currency code at two different scales");
                    }
                    panic!("set_registry!: duplicate currency code");
                }
                j += 1;
            }
            i += 1;
        }
    }

    pub const fn const_eq_str(a: &str, b: &str) -> bool {
        if a.len() != b.len() {
            return false;
        }
        let ab = a.as_bytes();
        let bb = b.as_bytes();
        let mut i = 0;
        while i < ab.len() {
            if ab[i] != bb[i] {
                return false;
            }
            i += 1;
        }
        true
    }

    static PLACEHOLDER_STORAGE: Currency<'static> = match Currency::new("X", 0) {
        Ok(currency) => currency,
        Err(_) => panic!("placeholder currency"),
    };

    /// Array filler until `set_registry!` overwrites every slot.
    pub const PLACEHOLDER: &Currency<'static> = &PLACEHOLDER_STORAGE;

    /// Marker slot for `set_registry!`.
    pub const fn marker_entry<M: StaticCurrency + 'static>() -> &'static Currency<'static> {
        M::INFO
    }
}
