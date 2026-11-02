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

fn gcd_u64(mut a: u64, mut b: u64) -> u64 {
    while b != 0 {
        let r = a % b;
        a = b;
        b = r;
    }
    a
}

fn ratio_i64(a: i64, b: i64) -> Result<Fraction, MoneyError> {
    if b == 0 {
        return Err(MoneyError::DivisionByZero);
    }
    let neg = (a < 0) ^ (b < 0);
    let mut num = a.unsigned_abs();
    let mut den = b.unsigned_abs();
    let g = gcd_u64(num, den);
    num /= g;
    den /= g;
    let numer = if neg {
        -i128::from(num)
    } else {
        i128::from(num)
    };
    Ok(Fraction::from_reduced(numer, u128::from(den)))
}

fn ratio_i128(a: i128, b: i128) -> Result<Fraction, MoneyError> {
    if b == 0 {
        return Err(MoneyError::DivisionByZero);
    }
    let neg = (a < 0) ^ (b < 0);
    let mut num = a.unsigned_abs();
    let mut den = b.unsigned_abs();
    let g = crate::wide::gcd_u128(num, den);
    num /= g;
    den /= g;
    let numer = if num == 1u128 << 127 {
        if neg {
            i128::MIN
        } else {
            return Err(MoneyError::Overflow);
        }
    } else if neg {
        -(num as i128)
    } else {
        num as i128
    };
    Ok(Fraction::from_reduced(numer, den))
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
        ratio_i64(a, b)
    }
    fn write_amount(raw: Self::Raw, currency_scale: u8, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write_scaled(i128::from(raw), u32::from(currency_scale), f)
    }
    fn eq_value_ratio(raw: Self::Raw, currency_scale: u8) -> Result<(i128, u128), MoneyError> {
        scaled_ratio(
            raw < 0,
            u128::from(raw.unsigned_abs()),
            u32::from(currency_scale),
        )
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
        ratio_i128(a, b)
    }
    fn write_amount(raw: Self::Raw, currency_scale: u8, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write_scaled(raw, u32::from(currency_scale), f)
    }
    fn eq_value_ratio(raw: Self::Raw, currency_scale: u8) -> Result<(i128, u128), MoneyError> {
        scaled_ratio(raw < 0, raw.unsigned_abs(), u32::from(currency_scale))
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

pub(crate) fn scaled_ratio(
    neg: bool,
    mut mag: u128,
    mut scale: u32,
) -> Result<(i128, u128), MoneyError> {
    if mag == 0 {
        return Ok((0, 1));
    }
    // Cancel factors of ten, then leftover factors of two and five, so
    // `100 / 10^40` becomes `1 / 10^38` instead of overflowing the power.
    let tens = trailing_tens(mag).min(scale);
    mag /= pow10_small(tens);
    scale -= tens;
    let twos = mag.trailing_zeros().min(scale);
    mag >>= twos;
    scale -= twos;
    while scale > 0 && mag % 5 == 0 {
        mag /= 5;
        scale -= 1;
    }
    let den = pow10_u128_checked(scale)?;
    let numer = if neg {
        if mag > i128::MAX as u128 {
            return Err(MoneyError::Overflow);
        }
        -(mag as i128)
    } else {
        i128::try_from(mag).map_err(|_| MoneyError::Overflow)?
    };
    Ok((numer, den))
}

fn trailing_tens(mut mag: u128) -> u32 {
    let mut n = 0u32;
    while mag % 10 == 0 && mag > 0 {
        mag /= 10;
        n += 1;
    }
    n
}

fn pow10_small(exp: u32) -> u128 {
    let mut acc = 1u128;
    for _ in 0..exp {
        acc *= 10;
    }
    acc
}

fn pow10_u128_checked(exp: u32) -> Result<u128, MoneyError> {
    crate::pow10::pow10_u128(exp)
}
