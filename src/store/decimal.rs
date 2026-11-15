//! `rust_decimal::Decimal` store. Scale lives in the decimal, not in the currency.
//!
//! `Eq`, `Hash`, and `Ord` use the decimal's coefficient and scale. [`Display`](core::fmt::Display)
//! formats with that scale, so `1.50` and `1.5` compare equal but may display differently.

#![allow(clippy::double_must_use)]

use core::fmt;
use core::iter::Sum;
use core::ops::{Add, AddAssign, Mul, MulAssign, Neg, Sub, SubAssign};
use core::str::FromStr;

use super::Store;
use super::sealed::Sealed;
use crate::currency::{CurrencyKind, StaticCurrency};
use crate::error::MoneyError;
use crate::format::{self, write_scaled};
use crate::money::{AnyMoney, Money};
use crate::round::Round;
use crate::scalar::ScalarFor;
use crate::store::{Fixed, Minor};
use rust_decimal::Decimal;

/// Optional decimal store. Sixteen bytes. Enable the `decimal` feature.
#[cfg_attr(docsrs, doc(cfg(feature = "decimal")))]
#[derive(Copy, Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct Dec;

impl Sealed for Dec {}

impl Store for Dec {
    type Raw = Decimal;
}

fn rem_dec(a: Decimal, b: Decimal) -> Result<Decimal, MoneyError> {
    if b.is_zero() {
        return Err(MoneyError::DivisionByZero);
    }
    a.checked_rem(b).ok_or(MoneyError::Overflow)
}

impl<C: CurrencyKind> Money<C, Dec> {
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] when the operation does not fit.
    pub fn decimal(self) -> Decimal {
        self.raw
    }
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] when the result does not fit.
    pub fn checked_add(self, rhs: Self) -> Result<Self, MoneyError> {
        self.raw
            .checked_add(rhs.raw)
            .map(Self::from_raw)
            .ok_or(MoneyError::Overflow)
    }
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] when the result does not fit.
    pub fn checked_sub(self, rhs: Self) -> Result<Self, MoneyError> {
        self.raw
            .checked_sub(rhs.raw)
            .map(Self::from_raw)
            .ok_or(MoneyError::Overflow)
    }
    /// Negation never fails for [`Dec`](crate::Dec): the coefficient is negated in place.
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] when the negation does not fit.
    pub fn checked_neg(self) -> Result<Self, MoneyError> {
        Ok(Self::from_raw(-self.raw))
    }
    /// # Errors
    ///
    /// Returns [`MoneyError::DivisionByZero`] when the divisor is zero.
    pub fn checked_rem(self, rhs: Self) -> Result<Self, MoneyError> {
        rem_dec(self.raw, rhs.raw).map(Self::from_raw)
    }
    pub fn is_zero(self) -> bool {
        self.raw.is_zero()
    }
    pub fn is_positive(self) -> bool {
        !self.raw.is_zero() && !self.raw.is_sign_negative()
    }
    pub fn is_negative(self) -> bool {
        !self.raw.is_zero() && self.raw.is_sign_negative()
    }
    /// Returns `-1`, `0`, or `1`.
    ///
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] when the operation does not fit.
    pub fn signum(self) -> i8 {
        if self.raw.is_zero() {
            0
        } else if self.raw.is_sign_negative() {
            -1
        } else {
            1
        }
    }
    #[must_use]
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] when the operation does not fit.
    pub fn abs(self) -> Result<Self, MoneyError> {
        Ok(Self::from_raw(self.raw.abs()))
    }
    pub fn min(self, other: Self) -> Self {
        if self.raw <= other.raw { self } else { other }
    }
    pub fn max(self, other: Self) -> Self {
        if self.raw >= other.raw { self } else { other }
    }
    /// # Panics
    ///
    /// Panics when `min` is greater than `max`.
    ///
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] when the operation does not fit.
    pub fn clamp(self, min: Self, max: Self) -> Self {
        assert!(min.raw <= max.raw, "clamp min greater than max");
        self.max(min).min(max)
    }
    #[inline]
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] or [`MoneyError::Inexact`] when the product does not fit or is not exact for the given [`Round`].
    pub fn checked_mul<S>(self, scalar: S, round: Round) -> Result<Self, MoneyError>
    where
        S: ScalarFor<Dec>,
    {
        S::mul(self.raw, scalar, round).map(Self::from_raw)
    }
    #[inline]
    /// # Errors
    ///
    /// Returns [`MoneyError::DivisionByZero`] when the divisor is zero, [`MoneyError::Inexact`] when the quotient is not exact for the given [`Round`], and [`MoneyError::Overflow`] when the result does not fit.
    pub fn checked_div<S>(self, scalar: S, round: Round) -> Result<Self, MoneyError>
    where
        S: ScalarFor<Dec>,
    {
        S::div(self.raw, scalar, round).map(Self::from_raw)
    }
    /// [`Self::checked_mul`] with [`Round::Unnecessary`].
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] or [`MoneyError::Inexact`] when the product is not exact.
    pub fn checked_mul_exact<S>(self, scalar: S) -> Result<Self, MoneyError>
    where
        S: ScalarFor<Dec>,
    {
        self.checked_mul(scalar, Round::Unnecessary)
    }
}

