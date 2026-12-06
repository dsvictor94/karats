//! Global registry backing [`Currency::find`](crate::Currency::find).
//!
//! The slot starts as the default `iso::ALL` table when the `iso` feature is enabled,
//! or empty otherwise. On targets with pointer atomics, the **first lookup** locks that
//! default in place (`UNSET`→`READY` without replacing the table). Call `set_registry`
//! once, before any lookup, to install a custom registry instead.
//!
//! While `set_registry` or `set_registry_unchecked` runs on a thread (between `WRITING` and
//! `READY` on atomic targets), [`Currency::find`] from other threads waits until `READY`.
//! On the installing thread, call `find` from ordinary code; a signal handler on that thread
//! races with the install.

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

// SAFETY: On atomic targets, writers take `UNSET`→`WRITING` exclusively, publish the
// table with `Release` in `READY`, and `InstallGuard` rolls `WRITING` back to `UNSET` on
// panic. Readers spin on `WRITING` or observe `READY`. On non-atomic targets,
// `set_registry_unchecked` requires the Safety contract (exclusive access before any read).
unsafe impl Sync for Slot {}

static SLOT: Slot = Slot(UnsafeCell::new(DEFAULT));

#[cfg(target_has_atomic = "ptr")]
struct InstallGuard {
    committed: bool,
}

#[cfg(target_has_atomic = "ptr")]
impl Drop for InstallGuard {
    fn drop(&mut self) {
        if !self.committed {
            let _ = STATE.compare_exchange(WRITING, UNSET, Ordering::AcqRel, Ordering::Relaxed);
        }
    }
}

#[cfg(target_has_atomic = "ptr")]
impl InstallGuard {
    fn new() -> Self {
        Self { committed: false }
    }

    fn commit(&mut self) {
        self.committed = true;
    }
}

#[cfg(target_has_atomic = "ptr")]
fn install_table_atomic(table: Table) {
    assert_table_unique(table);
    if STATE
        .compare_exchange(UNSET, WRITING, Ordering::Acquire, Ordering::Acquire)
        .is_err()
    {
        panic!("{REGISTRY_PANIC_MSG}");
    }
    let mut guard = InstallGuard::new();
    // SAFETY: Unique writer holds `WRITING` until `READY` is stored.
    unsafe {
        *SLOT.0.get() = table;
    }
    STATE.store(READY, Ordering::Release);
    guard.commit();
}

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
    // SAFETY: `READY` implies a completed install or a default lock; non-atomic targets rely on Safety.
    unsafe { *SLOT.0.get() }
}

/// Installs the global currency registry.
///
/// Must be the first registry action: an earlier [`Currency::find`] locks the default
/// table in place and a second install panics.
///
/// On targets without pointer atomics, use [`set_registry_unchecked`].
///
/// # Panics
///
/// On targets with pointer atomics, panics with `"karats registry already set"` if the
/// registry was already installed or locked by a lookup.
///
/// Panics with `"duplicate currency code in registry"` if two entries share a code.
///
/// # Examples
///
/// ```
/// # fn main() -> Result<(), karats::MoneyError> {
/// use karats::{define_currency, Currency};
///
/// define_currency!(MyCoin, "MYC", 2);
/// karats::set_registry!(MyCoin);
/// assert_eq!(Currency::find("MYC")?.code(), "MYC");
/// # Ok(())
/// # }
/// ```
///
/// Combine ISO rows and custom markers (requires feature `iso`):
///
/// ```no_run
/// # #[cfg(feature = "iso")]
/// # fn main() -> Result<(), karats::MoneyError> {
/// use karats::{Currency, define_currency, iso};
///
/// define_currency!(MyCoin, "MYC", 2);
/// karats::set_registry!(..iso::ALL, MyCoin);
/// assert_eq!(Currency::find("USD")?.code(), "USD");
/// # Ok(())
/// # }
/// # #[cfg(not(feature = "iso"))]
/// # fn main() {}
/// ```
#[cfg(target_has_atomic = "ptr")]
#[cfg_attr(docsrs, doc(cfg(target_has_atomic = "ptr")))]
pub fn set_registry(table: Table) {
    install_table_atomic(table);
}

