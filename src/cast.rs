//! Explicit conversions between stores. Widening is exact or [`MoneyError::Overflow`].
//! Narrowing uses the caller's [`Round`].

use crate::error::MoneyError;
use crate::round::Round;
use crate::store::minor::scaled_ratio;
use crate::store::ratio::{RatioParts, normalize};
use crate::store::{Fixed, Minor, Ratio, Store, fit_width, rescale_int};

#[doc(hidden)]
pub trait CastFrom<R: Store>: Store {
    fn cast_from(raw: R::Raw, currency_scale: u8, round: Round) -> Result<Self::Raw, MoneyError>;
}

fn int_to_int(
    raw: i128,
    from: u32,
    to: u32,
    round: Round,
    to_i64: bool,
) -> Result<i128, MoneyError> {
    fit_width(rescale_int(raw, from, to, round)?, to_i64)
}

fn int_to_ratio(raw: i128, scale: u32) -> Result<RatioParts, MoneyError> {
    let (num, den) = scaled_ratio(raw, scale)?;
    Ok(RatioParts::new_reduced(num, den))
}

fn ratio_to_int(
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

impl CastFrom<Minor<i64>> for Minor<i64> {
    fn cast_from(raw: i64, _: u8, _: Round) -> Result<i64, MoneyError> {
        Ok(raw)
    }
}
impl CastFrom<Minor<i128>> for Minor<i128> {
    fn cast_from(raw: i128, _: u8, _: Round) -> Result<i128, MoneyError> {
        Ok(raw)
    }
}
impl CastFrom<Minor<i64>> for Minor<i128> {
    fn cast_from(raw: i64, _: u8, _: Round) -> Result<i128, MoneyError> {
        Ok(i128::from(raw))
    }
}
impl CastFrom<Minor<i128>> for Minor<i64> {
    fn cast_from(raw: i128, _: u8, _: Round) -> Result<i64, MoneyError> {
        i64::try_from(raw).map_err(|_| MoneyError::Overflow)
    }
}

impl<const SCALE: u8> CastFrom<Minor<i64>> for Fixed<i64, SCALE> {
    fn cast_from(raw: i64, currency_scale: u8, round: Round) -> Result<i64, MoneyError> {
        i64::try_from(int_to_int(
            i128::from(raw),
            u32::from(currency_scale),
            u32::from(SCALE),
            round,
            true,
        )?)
        .map_err(|_| MoneyError::Overflow)
    }
}
impl<const SCALE: u8> CastFrom<Minor<i64>> for Fixed<i128, SCALE> {
    fn cast_from(raw: i64, currency_scale: u8, round: Round) -> Result<i128, MoneyError> {
        int_to_int(
            i128::from(raw),
            u32::from(currency_scale),
            u32::from(SCALE),
            round,
            false,
        )
    }
}
impl<const SCALE: u8> CastFrom<Minor<i128>> for Fixed<i64, SCALE> {
    fn cast_from(raw: i128, currency_scale: u8, round: Round) -> Result<i64, MoneyError> {
        i64::try_from(int_to_int(
            raw,
            u32::from(currency_scale),
            u32::from(SCALE),
            round,
            true,
        )?)
        .map_err(|_| MoneyError::Overflow)
    }
}
impl<const SCALE: u8> CastFrom<Minor<i128>> for Fixed<i128, SCALE> {
    fn cast_from(raw: i128, currency_scale: u8, round: Round) -> Result<i128, MoneyError> {
        int_to_int(
            raw,
            u32::from(currency_scale),
            u32::from(SCALE),
            round,
            false,
        )
    }
}

impl<const SCALE: u8> CastFrom<Fixed<i64, SCALE>> for Minor<i64> {
    fn cast_from(raw: i64, currency_scale: u8, round: Round) -> Result<i64, MoneyError> {
        i64::try_from(int_to_int(
            i128::from(raw),
            u32::from(SCALE),
            u32::from(currency_scale),
            round,
            true,
        )?)
        .map_err(|_| MoneyError::Overflow)
    }
}
impl<const SCALE: u8> CastFrom<Fixed<i64, SCALE>> for Minor<i128> {
    fn cast_from(raw: i64, currency_scale: u8, round: Round) -> Result<i128, MoneyError> {
        int_to_int(
            i128::from(raw),
            u32::from(SCALE),
            u32::from(currency_scale),
            round,
            false,
        )
    }
}
impl<const SCALE: u8> CastFrom<Fixed<i128, SCALE>> for Minor<i64> {
    fn cast_from(raw: i128, currency_scale: u8, round: Round) -> Result<i64, MoneyError> {
        i64::try_from(int_to_int(
            raw,
            u32::from(SCALE),
            u32::from(currency_scale),
            round,
            true,
        )?)
        .map_err(|_| MoneyError::Overflow)
    }
}
impl<const SCALE: u8> CastFrom<Fixed<i128, SCALE>> for Minor<i128> {
    fn cast_from(raw: i128, currency_scale: u8, round: Round) -> Result<i128, MoneyError> {
        int_to_int(
            raw,
            u32::from(SCALE),
            u32::from(currency_scale),
            round,
            false,
        )
    }
}

impl<const FROM: u8, const TO: u8> CastFrom<Fixed<i64, FROM>> for Fixed<i64, TO> {
    fn cast_from(raw: i64, _: u8, round: Round) -> Result<i64, MoneyError> {
        i64::try_from(int_to_int(
            i128::from(raw),
            u32::from(FROM),
            u32::from(TO),
            round,
            true,
        )?)
        .map_err(|_| MoneyError::Overflow)
    }
}
impl<const FROM: u8, const TO: u8> CastFrom<Fixed<i64, FROM>> for Fixed<i128, TO> {
    fn cast_from(raw: i64, _: u8, round: Round) -> Result<i128, MoneyError> {
        int_to_int(
            i128::from(raw),
            u32::from(FROM),
            u32::from(TO),
            round,
            false,
        )
    }
}
impl<const FROM: u8, const TO: u8> CastFrom<Fixed<i128, FROM>> for Fixed<i64, TO> {
    fn cast_from(raw: i128, _: u8, round: Round) -> Result<i64, MoneyError> {
        i64::try_from(int_to_int(
            raw,
            u32::from(FROM),
            u32::from(TO),
            round,
            true,
        )?)
        .map_err(|_| MoneyError::Overflow)
    }
}
impl<const FROM: u8, const TO: u8> CastFrom<Fixed<i128, FROM>> for Fixed<i128, TO> {
    fn cast_from(raw: i128, _: u8, round: Round) -> Result<i128, MoneyError> {
        int_to_int(raw, u32::from(FROM), u32::from(TO), round, false)
    }
}

impl CastFrom<Minor<i64>> for Ratio<i128> {
    fn cast_from(raw: i64, currency_scale: u8, _: Round) -> Result<RatioParts, MoneyError> {
        int_to_ratio(i128::from(raw), u32::from(currency_scale))
    }
}
impl CastFrom<Minor<i128>> for Ratio<i128> {
    fn cast_from(raw: i128, currency_scale: u8, _: Round) -> Result<RatioParts, MoneyError> {
        int_to_ratio(raw, u32::from(currency_scale))
    }
}
impl<const SCALE: u8> CastFrom<Fixed<i64, SCALE>> for Ratio<i128> {
    fn cast_from(raw: i64, _: u8, _: Round) -> Result<RatioParts, MoneyError> {
        int_to_ratio(i128::from(raw), u32::from(SCALE))
    }
}
impl<const SCALE: u8> CastFrom<Fixed<i128, SCALE>> for Ratio<i128> {
    fn cast_from(raw: i128, _: u8, _: Round) -> Result<RatioParts, MoneyError> {
        int_to_ratio(raw, u32::from(SCALE))
    }
}

impl CastFrom<Ratio<i128>> for Minor<i64> {
    fn cast_from(raw: RatioParts, currency_scale: u8, round: Round) -> Result<i64, MoneyError> {
        i64::try_from(ratio_to_int(raw, u32::from(currency_scale), round, true)?)
            .map_err(|_| MoneyError::Overflow)
    }
}
impl CastFrom<Ratio<i128>> for Minor<i128> {
    fn cast_from(raw: RatioParts, currency_scale: u8, round: Round) -> Result<i128, MoneyError> {
        ratio_to_int(raw, u32::from(currency_scale), round, false)
    }
}
impl<const SCALE: u8> CastFrom<Ratio<i128>> for Fixed<i64, SCALE> {
    fn cast_from(raw: RatioParts, _: u8, round: Round) -> Result<i64, MoneyError> {
        i64::try_from(ratio_to_int(raw, u32::from(SCALE), round, true)?)
            .map_err(|_| MoneyError::Overflow)
    }
}
impl<const SCALE: u8> CastFrom<Ratio<i128>> for Fixed<i128, SCALE> {
    fn cast_from(raw: RatioParts, _: u8, round: Round) -> Result<i128, MoneyError> {
        ratio_to_int(raw, u32::from(SCALE), round, false)
    }
}

impl CastFrom<Ratio<i128>> for Ratio<i128> {
    fn cast_from(raw: RatioParts, _: u8, _: Round) -> Result<RatioParts, MoneyError> {
        normalize(raw.numerator(), raw.denominator())
    }
}
