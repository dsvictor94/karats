//! Integer with an explicit decimal scale, in powers of ten of the major unit.

use core::fmt;
use core::marker::PhantomData;
use core::str::FromStr;

use super::minor;
use super::sealed::Sealed;
use super::{Store, SumRaw, WriteAmount, impl_money_ops, impl_store_cast};
use crate::currency::{CurrencyKind, StaticCurrency};
use crate::error::MoneyError;
use crate::format::{self, write_scaled};
use crate::fraction::Fraction;
use crate::money::{AnyMoney, Money, raw_slice_mut};
use crate::round::Round;
use crate::scalar::ScalarFor;
use crate::split;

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

fn write_i64(raw: i64, scale: u8, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    write_scaled(i128::from(raw), u32::from(scale), f)
}

fn write_i128(raw: i128, scale: u8, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    write_scaled(raw, u32::from(scale), f)
}

impl<const SCALE: u8> SumRaw for Fixed<i64, SCALE> {
    fn zero_raw() -> i64 {
        0
    }
    fn add_raw(a: i64, b: i64) -> Result<i64, MoneyError> {
        minor::add_i64(a, b)
    }
}

impl<const SCALE: u8> SumRaw for Fixed<i128, SCALE> {
    fn zero_raw() -> i128 {
        0
    }
    fn add_raw(a: i128, b: i128) -> Result<i128, MoneyError> {
        minor::add_i128(a, b)
    }
}

impl<const SCALE: u8> WriteAmount for Fixed<i64, SCALE> {
    fn write_amount(raw: i64, _currency_scale: u8, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write_i64(raw, SCALE, f)
    }
}

impl<const SCALE: u8> WriteAmount for Fixed<i128, SCALE> {
    fn write_amount(raw: i128, _currency_scale: u8, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write_i128(raw, SCALE, f)
    }
}

