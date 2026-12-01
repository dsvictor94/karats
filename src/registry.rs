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
const REGISTRY_PANIC_MSG: &str = "karats registry already set";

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

/// Installs the global currency lookup table.
///
/// Must be the first registry action: any earlier [`Currency::find`] locks the default
/// table in place and this call will panic.
///
/// On targets without pointer atomics, use [`set_registry_unchecked`].
///
/// # Panics
///
/// Panics with `"karats registry already set"` if the registry was already installed
/// or locked by a lookup.
///
/// Panics with `"duplicate currency code in registry"` if two entries share a code.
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
    assert_table_unique(table);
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
/// Panics on duplicate codes or if the registry is already set (see [`set_registry`]).
///
/// # Safety
///
/// On targets **without** pointer atomics, must run before any [`Currency::find`] or other
/// registry-backed use, with no concurrent access from other threads or interrupt handlers.
pub unsafe fn set_registry_unchecked(table: Table) {
    assert_table_unique(table);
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
    for &entry in table() {
        if entry.code() == code {
            return Ok(entry);
        }
    }
    Err(MoneyError::InvalidCurrency)
}

/// Compile-time check that a registry table has no duplicate currency codes.
///
/// Use in a `const` block when defining a static table outside `set_registry!`
/// (for example before passing it to [`set_registry_unchecked`]).
///
/// # Panics
///
/// Panics with `"duplicate currency code in registry"` when two entries share a code.
///
/// ```
/// use karats::{Currency, StaticCurrency, define_currency, registry};
///
/// define_currency!(MyCoin, "MYC", 2);
/// static MY_LIST: &[&Currency<'static>] = &[MyCoin::INFO];
/// const _: () = registry::assert_table_unique(MY_LIST);
/// ```
///
/// ```compile_fail
/// use karats::{Currency, StaticCurrency, define_currency, registry};
///
/// define_currency!(DupA, "DUP", 2);
/// define_currency!(DupB, "DUP", 2);
/// static BAD: &[&Currency<'static>] = &[DupA::INFO, DupB::INFO];
/// const _: () = registry::assert_table_unique(BAD);
/// ```
pub const fn assert_table_unique(table: &[&'static Currency<'static>]) {
    let len = table.len();
    let mut i = 0;
    while i < len {
        let mut j = i + 1;
        while j < len {
            if const_eq_str(table[i].code(), table[j].code()) {
                panic!("duplicate currency code in registry");
            }
            j += 1;
        }
        i += 1;
    }
}

const fn const_eq_str(a: &str, b: &str) -> bool {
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

#[doc(hidden)]
#[macro_export]
macro_rules! __registry_len {
    () => {
        0usize
    };
    (.. $slice:path $(, $($rest:tt)*)?) => {
        $slice.len() $(+ $crate::__registry_len!($($rest)*))?
    };
    ($marker:path $(, $($rest:tt)*)?) => {
        1usize $(+ $crate::__registry_len!($($rest)*))?
    };
}

#[doc(hidden)]
#[macro_export]
macro_rules! __registry_write {
    (@fill $out:ident, $at:ident) => {};
    (@fill $out:ident, $at:ident, .. $slice:path $(, $($rest:tt)*)?) => {
        let __slice = $slice;
        let mut __j = 0usize;
        while __j < __slice.len() {
            $out[$at] = __slice[__j];
            $at += 1;
            __j += 1;
        }
        $crate::__registry_write!(@fill $out, $at $(, $($rest)*)?);
    };
    (@fill $out:ident, $at:ident, $marker:path $(, $($rest:tt)*)?) => {
        $out[$at] = <$marker as $crate::StaticCurrency>::INFO;
        $at += 1;
        $crate::__registry_write!(@fill $out, $at $(, $($rest)*)?);
    };
}

#[doc(hidden)]
#[macro_export]
macro_rules! __registry_table {
    ($($rest:tt)*) => {{
        const __N: usize = $crate::__registry_len!($($rest)*);
        const __TABLE: [&'static $crate::Currency<'static>; __N] = {
            let mut __out = [$crate::__private::PLACEHOLDER; __N];
            let mut __at = 0usize;
            $crate::__registry_write!(@fill __out, __at, $($rest)*);
            $crate::registry::assert_table_unique(&__out);
            __out
        };
        &__TABLE
    }};
}

/// Builds a static registry table and calls `set_registry`.
///
/// Syntax: `set_registry!(..iso::ALL, Usd, MyCoin)` — `..slice` splices a table;
/// a bare path is a [`StaticCurrency`](crate::StaticCurrency) marker. Duplicate codes
/// (including the same marker twice or a splice that repeats a code) fail at compile time.
///
/// On targets without `target_has_atomic = "ptr"`, use `set_registry_unchecked!`.
#[macro_export]
macro_rules! set_registry {
    ($($rest:tt)*) => {{
        let __table = $crate::__registry_table!($($rest)*);
        #[cfg(target_has_atomic = "ptr")]
        {
            $crate::set_registry(__table)
        }
        #[cfg(not(target_has_atomic = "ptr"))]
        {
            let _ = __table;
            ::core::compile_error!("use set_registry_unchecked! on targets without pointer atomics");
        }
    }};
}

/// Like `set_registry!`, but calls `set_registry_unchecked`.
///
/// # Safety
///
/// Same contract as `set_registry_unchecked`. Call inside `unsafe { … }`.
#[macro_export]
macro_rules! set_registry_unchecked {
    ($($rest:tt)*) => {{
        let __table = $crate::__registry_table!($($rest)*);
        $crate::set_registry_unchecked(__table)
    }};
}
