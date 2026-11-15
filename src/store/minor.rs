//! Integer count of minor units. The scale is read from the currency, not stored.

#![allow(clippy::double_must_use)]

use core::fmt;
use core::iter::Sum;
use core::marker::PhantomData;
use core::ops::{Add, AddAssign, Mul, MulAssign, Neg, Sub, SubAssign};
use core::str::FromStr;

use super::sealed::Sealed;
use super::{Fixed, Store};
use crate::currency::{CurrencyKind, StaticCurrency};
use crate::error::MoneyError;
use crate::format::{self, write_scaled};
use crate::money::{AnyMoney, Money, raw_slice_mut};
use crate::round::Round;
use crate::scalar::ScalarFor;
use crate::split;
/// Minor-unit store. `I` is `i64` or `i128`.
#[derive(Copy, Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct Minor<I> {
    _i: PhantomData<fn() -> I>,
}

impl<I> Sealed for Minor<I> {}

impl Store for Minor<i64> {
    type Raw = i64;
}

impl Store for Minor<i128> {
    type Raw = i128;
}

pub(crate) fn rem_i64(a: i64, b: i64) -> Result<i64, MoneyError> {
    if b == 0 {
        return Err(MoneyError::DivisionByZero);
    }
    if a == i64::MIN && b == -1 {
        return Ok(0);
    }
    Ok(a % b)
}

pub(crate) fn rem_i128(a: i128, b: i128) -> Result<i128, MoneyError> {
    if b == 0 {
        return Err(MoneyError::DivisionByZero);
    }
    if a == i128::MIN && b == -1 {
        return Ok(0);
    }
    Ok(a % b)
}

impl<C: CurrencyKind> Money<C, Minor<i64>> {
    #[must_use]
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] when the operation does not fit.
    pub const fn checked_add(self, rhs: Self) -> Result<Self, MoneyError> {
        match self.raw.checked_add(rhs.raw) {
            Some(raw) => Ok(Self::from_raw(raw)),
            None => Err(MoneyError::Overflow),
        }
    }
    #[must_use]
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] when the operation does not fit.
    pub const fn checked_sub(self, rhs: Self) -> Result<Self, MoneyError> {
        match self.raw.checked_sub(rhs.raw) {
            Some(raw) => Ok(Self::from_raw(raw)),
            None => Err(MoneyError::Overflow),
        }
    }
    #[must_use]
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] when the operation does not fit.
    pub const fn checked_neg(self) -> Result<Self, MoneyError> {
        match self.raw.checked_neg() {
            Some(raw) => Ok(Self::from_raw(raw)),
            None => Err(MoneyError::Overflow),
        }
    }
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] when the operation does not fit.
    pub const fn minor(self) -> i64 {
        self.raw
    }

    #[must_use]
    /// # Errors
    ///
    /// Returns [`MoneyError::DivisionByZero`] when the divisor is zero.
    pub fn checked_rem(self, rhs: Self) -> Result<Self, MoneyError> {
        rem_i64(self.raw, rhs.raw).map(Self::from_raw)
    }
    pub fn is_zero(self) -> bool {
        self.raw == 0
    }
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] when the operation does not fit.
    pub fn is_positive(self) -> bool {
        self.raw > 0
    }
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] when the operation does not fit.
    pub fn is_negative(self) -> bool {
        self.raw < 0
    }
    /// Returns `-1`, `0`, or `1` according to the sign of the minor count.
    ///
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] when the operation does not fit.
    pub fn signum(self) -> i8 {
        self.raw.signum() as i8
    }
    #[must_use]
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] when the operation does not fit.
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
    /// # Panics
    ///
    /// Panics when `min` is greater than `max`, or when `checked_add` / `checked_sub` overflow.
    ///
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] when the operation does not fit.
    pub fn clamp(self, min: Self, max: Self) -> Self {
        assert!(min.raw <= max.raw, "clamp min greater than max");
        self.max(min).min(max)
    }

    #[must_use]
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] or [`MoneyError::Inexact`] when the product does not fit or is not exact for the given [`Round`].
    pub fn checked_mul<S>(self, scalar: S, round: Round) -> Result<Self, MoneyError>
    where
        S: ScalarFor<Minor<i64>>,
    {
        S::mul(self.raw, scalar, round).map(Self::from_raw)
    }
    #[must_use]
    /// # Errors
    ///
    /// Returns [`MoneyError::DivisionByZero`] when the divisor is zero, [`MoneyError::Inexact`] when the quotient is not exact for the given [`Round`], and [`MoneyError::Overflow`] when the result does not fit.
    pub fn checked_div<S>(self, scalar: S, round: Round) -> Result<Self, MoneyError>
    where
        S: ScalarFor<Minor<i64>>,
    {
        S::div(self.raw, scalar, round).map(Self::from_raw)
    }
    /// [`Self::checked_mul`] with [`Round::Unnecessary`].
    #[must_use]
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] or [`MoneyError::Inexact`] when the product is not exact.
    pub fn checked_mul_exact<S>(self, scalar: S) -> Result<Self, MoneyError>
    where
        S: ScalarFor<Minor<i64>>,
    {
        self.checked_mul(scalar, Round::Unnecessary)
    }

    #[must_use]
    /// # Errors
    ///
    /// Returns [`MoneyError::SplitByZero`] when `N` is zero.
    pub fn split_array<const N: usize>(self) -> Result<[Self; N], MoneyError> {
        let mut raw = [0; N];
        split::split_i64(self.raw, &mut raw)?;
        Ok(raw.map(Self::from_raw))
    }
    /// # Errors
    ///
    /// Returns [`MoneyError::SplitByZero`] when `out` is empty.
    pub fn split_into(self, out: &mut [Self]) -> Result<(), MoneyError> {
        split::split_i64(self.raw, raw_slice_mut(out))
    }
    /// On error, `out` may hold a partial or unspecified split.
    #[must_use]
    /// # Errors
    ///
    /// Returns [`MoneyError::ZeroWeightSum`] when weights sum to zero and [`MoneyError::Overflow`] when allocation does not fit.
    pub fn allocate_into(self, weights: &[u32], out: &mut [Self]) -> Result<(), MoneyError> {
        split::allocate_i64(self.raw, weights, raw_slice_mut(out))
    }
    #[cfg(feature = "alloc")]
    #[must_use]
    /// # Errors
    ///
    /// Returns [`MoneyError::SplitByZero`] when `n` is zero.
    pub fn split_vec(self, n: usize) -> Result<alloc::vec::Vec<Self>, MoneyError> {
        let mut raw = alloc::vec![0; n];
        split::split_i64(self.raw, &mut raw)?;
        Ok(raw.into_iter().map(Self::from_raw).collect())
    }
    #[cfg(feature = "alloc")]
    #[must_use]
    /// # Errors
    ///
    /// Returns [`MoneyError::ZeroWeightSum`] when weights sum to zero and [`MoneyError::Overflow`] when allocation does not fit.
    pub fn allocate(self, weights: &[u32]) -> Result<alloc::vec::Vec<Self>, MoneyError> {
        let mut raw = alloc::vec![0; weights.len()];
        split::allocate_i64(self.raw, weights, &mut raw)?;
        Ok(raw.into_iter().map(Self::from_raw).collect())
    }
}

