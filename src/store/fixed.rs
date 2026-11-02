//! Integer with an explicit decimal scale, in powers of ten of the major unit.

use core::fmt;
use core::marker::PhantomData;

use super::minor::{self, scaled_ratio};
use super::sealed::Sealed;
use super::{Store, StoreOps};
use crate::error::MoneyError;
use crate::format::write_scaled;
use crate::fraction::Fraction;

/// Fixed-scale store. `SCALE` is the number of digits after the major unit,
/// independent of the currency's scale.
#[derive(Copy, Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct Fixed<I, const SCALE: u8> {
    _i: PhantomData<fn() -> I>,
}

impl<I, const SCALE: u8> Sealed for Fixed<I, SCALE> {}

impl<const SCALE: u8> Store for Fixed<i64, SCALE> {
    type Raw = i64;
}

impl<const SCALE: u8> Store for Fixed<i128, SCALE> {
    type Raw = i128;
}

impl<const SCALE: u8> StoreOps for Fixed<i64, SCALE> {
    fn zero() -> Self::Raw {
        0
    }
    fn add(a: Self::Raw, b: Self::Raw) -> Result<Self::Raw, MoneyError> {
        minor::add_i64(a, b)
    }
    fn sub(a: Self::Raw, b: Self::Raw) -> Result<Self::Raw, MoneyError> {
        minor::sub_i64(a, b)
    }
    fn neg(a: Self::Raw) -> Result<Self::Raw, MoneyError> {
        minor::neg_i64(a)
    }
    fn rem(a: Self::Raw, b: Self::Raw) -> Result<Self::Raw, MoneyError> {
        minor::rem_i64(a, b)
    }
    fn ratio(a: Self::Raw, b: Self::Raw) -> Result<Fraction, MoneyError> {
        // Same scale, so the scale cancels.
        MinorRatio::<i64>::ratio(a, b)
    }
    fn write_amount(
        raw: Self::Raw,
        _currency_scale: u8,
        f: &mut fmt::Formatter<'_>,
    ) -> fmt::Result {
        write_scaled(i128::from(raw), u32::from(SCALE), f)
    }
    fn eq_value_ratio(raw: Self::Raw, _currency_scale: u8) -> Result<(i128, u128), MoneyError> {
        scaled_ratio(raw < 0, u128::from(raw.unsigned_abs()), u32::from(SCALE))
    }
    fn is_zero(raw: Self::Raw) -> bool {
        raw == 0
    }
    fn signum(raw: Self::Raw) -> i8 {
        raw.signum() as i8
    }
    fn abs(raw: Self::Raw) -> Result<Self::Raw, MoneyError> {
        raw.checked_abs().ok_or(MoneyError::Overflow)
    }
}

impl<const SCALE: u8> StoreOps for Fixed<i128, SCALE> {
    fn zero() -> Self::Raw {
        0
    }
    fn add(a: Self::Raw, b: Self::Raw) -> Result<Self::Raw, MoneyError> {
        minor::add_i128(a, b)
    }
    fn sub(a: Self::Raw, b: Self::Raw) -> Result<Self::Raw, MoneyError> {
        minor::sub_i128(a, b)
    }
    fn neg(a: Self::Raw) -> Result<Self::Raw, MoneyError> {
        minor::neg_i128(a)
    }
    fn rem(a: Self::Raw, b: Self::Raw) -> Result<Self::Raw, MoneyError> {
        minor::rem_i128(a, b)
    }
    fn ratio(a: Self::Raw, b: Self::Raw) -> Result<Fraction, MoneyError> {
        MinorRatio::<i128>::ratio(a, b)
    }
    fn write_amount(
        raw: Self::Raw,
        _currency_scale: u8,
        f: &mut fmt::Formatter<'_>,
    ) -> fmt::Result {
        write_scaled(raw, u32::from(SCALE), f)
    }
    fn eq_value_ratio(raw: Self::Raw, _currency_scale: u8) -> Result<(i128, u128), MoneyError> {
        scaled_ratio(raw < 0, raw.unsigned_abs(), u32::from(SCALE))
    }
    fn is_zero(raw: Self::Raw) -> bool {
        raw == 0
    }
    fn signum(raw: Self::Raw) -> i8 {
        raw.signum() as i8
    }
    fn abs(raw: Self::Raw) -> Result<Self::Raw, MoneyError> {
        raw.checked_abs().ok_or(MoneyError::Overflow)
    }
}

struct MinorRatio<I>(PhantomData<I>);

impl MinorRatio<i64> {
    fn ratio(a: i64, b: i64) -> Result<Fraction, MoneyError> {
        <super::Minor<i64> as StoreOps>::ratio(a, b)
    }
}

impl MinorRatio<i128> {
    fn ratio(a: i128, b: i128) -> Result<Fraction, MoneyError> {
        <super::Minor<i128> as StoreOps>::ratio(a, b)
    }
}
