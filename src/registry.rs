//! Runtime currency registry: lookup table for [`Currency::find`](crate::Currency::find).
//!
//! Until `set_registry` or `set_registry_unchecked` succeeds, lookup uses the
//! default ([`crate::iso::ALL`] when `iso` is enabled, otherwise empty). Installing
//! a table replaces the default entirely; a code that was visible before may become
//! unknown afterward.

use core::cell::UnsafeCell;

use crate::currency::Currency;
use crate::error::MoneyError;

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

struct Slot(UnsafeCell<Table>);

// SAFETY: `set_registry` performs a single checked write only after winning UNSET→WRITING.
// Readers deref the cell only after an Acquire load observes READY, which is stored
// with Release after the write. `set_registry_unchecked` requires that no registry
// access runs concurrently (see its Safety docs).
unsafe impl Sync for Slot {}

static SLOT: Slot = Slot(UnsafeCell::new(DEFAULT));

pub(crate) fn table() -> Table {
    #[cfg(target_has_atomic = "ptr")]
    {
        if STATE.load(Ordering::Acquire) != READY {
            return DEFAULT;
        }
    }
    // SAFETY: single writer after READY, or unchecked contract on bare-metal.
    unsafe { *SLOT.0.get() }
}

/// Rejects tables that list the same code at two different scales.
#[cfg(target_has_atomic = "ptr")]
fn validate(table: Table) -> Result<(), MoneyError> {
    for (i, &left) in table.iter().enumerate() {
        for &right in &table[i + 1..] {
            if left.code() == right.code() && left.scale() != right.scale() {
                return Err(MoneyError::ConflictingCurrency);
            }
        }
    }
    Ok(())
}

/// Installs the global currency lookup table. Set-once: concurrent losers get
/// [`MoneyError::RegistryAlreadySet`].
///
/// Lookup before a successful install uses the default table ([`crate::iso::ALL`] when
/// `iso` is enabled). After install, only the installed table is visible.
///
/// # Errors
///
/// Returns [`MoneyError::RegistryAlreadySet`] if another thread or an earlier call
/// already installed the registry, and [`MoneyError::ConflictingCurrency`] when two
/// entries share a code at different scales.
///
/// # Examples
///
/// ```
/// use karats::{define_currency, set_registry, Currency};
///
/// define_currency!(MyCoin, "MYC", 2);
/// karats::set_registry!(MyCoin).unwrap();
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
/// karats::set_registry!(..iso::ALL, MyCoin).unwrap();
/// assert_eq!(Currency::find("USD").unwrap().code(), "USD");
/// # }
/// ```
#[cfg(target_has_atomic = "ptr")]
#[cfg_attr(docsrs, doc(cfg(target_has_atomic = "ptr")))]
pub fn set_registry(table: Table) -> Result<(), MoneyError> {
    validate(table)?;
    if STATE
        .compare_exchange(UNSET, WRITING, Ordering::Relaxed, Ordering::Relaxed)
        .is_err()
    {
        return Err(MoneyError::RegistryAlreadySet);
    }
    // SAFETY: we are the unique writer between UNSET→WRITING and the READY store.
    unsafe {
        *SLOT.0.get() = table;
    }
    STATE.store(READY, Ordering::Release);
    Ok(())
}

/// Installs the global currency lookup table without a compare-exchange.
///
/// # Safety
///
/// No registry access may run concurrently with this call — including from other
/// threads or interrupt handlers. That covers every [`Currency::find`],
/// [`AnyMoney`](crate::AnyMoney) registry-backed parse/serde path, and every other
/// install. Each such access must happen-before or happen-after this call.
/// Conflicting codes in `table` are not undefined behavior; [`Currency::find`] may
/// return [`MoneyError::ConflictingCurrency`].
pub unsafe fn set_registry_unchecked(table: Table) {
    unsafe {
        *SLOT.0.get() = table;
    }
    #[cfg(target_has_atomic = "ptr")]
    STATE.store(READY, Ordering::Release);
}

pub(crate) fn find(code: &str) -> Result<&'static Currency<'static>, MoneyError> {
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

    /// Compile-time duplicate check for `set_registry`.
    pub const fn assert_table_unique(table: &[&'static Currency<'static>]) {
        let len = table.len();
        let mut i = 0;
        while i < len {
            let mut j = i + 1;
            while j < len {
                let a = table[i];
                let b = table[j];
                if const_eq_str(a.code(), b.code()) && a.scale() != b.scale() {
                    panic!("set_registry!: same currency code at two different scales");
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