impl<C: StaticCurrency> fmt::Display for Money<C, Minor<i64>> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(C::INFO.code())?;
        f.write_str(" ")?;
        write_scaled(i128::from(self.raw), u32::from(C::INFO.scale()), f)
    }
}

impl<'a> AnyMoney<'a, Minor<i64>> {
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] when the operation does not fit.
    pub const fn from_minor(currency: crate::currency::Currency<'a>, minor: i64) -> Self {
        Self::new(currency, minor)
    }

    fn same(&self, other: &AnyMoney<'_, Minor<i64>>) -> Result<(), MoneyError> {
        if self.currency == other.currency {
            Ok(())
        } else {
            Err(MoneyError::CurrencyMismatch)
        }
    }

    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] when the negation does not fit.
    pub fn checked_neg(&self) -> Result<Self, MoneyError> {
        self.raw
            .checked_neg()
            .map(|raw| Self {
                currency: self.currency,
                raw,
            })
            .ok_or(MoneyError::Overflow)
    }
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] when the result does not fit.
    pub fn checked_add(&self, rhs: &AnyMoney<'_, Minor<i64>>) -> Result<Self, MoneyError> {
        self.same(rhs)?;
        self.raw
            .checked_add(rhs.raw)
            .map(|raw| Self {
                currency: self.currency,
                raw,
            })
            .ok_or(MoneyError::Overflow)
    }
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] when the result does not fit.
    pub fn checked_sub(&self, rhs: &AnyMoney<'_, Minor<i64>>) -> Result<Self, MoneyError> {
        self.same(rhs)?;
        self.raw
            .checked_sub(rhs.raw)
            .map(|raw| Self {
                currency: self.currency,
                raw,
            })
            .ok_or(MoneyError::Overflow)
    }
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] when the operation does not fit.
    pub fn checked_mul<S: ScalarFor<Minor<i64>>>(
        &self,
        scalar: S,
        round: Round,
    ) -> Result<Self, MoneyError> {
        S::mul(self.raw, scalar, round).map(|raw| Self {
            currency: self.currency,
            raw,
        })
    }
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] when the operation does not fit.
    pub fn checked_div<S: ScalarFor<Minor<i64>>>(
        &self,
        scalar: S,
        round: Round,
    ) -> Result<Self, MoneyError> {
        S::div(self.raw, scalar, round).map(|raw| Self {
            currency: self.currency,
            raw,
        })
    }
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] when the operation does not fit.
    pub fn checked_mul_exact<S: ScalarFor<Minor<i64>>>(
        &self,
        scalar: S,
    ) -> Result<Self, MoneyError> {
        self.checked_mul(scalar, Round::Unnecessary)
    }
    /// # Errors
    ///
    /// Returns [`MoneyError::DivisionByZero`] when the divisor is zero.
    pub fn checked_rem(&self, rhs: &AnyMoney<'_, Minor<i64>>) -> Result<Self, MoneyError> {
        self.same(rhs)?;
        rem_i64(self.raw, rhs.raw).map(|raw| Self {
            currency: self.currency,
            raw,
        })
    }

    /// # Errors
    ///
    /// Returns [`MoneyError::SplitByZero`] when `N` is zero.
    pub fn split_array<const N: usize>(&self) -> Result<[Self; N], MoneyError> {
        let mut raw = [0; N];
        split::split_i64(self.raw, &mut raw)?;
        let currency = self.currency;
        Ok(raw.map(|raw| Self { currency, raw }))
    }
    /// # Errors
    ///
    /// Returns [`MoneyError::SplitByZero`] when `out` is empty.
    pub fn split_into(&self, out: &mut [Self]) -> Result<(), MoneyError> {
        let currency = self.currency;
        let ptr = out.as_mut_ptr();
        split::split_i64_each(self.raw, out.len(), |index, raw| {
            // SAFETY: `index` is in range, and the callback does not hold a
            // reference across calls.
            unsafe { ptr.add(index).write(Self { currency, raw }) };
            Ok(())
        })
    }
    /// # Errors
    ///
    /// Returns [`MoneyError::ZeroWeightSum`] when weights sum to zero and [`MoneyError::Overflow`] when allocation does not fit.
    pub fn allocate_into(&self, weights: &[u32], out: &mut [Self]) -> Result<(), MoneyError> {
        let currency = self.currency;
        let ptr = out.as_mut_ptr();
        split::allocate_i64_each(self.raw, weights, out.len(), |index, raw| {
            unsafe { ptr.add(index).write(Self { currency, raw }) };
            Ok(())
        })
    }

    /// Every item must match `currency`. An empty iterator is zero in that currency.
    #[must_use]
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] or [`MoneyError::CurrencyMismatch`] when the
    /// sum does not fit or a currency differs.
    pub fn checked_sum<'b>(
        currency: crate::currency::Currency<'a>,
        iter: impl IntoIterator<Item = AnyMoney<'b, Minor<i64>>>,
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

    /// Alias for [`Self::checked_sum`].
    #[must_use]
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] or [`MoneyError::CurrencyMismatch`] when the
    /// sum does not fit or a currency differs.
    pub fn try_sum<'b>(
        currency: crate::currency::Currency<'a>,
        iter: impl IntoIterator<Item = AnyMoney<'b, Minor<i64>>>,
    ) -> Result<Self, MoneyError> {
        Self::checked_sum(currency, iter)
    }
}

