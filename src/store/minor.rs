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
use crate::amount_display::AmountDisplay;
use crate::format::{self, display_amount_scaled};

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
            Some(raw) => Ok(Self::new_raw(raw)),
            None => Err(MoneyError::Overflow),
        }
    }
    #[must_use]
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] when the operation does not fit.
    pub const fn checked_sub(self, rhs: Self) -> Result<Self, MoneyError> {
        match self.raw.checked_sub(rhs.raw) {
            Some(raw) => Ok(Self::new_raw(raw)),
            None => Err(MoneyError::Overflow),
        }
    }
    #[must_use]
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] when the operation does not fit.
    pub const fn checked_neg(self) -> Result<Self, MoneyError> {
        match self.raw.checked_neg() {
            Some(raw) => Ok(Self::new_raw(raw)),
            None => Err(MoneyError::Overflow),
        }
    }
    #[must_use]
    /// # Errors
    ///
    /// Returns [`MoneyError::DivisionByZero`] when the divisor is zero.
    pub fn checked_rem(self, rhs: Self) -> Result<Self, MoneyError> {
        rem_i64(self.raw, rhs.raw).map(Self::new_raw)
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
    /// Returns `-1`, `0`, or `1` according to the sign of the minor count.
    pub fn signum(self) -> i8 {
        self.raw.signum() as i8
    }
    #[must_use]
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] when the operation does not fit.
    pub fn checked_abs(self) -> Result<Self, MoneyError> {
        self.raw
            .checked_abs()
            .map(Self::new_raw)
            .ok_or(MoneyError::Overflow)
    }
    #[must_use]
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] or [`MoneyError::Inexact`] when the product does not fit or is not exact for the given [`Round`].
    pub fn checked_mul<S>(self, scalar: S, round: Round) -> Result<Self, MoneyError>
    where
        S: ScalarFor<Minor<i64>>,
    {
        S::mul(self.raw, scalar, round).map(Self::new_raw)
    }
    #[must_use]
    /// # Errors
    ///
    /// Returns [`MoneyError::DivisionByZero`] when the divisor is zero, [`MoneyError::Inexact`] when the quotient is not exact for the given [`Round`], and [`MoneyError::Overflow`] when the result does not fit.
    pub fn checked_div<S>(self, scalar: S, round: Round) -> Result<Self, MoneyError>
    where
        S: ScalarFor<Minor<i64>>,
    {
        S::div(self.raw, scalar, round).map(Self::new_raw)
    }

    #[must_use]
    /// # Errors
    ///
    /// Returns [`MoneyError::SplitByZero`] when `N` is zero.
    pub fn split_array<const N: usize>(self) -> Result<[Self; N], MoneyError> {
        let mut raw = [0; N];
        split::split_i64(self.raw, &mut raw)?;
        Ok(raw.map(Self::new_raw))
    }
    /// # Errors
    ///
    /// Returns [`MoneyError::SplitByZero`] when `out` is empty.
    pub fn split_into(self, out: &mut [Self]) -> Result<(), MoneyError> {
        split::split_i64(self.raw, raw_slice_mut(out))
    }
    /// Distributes this amount across `out` by largest remainder using `weights`
    /// (one part per slot; `out.len()` must match `weights.len()`).
    ///
    /// On error, `out` may hold a partial or unspecified allocation.
    #[must_use]
    /// # Errors
    ///
    /// Returns [`MoneyError::EmptyAllocation`] when `weights` is empty,
    /// [`MoneyError::ZeroWeightSum`] when weights sum to zero, and
    /// [`MoneyError::Overflow`] when allocation does not fit.
    ///
    /// # Panics
    ///
    /// Panics when `weights.len()` does not match `out.len()`.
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
        Ok(raw.into_iter().map(Self::new_raw).collect())
    }
    #[cfg(feature = "alloc")]
    #[must_use]
    /// # Errors
    ///
    /// Returns [`MoneyError::EmptyAllocation`] when `weights` is empty,
    /// [`MoneyError::ZeroWeightSum`] when weights sum to zero, and
    /// [`MoneyError::Overflow`] when allocation does not fit.
    pub fn allocate_vec(self, weights: &[u32]) -> Result<alloc::vec::Vec<Self>, MoneyError> {
        let mut raw = alloc::vec![0; weights.len()];
        split::allocate_i64(self.raw, weights, &mut raw)?;
        Ok(raw.into_iter().map(Self::new_raw).collect())
    }
}

impl<C: StaticCurrency> fmt::Display for Money<C, Minor<i64>> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} ", C::INFO.code())?;
        fmt::Display::fmt(&self.display_amount(), f)
    }
}

impl<C: StaticCurrency> fmt::Display for AmountDisplay<&Money<C, Minor<i64>>> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        display_amount_scaled(i128::from(self.0.raw), u32::from(C::INFO.scale()), f)
    }
}

impl<'a> AnyMoney<'a, Minor<i64>> {
    /// Zero in `currency`.
    pub const fn zero(currency: crate::currency::Currency<'a>) -> Self {
        Self::from_raw(currency, 0)
    }

    pub const fn from_minor(currency: crate::currency::Currency<'a>, minor: i64) -> Self {
        Self::from_raw(currency, minor)
    }

    /// # Panics
    ///
    /// Panics when the scaled major does not fit in `i64` (same as [`Money::from_major`]).
    pub const fn from_major(currency: crate::currency::Currency<'a>, major: i64) -> Self {
        match currency.major_to_minor(major) {
            Some(minor) => Self::from_raw(currency, minor),
            None => panic!("money from_major overflowed"),
        }
    }

    /// Parses display text `CODE amount` for the given `currency` (case-sensitive code).
    ///
    /// # Errors
    ///
    /// Returns [`MoneyError::InvalidAmount`] for malformed text, a missing code tag, or bad spacing;
    /// [`MoneyError::CurrencyMismatch`] when the code does not match the expected currency.
    /// or extra spaces in the tag; [`MoneyError::Inexact`] when `round` is [`Round::Unnecessary`]
    /// and rounding would discard a nonzero digit; and [`MoneyError::Overflow`] when the result
    /// does not fit.
    pub fn parse(
        currency: crate::currency::Currency<'a>,
        text: &str,
        round: Round,
    ) -> Result<Self, MoneyError> {
        let Some((code, amount)) = text.split_once(' ') else {
            return Err(MoneyError::InvalidAmount);
        };
        if amount.is_empty() || amount.contains(' ') {
            return Err(MoneyError::InvalidAmount);
        }
        if code != currency.code() {
            return Err(MoneyError::CurrencyMismatch);
        }
        let minor = currency.parse(amount, round)?;
        Ok(Self::from_raw(currency, minor))
    }