macro_rules! impl_fixed {
    ($raw:ty, $add:path, $sub:path, $neg:path, $rem:path, $apply:path, $split:path, $split_each:path, $alloc:path, $alloc_each:path, $write:path) => {
        impl<C: CurrencyKind, const SCALE: u8> Money<C, Fixed<$raw, SCALE>> {
            pub const fn from_fixed(raw: $raw) -> Self {
                Self::from_raw(raw)
            }
            pub const fn fixed(self) -> $raw {
                self.raw
            }
            pub const fn checked_add(self, rhs: Self) -> Result<Self, MoneyError> {
                match $add(self.raw, rhs.raw) {
                    Ok(raw) => Ok(Self::from_raw(raw)),
                    Err(err) => Err(err),
                }
            }
            pub const fn checked_sub(self, rhs: Self) -> Result<Self, MoneyError> {
                match $sub(self.raw, rhs.raw) {
                    Ok(raw) => Ok(Self::from_raw(raw)),
                    Err(err) => Err(err),
                }
            }
            pub const fn checked_neg(self) -> Result<Self, MoneyError> {
                match $neg(self.raw) {
                    Ok(raw) => Ok(Self::from_raw(raw)),
                    Err(err) => Err(err),
                }
            }
            pub fn checked_rem(self, rhs: Self) -> Result<Self, MoneyError> {
                $rem(self.raw, rhs.raw).map(Self::from_raw)
            }
            pub fn checked_ratio(self, rhs: Self) -> Result<Fraction, MoneyError> {
                // Same scale on both sides, so the scale cancels.
                minor::ratio_ints(i128::from(self.raw), i128::from(rhs.raw))
            }
            /// Empty input is zero in `C`.
            pub fn try_sum(iter: impl IntoIterator<Item = Self>) -> Result<Self, MoneyError> {
                let mut acc = Self::from_raw(0);
                for item in iter {
                    acc = acc.checked_add(item)?;
                }
                Ok(acc)
            }
            pub fn is_zero(self) -> bool {
                self.raw == 0
            }
            pub fn is_positive(self) -> bool {
                self.raw > 0
            }
            pub fn is_negative(self) -> bool {
                self.raw < 0
            }
            pub fn signum(self) -> i8 {
                self.raw.signum() as i8
            }
            pub fn abs(self) -> Result<Self, MoneyError> {
                self.raw
                    .checked_abs()
                    .map(Self::from_raw)
                    .ok_or(MoneyError::Overflow)
            }
            pub fn min(self, other: Self) -> Self {
                if self.raw <= other.raw { self } else { other }
            }
            pub fn max(self, other: Self) -> Self {
                if self.raw >= other.raw { self } else { other }
            }
            pub fn clamp(self, min: Self, max: Self) -> Self {
                assert!(min.raw <= max.raw, "clamp min greater than max");
                self.max(min).min(max)
            }
            pub fn checked_mul<S>(self, scalar: S, round: Round) -> Result<Self, MoneyError>
            where
                S: ScalarFor<Fixed<$raw, SCALE>>,
            {
                $apply(self.raw, scalar.factor()?, round, false).map(Self::from_raw)
            }
            pub fn checked_div<S>(self, scalar: S, round: Round) -> Result<Self, MoneyError>
            where
                S: ScalarFor<Fixed<$raw, SCALE>>,
            {
                $apply(self.raw, scalar.factor()?, round, true).map(Self::from_raw)
            }
            /// [`Self::checked_mul`] with [`Round::Unnecessary`].
            pub fn checked_mul_exact<S>(self, scalar: S) -> Result<Self, MoneyError>
            where
                S: ScalarFor<Fixed<$raw, SCALE>>,
            {
                self.checked_mul(scalar, Round::Unnecessary)
            }
            pub fn split_array<const N: usize>(self) -> Result<[Self; N], MoneyError> {
                let mut raw = [0 as $raw; N];
                $split(self.raw, &mut raw)?;
                Ok(raw.map(Self::from_raw))
            }
            pub fn split_into(self, out: &mut [Self]) -> Result<(), MoneyError> {
                $split(self.raw, raw_slice_mut(out))
            }
            pub fn allocate_into(self, weights: &[u32], out: &mut [Self]) -> Result<(), MoneyError> {
                $alloc(self.raw, weights, raw_slice_mut(out))
            }
        }

        impl<C: StaticCurrency, const SCALE: u8> fmt::Display for Money<C, Fixed<$raw, SCALE>> {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(C::INFO.code())?;
                f.write_str(" ")?;
                $write(self.raw, SCALE, f)
            }
        }

        impl<'a, const SCALE: u8> AnyMoney<'a, Fixed<$raw, SCALE>> {
            fn same(&self, other: &AnyMoney<'_, Fixed<$raw, SCALE>>) -> Result<(), MoneyError> {
                if self.currency == other.currency {
                    Ok(())
                } else {
                    Err(MoneyError::CurrencyMismatch)
                }
            }
            pub fn checked_neg(&self) -> Result<Self, MoneyError> {
                $neg(self.raw).map(|raw| Self {
                    currency: self.currency,
                    raw,
                })
            }
            pub fn checked_add(
                &self,
                rhs: &AnyMoney<'_, Fixed<$raw, SCALE>>,
            ) -> Result<Self, MoneyError> {
                self.same(rhs)?;
                $add(self.raw, rhs.raw).map(|raw| Self {
                    currency: self.currency,
                    raw,
                })
            }
            pub fn checked_sub(
                &self,
                rhs: &AnyMoney<'_, Fixed<$raw, SCALE>>,
            ) -> Result<Self, MoneyError> {
                self.same(rhs)?;
                $sub(self.raw, rhs.raw).map(|raw| Self {
                    currency: self.currency,
                    raw,
                })
            }
            pub fn checked_mul<S: ScalarFor<Fixed<$raw, SCALE>>>(
                &self,
                scalar: S,
                round: Round,
            ) -> Result<Self, MoneyError> {
                $apply(self.raw, scalar.factor()?, round, false).map(|raw| Self {
                    currency: self.currency,
                    raw,
                })
            }
            pub fn checked_div<S: ScalarFor<Fixed<$raw, SCALE>>>(
                &self,
                scalar: S,
                round: Round,
            ) -> Result<Self, MoneyError> {
                $apply(self.raw, scalar.factor()?, round, true).map(|raw| Self {
                    currency: self.currency,
                    raw,
                })
            }
            pub fn checked_mul_exact<S: ScalarFor<Fixed<$raw, SCALE>>>(
                &self,
                scalar: S,
            ) -> Result<Self, MoneyError> {
                self.checked_mul(scalar, Round::Unnecessary)
            }
            pub fn checked_ratio(
                &self,
                rhs: &AnyMoney<'_, Fixed<$raw, SCALE>>,
            ) -> Result<Fraction, MoneyError> {
                self.same(rhs)?;
                minor::ratio_ints(i128::from(self.raw), i128::from(rhs.raw))
            }
            pub fn checked_rem(
                &self,
                rhs: &AnyMoney<'_, Fixed<$raw, SCALE>>,
            ) -> Result<Self, MoneyError> {
                self.same(rhs)?;
                $rem(self.raw, rhs.raw).map(|raw| Self {
                    currency: self.currency,
                    raw,
                })
            }
            pub fn split_array<const N: usize>(&self) -> Result<[Self; N], MoneyError> {
                let mut raw = [0 as $raw; N];
                $split(self.raw, &mut raw)?;
                let currency = self.currency;
                Ok(raw.map(|raw| Self { currency, raw }))
            }
            pub fn split_into(&self, out: &mut [Self]) -> Result<(), MoneyError> {
                let currency = self.currency;
                let ptr = out.as_mut_ptr();
                $split_each(self.raw, out.len(), |index, raw| {
                    unsafe { ptr.add(index).write(Self { currency, raw }) };
                    Ok(())
                })
            }
            pub fn allocate_into(
                &self,
                weights: &[u32],
                out: &mut [Self],
            ) -> Result<(), MoneyError> {
                let currency = self.currency;
                let ptr = out.as_mut_ptr();
                $alloc_each(self.raw, weights, out.len(), |index, raw| {
                    unsafe { ptr.add(index).write(Self { currency, raw }) };
                    Ok(())
                })
            }
        }

        impl<const SCALE: u8> fmt::Display for AnyMoney<'_, Fixed<$raw, SCALE>> {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(self.currency.code())?;
                f.write_str(" ")?;
                $write(self.raw, SCALE, f)
            }
        }

        impl_money_ops!({C: CurrencyKind, const SCALE: u8} Money<C, Fixed<$raw, SCALE>>);
        impl_store_cast!([const S: u8] Fixed<$raw, S>);
    };
}

