//! Explicit conversions between integer and ratio stores.
//! Widening is exact or [`MoneyError::Overflow`]. Narrowing uses the caller's [`Round`].

use crate::error::MoneyError;
use crate::round::Round;
use crate::store::minor::scaled_ratio;
use crate::store::ratio::RatioParts;
use crate::store::rescale_int;

pub(crate) fn int_to_int(
    raw: i128,
    from: u32,
    to: u32,
    round: Round,
    to_i64: bool,
) -> Result<i128, MoneyError> {
    let wide = rescale_int(raw, from, to, round)?;
    if to_i64 {
        i64::try_from(wide)
            .map(i128::from)
            .map_err(|_| MoneyError::Overflow)
    } else {
        Ok(wide)
    }
}

pub(crate) fn int_to_ratio(raw: i128, scale: u32) -> Result<RatioParts, MoneyError> {
    let (num, den) = scaled_ratio(raw, scale)?;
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
    let rounded = crate::round::mul_div_pow10(neg, mag, scale, den, round)?;
    if to_i64 {
        i64::try_from(rounded)
            .map(i128::from)
            .map_err(|_| MoneyError::Overflow)
    } else {
        Ok(rounded)
    }
}