    /// Parses tagged display text `CODE amount`, resolving the currency with [`Currency::find`](crate::Currency::find).
    ///
    /// [`Self::parse`] takes an explicit [`Currency`](crate::Currency); this method looks the code up in the
    /// registry (case-sensitive) and then parses the amount at the currency minor scale.
    ///
    /// # Errors
    ///
    /// Returns [`MoneyError::InvalidAmount`] for a missing tag, bad spacing, or malformed amount;
    /// [`MoneyError::InvalidCurrency`] when the code is not registered;
    /// [`MoneyError::ConflictingCurrency`] when the code is registered at conflicting scales;
    /// [`MoneyError::CurrencyMismatch`] when the tag does not match the resolved currency (should not occur
    /// after a successful `find`);
    /// plus [`MoneyError::Inexact`] and [`MoneyError::Overflow`] like [`Self::parse`].
    pub fn parse_registered(text: &str, round: Round) -> Result<Self, MoneyError> {
        let (code, _) = format::split_code_amount(text)?;
        let currency = *crate::currency::Currency::find(code)?;
        Self::parse(currency, text, round)
    }

    /// Parses a plain decimal amount with no currency code, rounded to the currency's minor scale.
    ///
    /// # Errors
    ///
    /// Returns [`MoneyError::InvalidAmount`] for malformed text,
    /// [`MoneyError::Inexact`] when `round` is [`Round::Unnecessary`] and rounding
    /// would discard a nonzero digit, and [`MoneyError::Overflow`] when the result
    /// does not fit.
    pub fn parse_amount(
        currency: crate::currency::Currency<'a>,
        amount: &str,
        round: Round,
    ) -> Result<Self, MoneyError> {
        let minor = currency.parse(amount, round)?;
        Ok(Self::from_raw(currency, minor))
    }

    /// Amount-only text at the currency's minor scale (see [`AmountDisplay`]).
    pub fn display_amount(&self) -> AmountDisplay<&Self> {
        AmountDisplay(self)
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
    /// Returns [`MoneyError::CurrencyMismatch`] when the currencies differ and
    /// [`MoneyError::Overflow`] when the result does not fit.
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
    /// Returns [`MoneyError::CurrencyMismatch`] when the currencies differ and
    /// [`MoneyError::Overflow`] when the result does not fit.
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
    /// Returns [`MoneyError::Overflow`] or [`MoneyError::Inexact`] when the product
    /// does not fit or is not exact for the given [`Round`].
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
    /// Returns [`MoneyError::DivisionByZero`] when the divisor is zero,
    /// [`MoneyError::Inexact`] when the quotient is not exact for the given [`Round`],
    /// and [`MoneyError::Overflow`] when the result does not fit.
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
    /// Returns [`MoneyError::CurrencyMismatch`] when the currencies differ and
    /// [`MoneyError::DivisionByZero`] when the divisor is zero.
    pub fn checked_rem(&self, rhs: &AnyMoney<'_, Minor<i64>>) -> Result<Self, MoneyError> {
        self.same(rhs)?;
        rem_i64(self.raw, rhs.raw).map(|raw| Self {
            currency: self.currency,
            raw,
        })
    }

    /// True when the minor count is zero.
    pub fn is_zero(&self) -> bool {
        self.raw == 0
    }
    /// True when the minor count is positive.
    pub fn is_positive(&self) -> bool {
        self.raw > 0
    }
    /// True when the minor count is negative.
    pub fn is_negative(&self) -> bool {
        self.raw < 0
    }
    /// Returns `-1`, `0`, or `1` according to the sign of the minor count.
    pub fn signum(&self) -> i8 {
        self.raw.signum() as i8
    }
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] when the operation does not fit.
    pub fn checked_abs(&self) -> Result<Self, MoneyError> {
        self.raw
            .checked_abs()
            .map(|raw| Self {
                currency: self.currency,
                raw,
            })
            .ok_or(MoneyError::Overflow)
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
    /// Distributes this amount across `out` by largest remainder using `weights`
    /// (one part per slot; `out.len()` must match `weights.len()`).
    ///
    /// On error, `out` may hold a partial or unspecified allocation.
    /// # Errors
    ///
    /// Returns [`MoneyError::EmptyAllocation`] when `weights` is empty,
    /// [`MoneyError::ZeroWeightSum`] when weights sum to zero, and
    /// [`MoneyError::Overflow`] when allocation does not fit.
    ///
    /// # Panics
    ///
    /// Panics when `weights.len()` does not match `out.len()`.
    pub fn allocate_into(&self, weights: &[u32], out: &mut [Self]) -> Result<(), MoneyError> {
        let currency = self.currency;
        let ptr = out.as_mut_ptr();
        split::allocate_i64_each(self.raw, weights, out.len(), |index, raw| {
            unsafe { ptr.add(index).write(Self { currency, raw }) };
            Ok(())
        })
    }

    #[cfg(feature = "alloc")]
    #[must_use]
    #[cfg_attr(docsrs, doc(cfg(feature = "alloc")))]
    /// # Errors
    ///
    /// Returns [`MoneyError::SplitByZero`] when `n` is zero.
    pub fn split_vec(&self, n: usize) -> Result<alloc::vec::Vec<Self>, MoneyError> {
        let mut raw = alloc::vec![0; n];
        split::split_i64(self.raw, &mut raw)?;
        let currency = self.currency;
        Ok(raw.into_iter().map(|raw| Self { currency, raw }).collect())
    }

    #[cfg(feature = "alloc")]
    #[must_use]
    #[cfg_attr(docsrs, doc(cfg(feature = "alloc")))]
    /// # Errors
    ///
    /// Returns [`MoneyError::EmptyAllocation`] when `weights` is empty,
    /// [`MoneyError::ZeroWeightSum`] when weights sum to zero, and
    /// [`MoneyError::Overflow`] when allocation does not fit.
    pub fn allocate_vec(
        &self,
        weights: &[u32],
    ) -> Result<alloc::vec::Vec<Self>, MoneyError> {
        let mut raw = alloc::vec![0; weights.len()];
        split::allocate_i64(self.raw, weights, &mut raw)?;
        let currency = self.currency;
        Ok(raw.into_iter().map(|raw| Self { currency, raw }).collect())
    }

    /// Every item must match `currency`. An empty iterator is zero in that currency.
    #[must_use]
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] or [`MoneyError::CurrencyMismatch`] when the
    /// sum does not fit or a currency differs.
    pub fn try_sum<'b>(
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
}

