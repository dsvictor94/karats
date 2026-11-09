//! Explicit conversions between integer and ratio stores.
//! Widening is exact or [`MoneyError::Overflow`]. Narrowing uses the caller's [`Round`].

use crate::error::MoneyError;
#[cfg(feature = "rational")]
use crate::pow10::pow10_u128;
use crate::pow10::{pow10_i64, pow10_i128, pow10_u64};
use crate::round::{self, Half, Round};
#[cfg(feature = "rational")]
use crate::store::minor::scaled_ratio;
#[cfg(feature = "rational")]
use crate::wide::{self, mul_u128};
#[cfg(feature = "rational")]
use num_rational::Ratio;

pub(crate) fn cast_i64_to_i64(
    raw: i64,
    from: u32,
    to: u32,
    round: Round,
) -> Result<i64, MoneyError> {
    rescale_i64(raw, from, to, round)
}

pub(crate) fn cast_i64_to_i128(
    raw: i64,
    from: u32,
    to: u32,
    round: Round,
) -> Result<i128, MoneyError> {
    rescale_i64_to_i128(raw, from, to, round)
}

pub(crate) fn cast_i128_to_i64(
    raw: i128,
    from: u32,
    to: u32,
    round: Round,
) -> Result<i64, MoneyError> {
    i64::try_from(rescale_i128(raw, from, to, round)?).map_err(|_| MoneyError::Overflow)
}

pub(crate) fn cast_i128_to_i128(
    raw: i128,
    from: u32,
    to: u32,
    round: Round,
) -> Result<i128, MoneyError> {
    rescale_i128(raw, from, to, round)
}

#[cfg(feature = "rational")]
pub(crate) fn int_to_ratio(raw: i128, scale: u32) -> Result<Ratio<i128>, MoneyError> {
    let (num, den) = scaled_ratio(raw < 0, raw.unsigned_abs(), scale)?;
    // `scaled_ratio` may yield a `u128` den; reject limbs outside `Ratio<i128>`.
    crate::store::dense::normalize(num, den)
}

#[cfg(feature = "rational")]
pub(crate) fn ratio_to_int(
    parts: Ratio<i128>,
    scale: u32,
    round: Round,
    to_i64: bool,
) -> Result<i128, MoneyError> {
    if crate::store::dense::numer(parts) == 0 {
        return Ok(0);
    }
    let neg = crate::store::dense::numer(parts) < 0;
    let mag = crate::store::dense::numer(parts).unsigned_abs();
    let mut den = crate::store::dense::denom(parts);
    let mut scale = scale;
    let twos = den.trailing_zeros().min(scale);
    if twos > 0 && twos < 128 {
        den >>= twos;
        scale -= twos;
    }
    while scale > 0 && den % 5 == 0 {
        den /= 5;
        scale -= 1;
    }
    let rounded = mul_pow10_div(neg, mag, scale, den, round)?;
    if to_i64 {
        i64::try_from(rounded)
            .map(i128::from)
            .map_err(|_| MoneyError::Overflow)
    } else {
        Ok(rounded)
    }
}

/// Change scale by an exact power of ten. The result has to fit in `i64`.
pub(crate) fn rescale_i64(value: i64, from: u32, to: u32, round: Round) -> Result<i64, MoneyError> {
    if from == to || value == 0 {
        return Ok(value);
    }
    if to > from {
        let factor = pow10_i64(to - from).ok_or(MoneyError::Overflow)?;
        return value.checked_mul(factor).ok_or(MoneyError::Overflow);
    }
    let exp = from - to;
    if let Some(factor) = pow10_i64(exp) {
        return div_i64_native(value, factor, round);
    }
    // Every `|i64|` is strictly less than `10^19`, so the quotient is 0.
    let neg = value < 0;
    let half = if exp == 19 {
        round::half_u64(
            value.unsigned_abs(),
            pow10_u64(19).expect("10^19 fits in u64"),
        )
    } else {
        Half::Less
    };
    if round::should_bump(false, neg, round, half)? {
        Ok(if neg { -1 } else { 1 })
    } else {
        Ok(0)
    }
}

/// Change scale by an exact power of ten. The result has to fit in `i128`.
pub(crate) fn rescale_i128(
    value: i128,
    from: u32,
    to: u32,
    round: Round,
) -> Result<i128, MoneyError> {
    if from == to || value == 0 {
        return Ok(value);
    }
    if to > from {
        let factor = pow10_i128(to - from).ok_or(MoneyError::Overflow)?;
        return value.checked_mul(factor).ok_or(MoneyError::Overflow);
    }
    let exp = from - to;
    if let Some(factor) = pow10_i128(exp) {
        return div_i128_by_u128(value, factor as u128, round);
    }
    // `2 * |i128|` is `2^128`, which is strictly less than `10^39`.
    let neg = value < 0;
    if round::should_bump(false, neg, round, Half::Less)? {
        Ok(if neg { -1 } else { 1 })
    } else {
        Ok(0)
    }
}

