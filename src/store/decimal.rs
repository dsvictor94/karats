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
use crate::amount_display::AmountDisplay;
use crate::format::{self, display_amount_scaled};

use crate::money::{AnyMoney, Money};
use crate::round::Round;
use crate::scalar::ScalarFor;
use crate::store::{Fixed, Minor};
use rust_decimal::Decimal;

fn expect_money<T>(result: Result<T, MoneyError>) -> T {
    match result {
        Ok(value) => value,
        Err(MoneyError::Inexact) => panic!("money value is not exact"),
        Err(_) => panic!("money value overflowed"),
    }
}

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
    /// Returns [`MoneyError::Overflow`] when the result does not fit.
    pub fn checked_add(self, rhs: Self) -> Result<Self, MoneyError> {
        self.raw
            .checked_add(rhs.raw)
            .map(Self::new_raw)
            .ok_or(MoneyError::Overflow)
    }
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] when the result does not fit.
    pub fn checked_sub(self, rhs: Self) -> Result<Self, MoneyError> {
        self.raw
            .checked_sub(rhs.raw)
            .map(Self::new_raw)
            .ok_or(MoneyError::Overflow)
    }
    /// Negation never fails for [`Dec`](crate::Dec): the coefficient is negated in place.
    ///
    /// # Errors
    ///
    /// Never returns `Err`.
    pub fn checked_neg(self) -> Result<Self, MoneyError> {
        Ok(Self::new_raw(-self.raw))
    }
    /// # Errors
    ///
    /// Returns [`MoneyError::DivisionByZero`] when the divisor is zero.
    pub fn checked_rem(self, rhs: Self) -> Result<Self, MoneyError> {
        rem_dec(self.raw, rhs.raw).map(Self::new_raw)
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
    /// Never returns `Err`.
    pub fn checked_abs(self) -> Result<Self, MoneyError> {
        Ok(Self::new_raw(self.raw.abs()))
    }
    #[inline]
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] or [`MoneyError::Inexact`] when the product does not fit or is not exact for the given [`Round`].
    pub fn checked_mul<S>(self, scalar: S, round: Round) -> Result<Self, MoneyError>
    where
        S: ScalarFor<Dec>,
    {
        S::mul(self.raw, scalar, round).map(Self::new_raw)
    }
    #[inline]
    /// # Errors
    ///
    /// Returns [`MoneyError::DivisionByZero`] when the divisor is zero, [`MoneyError::Inexact`] when the quotient is not exact for the given [`Round`], and [`MoneyError::Overflow`] when the result does not fit.
    pub fn checked_div<S>(self, scalar: S, round: Round) -> Result<Self, MoneyError>
    where
        S: ScalarFor<Dec>,
    {
        S::div(self.raw, scalar, round).map(Self::new_raw)
    }
}

impl<C: StaticCurrency> fmt::Display for Money<C, Dec> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} ", C::INFO.code())?;
        fmt::Display::fmt(&self.display_amount(), f)
    }
}

impl<C: StaticCurrency> fmt::Display for AmountDisplay<&Money<C, Dec>> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        display_amount_scaled(self.0.raw.mantissa(), self.0.raw.scale(), f)
    }
}

impl<'a> AnyMoney<'a, Dec> {
    /// Zero in `currency`.
    pub const fn zero(currency: crate::currency::Currency<'a>) -> Self {
        Self::from_raw(currency, Decimal::ZERO)
    }

    /// Whole major units (no currency scale).
    pub fn from_major(currency: crate::currency::Currency<'a>, major: i64) -> Self {
        Self::from_raw(currency, Decimal::from(major))
    }

    pub fn from_minor(currency: crate::currency::Currency<'a>, minor: i64) -> Self {
        let raw = expect_money(crate::scalar::decimal_from_i128(
            i128::from(minor),
            u32::from(currency.scale()),
            Round::Unnecessary,
        ));
        Self::from_raw(currency, raw)
    }

    /// # Errors
    ///
    /// Returns [`MoneyError::InvalidAmount`] when the text is malformed,
    /// [`MoneyError::Overflow`] when the integer part overflows or the rounded
    /// value does not fit, and [`MoneyError::Inexact`] under [`Round::Unnecessary`]
    /// when rounding would be required.
    pub fn parse(
        currency: crate::currency::Currency<'a>,
        amount: &str,
        round: Round,
    ) -> Result<Self, MoneyError> {
        parse_decimal_amount(amount, round).map(|raw| Self::from_raw(currency, raw))
    }