impl fmt::Display for AnyMoney<'_, Minor<i64>> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.currency.code())?;
        f.write_str(" ")?;
        write_scaled(i128::from(self.raw), u32::from(self.currency.scale()), f)
    }
}

impl<C: CurrencyKind> Add for Money<C, Minor<i64>> {
    type Output = Self;
    /// # Panics
    ///
    /// Panics on overflow (same as `checked_add`).
    fn add(self, rhs: Self) -> Self {
        self.checked_add(rhs).expect("money addition overflowed")
    }
}

impl<C: CurrencyKind> Sub for Money<C, Minor<i64>> {
    type Output = Self;
    /// # Panics
    ///
    /// Panics on overflow (same as `checked_sub`).
    fn sub(self, rhs: Self) -> Self {
        self.checked_sub(rhs).expect("money subtraction overflowed")
    }
}

impl<C: CurrencyKind> Neg for Money<C, Minor<i64>> {
    type Output = Self;
    /// # Panics
    ///
    /// Panics on overflow (same as `checked_neg`).
    fn neg(self) -> Self {
        self.checked_neg().expect("money negation overflowed")
    }
}

impl<C: CurrencyKind> Mul<i64> for Money<C, Minor<i64>> {
    type Output = Self;
    /// # Panics
    ///
    /// Panics when the product is not exact or does not fit.
    fn mul(self, rhs: i64) -> Self {
        crate::error::expect_mul_exact(self.checked_mul_exact(rhs))
    }
}

impl<C: CurrencyKind> Mul<Money<C, Minor<i64>>> for i64 {
    type Output = Money<C, Minor<i64>>;
    /// # Panics
    ///
    /// Panics when the product is not exact or does not fit.
    fn mul(self, rhs: Money<C, Minor<i64>>) -> Money<C, Minor<i64>> {
        crate::error::expect_mul_exact(rhs.checked_mul_exact(self))
    }
}

impl<C: CurrencyKind> AddAssign for Money<C, Minor<i64>> {
    fn add_assign(&mut self, rhs: Self) {
        *self = *self + rhs;
    }
}

impl<C: CurrencyKind> SubAssign for Money<C, Minor<i64>> {
    fn sub_assign(&mut self, rhs: Self) {
        *self = *self - rhs;
    }
}

impl<C: CurrencyKind> MulAssign<i64> for Money<C, Minor<i64>> {
    fn mul_assign(&mut self, rhs: i64) {
        *self = *self * rhs;
    }
}

impl<C: StaticCurrency> Sum for Money<C, Minor<i64>> {
    /// # Panics
    ///
    /// Panics when any addition in the fold overflows (same as the `+` operator).
    fn sum<I: Iterator<Item = Self>>(iter: I) -> Self {
        iter.fold(Self::from_raw(0), |acc, item| acc + item)
    }
}

impl<C: StaticCurrency> Money<C, Minor<i64>> {
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] or [`MoneyError::Inexact`] when the conversion does not fit or is inexact for the given [`Round`].
    pub fn to_minor_i64(self, _round: Round) -> Result<Money<C, Minor<i64>>, MoneyError> {
        Ok(self)
    }

    /// Widens to `Minor<i128>`; `round` is ignored.
    #[must_use]
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] or [`MoneyError::Inexact`] when the conversion does not fit or is inexact for the given [`Round`].
    pub fn to_minor_i128(self, _round: Round) -> Result<Money<C, Minor<i128>>, MoneyError> {
        Ok(Money::from_raw(i128::from(self.raw)))
    }

    #[must_use]
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] or [`MoneyError::Inexact`] when the conversion
    /// does not fit or is inexact for the given [`Round`].
    pub fn to_fixed_i64<const SCALE: u8>(
        self,
        round: Round,
    ) -> Result<Money<C, Fixed<i64, SCALE>>, MoneyError> {
        let wide = crate::cast::rescale_i64(
            self.raw,
            u32::from(C::INFO.scale()),
            u32::from(SCALE),
            round,
        )?;
        Ok(Money::from_raw(wide))
    }

    #[must_use]
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] or [`MoneyError::Inexact`] when the conversion
    /// does not fit or is inexact for the given [`Round`].
    pub fn to_fixed_i128<const SCALE: u8>(
        self,
        round: Round,
    ) -> Result<Money<C, Fixed<i128, SCALE>>, MoneyError> {
        let raw = crate::cast::rescale_i64_to_i128(
            self.raw,
            u32::from(C::INFO.scale()),
            u32::from(SCALE),
            round,
        )?;
        Ok(Money::from_raw(raw))
    }

    #[cfg(feature = "decimal")]
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] when the value does not fit,
    /// [`MoneyError::Inexact`] under [`Round::Unnecessary`] when rounding would
    /// drop a nonzero digit.
    pub fn to_dec(self, round: Round) -> Result<Money<C, crate::store::Dec>, MoneyError> {
        let raw = crate::scalar::decimal_from_i128(
            i128::from(self.raw),
            u32::from(C::INFO.scale()),
            round,
        )?;
        Ok(Money::from_raw(raw))
    }

    /// Empty input is zero in `C`.
    #[must_use]
    /// # Errors
    ///
    /// Returns [`MoneyError::CurrencyMismatch`] when an item's currency differs and [`MoneyError::Overflow`] when the sum does not fit.
    pub fn try_sum(iter: impl IntoIterator<Item = Self>) -> Result<Self, MoneyError> {
        let mut acc = Self::from_raw(0);
        for item in iter {
            acc = acc.checked_add(item)?;
        }
        Ok(acc)
    }
}