impl<C: StaticCurrency> fmt::Display for Money<C, Dec> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(C::INFO.code())?;
        f.write_str(" ")?;
        write_scaled(self.raw.mantissa(), self.raw.scale(), f)
    }
}

impl<'a> AnyMoney<'a, Dec> {
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] when the operation does not fit.
    pub const fn from_decimal(currency: crate::currency::Currency<'a>, raw: Decimal) -> Self {
        Self::new(currency, raw)
    }

    fn same(&self, other: &AnyMoney<'_, Dec>) -> Result<(), MoneyError> {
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
        Ok(Self {
            currency: self.currency,
            raw: -self.raw,
        })
    }
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] when the result does not fit.
    pub fn checked_add(&self, rhs: &AnyMoney<'_, Dec>) -> Result<Self, MoneyError> {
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
    pub fn checked_sub(&self, rhs: &AnyMoney<'_, Dec>) -> Result<Self, MoneyError> {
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
    pub fn checked_mul<S: ScalarFor<Dec>>(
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
    pub fn checked_div<S: ScalarFor<Dec>>(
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
    /// Returns [`MoneyError::Overflow`] or [`MoneyError::Inexact`] when the product is not exact.
    pub fn checked_mul_exact<S: ScalarFor<Dec>>(&self, scalar: S) -> Result<Self, MoneyError> {
        self.checked_mul(scalar, Round::Unnecessary)
    }
    /// # Errors
    ///
    /// Returns [`MoneyError::DivisionByZero`] when the divisor is zero.
    pub fn checked_rem(&self, rhs: &AnyMoney<'_, Dec>) -> Result<Self, MoneyError> {
        self.same(rhs)?;
        rem_dec(self.raw, rhs.raw).map(|raw| Self {
            currency: self.currency,
            raw,
        })
    }

    /// Every item must match `currency`. An empty iterator is zero in that currency.
    ///
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] or [`MoneyError::CurrencyMismatch`] when the
    /// sum does not fit or a currency differs.
    pub fn checked_sum<'b>(
        currency: crate::currency::Currency<'a>,
        iter: impl IntoIterator<Item = AnyMoney<'b, Dec>>,
    ) -> Result<Self, MoneyError> {
        let mut acc = Decimal::ZERO;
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
        iter: impl IntoIterator<Item = AnyMoney<'b, Dec>>,
    ) -> Result<Self, MoneyError> {
        Self::checked_sum(currency, iter)
    }
}

impl fmt::Display for AnyMoney<'_, Dec> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.currency.code())?;
        f.write_str(" ")?;
        write_scaled(self.raw.mantissa(), self.raw.scale(), f)
    }
}

impl<C: CurrencyKind> Add for Money<C, Dec> {
    type Output = Self;
    /// # Panics
    ///
    /// Panics on overflow (same as `checked_add`).
    fn add(self, rhs: Self) -> Self {
        self.checked_add(rhs).expect("money addition overflowed")
    }
}

impl<C: CurrencyKind> Sub for Money<C, Dec> {
    type Output = Self;
    /// # Panics
    ///
    /// Panics on overflow (same as `checked_sub`).
    fn sub(self, rhs: Self) -> Self {
        self.checked_sub(rhs).expect("money subtraction overflowed")
    }
}

impl<C: CurrencyKind> Neg for Money<C, Dec> {
    type Output = Self;
    /// # Panics
    ///
    /// Panics on overflow (same as `checked_neg`).
    fn neg(self) -> Self {
        self.checked_neg().expect("money negation overflowed")
    }
}

// `*` is the exact product. It panics when that product's coefficient does not
// fit in 96 bits or its scale does not fit in 28 without dropping a nonzero
// digit. Callers who want a rounded result use `checked_mul`.
impl<C: CurrencyKind> Mul<i64> for Money<C, Dec> {
    type Output = Self;
    /// # Panics
    ///
    /// Panics when the product is not exact or does not fit.
    fn mul(self, rhs: i64) -> Self {
        crate::error::expect_mul_exact(self.checked_mul_exact(rhs))
    }
}

