use core::cmp::Ordering;

use rust_decimal::Decimal;

use crate::error::MoneyError;
use crate::math::gcd_u128;
use crate::math::pow10::{pow10_u128, POW10_U128};
use crate::math::u256::{mul_u128, U256};
use crate::round::{self, Half, Round};

use super::mul::{mul_dec, mul_fit_u128};
use super::*;

fn div_base_scale(a_scale: u32, b_scale: u32) -> u32 {
    a_scale.saturating_sub(b_scale)
}

#[inline]
fn scaled_u128(mag: u128, exp: u32) -> Option<u128> {
    if exp == 0 {
        Some(mag)
    } else {
        mag.checked_mul(POW10_U128[exp as usize])
    }
}

/// Quotient with both sides in `u128`. Chunks of digits, one rounding at the end.
#[inline]
fn div_u128(
    neg: bool,
    num: u128,
    den: u128,
    a_scale: u32,
    b_scale: u32,
    round: Round,
) -> Result<Decimal, MoneyError> {
    let base = div_base_scale(a_scale, b_scale);
    if num % den == 0 {
        return scale_integer(neg, num / den, base);
    }
    if let Some(min_scale) = terminating_scale_u128(num, den) {
        let preferred = base.max(min_scale);
        if let Some((mag, scale)) = exact_fit_u128(num, den, preferred, min_scale) {
            return dec_from_mag(neg, mag, scale);
        }
        return round_u128(neg, num, den, min_scale.saturating_sub(1), round);
    }
    round_u128(neg, num, den, DEC_SCALE_MAX, round)
}

#[inline]
fn scale_integer(neg: bool, quot: u128, mut scale: u32) -> Result<Decimal, MoneyError> {
    if quot > DEC_COEFF_MAX {
        return Err(MoneyError::Overflow);
    }
    while scale > 0 {
        match quot.checked_mul(POW10_U128[scale as usize]) {
            Some(mag) if mag <= DEC_COEFF_MAX => return dec_from_mag(neg, mag, scale),
            _ => scale -= 1,
        }
    }
    dec_from_mag(neg, quot, 0)
}

fn terminating_scale_u128(num: u128, den: u128) -> Option<u32> {
    let mut den = den / gcd_u128(num, den);
    let mut twos = 0u32;
    while den % 2 == 0 {
        den /= 2;
        twos += 1;
        if twos > DEC_SCALE_MAX {
            return None;
        }
    }
    let mut fives = 0u32;
    while den % 5 == 0 {
        den /= 5;
        fives += 1;
        if fives > DEC_SCALE_MAX {
            return None;
        }
    }
    if den != 1 {
        return None;
    }
    Some(twos.max(fives))
}

fn exact_fit_u128(num: u128, den: u128, preferred: u32, min_scale: u32) -> Option<(u128, u32)> {
    let mut scale = preferred;
    loop {
        if let Some((quot, rem)) = coeff_rem_u128(num, den, scale) {
            if rem == 0 && quot <= DEC_COEFF_MAX {
                return Some((quot, scale));
            }
        }
        if scale <= min_scale {
            return None;
        }
        scale -= 1;
    }
}

fn round_u128(
    neg: bool,
    num: u128,
    den: u128,
    max_scale: u32,
    round: Round,
) -> Result<Decimal, MoneyError> {
    for scale in (0..=max_scale).rev() {
        let Some((quot, rem)) = coeff_rem_u128(num, den, scale) else {
            continue;
        };
        if quot > DEC_COEFF_MAX {
            continue;
        }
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
    }
    Err(MoneyError::Overflow)
}

/// `(num * 10^scale) = quot * den + rem`, `rem < den`.
/// `None` when `quot` does not fit in `u128`.
fn coeff_rem_u128(num: u128, den: u128, mut scale: u32) -> Option<(u128, u128)> {
    let mut quot = num / den;
    let mut rem = num % den;
    while scale > 0 {
        let chunk = chunk_digits(rem, scale);
        let pow = POW10_U128[chunk as usize];
        let (digit, next) = mul_div_rem(rem, pow, den)?;
        quot = quot.checked_mul(pow)?.checked_add(digit)?;
        rem = next;
        scale -= chunk;
    }
    Some((quot, rem))
}

