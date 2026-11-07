//! Integer with an explicit decimal scale, in powers of ten of the major unit.

use core::fmt;
use core::marker::PhantomData;
use core::ops::{Add, Div, Mul, Neg, Sub};
use core::str::FromStr;

use super::minor;
use super::sealed::Sealed;
use super::{Minor, Ratio, Store};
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

impl<C: CurrencyKind, const SCALE: u8> Money<C, Fixed<i64, SCALE>> {
    pub const fn from_fixed(raw: i64) -> Self {
        Self::from_raw(raw)
    }
    pub const fn fixed(self) -> i64 {
        self.raw
    }
    pub const fn checked_add(self, rhs: Self) -> Result<Self, MoneyError> {
        match self.raw.checked_add(rhs.raw) {
            Some(raw) => Ok(Self::from_raw(raw)),
            None => Err(MoneyError::Overflow),
        }
    }
    pub const fn checked_sub(self, rhs: Self) -> Result<Self, MoneyError> {
        match self.raw.checked_sub(rhs.raw) {
            Some(raw) => Ok(Self::from_raw(raw)),
            None => Err(MoneyError::Overflow),
        }
    }
    pub const fn checked_neg(self) -> Result<Self, MoneyError> {
        match self.raw.checked_neg() {
            Some(raw) => Ok(Self::from_raw(raw)),
            None => Err(MoneyError::Overflow),
        }
    }
    pub fn checked_rem(self, rhs: Self) -> Result<Self, MoneyError> {
        minor::rem_i64(self.raw, rhs.raw).map(Self::from_raw)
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
        S: ScalarFor<Fixed<i64, SCALE>>,
    {
        minor::apply_i64(self.raw, scalar.factor()?, round, false).map(Self::from_raw)
    }
    pub fn checked_div<S>(self, scalar: S, round: Round) -> Result<Self, MoneyError>
    where
        S: ScalarFor<Fixed<i64, SCALE>>,
    {
        minor::apply_i64(self.raw, scalar.factor()?, round, true).map(Self::from_raw)
    }
    /// [`Self::checked_mul`] with [`Round::Unnecessary`].
    pub fn checked_mul_exact<S>(self, scalar: S) -> Result<Self, MoneyError>
    where
        S: ScalarFor<Fixed<i64, SCALE>>,
    {
        self.checked_mul(scalar, Round::Unnecessary)
    }
    pub fn split_array<const N: usize>(self) -> Result<[Self; N], MoneyError> {
        let mut raw = [0; N];
        split::split_i64(self.raw, &mut raw)?;
        Ok(raw.map(Self::from_raw))
    }
    pub fn split_into(self, out: &mut [Self]) -> Result<(), MoneyError> {
        split::split_i64(self.raw, raw_slice_mut(out))
    }
    pub fn allocate_into(self, weights: &[u32], out: &mut [Self]) -> Result<(), MoneyError> {
        split::allocate_i64(self.raw, weights, raw_slice_mut(out))
    }
}

impl<C: StaticCurrency, const SCALE: u8> fmt::Display for Money<C, Fixed<i64, SCALE>> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(C::INFO.code())?;
        f.write_str(" ")?;
        write_scaled(i128::from(self.raw), u32::from(SCALE), f)
    }
}

impl<'a, const SCALE: u8> AnyMoney<'a, Fixed<i64, SCALE>> {
    fn same(&self, other: &AnyMoney<'_, Fixed<i64, SCALE>>) -> Result<(), MoneyError> {
        if self.currency == other.currency {
            Ok(())
        } else {
            Err(MoneyError::CurrencyMismatch)
        }
    }
    pub fn checked_neg(&self) -> Result<Self, MoneyError> {
        self.raw
            .checked_neg()
            .map(|raw| Self {
                currency: self.currency,
                raw,
            })
            .ok_or(MoneyError::Overflow)
    }
    pub fn checked_add(&self, rhs: &AnyMoney<'_, Fixed<i64, SCALE>>) -> Result<Self, MoneyError> {
        self.same(rhs)?;
        self.raw
            .checked_add(rhs.raw)
            .map(|raw| Self {
                currency: self.currency,
                raw,
            })
            .ok_or(MoneyError::Overflow)
    }
    pub fn checked_sub(&self, rhs: &AnyMoney<'_, Fixed<i64, SCALE>>) -> Result<Self, MoneyError> {
        self.same(rhs)?;
        self.raw
            .checked_sub(rhs.raw)
            .map(|raw| Self {
                currency: self.currency,
                raw,
            })
            .ok_or(MoneyError::Overflow)
    }
    pub fn checked_mul<S: ScalarFor<Fixed<i64, SCALE>>>(
        &self,
        scalar: S,
        round: Round,
    ) -> Result<Self, MoneyError> {
        minor::apply_i64(self.raw, scalar.factor()?, round, false).map(|raw| Self {
            currency: self.currency,
            raw,
        })
    }
    pub fn checked_div<S: ScalarFor<Fixed<i64, SCALE>>>(
        &self,
        scalar: S,
        round: Round,
    ) -> Result<Self, MoneyError> {
        minor::apply_i64(self.raw, scalar.factor()?, round, true).map(|raw| Self {
            currency: self.currency,
            raw,
        })
    }
    pub fn checked_mul_exact<S: ScalarFor<Fixed<i64, SCALE>>>(
        &self,
        scalar: S,
    ) -> Result<Self, MoneyError> {
        self.checked_mul(scalar, Round::Unnecessary)
    }
    pub fn checked_ratio(
        &self,
        rhs: &AnyMoney<'_, Fixed<i64, SCALE>>,
    ) -> Result<Fraction, MoneyError> {
        self.same(rhs)?;
        minor::ratio_ints(i128::from(self.raw), i128::from(rhs.raw))
    }
    pub fn checked_rem(&self, rhs: &AnyMoney<'_, Fixed<i64, SCALE>>) -> Result<Self, MoneyError> {
        self.same(rhs)?;
        minor::rem_i64(self.raw, rhs.raw).map(|raw| Self {
            currency: self.currency,
            raw,
        })
    }
    pub fn split_array<const N: usize>(&self) -> Result<[Self; N], MoneyError> {
        let mut raw = [0; N];
        split::split_i64(self.raw, &mut raw)?;
        let currency = self.currency;
        Ok(raw.map(|raw| Self { currency, raw }))
    }
    pub fn split_into(&self, out: &mut [Self]) -> Result<(), MoneyError> {
        let currency = self.currency;
        let ptr = out.as_mut_ptr();
        split::split_i64_each(self.raw, out.len(), |index, raw| {
            unsafe { ptr.add(index).write(Self { currency, raw }) };
            Ok(())
        })
    }
    pub fn allocate_into(&self, weights: &[u32], out: &mut [Self]) -> Result<(), MoneyError> {
        let currency = self.currency;
        let ptr = out.as_mut_ptr();
        split::allocate_i64_each(self.raw, weights, out.len(), |index, raw| {
            unsafe { ptr.add(index).write(Self { currency, raw }) };
            Ok(())
        })
    }

