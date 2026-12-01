//! Failures from arithmetic, parsing, lookup, and allocation.
//!
//! [`MoneyError`] is `Copy` and does not allocate. It does not embed a currency
//! code; the caller already has the marker or the [`crate::Currency`].

use core::fmt;

/// A recoverable money operation failed.
///
/// [`Copy`](Copy), and it does not embed a currency code. Operators panic
/// instead of returning [`Overflow`](Self::Overflow). The set of variants is
/// [`non_exhaustive`](https://doc.rust-lang.org/reference/attributes/type_system.html#the-non_exhaustive-attribute).
/// Match with a wildcard.
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MoneyError {
    /// The result does not fit in the store.
    ///
    /// Checked arithmetic, casts, parsing, and allocation. Operators panic
    /// on this condition instead of returning it.
    Overflow,
    /// A divisor was zero.
    ///
    /// [`crate::Money::checked_div`] and [`crate::Money::checked_rem`]. A zero
    /// split count is [`SplitByZero`](Self::SplitByZero), not this variant.
    DivisionByZero,
    /// [`crate::Round::Unnecessary`] would discard a nonzero digit.
    ///
    /// Also returned by casts and by `parse` / `parse_amount` when the text
    /// continues past the destination scale with a nonzero digit. A trailing
    /// zero does not count.
    Inexact,
    /// The amount text is malformed, or the display tag is not `CODE amount`.
    ///
    /// Amount text is an optional ASCII sign and one decimal point. Spaces,
    /// grouping marks, and a missing amount are rejected. A bad currency code
    /// is [`InvalidCurrency`](Self::InvalidCurrency) or
    /// [`CurrencyMismatch`](Self::CurrencyMismatch).
    InvalidAmount,
    /// `split_array`, `split_into`, or `split_vec` was asked for zero parts.
    SplitByZero,
    /// `allocate_into` or `allocate_vec` was given an empty weight list.
    ///
    /// A length mismatch between `weights` and `out` panics instead.
    EmptyAllocation,
    /// Every allocation weight was zero.
    ZeroWeightSum,
    /// [`crate::Currency::new`] rejected the code or scale, or
    /// [`crate::Currency::find`] does not know the code.
    ///
    /// Codes are 1 to 16 ASCII letters or digits. Scales are
    /// `0..=`[`crate::MAX_CURRENCY_SCALE`]. Lookup is case-sensitive. On
    /// [`AnyMoney`](crate::AnyMoney) serde decode, an unregistered `currency`
    /// field is this variant.
    InvalidCurrency,
    /// The same code is registered at two scales.
    ///
    /// `Currency::find` returns this instead of picking an entry, and
    /// [`crate::set_registry`] rejects tables that contain such a pair.
    /// Same code and same scale is not a conflict.
    ConflictingCurrency,
    /// [`crate::set_registry`] was called after the global registry was already set.
    RegistryAlreadySet,
    /// Code or scale differs.
    ///
    /// [`crate::AnyMoney`] checked ops and `try_sum`, `try_into_static`,
    /// [`crate::CurrencyGuard`] adopt and brand conversions, and `parse` when
    /// the tag is present but is not the expected code. Two static markers, or
    /// two different brands, do not compile, so they never produce this error.
    CurrencyMismatch,
}

impl fmt::Display for MoneyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Overflow => "money value overflowed",
            Self::DivisionByZero => "division by zero",
            Self::Inexact => "money value is not exact",
            Self::InvalidAmount => "money amount is invalid",
            Self::SplitByZero => "cannot split into zero parts",
            Self::EmptyAllocation => "allocation has no parts",
            Self::ZeroWeightSum => "allocation weights sum to zero",
            Self::InvalidCurrency => "invalid or unknown currency",
            Self::ConflictingCurrency => "currency code is registered at two different scales",
            Self::RegistryAlreadySet => "currency registry was already set",
            Self::CurrencyMismatch => "currency code or scale does not match",
        })
    }
}

impl core::error::Error for MoneyError {}

/// Panic text for exact scalar multiply operators on money.
pub(crate) fn expect_mul_exact<T>(result: Result<T, MoneyError>) -> T {
    match result {
        Ok(value) => value,
        Err(MoneyError::Inexact) => panic!("money multiplication was not exact"),
        Err(_) => panic!("money multiplication overflowed"),
    }
}
