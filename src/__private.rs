//! Implementation details for exported macros. Not a stable API.

pub use crate::currency::sealed::Sealed;

use crate::currency::Currency;

static PLACEHOLDER_STORAGE: Currency<'static> = match Currency::new("X", 0) {
    Ok(currency) => currency,
    Err(_) => panic!("placeholder currency"),
};

/// Array filler until `set_registry!` overwrites every slot.
pub const PLACEHOLDER: &Currency<'static> = &PLACEHOLDER_STORAGE;
