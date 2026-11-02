//! Failures from arithmetic, parsing, lookup, and allocation.
//!
//! [`MoneyError`] is `Copy` and does not allocate. It does not embed a currency
//! code; the caller already has the marker or the [`crate::Currency`].

use core::fmt;

/// A recoverable money operation failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MoneyError {
    /// The result does not fit in the destination integer or decimal.
    Overflow,
    /// A divisor or a split count was zero.
    DivisionByZero,
    /// [`crate::Round::Unnecessary`] would discard a nonzero digit, or the
    /// amount text is not a plain decimal number.
    Inexact,
    /// `split` was asked for zero parts.
    SplitByZero,
    /// `allocate` was given no weights, or the output slice length does not
    /// match the weight slice.
    EmptyAllocation,
    /// Every allocation weight was zero.
    ZeroWeightSum,
    /// A fraction was constructed with a zero denominator.
    InvalidFraction,
    /// [`crate::Currency::new`] rejected the code or scale, or
    /// [`crate::Currency::find`] does not know the code.
    InvalidCurrency,
    /// The same alphabetic code is registered at two different scales.
    ConflictingCurrency,
    /// An approximate scalar was NaN or infinite.
    NonFinite,
    /// Two runtime amounts differ in code or scale.
    CurrencyMismatch,
}

impl fmt::Display for MoneyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Overflow => "money value overflowed",
            Self::DivisionByZero => "division by zero",
            Self::Inexact => "money value is not exact",
            Self::SplitByZero => "cannot split into zero parts",
            Self::EmptyAllocation => "allocation has no parts",
            Self::ZeroWeightSum => "allocation weights sum to zero",
            Self::InvalidFraction => "fraction denominator is zero",
            Self::InvalidCurrency => "invalid or unknown currency",
            Self::ConflictingCurrency => "currency code is registered at two scales",
            Self::NonFinite => "scalar is not finite",
            Self::CurrencyMismatch => "currency code or scale does not match",
        })
    }
}

#[cfg(feature = "std")]
impl std::error::Error for MoneyError {}
