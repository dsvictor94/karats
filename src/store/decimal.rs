//! `rust_decimal::Decimal` store. Scale lives in the decimal, not in the currency.

use core::fmt;
#[cfg(feature = "rational")]
use core::ops::Div;
use core::ops::{Add, Mul, Neg, Sub};

use num_traits::{CheckedAdd, CheckedRem, CheckedSub};

use super::Store;
#[cfg(feature = "rational")]
use super::minor::scaled_ratio;
use super::sealed::Sealed;
use crate::currency::{CurrencyKind, StaticCurrency};
use crate::error::MoneyError;
use crate::format::write_scaled;
use crate::money::{AnyMoney, Money};
#[cfg(feature = "rational")]
use crate::pow10::pow10_u128;
#[cfg(feature = "rational")]
use crate::round;
use crate::round::Round;
use crate::scalar::ScalarFor;
#[cfg(feature = "rational")]
use crate::store::Dense;
#[cfg(feature = "rational")]
use crate::store::dense::{self as ratio, new_reduced, normalize};
use crate::store::{Fixed, Minor};
#[cfg(feature = "rational")]
use num_rational::Ratio;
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
    CheckedRem::checked_rem(&a, &b).ok_or(MoneyError::Overflow)
}

#[cfg(feature = "rational")]
fn ratio_dec(a: Decimal, b: Decimal) -> Result<Ratio<i128>, MoneyError> {
    if b.is_zero() {
        return Err(MoneyError::DivisionByZero);
    }
    let mantissa = a.mantissa();
    let (n1, d1) = scaled_ratio(mantissa < 0, mantissa.unsigned_abs(), a.scale())?;
    let left = crate::ratio(n1, d1)?;
    let mantissa = b.mantissa();
    let (n2, d2) = scaled_ratio(mantissa < 0, mantissa.unsigned_abs(), b.scale())?;
    let right = crate::ratio(n2, d2)?;
    // (n1/d1) / (n2/d2) = (n1*d2) / (d1*|n2|), reduced before fitting.
    let neg = (ratio::numer(left) < 0) ^ (ratio::numer(right) < 0);
    let parts = ratio::mul_parts_factor(
        new_reduced(ratio::numer(left), ratio::denom(left)),
        neg ^ (ratio::numer(left) < 0),
        ratio::denom(right),
        ratio::numer(right).unsigned_abs(),
    )?;
    Ok(new_reduced(ratio::numer(parts), ratio::denom(parts)))
}

impl<C: CurrencyKind> Money<C, Dec> {
    pub fn from_decimal(raw: Decimal) -> Self {
        Self::from_raw(raw)
    }
    pub fn decimal(self) -> Decimal {
        self.raw
    }
    pub fn checked_add(self, rhs: Self) -> Result<Self, MoneyError> {
        CheckedAdd::checked_add(&self.raw, &rhs.raw)
            .map(Self::from_raw)
            .ok_or(MoneyError::Overflow)
    }
    pub fn checked_sub(self, rhs: Self) -> Result<Self, MoneyError> {
        CheckedSub::checked_sub(&self.raw, &rhs.raw)
            .map(Self::from_raw)
            .ok_or(MoneyError::Overflow)
    }
    pub fn checked_neg(self) -> Result<Self, MoneyError> {
        Ok(Self::from_raw(-self.raw))
    }
    pub fn checked_rem(self, rhs: Self) -> Result<Self, MoneyError> {
        rem_dec(self.raw, rhs.raw).map(Self::from_raw)
    }
    #[cfg(feature = "rational")]
    pub fn checked_ratio(self, rhs: Self) -> Result<Ratio<i128>, MoneyError> {
        ratio_dec(self.raw, rhs.raw)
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
    pub fn checked_mul<S>(self, scalar: S, round: Round) -> Result<Self, MoneyError>
    where
        S: ScalarFor<Dec>,
    {
        S::mul(self.raw, scalar, round).map(Self::from_raw)
    }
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
        CheckedAdd::checked_add(&self.raw, &rhs.raw)
            .map(|raw| Self {
                currency: self.currency,
                raw,
            })
            .ok_or(MoneyError::Overflow)
    }
    pub fn checked_sub(&self, rhs: &AnyMoney<'_, Dec>) -> Result<Self, MoneyError> {
        self.same(rhs)?;
        CheckedSub::checked_sub(&self.raw, &rhs.raw)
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
    #[cfg(feature = "rational")]
    pub fn checked_ratio(&self, rhs: &AnyMoney<'_, Dec>) -> Result<Ratio<i128>, MoneyError> {
        self.same(rhs)?;
        ratio_dec(self.raw, rhs.raw)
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
            acc = CheckedAdd::checked_add(&acc, &item.raw).ok_or(MoneyError::Overflow)?;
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

#[cfg(feature = "rational")]
impl<C: CurrencyKind> Div for Money<C, Dec> {
    type Output = Ratio<i128>;
    fn div(self, rhs: Self) -> Ratio<i128> {
        self.checked_ratio(rhs).expect("money division failed")
    }
}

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

impl<C: StaticCurrency> Money<C, Dec> {
    pub fn to_minor_i64(self, round: Round) -> Result<Money<C, Minor<i64>>, MoneyError> {
        let wide = decimal_to_int(self.raw, C::INFO.scale(), round, true)?;
        Ok(Money::from_raw(
            i64::try_from(wide).map_err(|_| MoneyError::Overflow)?,
        ))
    }

    pub fn to_minor_i128(self, round: Round) -> Result<Money<C, Minor<i128>>, MoneyError> {
        let raw = decimal_to_int(self.raw, C::INFO.scale(), round, false)?;
        Ok(Money::from_raw(raw))
    }

    pub fn to_fixed_i64<const SCALE: u8>(
        self,
        round: Round,
    ) -> Result<Money<C, Fixed<i64, SCALE>>, MoneyError> {
        let wide = decimal_to_int(self.raw, SCALE, round, true)?;
        Ok(Money::from_raw(
            i64::try_from(wide).map_err(|_| MoneyError::Overflow)?,
        ))
    }

    pub fn to_fixed_i128<const SCALE: u8>(
        self,
        round: Round,
    ) -> Result<Money<C, Fixed<i128, SCALE>>, MoneyError> {
        let raw = decimal_to_int(self.raw, SCALE, round, false)?;
        Ok(Money::from_raw(raw))
    }

    #[cfg(feature = "rational")]
    pub fn to_dense(self) -> Result<Money<C, Dense<i128>>, MoneyError> {
        {
            let mantissa = self.raw.mantissa();
            let (num, den) = scaled_ratio(mantissa < 0, mantissa.unsigned_abs(), self.raw.scale())?;
            Ok(Money::from_raw(normalize(num, den)?))
        }
    }

    pub fn to_dec(self, _round: Round) -> Result<Money<C, Dec>, MoneyError> {
        Ok(self)
    }

    #[cfg(feature = "rational")]
    pub fn checked_eq_value(self, other: Money<C, Dense<i128>>) -> Result<bool, MoneyError> {
        let left = self.to_dense()?;
        Ok(ratio::same_value(left.parts(), other.parts()))
    }
}

impl<'a> AnyMoney<'a, Dec> {
    pub fn to_minor_i64(&self, round: Round) -> Result<AnyMoney<'a, Minor<i64>>, MoneyError> {
        let wide = decimal_to_int(self.raw, self.currency.scale(), round, true)?;
        Ok(AnyMoney::new(
            self.currency,
            i64::try_from(wide).map_err(|_| MoneyError::Overflow)?,
        ))
    }

    pub fn to_minor_i128(&self, round: Round) -> Result<AnyMoney<'a, Minor<i128>>, MoneyError> {
        let raw = decimal_to_int(self.raw, self.currency.scale(), round, false)?;
        Ok(AnyMoney::new(self.currency, raw))
    }

    pub fn to_fixed_i64<const SCALE: u8>(
        &self,
        round: Round,
    ) -> Result<AnyMoney<'a, Fixed<i64, SCALE>>, MoneyError> {
        let wide = decimal_to_int(self.raw, SCALE, round, true)?;
        Ok(AnyMoney::new(
            self.currency,
            i64::try_from(wide).map_err(|_| MoneyError::Overflow)?,
        ))
    }