impl fmt::Display for AnyMoney<'_, Minor<i64>> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} ", self.currency.code())?;
        fmt::Display::fmt(&self.display_amount(), f)
    }
}

impl fmt::Display for AmountDisplay<&AnyMoney<'_, Minor<i64>>> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        display_amount_scaled(
            i128::from(self.0.raw),
            u32::from(self.0.currency.scale()),
            f,
        )
    }
}

impl<'a> Neg for AnyMoney<'a, Minor<i64>> {
    type Output = Self;
    /// # Panics
    ///
    /// Panics on overflow (same as `checked_neg`).
    fn neg(self) -> Self {
        Self::checked_neg(&self).expect("money negation overflowed")
    }
}

impl<'a> Mul<i64> for AnyMoney<'a, Minor<i64>> {
    type Output = Self;
    /// # Panics
    ///
    /// Panics when the product is not exact or does not fit.
    fn mul(self, rhs: i64) -> Self {
        crate::error::expect_mul_exact(self.checked_mul(rhs, Round::Unnecessary))
    }
}

impl<'a> Mul<AnyMoney<'a, Minor<i64>>> for i64 {
    type Output = AnyMoney<'a, Minor<i64>>;
    /// # Panics
    ///
    /// Panics when the product is not exact or does not fit.
    fn mul(self, rhs: AnyMoney<'a, Minor<i64>>) -> AnyMoney<'a, Minor<i64>> {
        crate::error::expect_mul_exact(rhs.checked_mul(self, Round::Unnecessary))
    }
}

impl<'a> MulAssign<i64> for AnyMoney<'a, Minor<i64>> {
    /// # Panics
    ///
    /// Panics when the product is not exact or does not fit (same as [`Mul`]).
    fn mul_assign(&mut self, rhs: i64) {
        *self = *self * rhs;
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
        crate::error::expect_mul_exact(self.checked_mul(rhs, Round::Unnecessary))
    }
}

impl<C: CurrencyKind> Mul<Money<C, Minor<i64>>> for i64 {
    type Output = Money<C, Minor<i64>>;
    /// # Panics
    ///
    /// Panics when the product is not exact or does not fit.
    fn mul(self, rhs: Money<C, Minor<i64>>) -> Money<C, Minor<i64>> {
        crate::error::expect_mul_exact(rhs.checked_mul(self, Round::Unnecessary))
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
    /// # Panics
    ///
    /// Panics when the product is not exact or does not fit (same as [`Mul`]).
    fn mul_assign(&mut self, rhs: i64) {
        *self = *self * rhs;
    }
}

impl<C: StaticCurrency> Sum for Money<C, Minor<i64>> {
    /// # Panics
    ///
    /// Panics when any addition in the fold overflows (same as the `+` operator).
    fn sum<I: Iterator<Item = Self>>(iter: I) -> Self {
        iter.fold(Self::new_raw(0), |acc, item| acc + item)
    }
}

impl<C: StaticCurrency> Money<C, Minor<i64>> {
    /// Widens to `Minor<i128>`.
    #[must_use]
    pub const fn to_minor_i128(self) -> Money<C, Minor<i128>> {
        Money::new_raw(self.raw as i128)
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
        Ok(Money::new_raw(wide))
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
        Ok(Money::new_raw(raw))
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
        Ok(Money::new_raw(raw))
    }

    /// Empty input is zero in `C`.
    #[must_use]
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] when the sum does not fit.
    pub fn try_sum(iter: impl IntoIterator<Item = Self>) -> Result<Self, MoneyError> {
        let mut acc = Self::new_raw(0);
        for item in iter {
            acc = acc.checked_add(item)?;
        }
        Ok(acc)
    }
}

impl<'a> AnyMoney<'a, Minor<i64>> {
    /// Widens to [`Minor<i128>`](crate::Minor).
    pub fn to_minor_i128(self) -> AnyMoney<'a, Minor<i128>> {
        AnyMoney::from_raw(self.currency, i128::from(self.raw))
    }

    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] or [`MoneyError::Inexact`] when the conversion
    /// does not fit or is inexact for the given [`Round`].
    pub fn to_fixed_i64<const SCALE: u8>(
        self,
        round: Round,
    ) -> Result<AnyMoney<'a, Fixed<i64, SCALE>>, MoneyError> {
        let wide = crate::cast::rescale_i64(
            self.raw,
            u32::from(self.currency.scale()),
            u32::from(SCALE),
            round,
        )?;
        Ok(AnyMoney::from_raw(self.currency, wide))
    }

    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] or [`MoneyError::Inexact`] when the conversion
    /// does not fit or is inexact for the given [`Round`].
    pub fn to_fixed_i128<const SCALE: u8>(
        self,
        round: Round,
    ) -> Result<AnyMoney<'a, Fixed<i128, SCALE>>, MoneyError> {
        let raw = crate::cast::rescale_i64_to_i128(
            self.raw,
            u32::from(self.currency.scale()),
            u32::from(SCALE),
            round,
        )?;
        Ok(AnyMoney::from_raw(self.currency, raw))
    }

    #[cfg(feature = "decimal")]
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] when the value does not fit,
    /// [`MoneyError::Inexact`] under [`Round::Unnecessary`] when rounding would
    /// drop a nonzero digit.
    pub fn to_dec(self, round: Round) -> Result<AnyMoney<'a, crate::store::Dec>, MoneyError> {
        let raw = crate::scalar::decimal_from_i128(
            i128::from(self.raw),
            u32::from(self.currency.scale()),
            round,
        )?;
        Ok(AnyMoney::from_raw(self.currency, raw))
    }
}