    /// Every item must match `currency`. An empty iterator is zero in that currency.
    pub fn checked_sum<'b>(
        currency: crate::currency::Currency<'a>,
        iter: impl IntoIterator<Item = AnyMoney<'b, Fixed<i64, SCALE>>>,
    ) -> Result<Self, MoneyError> {
        let mut acc = 0i64;
        for item in iter {
            if item.currency != currency {
                return Err(MoneyError::CurrencyMismatch);
            }
            acc = acc.checked_add(item.raw).ok_or(MoneyError::Overflow)?;
        }
        Ok(Self { currency, raw: acc })
    }
}

impl<const SCALE: u8> fmt::Display for AnyMoney<'_, Fixed<i64, SCALE>> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.currency.code())?;
        f.write_str(" ")?;
        write_scaled(i128::from(self.raw), u32::from(SCALE), f)
    }
}

impl<C: CurrencyKind, const SCALE: u8> Add for Money<C, Fixed<i64, SCALE>> {
    type Output = Self;
    fn add(self, rhs: Self) -> Self {
        self.checked_add(rhs).expect("money addition overflowed")
    }
}

impl<C: CurrencyKind, const SCALE: u8> Sub for Money<C, Fixed<i64, SCALE>> {
    type Output = Self;
    fn sub(self, rhs: Self) -> Self {
        self.checked_sub(rhs).expect("money subtraction overflowed")
    }
}

impl<C: CurrencyKind, const SCALE: u8> Neg for Money<C, Fixed<i64, SCALE>> {
    type Output = Self;
    fn neg(self) -> Self {
        self.checked_neg().expect("money negation overflowed")
    }
}

impl<C: CurrencyKind, const SCALE: u8> Div for Money<C, Fixed<i64, SCALE>> {
    type Output = Fraction;
    fn div(self, rhs: Self) -> Fraction {
        self.checked_ratio(rhs).expect("money division failed")
    }
}

impl<C: CurrencyKind, const SCALE: u8> Mul<i8> for Money<C, Fixed<i64, SCALE>> {
    type Output = Self;
    fn mul(self, rhs: i8) -> Self {
        self.checked_mul_exact(rhs)
            .expect("money multiplication overflowed")
    }
}

impl<C: CurrencyKind, const SCALE: u8> Mul<Money<C, Fixed<i64, SCALE>>> for i8 {
    type Output = Money<C, Fixed<i64, SCALE>>;
    fn mul(self, rhs: Money<C, Fixed<i64, SCALE>>) -> Money<C, Fixed<i64, SCALE>> {
        rhs.checked_mul_exact(self)
            .expect("money multiplication overflowed")
    }
}

impl<C: CurrencyKind, const SCALE: u8> Mul<i16> for Money<C, Fixed<i64, SCALE>> {
    type Output = Self;
    fn mul(self, rhs: i16) -> Self {
        self.checked_mul_exact(rhs)
            .expect("money multiplication overflowed")
    }
}

impl<C: CurrencyKind, const SCALE: u8> Mul<Money<C, Fixed<i64, SCALE>>> for i16 {
    type Output = Money<C, Fixed<i64, SCALE>>;
    fn mul(self, rhs: Money<C, Fixed<i64, SCALE>>) -> Money<C, Fixed<i64, SCALE>> {
        rhs.checked_mul_exact(self)
            .expect("money multiplication overflowed")
    }
}

impl<C: CurrencyKind, const SCALE: u8> Mul<i32> for Money<C, Fixed<i64, SCALE>> {
    type Output = Self;
    fn mul(self, rhs: i32) -> Self {
        self.checked_mul_exact(rhs)
            .expect("money multiplication overflowed")
    }
}

impl<C: CurrencyKind, const SCALE: u8> Mul<Money<C, Fixed<i64, SCALE>>> for i32 {
    type Output = Money<C, Fixed<i64, SCALE>>;
    fn mul(self, rhs: Money<C, Fixed<i64, SCALE>>) -> Money<C, Fixed<i64, SCALE>> {
        rhs.checked_mul_exact(self)
            .expect("money multiplication overflowed")
    }
}

impl<C: CurrencyKind, const SCALE: u8> Mul<i64> for Money<C, Fixed<i64, SCALE>> {
    type Output = Self;
    fn mul(self, rhs: i64) -> Self {
        self.checked_mul_exact(rhs)
            .expect("money multiplication overflowed")
    }
}

