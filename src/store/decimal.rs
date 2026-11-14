//! `rust_decimal::Decimal` store. Scale lives in the decimal, not in the currency.

use core::fmt;
use core::ops::{Add, Mul, Neg, Sub};

use super::Store;
use super::sealed::Sealed;
use crate::currency::{CurrencyKind, StaticCurrency};
use crate::error::MoneyError;
use crate::format::write_scaled;
use crate::money::{AnyMoney, Money};
use crate::round::Round;
use crate::scalar::ScalarFor;
use crate::store::{Fixed, Minor};
use rust_decimal::Decimal;

/// Optional decimal store. Sixteen bytes. Enable the `decimal` feature.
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
    pub fn from_decimal(raw: Decimal) -> Self {
        Self::from_raw(raw)
    }
    pub fn decimal(self) -> Decimal {
        self.raw
    }
    pub fn checked_add(self, rhs: Self) -> Result<Self, MoneyError> {
        self.raw
            .checked_add(rhs.raw)
            .map(Self::from_raw)
            .ok_or(MoneyError::Overflow)
    }
    pub fn checked_sub(self, rhs: Self) -> Result<Self, MoneyError> {
        self.raw
            .checked_sub(rhs.raw)
            .map(Self::from_raw)
            .ok_or(MoneyError::Overflow)
    }
    pub fn checked_neg(self) -> Result<Self, MoneyError> {
        Ok(Self::from_raw(-self.raw))
    }
    pub fn checked_rem(self, rhs: Self) -> Result<Self, MoneyError> {
        rem_dec(self.raw, rhs.raw).map(Self::from_raw)
    }
    /// Empty input is zero in `C`.
    pub fn try_sum(iter: impl IntoIterator<Item = Self>) -> Result<Self, MoneyError> {
        let mut acc = Self::from_raw(Decimal::ZERO);
        for item in iter {
            acc = acc.checked_add(item)?;
        }
        Ok(acc)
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
    pub fn signum(self) -> i8 {
        if self.raw.is_zero() {
            0
        } else if self.raw.is_sign_negative() {
            -1
        } else {
            1
        }
    }
    pub fn abs(self) -> Result<Self, MoneyError> {
        Ok(Self::from_raw(self.raw.abs()))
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
    #[inline]
    pub fn checked_mul<S>(self, scalar: S, round: Round) -> Result<Self, MoneyError>
    where
        S: ScalarFor<Dec>,
    {
        S::mul(self.raw, scalar, round).map(Self::from_raw)
    }
    #[inline]
    pub fn checked_div<S>(self, scalar: S, round: Round) -> Result<Self, MoneyError>
    where
        S: ScalarFor<Dec>,
    {
        S::div(self.raw, scalar, round).map(Self::from_raw)
    }
    /// [`Self::checked_mul`] with [`Round::Unnecessary`].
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
    fn same(&self, other: &AnyMoney<'_, Dec>) -> Result<(), MoneyError> {
        if self.currency == other.currency {
            Ok(())
        } else {
            Err(MoneyError::CurrencyMismatch)
        }
    }
    pub fn checked_neg(&self) -> Result<Self, MoneyError> {
        Ok(Self {
            currency: self.currency,
            raw: -self.raw,
        })
    }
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
    pub fn checked_mul_exact<S: ScalarFor<Dec>>(&self, scalar: S) -> Result<Self, MoneyError> {
        self.checked_mul(scalar, Round::Unnecessary)
    }
    pub fn checked_rem(&self, rhs: &AnyMoney<'_, Dec>) -> Result<Self, MoneyError> {
        self.same(rhs)?;
        rem_dec(self.raw, rhs.raw).map(|raw| Self {
            currency: self.currency,
            raw,
        })
    }

    /// Every item must match `currency`. An empty iterator is zero in that currency.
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
    fn add(self, rhs: Self) -> Self {
        self.checked_add(rhs).expect("money addition overflowed")
    }
}

impl<C: CurrencyKind> Sub for Money<C, Dec> {
    type Output = Self;
    fn sub(self, rhs: Self) -> Self {
        self.checked_sub(rhs).expect("money subtraction overflowed")
    }
}

impl<C: CurrencyKind> Neg for Money<C, Dec> {
    type Output = Self;
    fn neg(self) -> Self {
        self.checked_neg().expect("money negation overflowed")
    }
}

// `*` is the exact product. It panics when that product's coefficient does not
// fit in 96 bits or its scale does not fit in 28 without dropping a nonzero
// digit. Callers who want a rounded result use `checked_mul`.
impl<C: CurrencyKind> Mul<i64> for Money<C, Dec> {
    type Output = Self;
    fn mul(self, rhs: i64) -> Self {
        self.checked_mul_exact(rhs)
            .expect("money multiplication overflowed")
    }
}

impl<C: CurrencyKind> Mul<Money<C, Dec>> for i64 {
    type Output = Money<C, Dec>;
    fn mul(self, rhs: Money<C, Dec>) -> Money<C, Dec> {
        rhs.checked_mul_exact(self)
            .expect("money multiplication overflowed")
    }
}

impl<C: CurrencyKind> Mul<Decimal> for Money<C, Dec> {
    type Output = Self;
    fn mul(self, rhs: Decimal) -> Self {
        self.checked_mul_exact(rhs)
            .expect("money multiplication overflowed")
    }
}

impl<C: CurrencyKind> Mul<Money<C, Dec>> for Decimal {
    type Output = Money<C, Dec>;
    fn mul(self, rhs: Money<C, Dec>) -> Money<C, Dec> {
        rhs.checked_mul_exact(self)
            .expect("money multiplication overflowed")
    }
}

impl<C: StaticCurrency> Money<C, Dec> {
    pub fn to_minor_i64(self, round: Round) -> Result<Money<C, Minor<i64>>, MoneyError> {
        let wide = decimal_to_int(self.raw, C::INFO.scale(), round)?;
        Ok(Money::from_raw(
            i64::try_from(wide).map_err(|_| MoneyError::Overflow)?,
        ))
    }

    pub fn to_minor_i128(self, round: Round) -> Result<Money<C, Minor<i128>>, MoneyError> {
        let raw = decimal_to_int(self.raw, C::INFO.scale(), round)?;
        Ok(Money::from_raw(raw))
    }

    pub fn to_fixed_i64<const SCALE: u8>(
        self,
        round: Round,
    ) -> Result<Money<C, Fixed<i64, SCALE>>, MoneyError> {
        let wide = decimal_to_int(self.raw, SCALE, round)?;
        Ok(Money::from_raw(
            i64::try_from(wide).map_err(|_| MoneyError::Overflow)?,
        ))
    }

    pub fn to_fixed_i128<const SCALE: u8>(
        self,
        round: Round,
    ) -> Result<Money<C, Fixed<i128, SCALE>>, MoneyError> {
        let raw = decimal_to_int(self.raw, SCALE, round)?;
        Ok(Money::from_raw(raw))
    }

    pub fn to_dec(self) -> Result<Money<C, Dec>, MoneyError> {
        Ok(self)
    }
}

impl<'a> AnyMoney<'a, Dec> {
    pub fn to_minor_i64(&self, round: Round) -> Result<AnyMoney<'a, Minor<i64>>, MoneyError> {
        let wide = decimal_to_int(self.raw, self.currency.scale(), round)?;
        Ok(AnyMoney::new(
            self.currency,
            i64::try_from(wide).map_err(|_| MoneyError::Overflow)?,
        ))
    }

    pub fn to_minor_i128(&self, round: Round) -> Result<AnyMoney<'a, Minor<i128>>, MoneyError> {
        let raw = decimal_to_int(self.raw, self.currency.scale(), round)?;
        Ok(AnyMoney::new(self.currency, raw))
    }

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

    pub fn to_fixed_i128<const SCALE: u8>(
        &self,
        round: Round,
    ) -> Result<AnyMoney<'a, Fixed<i128, SCALE>>, MoneyError> {
        let raw = decimal_to_int(self.raw, SCALE, round)?;
        Ok(AnyMoney::new(self.currency, raw))
    }

    pub fn to_dec(&self) -> Result<AnyMoney<'a, Dec>, MoneyError> {
        Ok(*self)
    }
}

pub(crate) fn decimal_to_int(raw: Decimal, to_scale: u8, round: Round) -> Result<i128, MoneyError> {
    crate::cast::rescale_i128(raw.mantissa(), raw.scale(), u32::from(to_scale), round)
}