    /// Parse amount-only text (inverse of [`display_amount`](Self::display_amount)).
    ///
    /// # Errors
    ///
    /// Returns [`MoneyError::InvalidAmount`] for malformed text or a leading currency code,
    /// [`MoneyError::Overflow`] when the integer part overflows or the rounded
    /// value does not fit, and [`MoneyError::Inexact`] under [`Round::Unnecessary`]
    /// when rounding would be required.
    ///
    /// ```
    /// use karats::{AnyMoney, Currency, Dec, Round};
    /// let usd = Currency::new("USD", 2).unwrap();
    /// let m = AnyMoney::<Dec>::parse_amount(usd, "19.99", Round::Unnecessary).unwrap();
    /// assert_eq!(m.raw().mantissa(), 1_999);
    /// assert_eq!(m.raw().scale(), 2);
    /// ```
    pub fn parse_amount(
        currency: crate::currency::Currency<'a>,
        amount: &str,
        round: Round,
    ) -> Result<Self, MoneyError> {
        let amount = format::amount_text_without_code(amount, currency.code())?;
        parse_decimal_amount(amount, round).map(|raw| Self::from_raw(currency, raw))
    }

    /// Amount-only text at the decimal's stored scale (see [`AmountDisplay`]).
    pub fn display_amount(&self) -> AmountDisplay<&Self> {
        AmountDisplay(self)
    }

    fn same(&self, other: &AnyMoney<'_, Dec>) -> Result<(), MoneyError> {
        if self.currency == other.currency {
            Ok(())
        } else {
            Err(MoneyError::CurrencyMismatch)
        }
    }
    /// Negation never fails for [`Dec`](crate::Dec).
    ///
    /// # Errors
    ///
    /// Never returns `Err`.
    pub fn checked_neg(&self) -> Result<Self, MoneyError> {
        Ok(Self {
            currency: self.currency,
            raw: -self.raw,
        })
    }
    /// # Errors
    ///
    /// Returns [`MoneyError::CurrencyMismatch`] when the currencies differ and
    /// [`MoneyError::Overflow`] when the result does not fit.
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
    /// Returns [`MoneyError::CurrencyMismatch`] when the currencies differ and
    /// [`MoneyError::Overflow`] when the result does not fit.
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
    /// Returns [`MoneyError::Overflow`] or [`MoneyError::Inexact`] when the product
    /// does not fit or is not exact for the given [`Round`].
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
    /// Returns [`MoneyError::DivisionByZero`] when the divisor is zero,
    /// [`MoneyError::Inexact`] when the quotient is not exact for the given [`Round`],
    /// and [`MoneyError::Overflow`] when the result does not fit.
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
    /// Returns [`MoneyError::CurrencyMismatch`] when the currencies differ and
    /// [`MoneyError::DivisionByZero`] when the divisor is zero.
    pub fn checked_rem(&self, rhs: &AnyMoney<'_, Dec>) -> Result<Self, MoneyError> {
        self.same(rhs)?;
        rem_dec(self.raw, rhs.raw).map(|raw| Self {
            currency: self.currency,
            raw,
        })
    }

    /// True when the decimal value is zero.
    pub fn is_zero(&self) -> bool {
        self.raw.is_zero()
    }
    /// True when the decimal value is positive.
    pub fn is_positive(&self) -> bool {
        !self.raw.is_zero() && !self.raw.is_sign_negative()
    }
    /// True when the decimal value is negative.
    pub fn is_negative(&self) -> bool {
        !self.raw.is_zero() && self.raw.is_sign_negative()
    }
    /// Returns `-1`, `0`, or `1`.
    pub fn signum(&self) -> i8 {
        if self.raw.is_zero() {
            0
        } else if self.raw.is_sign_negative() {
            -1
        } else {
            1
        }
    }
    /// # Errors
    ///
    /// Never returns `Err`.
    pub fn checked_abs(&self) -> Result<Self, MoneyError> {
        Ok(Self {
            currency: self.currency,
            raw: self.raw.abs(),
        })
    }
    /// Every item must match `currency`. An empty iterator is zero in that currency.
    ///
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] or [`MoneyError::CurrencyMismatch`] when the
    /// sum does not fit or a currency differs.
    pub fn try_sum<'b>(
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
}

impl fmt::Display for AnyMoney<'_, Dec> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} ", self.currency.code())?;
        fmt::Display::fmt(&self.display_amount(), f)
    }
}