impl<C: CurrencyKind, const SCALE: u8> Mul<Money<C, Fixed<i64, SCALE>>> for i64 {
    type Output = Money<C, Fixed<i64, SCALE>>;
    fn mul(self, rhs: Money<C, Fixed<i64, SCALE>>) -> Money<C, Fixed<i64, SCALE>> {
        rhs.checked_mul_exact(self)
            .expect("money multiplication overflowed")
    }
}

impl<C: CurrencyKind, const SCALE: u8> Mul<i128> for Money<C, Fixed<i64, SCALE>> {
    type Output = Self;
    fn mul(self, rhs: i128) -> Self {
        self.checked_mul_exact(rhs)
            .expect("money multiplication overflowed")
    }
}

impl<C: CurrencyKind, const SCALE: u8> Mul<Money<C, Fixed<i64, SCALE>>> for i128 {
    type Output = Money<C, Fixed<i64, SCALE>>;
    fn mul(self, rhs: Money<C, Fixed<i64, SCALE>>) -> Money<C, Fixed<i64, SCALE>> {
        rhs.checked_mul_exact(self)
            .expect("money multiplication overflowed")
    }
}

impl<C: CurrencyKind, const SCALE: u8> Mul<isize> for Money<C, Fixed<i64, SCALE>> {
    type Output = Self;
    fn mul(self, rhs: isize) -> Self {
        self.checked_mul_exact(rhs)
            .expect("money multiplication overflowed")
    }
}

impl<C: CurrencyKind, const SCALE: u8> Mul<Money<C, Fixed<i64, SCALE>>> for isize {
    type Output = Money<C, Fixed<i64, SCALE>>;
    fn mul(self, rhs: Money<C, Fixed<i64, SCALE>>) -> Money<C, Fixed<i64, SCALE>> {
        rhs.checked_mul_exact(self)
            .expect("money multiplication overflowed")
    }
}

impl<C: CurrencyKind, const SCALE: u8> Mul<u8> for Money<C, Fixed<i64, SCALE>> {
    type Output = Self;
    fn mul(self, rhs: u8) -> Self {
        self.checked_mul_exact(rhs)
            .expect("money multiplication overflowed")
    }
}

impl<C: CurrencyKind, const SCALE: u8> Mul<Money<C, Fixed<i64, SCALE>>> for u8 {
    type Output = Money<C, Fixed<i64, SCALE>>;
    fn mul(self, rhs: Money<C, Fixed<i64, SCALE>>) -> Money<C, Fixed<i64, SCALE>> {
        rhs.checked_mul_exact(self)
            .expect("money multiplication overflowed")
    }
}

impl<C: CurrencyKind, const SCALE: u8> Mul<u16> for Money<C, Fixed<i64, SCALE>> {
    type Output = Self;
    fn mul(self, rhs: u16) -> Self {
        self.checked_mul_exact(rhs)
            .expect("money multiplication overflowed")
    }
}

impl<C: CurrencyKind, const SCALE: u8> Mul<Money<C, Fixed<i64, SCALE>>> for u16 {
    type Output = Money<C, Fixed<i64, SCALE>>;
    fn mul(self, rhs: Money<C, Fixed<i64, SCALE>>) -> Money<C, Fixed<i64, SCALE>> {
        rhs.checked_mul_exact(self)
            .expect("money multiplication overflowed")
    }
}

impl<C: CurrencyKind, const SCALE: u8> Mul<u32> for Money<C, Fixed<i64, SCALE>> {
    type Output = Self;
    fn mul(self, rhs: u32) -> Self {
        self.checked_mul_exact(rhs)
            .expect("money multiplication overflowed")
    }
}

impl<C: CurrencyKind, const SCALE: u8> Mul<Money<C, Fixed<i64, SCALE>>> for u32 {
    type Output = Money<C, Fixed<i64, SCALE>>;
    fn mul(self, rhs: Money<C, Fixed<i64, SCALE>>) -> Money<C, Fixed<i64, SCALE>> {
        rhs.checked_mul_exact(self)
            .expect("money multiplication overflowed")
    }
}

impl<C: CurrencyKind, const SCALE: u8> Mul<u64> for Money<C, Fixed<i64, SCALE>> {
    type Output = Self;
    fn mul(self, rhs: u64) -> Self {
        self.checked_mul_exact(rhs)
            .expect("money multiplication overflowed")
    }
}

impl<C: CurrencyKind, const SCALE: u8> Mul<Money<C, Fixed<i64, SCALE>>> for u64 {
    type Output = Money<C, Fixed<i64, SCALE>>;
    fn mul(self, rhs: Money<C, Fixed<i64, SCALE>>) -> Money<C, Fixed<i64, SCALE>> {
        rhs.checked_mul_exact(self)
            .expect("money multiplication overflowed")
    }
}

impl<C: CurrencyKind, const SCALE: u8> Mul<u128> for Money<C, Fixed<i64, SCALE>> {
    type Output = Self;
    fn mul(self, rhs: u128) -> Self {
        self.checked_mul_exact(rhs)
            .expect("money multiplication overflowed")
    }
}

impl<C: CurrencyKind, const SCALE: u8> Mul<Money<C, Fixed<i64, SCALE>>> for u128 {
    type Output = Money<C, Fixed<i64, SCALE>>;
    fn mul(self, rhs: Money<C, Fixed<i64, SCALE>>) -> Money<C, Fixed<i64, SCALE>> {
        rhs.checked_mul_exact(self)
            .expect("money multiplication overflowed")
    }
}