impl<'a> AnyMoney<'a, Minor<i64>> {
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] or [`MoneyError::Inexact`] when the conversion does not fit or is inexact for the given [`Round`].
    pub fn to_minor_i64(&self, _round: Round) -> Result<AnyMoney<'a, Minor<i64>>, MoneyError> {
        Ok(*self)
    }

    /// Widens to [`Minor<i128>`](crate::Minor); `round` is ignored.
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] or [`MoneyError::Inexact`] when the conversion does not fit or is inexact for the given [`Round`].
    pub fn to_minor_i128(&self, _round: Round) -> Result<AnyMoney<'a, Minor<i128>>, MoneyError> {
        Ok(AnyMoney::new(self.currency, i128::from(self.raw)))
    }

    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] or [`MoneyError::Inexact`] when the conversion
    /// does not fit or is inexact for the given [`Round`].
    pub fn to_fixed_i64<const SCALE: u8>(
        &self,
        round: Round,
    ) -> Result<AnyMoney<'a, Fixed<i64, SCALE>>, MoneyError> {
        let wide = crate::cast::rescale_i64(
            self.raw,
            u32::from(self.currency.scale()),
            u32::from(SCALE),
            round,
        )?;
        Ok(AnyMoney::new(self.currency, wide))
    }

    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] or [`MoneyError::Inexact`] when the conversion
    /// does not fit or is inexact for the given [`Round`].
    pub fn to_fixed_i128<const SCALE: u8>(
        &self,
        round: Round,
    ) -> Result<AnyMoney<'a, Fixed<i128, SCALE>>, MoneyError> {
        let raw = crate::cast::rescale_i64_to_i128(
            self.raw,
            u32::from(self.currency.scale()),
            u32::from(SCALE),
            round,
        )?;
        Ok(AnyMoney::new(self.currency, raw))
    }

    #[cfg(feature = "decimal")]
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] or [`MoneyError::Inexact`] when the conversion does not fit or is inexact for the given [`Round`].
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] when the value does not fit,
    /// [`MoneyError::Inexact`] under [`Round::Unnecessary`] when rounding would
    /// drop a nonzero digit.
    pub fn to_dec(&self, round: Round) -> Result<AnyMoney<'a, crate::store::Dec>, MoneyError> {
        let raw = crate::scalar::decimal_from_i128(
            i128::from(self.raw),
            u32::from(self.currency.scale()),
            round,
        )?;
        Ok(AnyMoney::new(self.currency, raw))
    }
}