fn chunk_digits(rem: u128, left: u32) -> u32 {
    let mut chunk = left.min(18);
    if rem == 0 {
        return chunk;
    }
    while chunk > 1 && rem > u128::MAX / POW10_U128[chunk as usize] {
        chunk -= 1;
    }
    chunk
}

fn mul_div_rem(rem: u128, pow: u128, den: u128) -> Option<(u128, u128)> {
    if let Some(prod) = rem.checked_mul(pow) {
        return Some((prod / den, prod % den));
    }
    let (quot, rem) = mul_u128(rem, pow).div_rem_u128(den).ok()?;
    if quot.hi() != 0 {
        return None;
    }
    Some((quot.lo(), rem))
}

/// `Dec` division.
///
/// There is no target scale. The exact quotient starts at `s_a - s_b`
/// (`s_b = 0` for an `i64`) and grows only until the reduced fraction
/// terminates: `10.00 / 4 = 2.50`, `10.00 / 4.0 = 2.5`, `1.50 / 0.50 = 3`,
/// `1 / 8 = 0.125`. It is not padded to 28. A zero dividend is exact at
/// scale 0, so it keeps `max(s_a - s_b, 0)` (`0.00 / 4 = 0.00`,
/// `0.00 / 1.500 = 0`). If that coefficient does not fit in 96 bits, the
/// scale is lowered only while the value stays exact. Otherwise the result
/// is one rounding of the exact quotient at the largest scale ≤ 28 that fits.
pub(crate) fn div_dec(
    a_mant: i128,
    a_scale: u32,
    b_mant: i128,
    b_scale: u32,
    round: Round,
) -> Result<Decimal, MoneyError> {
    if b_mant == 0 {
        return Err(MoneyError::DivisionByZero);
    }
    if a_mant == 0 {
        return dec_from_mag(false, 0, div_base_scale(a_scale, b_scale));
    }
    let neg = (a_mant < 0) ^ (b_mant < 0);
    let a_mag = a_mant.unsigned_abs();
    let b_mag = b_mant.unsigned_abs();
    if let (Some(num), Some(den)) = (scaled_u128(a_mag, b_scale), scaled_u128(b_mag, a_scale)) {
        return div_u128(neg, num, den, a_scale, b_scale, round);
    }
    let num = mul_u128(a_mag, pow10_u128(b_scale).ok_or(MoneyError::Overflow)?);
    let den = mul_u128(b_mag, pow10_u128(a_scale).ok_or(MoneyError::Overflow)?);
    let (quot, rem) = num.div_rem(den)?;
    if !fits_coeff(quot) {
        return Err(MoneyError::Overflow);
    }
    if let Some((mag, scale)) = exact_quotient(quot, rem, den, a_scale, b_scale)? {
        return dec_from_mag(neg, mag, scale);
    }
    for scale in (0u32..=DEC_SCALE_MAX).rev() {
        let (coeff, leftover) = coeff_at_scale(quot, rem, den, scale)?;
        if !fits_coeff(coeff) {
            continue;
        }
        if leftover.is_zero() {
            return dec_from_mag(neg, coeff.lo(), scale);
        }
        let bump = round::should_bump(coeff.is_odd(), neg, round, half_against(leftover, den))?;
        if !bump {
            return dec_from_mag(neg, coeff.lo(), scale);
        }
        let bumped = coeff.lo() + 1;
        if bumped <= DEC_COEFF_MAX {
            return dec_from_mag(neg, bumped, scale);
        }
    }
    Err(MoneyError::Overflow)
}

/// Smallest `s ≤ 28` such that `rem * 10^s` is divisible by `den`.
/// `None` when the quotient does not terminate by scale 28.
fn min_terminating_scale(rem: U256, den: U256) -> Result<Option<u32>, MoneyError> {
    if rem.is_zero() {
        return Ok(Some(0));
    }
    let mut rem = rem;
    for scale in 1u32..=DEC_SCALE_MAX {
        let (_, next) = mul10_digit(rem, den)?;
        rem = next;
        if rem.is_zero() {
            return Ok(Some(scale));
        }
    }
    Ok(None)
}