impl<C: CurrencyKind> Mul<Money<C, Dec>> for i64 {
    type Output = Money<C, Dec>;
    /// # Panics
    ///
    /// Panics when the product is not exact or does not fit.
    fn mul(self, rhs: Money<C, Dec>) -> Money<C, Dec> {
        crate::error::expect_mul_exact(rhs.checked_mul_exact(self))
    }
}

impl<C: CurrencyKind> Mul<Decimal> for Money<C, Dec> {
    type Output = Self;
    /// # Panics
    ///
    /// Panics when the product is not exact or does not fit.
    fn mul(self, rhs: Decimal) -> Self {
        crate::error::expect_mul_exact(self.checked_mul_exact(rhs))
    }
}

impl<C: CurrencyKind> Mul<Money<C, Dec>> for Decimal {
    type Output = Money<C, Dec>;
    /// # Panics
    ///
    /// Panics when the product is not exact or does not fit.
    fn mul(self, rhs: Money<C, Dec>) -> Money<C, Dec> {
        crate::error::expect_mul_exact(rhs.checked_mul_exact(self))
    }
}

impl<C: CurrencyKind> AddAssign for Money<C, Dec> {
    fn add_assign(&mut self, rhs: Self) {
        *self = *self + rhs;
    }
}

impl<C: CurrencyKind> SubAssign for Money<C, Dec> {
    fn sub_assign(&mut self, rhs: Self) {
        *self = *self - rhs;
    }
}

impl<C: CurrencyKind> MulAssign<i64> for Money<C, Dec> {
    fn mul_assign(&mut self, rhs: i64) {
        *self = *self * rhs;
    }
}

impl<C: StaticCurrency> Sum for Money<C, Dec> {
    /// # Panics
    ///
    /// Panics when any addition in the fold overflows (same as the `+` operator).
    fn sum<I: Iterator<Item = Self>>(iter: I) -> Self {
        iter.fold(Self::from_raw(Decimal::ZERO), |acc, item| acc + item)
    }
}

impl<C: StaticCurrency> Money<C, Dec> {
    pub fn from_decimal(raw: Decimal) -> Self {
        Self::from_raw(raw)
    }

    #[must_use]
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] when the operation does not fit.
    pub fn zero() -> Self {
        Self::from_decimal(Decimal::ZERO)
    }

    /// Whole major units at this currency's scale.
    ///
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] when major units do not fit.
    pub fn from_major(major: i64) -> Result<Self, MoneyError> {
        let minor = C::INFO.major_to_minor(major).ok_or(MoneyError::Overflow)?;
        let raw = crate::scalar::decimal_from_i128(
            i128::from(minor),
            u32::from(C::INFO.scale()),
            Round::Unnecessary,
        )?;
        Ok(Self::from_decimal(raw))
    }

    /// Parse into [`Dec`](crate::Dec).
    ///
    /// # Errors
    ///
    /// Same as [`Currency::parse_dec`](crate::Currency::parse_dec).
    pub fn parse(amount: &str, round: Round) -> Result<Self, MoneyError> {
        parse_decimal_amount(amount, round).map(Self::from_decimal)
    }

    #[cfg(feature = "alloc")]
    #[cfg_attr(docsrs, doc(cfg(feature = "alloc")))]
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] when the operation does not fit.
    pub fn format(&self) -> alloc::string::String {
        let dec = self.decimal();
        format::format_scaled(dec.mantissa(), dec.scale())
    }

    /// Empty input is zero in `C`.
    #[must_use]
    /// # Errors
    ///
    /// Returns [`MoneyError::CurrencyMismatch`] when an item's currency differs and [`MoneyError::Overflow`] when the sum does not fit.
    pub fn try_sum(iter: impl IntoIterator<Item = Self>) -> Result<Self, MoneyError> {
        let mut acc = Self::from_raw(Decimal::ZERO);
        for item in iter {
            acc = acc.checked_add(item)?;
        }
        Ok(acc)
    }
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] or [`MoneyError::Inexact`] when the conversion does not fit or is inexact for the given [`Round`].
    pub fn to_minor_i64(self, round: Round) -> Result<Money<C, Minor<i64>>, MoneyError> {
        let wide = decimal_to_int(self.raw, C::INFO.scale(), round)?;
        Ok(Money::from_raw(
            i64::try_from(wide).map_err(|_| MoneyError::Overflow)?,
        ))
    }

    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] or [`MoneyError::Inexact`] when the conversion does not fit or is inexact for the given [`Round`].
    pub fn to_minor_i128(self, round: Round) -> Result<Money<C, Minor<i128>>, MoneyError> {
        let raw = decimal_to_int(self.raw, C::INFO.scale(), round)?;
        Ok(Money::from_raw(raw))
    }

    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] or [`MoneyError::Inexact`] when the conversion
    /// does not fit or is inexact for the given [`Round`].
    pub fn to_fixed_i64<const SCALE: u8>(
        self,
        round: Round,
    ) -> Result<Money<C, Fixed<i64, SCALE>>, MoneyError> {
        let wide = decimal_to_int(self.raw, SCALE, round)?;
        Ok(Money::from_raw(
            i64::try_from(wide).map_err(|_| MoneyError::Overflow)?,
        ))
    }

    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] or [`MoneyError::Inexact`] when the conversion
    /// does not fit or is inexact for the given [`Round`].
    pub fn to_fixed_i128<const SCALE: u8>(
        self,
        round: Round,
    ) -> Result<Money<C, Fixed<i128, SCALE>>, MoneyError> {
        let raw = decimal_to_int(self.raw, SCALE, round)?;
        Ok(Money::from_raw(raw))
    }

    /// Fits the value into scale ≤ 28 and a 96-bit coefficient, rounding once when needed.
    ///
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] when the value does not fit,
    /// [`MoneyError::Inexact`] under [`Round::Unnecessary`] when rounding would
    /// drop a nonzero digit.
    pub fn to_dec(self, round: Round) -> Result<Money<C, Dec>, MoneyError> {
        crate::scalar::fit_decimal(self.raw, round).map(Self::from_decimal)
    }
}