impl<C: CurrencyKind> Money<C, Minor<i128>> {
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] when the operation does not fit.
    pub const fn checked_add(self, rhs: Self) -> Result<Self, MoneyError> {
        match self.raw.checked_add(rhs.raw) {
            Some(raw) => Ok(Self::from_raw(raw)),
            None => Err(MoneyError::Overflow),
        }
    }
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] when the operation does not fit.
    pub const fn checked_sub(self, rhs: Self) -> Result<Self, MoneyError> {
        match self.raw.checked_sub(rhs.raw) {
            Some(raw) => Ok(Self::from_raw(raw)),
            None => Err(MoneyError::Overflow),
        }
    }
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] when the operation does not fit.
    pub const fn checked_neg(self) -> Result<Self, MoneyError> {
        match self.raw.checked_neg() {
            Some(raw) => Ok(Self::from_raw(raw)),
            None => Err(MoneyError::Overflow),
        }
    }
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] when the operation does not fit.
    pub const fn minor(self) -> i128 {
        self.raw
    }

    /// # Errors
    ///
    /// Returns [`MoneyError::DivisionByZero`] when the divisor is zero.
    pub fn checked_rem(self, rhs: Self) -> Result<Self, MoneyError> {
        rem_i128(self.raw, rhs.raw).map(Self::from_raw)
    }
    pub fn is_zero(self) -> bool {
        self.raw == 0
    }
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] when the operation does not fit.
    pub fn is_positive(self) -> bool {
        self.raw > 0
    }
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] when the operation does not fit.
    pub fn is_negative(self) -> bool {
        self.raw < 0
    }
    /// Returns `-1`, `0`, or `1` according to the sign of the minor count.
    ///
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] when the operation does not fit.
    pub fn signum(self) -> i8 {
        self.raw.signum() as i8
    }
    #[must_use]
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] when the operation does not fit.
    pub fn abs(self) -> Result<Self, MoneyError> {
        self.raw
            .checked_abs()
            .map(Self::from_raw)
            .ok_or(MoneyError::Overflow)
    }
    pub fn min(self, other: Self) -> Self {
        if self.raw <= other.raw { self } else { other }
    }
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] when the operation does not fit.
    pub fn max(self, other: Self) -> Self {
        if self.raw >= other.raw { self } else { other }
    }
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] when the operation does not fit.
    /// # Panics
    ///
    /// Panics when `min` is greater than `max`.
    pub fn clamp(self, min: Self, max: Self) -> Self {
        assert!(min.raw <= max.raw, "clamp min greater than max");
        self.max(min).min(max)
    }

    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] or [`MoneyError::Inexact`] when the product does not fit or is not exact for the given [`Round`].
    pub fn checked_mul<S>(self, scalar: S, round: Round) -> Result<Self, MoneyError>
    where
        S: ScalarFor<Minor<i128>>,
    {
        S::mul(self.raw, scalar, round).map(Self::from_raw)
    }
    /// # Errors
    ///
    /// Returns [`MoneyError::DivisionByZero`] when the divisor is zero, [`MoneyError::Inexact`] when the quotient is not exact for the given [`Round`], and [`MoneyError::Overflow`] when the result does not fit.
    pub fn checked_div<S>(self, scalar: S, round: Round) -> Result<Self, MoneyError>
    where
        S: ScalarFor<Minor<i128>>,
    {
        S::div(self.raw, scalar, round).map(Self::from_raw)
    }
    /// [`Self::checked_mul`] with [`Round::Unnecessary`].
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] or [`MoneyError::Inexact`] when the product is not exact.
    pub fn checked_mul_exact<S>(self, scalar: S) -> Result<Self, MoneyError>
    where
        S: ScalarFor<Minor<i128>>,
    {
        self.checked_mul(scalar, Round::Unnecessary)
    }

    /// # Errors
    ///
    /// Returns [`MoneyError::SplitByZero`] when `N` is zero.
    pub fn split_array<const N: usize>(self) -> Result<[Self; N], MoneyError> {
        let mut raw = [0; N];
        split::split_i128(self.raw, &mut raw)?;
        Ok(raw.map(Self::from_raw))
    }
    /// # Errors
    ///
    /// Returns [`MoneyError::SplitByZero`] when `out` is empty.
    pub fn split_into(self, out: &mut [Self]) -> Result<(), MoneyError> {
        split::split_i128(self.raw, raw_slice_mut(out))
    }
    /// On error, `out` may hold a partial or unspecified split.
    /// # Errors
    ///
    /// Returns [`MoneyError::ZeroWeightSum`] when weights sum to zero and [`MoneyError::Overflow`] when allocation does not fit.
    pub fn allocate_into(self, weights: &[u32], out: &mut [Self]) -> Result<(), MoneyError> {
        split::allocate_i128(self.raw, weights, raw_slice_mut(out))
    }
    #[cfg(feature = "alloc")]
    /// # Errors
    ///
    /// Returns [`MoneyError::SplitByZero`] when `n` is zero.
    pub fn split_vec(self, n: usize) -> Result<alloc::vec::Vec<Self>, MoneyError> {
        let mut raw = alloc::vec![0; n];
        split::split_i128(self.raw, &mut raw)?;
        Ok(raw.into_iter().map(Self::from_raw).collect())
    }
    #[cfg(feature = "alloc")]
    /// # Errors
    ///
    /// Returns [`MoneyError::ZeroWeightSum`] when weights sum to zero and [`MoneyError::Overflow`] when allocation does not fit.
    pub fn allocate(self, weights: &[u32]) -> Result<alloc::vec::Vec<Self>, MoneyError> {
        let mut raw = alloc::vec![0; weights.len()];
        split::allocate_i128(self.raw, weights, &mut raw)?;
        Ok(raw.into_iter().map(Self::from_raw).collect())
    }
}

impl<C: StaticCurrency> fmt::Display for Money<C, Minor<i128>> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(C::INFO.code())?;
        f.write_str(" ")?;
        write_scaled(self.raw, u32::from(C::INFO.scale()), f)
    }
}