impl<C: CurrencyKind> Money<C, Minor<i128>> {
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] when the operation does not fit.
    pub const fn checked_add(self, rhs: Self) -> Result<Self, MoneyError> {
        match self.raw.checked_add(rhs.raw) {
            Some(raw) => Ok(Self::new_raw(raw)),
            None => Err(MoneyError::Overflow),
        }
    }
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] when the operation does not fit.
    pub const fn checked_sub(self, rhs: Self) -> Result<Self, MoneyError> {
        match self.raw.checked_sub(rhs.raw) {
            Some(raw) => Ok(Self::new_raw(raw)),
            None => Err(MoneyError::Overflow),
        }
    }
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] when the operation does not fit.
    pub const fn checked_neg(self) -> Result<Self, MoneyError> {
        match self.raw.checked_neg() {
            Some(raw) => Ok(Self::new_raw(raw)),
            None => Err(MoneyError::Overflow),
        }
    }
    /// # Errors
    ///
    /// Returns [`MoneyError::DivisionByZero`] when the divisor is zero.
    pub fn checked_rem(self, rhs: Self) -> Result<Self, MoneyError> {
        rem_i128(self.raw, rhs.raw).map(Self::new_raw)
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
    /// Returns `-1`, `0`, or `1` according to the sign of the minor count.
    pub fn signum(self) -> i8 {
        self.raw.signum() as i8
    }
    #[must_use]
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] when the operation does not fit.
    pub fn checked_abs(self) -> Result<Self, MoneyError> {
        self.raw
            .checked_abs()
            .map(Self::new_raw)
            .ok_or(MoneyError::Overflow)
    }
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] or [`MoneyError::Inexact`] when the product does not fit or is not exact for the given [`Round`].
    pub fn checked_mul<S>(self, scalar: S, round: Round) -> Result<Self, MoneyError>
    where
        S: ScalarFor<Minor<i128>>,
    {
        S::mul(self.raw, scalar, round).map(Self::new_raw)
    }
    /// # Errors
    ///
    /// Returns [`MoneyError::DivisionByZero`] when the divisor is zero, [`MoneyError::Inexact`] when the quotient is not exact for the given [`Round`], and [`MoneyError::Overflow`] when the result does not fit.
    pub fn checked_div<S>(self, scalar: S, round: Round) -> Result<Self, MoneyError>
    where
        S: ScalarFor<Minor<i128>>,
    {
        S::div(self.raw, scalar, round).map(Self::new_raw)
    }

    /// # Errors
    ///
    /// Returns [`MoneyError::SplitByZero`] when `N` is zero.
    pub fn split_array<const N: usize>(self) -> Result<[Self; N], MoneyError> {
        let mut raw = [0; N];
        split::split_i128(self.raw, &mut raw)?;
        Ok(raw.map(Self::new_raw))
    }
    /// # Errors
    ///
    /// Returns [`MoneyError::SplitByZero`] when `out` is empty.
    pub fn split_into(self, out: &mut [Self]) -> Result<(), MoneyError> {
        split::split_i128(self.raw, raw_slice_mut(out))
    }
    /// Distributes this amount across `out` by largest remainder using `weights`
    /// (one part per slot; `out.len()` must match `weights.len()`).
    ///
    /// On error, `out` may hold a partial or unspecified allocation.
    /// # Errors
    ///
    /// Returns [`MoneyError::EmptyAllocation`] when `weights` is empty,
    /// [`MoneyError::ZeroWeightSum`] when weights sum to zero, and
    /// [`MoneyError::Overflow`] when allocation does not fit.
    ///
    /// # Panics
    ///
    /// Panics when `weights.len()` does not match `out.len()`.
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
        Ok(raw.into_iter().map(Self::new_raw).collect())
    }
    #[cfg(feature = "alloc")]
    /// # Errors
    ///
    /// Returns [`MoneyError::EmptyAllocation`] when `weights` is empty,
    /// [`MoneyError::ZeroWeightSum`] when weights sum to zero, and
    /// [`MoneyError::Overflow`] when allocation does not fit.
    pub fn allocate_vec(self, weights: &[u32]) -> Result<alloc::vec::Vec<Self>, MoneyError> {
        let mut raw = alloc::vec![0; weights.len()];
        split::allocate_i128(self.raw, weights, &mut raw)?;
        Ok(raw.into_iter().map(Self::new_raw).collect())
    }
}

impl<C: StaticCurrency> fmt::Display for Money<C, Minor<i128>> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} ", C::INFO.code())?;
        fmt::Display::fmt(&self.display_amount(), f)
    }
}

impl<C: StaticCurrency> fmt::Display for AmountDisplay<&Money<C, Minor<i128>>> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        display_amount_scaled(self.0.raw, u32::from(C::INFO.scale()), f)
    }
}

impl<'a> AnyMoney<'a, Minor<i128>> {
    /// Zero in `currency`.
    pub const fn zero(currency: crate::currency::Currency<'a>) -> Self {
        Self::from_raw(currency, 0)
    }

    pub const fn from_minor(currency: crate::currency::Currency<'a>, minor: i64) -> Self {
        Self::from_raw(currency, minor as i128)
    }

    pub fn from_major(currency: crate::currency::Currency<'a>, major: i64) -> Self {
        let factor = crate::pow10::pow10_i128(currency.scale() as u32).unwrap();
        Self::from_raw(currency, (major as i128) * factor)
    }

    /// Parses display text `CODE amount` for the given `currency` (case-sensitive code).
    ///
    /// # Errors
    ///
    /// Returns [`MoneyError::InvalidAmount`] for malformed text, a missing code tag, or bad spacing;
    /// [`MoneyError::CurrencyMismatch`] when the code does not match the expected currency.
    /// or extra spaces in the tag; [`MoneyError::Inexact`] when `round` is [`Round::Unnecessary`]
    /// and rounding would discard a nonzero digit; and [`MoneyError::Overflow`] when the result
    /// does not fit.
    pub fn parse(
        currency: crate::currency::Currency<'a>,
        text: &str,
        round: Round,
    ) -> Result<Self, MoneyError> {
        let Some((code, amount)) = text.split_once(' ') else {
            return Err(MoneyError::InvalidAmount);
        };
        if amount.is_empty() || amount.contains(' ') {
            return Err(MoneyError::InvalidAmount);
        }
        if code != currency.code() {
            return Err(MoneyError::CurrencyMismatch);
        }
        let minor = currency.parse_minor_i128(amount, round)?;
        Ok(Self::from_raw(currency, minor))
    }