impl<'a> AnyMoney<'a, Dec> {
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] or [`MoneyError::Inexact`] when the conversion does not fit or is inexact for the given [`Round`].
    pub fn to_minor_i64(&self, round: Round) -> Result<AnyMoney<'a, Minor<i64>>, MoneyError> {
        let wide = decimal_to_int(self.raw, self.currency.scale(), round)?;
        Ok(AnyMoney::new(
            self.currency,
            i64::try_from(wide).map_err(|_| MoneyError::Overflow)?,
        ))
    }

    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] or [`MoneyError::Inexact`] when the conversion does not fit or is inexact for the given [`Round`].
    pub fn to_minor_i128(&self, round: Round) -> Result<AnyMoney<'a, Minor<i128>>, MoneyError> {
        let raw = decimal_to_int(self.raw, self.currency.scale(), round)?;
        Ok(AnyMoney::new(self.currency, raw))
    }

    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] or [`MoneyError::Inexact`] when the conversion
    /// does not fit or is inexact for the given [`Round`].
    pub fn to_fixed_i64<const SCALE: u8>(
        &self,
        round: Round,
    ) -> Result<AnyMoney<'a, Fixed<i64, SCALE>>, MoneyError> {
        let wide = decimal_to_int(self.raw, SCALE, round)?;
        Ok(AnyMoney::new(
            self.currency,
            i64::try_from(wide).map_err(|_| MoneyError::Overflow)?,
        ))
    }

    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] or [`MoneyError::Inexact`] when the conversion
    /// does not fit or is inexact for the given [`Round`].
    pub fn to_fixed_i128<const SCALE: u8>(
        &self,
        round: Round,
    ) -> Result<AnyMoney<'a, Fixed<i128, SCALE>>, MoneyError> {
        let raw = decimal_to_int(self.raw, SCALE, round)?;
        Ok(AnyMoney::new(self.currency, raw))
    }

    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] when the value does not fit,
    /// [`MoneyError::Inexact`] under [`Round::Unnecessary`] when rounding would
    /// drop a nonzero digit.
    pub fn to_dec(&self, round: Round) -> Result<AnyMoney<'a, Dec>, MoneyError> {
        crate::scalar::fit_decimal(self.raw, round).map(|raw| AnyMoney::new(self.currency, raw))
    }
}

pub(crate) fn decimal_to_int(raw: Decimal, to_scale: u8, round: Round) -> Result<i128, MoneyError> {
    crate::cast::rescale_i128(raw.mantissa(), raw.scale(), u32::from(to_scale), round)
}

impl<C: StaticCurrency> FromStr for Money<C, Dec> {
    type Err = MoneyError;
    fn from_str(text: &str) -> Result<Self, MoneyError> {
        let amount = format::strip_code_prefix(text, C::INFO.code());
        parse_decimal_amount(amount, Round::Unnecessary).map(Self::from_decimal)
    }
}

impl FromStr for AnyMoney<'_, Dec> {
    type Err = MoneyError;
    fn from_str(text: &str) -> Result<Self, MoneyError> {
        let (code, amount) = format::split_code_amount(text)?;
        let currency = *crate::currency::Currency::find(code)?;
        parse_decimal_amount(amount, Round::Unnecessary)
            .map(|raw| Self::from_decimal(currency, raw))
    }
}

fn parse_decimal_amount(text: &str, round: Round) -> Result<Decimal, MoneyError> {
    crate::scalar::parse_decimal_text(text, round)
}