impl<'a> AnyMoney<'a, Minor<i128>> {
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] when the operation does not fit.
    pub const fn from_minor_i128(currency: crate::currency::Currency<'a>, minor: i128) -> Self {
        Self::new(currency, minor)
    }

    fn same(&self, other: &AnyMoney<'_, Minor<i128>>) -> Result<(), MoneyError> {
        if self.currency == other.currency {
            Ok(())
        } else {
            Err(MoneyError::CurrencyMismatch)
        }
    }

    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] when the negation does not fit.
    pub fn checked_neg(&self) -> Result<Self, MoneyError> {
        self.raw
            .checked_neg()
            .map(|raw| Self {
                currency: self.currency,
                raw,
            })
            .ok_or(MoneyError::Overflow)
    }
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] when the result does not fit.
    pub fn checked_add(&self, rhs: &AnyMoney<'_, Minor<i128>>) -> Result<Self, MoneyError> {
        self.same(rhs)?;
        self.raw
            .checked_add(rhs.raw)
            .map(|raw| Self {
                currency: self.currency,
                raw,
            })
            .ok_or(MoneyError::Overflow)
    }
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] when the result does not fit.
    pub fn checked_sub(&self, rhs: &AnyMoney<'_, Minor<i128>>) -> Result<Self, MoneyError> {
        self.same(rhs)?;
        self.raw
            .checked_sub(rhs.raw)
            .map(|raw| Self {
                currency: self.currency,
                raw,
            })
            .ok_or(MoneyError::Overflow)
    }
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] when the operation does not fit.
    pub fn checked_mul<S: ScalarFor<Minor<i128>>>(
        &self,
        scalar: S,
        round: Round,
    ) -> Result<Self, MoneyError> {
        S::mul(self.raw, scalar, round).map(|raw| Self {
            currency: self.currency,
            raw,
        })
    }
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] when the operation does not fit.
    pub fn checked_div<S: ScalarFor<Minor<i128>>>(
        &self,
        scalar: S,
        round: Round,
    ) -> Result<Self, MoneyError> {
        S::div(self.raw, scalar, round).map(|raw| Self {
            currency: self.currency,
            raw,
        })
    }
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] when the operation does not fit.
    pub fn checked_mul_exact<S: ScalarFor<Minor<i128>>>(
        &self,
        scalar: S,
    ) -> Result<Self, MoneyError> {
        self.checked_mul(scalar, Round::Unnecessary)
    }
    /// # Errors
    ///
    /// Returns [`MoneyError::DivisionByZero`] when the divisor is zero.
    pub fn checked_rem(&self, rhs: &AnyMoney<'_, Minor<i128>>) -> Result<Self, MoneyError> {
        self.same(rhs)?;
        rem_i128(self.raw, rhs.raw).map(|raw| Self {
            currency: self.currency,
            raw,
        })
    }

    /// # Errors
    ///
    /// Returns [`MoneyError::SplitByZero`] when `N` is zero.
    pub fn split_array<const N: usize>(&self) -> Result<[Self; N], MoneyError> {
        let mut raw = [0; N];
        split::split_i128(self.raw, &mut raw)?;
        let currency = self.currency;
        Ok(raw.map(|raw| Self { currency, raw }))
    }
    /// # Errors
    ///
    /// Returns [`MoneyError::SplitByZero`] when `out` is empty.
    pub fn split_into(&self, out: &mut [Self]) -> Result<(), MoneyError> {
        let currency = self.currency;
        let ptr = out.as_mut_ptr();
        split::split_i128_each(self.raw, out.len(), |index, raw| {
            // SAFETY: `index` is in range, and the callback does not hold a
            // reference across calls.
            unsafe { ptr.add(index).write(Self { currency, raw }) };
            Ok(())
        })
    }
    /// On error, `out` may hold a partial or unspecified split.
    /// # Errors
    ///
    /// Returns [`MoneyError::ZeroWeightSum`] when weights sum to zero and [`MoneyError::Overflow`] when allocation does not fit.
    pub fn allocate_into(&self, weights: &[u32], out: &mut [Self]) -> Result<(), MoneyError> {
        let currency = self.currency;
        let ptr = out.as_mut_ptr();
        split::allocate_i128_each(self.raw, weights, out.len(), |index, raw| {
            unsafe { ptr.add(index).write(Self { currency, raw }) };
            Ok(())
        })
    }

    /// Every item must match `currency`. An empty iterator is zero in that currency.
    #[must_use]
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] or [`MoneyError::CurrencyMismatch`] when the
    /// sum does not fit or a currency differs.
    pub fn checked_sum<'b>(
        currency: crate::currency::Currency<'a>,
        iter: impl IntoIterator<Item = AnyMoney<'b, Minor<i128>>>,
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

    #[must_use]
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] or [`MoneyError::CurrencyMismatch`] when the
    /// sum does not fit or a currency differs.
    pub fn try_sum<'b>(
        currency: crate::currency::Currency<'a>,
        iter: impl IntoIterator<Item = AnyMoney<'b, Minor<i128>>>,
    ) -> Result<Self, MoneyError> {
        Self::checked_sum(currency, iter)
    }
}

impl fmt::Display for AnyMoney<'_, Minor<i128>> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.currency.code())?;
        f.write_str(" ")?;
        write_scaled(self.raw, u32::from(self.currency.scale()), f)
    }
}

impl<C: CurrencyKind> Add for Money<C, Minor<i128>> {
    type Output = Self;
    /// # Panics
    ///
    /// Panics on overflow (same as `checked_add`).
    fn add(self, rhs: Self) -> Self {
        self.checked_add(rhs).expect("money addition overflowed")
    }
}

impl<C: CurrencyKind> Sub for Money<C, Minor<i128>> {
    type Output = Self;
    /// # Panics
    ///
    /// Panics on overflow (same as `checked_sub`).
    fn sub(self, rhs: Self) -> Self {
        self.checked_sub(rhs).expect("money subtraction overflowed")
    }
}

impl<C: CurrencyKind> Neg for Money<C, Minor<i128>> {
    type Output = Self;
    /// # Panics
    ///
    /// Panics on overflow (same as `checked_neg`).
    fn neg(self) -> Self {
        self.checked_neg().expect("money negation overflowed")
    }
}

impl<C: CurrencyKind> Mul<i64> for Money<C, Minor<i128>> {
    type Output = Self;
    /// # Panics
    ///
    /// Panics when the product is not exact or does not fit.
    fn mul(self, rhs: i64) -> Self {
        crate::error::expect_mul_exact(self.checked_mul_exact(rhs))
    }
}

impl<C: CurrencyKind> Mul<Money<C, Minor<i128>>> for i64 {
    type Output = Money<C, Minor<i128>>;
    /// # Panics
    ///
    /// Panics when the product is not exact or does not fit.
    fn mul(self, rhs: Money<C, Minor<i128>>) -> Money<C, Minor<i128>> {
        crate::error::expect_mul_exact(rhs.checked_mul_exact(self))
    }
}

impl<C: CurrencyKind> AddAssign for Money<C, Minor<i128>> {
    fn add_assign(&mut self, rhs: Self) {
        *self = *self + rhs;
    }
}

impl<C: CurrencyKind> SubAssign for Money<C, Minor<i128>> {
    fn sub_assign(&mut self, rhs: Self) {
        *self = *self - rhs;
    }
}