impl fmt::Display for AmountDisplay<&AnyMoney<'_, Dec>> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        display_amount_scaled(self.0.raw.mantissa(), self.0.raw.scale(), f)
    }
}

impl<'a> Neg for AnyMoney<'a, Dec> {
    type Output = Self;
    /// # Panics
    ///
    /// Never panics (same as `checked_neg`).
    fn neg(self) -> Self {
        Self::checked_neg(&self).expect("decimal negation")
    }
}

// `*` is the exact product. It panics when that product's coefficient does not
// fit in 96 bits or its scale does not fit in 28 without dropping a nonzero
// digit. Callers who want a rounded result use `checked_mul`.
impl<'a> Mul<i64> for AnyMoney<'a, Dec> {
    type Output = Self;
    /// # Panics
    ///
    /// Panics when the product is not exact or does not fit.
    fn mul(self, rhs: i64) -> Self {
        crate::error::expect_mul_exact(self.checked_mul(rhs, Round::Unnecessary))
    }
}

impl<'a> Mul<AnyMoney<'a, Dec>> for i64 {
    type Output = AnyMoney<'a, Dec>;
    /// # Panics
    ///
    /// Panics when the product is not exact or does not fit.
    fn mul(self, rhs: AnyMoney<'a, Dec>) -> AnyMoney<'a, Dec> {
        crate::error::expect_mul_exact(rhs.checked_mul(self, Round::Unnecessary))
    }
}

impl<'a> Mul<Decimal> for AnyMoney<'a, Dec> {
    type Output = Self;
    /// # Panics
    ///
    /// Panics when the product is not exact or does not fit.
    fn mul(self, rhs: Decimal) -> Self {
        crate::error::expect_mul_exact(self.checked_mul(rhs, Round::Unnecessary))
    }
}

impl<'a> Mul<AnyMoney<'a, Dec>> for Decimal {
    type Output = AnyMoney<'a, Dec>;
    /// # Panics
    ///
    /// Panics when the product is not exact or does not fit.
    fn mul(self, rhs: AnyMoney<'a, Dec>) -> AnyMoney<'a, Dec> {
        crate::error::expect_mul_exact(rhs.checked_mul(self, Round::Unnecessary))
    }
}

impl<'a> MulAssign<i64> for AnyMoney<'a, Dec> {
    /// # Panics
    ///
    /// Panics when the product is not exact or does not fit (same as [`Mul`]).
    fn mul_assign(&mut self, rhs: i64) {
        *self = *self * rhs;
    }
}

impl<'a> MulAssign<Decimal> for AnyMoney<'a, Dec> {
    /// # Panics
    ///
    /// Panics when the product is not exact or does not fit (same as [`Mul`]).
    fn mul_assign(&mut self, rhs: Decimal) {
        *self = *self * rhs;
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
        crate::error::expect_mul_exact(self.checked_mul(rhs, Round::Unnecessary))
    }
}

impl<C: CurrencyKind> Mul<Money<C, Dec>> for i64 {
    type Output = Money<C, Dec>;
    /// # Panics
    ///
    /// Panics when the product is not exact or does not fit.
    fn mul(self, rhs: Money<C, Dec>) -> Money<C, Dec> {
        crate::error::expect_mul_exact(rhs.checked_mul(self, Round::Unnecessary))
    }
}

impl<C: CurrencyKind> Mul<Decimal> for Money<C, Dec> {
    type Output = Self;
    /// # Panics
    ///
    /// Panics when the product is not exact or does not fit.
    fn mul(self, rhs: Decimal) -> Self {
        crate::error::expect_mul_exact(self.checked_mul(rhs, Round::Unnecessary))
    }
}

impl<C: CurrencyKind> Mul<Money<C, Dec>> for Decimal {
    type Output = Money<C, Dec>;
    /// # Panics
    ///
    /// Panics when the product is not exact or does not fit.
    fn mul(self, rhs: Money<C, Dec>) -> Money<C, Dec> {
        crate::error::expect_mul_exact(rhs.checked_mul(self, Round::Unnecessary))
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
    /// # Panics
    ///
    /// Panics when the product is not exact or does not fit (same as [`Mul`]).
    fn mul_assign(&mut self, rhs: i64) {
        *self = *self * rhs;
    }
}

impl<C: CurrencyKind> MulAssign<Decimal> for Money<C, Dec> {
    /// # Panics
    ///
    /// Panics when the product is not exact or does not fit (same as [`Mul`]).
    fn mul_assign(&mut self, rhs: Decimal) {
        *self = *self * rhs;
    }
}

impl<C: StaticCurrency> Sum for Money<C, Dec> {
    /// # Panics
    ///
    /// Panics when any addition in the fold overflows (same as the `+` operator).
    fn sum<I: Iterator<Item = Self>>(iter: I) -> Self {
        iter.fold(Self::new_raw(Decimal::ZERO), |acc, item| acc + item)
    }
}

impl<C: StaticCurrency> Money<C, Dec> {
    /// Zero in `C`.
    #[must_use]
    pub const fn zero() -> Self {
        Self::new_raw(Decimal::ZERO)
    }

