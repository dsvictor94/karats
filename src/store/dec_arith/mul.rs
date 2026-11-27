use rust_decimal::Decimal;

use crate::error::MoneyError;
use crate::math::pow10::POW10_U128;
use crate::math::u256::mul_u128;
use crate::round::{self, Round};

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

#[inline]
pub(super) fn limb64(value: &Decimal) -> Option<u64> {
    let parts = value.unpack();
    if parts.hi != 0 {
        None
    } else {
        Some(u64::from(parts.lo) | (u64::from(parts.mid) << 32))
    }
}

#[inline]
pub(crate) fn dec_checked_mul_raw_i64(
    a: Decimal,
    b: i64,
    round: Round,
) -> Result<Decimal, MoneyError> {
    if let Some(done) = mul_i64_fast(&a, b, round) {
        return done;
    }
    mul_dec(a.mantissa(), a.scale(), i128::from(b), 0, round)
}

#[inline]
pub(crate) fn dec_checked_mul_raw_decimal(
    a: Decimal,
    b: Decimal,
    round: Round,
) -> Result<Decimal, MoneyError> {
    if let Some(done) = mul_decimal_fast(&a, &b, round) {
        return done;
    }
    mul_dec(a.mantissa(), a.scale(), b.mantissa(), b.scale(), round)
}

/// 64-bit × 64-bit product. `None` when a coefficient needs the wide path.
#[inline]
fn mul_decimal_fast(
    a: &Decimal,
    b: &Decimal,
    round: Round,
) -> Option<Result<Decimal, MoneyError>> {
    let au = a.unpack();
    let bu = b.unpack();
    if au.hi != 0 || bu.hi != 0 {
        return None;
    }
    let a_mag = u64::from(au.lo) | (u64::from(au.mid) << 32);
    let b_mag = u64::from(bu.lo) | (u64::from(bu.mid) << 32);
    let scale = au.scale + bu.scale;
    if a_mag == 0 || b_mag == 0 {
        return Some(Ok(from_mag(false, 0, scale.min(DEC_SCALE_MAX))));
    }
    let prod = u128::from(a_mag).checked_mul(u128::from(b_mag))?;
    let neg = au.negative ^ bu.negative;
    if scale <= DEC_SCALE_MAX && prod <= DEC_COEFF_MAX {
        return Some(Ok(from_mag(neg, prod, scale)));
    }
    Some(mul_fit_u128(neg, prod, scale, round))
}

#[inline]
fn mul_i64_fast(a: &Decimal, b: i64, round: Round) -> Option<Result<Decimal, MoneyError>> {
    let a_mag = limb64(a)?;
    let parts = a.unpack();
    let scale = parts.scale;
    let b_mag = u128::from(b.unsigned_abs());
    if a_mag == 0 || b_mag == 0 {
        return Some(Ok(from_mag(false, 0, scale)));
    }
    let prod = u128::from(a_mag).checked_mul(b_mag)?;
    let neg = parts.negative ^ (b < 0);
    if scale <= DEC_SCALE_MAX && prod <= DEC_COEFF_MAX {
        return Some(Ok(from_mag(neg, prod, scale)));
    }
    Some(mul_fit_u128(neg, prod, scale, round))
}