    /// Parses tagged display text `CODE amount`, resolving the currency with [`Currency::find`](crate::Currency::find).
    ///
    /// [`Self::parse`] takes an explicit [`Currency`](crate::Currency); this method looks the code up in the
    /// registry (case-sensitive) and then parses the amount at the currency minor scale.
    ///
    /// # Errors
    ///
    /// Returns [`MoneyError::InvalidAmount`] for a missing tag, bad spacing, or malformed amount;
    /// [`MoneyError::InvalidCurrency`] when the code is not registered;
    /// [`MoneyError::ConflictingCurrency`] when the code is registered at conflicting scales;
    /// plus [`MoneyError::Inexact`] and [`MoneyError::Overflow`] like [`Self::parse`].
    pub fn parse_registered(text: &str, round: Round) -> Result<Self, MoneyError> {
        let (code, _) = format::split_code_amount(text)?;
        let currency = *crate::currency::Currency::find(code)?;
        Self::parse(currency, text, round)
    }

    /// Parses a plain decimal amount with no currency code, rounded to the currency's minor scale.
    ///
    /// # Errors
    ///
    /// Returns [`MoneyError::InvalidAmount`] for malformed text,
    /// [`MoneyError::Inexact`] when `round` is [`Round::Unnecessary`] and rounding
    /// would discard a nonzero digit, and [`MoneyError::Overflow`] when the result
    /// does not fit.
    pub fn parse_amount(
        currency: crate::currency::Currency<'a>,
        amount: &str,
        round: Round,
    ) -> Result<Self, MoneyError> {
        let minor = currency.parse_minor_i128(amount, round)?;
        Ok(Self::from_raw(currency, minor))
    }

    /// Amount-only text at the currency's minor scale (see [`AmountDisplay`]).
    pub fn display_amount(&self) -> AmountDisplay<&Self> {
        AmountDisplay(self)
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
    /// Returns [`MoneyError::CurrencyMismatch`] when the currencies differ and
    /// [`MoneyError::Overflow`] when the result does not fit.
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
    /// Returns [`MoneyError::CurrencyMismatch`] when the currencies differ and
    /// [`MoneyError::Overflow`] when the result does not fit.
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
    /// Returns [`MoneyError::Overflow`] or [`MoneyError::Inexact`] when the product
    /// does not fit or is not exact for the given [`Round`].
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
    /// Returns [`MoneyError::DivisionByZero`] when the divisor is zero,
    /// [`MoneyError::Inexact`] when the quotient is not exact for the given [`Round`],
    /// and [`MoneyError::Overflow`] when the result does not fit.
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
    /// Returns [`MoneyError::CurrencyMismatch`] when the currencies differ and
    /// [`MoneyError::DivisionByZero`] when the divisor is zero.
    pub fn checked_rem(&self, rhs: &AnyMoney<'_, Minor<i128>>) -> Result<Self, MoneyError> {
        self.same(rhs)?;
        rem_i128(self.raw, rhs.raw).map(|raw| Self {
            currency: self.currency,
            raw,
        })
    }

    /// True when the minor count is zero.
    pub fn is_zero(&self) -> bool {
        self.raw == 0
    }
    /// True when the minor count is positive.
    pub fn is_positive(&self) -> bool {
        self.raw > 0
    }
    /// True when the minor count is negative.
    pub fn is_negative(&self) -> bool {
        self.raw < 0
    }
    /// Returns `-1`, `0`, or `1` according to the sign of the minor count.
    pub fn signum(&self) -> i8 {
        self.raw.signum() as i8
    }
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] when the operation does not fit.
    pub fn checked_abs(&self) -> Result<Self, MoneyError> {
        self.raw
            .checked_abs()
            .map(|raw| Self {
                currency: self.currency,
                raw,
            })
            .ok_or(MoneyError::Overflow)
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
    /// Distributes this amount across `out` by largest remainder using `weights`
    /// (one part per slot; `out.len()` must match `weights.len()`).
    ///
    /// On error, `out` may hold a partial or unspecified allocation.
    /// # Errors
    ///
    /// Returns [`MoneyError::EmptyAllocation`] when `weights` is empty,
    /// [`MoneyError::ZeroWeightSum`] when weights sum to zero, and
    /// [`MoneyError::Overflow`] when allocation does not fit.
    ///
    /// # Panics
    ///
    /// Panics when `weights.len()` does not match `out.len()`.
    pub fn allocate_into(&self, weights: &[u32], out: &mut [Self]) -> Result<(), MoneyError> {
        let currency = self.currency;
        let ptr = out.as_mut_ptr();
        split::allocate_i128_each(self.raw, weights, out.len(), |index, raw| {
            unsafe { ptr.add(index).write(Self { currency, raw }) };
            Ok(())
        })
    }

    #[cfg(feature = "alloc")]
    #[must_use]
    #[cfg_attr(docsrs, doc(cfg(feature = "alloc")))]
    /// # Errors
    ///
    /// Returns [`MoneyError::SplitByZero`] when `n` is zero.
    pub fn split_vec(&self, n: usize) -> Result<alloc::vec::Vec<Self>, MoneyError> {
        let mut raw = alloc::vec![0; n];
        split::split_i128(self.raw, &mut raw)?;
        let currency = self.currency;
        Ok(raw.into_iter().map(|raw| Self { currency, raw }).collect())
    }

    #[cfg(feature = "alloc")]
    #[must_use]
    #[cfg_attr(docsrs, doc(cfg(feature = "alloc")))]
    /// # Errors
    ///
    /// Returns [`MoneyError::EmptyAllocation`] when `weights` is empty,
    /// [`MoneyError::ZeroWeightSum`] when weights sum to zero, and
    /// [`MoneyError::Overflow`] when allocation does not fit.
    pub fn allocate_vec(
        &self,
        weights: &[u32],
    ) -> Result<alloc::vec::Vec<Self>, MoneyError> {
        let mut raw = alloc::vec![0; weights.len()];
        split::allocate_i128(self.raw, weights, &mut raw)?;
        let currency = self.currency;
        Ok(raw.into_iter().map(|raw| Self { currency, raw }).collect())
    }

    /// Every item must match `currency`. An empty iterator is zero in that currency.
    #[must_use]
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] or [`MoneyError::CurrencyMismatch`] when the
    /// sum does not fit or a currency differs.
    pub fn try_sum<'b>(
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
}

impl fmt::Display for AnyMoney<'_, Minor<i128>> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} ", self.currency.code())?;
        fmt::Display::fmt(&self.display_amount(), f)
    }
}

impl fmt::Display for AmountDisplay<&AnyMoney<'_, Minor<i128>>> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        display_amount_scaled(self.0.raw, u32::from(self.0.currency.scale()), f)
    }
}