    /// Whole major units (no currency scale).
    pub fn from_major(major: i64) -> Self {
        Self::new_raw(Decimal::from(major))
    }

    pub fn from_minor(minor: i64) -> Self {
        let raw = expect_money(crate::scalar::decimal_from_i128(
            i128::from(minor),
            u32::from(C::INFO.scale()),
            Round::Unnecessary,
        ));
        Self::new_raw(raw)
    }

    /// Parse into [`Dec`](crate::Dec).
    ///
    /// # Errors
    ///
    /// Returns [`MoneyError::InvalidAmount`] when the text is malformed,
    /// [`MoneyError::Overflow`] when the integer part overflows or the rounded
    /// value does not fit, and [`MoneyError::Inexact`] under [`Round::Unnecessary`]
    /// when rounding would be required.
    pub fn parse(amount: &str, round: Round) -> Result<Self, MoneyError> {
        parse_decimal_amount(amount, round).map(Self::new_raw)
    }

    /// Parse amount-only text (inverse of [`display_amount`](Self::display_amount)).
    ///
    /// # Errors
    ///
    /// Returns [`MoneyError::InvalidAmount`] for malformed text or a leading currency code,
    /// [`MoneyError::Overflow`] when the integer part overflows or the rounded
    /// value does not fit, and [`MoneyError::Inexact`] under [`Round::Unnecessary`]
    /// when rounding would be required.
    ///
    /// ```
    /// use karats::{define_currency, Dec, Money, Round};
    /// define_currency!(DocUsd, "DUS5", 2);
    /// let m = Money::<DocUsd, Dec>::parse_amount("19.99", Round::Unnecessary).unwrap();
    /// assert_eq!(m.raw().mantissa(), 1_999);
    /// assert_eq!(m.raw().scale(), 2);
    /// ```
    pub fn parse_amount(amount: &str, round: Round) -> Result<Self, MoneyError> {
        let amount = format::amount_text_without_code(amount, C::INFO.code())?;
        parse_decimal_amount(amount, round).map(Self::new_raw)
    }

    /// Amount-only text at the decimal's stored scale (see [`AmountDisplay`]).
    pub fn display_amount(&self) -> AmountDisplay<&Self> {
        AmountDisplay(self)
    }

    /// Empty input is zero in `C`.
    #[must_use]
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] when the sum does not fit.
    pub fn try_sum(iter: impl IntoIterator<Item = Self>) -> Result<Self, MoneyError> {
        let mut acc = Self::new_raw(Decimal::ZERO);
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
        Ok(Money::new_raw(
            i64::try_from(wide).map_err(|_| MoneyError::Overflow)?,
        ))
    }

    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] or [`MoneyError::Inexact`] when the conversion does not fit or is inexact for the given [`Round`].
    pub fn to_minor_i128(self, round: Round) -> Result<Money<C, Minor<i128>>, MoneyError> {
        let raw = decimal_to_int(self.raw, C::INFO.scale(), round)?;
        Ok(Money::new_raw(raw))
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
        Ok(Money::new_raw(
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
        Ok(Money::new_raw(raw))
    }
}

impl<'a> AnyMoney<'a, Dec> {
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] or [`MoneyError::Inexact`] when the conversion does not fit or is inexact for the given [`Round`].
    pub fn to_minor_i64(self, round: Round) -> Result<AnyMoney<'a, Minor<i64>>, MoneyError> {
        let wide = decimal_to_int(self.raw, self.currency.scale(), round)?;
        Ok(AnyMoney::from_raw(
            self.currency,
            i64::try_from(wide).map_err(|_| MoneyError::Overflow)?,
        ))
    }

    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] or [`MoneyError::Inexact`] when the conversion does not fit or is inexact for the given [`Round`].
    pub fn to_minor_i128(self, round: Round) -> Result<AnyMoney<'a, Minor<i128>>, MoneyError> {
        let raw = decimal_to_int(self.raw, self.currency.scale(), round)?;
        Ok(AnyMoney::from_raw(self.currency, raw))
    }

    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] or [`MoneyError::Inexact`] when the conversion
    /// does not fit or is inexact for the given [`Round`].
    pub fn to_fixed_i64<const SCALE: u8>(
        self,
        round: Round,
    ) -> Result<AnyMoney<'a, Fixed<i64, SCALE>>, MoneyError> {
        let wide = decimal_to_int(self.raw, SCALE, round)?;
        Ok(AnyMoney::from_raw(
            self.currency,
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
    ) -> Result<AnyMoney<'a, Fixed<i128, SCALE>>, MoneyError> {
        let raw = decimal_to_int(self.raw, SCALE, round)?;
        Ok(AnyMoney::from_raw(self.currency, raw))
    }
}