/// Truncated coefficient of the quotient at `scale`, and the remainder
/// against `den` (`0 <= leftover < den`).
fn coeff_at_scale(
    quot: U256,
    rem: U256,
    den: U256,
    scale: u32,
) -> Result<(U256, U256), MoneyError> {
    let mut leftover = rem;
    let mut frac: u128 = 0;
    for _ in 0..scale {
        let (digit, next) = mul10_digit(leftover, den)?;
        leftover = next;
        frac = frac
            .checked_mul(10)
            .and_then(|value| value.checked_add(u128::from(digit)))
            .ok_or(MoneyError::Overflow)?;
    }
    let coeff = quot
        .mul_u128(pow10_u128(scale).ok_or(MoneyError::Overflow)?)?
        .checked_add_u128(frac)?;
    Ok((coeff, leftover))
}

/// Exact quotient at `max(s_a - s_b, min_scale)`, or the largest lower
/// scale that is still exact and fits in 96 bits. `None` when no such
/// scale exists.
fn exact_quotient(
    quot: U256,
    rem: U256,
    den: U256,
    a_scale: u32,
    b_scale: u32,
) -> Result<Option<(u128, u32)>, MoneyError> {
    let Some(min_scale) = min_terminating_scale(rem, den)? else {
        return Ok(None);
    };
    let preferred = div_base_scale(a_scale, b_scale).max(min_scale);
    let (mut coeff, leftover) = coeff_at_scale(quot, rem, den, preferred)?;
    if !leftover.is_zero() {
        return Ok(None);
    }
    let mut scale = preferred;
    while !fits_coeff(coeff) {
        if scale <= min_scale {
            return Ok(None);
        }
        let (next, rem10) = coeff.div_rem_u128(10)?;
        if rem10 != 0 {
            return Ok(None);
        }
        coeff = next;
        scale -= 1;
    }
    Ok(Some((coeff.lo(), scale)))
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
pub(crate) fn dec_checked_div_raw_i64(a: Decimal, b: i64, round: Round) -> Result<Decimal, MoneyError> {
    if let Some(done) = div_i64_fast(&a, b) {
        return done;
    }
    div_dec(a.mantissa(), a.scale(), i128::from(b), 0, round)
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

#[inline]
pub(crate) fn dec_checked_div_raw_decimal(
    a: Decimal,
    b: Decimal,
    round: Round,
) -> Result<Decimal, MoneyError> {
    if let Some(done) = div_decimal_fast(&a, &b) {
        return done;
    }
    div_dec(a.mantissa(), a.scale(), b.mantissa(), b.scale(), round)
}

#[inline]
fn limb64(value: &Decimal) -> Option<u64> {
    let parts = value.unpack();
    if parts.hi != 0 {
        None
    } else {
        Some(u64::from(parts.lo) | (u64::from(parts.mid) << 32))
    }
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

/// Mantissas divide evenly and `s_a >= s_b`, so the quotient scale is `s_a - s_b`.
#[inline]
fn div_decimal_fast(a: &Decimal, b: &Decimal) -> Option<Result<Decimal, MoneyError>> {
    let au = a.unpack();
    let bu = b.unpack();
    if au.hi != 0 || bu.hi != 0 {
        return None;
    }
    let b_mag = u64::from(bu.lo) | (u64::from(bu.mid) << 32);
    if b_mag == 0 {
        return Some(Err(MoneyError::DivisionByZero));
    }
    let a_mag = u64::from(au.lo) | (u64::from(au.mid) << 32);
    if au.scale < bu.scale {
        return None;
    }
    let scale = au.scale - bu.scale;
    if a_mag == 0 {
        return Some(Ok(from_mag(false, 0, scale)));
    }
    if a_mag % b_mag != 0 {
        return None;
    }
    Some(Ok(from_mag(
        au.negative ^ bu.negative,
        u128::from(a_mag / b_mag),
        scale,
    )))
}

#[inline]
fn div_i64_fast(a: &Decimal, b: i64) -> Option<Result<Decimal, MoneyError>> {
    if b == 0 {
        return Some(Err(MoneyError::DivisionByZero));
    }
    let a_mag = limb64(a)?;
    let b_mag = b.unsigned_abs();
    let scale = a.scale();
    if a_mag == 0 {
        return Some(Ok(from_mag(false, 0, scale)));
    }
    if a_mag % b_mag != 0 {
        return None;
    }
    Some(Ok(from_mag(
        a.is_sign_negative() ^ (b < 0),
        u128::from(a_mag / b_mag),
        scale,
    )))
}