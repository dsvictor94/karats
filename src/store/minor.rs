//! Integer count of minor units. The scale is read from the currency, not stored.

use core::fmt;
use core::marker::PhantomData;

use super::sealed::Sealed;
use super::{Store, StoreOps};
use crate::error::MoneyError;
use crate::format::write_scaled;
use crate::fraction::Fraction;

/// Minor-unit store. `I` is `i64` or `i128`.
#[derive(Copy, Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct Minor<I> {
    _i: PhantomData<fn() -> I>,
}

impl<I> Sealed for Minor<I> {}

impl Store for Minor<i64> {
    type Raw = i64;
}

impl Store for Minor<i128> {
    type Raw = i128;
}

pub(crate) const fn add_i64(a: i64, b: i64) -> Result<i64, MoneyError> {
    match a.checked_add(b) {
        Some(v) => Ok(v),
        None => Err(MoneyError::Overflow),
    }
}

pub(crate) const fn sub_i64(a: i64, b: i64) -> Result<i64, MoneyError> {
    match a.checked_sub(b) {
        Some(v) => Ok(v),
        None => Err(MoneyError::Overflow),
    }
}

pub(crate) const fn neg_i64(a: i64) -> Result<i64, MoneyError> {
    match a.checked_neg() {
        Some(v) => Ok(v),
        None => Err(MoneyError::Overflow),
    }
}

pub(crate) const fn add_i128(a: i128, b: i128) -> Result<i128, MoneyError> {
    match a.checked_add(b) {
        Some(v) => Ok(v),
        None => Err(MoneyError::Overflow),
    }
}

pub(crate) const fn sub_i128(a: i128, b: i128) -> Result<i128, MoneyError> {
    match a.checked_sub(b) {
        Some(v) => Ok(v),
        None => Err(MoneyError::Overflow),
    }
}

pub(crate) const fn neg_i128(a: i128) -> Result<i128, MoneyError> {
    match a.checked_neg() {
        Some(v) => Ok(v),
        None => Err(MoneyError::Overflow),
    }
}

pub(crate) fn rem_i64(a: i64, b: i64) -> Result<i64, MoneyError> {
    if b == 0 {
        return Err(MoneyError::DivisionByZero);
    }
    if a == i64::MIN && b == -1 {
        return Ok(0);
    }
    Ok(a % b)
}

pub(crate) fn rem_i128(a: i128, b: i128) -> Result<i128, MoneyError> {
    if b == 0 {
        return Err(MoneyError::DivisionByZero);
    }
    if a == i128::MIN && b == -1 {
        return Ok(0);
    }
    Ok(a % b)
}

fn ratio_ints(a: i128, b: i128) -> Result<Fraction, MoneyError> {
    if b == 0 {
        return Err(MoneyError::DivisionByZero);
    }
    let den = b.unsigned_abs();
    // `i128::MIN.unsigned_abs()` fits in `u128` and the sign stays on `num`.
    if a == i128::MIN && den == (1u128 << 127) && b < 0 {
        return Fraction::new(1, 1);
    }
    Fraction::new(
        if b < 0 {
            a.checked_neg().ok_or(MoneyError::Overflow)?
        } else {
            a
        },
        den,
    )
}

impl StoreOps for Minor<i64> {
    fn zero() -> Self::Raw {
        0
    }
    fn add(a: Self::Raw, b: Self::Raw) -> Result<Self::Raw, MoneyError> {
        add_i64(a, b)
    }
    fn sub(a: Self::Raw, b: Self::Raw) -> Result<Self::Raw, MoneyError> {
        sub_i64(a, b)
    }
    fn neg(a: Self::Raw) -> Result<Self::Raw, MoneyError> {
        neg_i64(a)
    }
    fn rem(a: Self::Raw, b: Self::Raw) -> Result<Self::Raw, MoneyError> {
        rem_i64(a, b)
    }
    fn ratio(a: Self::Raw, b: Self::Raw) -> Result<Fraction, MoneyError> {
        ratio_ints(i128::from(a), i128::from(b))
    }
    fn write_amount(raw: Self::Raw, currency_scale: u8, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write_scaled(i128::from(raw), u32::from(currency_scale), f)
    }
    fn eq_value_ratio(raw: Self::Raw, currency_scale: u8) -> Result<(i128, u128), MoneyError> {
        scaled_ratio(i128::from(raw), u32::from(currency_scale))
    }
    fn is_zero(raw: Self::Raw) -> bool {
        raw == 0
    }
    fn signum(raw: Self::Raw) -> i8 {
        raw.signum() as i8
    }
    fn abs(raw: Self::Raw) -> Result<Self::Raw, MoneyError> {
        raw.checked_abs().ok_or(MoneyError::Overflow)
    }
}

impl StoreOps for Minor<i128> {
    fn zero() -> Self::Raw {
        0
    }
    fn add(a: Self::Raw, b: Self::Raw) -> Result<Self::Raw, MoneyError> {
        add_i128(a, b)
    }
    fn sub(a: Self::Raw, b: Self::Raw) -> Result<Self::Raw, MoneyError> {
        sub_i128(a, b)
    }
    fn neg(a: Self::Raw) -> Result<Self::Raw, MoneyError> {
        neg_i128(a)
    }
    fn rem(a: Self::Raw, b: Self::Raw) -> Result<Self::Raw, MoneyError> {
        rem_i128(a, b)
    }
    fn ratio(a: Self::Raw, b: Self::Raw) -> Result<Fraction, MoneyError> {
        ratio_ints(a, b)
    }
    fn write_amount(raw: Self::Raw, currency_scale: u8, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write_scaled(raw, u32::from(currency_scale), f)
    }
    fn eq_value_ratio(raw: Self::Raw, currency_scale: u8) -> Result<(i128, u128), MoneyError> {
        scaled_ratio(raw, u32::from(currency_scale))
    }
    fn is_zero(raw: Self::Raw) -> bool {
        raw == 0
    }
    fn signum(raw: Self::Raw) -> i8 {
        raw.signum() as i8
    }
    fn abs(raw: Self::Raw) -> Result<Self::Raw, MoneyError> {
        raw.checked_abs().ok_or(MoneyError::Overflow)
    }
}

pub(crate) fn scaled_ratio(raw: i128, scale: u32) -> Result<(i128, u128), MoneyError> {
    if raw == 0 {
        return Ok((0, 1));
    }
    if scale > 38 {
        return Err(MoneyError::Overflow);
    }
    let den = crate::wide::pow10_u128(scale)?;
    let fraction = Fraction::new(raw, den)?;
    Ok((fraction.numerator(), fraction.denominator()))
}
