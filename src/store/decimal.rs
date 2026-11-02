//! `rust_decimal::Decimal` store. Scale lives in the decimal, not in the currency.

use core::fmt;

use num_traits::{CheckedAdd, CheckedRem, CheckedSub};

use super::minor::scaled_ratio;
use super::sealed::Sealed;
use super::{Store, StoreOps};
use crate::cast::CastFrom;
use crate::error::MoneyError;
use crate::format::write_scaled;
use crate::fraction::Fraction;
use crate::pow10::pow10_u128;
use crate::round::{self, Round};
use crate::store::ratio::{RatioParts, normalize};
use crate::store::{Fixed, Minor, Ratio};
use rust_decimal::Decimal;

/// Optional decimal store. Sixteen bytes. Enable the `decimal` feature.
#[derive(Copy, Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct Dec;

impl Sealed for Dec {}

impl Store for Dec {
    type Raw = Decimal;
}

fn checked(value: Option<Decimal>) -> Result<Decimal, MoneyError> {
    value.ok_or(MoneyError::Overflow)
}

fn dec_ratio(raw: Decimal) -> Result<Fraction, MoneyError> {
    let mantissa = raw.mantissa();
    let (num, den) = scaled_ratio(mantissa < 0, mantissa.unsigned_abs(), raw.scale())?;
    Fraction::new(num, den)
}

impl StoreOps for Dec {
    fn zero() -> Self::Raw {
        Decimal::ZERO
    }
    fn add(a: Self::Raw, b: Self::Raw) -> Result<Self::Raw, MoneyError> {
        checked(CheckedAdd::checked_add(&a, &b))
    }
    fn sub(a: Self::Raw, b: Self::Raw) -> Result<Self::Raw, MoneyError> {
        checked(CheckedSub::checked_sub(&a, &b))
    }
    fn neg(a: Self::Raw) -> Result<Self::Raw, MoneyError> {
        Ok(-a)
    }
    fn rem(a: Self::Raw, b: Self::Raw) -> Result<Self::Raw, MoneyError> {
        if b.is_zero() {
            return Err(MoneyError::DivisionByZero);
        }
        checked(CheckedRem::checked_rem(&a, &b))
    }
    fn ratio(a: Self::Raw, b: Self::Raw) -> Result<Fraction, MoneyError> {
        if b.is_zero() {
            return Err(MoneyError::DivisionByZero);
        }
        let left = dec_ratio(a)?;
        let right = dec_ratio(b)?;
        // (n1/d1) / (n2/d2) = (n1*d2) / (d1*|n2|), reduced before fitting.
        let neg = (left.numerator() < 0) ^ (right.numerator() < 0);
        let parts = crate::store::ratio::mul_parts_factor(
            crate::store::ratio::RatioParts::new_reduced(left.numerator(), left.denominator()),
            neg ^ (left.numerator() < 0),
            right.denominator(),
            right.numerator().unsigned_abs(),
        )?;
        Ok(Fraction::from_reduced(
            parts.numerator(),
            parts.denominator(),
        ))
    }
    fn write_amount(
        raw: Self::Raw,
        _currency_scale: u8,
        f: &mut fmt::Formatter<'_>,
    ) -> fmt::Result {
        write_scaled(raw.mantissa(), raw.scale(), f)
    }
    fn eq_value_ratio(raw: Self::Raw, _currency_scale: u8) -> Result<(i128, u128), MoneyError> {
        scaled_ratio(
            raw.mantissa() < 0,
            raw.mantissa().unsigned_abs(),
            raw.scale(),
        )
    }
    fn is_zero(raw: Self::Raw) -> bool {
        raw.is_zero()
    }
    fn signum(raw: Self::Raw) -> i8 {
        if raw.is_zero() {
            0
        } else if raw.is_sign_negative() {
            -1
        } else {
            1
        }
    }
    fn abs(raw: Self::Raw) -> Result<Self::Raw, MoneyError> {
        Ok(raw.abs())
    }
}