/// Scale an `i64` into an `i128`. Widening the scale can need the extra bits.
pub(crate) fn rescale_i64_to_i128(
    value: i64,
    from: u32,
    to: u32,
    round: Round,
) -> Result<i128, MoneyError> {
    if to > from {
        if value == 0 {
            return Ok(0);
        }
        let factor = pow10_i128(to - from).ok_or(MoneyError::Overflow)?;
        return i128::from(value)
            .checked_mul(factor)
            .ok_or(MoneyError::Overflow);
    }
    Ok(i128::from(rescale_i64(value, from, to, round)?))
}

/// Native toward-zero `i64` division, then one rounding decision.
pub(crate) fn div_i64_native(a: i64, b: i64, round: Round) -> Result<i64, MoneyError> {
    if b == 0 {
        return Err(MoneyError::DivisionByZero);
    }
    let quot = a.checked_div(b).ok_or(MoneyError::Overflow)?;
    let rem = a % b;
    if rem == 0 {
        return Ok(quot);
    }
    let neg = (a < 0) ^ (b < 0);
    let bump = round::should_bump(
        (quot & 1) != 0,
        neg,
        round,
        round::half_u64(rem.unsigned_abs(), b.unsigned_abs()),
    )?;
    if !bump {
        return Ok(quot);
    }
    if neg {
        quot.checked_sub(1).ok_or(MoneyError::Overflow)
    } else {
        quot.checked_add(1).ok_or(MoneyError::Overflow)
    }
}

/// Divide an `i128` by a positive `u128` magnitude with one rounding.
pub(crate) fn div_i128_by_u128(a: i128, den: u128, round: Round) -> Result<i128, MoneyError> {
    if den == 0 {
        return Err(MoneyError::DivisionByZero);
    }
    let neg = a < 0;
    let mag = a.unsigned_abs();
    round::finish_i128(neg, mag / den, mag % den, den, round)
}

/// `round(mag * 10^exp / den)` into an `i128`.
#[cfg(feature = "rational")]
fn mul_pow10_div(
    neg: bool,
    mag: u128,
    exp: u32,
    den: u128,
    round: Round,
) -> Result<i128, MoneyError> {
    if den == 0 {
        return Err(MoneyError::DivisionByZero);
    }
    if mag == 0 {
        return Ok(0);
    }
    if exp == 0 {
        return round::finish_i128(neg, mag / den, mag % den, den, round);
    }
    if exp <= 38 {
        let factor = pow10_u128(exp)?;
        if mag <= u128::MAX / factor {
            let prod = mag * factor;
            return round::finish_i128(neg, prod / den, prod % den, den, round);
        }
        let (quot, rem) = mul_u128(mag, factor).div_rem_u128(den)?;
        return round::finish_u256(neg, quot, rem, den, round);
    }
    if exp > 77 {
        return Err(MoneyError::Overflow);
    }
    let prod = wide::pow10(exp)?.mul_u128(mag)?;
    let (quot, rem) = prod.div_rem_u128(den)?;
    round::finish_u256(neg, quot, rem, den, round)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pow10::pow10_i128;

    #[test]
    fn rescale_stays_on_the_native_width() {
        assert_eq!(rescale_i64(19, 0, 2, Round::Unnecessary).unwrap(), 1900);
        assert_eq!(
            rescale_i64(i64::MAX, 0, 1, Round::Down),
            Err(MoneyError::Overflow)
        );
        assert_eq!(
            rescale_i64(1, 0, 19, Round::Down),
            Err(MoneyError::Overflow)
        );
        assert_eq!(
            rescale_i64(6_000_000_000_000_000_000, 19, 0, Round::HalfUp).unwrap(),
            1
        );
        assert_eq!(
            rescale_i64(4_000_000_000_000_000_000, 19, 0, Round::HalfUp).unwrap(),
            0
        );
        assert_eq!(
            rescale_i64(4_000_000_000_000_000_000, 19, 0, Round::Up).unwrap(),
            1
        );
        assert_eq!(
            rescale_i64(-4_000_000_000_000_000_000, 19, 0, Round::Floor).unwrap(),
            -1
        );
        assert_eq!(rescale_i64(1, 40, 0, Round::Up).unwrap(), 1);
        assert_eq!(rescale_i64(1, 40, 0, Round::Down).unwrap(), 0);
        assert_eq!(
            rescale_i64(1, 40, 0, Round::Unnecessary),
            Err(MoneyError::Inexact)
        );
        assert_eq!(rescale_i128(1, 80, 0, Round::Up).unwrap(), 1);
        assert_eq!(rescale_i128(1, 80, 0, Round::Down).unwrap(), 0);
        assert_eq!(
            rescale_i128(1, 0, 39, Round::Down),
            Err(MoneyError::Overflow)
        );
        assert_eq!(
            rescale_i64_to_i128(i64::MAX, 0, 19, Round::Unnecessary).unwrap(),
            i128::from(i64::MAX) * pow10_i128(19).unwrap()
        );
    }

    #[test]
    fn native_i64_division_handles_min() {
        assert_eq!(
            div_i64_native(i64::MIN, -1, Round::Down),
            Err(MoneyError::Overflow)
        );
        assert_eq!(
            div_i64_native(i64::MIN, 2, Round::Down).unwrap(),
            i64::MIN / 2
        );
        assert_eq!(
            div_i128_by_u128(i128::MIN, 2, Round::Down).unwrap(),
            i128::MIN / 2
        );
    }
}