impl<'a> Neg for AnyMoney<'a, Minor<i128>> {
    type Output = Self;
    /// # Panics
    ///
    /// Panics on overflow (same as `checked_neg`).
    fn neg(self) -> Self {
        Self::checked_neg(&self).expect("money negation overflowed")
    }
}

impl<'a> Mul<i64> for AnyMoney<'a, Minor<i128>> {
    type Output = Self;
    /// # Panics
    ///
    /// Panics when the product is not exact or does not fit.
    fn mul(self, rhs: i64) -> Self {
        crate::error::expect_mul_exact(self.checked_mul(rhs, Round::Unnecessary))
    }
}

impl<'a> Mul<AnyMoney<'a, Minor<i128>>> for i64 {
    type Output = AnyMoney<'a, Minor<i128>>;
    /// # Panics
    ///
    /// Panics when the product is not exact or does not fit.
    fn mul(self, rhs: AnyMoney<'a, Minor<i128>>) -> AnyMoney<'a, Minor<i128>> {
        crate::error::expect_mul_exact(rhs.checked_mul(self, Round::Unnecessary))
    }
}

impl<'a> MulAssign<i64> for AnyMoney<'a, Minor<i128>> {
    /// # Panics
    ///
    /// Panics when the product is not exact or does not fit (same as [`Mul`]).
    fn mul_assign(&mut self, rhs: i64) {
        *self = *self * rhs;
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
        crate::error::expect_mul_exact(self.checked_mul(rhs, Round::Unnecessary))
    }
}

impl<C: CurrencyKind> Mul<Money<C, Minor<i128>>> for i64 {
    type Output = Money<C, Minor<i128>>;
    /// # Panics
    ///
    /// Panics when the product is not exact or does not fit.
    fn mul(self, rhs: Money<C, Minor<i128>>) -> Money<C, Minor<i128>> {
        crate::error::expect_mul_exact(rhs.checked_mul(self, Round::Unnecessary))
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
    /// # Panics
    ///
    /// Panics when the product is not exact or does not fit (same as [`Mul`]).
    fn mul_assign(&mut self, rhs: i64) {
        *self = *self * rhs;
    }
}

impl<C: StaticCurrency> Sum for Money<C, Minor<i128>> {
    /// # Panics
    ///
    /// Panics when any addition in the fold overflows (same as the `+` operator).
    fn sum<I: Iterator<Item = Self>>(iter: I) -> Self {
        iter.fold(Self::new_raw(0), |acc, item| acc + item)
    }
}

impl<C: StaticCurrency> Money<C, Minor<i128>> {
    /// Narrows to `Minor<i64>`.
    ///
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] when the value does not fit in `i64`.
    pub fn to_minor_i64(self) -> Result<Money<C, Minor<i64>>, MoneyError> {
        Ok(Money::new_raw(
            i64::try_from(self.raw).map_err(|_| MoneyError::Overflow)?,
        ))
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
        Ok(Money::new_raw(wide))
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
        Ok(Money::new_raw(raw))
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
        Ok(Money::new_raw(raw))
    }
}

impl<'a> AnyMoney<'a, Minor<i128>> {
    /// Narrows to [`Minor<i64>`](crate::Minor).
    ///
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] when the value does not fit in `i64`.
    pub fn to_minor_i64(self) -> Result<AnyMoney<'a, Minor<i64>>, MoneyError> {
        Ok(AnyMoney::from_raw(
            self.currency,
            i64::try_from(self.raw).map_err(|_| MoneyError::Overflow)?,
        ))
    }

    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] or [`MoneyError::Inexact`] when the conversion
    /// does not fit or is inexact for the given [`Round`].
    pub fn to_fixed_i64<const SCALE: u8>(
        self,
        round: Round,
    ) -> Result<AnyMoney<'a, Fixed<i64, SCALE>>, MoneyError> {
        let wide = i64::try_from(crate::cast::rescale_i128(
            self.raw,
            u32::from(self.currency.scale()),
            u32::from(SCALE),
            round,
        )?)
        .map_err(|_| MoneyError::Overflow)?;
        Ok(AnyMoney::from_raw(self.currency, wide))
    }

    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] or [`MoneyError::Inexact`] when the conversion
    /// does not fit or is inexact for the given [`Round`].
    pub fn to_fixed_i128<const SCALE: u8>(
        self,
        round: Round,
    ) -> Result<AnyMoney<'a, Fixed<i128, SCALE>>, MoneyError> {
        let raw = crate::cast::rescale_i128(
            self.raw,
            u32::from(self.currency.scale()),
            u32::from(SCALE),
            round,
        )?;
        Ok(AnyMoney::from_raw(self.currency, raw))
    }

    #[cfg(feature = "decimal")]
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] when the value does not fit,
    /// [`MoneyError::Inexact`] under [`Round::Unnecessary`] when rounding would
    /// drop a nonzero digit.
    pub fn to_dec(self, round: Round) -> Result<AnyMoney<'a, crate::store::Dec>, MoneyError> {
        let raw =
            crate::scalar::decimal_from_i128(self.raw, u32::from(self.currency.scale()), round)?;
        Ok(AnyMoney::from_raw(self.currency, raw))
    }
}

impl<C: StaticCurrency> Money<C, Minor<i64>> {
    /// Zero in `C`.
    pub const fn zero() -> Self {
        Self::new_raw(0)
    }
    pub const fn from_minor(minor: i64) -> Self {
        Self::new_raw(minor)
    }

    /// Parses display text `CODE amount` for `C` (case-sensitive code).
    ///
    /// # Errors
    ///
    /// Returns [`MoneyError::InvalidAmount`] for malformed text, a missing code tag, or bad spacing;
    /// [`MoneyError::CurrencyMismatch`] when the code does not match the expected currency.
    /// or extra spaces in the tag; [`MoneyError::Inexact`] when `round` is [`Round::Unnecessary`]
    /// and rounding would discard a nonzero digit; and [`MoneyError::Overflow`] when the result
    /// does not fit.
    pub fn parse(text: &str, round: Round) -> Result<Self, MoneyError> {
        let Some((code, amount)) = text.split_once(' ') else {
            return Err(MoneyError::InvalidAmount);
        };
        if amount.is_empty() || amount.contains(' ') {
            return Err(MoneyError::InvalidAmount);
        }
        if code != C::INFO.code() {
            return Err(MoneyError::CurrencyMismatch);
        }
        C::INFO.parse(amount, round).map(Self::from_minor)
    }