    pub fn to_fixed_i128<const SCALE: u8>(
        &self,
        round: Round,
    ) -> Result<AnyMoney<'a, Fixed<i128, SCALE>>, MoneyError> {
        let raw = decimal_to_int(self.raw, SCALE, round, false)?;
        Ok(AnyMoney::new(self.currency, raw))
    }

    #[cfg(feature = "rational")]
    pub fn to_dense(&self) -> Result<AnyMoney<'a, Dense<i128>>, MoneyError> {
        {
            let mantissa = self.raw.mantissa();
            let (num, den) = scaled_ratio(mantissa < 0, mantissa.unsigned_abs(), self.raw.scale())?;
            Ok(AnyMoney::new(self.currency, normalize(num, den)?))
        }
    }

    pub fn to_dec(&self, _round: Round) -> Result<AnyMoney<'a, Dec>, MoneyError> {
        Ok(*self)
    }
}

#[cfg(feature = "rational")]
pub(crate) fn decimal_from_ratio(
    parts: Ratio<i128>,
    scale: u8,
    round: Round,
) -> Result<Decimal, MoneyError> {
    let factor = pow10_u128(u32::from(scale))?;
    // num/den * 10^scale → round once onto the decimal mantissa.
    let num = ratio::numer(parts);
    let den = ratio::denom(parts);
    if num == 0 {
        return Decimal::try_from_i128_with_scale(0, u32::from(scale))
            .map_err(|_| MoneyError::Overflow);
    }
    let neg = num < 0;
    let mut n = num.unsigned_abs();
    let mut d = den;
    let g = crate::wide::gcd_u128(n, d);
    n /= g;
    d /= g;
    let g = crate::wide::gcd_u128(factor, d);
    let factor = factor / g;
    d /= g;
    let scaled = if n <= u128::MAX / factor {
        let prod = n * factor;
        round::finish_i128(neg, prod / d, prod % d, d, round)?
    } else {
        let (quot, rem) = crate::wide::mul_u128(n, factor).div_rem_u128(d)?;
        round::finish_u256(neg, quot, rem, d, round)?
    };
    Decimal::try_from_i128_with_scale(scaled, u32::from(scale)).map_err(|_| MoneyError::Overflow)
}

pub(crate) fn decimal_to_int(
    raw: Decimal,
    to_scale: u8,
    round: Round,
    to_i64: bool,
) -> Result<i128, MoneyError> {
    let wide = crate::cast::rescale_i128(raw.mantissa(), raw.scale(), u32::from(to_scale), round)?;
    if to_i64 {
        i64::try_from(wide)
            .map(i128::from)
            .map_err(|_| MoneyError::Overflow)
    } else {
        Ok(wide)
    }
}
