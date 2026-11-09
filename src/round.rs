//! Rounding modes for an exact rational moving onto an integer.
//!
//! Names follow `java.math.RoundingMode`, plus moneyphp's two tie directions.
//! This module holds the [`Round`] policy and the small helpers that decide
//! whether a truncated quotient must be incremented. It does not perform
//! scalar or store arithmetic.

use crate::error::MoneyError;

/// How to turn an exact rational into an integer.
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
pub(crate) fn half_u64(rem: u64, den: u64) -> Half {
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

/// Apply [`should_bump`] to an unsigned truncated quotient and fit `i64`.
#[cfg(any(feature = "rational", feature = "decimal"))]
pub(crate) fn finish_i64(
    neg: bool,
    quot: u128,
    rem: u128,
    den: u128,
    round: Round,
) -> Result<i64, MoneyError> {
    let mag = if rem != 0 {
        let bump = should_bump((quot & 1) == 1, neg, round, half_u128(rem, den))?;
        if bump {
            quot.checked_add(1).ok_or(MoneyError::Overflow)?
        } else {
            quot
        }
    } else {
        quot
    };
    if mag > u128::from(u64::MAX) {
        return Err(MoneyError::Overflow);
    }
    crate::wide::fit_i64_u64(neg, mag as u64)
}

/// Apply [`should_bump`] to an unsigned truncated quotient and fit `i128`.
pub(crate) fn finish_i128(
    neg: bool,
    quot: u128,
    rem: u128,
    den: u128,
    round: Round,
) -> Result<i128, MoneyError> {
    let mag = if rem != 0 {
        let bump = should_bump((quot & 1) == 1, neg, round, half_u128(rem, den))?;
        if bump {
            quot.checked_add(1).ok_or(MoneyError::Overflow)?
        } else {
            quot
        }
    } else {
        quot
    };
    crate::wide::fit_i128_u128(neg, mag)
}

/// Apply rounding to a 256-bit truncated quotient.
#[cfg(any(feature = "rational", feature = "decimal"))]
pub(crate) fn finish_u256(
    neg: bool,
    quot: crate::wide::U256,
    rem: u128,
    den: u128,
    round: Round,
) -> Result<i128, MoneyError> {
    let quot = if rem != 0 {
        let bump = should_bump(quot.is_odd(), neg, round, half_u128(rem, den))?;
        if bump {
            quot.checked_add_u128(1)?
        } else {
            quot
        }
    } else {
        quot
    };
    crate::wide::fit_i128(neg, quot)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn decide(numer: i32, den: u128, round: Round) -> i128 {
        let neg = numer < 0;
        let numer = u128::from(numer.unsigned_abs());
        finish_i128(neg, numer / den, numer % den, den, round).unwrap()
    }

    fn row(numer: i32, den: u128, expected: [i128; 9]) {
        let modes = [
            Round::HalfEven,
            Round::HalfUp,
            Round::HalfDown,
            Round::HalfCeiling,
            Round::HalfFloor,
            Round::Up,
            Round::Down,
            Round::Ceiling,
            Round::Floor,
        ];
        for (mode, exp) in modes.into_iter().zip(expected) {
            assert_eq!(decide(numer, den, mode), exp, "{numer}/{den} via {mode:?}");
        }
    }

    #[test]
    fn rounding_table() {
        row(3, 2, [2, 2, 1, 2, 1, 2, 1, 2, 1]);
        row(5, 2, [2, 3, 2, 3, 2, 3, 2, 3, 2]);
        row(-3, 2, [-2, -2, -1, -1, -2, -2, -1, -1, -2]);
        row(-5, 2, [-2, -3, -2, -2, -3, -3, -2, -2, -3]);
        row(11, 10, [1, 1, 1, 1, 1, 2, 1, 2, 1]);
        row(-11, 10, [-1, -1, -1, -1, -1, -2, -1, -1, -2]);
    }

    #[test]
    fn unnecessary_rejects_nonzero_remainder() {
        assert_eq!(finish_i128(false, 5, 0, 2, Round::Unnecessary).unwrap(), 5);
        assert_eq!(
            finish_i128(false, 0, 1, 2, Round::Unnecessary),
            Err(MoneyError::Inexact)
        );
    }
}
