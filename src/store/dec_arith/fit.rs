use core::cmp::Ordering;

use rust_decimal::Decimal;

use crate::error::MoneyError;
use crate::math::gcd_u128;
use crate::math::pow10::{pow10_u128, POW10_U128};
use crate::math::u256::{mul_u128, U256};
use crate::round::{self, Half, Round};

use super::mul::div_pow10_u128;
use super::*;

pub(crate) fn decimal_from_i128(
    mant: i128,
    scale: u32,
    round: Round,
) -> Result<Decimal, MoneyError> {
    if mant == 0 {
        return dec_from_mag(false, 0, scale.min(DEC_SCALE_MAX));
    }
    fit_i128_scaled(mant, scale, round)
}

fn fit_i128_scaled(mant: i128, scale: u32, round: Round) -> Result<Decimal, MoneyError> {
    let neg = mant < 0;
    fit_mag_u128(neg, mant.unsigned_abs(), scale, round)
}

fn div_pow10_u256(mag: U256, drop_digits: u32) -> Result<(U256, U256, U256), MoneyError> {
    if drop_digits == 0 {
        return Ok((mag, U256::ZERO, U256::from_u128(1)));
    }
    let den = pow10_u256(drop_digits)?;
    let (quot, rem) = mag.div_rem(den)?;
    Ok((quot, rem, den))
}

fn fit_mag_u256(neg: bool, mag: U256, scale: u32, round: Round) -> Result<Decimal, MoneyError> {
    if mag.is_zero() {
        return dec_from_mag(false, 0, scale.min(DEC_SCALE_MAX));
    }
    if mag.hi() == 0 && mag.lo() <= DEC_COEFF_MAX && scale <= DEC_SCALE_MAX {
        return dec_from_mag(neg, mag.lo(), scale);
    }
    let mut drop = scale.saturating_sub(DEC_SCALE_MAX);
    loop {
        if drop > scale {
            return Err(MoneyError::Overflow);
        }
        let (quot, rem, den) = div_pow10_u256(mag, drop)?;
        if quot.hi() != 0 || quot.lo() > DEC_COEFF_MAX {
            if drop == scale {
                return Err(MoneyError::Overflow);
            }
            drop += 1;
            continue;
        }
        let out_scale = scale - drop;
        if rem.is_zero() {
            return dec_from_mag(neg, quot.lo(), out_scale);
        }
        let bump = round::should_bump((quot.lo() & 1) == 1, neg, round, half_against(rem, den))?;
        if !bump {
            return dec_from_mag(neg, quot.lo(), out_scale);
        }
        if quot.lo() < DEC_COEFF_MAX {
            return dec_from_mag(neg, quot.lo() + 1, out_scale);
        }
        if drop == scale {
            return Err(MoneyError::Overflow);
        }
        drop += 1;
    }
}

fn fit_mag_u128(neg: bool, mag: u128, scale: u32, round: Round) -> Result<Decimal, MoneyError> {
    if mag == 0 {
        return dec_from_mag(false, 0, scale.min(DEC_SCALE_MAX));
    }
    if scale <= DEC_SCALE_MAX && mag <= DEC_COEFF_MAX {
        return dec_from_mag(neg, mag, scale);
    }
    let mut drop = scale.saturating_sub(DEC_SCALE_MAX);
    loop {
        if drop > scale {
            return Err(MoneyError::Overflow);
        }
        let (quot, rem, den) = div_pow10_u128(mag, drop);
        if quot > DEC_COEFF_MAX {
            if drop == scale {
                return Err(MoneyError::Overflow);
            }
            drop += 1;
            continue;
        }
        let out_scale = scale - drop;
        if rem == 0 {
            return dec_from_mag(neg, quot, out_scale);
        }
        let bump = round::should_bump((quot & 1) == 1, neg, round, round::half_u128(rem, den))?;
        if !bump {
            return dec_from_mag(neg, quot, out_scale);
        }
        if quot < DEC_COEFF_MAX {
            return dec_from_mag(neg, quot + 1, out_scale);
        }
        if drop == scale {
            return Err(MoneyError::Overflow);
        }
        drop += 1;
    }
}

/// Parse a decimal amount without a currency code. The integer part must fit at scale 0.
pub(crate) fn parse_decimal_text(text: &str, round: Round) -> Result<Decimal, MoneyError> {
    let bytes = text.as_bytes();
    if bytes.is_empty() {
        return Err(MoneyError::InvalidAmount);
    }
    let mut i = 0;
    let mut neg = false;
    match bytes[0] {
        b'+' => i = 1,
        b'-' => {
            neg = true;
            i = 1;
        }
        _ => {}
    }
    let rest = &text[i..];
    let (int_part, frac_part) = if let Some((int_part, frac_part)) = rest.split_once('.') {
        (int_part, frac_part)
    } else {
        (rest, "")
    };
    if int_part.is_empty()
        || (!int_part.is_empty() && !int_part.bytes().all(|b| b.is_ascii_digit()))
        || !frac_part.bytes().all(|b| b.is_ascii_digit())
    {
        return Err(MoneyError::InvalidAmount);
    }
    let mut int_mag: u128 = 0;
    for b in int_part.bytes() {
        int_mag = int_mag
            .checked_mul(10)
            .and_then(|value| value.checked_add(u128::from(b - b'0')))
            .ok_or(MoneyError::Overflow)?;
    }
    if int_mag > DEC_COEFF_MAX {
        return Err(MoneyError::Overflow);
    }
    let scale = u32::try_from(frac_part.len()).map_err(|_| MoneyError::Overflow)?;
    if scale == 0 {
        return fit_mag_u128(neg, int_mag, 0, round);
    }
    if scale <= 38 {
        let mut frac_mag: u128 = 0;
        for b in frac_part.bytes() {
            frac_mag = frac_mag
                .checked_mul(10)
                .and_then(|value| value.checked_add(u128::from(b - b'0')))
                .ok_or(MoneyError::Overflow)?;
        }
        if let Some(pow) = pow10_u128(scale) {
            if let Some(mag) = int_mag
                .checked_mul(pow)
                .and_then(|value| value.checked_add(frac_mag))
            {
                if mag == 0 {
                    neg = false;
                }
                return fit_mag_u128(neg, mag, scale, round);
            }
        }
    }
    let mut mag = U256::from_u128(int_mag);
    for b in frac_part.bytes() {
        mag = mag.mul_u128(10)?.checked_add_u128(u128::from(b - b'0'))?;
    }
    if mag.is_zero() {
        neg = false;
    }
    fit_mag_u256(neg, mag, scale, round)
}