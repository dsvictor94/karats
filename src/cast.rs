//! Explicit conversions between integer and ratio stores.
//! Widening is exact or [`MoneyError::Overflow`]. Narrowing uses the caller's [`Round`].

use crate::error::MoneyError;
use crate::round::{self, Round};
use crate::store::minor::scaled_ratio;
use crate::store::ratio::RatioParts;

pub(crate) fn cast_i64_to_i64(
    raw: i64,
    from: u32,
    to: u32,
    round: Round,
) -> Result<i64, MoneyError> {
    round::rescale_i64(raw, from, to, round)
}

pub(crate) fn cast_i64_to_i128(
    raw: i64,
    from: u32,
    to: u32,
    round: Round,
) -> Result<i128, MoneyError> {
    round::rescale_i64_to_i128(raw, from, to, round)
}

pub(crate) fn cast_i128_to_i64(
    raw: i128,
    from: u32,
    to: u32,
    round: Round,
) -> Result<i64, MoneyError> {
    i64::try_from(round::rescale_i128(raw, from, to, round)?).map_err(|_| MoneyError::Overflow)
}

pub(crate) fn cast_i128_to_i128(
    raw: i128,
    from: u32,
    to: u32,
    round: Round,
) -> Result<i128, MoneyError> {
    round::rescale_i128(raw, from, to, round)
}

pub(crate) fn int_to_ratio(raw: i128, scale: u32) -> Result<RatioParts, MoneyError> {
    let (num, den) = scaled_ratio(raw < 0, raw.unsigned_abs(), scale)?;
    Ok(RatioParts::new_reduced(num, den))
}

pub(crate) fn ratio_to_int(
    parts: RatioParts,
    scale: u32,
    round: Round,
    to_i64: bool,
) -> Result<i128, MoneyError> {
    if parts.numerator() == 0 {
        return Ok(0);
    }
    let neg = parts.numerator() < 0;
    let mag = parts.numerator().unsigned_abs();
    let mut den = parts.denominator();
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
    let rounded = round::mul_div_pow10(neg, mag, scale, den, round)?;
    if to_i64 {
        i64::try_from(rounded)
            .map(i128::from)
            .map_err(|_| MoneyError::Overflow)
    } else {
        Ok(rounded)
    }
}