    /// Parses a plain decimal amount with no currency code, rounded to the currency's minor scale.
    ///
    /// # Errors
    ///
    /// Returns [`MoneyError::InvalidAmount`] for malformed text,
    /// [`MoneyError::Inexact`] when `round` is [`Round::Unnecessary`] and rounding
    /// would discard a nonzero digit, and [`MoneyError::Overflow`] when the result
    /// does not fit.
    pub fn parse_amount(amount: &str, round: Round) -> Result<Self, MoneyError> {
        C::INFO.parse(amount, round).map(Self::from_minor)
    }

    /// Amount-only text at the currency's minor scale (see [`AmountDisplay`]).
    pub fn display_amount(&self) -> AmountDisplay<&Self> {
        AmountDisplay(self)
    }

    /// # Panics
    ///
    /// Panics when the scaled major does not fit in `i64`.
    pub const fn from_major(major: i64) -> Self {
        match C::INFO.major_to_minor(major) {
            Some(minor) => Self::from_minor(minor),
            None => panic!("money from_major overflowed"),
        }
    }
}

impl<C: StaticCurrency> Money<C, Minor<i128>> {
    /// Zero in `C`.
    pub const fn zero() -> Self {
        Self::new_raw(0)
    }
    pub const fn from_minor(minor: i64) -> Self {
        Self::new_raw(minor as i128)
    }

    /// Parses display text `CODE amount` for `C` (case-sensitive code).
    ///
    /// # Errors
    ///
    /// Returns [`MoneyError::InvalidAmount`] for malformed text, a missing code tag, or bad spacing;
    /// [`MoneyError::CurrencyMismatch`] when the code does not match the expected currency.
    /// or extra spaces in the tag; [`MoneyError::Inexact`] when `round` is [`Round::Unnecessary`]
    /// and rounding would discard a nonzero digit; and [`MoneyError::Overflow`] when the result
    /// does not fit.
    pub fn parse(text: &str, round: Round) -> Result<Self, MoneyError> {
        let Some((code, amount)) = text.split_once(' ') else {
            return Err(MoneyError::InvalidAmount);
        };
        if amount.is_empty() || amount.contains(' ') {
            return Err(MoneyError::InvalidAmount);
        }
        if code != C::INFO.code() {
            return Err(MoneyError::CurrencyMismatch);
        }
        crate::format::parse_i128(amount, u32::from(C::INFO.scale()), round).map(Self::new_raw)
    }

    /// Parses a plain decimal amount with no currency code, rounded to the currency's minor scale.
    ///
    /// # Errors
    ///
    /// Returns [`MoneyError::InvalidAmount`] for malformed text,
    /// [`MoneyError::Inexact`] when `round` is [`Round::Unnecessary`] and rounding
    /// would discard a nonzero digit, and [`MoneyError::Overflow`] when the result
    /// does not fit.
    pub fn parse_amount(amount: &str, round: Round) -> Result<Self, MoneyError> {
        crate::format::parse_i128(amount, u32::from(C::INFO.scale()), round).map(Self::new_raw)
    }

    /// Amount-only text at the currency's minor scale (see [`AmountDisplay`]).
    pub fn display_amount(&self) -> AmountDisplay<&Self> {
        AmountDisplay(self)
    }

    pub const fn from_major(major: i64) -> Self {
        let factor = crate::pow10::pow10_i128(C::INFO.scale() as u32).unwrap();
        Self::new_raw((major as i128) * factor)
    }

    /// Empty input is zero in `C`.
    #[must_use]
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] when the sum does not fit.
    pub fn try_sum(iter: impl IntoIterator<Item = Self>) -> Result<Self, MoneyError> {
        let mut acc = Self::new_raw(0);
        for item in iter {
            acc = acc.checked_add(item)?;
        }
        Ok(acc)
    }
}

impl<C: StaticCurrency> FromStr for Money<C, Minor<i64>> {
    type Err = MoneyError;
    fn from_str(text: &str) -> Result<Self, MoneyError> {
        Self::parse(text, Round::Unnecessary)
    }
}

impl<C: StaticCurrency> FromStr for Money<C, Minor<i128>> {
    type Err = MoneyError;
    fn from_str(text: &str) -> Result<Self, MoneyError> {
        Self::parse(text, Round::Unnecessary)
    }
}

impl FromStr for AnyMoney<'_, Minor<i64>> {
    type Err = MoneyError;
    fn from_str(text: &str) -> Result<Self, MoneyError> {
        Self::parse_registered(text, Round::Unnecessary)
    }
}

impl FromStr for AnyMoney<'_, Minor<i128>> {
    type Err = MoneyError;
    fn from_str(text: &str) -> Result<Self, MoneyError> {
        Self::parse_registered(text, Round::Unnecessary)
    }
}

#[cfg(test)]
mod display_amount_tests {
    use super::*;
    use crate::format::write_display_to_buf;
    use crate::{define_currency, AnyMoney, Money};

    define_currency!(DaUsd, "DAUSD", 2);
    define_currency!(DaJpy, "DAJPY", 0);

    fn assert_show<T: fmt::Display>(expected: &str, value: T) {
        let mut buf = [0u8; 128];
        let len = write_display_to_buf(value, &mut buf);
        let got = unsafe { core::str::from_utf8_unchecked(&buf[..len]) };
        assert_eq!(got, expected);
    }

    #[test]
    fn minor_i64_money_display_amount() {
        let usd = Money::<DaUsd>::from_minor(1_999);
        assert_show("19.99", usd.display_amount());
        assert_show("-1.99", Money::<DaUsd>::from_minor(-199).display_amount());
        assert_show("0.00", Money::<DaUsd>::zero().display_amount());
        assert_show("-92233720368547758.08", Money::<DaUsd>::from_raw(i64::MIN).display_amount());
        let jpy = Money::<DaJpy>::from_minor(500);
        assert_show("500", jpy.display_amount());
    }

    #[test]
    fn minor_i64_any_display_amount() {
        let c = *DaUsd::INFO;
        let any = AnyMoney::<Minor<i64>>::from_minor(c, 1_999);
        assert_show("19.99", any.display_amount());
        let jpy = *DaJpy::INFO;
        assert_show(
            "500",
            AnyMoney::<Minor<i64>>::from_minor(jpy, 500).display_amount(),
        );
    }

