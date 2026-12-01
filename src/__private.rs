//! Implementation details for exported macros. Not a stable API.

pub use crate::currency::sealed::Sealed;

use crate::currency::Currency;

#[allow(dead_code)]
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

static PLACEHOLDER_STORAGE: Currency<'static> = match Currency::new("X", 0) {
    Ok(currency) => currency,
    Err(_) => panic!("placeholder currency"),
};

/// Array filler until `set_registry!` overwrites every slot.
pub const PLACEHOLDER: &Currency<'static> = &PLACEHOLDER_STORAGE;