impl<C: CurrencyKind, const SCALE: u8> Mul<usize> for Money<C, Fixed<i64, SCALE>> {
    type Output = Self;
    fn mul(self, rhs: usize) -> Self {
        self.checked_mul_exact(rhs)
            .expect("money multiplication overflowed")
    }
}

impl<C: CurrencyKind, const SCALE: u8> Mul<Money<C, Fixed<i64, SCALE>>> for usize {
    type Output = Money<C, Fixed<i64, SCALE>>;
    fn mul(self, rhs: Money<C, Fixed<i64, SCALE>>) -> Money<C, Fixed<i64, SCALE>> {
        rhs.checked_mul_exact(self)
            .expect("money multiplication overflowed")
    }
}

impl<C: StaticCurrency, const SRC: u8> Money<C, Fixed<i64, SRC>> {
    pub fn to_minor_i64(self, round: Round) -> Result<Money<C, Minor<i64>>, MoneyError> {
        let wide = crate::cast::int_to_int(
            i128::from(self.raw),
            u32::from(SRC),
            u32::from(C::INFO.scale()),
            round,
            true,
        )?;
        Ok(Money::from_raw(
            i64::try_from(wide).map_err(|_| MoneyError::Overflow)?,
        ))
    }

    pub fn to_minor_i128(self, round: Round) -> Result<Money<C, Minor<i128>>, MoneyError> {
        let raw = crate::cast::int_to_int(
            i128::from(self.raw),
            u32::from(SRC),
            u32::from(C::INFO.scale()),
            round,
            false,
        )?;
        Ok(Money::from_raw(raw))
    }

    pub fn to_fixed_i64<const SCALE: u8>(
        self,
        round: Round,
    ) -> Result<Money<C, Fixed<i64, SCALE>>, MoneyError> {
        let wide = crate::cast::int_to_int(
            i128::from(self.raw),
            u32::from(SRC),
            u32::from(SCALE),
            round,
            true,
        )?;
        Ok(Money::from_raw(
            i64::try_from(wide).map_err(|_| MoneyError::Overflow)?,
        ))
    }

    pub fn to_fixed_i128<const SCALE: u8>(
        self,
        round: Round,
    ) -> Result<Money<C, Fixed<i128, SCALE>>, MoneyError> {
        let raw = crate::cast::int_to_int(
            i128::from(self.raw),
            u32::from(SRC),
            u32::from(SCALE),
            round,
            false,
        )?;
        Ok(Money::from_raw(raw))
    }

    pub fn to_ratio(self) -> Result<Money<C, Ratio<i128>>, MoneyError> {
        let parts = crate::cast::int_to_ratio(i128::from(self.raw), u32::from(SRC))?;
        Ok(Money::from_raw(parts))
    }

    #[cfg(feature = "decimal")]
    pub fn to_dec(self, _round: Round) -> Result<Money<C, crate::store::Dec>, MoneyError> {
        let raw =
            rust_decimal::Decimal::try_from_i128_with_scale(i128::from(self.raw), u32::from(SRC))
                .map_err(|_| MoneyError::Overflow)?;
        Ok(Money::from_raw(raw))
    }

    pub fn checked_eq_value(self, other: Money<C, Ratio<i128>>) -> Result<bool, MoneyError> {
        let left = self.to_ratio()?;
        Ok(super::ratio::same_value(left.parts(), other.parts()))
    }
}

impl<'a, const SRC: u8> AnyMoney<'a, Fixed<i64, SRC>> {
    pub fn to_minor_i64(&self, round: Round) -> Result<AnyMoney<'a, Minor<i64>>, MoneyError> {
        let wide = crate::cast::int_to_int(
            i128::from(self.raw),
            u32::from(SRC),
            u32::from(self.currency.scale()),
            round,
            true,
        )?;
        Ok(AnyMoney::new(
            self.currency,
            i64::try_from(wide).map_err(|_| MoneyError::Overflow)?,
        ))
    }

    pub fn to_minor_i128(&self, round: Round) -> Result<AnyMoney<'a, Minor<i128>>, MoneyError> {
        let raw = crate::cast::int_to_int(
            i128::from(self.raw),
            u32::from(SRC),
            u32::from(self.currency.scale()),
            round,
            false,
        )?;
        Ok(AnyMoney::new(self.currency, raw))
    }

    pub fn to_fixed_i64<const SCALE: u8>(
        &self,
        round: Round,
    ) -> Result<AnyMoney<'a, Fixed<i64, SCALE>>, MoneyError> {
        let wide = crate::cast::int_to_int(
            i128::from(self.raw),
            u32::from(SRC),
            u32::from(SCALE),
            round,
            true,
        )?;
        Ok(AnyMoney::new(
            self.currency,
            i64::try_from(wide).map_err(|_| MoneyError::Overflow)?,
        ))
    }

    pub fn to_fixed_i128<const SCALE: u8>(
        &self,
        round: Round,
    ) -> Result<AnyMoney<'a, Fixed<i128, SCALE>>, MoneyError> {
        let raw = crate::cast::int_to_int(
            i128::from(self.raw),
            u32::from(SRC),
            u32::from(SCALE),
            round,
            false,
        )?;
        Ok(AnyMoney::new(self.currency, raw))
    }

    pub fn to_ratio(&self) -> Result<AnyMoney<'a, Ratio<i128>>, MoneyError> {
        let parts = crate::cast::int_to_ratio(i128::from(self.raw), u32::from(SRC))?;
        Ok(AnyMoney::new(self.currency, parts))
    }

    #[cfg(feature = "decimal")]
    pub fn to_dec(&self, _round: Round) -> Result<AnyMoney<'a, crate::store::Dec>, MoneyError> {
        let raw =
            rust_decimal::Decimal::try_from_i128_with_scale(i128::from(self.raw), u32::from(SRC))
                .map_err(|_| MoneyError::Overflow)?;
        Ok(AnyMoney::new(self.currency, raw))
    }
}