    #[test]
    fn minor_i128_money_display_amount() {
        let usd = Money::<DaUsd, Minor<i128>>::from_minor(1_999);
        assert_show("19.99", usd.display_amount());
        assert_show(
            "-1701411834604692317316873037158841057.28",
            Money::<DaUsd, Minor<i128>>::from_raw(i128::MIN).display_amount(),
        );
    }

    #[test]
    fn minor_i128_any_display_amount() {
        let c = *DaUsd::INFO;
        let any = AnyMoney::<Minor<i128>>::from_raw(c, 1_999_i128);
        assert_show("19.99", any.display_amount());
        assert_show(
            "-1701411834604692317316873037158841057.28",
            AnyMoney::<Minor<i128>>::from_raw(c, i128::MIN).display_amount(),
        );
    }

    #[test]
    fn display_amount_honors_sign_plus_and_width() {
        let usd = Money::<DaUsd>::from_minor(100);
        assert_show("+1.00", format_args!("{:+}", usd.display_amount()));
        assert_show("0000001.00", format_args!("{:010}", usd.display_amount()));
        assert_show("1.00", format_args!("{:.0}", usd.display_amount()));
    }

    #[test]
    fn minor_i64_money_display() {
        assert_show("DAUSD 19.99", Money::<DaUsd>::from_minor(1_999));
        assert_show("DAUSD -0.05", Money::<DaUsd>::from_minor(-5));
        assert_show("DAUSD 0.00", Money::<DaUsd>::zero());
        assert_show(
            "DAUSD -92233720368547758.08",
            Money::<DaUsd>::from_raw(i64::MIN),
        );
        assert_show("DAJPY 500", Money::<DaJpy>::from_minor(500));
    }

    #[test]
    fn minor_i64_any_display() {
        let c = *DaUsd::INFO;
        assert_show("DAUSD 19.99", AnyMoney::<Minor<i64>>::from_minor(c, 1_999));
        assert_show("DAUSD -0.05", AnyMoney::<Minor<i64>>::from_minor(c, -5));
        let jpy = *DaJpy::INFO;
        assert_show("DAJPY 500", AnyMoney::<Minor<i64>>::from_minor(jpy, 500));
    }

    #[test]
    fn minor_i128_money_display() {
        assert_show("DAUSD 19.99", Money::<DaUsd, Minor<i128>>::from_minor(1_999));
        assert_show(
            "DAUSD -1701411834604692317316873037158841057.28",
            Money::<DaUsd, Minor<i128>>::from_raw(i128::MIN),
        );
    }

    #[test]
    fn minor_i128_any_display() {
        let c = *DaUsd::INFO;
        assert_show("DAUSD 19.99", AnyMoney::<Minor<i128>>::from_raw(c, 1_999_i128));
        assert_show(
            "DAUSD -1701411834604692317316873037158841057.28",
            AnyMoney::<Minor<i128>>::from_raw(c, i128::MIN),
        );
    }

    #[test]
    fn display_honors_sign_plus_and_width_on_amount_only() {
        let usd = Money::<DaUsd>::from_minor(100);
        assert_show("DAUSD +1.00", format_args!("{:+}", usd));
        assert_show("DAUSD 0000001.00", format_args!("{:010}", usd));
        assert_show("DAUSD 1.00", format_args!("{:.0}", usd));
    }
}

#[cfg(test)]
mod parse_tests {
    use super::*;
    use crate::{define_currency, AnyMoney, Money};

    define_currency!(DaUsd, "DAUSD", 2);

    #[test]
    fn parse_display_round_trip() {
        use crate::format::write_display_to_buf;
        let m = Money::<DaUsd>::from_minor(1_999);
        let mut buf = [0u8; 128];
        let len = write_display_to_buf(&m, &mut buf);
        let text = unsafe { core::str::from_utf8_unchecked(&buf[..len]) };
        assert_eq!(
            Money::<DaUsd>::parse(text, Round::Unnecessary).unwrap().raw(),
            m.raw()
        );
    }

    #[test]
    fn parse_rejects_bad_tags() {
        assert_eq!(
            Money::<DaUsd>::parse("19.99", Round::Unnecessary),
            Err(MoneyError::InvalidAmount)
        );
        assert_eq!(
            Money::<DaUsd>::parse("EUR 19.99", Round::Unnecessary),
            Err(MoneyError::CurrencyMismatch)
        );
        assert_eq!(
            Money::<DaUsd>::parse("dausd 19.99", Round::Unnecessary),
            Err(MoneyError::CurrencyMismatch)
        );
        let c = *DaUsd::INFO;
        assert_eq!(
            AnyMoney::<Minor<i64>>::parse(c, "19.99", Round::Unnecessary),
            Err(MoneyError::InvalidAmount)
        );
    }
}

#[cfg(test)]
mod parse_amount_tests {
    use super::*;
    use crate::format::write_display_to_buf;
    use crate::{define_currency, AnyMoney, Money};

    define_currency!(DaUsd, "DAUSD", 2);

    #[test]
    fn minor_parse_amount() {
        let c = *DaUsd::INFO;
        assert_eq!(
            Money::<DaUsd>::parse_amount("1.005", Round::HalfUp).unwrap().raw(),
            101
        );
        assert_eq!(
            Money::<DaUsd>::parse_amount("1.001", Round::Unnecessary),
            Err(MoneyError::Inexact)
        );
        assert_eq!(
            Money::<DaUsd>::parse_amount("USD 1.00", Round::Unnecessary),
            Err(MoneyError::InvalidAmount)
        );
        let m = Money::<DaUsd>::from_minor(1_999);
        let mut buf = [0u8; 128];
        let len = write_display_to_buf(m.display_amount(), &mut buf);
        let text = unsafe { core::str::from_utf8_unchecked(&buf[..len]) };
        assert_eq!(
            Money::<DaUsd>::parse_amount(text, Round::Unnecessary).unwrap().raw(),
            m.raw()
        );
        assert_eq!(
            AnyMoney::<Minor<i128>>::parse_amount(c, "19.99", Round::Unnecessary)
                .unwrap()
                .raw(),
            1_999_i128
        );
    }

    #[cfg(feature = "alloc")]
    #[test]
    fn minor_parse_amount_to_string() {
        use alloc::string::ToString;
        let m = Money::<DaUsd>::from_minor(100);
        assert_eq!(
            Money::<DaUsd>::parse_amount(&m.display_amount().to_string(), Round::Unnecessary)
                .unwrap()
                .raw(),
            m.raw()
        );
    }
}