impl<C: CurrencyKind> MulAssign<i64> for Money<C, Minor<i128>> {
    fn mul_assign(&mut self, rhs: i64) {
        *self = *self * rhs;
    }
}

impl<C: StaticCurrency> Sum for Money<C, Minor<i128>> {
    /// # Panics
    ///
    /// Panics when any addition in the fold overflows (same as the `+` operator).
    fn sum<I: Iterator<Item = Self>>(iter: I) -> Self {
        iter.fold(Self::from_raw(0), |acc, item| acc + item)
    }
}

impl<C: StaticCurrency> Money<C, Minor<i128>> {
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] or [`MoneyError::Inexact`] when the conversion does not fit or is inexact for the given [`Round`].
    pub fn to_minor_i64(self, _round: Round) -> Result<Money<C, Minor<i64>>, MoneyError> {
        Ok(Money::from_raw(
            i64::try_from(self.raw).map_err(|_| MoneyError::Overflow)?,
        ))
    }

    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] or [`MoneyError::Inexact`] when the conversion does not fit or is inexact for the given [`Round`].
    pub fn to_minor_i128(self, _round: Round) -> Result<Money<C, Minor<i128>>, MoneyError> {
        Ok(self)
    }

    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] or [`MoneyError::Inexact`] when the conversion
    /// does not fit or is inexact for the given [`Round`].
    pub fn to_fixed_i64<const SCALE: u8>(
        self,
        round: Round,
    ) -> Result<Money<C, Fixed<i64, SCALE>>, MoneyError> {
        let wide = i64::try_from(crate::cast::rescale_i128(
            self.raw,
            u32::from(C::INFO.scale()),
            u32::from(SCALE),
            round,
        )?)
        .map_err(|_| MoneyError::Overflow)?;
        Ok(Money::from_raw(wide))
    }

    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] or [`MoneyError::Inexact`] when the conversion
    /// does not fit or is inexact for the given [`Round`].
    pub fn to_fixed_i128<const SCALE: u8>(
        self,
        round: Round,
    ) -> Result<Money<C, Fixed<i128, SCALE>>, MoneyError> {
        let raw = crate::cast::rescale_i128(
            self.raw,
            u32::from(C::INFO.scale()),
            u32::from(SCALE),
            round,
        )?;
        Ok(Money::from_raw(raw))
    }

    #[cfg(feature = "decimal")]
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] or [`MoneyError::Inexact`] when the conversion does not fit or is inexact for the given [`Round`].
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] when the value does not fit,
    /// [`MoneyError::Inexact`] under [`Round::Unnecessary`] when rounding would
    /// drop a nonzero digit.
    pub fn to_dec(self, round: Round) -> Result<Money<C, crate::store::Dec>, MoneyError> {
        let raw = crate::scalar::decimal_from_i128(self.raw, u32::from(C::INFO.scale()), round)?;
        Ok(Money::from_raw(raw))
    }
}

impl<'a> AnyMoney<'a, Minor<i128>> {
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] or [`MoneyError::Inexact`] when the conversion does not fit or is inexact for the given [`Round`].
    pub fn to_minor_i64(&self, _round: Round) -> Result<AnyMoney<'a, Minor<i64>>, MoneyError> {
        Ok(AnyMoney::new(
            self.currency,
            i64::try_from(self.raw).map_err(|_| MoneyError::Overflow)?,
        ))
    }

    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] or [`MoneyError::Inexact`] when the conversion does not fit or is inexact for the given [`Round`].
    pub fn to_minor_i128(&self, _round: Round) -> Result<AnyMoney<'a, Minor<i128>>, MoneyError> {
        Ok(*self)
    }

    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] or [`MoneyError::Inexact`] when the conversion
    /// does not fit or is inexact for the given [`Round`].
    pub fn to_fixed_i64<const SCALE: u8>(
        &self,
        round: Round,
    ) -> Result<AnyMoney<'a, Fixed<i64, SCALE>>, MoneyError> {
        let wide = i64::try_from(crate::cast::rescale_i128(
            self.raw,
            u32::from(self.currency.scale()),
            u32::from(SCALE),
            round,
        )?)
        .map_err(|_| MoneyError::Overflow)?;
        Ok(AnyMoney::new(self.currency, wide))
    }

    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] or [`MoneyError::Inexact`] when the conversion
    /// does not fit or is inexact for the given [`Round`].
    pub fn to_fixed_i128<const SCALE: u8>(
        &self,
        round: Round,
    ) -> Result<AnyMoney<'a, Fixed<i128, SCALE>>, MoneyError> {
        let raw = crate::cast::rescale_i128(
            self.raw,
            u32::from(self.currency.scale()),
            u32::from(SCALE),
            round,
        )?;
        Ok(AnyMoney::new(self.currency, raw))
    }

    #[cfg(feature = "decimal")]
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] or [`MoneyError::Inexact`] when the conversion does not fit or is inexact for the given [`Round`].
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] when the value does not fit,
    /// [`MoneyError::Inexact`] under [`Round::Unnecessary`] when rounding would
    /// drop a nonzero digit.
    pub fn to_dec(&self, round: Round) -> Result<AnyMoney<'a, crate::store::Dec>, MoneyError> {
        let raw =
            crate::scalar::decimal_from_i128(self.raw, u32::from(self.currency.scale()), round)?;
        Ok(AnyMoney::new(self.currency, raw))
    }
}