impl<C: CurrencyKind, const SCALE: u8> Money<C, Fixed<i128, SCALE>> {
    pub const fn from_fixed(raw: i128) -> Self {
        Self::from_raw(raw)
    }
    pub const fn fixed(self) -> i128 {
        self.raw
    }
    pub const fn checked_add(self, rhs: Self) -> Result<Self, MoneyError> {
        match self.raw.checked_add(rhs.raw) {
            Some(raw) => Ok(Self::from_raw(raw)),
            None => Err(MoneyError::Overflow),
        }
    }
    pub const fn checked_sub(self, rhs: Self) -> Result<Self, MoneyError> {
        match self.raw.checked_sub(rhs.raw) {
            Some(raw) => Ok(Self::from_raw(raw)),
            None => Err(MoneyError::Overflow),
        }
    }
    pub const fn checked_neg(self) -> Result<Self, MoneyError> {
        match self.raw.checked_neg() {
            Some(raw) => Ok(Self::from_raw(raw)),
            None => Err(MoneyError::Overflow),
        }
    }
    pub fn checked_rem(self, rhs: Self) -> Result<Self, MoneyError> {
        minor::rem_i128(self.raw, rhs.raw).map(Self::from_raw)
    }
    pub fn checked_ratio(self, rhs: Self) -> Result<Fraction, MoneyError> {
        // Same scale on both sides, so the scale cancels.
        minor::ratio_ints(self.raw, rhs.raw)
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
        S: ScalarFor<Fixed<i128, SCALE>>,
    {
        minor::apply_i128(self.raw, scalar.factor()?, round, false).map(Self::from_raw)
    }
    pub fn checked_div<S>(self, scalar: S, round: Round) -> Result<Self, MoneyError>
    where
        S: ScalarFor<Fixed<i128, SCALE>>,
    {
        minor::apply_i128(self.raw, scalar.factor()?, round, true).map(Self::from_raw)
    }
    /// [`Self::checked_mul`] with [`Round::Unnecessary`].
    pub fn checked_mul_exact<S>(self, scalar: S) -> Result<Self, MoneyError>
    where
        S: ScalarFor<Fixed<i128, SCALE>>,
    {
        self.checked_mul(scalar, Round::Unnecessary)
    }
    pub fn split_array<const N: usize>(self) -> Result<[Self; N], MoneyError> {
        let mut raw = [0; N];
        split::split_i128(self.raw, &mut raw)?;
        Ok(raw.map(Self::from_raw))
    }
    pub fn split_into(self, out: &mut [Self]) -> Result<(), MoneyError> {
        split::split_i128(self.raw, raw_slice_mut(out))
    }
    pub fn allocate_into(self, weights: &[u32], out: &mut [Self]) -> Result<(), MoneyError> {
        split::allocate_i128(self.raw, weights, raw_slice_mut(out))
    }
}

impl<C: StaticCurrency, const SCALE: u8> fmt::Display for Money<C, Fixed<i128, SCALE>> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(C::INFO.code())?;
        f.write_str(" ")?;
        write_scaled(self.raw, u32::from(SCALE), f)
    }
}

impl<'a, const SCALE: u8> AnyMoney<'a, Fixed<i128, SCALE>> {
    fn same(&self, other: &AnyMoney<'_, Fixed<i128, SCALE>>) -> Result<(), MoneyError> {
        if self.currency == other.currency {
            Ok(())
        } else {
            Err(MoneyError::CurrencyMismatch)
        }
    }
    pub fn checked_neg(&self) -> Result<Self, MoneyError> {
        self.raw
            .checked_neg()
            .map(|raw| Self {
                currency: self.currency,
                raw,
            })
            .ok_or(MoneyError::Overflow)
    }
    pub fn checked_add(&self, rhs: &AnyMoney<'_, Fixed<i128, SCALE>>) -> Result<Self, MoneyError> {
        self.same(rhs)?;
        self.raw
            .checked_add(rhs.raw)
            .map(|raw| Self {
                currency: self.currency,
                raw,
            })
            .ok_or(MoneyError::Overflow)
    }
    pub fn checked_sub(&self, rhs: &AnyMoney<'_, Fixed<i128, SCALE>>) -> Result<Self, MoneyError> {
        self.same(rhs)?;
        self.raw
            .checked_sub(rhs.raw)
            .map(|raw| Self {
                currency: self.currency,
                raw,
            })
            .ok_or(MoneyError::Overflow)
    }
    pub fn checked_mul<S: ScalarFor<Fixed<i128, SCALE>>>(
        &self,
        scalar: S,
        round: Round,
    ) -> Result<Self, MoneyError> {
        minor::apply_i128(self.raw, scalar.factor()?, round, false).map(|raw| Self {
            currency: self.currency,
            raw,
        })
    }
    pub fn checked_div<S: ScalarFor<Fixed<i128, SCALE>>>(
        &self,
        scalar: S,
        round: Round,
    ) -> Result<Self, MoneyError> {
        minor::apply_i128(self.raw, scalar.factor()?, round, true).map(|raw| Self {
            currency: self.currency,
            raw,
        })
    }
    pub fn checked_mul_exact<S: ScalarFor<Fixed<i128, SCALE>>>(
        &self,
        scalar: S,
    ) -> Result<Self, MoneyError> {
        self.checked_mul(scalar, Round::Unnecessary)
    }
    pub fn checked_ratio(
        &self,
        rhs: &AnyMoney<'_, Fixed<i128, SCALE>>,
    ) -> Result<Fraction, MoneyError> {
        self.same(rhs)?;
        minor::ratio_ints(self.raw, rhs.raw)
    }
    pub fn checked_rem(&self, rhs: &AnyMoney<'_, Fixed<i128, SCALE>>) -> Result<Self, MoneyError> {
        self.same(rhs)?;
        minor::rem_i128(self.raw, rhs.raw).map(|raw| Self {
            currency: self.currency,
            raw,
        })
    }
    pub fn split_array<const N: usize>(&self) -> Result<[Self; N], MoneyError> {
        let mut raw = [0; N];
        split::split_i128(self.raw, &mut raw)?;
        let currency = self.currency;
        Ok(raw.map(|raw| Self { currency, raw }))
    }
    pub fn split_into(&self, out: &mut [Self]) -> Result<(), MoneyError> {
        let currency = self.currency;
        let ptr = out.as_mut_ptr();
        split::split_i128_each(self.raw, out.len(), |index, raw| {
            unsafe { ptr.add(index).write(Self { currency, raw }) };
            Ok(())
        })
    }
    pub fn allocate_into(&self, weights: &[u32], out: &mut [Self]) -> Result<(), MoneyError> {
        let currency = self.currency;
        let ptr = out.as_mut_ptr();
        split::allocate_i128_each(self.raw, weights, out.len(), |index, raw| {
            unsafe { ptr.add(index).write(Self { currency, raw }) };
            Ok(())
        })
    }