#[allow(dead_code)]
pub(crate) fn round_decimal(raw: Decimal, round: Round) -> Result<i128, MoneyError> {
    let den = pow10_u128(raw.scale())?;
    round::round_div_i128(raw.mantissa(), den, round)
}

fn from_scaled(raw: i128, scale: u32) -> Result<Decimal, MoneyError> {
    Decimal::try_from_i128_with_scale(raw, scale).map_err(|_| MoneyError::Overflow)
}

impl CastFrom<Minor<i64>> for Dec {
    fn cast_from(raw: i64, currency_scale: u8, _: Round) -> Result<Decimal, MoneyError> {
        from_scaled(i128::from(raw), u32::from(currency_scale))
    }
}
impl CastFrom<Minor<i128>> for Dec {
    fn cast_from(raw: i128, currency_scale: u8, _: Round) -> Result<Decimal, MoneyError> {
        from_scaled(raw, u32::from(currency_scale))
    }
}
impl<const SCALE: u8> CastFrom<Fixed<i64, SCALE>> for Dec {
    fn cast_from(raw: i64, _: u8, _: Round) -> Result<Decimal, MoneyError> {
        from_scaled(i128::from(raw), u32::from(SCALE))
    }
}
impl<const SCALE: u8> CastFrom<Fixed<i128, SCALE>> for Dec {
    fn cast_from(raw: i128, _: u8, _: Round) -> Result<Decimal, MoneyError> {
        from_scaled(raw, u32::from(SCALE))
    }
}
impl CastFrom<Ratio<i128>> for Dec {
    fn cast_from(raw: RatioParts, currency_scale: u8, round: Round) -> Result<Decimal, MoneyError> {
        let factor = pow10_u128(u32::from(currency_scale))?;
        let scaled = round::mul_div_i128(raw.numerator(), false, factor, raw.denominator(), round)?;
        from_scaled(scaled, u32::from(currency_scale))
    }
}

impl CastFrom<Dec> for Minor<i64> {
    fn cast_from(raw: Decimal, currency_scale: u8, round: Round) -> Result<i64, MoneyError> {
        let wide = round::rescale_i128(
            raw.mantissa(),
            raw.scale(),
            u32::from(currency_scale),
            round,
        )?;
        i64::try_from(wide).map_err(|_| MoneyError::Overflow)
    }
}
impl CastFrom<Dec> for Minor<i128> {
    fn cast_from(raw: Decimal, currency_scale: u8, round: Round) -> Result<i128, MoneyError> {
        round::rescale_i128(
            raw.mantissa(),
            raw.scale(),
            u32::from(currency_scale),
            round,
        )
    }
}
impl<const SCALE: u8> CastFrom<Dec> for Fixed<i64, SCALE> {
    fn cast_from(raw: Decimal, _: u8, round: Round) -> Result<i64, MoneyError> {
        let wide = round::rescale_i128(raw.mantissa(), raw.scale(), u32::from(SCALE), round)?;
        i64::try_from(wide).map_err(|_| MoneyError::Overflow)
    }
}
impl<const SCALE: u8> CastFrom<Dec> for Fixed<i128, SCALE> {
    fn cast_from(raw: Decimal, _: u8, round: Round) -> Result<i128, MoneyError> {
        round::rescale_i128(raw.mantissa(), raw.scale(), u32::from(SCALE), round)
    }
}
impl CastFrom<Dec> for Ratio<i128> {
    fn cast_from(raw: Decimal, _: u8, _: Round) -> Result<RatioParts, MoneyError> {
        let mantissa = raw.mantissa();
        let (num, den) = scaled_ratio(mantissa < 0, mantissa.unsigned_abs(), raw.scale())?;
        normalize(num, den)
    }
}
impl CastFrom<Dec> for Dec {
    fn cast_from(raw: Decimal, _: u8, _: Round) -> Result<Decimal, MoneyError> {
        Ok(raw)
    }
}
