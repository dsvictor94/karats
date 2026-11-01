//! Rounding modes for an exact rational moving onto an integer.
//!
//! Names follow `java.math.RoundingMode`, plus moneyphp's two tie directions.
//! The decision compares `2 * |remainder|` with the divisor. It does not use
//! `f64`.

use crate::error::MoneyError;
use crate::wide::{U256, fit_i64, fit_i128};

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

#[derive(Clone, Copy)]
enum Half {
    Less,
    Equal,
    Greater,
}

fn half_cmp(rem: &U256, den: &U256) -> Half {
    match rem_times_two(*rem) {
        None => Half::Greater,
        Some(doubled) => match doubled.cmp(den) {
            core::cmp::Ordering::Less => Half::Less,
            core::cmp::Ordering::Equal => Half::Equal,
            core::cmp::Ordering::Greater => Half::Greater,
        },
    }
}

fn rem_times_two(rem: U256) -> Option<U256> {
    let hi_carry = rem.hi >> 127 == 1;
    if hi_carry {
        return None;
    }
    Some(U256 {
        hi: (rem.hi << 1) | (rem.lo >> 127),
        lo: rem.lo << 1,
    })
}

fn should_bump(
    quot: &U256,
    neg: bool,
    round: Round,
    rem: &U256,
    den: &U256,
) -> Result<bool, MoneyError> {
    if rem.is_zero() {
        return Ok(false);
    }
    let half = half_cmp(rem, den);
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
            Half::Equal => quot.is_odd(),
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

/// `round(numer / den)` into an `i128`, with `den > 0`.
pub(crate) fn round_div_u256(
    numer: U256,
    den: U256,
    neg: bool,
    round: Round,
) -> Result<i128, MoneyError> {
    if den.is_zero() {
        return Err(MoneyError::DivisionByZero);
    }
    let (quot, rem) = numer.div_rem(den)?;
    let bump = should_bump(&quot, neg, round, &rem, &den)?;
    let quot = if bump {
        quot.checked_add_u128(1)?
    } else {
        quot
    };
    fit_i128(neg, quot)
}

#[cfg_attr(not(feature = "decimal"), allow(dead_code))]
pub(crate) fn round_div_i128(numer: i128, den: u128, round: Round) -> Result<i128, MoneyError> {
    if den == 0 {
        return Err(MoneyError::DivisionByZero);
    }
    let neg = numer < 0;
    round_div_u256(
        U256::from_u128(numer.unsigned_abs()),
        U256::from_u128(den),
        neg,
        round,
    )
}

/// `round(mag * 10^exp / den)` into an `i128`.
pub(crate) fn mul_div_pow10(
    neg: bool,
    mag: u128,
    exp: u32,
    den: u128,
    round: Round,
) -> Result<i128, MoneyError> {
    use crate::wide::{U256, pow10};
    if den == 0 {
        return Err(MoneyError::DivisionByZero);
    }
    if mag == 0 {
        return Ok(0);
    }
    if exp == 0 {
        return round_div_u256(U256::from_u128(mag), U256::from_u128(den), neg, round);
    }
    // A quotient that fits in `i128` cannot need a product wider than 256 bits
    // when `den` fits in `u128`. `10^78` is already past that bound.
    if exp > 77 {
        return Err(MoneyError::Overflow);
    }
    let prod = pow10(exp)?.mul_u128(mag)?;
    round_div_u256(prod, U256::from_u128(den), neg, round)
}

/// `round(value * num_mag / den)` into `i64` or `i128`.
///
/// `num_neg` is the sign of the scalar. A zero magnitude yields zero for every
/// mode, including [`Round::Unnecessary`].
pub(crate) fn mul_div_fit(
    value: i128,
    num_neg: bool,
    num_mag: u128,
    den: u128,
    round: Round,
    into_i64: bool,
) -> Result<i128, MoneyError> {
    if den == 0 {
        return Err(MoneyError::DivisionByZero);
    }
    if value == 0 || num_mag == 0 {
        return Ok(0);
    }
    let neg = (value < 0) ^ num_neg;
    let prod = crate::wide::mul_u128(value.unsigned_abs(), num_mag);
    let mut rounded = round_div_u256(prod, U256::from_u128(den), neg, round)?;
    if into_i64 {
        let mag = if rounded == i128::MIN {
            U256::from_u128(1u128 << 127)
        } else {
            U256::from_u128(rounded.unsigned_abs())
        };
        let narrow = fit_i64(rounded < 0, mag)?;
        rounded = i128::from(narrow);
    }
    Ok(rounded)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn q(numer: i32, den: u128, round: Round) -> i128 {
        round_div_i128(i128::from(numer), den, round).unwrap()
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
            assert_eq!(q(numer, den, mode), exp, "{numer}/{den} via {mode:?}");
        }
    }

    #[test]
    fn rounding_table() {
        // 1.5, 2.5, -1.5, -2.5, 1.1, -1.1
        row(3, 2, [2, 2, 1, 2, 1, 2, 1, 2, 1]);
        row(5, 2, [2, 3, 2, 3, 2, 3, 2, 3, 2]);
        row(-3, 2, [-2, -2, -1, -1, -2, -2, -1, -1, -2]);
        row(-5, 2, [-2, -3, -2, -2, -3, -3, -2, -2, -3]);
        row(11, 10, [1, 1, 1, 1, 1, 2, 1, 2, 1]);
        row(-11, 10, [-1, -1, -1, -1, -1, -2, -1, -1, -2]);
    }

    #[test]
    fn unnecessary() {
        assert_eq!(round_div_i128(10, 2, Round::Unnecessary).unwrap(), 5);
        assert_eq!(
            round_div_i128(1, 2, Round::Unnecessary),
            Err(MoneyError::Inexact)
        );
        assert_eq!(
            round_div_i128(1, 0, Round::Down),
            Err(MoneyError::DivisionByZero)
        );
    }
}