    /// Every item must match `currency`. An empty iterator is zero in that currency.
    pub fn checked_sum<'b>(
        currency: crate::currency::Currency<'a>,
        iter: impl IntoIterator<Item = AnyMoney<'b, Fixed<i128, SCALE>>>,
    ) -> Result<Self, MoneyError> {
        let mut acc = 0i128;
        for item in iter {
            if item.currency != currency {
                return Err(MoneyError::CurrencyMismatch);
            }
            acc = acc.checked_add(item.raw).ok_or(MoneyError::Overflow)?;
        }
        Ok(Self { currency, raw: acc })
    }
}

impl<const SCALE: u8> fmt::Display for AnyMoney<'_, Fixed<i128, SCALE>> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.currency.code())?;
        f.write_str(" ")?;
        write_scaled(self.raw, u32::from(SCALE), f)
    }
}

impl<C: CurrencyKind, const SCALE: u8> Add for Money<C, Fixed<i128, SCALE>> {
    type Output = Self;
    fn add(self, rhs: Self) -> Self {
        self.checked_add(rhs).expect("money addition overflowed")
    }
}

impl<C: CurrencyKind, const SCALE: u8> Sub for Money<C, Fixed<i128, SCALE>> {
    type Output = Self;
    fn sub(self, rhs: Self) -> Self {
        self.checked_sub(rhs).expect("money subtraction overflowed")
    }
}

impl<C: CurrencyKind, const SCALE: u8> Neg for Money<C, Fixed<i128, SCALE>> {
    type Output = Self;
    fn neg(self) -> Self {
        self.checked_neg().expect("money negation overflowed")
    }
}

impl<C: CurrencyKind, const SCALE: u8> Div for Money<C, Fixed<i128, SCALE>> {
    type Output = Fraction;
    fn div(self, rhs: Self) -> Fraction {
        self.checked_ratio(rhs).expect("money division failed")
    }
}

impl<C: CurrencyKind, const SCALE: u8> Mul<i8> for Money<C, Fixed<i128, SCALE>> {
    type Output = Self;
    fn mul(self, rhs: i8) -> Self {
        self.checked_mul_exact(rhs)
            .expect("money multiplication overflowed")
    }
}

impl<C: CurrencyKind, const SCALE: u8> Mul<Money<C, Fixed<i128, SCALE>>> for i8 {
    type Output = Money<C, Fixed<i128, SCALE>>;
    fn mul(self, rhs: Money<C, Fixed<i128, SCALE>>) -> Money<C, Fixed<i128, SCALE>> {
        rhs.checked_mul_exact(self)
            .expect("money multiplication overflowed")
    }
}

impl<C: CurrencyKind, const SCALE: u8> Mul<i16> for Money<C, Fixed<i128, SCALE>> {
    type Output = Self;
    fn mul(self, rhs: i16) -> Self {
        self.checked_mul_exact(rhs)
            .expect("money multiplication overflowed")
    }
}

impl<C: CurrencyKind, const SCALE: u8> Mul<Money<C, Fixed<i128, SCALE>>> for i16 {
    type Output = Money<C, Fixed<i128, SCALE>>;
    fn mul(self, rhs: Money<C, Fixed<i128, SCALE>>) -> Money<C, Fixed<i128, SCALE>> {
        rhs.checked_mul_exact(self)
            .expect("money multiplication overflowed")
    }
}

impl<C: CurrencyKind, const SCALE: u8> Mul<i32> for Money<C, Fixed<i128, SCALE>> {
    type Output = Self;
    fn mul(self, rhs: i32) -> Self {
        self.checked_mul_exact(rhs)
            .expect("money multiplication overflowed")
    }
}

impl<C: CurrencyKind, const SCALE: u8> Mul<Money<C, Fixed<i128, SCALE>>> for i32 {
    type Output = Money<C, Fixed<i128, SCALE>>;
    fn mul(self, rhs: Money<C, Fixed<i128, SCALE>>) -> Money<C, Fixed<i128, SCALE>> {
        rhs.checked_mul_exact(self)
            .expect("money multiplication overflowed")
    }
}