pub(crate) fn decimal_to_int(raw: Decimal, to_scale: u8, round: Round) -> Result<i128, MoneyError> {
    crate::cast::rescale_i128(raw.mantissa(), raw.scale(), u32::from(to_scale), round)
}

impl<C: StaticCurrency> FromStr for Money<C, Dec> {
    type Err = MoneyError;
    fn from_str(text: &str) -> Result<Self, MoneyError> {
        let amount = format::strip_code_prefix(text, C::INFO.code());
        parse_decimal_amount(amount, Round::Unnecessary).map(Self::new_raw)
    }
}

impl FromStr for AnyMoney<'_, Dec> {
    type Err = MoneyError;
    fn from_str(text: &str) -> Result<Self, MoneyError> {
        let (code, amount) = format::split_code_amount(text)?;
        let currency = *crate::currency::Currency::find(code)?;
        parse_decimal_amount(amount, Round::Unnecessary).map(|raw| Self::from_raw(currency, raw))
    }
}

fn parse_decimal_amount(text: &str, round: Round) -> Result<Decimal, MoneyError> {
    crate::scalar::parse_decimal_text(text, round)
}

#[cfg(test)]
mod display_amount_tests {
    use super::*;
    use crate::format::write_display_to_buf;
    use crate::{define_currency, AnyMoney, Money};

    define_currency!(DaUsd, "DAUSX", 2);

    fn assert_show<T: fmt::Display>(expected: &str, value: T) {
        let mut buf = [0u8; 128];
        let len = write_display_to_buf(value, &mut buf);
        let got = unsafe { core::str::from_utf8_unchecked(&buf[..len]) };
        assert_eq!(got, expected);
    }

    #[test]
    fn dec_money_display_amount() {
        let one_five = Money::<DaUsd, Dec>::from_raw(Decimal::new(15, 1));
        let one_fifty = Money::<DaUsd, Dec>::from_raw(Decimal::new(150, 2));
        assert_show("1.5", one_five.display_amount());
        assert_show("1.50", one_fifty.display_amount());
        assert_show("0", Money::<DaUsd, Dec>::zero().display_amount());
        assert_show(
            "42",
            Money::<DaUsd, Dec>::from_raw(Decimal::new(42, 0)).display_amount(),
        );
        assert_show(
            "-0.05",
            Money::<DaUsd, Dec>::from_raw(Decimal::new(-5, 2)).display_amount(),
        );
    }

    #[test]
    fn dec_any_display_amount() {
        let c = *DaUsd::INFO;
        let any = AnyMoney::<Dec>::from_raw(c, Decimal::new(-125, 2));
        assert_show("-1.25", any.display_amount());
    }

    #[test]
    fn dec_display_amount_honors_sign_plus_and_width() {
        let m = Money::<DaUsd, Dec>::from_raw(Decimal::new(100, 2));
        assert_show("+1.00", format_args!("{:+}", m.display_amount()));
        assert_show("0000001.00", format_args!("{:010}", m.display_amount()));
        assert_show("1.00", format_args!("{:.0}", m.display_amount()));
    }

    #[test]
    fn dec_display_amount_max_mantissa_at_scale_28() {
        const MAX_MANTISSA: i128 = 79_228_162_514_264_337_593_543_950_335;
        let max = Decimal::try_from_i128_with_scale(MAX_MANTISSA, 28).unwrap();
        let m = Money::<DaUsd, Dec>::from_raw(max);
        assert_show(
            "7.9228162514264337593543950335",
            m.display_amount(),
        );
    }

