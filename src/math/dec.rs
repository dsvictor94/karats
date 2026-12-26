//! `Dec` raw arithmetic: 28-digit / 96-bit coefficient scaling.

use core::cmp::Ordering;

use rust_decimal::Decimal;

use crate::error::MoneyError;
use crate::math::gcd_u128;
use crate::math::pow10::{POW10_U128, pow10_u128};
use crate::math::u256::fit_i128_u128;
use crate::math::u256::{U256, mul_u128};
use crate::ratio::Ratio;
use crate::round::{self, Half, Round};

const DEC_SCALE_MAX: u32 = 28;
const DEC_COEFF_MAX: u128 = (1u128 << 96) - 1;

fn fits_coeff(mag: U256) -> bool {
    mag.hi() == 0 && mag.lo() <= DEC_COEFF_MAX
}

#[inline]
fn from_mag(neg: bool, mag: u128, scale: u32) -> Decimal {
    Decimal::from_parts(
        mag as u32,
        (mag >> 32) as u32,
        (mag >> 64) as u32,
        neg,
        scale,
    )
}

#[inline]
fn dec_from_mag(neg: bool, mag: u128, scale: u32) -> Result<Decimal, MoneyError> {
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

fn pow10_u256(exp: u32) -> Result<U256, MoneyError> {
    if exp <= 38 {
        return Ok(U256::from_u128(
            pow10_u128(exp).ok_or(MoneyError::Overflow)?,
        ));
    }
    U256::from_u128(pow10_u128(38).ok_or(MoneyError::Overflow)?)
        .mul_u128(pow10_u128(exp - 38).ok_or(MoneyError::Overflow)?)
}

fn half_against(rem: U256, den: U256) -> Half {
    let Some(twice) = rem.shl1_add(0) else {
        return Half::Greater;
    };
    match twice.cmp(&den) {
        Ordering::Less => Half::Less,
        Ordering::Equal => Half::Equal,
        Ordering::Greater => Half::Greater,
    }
}

fn mul10_digit(rem: U256, den: U256) -> Result<(u8, U256), MoneyError> {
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

// --- multiply ---

fn mul_dec(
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
fn mul_fit_u128(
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
fn div_pow10_u128(prod: u128, drop_digits: u32) -> (u128, u128, u128) {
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
fn limb64(value: &Decimal) -> Option<u64> {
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
fn mul_decimal_fast(a: &Decimal, b: &Decimal, round: Round) -> Option<Result<Decimal, MoneyError>> {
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
// --- divide ---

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
/// The exact quotient starts at `s_a - s_b` (no fixed output scale).
/// (`s_b = 0` for an `i64`) and grows only until the reduced fraction
/// terminates: `10.00 / 4 = 2.50`, `10.00 / 4.0 = 2.5`, `1.50 / 0.50 = 3`,
/// `1 / 8 = 0.125`. Exact quotients keep their natural scale (no padding to 28).
/// A zero dividend is exact at
/// scale 0, so it keeps `max(s_a - s_b, 0)` (`0.00 / 4 = 0.00`,
/// `0.00 / 1.500 = 0`). If that coefficient does not fit in 96 bits, the
/// scale is lowered only while the value stays exact. Otherwise the result
/// is one rounding of the exact quotient at the largest scale ≤ 28 that fits.
fn div_dec(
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
///
/// Fractional digits are accumulated in chunks of up to nine decimal places so
/// `rem * 10^scale` is never formed in one step (`rem < den` and `den` can be
/// about `2^221`, so a single `× 10^28` would exceed 256 bits).
fn coeff_at_scale(
    quot: U256,
    rem: U256,
    den: U256,
    scale: u32,
) -> Result<(U256, U256), MoneyError> {
    let mut coeff = quot;
    let mut leftover = rem;
    let mut remaining = scale;
    while remaining > 0 {
        let step = remaining.min(9);
        remaining -= step;
        let pow = pow10_u128(step).ok_or(MoneyError::Overflow)?;
        leftover = leftover.mul_u128(pow)?;
        let (chunk, next) = leftover.div_rem(den)?;
        leftover = next;
        if chunk.hi() != 0 {
            return Err(MoneyError::Overflow);
        }
        coeff = coeff.mul_u128(pow)?.checked_add_u128(chunk.lo())?;
    }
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
pub(crate) fn dec_checked_div_raw_i64(
    a: Decimal,
    b: i64,
    round: Round,
) -> Result<Decimal, MoneyError> {
    if let Some(done) = div_i64_fast(&a, b) {
        return done;
    }
    div_dec(a.mantissa(), a.scale(), i128::from(b), 0, round)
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

/// Exact ratio `lhs / rhs` when both operands are `Decimal` in the same store.
#[inline]
pub(crate) fn dec_checked_ratio_raw(lhs: Decimal, rhs: Decimal) -> Result<Ratio, MoneyError> {
    if rhs.is_zero() {
        return Err(MoneyError::DivisionByZero);
    }
    if lhs.is_zero() {
        return Ok(Ratio::ZERO);
    }
    let m1 = lhs.mantissa();
    let m2 = rhs.mantissa();
    let s1 = lhs.scale();
    let s2 = rhs.scale();
    let neg = (m1 < 0) ^ (m2 < 0);
    let mut n = m1.unsigned_abs();
    let mut d = m2.unsigned_abs();
    let g = gcd_u128(n, d);
    n /= g;
    d /= g;
    match s2.cmp(&s1) {
        Ordering::Greater => {
            let exp = s2 - s1;
            let pow10 = pow10_u128(exp).ok_or(MoneyError::Overflow)?;
            let g2 = gcd_u128(pow10, d);
            n = n.checked_mul(pow10 / g2).ok_or(MoneyError::Overflow)?;
            d /= g2;
        }
        Ordering::Less => {
            let exp = s1 - s2;
            let pow10 = pow10_u128(exp).ok_or(MoneyError::Overflow)?;
            let g2 = gcd_u128(pow10, n);
            d = d.checked_mul(pow10 / g2).ok_or(MoneyError::Overflow)?;
            n /= g2;
        }
        Ordering::Equal => {}
    }
    let numer = fit_i128_u128(neg, n)?;
    Ratio::try_from_parts(numer, d)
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

// --- scale by Ratio ---

#[inline]
fn dec_zero_at_scale(scale: u32) -> Result<Decimal, MoneyError> {
    if scale > DEC_SCALE_MAX {
        return Err(MoneyError::Overflow);
    }
    Ok(Decimal::from_parts(0, 0, 0, false, scale))
}

/// Converts a wide unsigned rational to [`Decimal`] with one rounding pass.
///
/// On [`Dec`], a coefficient that does not fit in the 96-bit mantissa at any
/// scale returns [`MoneyError::Overflow`], including under [`Round::Unnecessary`].
/// Integer stores scale by [`crate::Ratio`] with [`MoneyError::Inexact`] before
/// [`MoneyError::Overflow`].
fn dec_from_rational_wide(
    neg: bool,
    num: U256,
    den: U256,
    a_scale: u32,
    b_scale: u32,
    round: Round,
) -> Result<Decimal, MoneyError> {
    if den.is_zero() {
        return Err(MoneyError::DivisionByZero);
    }
    if num.is_zero() {
        return dec_from_mag(false, 0, div_base_scale(a_scale, b_scale));
    }
    if num.hi() == 0 && den.hi() == 0 {
        let mut n = num.lo();
        let mut d = den.lo();
        let g = gcd_u128(n, d);
        n /= g;
        d /= g;
        return div_u128(neg, n, d, a_scale, b_scale, round);
    }
    let (quot, rem) = num.div_rem(den)?;
    if !fits_coeff(quot) {
        return Err(MoneyError::Overflow);
    }
    if rem.is_zero() {
        return scale_integer(neg, quot.lo(), div_base_scale(a_scale, b_scale));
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

/// `dec * ratio` with a single rounding from the exact rational product.
pub(crate) fn dec_scale_mul_ratio(
    a: Decimal,
    ratio: Ratio,
    round: Round,
) -> Result<Decimal, MoneyError> {
    let n = ratio.numer();
    if n == 0 || a.is_zero() {
        return dec_zero_at_scale(a.scale());
    }
    let m = a.mantissa();
    let s = a.scale();
    if let Some(prod) = m.checked_mul(n) {
        if let Ok(d) = i128::try_from(ratio.denom()) {
            return div_dec(prod, s, d, 0, round);
        }
    }
    let neg = (m < 0) ^ (n < 0);
    let num = mul_u128(m.unsigned_abs(), n.unsigned_abs());
    let den =
        U256::from_u128(ratio.denom()).mul_u128(pow10_u128(s).ok_or(MoneyError::Overflow)?)?;
    dec_from_rational_wide(neg, num, den, s, 0, round)
}

/// `dec / ratio` with a single rounding from the exact rational quotient.
pub(crate) fn dec_scale_div_ratio(
    a: Decimal,
    ratio: Ratio,
    round: Round,
) -> Result<Decimal, MoneyError> {
    if ratio.is_zero() {
        return Err(MoneyError::DivisionByZero);
    }
    if a.is_zero() {
        return dec_zero_at_scale(a.scale());
    }
    let m = a.mantissa();
    let n = ratio.numer();
    let s = a.scale();
    if let Ok(d) = i128::try_from(ratio.denom()) {
        if let Some(prod) = m.checked_mul(d) {
            return div_dec(prod, s, n, 0, round);
        }
    }
    let neg = (m < 0) ^ (n < 0);
    let num = mul_u128(m.unsigned_abs(), ratio.denom());
    let den = mul_u128(n.unsigned_abs(), pow10_u128(s).ok_or(MoneyError::Overflow)?);
    dec_from_rational_wide(neg, num, den, s, 0, round)
}

// --- fit / parse ---

/// Converts a reduced rational `numer / denom` to `Decimal` with one rounding pass.
///
/// Values with `|numer / denom| ≥ 2^96` overflow even when `round` is
/// [`Round::Unnecessary`](crate::Round::Unnecessary).
pub(crate) fn decimal_from_ratio(
    numer: i128,
    denom: u128,
    round: Round,
) -> Result<Decimal, MoneyError> {
    if denom == 0 {
        return Err(MoneyError::DivisionByZero);
    }
    if numer == 0 {
        return dec_from_mag(false, 0, 0);
    }
    if let Ok(denom_i128) = i128::try_from(denom) {
        return div_dec(numer, 0, denom_i128, 0, round);
    }
    let neg = numer < 0;
    div_u128(neg, numer.unsigned_abs(), denom, 0, 0, round)
}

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
///
/// Accepts shorthand `".5"` (scale follows the fraction) and `"1."` (scale 0).
pub(crate) fn parse_decimal_text(text: &str, round: Round) -> Result<Decimal, MoneyError> {
    let (mut neg, start) = crate::text::amount_sign_start(text)?;
    let rest = &text[start..];
    let (int_part, frac_part) = if let Some((int_part, frac_part)) = rest.split_once('.') {
        (int_part, frac_part)
    } else {
        (rest, "")
    };
    if (int_part.is_empty() && frac_part.is_empty())
        || (!int_part.is_empty() && !int_part.bytes().all(|b| b.is_ascii_digit()))
        || !frac_part
            .bytes()
            .all(|b| b.is_ascii_digit() && !crate::text::amount_byte_rejected(b))
    {
        return Err(MoneyError::InvalidAmount);
    }
    let mut int_mag: u128 = 0;
    if !int_part.is_empty() {
        for b in int_part.bytes() {
            if crate::text::amount_byte_rejected(b) {
                return Err(MoneyError::InvalidAmount);
            }
            int_mag = int_mag
                .checked_mul(10)
                .and_then(|value| value.checked_add(u128::from(b - b'0')))
                .ok_or(MoneyError::Overflow)?;
        }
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
#[cfg(test)]
mod tests {
    use super::*;
    use crate::currency::CurrencyKind;
    use crate::money::Money;
    use crate::store::Dec;
    use rust_decimal::Decimal;

    #[derive(Copy, Clone)]
    struct Marker;
    impl crate::currency::sealed::Sealed for Marker {}

    impl CurrencyKind for Marker {}

    const MODES: [Round; 10] = [
        Round::HalfEven,
        Round::HalfUp,
        Round::HalfDown,
        Round::HalfCeiling,
        Round::HalfFloor,
        Round::Up,
        Round::Down,
        Round::Ceiling,
        Round::Floor,
        Round::Unnecessary,
    ];

    fn dec(mant: i128, scale: u32) -> Decimal {
        Decimal::try_from_i128_with_scale(mant, scale).unwrap()
    }

    fn amount(mant: i128, scale: u32) -> Money<Marker, Dec> {
        Money::new_raw(dec(mant, scale))
    }

    fn coeff(value: Decimal) -> (i128, u32) {
        (value.mantissa(), value.scale())
    }

    fn mul_dec(
        mant: i128,
        scale: u32,
        scalar: Decimal,
        round: Round,
    ) -> Result<(i128, u32), MoneyError> {
        amount(mant, scale)
            .checked_mul(scalar, round)
            .map(|money| coeff(money.raw()))
    }

    fn div_dec(
        mant: i128,
        scale: u32,
        scalar: Decimal,
        round: Round,
    ) -> Result<(i128, u32), MoneyError> {
        amount(mant, scale)
            .checked_div(scalar, round)
            .map(|money| coeff(money.raw()))
    }

    fn mul_i64(
        mant: i128,
        scale: u32,
        scalar: i64,
        round: Round,
    ) -> Result<(i128, u32), MoneyError> {
        amount(mant, scale)
            .checked_mul(scalar, round)
            .map(|money| coeff(money.raw()))
    }

    fn div_i64(
        mant: i128,
        scale: u32,
        scalar: i64,
        round: Round,
    ) -> Result<(i128, u32), MoneyError> {
        amount(mant, scale)
            .checked_div(scalar, round)
            .map(|money| coeff(money.raw()))
    }

    /// Positive tie / above-half / below-half at a zero truncated coefficient.
    /// Negative results are the same magnitude with the sign flipped, except
    /// the directed modes, which are listed separately.
    fn ulp(round: Round, neg: bool, kind: &str) -> Result<i128, MoneyError> {
        let mag = match (kind, round) {
            (_, Round::Unnecessary) => return Err(MoneyError::Inexact),
            // Exactly half. Truncated coefficient 0 is even.
            ("tie", Round::HalfEven | Round::HalfDown | Round::Down) => 0,
            ("tie", Round::HalfUp | Round::Up) => 1,
            ("tie", Round::HalfCeiling | Round::Ceiling) => i128::from(u8::from(!neg)),
            ("tie", Round::HalfFloor | Round::Floor) => i128::from(u8::from(neg)),
            // Strictly above half. Every nearest mode steps away from zero.
            ("above", Round::Down) => 0,
            ("above", Round::Floor) => i128::from(u8::from(neg)),
            ("above", Round::Ceiling) => i128::from(u8::from(!neg)),
            ("above", _) => 1,
            // Strictly below half. Only the directed modes move.
            ("below", Round::Up) => 1,
            ("below", Round::Ceiling) => i128::from(u8::from(!neg)),
            ("below", Round::Floor) => i128::from(u8::from(neg)),
            ("below", _) => 0,
            _ => unreachable!("{kind}"),
        };
        Ok(if neg { -mag } else { mag })
    }

    #[test]
    fn mul_grows_scale_when_the_product_is_exact() {
        // 1.25 * 1.5 = 1.875 at scale 3. An i64 factor keeps the left scale.
        assert_eq!(
            mul_dec(125, 2, dec(15, 1), Round::Unnecessary).unwrap(),
            (1875, 3)
        );
        assert_eq!(mul_i64(125, 2, 3, Round::Down).unwrap(), (375, 2));
        assert_eq!(
            mul_dec(125, 2, dec(3, 0), Round::HalfEven).unwrap(),
            (375, 2)
        );
        // 1.875 * 1.1 = 2.0625 at scale 4. Scale accumulates along the chain.
        assert_eq!(
            mul_dec(1875, 3, dec(11, 1), Round::Unnecessary).unwrap(),
            (20625, 4)
        );
        // Trailing zeros stay. 1.50 * 2.00 = 3.0000, not 3.
        assert_eq!(
            mul_dec(150, 2, dec(200, 2), Round::Unnecessary).unwrap(),
            (30_000, 4)
        );
    }

    #[test]
    fn mul_zero_keeps_the_sum_of_scales() {
        // 1.25 * 0 = 0.00. The i64 factor has scale 0.
        let zero = mul_i64(125, 2, 0, Round::HalfUp).unwrap();
        assert_eq!(zero, (0, 2));
        assert!(!dec(zero.0, zero.1).is_sign_negative());
        // 1.25 * 0.000 = 0.00000. -1.25 * 0.000 is the same +0.
        assert_eq!(mul_dec(125, 2, dec(0, 3), Round::Down).unwrap(), (0, 5));
        assert_eq!(mul_dec(-125, 2, dec(0, 3), Round::Up).unwrap(), (0, 5));
        // 0.00 * 0.000 = 0.00000, including a zero dividend.
        assert_eq!(
            mul_dec(0, 2, dec(0, 3), Round::Unnecessary).unwrap(),
            (0, 5)
        );
        // Scale 28 * scale 28 cannot store scale 56. Zero stays exact at 28.
        assert_eq!(mul_dec(0, 28, dec(0, 28), Round::Floor).unwrap(), (0, 28));
    }

    #[test]
    fn mul_past_28_dp_rounds_once_for_every_mode() {
        // 15e-28 * 0.1 = 15e-29 = 1.5 ulp at scale 28. Tie, truncated coeff 1 (odd).
        for neg in [false, true] {
            let mant = if neg { -15 } else { 15 };
            for round in MODES {
                let got = mul_dec(mant, 28, dec(1, 1), round);
                let expect = match round {
                    Round::Unnecessary => Err(MoneyError::Inexact),
                    Round::HalfEven => Ok((if neg { -2 } else { 2 }, 28)),
                    other => ulp(other, neg, "tie").map(|mag| {
                        // ulp() assumes a zero truncated coefficient. This tie
                        // sits on 1, so rebuild from that base.
                        let base = if neg { -1 } else { 1 };
                        let step = if mag == 0 {
                            0
                        } else if neg {
                            -1
                        } else {
                            1
                        };
                        (base + step, 28)
                    }),
                };
                assert_eq!(got, expect, "{round:?} neg={neg}");
            }
        }
        // 25e-29 = 2.5 ulp. Tie on an even coefficient: HalfEven stays put.
        assert_eq!(
            mul_dec(25, 28, dec(1, 1), Round::HalfEven).unwrap(),
            (2, 28)
        );
        assert_eq!(mul_dec(25, 28, dec(1, 1), Round::HalfUp).unwrap(), (3, 28));
        assert_eq!(
            mul_dec(-25, 28, dec(1, 1), Round::HalfEven).unwrap(),
            (-2, 28)
        );
        assert_eq!(
            mul_dec(-25, 28, dec(1, 1), Round::HalfFloor).unwrap(),
            (-3, 28)
        );

        // 6e-29 is above half; 4e-29 is below half. Both are a single rounding
        // of the exact product at scale 28.
        for (mant, kind) in [(6, "above"), (4, "below")] {
            for neg in [false, true] {
                let signed = if neg { -mant } else { mant };
                for round in MODES {
                    let got = mul_dec(signed, 28, dec(1, 1), round);
                    let expect = ulp(round, neg, kind).map(|mag| (mag, 28));
                    assert_eq!(got, expect, "{kind} {round:?} neg={neg}");
                }
            }
        }
    }

    #[test]
    fn mul_does_not_double_round_when_two_digits_are_dropped() {
        // 145e-30 = 1.45 ulp at scale 28. One rounding sees "45", which is
        // below half, so HalfUp stays at 1. Rounding to 29 dp first (14.5 → 15)
        // and then to 28 dp would tie and step to 2.
        for neg in [false, true] {
            let mant = if neg { -145 } else { 145 };
            for round in MODES {
                // Truncated coefficient is 1. Below half, so nearest modes stay there.
                // A second rounding through 29 dp would turn HalfUp into 2.
                let got = mul_dec(mant, 28, dec(1, 2), round);
                let expect = ulp(round, neg, "below").map(|step| {
                    let base = if neg { -1 } else { 1 };
                    let delta = if step == 0 {
                        0
                    } else if neg {
                        -1
                    } else {
                        1
                    };
                    (base + delta, 28)
                });
                assert_eq!(got, expect, "{round:?} neg={neg}");
            }
            // Same rational via division: 145e-28 / 100.
            for round in MODES {
                let got = div_i64(mant, 28, 100, round);
                let expect = ulp(round, neg, "below").map(|step| {
                    let base = if neg { -1 } else { 1 };
                    let delta = if step == 0 {
                        0
                    } else if neg {
                        -1
                    } else {
                        1
                    };
                    (base + delta, 28)
                });
                assert_eq!(got, expect, "div {round:?} neg={neg}");
            }
        }
    }

    #[test]
    fn mul_shrinks_scale_when_the_coefficient_exceeds_96_bits() {
        let max = (1i128 << 96) - 1;
        // Exact product, but only after a trailing zero is removed.
        assert_eq!(mul_i64(max, 1, 10, Round::Unnecessary).unwrap(), (max, 0));
        assert_eq!(mul_i64(max, 2, 100, Round::HalfEven).unwrap(), (max, 0));
        // No scale left to give away.
        for round in MODES {
            assert_eq!(
                mul_i64(max, 0, 2, round),
                Err(MoneyError::Overflow),
                "{round:?}"
            );
            assert_eq!(
                mul_dec(max, 0, dec(2, 0), round),
                Err(MoneyError::Overflow),
                "{round:?}"
            );
        }
        // 3 * MAX at scale 1. Scale 1 does not fit; scale 0 is an even tie
        // (remainder 5). The rounded coefficient still fits in 96 bits.
        let prod = (max as u128) * 3;
        let quot = (prod / 10) as i128;
        assert_eq!(prod % 10, 5);
        assert_eq!(quot % 2, 0);
        for neg in [false, true] {
            let mant = if neg { -max } else { max };
            for round in MODES {
                let got = mul_i64(mant, 1, 3, round);
                let stay = if neg { -quot } else { quot };
                let expect = match round {
                    Round::Unnecessary => Err(MoneyError::Inexact),
                    // Even tie: HalfEven does not step.
                    Round::HalfEven | Round::HalfDown | Round::Down => Ok((stay, 0)),
                    Round::Floor | Round::HalfFloor if !neg => Ok((stay, 0)),
                    Round::Ceiling | Round::HalfCeiling if neg => Ok((stay, 0)),
                    _ => {
                        let bumped = quot + 1;
                        Ok((if neg { -bumped } else { bumped }, 0))
                    }
                };
                assert_eq!(got, expect, "{round:?} neg={neg}");
            }
        }
        // Square of the max coefficient at scale 20. The exact scale is 40.
        // The integer part fits only after the scale drops below 28, and the
        // coefficient is odd, so a nonzero digit is dropped.
        assert_eq!(
            mul_dec(max, 20, dec(max, 20), Round::Unnecessary),
            Err(MoneyError::Inexact)
        );
        let down = mul_dec(max, 20, dec(max, 20), Round::Down).unwrap();
        assert!(down.1 <= 28);
        assert!(down.0.unsigned_abs() < (1u128 << 96));
        assert_eq!(
            mul_dec(max, 0, dec(max, 0), Round::Unnecessary),
            Err(MoneyError::Overflow)
        );
    }

    #[test]
    fn mul_bump_that_overflows_96_bits_rounds_again_from_the_exact_product() {
        // P = MAX*10 + 5 at scale 2.
        // Scale 2 does not fit. Scale 1 is exactly MAX with remainder 5 (tie,
        // odd). Modes that step away from zero cannot store MAX+1, so they
        // drop one more digit and round P/100 once. That remainder is 55,
        // which is above half — not the failed bump carried forward.
        let max = (1u128 << 96) - 1;
        let prod = max * 10 + 5;
        assert_eq!(prod / 10, max);
        assert_eq!(prod % 10, 5);
        let quot = (prod / 100) as i128;
        assert_eq!(prod % 100, 55);
        let rest = 13_842_607_235_828_485_645_766_393i128;
        assert_eq!(rest.unsigned_abs() * 57_235u128, prod);

        for neg in [false, true] {
            // Negate only the coefficient so the product's sign is `neg`.
            let mant = if neg { -rest } else { rest };
            let scalar = 57_235i64;
            for round in MODES {
                let got = mul_i64(mant, 2, scalar, round);
                let expect = match (round, neg) {
                    (Round::Unnecessary, _) => Err(MoneyError::Inexact),
                    // Tie at scale 1, no step: the truncated coefficient fits.
                    (Round::HalfDown | Round::Down, _) => {
                        let stay = if neg { -(max as i128) } else { max as i128 };
                        Ok((stay, 1))
                    }
                    (Round::HalfFloor | Round::Floor, false) => Ok((max as i128, 1)),
                    (Round::HalfCeiling | Round::Ceiling, true) => Ok((-(max as i128), 1)),
                    // Stepped at scale 1, so round the exact product at scale 0.
                    // Remainder 55/100 is above half, and every one of these
                    // modes steps away from zero there.
                    _ => {
                        let bumped = quot + 1;
                        Ok((if neg { -bumped } else { bumped }, 0))
                    }
                };
                assert_eq!(got, expect, "{round:?} neg={neg} i64");
                let dec_scalar = dec(57_235, 0);
                assert_eq!(
                    mul_dec(mant, 2, dec_scalar, round),
                    expect,
                    "{round:?} neg={neg} decimal"
                );
            }
        }
    }

    #[test]
    fn fast_paths_keep_magnitude_sign_and_scale() {
        // 2^40 * 2^40 = 2^80. Both inputs fit in 64 bits; the product needs the high limb.
        let two40 = 1i128 << 40;
        assert_eq!(
            mul_dec(two40, 0, dec(two40, 0), Round::HalfEven).unwrap(),
            (1i128 << 80, 0)
        );
        assert_eq!(
            mul_dec(-two40, 1, dec(two40, 2), Round::Unnecessary).unwrap(),
            (-(1i128 << 80), 3)
        );
        // 2^50 * 2^50 = 2^100, which does not fit in 96 bits at scale 0.
        let two50 = 1i128 << 50;
        assert_eq!(
            mul_dec(two50, 0, dec(two50, 0), Round::Down),
            Err(MoneyError::Overflow)
        );
        // Exact limb division: 2.50 / 0.5 = 5.0, and 0.25 / 0.5 = 0.5.
        assert_eq!(
            div_dec(250, 2, dec(5, 1), Round::Unnecessary).unwrap(),
            (50, 1)
        );
        assert_eq!(div_dec(25, 2, dec(5, 1), Round::HalfEven).unwrap(), (5, 1));
        // Signs on the limb path.
        assert_eq!(
            mul_dec(-125, 2, dec(15, 1), Round::Unnecessary).unwrap(),
            (-1875, 3)
        );
        assert_eq!(
            div_dec(-250, 2, dec(5, 1), Round::Unnecessary).unwrap(),
            (-50, 1)
        );
        assert_eq!(
            div_dec(-250, 2, dec(-5, 1), Round::Unnecessary).unwrap(),
            (50, 1)
        );
        // 1.00 * i64::MIN stays exact at scale 2. 4.00 / 2 stays 2.00.
        assert_eq!(
            mul_i64(100, 2, i64::MIN, Round::Unnecessary).unwrap(),
            (-100 * (1i128 << 63), 2)
        );
        assert_eq!(div_i64(400, 2, 2, Round::HalfEven).unwrap(), (200, 2));
        assert_eq!(div_i64(-400, 2, -2, Round::Up).unwrap(), (200, 2));
    }

    #[test]
    fn div_exact_scale_starts_at_sa_minus_sb() {
        // 10.00 / 4 starts at scale 2, which is enough for 2.5, so the zero stays.
        assert_eq!(div_i64(1000, 2, 4, Round::Unnecessary).unwrap(), (250, 2));
        assert_eq!(
            div_dec(1000, 2, dec(4, 0), Round::HalfEven).unwrap(),
            (250, 2)
        );
        // 10.00 / 4.0 starts at scale 2 - 1 = 1: 2.5.
        assert_eq!(div_dec(1000, 2, dec(40, 1), Round::Up).unwrap(), (25, 1));
        // 1.50 / 0.50 starts at scale 0: 3.
        assert_eq!(
            div_dec(150, 2, dec(50, 2), Round::Unnecessary).unwrap(),
            (3, 0)
        );
        // 10 / 4 starts at scale 0 and grows by the one place 2.5 needs.
        assert_eq!(div_i64(10, 0, 4, Round::Down).unwrap(), (25, 1));
        // 1 / 8 and 1.0 / 8 both need scale 3. The dividend's scale 1 is not enough.
        assert_eq!(div_i64(1, 0, 8, Round::Unnecessary).unwrap(), (125, 3));
        assert_eq!(div_i64(10, 1, 8, Round::HalfUp).unwrap(), (125, 3));
        // 10.00 / 2 = 5.00. Exact at scale 0, and the starting scale is 2.
        assert_eq!(div_i64(1000, 2, 2, Round::Floor).unwrap(), (500, 2));
        // 1.000 / 1 starts at scale 3: 1.000. 5 / 1.000 starts below 0, so scale 0.
        assert_eq!(
            div_dec(1000, 3, dec(1, 0), Round::Unnecessary).unwrap(),
            (1000, 3)
        );
        assert_eq!(
            div_dec(5, 0, dec(1000, 3), Round::Unnecessary).unwrap(),
            (5, 0)
        );
        // 1 / 0.01 starts at scale -2 and lands on the integer 100.
        assert_eq!(div_dec(1, 0, dec(1, 2), Round::HalfEven).unwrap(), (100, 0));
        // Signs follow the quotient. Scales do not.
        assert_eq!(div_i64(-1000, 2, 4, Round::Unnecessary).unwrap(), (-250, 2));
        assert_eq!(div_i64(1000, 2, -4, Round::HalfEven).unwrap(), (-250, 2));
        assert_eq!(div_dec(-1000, 2, dec(-4, 0), Round::Up).unwrap(), (250, 2));
    }

    #[test]
    fn div_zero_uses_sa_minus_sb_and_zero_divisor_is_rejected() {
        assert_eq!(div_i64(0, 2, 4, Round::Up).unwrap(), (0, 2));
        // 0.00 / 1.500 starts at scale 2 - 3, which is below 0.
        assert_eq!(div_dec(0, 2, dec(1500, 3), Round::Down).unwrap(), (0, 0));
        assert_eq!(div_dec(0, 4, dec(10, 1), Round::HalfEven).unwrap(), (0, 3));
        assert_eq!(div_i64(0, 0, i64::MIN, Round::HalfEven).unwrap(), (0, 0));
        for round in MODES {
            assert_eq!(div_i64(0, 2, 0, round), Err(MoneyError::DivisionByZero));
            assert_eq!(div_i64(1000, 2, 0, round), Err(MoneyError::DivisionByZero));
            assert_eq!(
                div_dec(0, 4, dec(0, 3), round),
                Err(MoneyError::DivisionByZero)
            );
            assert_eq!(
                div_dec(15, 2, dec(0, 0), round),
                Err(MoneyError::DivisionByZero)
            );
        }
    }

    #[test]
    fn div_nonterminating_rounds_once_at_28_dp() {
        let ten28 = 10u128.pow(28);
        let ones = ((ten28 - 1) / 3) as i128;
        let twos = (2 * (ten28 - 1) / 3) as i128;
        assert_eq!(ones * 3 + 1, ten28 as i128);
        // 1/3 = 0.333...3|3...  Next digit 3 is below half.
        for neg in [false, true] {
            let mant = if neg { -1 } else { 1 };
            for round in MODES {
                let got = div_i64(mant, 0, 3, round);
                let expect = ulp(round, neg, "below").map(|step| {
                    let base = if neg { -ones } else { ones };
                    let delta = if step == 0 {
                        0
                    } else if neg {
                        -1
                    } else {
                        1
                    };
                    (base + delta, 28)
                });
                assert_eq!(got, expect, "1/3 {round:?} neg={neg}");
                // 1.00 / 3 is the same digits. The dividend scale is not a target.
                assert_eq!(div_i64(mant * 100, 2, 3, round), expect, "1.00/3 {round:?}");
            }
        }
        // 2/3 = 0.666...6|6...  Next digit 6 is above half.
        for neg in [false, true] {
            let mant = if neg { -2 } else { 2 };
            for round in MODES {
                let got = div_i64(mant, 0, 3, round);
                let expect = ulp(round, neg, "above").map(|step| {
                    let base = if neg { -twos } else { twos };
                    let delta = if step == 0 {
                        0
                    } else if neg {
                        -1
                    } else {
                        1
                    };
                    (base + delta, 28)
                });
                assert_eq!(got, expect, "2/3 {round:?} neg={neg}");
            }
        }
        // 1 / 2e28 = 5e-29, a tie at scale 28 on coefficient 0.
        let two_e28 = 2 * 10i128.pow(28);
        for neg in [false, true] {
            for round in MODES {
                let got = div_dec(if neg { -1 } else { 1 }, 0, dec(two_e28, 0), round);
                let expect = ulp(round, neg, "tie").map(|mag| (mag, 28));
                assert_eq!(got, expect, "tie {round:?} neg={neg}");
            }
        }
    }

    #[test]
    fn div_overflows_when_the_integer_part_does_not_fit() {
        let max = (1i128 << 96) - 1;
        for round in MODES {
            // MAX / 0.5 = 2*MAX, which is not a 96-bit integer.
            assert_eq!(div_dec(max, 0, dec(5, 1), round), Err(MoneyError::Overflow));
            assert_eq!(
                div_dec(-max, 0, dec(1, 1), round),
                Err(MoneyError::Overflow)
            );
            assert_eq!(div_i64(max, 0, 0, round), Err(MoneyError::DivisionByZero));
        }
        // Exact, but the preferred scale's coefficient is MAX*10. Scale falls
        // to 27, where the quotient is exactly MAX. Unnecessary succeeds.
        assert_eq!(
            div_dec(max, 28, dec(1, 1), Round::Unnecessary).unwrap(),
            (max, 27)
        );
        assert_eq!(
            div_dec(-max, 28, dec(-1, 1), Round::HalfEven).unwrap(),
            (max, 27)
        );
        // Edges that still fit: the full 96-bit coefficient, and 10^28.
        assert_eq!(div_i64(max, 28, 1, Round::Up).unwrap(), (max, 28));
        assert_eq!(
            div_i64(-(10i128.pow(28)), 0, 1, Round::Down).unwrap(),
            (-10i128.pow(28), 0)
        );
        let wide = div_i64(max, 0, i64::MIN, Round::Down).unwrap();
        assert!(wide.0 < 0);
        assert!(wide.1 <= 28);
        assert!(wide.0.unsigned_abs() < (1u128 << 96));
        let tiny = div_dec(1, 0, dec(i128::from(i64::MIN), 0), Round::HalfEven).unwrap();
        assert_eq!(tiny.1, 28);
        assert!(tiny.0 < 0);
    }

    #[test]
    fn unnecessary_succeeds_only_when_nothing_is_dropped() {
        assert_eq!(
            mul_dec(125, 2, dec(15, 1), Round::Unnecessary).unwrap(),
            (1875, 3)
        );
        assert_eq!(div_i64(1000, 2, 4, Round::Unnecessary).unwrap(), (250, 2));
        assert_eq!(
            mul_dec(1, 28, dec(1, 1), Round::Unnecessary),
            Err(MoneyError::Inexact)
        );
        assert_eq!(
            div_i64(1, 0, 3, Round::Unnecessary),
            Err(MoneyError::Inexact)
        );
        // Exact after a scale reduction: no nonzero digit is dropped.
        let max = (1i128 << 96) - 1;
        assert_eq!(
            mul_i64(max, 4, 1_000, Round::Unnecessary).unwrap(),
            (max, 1)
        );
        assert_eq!(
            mul_dec(max, 4, dec(1_000, 0), Round::Unnecessary).unwrap(),
            (max, 1)
        );
    }

    #[test]
    fn parse_shorthand_amount_text() {
        assert_eq!(
            parse_decimal_text(".5", Round::Unnecessary).unwrap(),
            dec(5, 1)
        );
        assert_eq!(
            parse_decimal_text("1.", Round::Unnecessary).unwrap(),
            dec(1, 0)
        );
        assert_eq!(
            parse_decimal_text("-.5", Round::Unnecessary).unwrap(),
            dec(-5, 1)
        );
        assert_eq!(
            parse_decimal_text("-1.", Round::Unnecessary).unwrap(),
            dec(-1, 0)
        );
        assert_eq!(
            parse_decimal_text("+1.5", Round::Unnecessary).unwrap(),
            dec(15, 1)
        );
        assert_eq!(
            parse_decimal_text("+.5", Round::Unnecessary).unwrap(),
            dec(5, 1)
        );
        assert_eq!(
            parse_decimal_text("+1.", Round::Unnecessary).unwrap(),
            dec(1, 0)
        );
        for bad in [
            "", ".", "-.", "+", "+.", "++1", "+-1", "-+1", "1e2", " 1", "1 ",
        ] {
            assert_eq!(
                parse_decimal_text(bad, Round::Down),
                Err(MoneyError::InvalidAmount),
                "{bad}"
            );
        }
    }

    #[cfg(feature = "alloc")]
    #[test]
    fn parse_many_fraction_digits_rounds_once() {
        let dotted_ones = |n: usize| {
            let mut s = alloc::string::String::from("0.");
            for _ in 0..n {
                s.push('1');
            }
            s
        };
        let frac39 = dotted_ones(39);
        let frac40 = dotted_ones(40);
        let frac100 = dotted_ones(100);
        for round in MODES {
            if round == Round::Unnecessary {
                assert_eq!(parse_decimal_text(&frac39, round), Err(MoneyError::Inexact));
                assert_eq!(parse_decimal_text(&frac40, round), Err(MoneyError::Inexact));
            } else {
                let _ = parse_decimal_text(&frac39, round)
                    .unwrap_or_else(|_| panic!("frac39 {:?}", round));
                let _ = parse_decimal_text(&frac40, round)
                    .unwrap_or_else(|_| panic!("frac40 {:?}", round));
            }
            let _ = parse_decimal_text(&frac100, round);
        }
        if let Ok(parsed) = parse_decimal_text(&frac100, Round::HalfUp) {
            assert!(parsed.mantissa() > 0);
        }
        assert_eq!(
            parse_decimal_text("999999999999999999999999999999999999999999999", Round::Down),
            Err(MoneyError::Overflow)
        );
    }

    fn decimal_wire_scale_29_zero() -> Decimal {
        #[repr(C)]
        struct DecimalBits {
            flags: u32,
            lo: u32,
            mid: u32,
            hi: u32,
        }
        // Malformed wire-scale (29) zero from a raw 16-byte layout.
        unsafe {
            core::mem::transmute::<DecimalBits, Decimal>(DecimalBits {
                flags: 29 << 16,
                lo: 0,
                mid: 0,
                hi: 0,
            })
        }
    }

    #[test]
    fn zero_at_wire_scale_29_ratio_scale() {
        use crate::Ratio;

        let zero = decimal_wire_scale_29_zero();
        assert!(zero.is_zero());
        assert_eq!(zero.scale(), 29);
        let half = Ratio::try_from_parts(1, 2).unwrap();
        assert_eq!(
            dec_scale_mul_ratio(zero, half, Round::Down),
            Err(MoneyError::Overflow)
        );
        assert_eq!(
            dec_scale_div_ratio(zero, half, Round::Down),
            Err(MoneyError::Overflow)
        );
        assert_eq!(
            dec_scale_div_ratio(zero, Ratio::ZERO, Round::Down),
            Err(MoneyError::DivisionByZero)
        );
    }
}
