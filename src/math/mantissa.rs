//! Integer amounts scaled by a [`rust_decimal::Decimal`] mantissa.

use rust_decimal::Decimal;

use crate::error::MoneyError;
use crate::math::div::{finish_i128, finish_i64, finish_u256};
use crate::math::pow10::pow10_u128;
use crate::math::u256::{div_mod_u192, mul_u128, mul_u64_u128, fit_i128_u128};
use crate::math::gcd_u128;
use crate::round::{self, Round};

fn scale_i64_by_mantissa(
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
        // Exact `|av| * num_mag` with sign `neg`.
        if let Some(prod) = av.checked_mul(num_mag) {
            return finish_i64(neg, prod, 0, 1, round);
        }
        // Product exceeds u128: for den==1 the rounded result is the product,
        // which cannot fit in i64 when it does not fit in u128.
        return Err(MoneyError::Overflow);
    }
    if num_mag == 1 {
        return finish_i64(neg, av / den, av % den, den, round);
    }
    if num_mag <= u128::MAX / av {
        let prod = av * num_mag;
        return finish_i64(neg, prod / den, prod % den, den, round);
    }
    // `|i64| * u128` is at most 192 bits.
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

fn scale_i128_by_mantissa(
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
        // Exact product wider than u128: fit the 256-bit magnitude (no remainder).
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

/// `round(a * num_mag / den)` with cancellation against `|a|`.
pub(crate) fn integer_mul_by_decimal(
    a: i64,
    b: Decimal,
    round: Round,
) -> Result<i64, MoneyError> {
    if b.is_zero() {
        return Ok(0);
    }
    scale_i64_by_mantissa(
        a,
        b.is_sign_negative(),
        b.mantissa().unsigned_abs(),
        pow10_u128(b.scale()).ok_or(MoneyError::Overflow)?,
        round,
    )
}

pub(crate) fn integer_div_by_decimal(
    a: i64,
    b: Decimal,
    round: Round,
) -> Result<i64, MoneyError> {
    if b.is_zero() {
        return Err(MoneyError::DivisionByZero);
    }
    scale_i64_by_mantissa(
        a,
        b.is_sign_negative(),
        pow10_u128(b.scale()).ok_or(MoneyError::Overflow)?,
        b.mantissa().unsigned_abs(),
        round,
    )
}

pub(crate) fn wide_integer_mul_by_decimal(
    a: i128,
    b: Decimal,
    round: Round,
) -> Result<i128, MoneyError> {
    if b.is_zero() {
        return Ok(0);
    }
    scale_i128_by_mantissa(
        a,
        b.is_sign_negative(),
        b.mantissa().unsigned_abs(),
        pow10_u128(b.scale()).ok_or(MoneyError::Overflow)?,
        round,
    )
}

pub(crate) fn wide_integer_div_by_decimal(
    a: i128,
    b: Decimal,
    round: Round,
) -> Result<i128, MoneyError> {
    if b.is_zero() {
        return Err(MoneyError::DivisionByZero);
    }
    scale_i128_by_mantissa(
        a,
        b.is_sign_negative(),
        pow10_u128(b.scale()).ok_or(MoneyError::Overflow)?,
        b.mantissa().unsigned_abs(),
        round,
    )
}