    #[test]
    fn dec_money_display() {
        let one_five = Money::<DaUsd, Dec>::from_raw(Decimal::new(15, 1));
        let one_fifty = Money::<DaUsd, Dec>::from_raw(Decimal::new(150, 2));
        assert_show("DAUSX 1.5", one_five);
        assert_show("DAUSX 1.50", one_fifty);
        assert_show("DAUSX 0", Money::<DaUsd, Dec>::zero());
        assert_show(
            "DAUSX -0.05",
            Money::<DaUsd, Dec>::from_raw(Decimal::new(-5, 2)),
        );
    }

    #[test]
    fn dec_any_display() {
        let c = *DaUsd::INFO;
        let any = AnyMoney::<Dec>::from_raw(c, Decimal::new(-125, 2));
        assert_show("DAUSX -1.25", any);
        let trailing = AnyMoney::<Dec>::from_raw(c, Decimal::new(150, 2));
        assert_show("DAUSX 1.50", trailing);
    }

    #[test]
    fn dec_display_honors_sign_plus_and_width_on_amount_only() {
        let m = Money::<DaUsd, Dec>::from_raw(Decimal::new(100, 2));
        assert_show("DAUSX +1.00", format_args!("{:+}", m));
        assert_show("DAUSX 0000001.00", format_args!("{:010}", m));
    }
}

#[cfg(test)]
mod parse_amount_tests {
    use super::*;
    use crate::format::write_display_to_buf;
    use crate::{define_currency, AnyMoney, Money};

    define_currency!(DaUsd, "DAUSX", 2);

    #[test]
    fn dec_money_parse_amount() {
        assert_eq!(
            Money::<DaUsd, Dec>::parse_amount("19.99", Round::Unnecessary)
                .unwrap()
                .raw(),
            Decimal::new(1_999, 2)
        );
        assert_eq!(
            Money::<DaUsd, Dec>::parse_amount("1.5", Round::Unnecessary)
                .unwrap()
                .raw(),
            Decimal::new(15, 1)
        );
        assert_eq!(
            Money::<DaUsd, Dec>::parse_amount("1.005", Round::HalfUp)
                .unwrap()
                .raw(),
            Decimal::new(1_005, 3)
        );
        assert_eq!(
            Money::<DaUsd, Dec>::parse_amount(
                "1.0000000000000000000000000000000000000000001",
                Round::Unnecessary
            ),
            Err(MoneyError::Inexact)
        );
        assert_eq!(
            Money::<DaUsd, Dec>::parse_amount("DAUSX 1.00", Round::Unnecessary),
            Err(MoneyError::InvalidAmount)
        );
        let m = Money::<DaUsd, Dec>::from_raw(Decimal::new(150, 2));
        let mut buf = [0u8; 128];
        let len = write_display_to_buf(m.display_amount(), &mut buf);
        let text = unsafe { core::str::from_utf8_unchecked(&buf[..len]) };
        let back = Money::<DaUsd, Dec>::parse_amount(text, Round::Unnecessary).unwrap();
        assert_eq!(back.raw(), m.raw());
    }

    #[test]
    fn dec_any_parse_amount() {
        let c = *DaUsd::INFO;
        assert_eq!(
            AnyMoney::<Dec>::parse_amount(c, "-1.25", Round::Unnecessary)
                .unwrap()
                .raw(),
            Decimal::new(-125, 2)
        );
        assert_eq!(
            AnyMoney::<Dec>::parse_amount(c, "DAUSX 0", Round::Unnecessary),
            Err(MoneyError::InvalidAmount)
        );
        let any = AnyMoney::<Dec>::from_raw(c, Decimal::new(15, 1));
        let mut buf = [0u8; 128];
        let len = write_display_to_buf(any.display_amount(), &mut buf);
        let text = unsafe { core::str::from_utf8_unchecked(&buf[..len]) };
        let back = AnyMoney::<Dec>::parse_amount(c, text, Round::Unnecessary).unwrap();
        assert_eq!(back.raw(), any.raw());
    }

    #[cfg(feature = "alloc")]
    #[test]
    fn dec_parse_amount_round_trip_to_string() {
        use alloc::string::ToString;
        let m = Money::<DaUsd, Dec>::from_raw(Decimal::new(150, 2));
        let text = m.display_amount().to_string();
        assert_eq!(
            Money::<DaUsd, Dec>::parse_amount(&text, Round::Unnecessary)
                .unwrap()
                .raw(),
            m.raw()
        );
    }
}
