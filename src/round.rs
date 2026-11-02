//! Rounding modes for an exact rational moving onto an integer.
//!
//! Names follow `java.math.RoundingMode`, plus moneyphp's two tie directions.
//! The decision compares `2 * |remainder|` with the divisor by testing the
//! remainder against `divisor / 2`, so the comparison itself does not overflow.
//! It does not use `f64`.
//!
//! `i64` division stays on `u64` magnitudes. A product of an `i64` magnitude and
//! a `u64` factor is divided with `u128`. Only an `i64 * u128` product that
//! does not fit in `u128` uses a 192-bit limb pair. `i128 * u128` products that
//! do not fit in `u128` use [`crate::wide::U256`].

use crate::error::MoneyError;
use crate::pow10::{pow10_i64, pow10_i128, pow10_u64, pow10_u128};
use crate::wide::{U256, fit_i128, mul_u128};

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

/// `2 * rem ? den`, without computing `2 * rem`.
fn half_u64(rem: u64, den: u64) -> Half {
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

fn half_u128(rem: u128, den: u128) -> Half {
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

fn should_bump(quot_odd: bool, neg: bool, round: Round, half: Half) -> Result<bool, MoneyError> {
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

pub(crate) fn fit_i64_u64(neg: bool, mag: u64) -> Result<i64, MoneyError> {
    if mag == 0 {
        return Ok(0);
    }
    if neg {
        if mag == 1u64 << 63 {
            Ok(i64::MIN)
        } else if mag > i64::MAX as u64 {
            Err(MoneyError::Overflow)
        } else {
            Ok(-(mag as i64))
        }
    } else if mag > i64::MAX as u64 {
        Err(MoneyError::Overflow)
    } else {
        Ok(mag as i64)
    }
}

pub(crate) fn fit_i128_u128(neg: bool, mag: u128) -> Result<i128, MoneyError> {
    if mag == 0 {
        return Ok(0);
    }
    if neg {
        if mag == 1u128 << 127 {
            Ok(i128::MIN)
        } else if mag > i128::MAX as u128 {
            Err(MoneyError::Overflow)
        } else {
            Ok(-(mag as i128))
        }
    } else {
        i128::try_from(mag).map_err(|_| MoneyError::Overflow)
    }
}

fn finish_i64(
    neg: bool,
    quot: Option<u128>,
    rem: u128,
    den: u128,
    round: Round,
) -> Result<i64, MoneyError> {
    let Some(quot) = quot else {
        // Magnitude is at least `2^64`. An inexact `Unnecessary` division
        // reports that before overflow.
        if rem != 0 {
            should_bump(false, neg, round, half_u128(rem, den))?;
        }
        return Err(MoneyError::Overflow);
    };
    if rem != 0 {
        let bump = should_bump((quot & 1) == 1, neg, round, half_u128(rem, den))?;
        let mag = if bump {
            quot.checked_add(1).ok_or(MoneyError::Overflow)?
        } else {
            quot
        };
        return fit_i64_from_u128(neg, mag);
    }
    fit_i64_from_u128(neg, quot)
}

fn fit_i64_from_u128(neg: bool, mag: u128) -> Result<i64, MoneyError> {
    if mag > u128::from(u64::MAX) {
        return Err(MoneyError::Overflow);
    }
    fit_i64_u64(neg, mag as u64)
}

fn finish_i128(
    neg: bool,
    quot: u128,
    rem: u128,
    den: u128,
    round: Round,
) -> Result<i128, MoneyError> {
    if rem != 0 {
        let bump = should_bump((quot & 1) == 1, neg, round, half_u128(rem, den))?;
        let mag = if bump {
            quot.checked_add(1).ok_or(MoneyError::Overflow)?
        } else {
            quot
        };
        return fit_i128_u128(neg, mag);
    }
    fit_i128_u128(neg, quot)
}

/// `round(numer / den)` on `i64`, with the sign of the mathematical quotient.
pub(crate) fn round_div_i64(numer: i64, den: i64, round: Round) -> Result<i64, MoneyError> {
    if den == 0 {
        return Err(MoneyError::DivisionByZero);
    }
    let neg = (numer < 0) ^ (den < 0);
    let numer = u128::from(numer.unsigned_abs());
    let den = u128::from(den.unsigned_abs());
    finish_i64(neg, Some(numer / den), numer % den, den, round)
}

/// `round(numer / den)` into an `i128`. `den` may exceed `i128::MAX`.
pub(crate) fn round_div_i128(numer: i128, den: u128, round: Round) -> Result<i128, MoneyError> {
    round_div_u128(numer < 0, numer.unsigned_abs(), den, round)
}

/// `round(numer / den)` for nonnegative magnitudes.
pub(crate) fn round_div_u128(
    neg: bool,
    numer: u128,
    den: u128,
    round: Round,
) -> Result<i128, MoneyError> {
    if den == 0 {
        return Err(MoneyError::DivisionByZero);
    }
    finish_i128(neg, numer / den, numer % den, den, round)
}

/// `round(|value| * num_mag / den)` into `i64`.
///
/// A zero magnitude yields zero for every mode, including [`Round::Unnecessary`].
pub(crate) fn mul_div_i64(
    value: i64,
    num_neg: bool,
    mut num_mag: u128,
    mut den: u128,
    round: Round,
) -> Result<i64, MoneyError> {
    if den == 0 {
        return Err(MoneyError::DivisionByZero);
    }
    if value == 0 || num_mag == 0 {
        return Ok(0);
    }
    let g = crate::wide::gcd_u128(num_mag, den);
    num_mag /= g;
    den /= g;
    let neg = (value < 0) ^ num_neg;
    if den == 1 && num_mag <= i64::MAX as u128 {
        let factor = if num_neg {
            -(num_mag as i64)
        } else {
            num_mag as i64
        };
        return value.checked_mul(factor).ok_or(MoneyError::Overflow);
    }
    if den == 1 {
        // `|factor| > i64::MAX` and `value != 0`, so the product does not fit.
        return Err(MoneyError::Overflow);
    }
    if num_mag == 1 && den <= i64::MAX as u128 {
        let divisor = if num_neg { -(den as i64) } else { den as i64 };
        return round_div_i64(value, divisor, round);
    }
    let mag = u128::from(value.unsigned_abs());
    if num_mag <= u128::MAX / mag {
        let prod = mag * num_mag;
        return finish_i64(neg, Some(prod / den), prod % den, den, round);
    }
    let (hi, lo) = mul_u64_u128(value.unsigned_abs(), num_mag);
    let (quot, rem) = div_mod_u192(hi, lo, den);
    finish_i64(neg, quot, rem, den, round)
}

/// `round(|value| * num_mag / den)` into `i128`.
pub(crate) fn mul_div_i128(
    value: i128,
    num_neg: bool,
    mut num_mag: u128,
    mut den: u128,
    round: Round,
) -> Result<i128, MoneyError> {
    if den == 0 {
        return Err(MoneyError::DivisionByZero);
    }
    if value == 0 || num_mag == 0 {
        return Ok(0);
    }
    let g = crate::wide::gcd_u128(num_mag, den);
    num_mag /= g;
    den /= g;
    let neg = (value < 0) ^ num_neg;
    if den == 1 {
        if num_mag <= i128::MAX as u128 {
            let factor = if num_neg {
                -(num_mag as i128)
            } else {
                num_mag as i128
            };
            return value.checked_mul(factor).ok_or(MoneyError::Overflow);
        }
        if num_mag == 1u128 << 127 && num_neg {
            return value.checked_mul(i128::MIN).ok_or(MoneyError::Overflow);
        }
        // Positive `2^127` fits only as `value == -1`. Any larger magnitude does not.
        if num_mag == 1u128 << 127 && !num_neg && value == -1 {
            return Ok(i128::MIN);
        }
        return Err(MoneyError::Overflow);
    }
    let mag = value.unsigned_abs();
    if num_mag != 0 && mag <= u128::MAX / num_mag {
        let prod = mag * num_mag;
        return finish_i128(neg, prod / den, prod % den, den, round);
    }
    let prod = mul_u128(mag, num_mag);
    round_u256_by_u128(prod, den, neg, round)
}

/// `round(mag * 10^exp / den)` into an `i128`.
pub(crate) fn mul_div_pow10(
    neg: bool,
    mag: u128,
    exp: u32,
    den: u128,
    round: Round,
) -> Result<i128, MoneyError> {
    if den == 0 {
        return Err(MoneyError::DivisionByZero);
    }
    if mag == 0 {
        return Ok(0);
    }
    if exp == 0 {
        return finish_i128(neg, mag / den, mag % den, den, round);
    }
    if exp <= 38 {
        let factor = pow10_u128(exp)?;
        if mag <= u128::MAX / factor {
            let prod = mag * factor;
            return finish_i128(neg, prod / den, prod % den, den, round);
        }
        let prod = mul_u128(mag, factor);
        return round_u256_by_u128(prod, den, neg, round);
    }
    // `10^78` is wider than 256 bits. A quotient that fits in `i128` cannot
    // need a wider product when `den` itself fits in `u128`.
    if exp > 77 {
        return Err(MoneyError::Overflow);
    }
    let prod = crate::wide::pow10(exp)?.mul_u128(mag)?;
    round_u256_by_u128(prod, den, neg, round)
}

fn round_u256_by_u128(numer: U256, den: u128, neg: bool, round: Round) -> Result<i128, MoneyError> {
    if den == 0 {
        return Err(MoneyError::DivisionByZero);
    }
    let (quot, rem) = numer.div_rem_u128(den)?;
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
    fit_i128(neg, quot)
}

/// Change scale by an exact power of ten. The result has to fit in `i64`.
pub(crate) fn rescale_i64(value: i64, from: u32, to: u32, round: Round) -> Result<i64, MoneyError> {
    if from == to || value == 0 {
        return Ok(value);
    }
    if to > from {
        let factor = pow10_i64(to - from).ok_or(MoneyError::Overflow)?;
        return value.checked_mul(factor).ok_or(MoneyError::Overflow);
    }
    let exp = from - to;
    if let Some(factor) = pow10_i64(exp) {
        return round_div_i64(value, factor, round);
    }
    // Every `|i64|` is strictly less than `10^19`, so the quotient is 0.
    let neg = value < 0;
    let half = if exp == 19 {
        half_u64(
            value.unsigned_abs(),
            pow10_u64(19).expect("10^19 fits in u64"),
        )
    } else {
        // `2 * |i64|` is at most `2^64`, which is strictly less than `10^20`.
        Half::Less
    };
    if should_bump(false, neg, round, half)? {
        Ok(if neg { -1 } else { 1 })
    } else {
        Ok(0)
    }
}

/// Change scale by an exact power of ten. The result has to fit in `i128`.
pub(crate) fn rescale_i128(
    value: i128,
    from: u32,
    to: u32,
    round: Round,
) -> Result<i128, MoneyError> {
    if from == to || value == 0 {
        return Ok(value);
    }
    if to > from {
        let factor = pow10_i128(to - from).ok_or(MoneyError::Overflow)?;
        return value.checked_mul(factor).ok_or(MoneyError::Overflow);
    }
    let exp = from - to;
    if let Some(factor) = pow10_i128(exp) {
        return round_div_i128(value, factor as u128, round);
    }
    // `2 * |i128|` is `2^128`, which is strictly less than `10^39`.
    let neg = value < 0;
    if should_bump(false, neg, round, Half::Less)? {
        Ok(if neg { -1 } else { 1 })
    } else {
        Ok(0)
    }
}

/// Scale an `i64` into an `i128`. Widening the scale can need the extra bits.
pub(crate) fn rescale_i64_to_i128(
    value: i64,
    from: u32,
    to: u32,
    round: Round,
) -> Result<i128, MoneyError> {
    if to > from {
        if value == 0 {
            return Ok(0);
        }
        let factor = pow10_i128(to - from).ok_or(MoneyError::Overflow)?;
        return i128::from(value)
            .checked_mul(factor)
            .ok_or(MoneyError::Overflow);
    }
    Ok(i128::from(rescale_i64(value, from, to, round)?))
}

/// `a * b` as `hi * 2^64 + lo` with `lo < 2^64`.
fn mul_u64_u128(a: u64, b: u128) -> (u128, u64) {
    let b_lo = b as u64;
    let b_hi = (b >> 64) as u64;
    let a = u128::from(a);
    let p_lo = a * u128::from(b_lo);
    let p_hi = a * u128::from(b_hi);
    let lo = p_lo as u64;
    let hi = p_hi + (p_lo >> 64);
    (hi, lo)
}

/// Divide `hi * 2^64 + lo` by `den`.
///
/// The dividend is the product of a `u64` and a `u128`, at most 192 bits.
/// `None` means the quotient does not fit in `u128` (and therefore not in `i64`).
fn div_mod_u192(hi: u128, lo: u64, den: u128) -> (Option<u128>, u128) {
    if hi == 0 {
        let n = u128::from(lo);
        return (Some(n / den), n % den);
    }
    if den <= u128::from(u64::MAX) {
        let q_hi = hi / den;
        let r_hi = hi % den;
        let low = (r_hi << 64) | u128::from(lo);
        let q_lo = low / den;
        let rem = low % den;
        if q_hi > u128::from(u64::MAX) {
            return (None, rem);
        }
        return (Some((q_hi << 64) + q_lo), rem);
    }
    // `P % den == ((hi % den) * 2^64 + lo) % den`.
    let r_hi = hi % den;
    let (q_lo, rem) = div_mod_u128_lt(r_hi, lo, den);
    if hi >= den {
        (None, rem)
    } else {
        (Some(u128::from(q_lo)), rem)
    }
}

/// `hi < den`, `den > u64::MAX`, so the quotient fits in `u64`.
fn div_mod_u128_lt(hi: u128, lo: u64, den: u128) -> (u64, u128) {
    let mut low = 0u64;
    let mut high = u64::MAX;
    while low < high {
        let mid = low + (u128::from(high) - u128::from(low)).div_ceil(2) as u64;
        let (ph, pl) = mul_u64_u128(mid, den);
        if ph < hi || (ph == hi && pl <= lo) {
            low = mid;
        } else {
            high = mid - 1;
        }
    }
    let (ph, pl) = mul_u64_u128(low, den);
    let (rh, rl) = if lo >= pl {
        (hi - ph, lo - pl)
    } else {
        (hi - ph - 1, lo.wrapping_sub(pl))
    };
    let rem = (rh << 64) | u128::from(rl);
    (low, rem)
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
    fn unnecessary_and_min_division() {
        assert_eq!(round_div_i128(10, 2, Round::Unnecessary).unwrap(), 5);
        assert_eq!(
            round_div_i128(1, 2, Round::Unnecessary),
            Err(MoneyError::Inexact)
        );
        assert_eq!(
            round_div_i128(1, 0, Round::Down),
            Err(MoneyError::DivisionByZero)
        );
        assert_eq!(
            round_div_i64(i64::MIN, -1, Round::Down),
            Err(MoneyError::Overflow)
        );
        assert_eq!(
            round_div_i64(i64::MIN, 2, Round::Down).unwrap(),
            i64::MIN / 2
        );
        assert_eq!(
            round_div_i128(i128::MIN, 2, Round::Down).unwrap(),
            i128::MIN / 2
        );
        assert_eq!(
            mul_div_i128(i128::MIN, true, 1, 1, Round::Down),
            Err(MoneyError::Overflow)
        );
    }

    #[test]
    fn i64_fraction_uses_i128_and_wide_scalar_does_not_false_overflow() {
        assert_eq!(
            mul_div_i64(1999, false, 875, 10_000, Round::HalfUp).unwrap(),
            175
        );
        let num = (1u128 << 100) + 1;
        let den = 1u128 << 100;
        assert_eq!(mul_div_i64(10, false, num, den, Round::Down).unwrap(), 10);
        assert_eq!(
            mul_div_i64(i64::MAX, false, u128::MAX, u128::MAX, Round::Down).unwrap(),
            i64::MAX
        );
        // `|i64::MIN| * (2^65 + 1)` does not fit in `u128`. The quotient is
        // `-2^63 - 0.25`: below half, so half modes stay at `i64::MIN` and
        // `Up` does not fit.
        let num = (1u128 << 65) + 1;
        let den = 1u128 << 65;
        assert_eq!(
            mul_div_i64(i64::MIN, false, num, den, Round::Down).unwrap(),
            i64::MIN
        );
        assert_eq!(
            mul_div_i64(i64::MIN, false, num, den, Round::HalfUp).unwrap(),
            i64::MIN
        );
        assert_eq!(
            mul_div_i64(i64::MIN, false, num, den, Round::Up),
            Err(MoneyError::Overflow)
        );
        assert_eq!(
            mul_div_i64(i64::MIN, false, num, den, Round::Unnecessary),
            Err(MoneyError::Inexact)
        );
        assert_eq!(
            mul_div_i128(i128::MAX, false, 3, 5, Round::Down).unwrap(),
            (i128::MAX / 5) * 3 + ((i128::MAX % 5) * 3) / 5
        );
    }

    #[test]
    fn rescale_stays_on_the_native_width() {
        assert_eq!(rescale_i64(19, 0, 2, Round::Unnecessary).unwrap(), 1900);
        assert_eq!(
            rescale_i64(i64::MAX, 0, 1, Round::Down),
            Err(MoneyError::Overflow)
        );
        assert_eq!(
            rescale_i64(1, 0, 19, Round::Down),
            Err(MoneyError::Overflow)
        );
        assert_eq!(
            rescale_i64(6_000_000_000_000_000_000, 19, 0, Round::HalfUp).unwrap(),
            1
        );
        assert_eq!(
            rescale_i64(4_000_000_000_000_000_000, 19, 0, Round::HalfUp).unwrap(),
            0
        );
        assert_eq!(
            rescale_i64(4_000_000_000_000_000_000, 19, 0, Round::Up).unwrap(),
            1
        );
        assert_eq!(
            rescale_i64(-4_000_000_000_000_000_000, 19, 0, Round::Floor).unwrap(),
            -1
        );
        assert_eq!(rescale_i64(1, 40, 0, Round::Up).unwrap(), 1);
        assert_eq!(rescale_i64(1, 40, 0, Round::Down).unwrap(), 0);
        assert_eq!(
            rescale_i64(1, 40, 0, Round::Unnecessary),
            Err(MoneyError::Inexact)
        );
        assert_eq!(rescale_i128(1, 80, 0, Round::Up).unwrap(), 1);
        assert_eq!(rescale_i128(1, 80, 0, Round::Down).unwrap(), 0);
        assert_eq!(
            rescale_i128(1, 0, 39, Round::Down),
            Err(MoneyError::Overflow)
        );
        assert_eq!(
            rescale_i64_to_i128(i64::MAX, 0, 19, Round::Unnecessary).unwrap(),
            i128::from(i64::MAX) * pow10_i128(19).unwrap()
        );
    }
}
