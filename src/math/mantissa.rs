//! Integer amounts scaled by a [`rust_decimal::Decimal`] mantissa.

use rust_decimal::Decimal;

use crate::error::MoneyError;
use crate::math::pow10::pow10_u128;
use crate::math::ratio_scale::{scale_i64_rational, scale_i128_rational};
use crate::round::Round;

/// `round(a * num_mag / den)` with cancellation against `|a|`.
pub(crate) fn integer_mul_by_decimal(a: i64, b: Decimal, round: Round) -> Result<i64, MoneyError> {
    if b.is_zero() {
        return Ok(0);
    }
    scale_i64_rational(
        a,
        b.is_sign_negative(),
        b.mantissa().unsigned_abs(),
        pow10_u128(b.scale()).ok_or(MoneyError::Overflow)?,
        round,
    )
}

pub(crate) fn integer_div_by_decimal(a: i64, b: Decimal, round: Round) -> Result<i64, MoneyError> {
    if b.is_zero() {
        return Err(MoneyError::DivisionByZero);
    }
    scale_i64_rational(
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
    scale_i128_rational(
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
    scale_i128_rational(
        a,
        b.is_sign_negative(),
        pow10_u128(b.scale()).ok_or(MoneyError::Overflow)?,
        b.mantissa().unsigned_abs(),
        round,
    )
}
