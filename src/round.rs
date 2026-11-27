//! Rounding modes for an exact rational moving onto an integer.
//!
//! Names follow `java.math.RoundingMode`, plus moneyphp's two tie directions.
//! This module holds the [`Round`] policy and the small helpers that decide
//! whether a truncated quotient must be incremented. It does not perform
//! scalar or store arithmetic.

use crate::error::MoneyError;

/// How to turn an exact rational into an integer.
///
/// The ten variants are the closed set for 1.x. A new rounding mode is a major
/// API change.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Round {
    /// Nearest, ties to even.
    HalfEven,
    /// Nearest, ties away from zero.
    HalfUp,
    /// Nearest, ties toward zero.
    HalfDown,
    /// Nearest, ties toward +∞.
    HalfCeiling,
    /// Nearest, ties toward −∞.
    HalfFloor,
    /// Away from zero when any discarded digit is nonzero.
    Up,
    /// Toward zero.
    Down,
    /// Toward +∞.
    Ceiling,
    /// Toward −∞.
    Floor,
    /// Succeeds only when the discarded part is zero.
    Unnecessary,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Half {
    Less,
    Equal,
    Greater,
}

/// `2 * rem ? den`, without computing `2 * rem`.
pub(crate) fn half_u128(rem: u128, den: u128) -> Half {
    match rem.cmp(&(den / 2)) {
        core::cmp::Ordering::Less => Half::Less,
        core::cmp::Ordering::Greater => Half::Greater,
        core::cmp::Ordering::Equal => {
            if den % 2 == 0 {
                Half::Equal
            } else {
                Half::Less
            }
        }
    }
}

/// Whether the truncated-toward-zero quotient should move one unit away from
/// zero to satisfy `round`. `rem` must be nonzero. [`Round::Unnecessary`] is
/// [`MoneyError::Inexact`].
pub(crate) fn should_bump(
    quot_odd: bool,
    neg: bool,
    round: Round,
    half: Half,
) -> Result<bool, MoneyError> {
    let bump = match round {
        Round::Unnecessary => return Err(MoneyError::Inexact),
        Round::Down => false,
        Round::Up => true,
        Round::Ceiling => !neg,
        Round::Floor => neg,
        Round::HalfUp => matches!(half, Half::Equal | Half::Greater),
        Round::HalfDown => matches!(half, Half::Greater),
        Round::HalfEven => match half {
            Half::Less => false,
            Half::Greater => true,
            Half::Equal => quot_odd,
        },
        Round::HalfCeiling => {
            if neg {
                matches!(half, Half::Greater)
            } else {
                matches!(half, Half::Equal | Half::Greater)
            }
        }
        Round::HalfFloor => {
            if neg {
                matches!(half, Half::Equal | Half::Greater)
            } else {
                matches!(half, Half::Greater)
            }
        }
    };
    Ok(bump)
}