impl_fixed!(
    i64,
    minor::add_i64,
    minor::sub_i64,
    minor::neg_i64,
    minor::rem_i64,
    minor::apply_i64,
    split::split_i64,
    split::split_i64_each,
    split::allocate_i64,
    split::allocate_i64_each,
    write_i64
);
impl_fixed!(
    i128,
    minor::add_i128,
    minor::sub_i128,
    minor::neg_i128,
    minor::rem_i128,
    minor::apply_i128,
    split::split_i128,
    split::split_i128_each,
    split::allocate_i128,
    split::allocate_i128_each,
    write_i128
);

impl<C: CurrencyKind, const SCALE: u8> Money<C, Fixed<i64, SCALE>> {
    pub fn rescale<const TO: u8>(
        self,
        round: Round,
    ) -> Result<Money<C, Fixed<i64, TO>>, MoneyError> {
        let scaled = crate::store::rescale_int(
            i128::from(self.raw),
            u32::from(SCALE),
            u32::from(TO),
            round,
        )?;
        let raw = i64::try_from(scaled).map_err(|_| MoneyError::Overflow)?;
        Ok(Money::from_raw(raw))
    }
}

impl<C: CurrencyKind, const SCALE: u8> Money<C, Fixed<i128, SCALE>> {
    pub fn rescale<const TO: u8>(
        self,
        round: Round,
    ) -> Result<Money<C, Fixed<i128, TO>>, MoneyError> {
        let raw = crate::store::rescale_int(self.raw, u32::from(SCALE), u32::from(TO), round)?;
        Ok(Money::from_raw(raw))
    }
}

impl<C: StaticCurrency, const SCALE: u8> FromStr for Money<C, Fixed<i64, SCALE>> {
    type Err = MoneyError;
    fn from_str(text: &str) -> Result<Self, MoneyError> {
        let raw = format::parse_i128(text, u32::from(SCALE), Round::Unnecessary)?;
        i64::try_from(raw)
            .map(Self::from_fixed)
            .map_err(|_| MoneyError::Overflow)
    }
}
