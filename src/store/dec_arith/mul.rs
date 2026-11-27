use core::cmp::Ordering;

use rust_decimal::Decimal;

use crate::error::MoneyError;
use crate::math::gcd_u128;
use crate::math::pow10::{pow10_u128, POW10_U128};
use crate::math::u256::{mul_u128, U256};
use crate::round::{self, Half, Round};

use super::*;

pub(crate) fn mul_dec(
    a_mant: i128,
    a_scale: u32,
    b_mant: i128,
    b_scale: u32,
    round: Round,
) -> Result<Decimal, MoneyError> {
    let scale_exact = a_scale + b_scale;
    let neg = (a_mant < 0) ^ (b_mant < 0);
    let a_mag = a_mant.unsigned_abs();
    let b_mag = b_mant.unsigned_abs();
    if a_mag == 0 || b_mag == 0 {
        return dec_from_mag(false, 0, scale_exact.min(DEC_SCALE_MAX));
    }
    if let Some(prod) = a_mag.checked_mul(b_mag) {
        return mul_fit_u128(neg, prod, scale_exact, round);
    }
    let prod = mul_u128(a_mag, b_mag);
    if scale_exact <= DEC_SCALE_MAX && fits_coeff(prod) {
        return dec_from_mag(neg, prod.lo(), scale_exact);
    }
    // Drop the fewest digits that land on a scale ≤ 28 whose rounded
    // coefficient fits. A failed bump retries from `prod`, not from the
    // already-rounded coefficient.
    let mut drop = scale_exact.saturating_sub(DEC_SCALE_MAX);
    loop {
        if drop > scale_exact {
            return Err(MoneyError::Overflow);
        }
        let den = pow10_u256(drop)?;
        let (quot, rem) = prod.div_rem(den)?;
        if !fits_coeff(quot) {
            if drop == scale_exact {
                return Err(MoneyError::Overflow);
            }
            drop += 1;
            continue;
        }
        let scale = scale_exact - drop;
        if rem.is_zero() {
            return dec_from_mag(neg, quot.lo(), scale);
        }
        let bump = round::should_bump(quot.is_odd(), neg, round, half_against(rem, den))?;
        if !bump {
            return dec_from_mag(neg, quot.lo(), scale);
        }
        let bumped = quot.lo() + 1;
        if bumped <= DEC_COEFF_MAX {
            return dec_from_mag(neg, bumped, scale);
        }
        if drop == scale_exact {
            return Err(MoneyError::Overflow);
        }
        drop += 1;
    }
}

/// One rounding of a `u128` product after dropping the fewest digits that fit.
#[inline]
pub(crate) fn mul_fit_u128(
    neg: bool,
    prod: u128,
    scale_exact: u32,
    round: Round,
) -> Result<Decimal, MoneyError> {
    if scale_exact <= DEC_SCALE_MAX && prod <= DEC_COEFF_MAX {
        return dec_from_mag(neg, prod, scale_exact);
    }
    let mut drop_digits = scale_exact.saturating_sub(DEC_SCALE_MAX);
    loop {
        if drop_digits > scale_exact {
            return Err(MoneyError::Overflow);
        }
        let (quot, rem, den) = div_pow10_u128(prod, drop_digits);
        if quot > DEC_COEFF_MAX {
            if drop_digits == scale_exact {
                return Err(MoneyError::Overflow);
            }
            drop_digits += 1;
            continue;
        }
        let scale = scale_exact - drop_digits;
        if rem == 0 {
            return dec_from_mag(neg, quot, scale);
        }
        let bump = round::should_bump((quot & 1) == 1, neg, round, round::half_u128(rem, den))?;
        if !bump {
            return dec_from_mag(neg, quot, scale);
        }
        if quot < DEC_COEFF_MAX {
            return dec_from_mag(neg, quot + 1, scale);
        }
        if drop_digits == scale_exact {
            return Err(MoneyError::Overflow);
        }
        drop_digits += 1;
    }
}

/// `prod / 10^drop`. Every `u128` is strictly below half of `10^39` or more.
#[inline]
pub(super) fn div_pow10_u128(prod: u128, drop_digits: u32) -> (u128, u128, u128) {
    if drop_digits == 0 {
        return (prod, 0, 1);
    }
    if drop_digits > 38 {
        return (0, 1, 3);
    }
    let den = POW10_U128[drop_digits as usize];
    (prod / den, prod % den, den)
}