/// Installs the global currency lookup table using the same publish protocol as
/// [`set_registry`] on targets with pointer atomics, and a plain store otherwise.
///
/// # Panics
///
/// Panics with `"duplicate currency code in registry"` if two entries share a code.
///
/// On targets **with** pointer atomics, panics with `"karats registry already set"` if the
/// registry slot is no longer `UNSET` (already installed or locked by a lookup).
///
/// # Safety
///
/// Must be called **before any** registry lookup ([`Currency::find`], parsing that resolves
/// a code through the registry, serde decode on [`AnyMoney`](crate::AnyMoney), and similar)
/// and with **no concurrent access** from other threads or interrupt handlers to the registry
/// slot or install path. On non-atomic targets the plain write has no install panic; violating
/// this contract is undefined behavior.
///
/// During install, [`Currency::find`] from other threads waits until `READY`. On the
/// installing thread, call `find` from ordinary code; a signal handler on that thread
/// races with the install (install is not async-signal-safe).
pub unsafe fn set_registry_unchecked(table: Table) {
    #[cfg(target_has_atomic = "ptr")]
    {
        install_table_atomic(table);
    }
    #[cfg(not(target_has_atomic = "ptr"))]
    {
        assert_table_unique(table);
        // SAFETY: caller guarantees exclusive access before any `table()` / `find`.
        unsafe {
            *SLOT.0.get() = table;
        }
    }
}

pub(crate) fn find(code: &str) -> Result<&'static Currency<'static>, crate::error::MoneyError> {
    use crate::error::MoneyError;
    let table = table();
    if code.is_empty() {
        return Err(MoneyError::InvalidCurrency);
    }
    for &entry in table {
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
            if crate::__private::const_eq_str(table[i].code(), table[j].code()) {
                panic!("duplicate currency code in registry");
            }
            j += 1;
        }
        i += 1;
    }
}

#[doc(hidden)]
/// Not a stable API.
#[macro_export]
macro_rules! __registry_len {
    () => {
        0usize
    };
    (, $(,)?) => {
        0usize
    };
    (.. $slice:path $(, $($rest:tt)*)?) => {
        $slice.len() $(+ $crate::__registry_len!($($rest)*))?
    };
    (.. $slice:path,) => {
        $slice.len()
    };
    ($marker:path,) => {
        1usize
    };
    ($marker:path $(, $($rest:tt)*)?) => {
        1usize $(+ $crate::__registry_len!($($rest)*))?
    };
}

#[doc(hidden)]
/// Not a stable API.
#[macro_export]
macro_rules! __registry_write {
    (@fill $out:ident, $at:ident) => {};
    (@fill $out:ident, $at:ident,) => {};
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
    (@fill $out:ident, $at:ident, .. $slice:path,) => {
        let __slice = $slice;
        let mut __j = 0usize;
        while __j < __slice.len() {
            $out[$at] = __slice[__j];
            $at += 1;
            __j += 1;
        }
    };
    (@fill $out:ident, $at:ident, $marker:path $(, $($rest:tt)*)?) => {
        $out[$at] = <$marker as $crate::StaticCurrency>::INFO;
        $at += 1;
        $crate::__registry_write!(@fill $out, $at $(, $($rest)*)?);
    };
    (@fill $out:ident, $at:ident, $marker:path,) => {
        $out[$at] = <$marker as $crate::StaticCurrency>::INFO;
    };
}

#[doc(hidden)]
/// Not a stable API.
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
///
/// # Panics
///
/// At compile time, panics with `"duplicate currency code in registry"` when the
/// expanded table lists the same code twice (duplicate markers, splice overlap, and similar).
///
/// At runtime (pointer-atomic targets), panics with `"karats registry already set"` if the
/// registry was already installed or locked by a lookup — same as [`set_registry`].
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
/// # Panics
///
/// At compile time, panics with `"duplicate currency code in registry"` when the
/// expanded table lists the same code twice (duplicate markers, splice overlap, and similar).
///
/// At runtime (pointer-atomic targets), panics with `"karats registry already set"` if the
/// registry was already installed or locked by a lookup — same as [`set_registry`].
///
/// # Safety
///
/// Same contract as [`set_registry_unchecked`]. Call inside `unsafe { … }`.
#[macro_export]
macro_rules! set_registry_unchecked {
    ($($rest:tt)*) => {{
        let __table = $crate::__registry_table!($($rest)*);
        $crate::set_registry_unchecked(__table)
    }};
}
