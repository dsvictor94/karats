//! Failures from arithmetic, parsing, lookup, and allocation.
//!
//! [`MoneyError`] is `Copy` and does not allocate. It does not embed a currency
//! code; the caller already has the marker or the [`crate::Currency`].

use core::fmt;

/// A recoverable money operation failed.
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MoneyError {
    /// The result does not fit in the destination integer or decimal.
    Overflow,
    /// A divisor or a split count was zero.
    DivisionByZero,
    /// [`crate::Round::Unnecessary`] would discard a nonzero digit.
    Inexact,
    /// Malformed amount text or illegal arguments to a constructor such as
    /// [`Money::from_units`](crate::Money::from_units).
    InvalidAmount,
    /// `split` was asked for zero parts.
    SplitByZero,
    /// `allocate` was given no weights.
    EmptyAllocation,
    /// Every allocation weight was zero.
    ZeroWeightSum,
    /// [`crate::Currency::new`] rejected the code or scale, or
    /// [`crate::Currency::find`] does not know the code.
    InvalidCurrency,
    /// The same alphabetic code is registered at two different scales, or two
    /// spellings that match case-insensitively but are not equal.
    ConflictingCurrency,
    /// Two runtime amounts differ in code or scale.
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
            Self::ConflictingCurrency => {
                "currency code is registered at conflicting scales or spellings"
            }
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
