use core::cmp::Ordering;

use rust_decimal::Decimal;

use crate::error::MoneyError;
use crate::math::gcd_u128;
use crate::math::pow10::{pow10_u128, POW10_U128};
use crate::math::u256::{mul_u128, U256};
use crate::round::{self, Half, Round};


pub(crate) const DEC_SCALE_MAX: u32 = 28;
pub(crate) const DEC_COEFF_MAX: u128 = (1u128 << 96) - 1;

#[cfg(all(test, feature = "decimal"))]
mod tests;

mod mul;
mod div;
mod fit;

pub(crate) use fit::{decimal_from_i128, parse_decimal_text};
pub(crate) use div::{
    dec_checked_div_raw_decimal, dec_checked_div_raw_i64, dec_checked_mul_raw_decimal,
    dec_checked_mul_raw_i64,
};

pub(crate) fn fits_coeff(mag: U256) -> bool {
    mag.hi() == 0 && mag.lo() <= DEC_COEFF_MAX
}

#[inline]
pub(crate) fn from_mag(neg: bool, mag: u128, scale: u32) -> Decimal {
    Decimal::from_parts(
        mag as u32,
        (mag >> 32) as u32,
        (mag >> 64) as u32,
        neg,
        scale,
    )
}

#[inline]
pub(crate) fn dec_from_mag(neg: bool, mag: u128, scale: u32) -> Result<Decimal, MoneyError> {
    if mag <= i64::MAX as u128 {
        let signed = if neg { -(mag as i64) } else { mag as i64 };
        return Decimal::try_new(signed, scale).map_err(|_| MoneyError::Overflow);
    }
    if mag > DEC_COEFF_MAX || scale > DEC_SCALE_MAX {
        return Err(MoneyError::Overflow);
    }
    let signed = if neg {
        -i128::try_from(mag).map_err(|_| MoneyError::Overflow)?
    } else {
        i128::try_from(mag).map_err(|_| MoneyError::Overflow)?
    };
    Decimal::try_from_i128_with_scale(signed, scale).map_err(|_| MoneyError::Overflow)
}

pub(super) fn pow10_u256(exp: u32) -> Result<U256, MoneyError> {
    if exp <= 38 {
        return Ok(U256::from_u128(pow10_u128(exp).ok_or(MoneyError::Overflow)?));
    }
    U256::from_u128(pow10_u128(38).ok_or(MoneyError::Overflow)?)
        .mul_u128(pow10_u128(exp - 38).ok_or(MoneyError::Overflow)?)
}

pub(super) fn half_against(rem: U256, den: U256) -> Half {
    let Some(twice) = rem.shl1_add(0) else {
        return Half::Greater;
    };
    match twice.cmp(&den) {
        Ordering::Less => Half::Less,
        Ordering::Equal => Half::Equal,
        Ordering::Greater => Half::Greater,
    }
}

pub(super) fn mul10_digit(rem: U256, den: U256) -> Result<(u8, U256), MoneyError> {
    let mut rem = rem.mul_u128(10)?;
    let mut digit = 0u8;
    while rem >= den {
        if digit == 9 {
            return Err(MoneyError::Overflow);
        }
        rem = rem.sub(den);
        digit += 1;
    }
    Ok((digit, rem))
}