impl<C: CurrencyKind, const SCALE: u8> Mul<i64> for Money<C, Fixed<i128, SCALE>> {
    type Output = Self;
    fn mul(self, rhs: i64) -> Self {
        self.checked_mul_exact(rhs)
            .expect("money multiplication overflowed")
    }
}

impl<C: CurrencyKind, const SCALE: u8> Mul<Money<C, Fixed<i128, SCALE>>> for i64 {
    type Output = Money<C, Fixed<i128, SCALE>>;
    fn mul(self, rhs: Money<C, Fixed<i128, SCALE>>) -> Money<C, Fixed<i128, SCALE>> {
        rhs.checked_mul_exact(self)
            .expect("money multiplication overflowed")
    }
}

impl<C: CurrencyKind, const SCALE: u8> Mul<i128> for Money<C, Fixed<i128, SCALE>> {
    type Output = Self;
    fn mul(self, rhs: i128) -> Self {
        self.checked_mul_exact(rhs)
            .expect("money multiplication overflowed")
    }
}

impl<C: CurrencyKind, const SCALE: u8> Mul<Money<C, Fixed<i128, SCALE>>> for i128 {
    type Output = Money<C, Fixed<i128, SCALE>>;
    fn mul(self, rhs: Money<C, Fixed<i128, SCALE>>) -> Money<C, Fixed<i128, SCALE>> {
        rhs.checked_mul_exact(self)
            .expect("money multiplication overflowed")
    }
}

impl<C: CurrencyKind, const SCALE: u8> Mul<isize> for Money<C, Fixed<i128, SCALE>> {
    type Output = Self;
    fn mul(self, rhs: isize) -> Self {
        self.checked_mul_exact(rhs)
            .expect("money multiplication overflowed")
    }
}

impl<C: CurrencyKind, const SCALE: u8> Mul<Money<C, Fixed<i128, SCALE>>> for isize {
    type Output = Money<C, Fixed<i128, SCALE>>;
    fn mul(self, rhs: Money<C, Fixed<i128, SCALE>>) -> Money<C, Fixed<i128, SCALE>> {
        rhs.checked_mul_exact(self)
            .expect("money multiplication overflowed")
    }
}

impl<C: CurrencyKind, const SCALE: u8> Mul<u8> for Money<C, Fixed<i128, SCALE>> {
    type Output = Self;
    fn mul(self, rhs: u8) -> Self {
        self.checked_mul_exact(rhs)
            .expect("money multiplication overflowed")
    }
}

impl<C: CurrencyKind, const SCALE: u8> Mul<Money<C, Fixed<i128, SCALE>>> for u8 {
    type Output = Money<C, Fixed<i128, SCALE>>;
    fn mul(self, rhs: Money<C, Fixed<i128, SCALE>>) -> Money<C, Fixed<i128, SCALE>> {
        rhs.checked_mul_exact(self)
            .expect("money multiplication overflowed")
    }
}

impl<C: CurrencyKind, const SCALE: u8> Mul<u16> for Money<C, Fixed<i128, SCALE>> {
    type Output = Self;
    fn mul(self, rhs: u16) -> Self {
        self.checked_mul_exact(rhs)
            .expect("money multiplication overflowed")
    }
}

impl<C: CurrencyKind, const SCALE: u8> Mul<Money<C, Fixed<i128, SCALE>>> for u16 {
    type Output = Money<C, Fixed<i128, SCALE>>;
    fn mul(self, rhs: Money<C, Fixed<i128, SCALE>>) -> Money<C, Fixed<i128, SCALE>> {
        rhs.checked_mul_exact(self)
            .expect("money multiplication overflowed")
    }
}

impl<C: CurrencyKind, const SCALE: u8> Mul<u32> for Money<C, Fixed<i128, SCALE>> {
    type Output = Self;
    fn mul(self, rhs: u32) -> Self {
        self.checked_mul_exact(rhs)
            .expect("money multiplication overflowed")
    }
}

impl<C: CurrencyKind, const SCALE: u8> Mul<Money<C, Fixed<i128, SCALE>>> for u32 {
    type Output = Money<C, Fixed<i128, SCALE>>;
    fn mul(self, rhs: Money<C, Fixed<i128, SCALE>>) -> Money<C, Fixed<i128, SCALE>> {
        rhs.checked_mul_exact(self)
            .expect("money multiplication overflowed")
    }
}

impl<C: CurrencyKind, const SCALE: u8> Mul<u64> for Money<C, Fixed<i128, SCALE>> {
    type Output = Self;
    fn mul(self, rhs: u64) -> Self {
        self.checked_mul_exact(rhs)
            .expect("money multiplication overflowed")
    }
}

impl<C: CurrencyKind, const SCALE: u8> Mul<Money<C, Fixed<i128, SCALE>>> for u64 {
    type Output = Money<C, Fixed<i128, SCALE>>;
    fn mul(self, rhs: Money<C, Fixed<i128, SCALE>>) -> Money<C, Fixed<i128, SCALE>> {
        rhs.checked_mul_exact(self)
            .expect("money multiplication overflowed")
    }
}

impl<C: CurrencyKind, const SCALE: u8> Mul<u128> for Money<C, Fixed<i128, SCALE>> {
    type Output = Self;
    fn mul(self, rhs: u128) -> Self {
        self.checked_mul_exact(rhs)
            .expect("money multiplication overflowed")
    }
}

impl<C: CurrencyKind, const SCALE: u8> Mul<Money<C, Fixed<i128, SCALE>>> for u128 {
    type Output = Money<C, Fixed<i128, SCALE>>;
    fn mul(self, rhs: Money<C, Fixed<i128, SCALE>>) -> Money<C, Fixed<i128, SCALE>> {
        rhs.checked_mul_exact(self)
            .expect("money multiplication overflowed")
    }
}

