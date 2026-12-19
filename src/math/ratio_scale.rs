//! Integer amounts scaled by an exact signed rational.

use crate::error::MoneyError;
use crate::math::div::{finish_i64, finish_i128, finish_u256};
use crate::math::gcd_u128;
use crate::math::u256::{div_mod_u192, fit_i128_u128, mul_u64_u128, mul_u128};
use crate::ratio::Ratio;
use crate::round::{self, Round};

pub(crate) fn scale_i64_rational(
    a: i64,
    num_neg: bool,
    mut num_mag: u128,
    mut den: u128,
    round: Round,
) -> Result<i64, MoneyError> {
    if den == 0 {
        return Err(MoneyError::DivisionByZero);
    }
    if a == 0 || num_mag == 0 {
        return Ok(0);
    }
    let mut av = u128::from(a.unsigned_abs());
    let g = gcd_u128(av, den);
    av /= g;
    den /= g;
    let g = gcd_u128(num_mag, den);
    num_mag /= g;
    den /= g;
    let neg = (a < 0) ^ num_neg;
    scale_i64_mags(neg, av, num_mag, den, round)
}

fn scale_i64_mags(
    neg: bool,
    av: u128,
    num_mag: u128,
    den: u128,
    round: Round,
) -> Result<i64, MoneyError> {
    if den == 1 {
        if let Some(prod) = av.checked_mul(num_mag) {
            return finish_i64(neg, prod, 0, 1, round);
        }
        return Err(MoneyError::Overflow);
    }
    if num_mag == 1 {
        return finish_i64(neg, av / den, av % den, den, round);
    }
    if num_mag <= u128::MAX / av {
        let prod = av * num_mag;
        return finish_i64(neg, prod / den, prod % den, den, round);
    }
    let (hi, lo) = mul_u64_u128(av as u64, num_mag);
    let (quot, rem) = div_mod_u192(hi, lo, den);
    match quot {
        None => {
            if rem != 0 {
                round::should_bump(false, neg, round, round::half_u128(rem, den))?;
            }
            Err(MoneyError::Overflow)
        }
        Some(q) => finish_i64(neg, q, rem, den, round),
    }
}

pub(crate) fn scale_i128_rational(
    a: i128,
    num_neg: bool,
    mut num_mag: u128,
    mut den: u128,
    round: Round,
) -> Result<i128, MoneyError> {
    if den == 0 {
        return Err(MoneyError::DivisionByZero);
    }
    if a == 0 || num_mag == 0 {
        return Ok(0);
    }
    let mut av = a.unsigned_abs();
    let g = gcd_u128(av, den);
    av /= g;
    den /= g;
    let g = gcd_u128(num_mag, den);
    num_mag /= g;
    den /= g;
    let neg = (a < 0) ^ num_neg;

    if den == 1 {
        if let Some(prod) = av.checked_mul(num_mag) {
            return finish_i128(neg, prod, 0, 1, round);
        }
        let mag = mul_u128(av, num_mag);
        if mag.hi() != 0 {
            return Err(MoneyError::Overflow);
        }
        return fit_i128_u128(neg, mag.lo());
    }
    if num_mag == 1 {
        return finish_i128(neg, av / den, av % den, den, round);
    }
    if num_mag <= u128::MAX / av {
        let prod = av * num_mag;
        return finish_i128(neg, prod / den, prod % den, den, round);
    }
    let (quot, rem) = mul_u128(av, num_mag).div_rem_u128(den)?;
    finish_u256(neg, quot, rem, den, round)
}

#[inline]
pub(crate) fn integer_scale_mul_i64(
    raw: i64,
    ratio: Ratio,
    round: Round,
) -> Result<i64, MoneyError> {
    if ratio.is_zero() {
        return Ok(0);
    }
    let num_neg = ratio.numer() < 0;
    scale_i64_rational(
        raw,
        num_neg,
        ratio.numer().unsigned_abs(),
        ratio.denom(),
        round,
    )
}

#[inline]
pub(crate) fn integer_scale_div_i64(
    raw: i64,
    ratio: Ratio,
    round: Round,
) -> Result<i64, MoneyError> {
    if ratio.is_zero() {
        return Err(MoneyError::DivisionByZero);
    }
    if raw == 0 {
        return Ok(0);
    }
    let num_neg = ratio.numer() < 0;
    scale_i64_rational(
        raw,
        num_neg,
        ratio.denom(),
        ratio.numer().unsigned_abs(),
        round,
    )
}

#[inline]
pub(crate) fn integer_scale_mul_i128(
    raw: i128,
    ratio: Ratio,
    round: Round,
) -> Result<i128, MoneyError> {
    if ratio.is_zero() {
        return Ok(0);
    }
    let num_neg = ratio.numer() < 0;
    scale_i128_rational(
        raw,
        num_neg,
        ratio.numer().unsigned_abs(),
        ratio.denom(),
        round,
    )
}

#[inline]
pub(crate) fn integer_scale_div_i128(
    raw: i128,
    ratio: Ratio,
    round: Round,
) -> Result<i128, MoneyError> {
    if ratio.is_zero() {
        return Err(MoneyError::DivisionByZero);
    }
    if raw == 0 {
        return Ok(0);
    }
    let num_neg = ratio.numer() < 0;
    scale_i128_rational(
        raw,
        num_neg,
        ratio.denom(),
        ratio.numer().unsigned_abs(),
        round,
    )
}
