//! Runtime currency registry: lookup table for [`Currency::find`](crate::Currency::find).
//!
//! With the `iso` feature (default), [`crate::iso::ALL`] is used until
//! [`set_registry`] or [`set_registry_unchecked`] installs a custom table.
//! Without `iso` and with no explicit install, lookup sees an empty table.

use core::cell::UnsafeCell;

use crate::currency::Currency;
use crate::error::MoneyError;

const UNSET: u8 = 0;
const SET: u8 = 1;

struct RegistrySlot(UnsafeCell<Option<&'static [&'static Currency<'static>]>>);

// Writes are set-once (or documented unchecked single-threaded); reads follow atomic `STATE`.
unsafe impl Sync for RegistrySlot {}

static REGISTRY: RegistrySlot = RegistrySlot(UnsafeCell::new(None));

#[cfg(target_has_atomic = "ptr")]
use core::sync::atomic::{AtomicU8, Ordering};

#[cfg(target_has_atomic = "ptr")]
static STATE: AtomicU8 = AtomicU8::new(UNSET);

/// Returns duplicate codes at different scales in `table`.
fn validate_table(table: &[&'static Currency<'static>]) -> Result<(), MoneyError> {
    for (i, &left) in table.iter().enumerate() {
        for &right in &table[i + 1..] {
            if left.code() == right.code() && left.scale() != right.scale() {
                return Err(MoneyError::ConflictingCurrency);
            }
        }
    }
    Ok(())
}

pub(crate) fn effective_table() -> &'static [&'static Currency<'static>] {
    if let Some(custom) = installed_table() {
        return custom;
    }
    #[cfg(feature = "iso")]
    {
        return crate::iso::ALL;
    }
    #[cfg(not(feature = "iso"))]
    {
        return &[];
    }
}

fn installed_table() -> Option<&'static [&'static Currency<'static>]> {
    #[cfg(target_has_atomic = "ptr")]
    {
        if STATE.load(Ordering::Acquire) != SET {
            return None;
        }
    }
    // SAFETY: reads follow happens-before from `set_registry` / documented unchecked writes.
    let slot = unsafe { &*REGISTRY.0.get() };
    *slot
}

/// Installs the global currency lookup table. Set-once: a second call errors.
///
/// Rejects tables that list the same code at two scales
/// ([`MoneyError::ConflictingCurrency`]).
///
/// # Errors
///
/// Returns [`MoneyError::RegistryAlreadySet`] if a table was already installed,
/// and [`MoneyError::ConflictingCurrency`] when two entries share a code at
/// different scales.
///
/// # Examples
///
/// ```ignore
/// use karats::{define_currency, set_registry, Currency, iso};
///
/// define_currency!(MyCoin, "MYC", 2);
/// static TABLE: &[&'static karats::Currency<'static>] = &[MyCoin::INFO];
/// set_registry(TABLE).unwrap();
/// assert_eq!(Currency::find("MYC").unwrap().code(), "MYC");
/// ```
///
/// To combine ISO markers with custom ones, build one static slice (for example
/// `&[iso::Usd::INFO, MyCoin::INFO]` or concatenate `iso::ALL` with extras in
/// a single array).
#[cfg(target_has_atomic = "ptr")]
#[cfg_attr(docsrs, doc(cfg(target_has_atomic = "ptr")))]
pub fn set_registry(table: &'static [&'static Currency<'static>]) -> Result<(), MoneyError> {
    validate_table(table)?;
    match STATE.compare_exchange(UNSET, SET, Ordering::AcqRel, Ordering::Acquire) {
        Ok(_) => {
            // SAFETY: we hold the exclusive transition from UNSET to SET.
            unsafe {
                *REGISTRY.0.get() = Some(table);
            }
            Ok(())
        }
        Err(_) => Err(MoneyError::RegistryAlreadySet),
    }
}

/// Installs the global currency lookup table without synchronization.
///
/// # Safety
///
/// - Call at most once before any call to [`Currency::find`], [`AnyMoney`](crate::AnyMoney)
///   registry-backed parsing/serde, or other registry read.
/// - Do not call concurrently with another install or with registry reads.
/// - On targets with `target_has_atomic = "ptr"`, prefer [`set_registry`]; this
///   exists for bare-metal targets without pointer atomics.
///
/// `table` must not list the same code at two scales; violating that breaks
/// [`Currency::find`] conflict rules.
pub unsafe fn set_registry_unchecked(table: &'static [&'static Currency<'static>]) {
    unsafe {
        *REGISTRY.0.get() = Some(table);
    }
    #[cfg(target_has_atomic = "ptr")]
    STATE.store(SET, Ordering::Release);
}

pub(crate) fn find(code: &str) -> Result<&'static Currency<'static>, MoneyError> {
    if code.is_empty() {
        return Err(MoneyError::InvalidCurrency);
    }
    let mut found: Option<&'static Currency<'static>> = None;
    for &entry in effective_table() {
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::define_currency;

    define_currency!(RegDoc, "REGDOC", 2);

    #[test]
    fn iso_default_when_unset() {
        #[cfg(feature = "iso")]
        {
            assert_eq!(find("USD").unwrap().code(), "USD");
        }
    }

    #[cfg(target_has_atomic = "ptr")]
    #[test]
    fn set_once_and_lookup() {
        static TABLE: &[&'static Currency<'static>] = &[RegDoc::INFO];
        match set_registry(TABLE) {
            Ok(()) => {}
            Err(MoneyError::RegistryAlreadySet) => return,
            Err(other) => panic!("{other:?}"),
        }
        assert_eq!(find("REGDOC").unwrap().code(), "REGDOC");
        assert_eq!(set_registry(TABLE), Err(MoneyError::RegistryAlreadySet));
    }

    #[test]
    fn set_rejects_conflicting_scales() {
        define_currency!(RegFine, "REGDUP", 2);
        define_currency!(RegCoarse, "REGDUP", 4);
        static BAD: &[&'static Currency<'static>] = &[RegFine::INFO, RegCoarse::INFO];
        #[cfg(target_has_atomic = "ptr")]
        if installed_table().is_none() {
            assert_eq!(set_registry(BAD), Err(MoneyError::ConflictingCurrency));
        }
    }

    #[test]
    fn unchecked_install() {
        define_currency!(UncheckedMint, "UCHK", 2);
        static TABLE: &[&'static Currency<'static>] = &[UncheckedMint::INFO];
        if installed_table().is_some() {
            return;
        }
        unsafe { set_registry_unchecked(TABLE) };
        assert_eq!(find("UCHK").unwrap().code(), "UCHK");
    }
}