impl<C: StaticCurrency> Money<C, Minor<i64>> {
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] when the operation does not fit.
    pub const fn zero() -> Self {
        Self::from_raw(0)
    }
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] when the operation does not fit.
    pub const fn from_minor(minor: i64) -> Self {
        Self::from_raw(minor)
    }

    /// # Errors
    ///
    /// Same as [`Currency::parse`](crate::Currency::parse).
    pub fn parse(amount: &str, round: Round) -> Result<Self, MoneyError> {
        C::INFO.parse(amount, round).map(Self::from_minor)
    }

    #[cfg(feature = "alloc")]
    #[cfg_attr(docsrs, doc(cfg(feature = "alloc")))]
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] when the operation does not fit.
    pub fn format(&self) -> alloc::string::String {
        C::INFO.format_minor(self.minor())
    }

    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] when the operation does not fit.
    pub const fn from_major(major: i64) -> Result<Self, MoneyError> {
        match C::INFO.major_to_minor(major) {
            Some(minor) => Ok(Self::from_minor(minor)),
            None => Err(MoneyError::Overflow),
        }
    }
    /// `minor_part` must be in `0..10^scale`. `major` is non-negative.
    ///
    /// # Errors
    ///
    /// Returns [`MoneyError::InvalidAmount`] when `major` or `minor_part` is negative
    /// or out of range, and [`MoneyError::Overflow`] when the combined amount does not fit.
    pub const fn from_units(
        negative: bool,
        major: i64,
        minor_part: i64,
    ) -> Result<Self, MoneyError> {
        if major < 0 || minor_part < 0 {
            return Err(MoneyError::InvalidAmount);
        }
        let Some(factor) = C::INFO.scale_factor() else {
            return if major == 0 && minor_part == 0 {
                Ok(Self::from_minor(0))
            } else {
                Err(MoneyError::Overflow)
            };
        };
        if minor_part >= factor {
            return Err(MoneyError::InvalidAmount);
        }
        let Some(scaled) = major.checked_mul(factor) else {
            return Err(MoneyError::Overflow);
        };
        let Some(combined) = scaled.checked_add(minor_part) else {
            return Err(MoneyError::Overflow);
        };
        let Some(signed) = (if negative {
            combined.checked_neg()
        } else {
            Some(combined)
        }) else {
            return Err(MoneyError::Overflow);
        };
        Ok(Self::from_minor(signed))
    }
}

impl<C: StaticCurrency> Money<C, Minor<i128>> {
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] when the operation does not fit.
    pub const fn zero() -> Self {
        Self::from_raw(0)
    }
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] when the operation does not fit.
    pub const fn from_minor(minor: i128) -> Self {
        Self::from_raw(minor)
    }

    /// # Errors
    ///
    /// Same as [`Currency::parse_minor_i128`](crate::Currency::parse_minor_i128).
    pub fn parse(amount: &str, round: Round) -> Result<Self, MoneyError> {
        crate::format::parse_i128(amount, u32::from(C::INFO.scale()), round).map(Self::from_minor)
    }

    #[cfg(feature = "alloc")]
    #[cfg_attr(docsrs, doc(cfg(feature = "alloc")))]
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] when the operation does not fit.
    pub fn format(&self) -> alloc::string::String {
        crate::format::format_scaled(self.minor(), u32::from(C::INFO.scale()))
    }

    #[must_use]
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] when the operation does not fit.
    pub const fn from_major(major: i64) -> Result<Self, MoneyError> {
        let Some(factor) = crate::pow10::pow10_i128(C::INFO.scale() as u32) else {
            return if major == 0 {
                Ok(Self::from_minor(0))
            } else {
                Err(MoneyError::Overflow)
            };
        };
        match (major as i128).checked_mul(factor) {
            Some(minor) => Ok(Self::from_minor(minor)),
            None => Err(MoneyError::Overflow),
        }
    }

    /// Empty input is zero in `C`.
    #[must_use]
    /// # Errors
    ///
    /// Returns [`MoneyError::CurrencyMismatch`] when an item's currency differs and [`MoneyError::Overflow`] when the sum does not fit.
    pub fn try_sum(iter: impl IntoIterator<Item = Self>) -> Result<Self, MoneyError> {
        let mut acc = Self::from_raw(0);
        for item in iter {
            acc = acc.checked_add(item)?;
        }
        Ok(acc)
    }
}

impl<C: StaticCurrency> FromStr for Money<C, Minor<i64>> {
    type Err = MoneyError;
    fn from_str(text: &str) -> Result<Self, MoneyError> {
        let amount = format::strip_code_prefix(text, C::INFO.code());
        C::INFO
            .parse(amount, Round::Unnecessary)
            .map(Self::from_minor)
    }
}

impl<C: StaticCurrency> FromStr for Money<C, Minor<i128>> {
    type Err = MoneyError;
    fn from_str(text: &str) -> Result<Self, MoneyError> {
        let amount = format::strip_code_prefix(text, C::INFO.code());
        format::parse_i128(amount, u32::from(C::INFO.scale()), Round::Unnecessary)
            .map(Self::from_minor)
    }
}

impl FromStr for AnyMoney<'_, Minor<i64>> {
    type Err = MoneyError;
    fn from_str(text: &str) -> Result<Self, MoneyError> {
        let (code, amount) = format::split_code_amount(text)?;
        let currency = *crate::currency::Currency::find(code)?;
        let minor = currency.parse(amount, Round::Unnecessary)?;
        Ok(Self::from_minor(currency, minor))
    }
}

impl FromStr for AnyMoney<'_, Minor<i128>> {
    type Err = MoneyError;
    fn from_str(text: &str) -> Result<Self, MoneyError> {
        let (code, amount) = format::split_code_amount(text)?;
        let currency = *crate::currency::Currency::find(code)?;
        let minor = format::parse_i128(amount, u32::from(currency.scale()), Round::Unnecessary)?;
        Ok(Self::from_minor_i128(currency, minor))
    }
}