impl<C: CurrencyKind, const SCALE: u8> Mul<usize> for Money<C, Fixed<i128, SCALE>> {
    type Output = Self;
    fn mul(self, rhs: usize) -> Self {
        self.checked_mul_exact(rhs)
            .expect("money multiplication overflowed")
    }
}

impl<C: CurrencyKind, const SCALE: u8> Mul<Money<C, Fixed<i128, SCALE>>> for usize {
    type Output = Money<C, Fixed<i128, SCALE>>;
    fn mul(self, rhs: Money<C, Fixed<i128, SCALE>>) -> Money<C, Fixed<i128, SCALE>> {
        rhs.checked_mul_exact(self)
            .expect("money multiplication overflowed")
    }
}

impl<C: StaticCurrency, const SRC: u8> Money<C, Fixed<i128, SRC>> {
    pub fn to_minor_i64(self, round: Round) -> Result<Money<C, Minor<i64>>, MoneyError> {
        let wide = crate::cast::int_to_int(
            self.raw,
            u32::from(SRC),
            u32::from(C::INFO.scale()),
            round,
            true,
        )?;
        Ok(Money::from_raw(
            i64::try_from(wide).map_err(|_| MoneyError::Overflow)?,
        ))
    }

    pub fn to_minor_i128(self, round: Round) -> Result<Money<C, Minor<i128>>, MoneyError> {
        let raw = crate::cast::int_to_int(
            self.raw,
            u32::from(SRC),
            u32::from(C::INFO.scale()),
            round,
            false,
        )?;
        Ok(Money::from_raw(raw))
    }

    pub fn to_fixed_i64<const SCALE: u8>(
        self,
        round: Round,
    ) -> Result<Money<C, Fixed<i64, SCALE>>, MoneyError> {
        let wide =
            crate::cast::int_to_int(self.raw, u32::from(SRC), u32::from(SCALE), round, true)?;
        Ok(Money::from_raw(
            i64::try_from(wide).map_err(|_| MoneyError::Overflow)?,
        ))
    }

    pub fn to_fixed_i128<const SCALE: u8>(
        self,
        round: Round,
    ) -> Result<Money<C, Fixed<i128, SCALE>>, MoneyError> {
        let raw =
            crate::cast::int_to_int(self.raw, u32::from(SRC), u32::from(SCALE), round, false)?;
        Ok(Money::from_raw(raw))
    }

    pub fn to_ratio(self) -> Result<Money<C, Ratio<i128>>, MoneyError> {
        let parts = crate::cast::int_to_ratio(self.raw, u32::from(SRC))?;
        Ok(Money::from_raw(parts))
    }

    #[cfg(feature = "decimal")]
    pub fn to_dec(self, _round: Round) -> Result<Money<C, crate::store::Dec>, MoneyError> {
        let raw = rust_decimal::Decimal::try_from_i128_with_scale(self.raw, u32::from(SRC))
            .map_err(|_| MoneyError::Overflow)?;
        Ok(Money::from_raw(raw))
    }

    pub fn checked_eq_value(self, other: Money<C, Ratio<i128>>) -> Result<bool, MoneyError> {
        let left = self.to_ratio()?;
        Ok(super::ratio::same_value(left.parts(), other.parts()))
    }
}

impl<'a, const SRC: u8> AnyMoney<'a, Fixed<i128, SRC>> {
    pub fn to_minor_i64(&self, round: Round) -> Result<AnyMoney<'a, Minor<i64>>, MoneyError> {
        let wide = crate::cast::int_to_int(
            self.raw,
            u32::from(SRC),
            u32::from(self.currency.scale()),
            round,
            true,
        )?;
        Ok(AnyMoney::new(
            self.currency,
            i64::try_from(wide).map_err(|_| MoneyError::Overflow)?,
        ))
    }

    pub fn to_minor_i128(&self, round: Round) -> Result<AnyMoney<'a, Minor<i128>>, MoneyError> {
        let raw = crate::cast::int_to_int(
            self.raw,
            u32::from(SRC),
            u32::from(self.currency.scale()),
            round,
            false,
        )?;
        Ok(AnyMoney::new(self.currency, raw))
    }

    pub fn to_fixed_i64<const SCALE: u8>(
        &self,
        round: Round,
    ) -> Result<AnyMoney<'a, Fixed<i64, SCALE>>, MoneyError> {
        let wide =
            crate::cast::int_to_int(self.raw, u32::from(SRC), u32::from(SCALE), round, true)?;
        Ok(AnyMoney::new(
            self.currency,
            i64::try_from(wide).map_err(|_| MoneyError::Overflow)?,
        ))
    }

    pub fn to_fixed_i128<const SCALE: u8>(
        &self,
        round: Round,
    ) -> Result<AnyMoney<'a, Fixed<i128, SCALE>>, MoneyError> {
        let raw =
            crate::cast::int_to_int(self.raw, u32::from(SRC), u32::from(SCALE), round, false)?;
        Ok(AnyMoney::new(self.currency, raw))
    }

    pub fn to_ratio(&self) -> Result<AnyMoney<'a, Ratio<i128>>, MoneyError> {
        let parts = crate::cast::int_to_ratio(self.raw, u32::from(SRC))?;
        Ok(AnyMoney::new(self.currency, parts))
    }

    #[cfg(feature = "decimal")]
    pub fn to_dec(&self, _round: Round) -> Result<AnyMoney<'a, crate::store::Dec>, MoneyError> {
        let raw = rust_decimal::Decimal::try_from_i128_with_scale(self.raw, u32::from(SRC))
            .map_err(|_| MoneyError::Overflow)?;
        Ok(AnyMoney::new(self.currency, raw))
    }
}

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
