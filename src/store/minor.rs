//! Integer count of minor units. The scale is read from the currency, not stored.

#![allow(clippy::double_must_use)]

#[cfg(feature = "alloc")]
extern crate alloc;

use core::fmt;
use core::marker::PhantomData;
use core::str::FromStr;

use super::sealed::Sealed;
use super::{CoreArithmetic, ExactScaleBy, ScaleBy, SplitAllocate};
use super::{Fixed, Store};
use crate::amount_display::AmountDisplay;
use crate::currency::StaticCurrency;
use crate::error::MoneyError;
use crate::store::split;
use crate::text::{self as format, display_amount_scaled};

use crate::any_money::AnyMoney;
use crate::money::Money;
use crate::round::Round;
/// Stores a minor-unit count. `I` is `i64` or `i128`.
#[derive(Copy, Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct Minor<I> {
    _i: PhantomData<fn() -> I>,
}

impl<I> Sealed for Minor<I> {}

impl Store for Minor<i64> {
    type Raw = i64;

    #[inline]
    fn checked_ratio_raw(lhs: i64, rhs: i64) -> Result<crate::Ratio, MoneyError> {
        crate::math::integer_ratio::integer_checked_ratio_i64(lhs, rhs)
    }
}

impl Store for Minor<i128> {
    type Raw = i128;

    #[inline]
    fn checked_ratio_raw(lhs: i128, rhs: i128) -> Result<crate::Ratio, MoneyError> {
        crate::math::integer_ratio::integer_checked_ratio_i128(lhs, rhs)
    }
}

impl CoreArithmetic for Minor<i64> {
    #[inline]
    fn zero_raw() -> i64 {
        0
    }
    #[inline]
    fn checked_add_raw(lhs: i64, rhs: i64) -> Result<i64, MoneyError> {
        lhs.checked_add(rhs).ok_or(MoneyError::Overflow)
    }
    #[inline]
    fn checked_sub_raw(lhs: i64, rhs: i64) -> Result<i64, MoneyError> {
        lhs.checked_sub(rhs).ok_or(MoneyError::Overflow)
    }
    #[inline]
    fn checked_neg_raw(raw: i64) -> Result<i64, MoneyError> {
        raw.checked_neg().ok_or(MoneyError::Overflow)
    }
    #[inline]
    fn checked_rem_raw(lhs: i64, rhs: i64) -> Result<i64, MoneyError> {
        if rhs == 0 {
            return Err(MoneyError::DivisionByZero);
        }
        if lhs == i64::MIN && rhs == -1 {
            return Ok(0);
        }
        Ok(lhs % rhs)
    }
    #[inline]
    fn is_zero_raw(raw: i64) -> bool {
        raw == 0
    }
    #[inline]
    fn is_positive_raw(raw: i64) -> bool {
        raw > 0
    }
    #[inline]
    fn is_negative_raw(raw: i64) -> bool {
        raw < 0
    }
    #[inline]
    fn signum_raw(raw: i64) -> i8 {
        raw.signum() as i8
    }
    #[inline]
    fn checked_abs_raw(raw: i64) -> Result<i64, MoneyError> {
        raw.checked_abs().ok_or(MoneyError::Overflow)
    }
}

impl CoreArithmetic for Minor<i128> {
    #[inline]
    fn zero_raw() -> i128 {
        0
    }
    #[inline]
    fn checked_add_raw(lhs: i128, rhs: i128) -> Result<i128, MoneyError> {
        lhs.checked_add(rhs).ok_or(MoneyError::Overflow)
    }
    #[inline]
    fn checked_sub_raw(lhs: i128, rhs: i128) -> Result<i128, MoneyError> {
        lhs.checked_sub(rhs).ok_or(MoneyError::Overflow)
    }
    #[inline]
    fn checked_neg_raw(raw: i128) -> Result<i128, MoneyError> {
        raw.checked_neg().ok_or(MoneyError::Overflow)
    }
    #[inline]
    fn checked_rem_raw(lhs: i128, rhs: i128) -> Result<i128, MoneyError> {
        if rhs == 0 {
            return Err(MoneyError::DivisionByZero);
        }
        if lhs == i128::MIN && rhs == -1 {
            return Ok(0);
        }
        Ok(lhs % rhs)
    }
    #[inline]
    fn is_zero_raw(raw: i128) -> bool {
        raw == 0
    }
    #[inline]
    fn is_positive_raw(raw: i128) -> bool {
        raw > 0
    }
    #[inline]
    fn is_negative_raw(raw: i128) -> bool {
        raw < 0
    }
    #[inline]
    fn signum_raw(raw: i128) -> i8 {
        raw.signum() as i8
    }
    #[inline]
    fn checked_abs_raw(raw: i128) -> Result<i128, MoneyError> {
        raw.checked_abs().ok_or(MoneyError::Overflow)
    }
}

impl SplitAllocate for Minor<i64> {
    #[inline]
    fn mul_div_rem(raw: i64, num: u32, den: u128) -> Result<(i64, u128), MoneyError> {
        split::mul_div_rem_i64(raw, num, den)
    }

    #[inline]
    fn one_raw() -> i64 {
        1
    }
}

impl SplitAllocate for Minor<i128> {
    #[inline]
    fn mul_div_rem(raw: i128, num: u32, den: u128) -> Result<(i128, u128), MoneyError> {
        split::mul_div_rem_i128(raw, num, den)
    }

    #[inline]
    fn one_raw() -> i128 {
        1
    }
}

impl ScaleBy<i64> for Minor<i64> {
    #[inline]
    fn checked_mul_raw(raw: i64, scalar: i64, _round: Round) -> Result<i64, MoneyError> {
        raw.checked_mul(scalar).ok_or(MoneyError::Overflow)
    }
    #[inline]
    fn checked_div_raw(raw: i64, scalar: i64, round: Round) -> Result<i64, MoneyError> {
        crate::math::div::div_i64_i64(raw, scalar, round)
    }
}

impl ScaleBy<i64> for Minor<i128> {
    #[inline]
    fn checked_mul_raw(raw: i128, scalar: i64, _round: Round) -> Result<i128, MoneyError> {
        raw.checked_mul(i128::from(scalar))
            .ok_or(MoneyError::Overflow)
    }
    #[inline]
    fn checked_div_raw(raw: i128, scalar: i64, round: Round) -> Result<i128, MoneyError> {
        crate::math::div::div_i128_i64(raw, scalar, round)
    }
}

impl ExactScaleBy<i64> for Minor<i64> {}

impl ExactScaleBy<i64> for Minor<i128> {}

impl ScaleBy<crate::Ratio> for Minor<i64> {
    #[inline]
    fn checked_mul_raw(raw: i64, scalar: crate::Ratio, round: Round) -> Result<i64, MoneyError> {
        crate::math::ratio_scale::integer_scale_mul_i64(raw, scalar, round)
    }
    #[inline]
    fn checked_div_raw(raw: i64, scalar: crate::Ratio, round: Round) -> Result<i64, MoneyError> {
        crate::math::ratio_scale::integer_scale_div_i64(raw, scalar, round)
    }
}

impl ScaleBy<crate::Ratio> for Minor<i128> {
    #[inline]
    fn checked_mul_raw(raw: i128, scalar: crate::Ratio, round: Round) -> Result<i128, MoneyError> {
        crate::math::ratio_scale::integer_scale_mul_i128(raw, scalar, round)
    }
    #[inline]
    fn checked_div_raw(raw: i128, scalar: crate::Ratio, round: Round) -> Result<i128, MoneyError> {
        crate::math::ratio_scale::integer_scale_div_i128(raw, scalar, round)
    }
}

#[cfg(feature = "decimal")]
#[cfg_attr(docsrs, doc(cfg(feature = "decimal")))]
impl ScaleBy<rust_decimal::Decimal> for Minor<i64> {
    fn checked_mul_raw(
        raw: i64,
        scalar: rust_decimal::Decimal,
        round: Round,
    ) -> Result<i64, MoneyError> {
        crate::math::mantissa::integer_mul_by_decimal(raw, scalar, round)
    }
    fn checked_div_raw(
        raw: i64,
        scalar: rust_decimal::Decimal,
        round: Round,
    ) -> Result<i64, MoneyError> {
        crate::math::mantissa::integer_div_by_decimal(raw, scalar, round)
    }
}

#[cfg(feature = "decimal")]
#[cfg_attr(docsrs, doc(cfg(feature = "decimal")))]
impl ScaleBy<rust_decimal::Decimal> for Minor<i128> {
    fn checked_mul_raw(
        raw: i128,
        scalar: rust_decimal::Decimal,
        round: Round,
    ) -> Result<i128, MoneyError> {
        crate::math::mantissa::wide_integer_mul_by_decimal(raw, scalar, round)
    }
    fn checked_div_raw(
        raw: i128,
        scalar: rust_decimal::Decimal,
        round: Round,
    ) -> Result<i128, MoneyError> {
        crate::math::mantissa::wide_integer_div_by_decimal(raw, scalar, round)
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
    /// Creates a zero amount in `currency`.
    #[must_use]
    pub fn zero(currency: crate::currency::Currency<'a>) -> Self {
        Self::from_raw(currency, 0)
    }

    /// Creates an amount from an `i64` minor-unit count.
    #[must_use]
    pub fn from_minor(currency: crate::currency::Currency<'a>, minor: i64) -> Self {
        Self::from_raw(currency, minor)
    }

    /// Creates an amount from a whole number of major units.
    ///
    /// # Panics
    ///
    /// Panics when the scaled major does not fit in `i64` (same as [`Money::from_major`]).
    #[must_use]
    pub fn from_major(currency: crate::currency::Currency<'a>, major: i64) -> Self {
        match currency.major_to_minor(major) {
            Some(minor) => Self::from_raw(currency, minor),
            None => panic!("money from_major overflowed"),
        }
    }

    /// Parses display text `CODE amount` for the given `currency` (case-sensitive code).
    ///
    /// # Errors
    ///
    /// Returns [`MoneyError::InvalidAmount`] when the tag is missing, the spacing is wrong,
    /// or the amount is malformed;
    /// [`MoneyError::CurrencyMismatch`] when the code is not the expected currency;
    /// [`MoneyError::Inexact`] when the rounding mode is [`Round::Unnecessary`] and a nonzero digit
    /// would be discarded;
    /// and [`MoneyError::Overflow`] when the result does not fit.
    pub fn parse(
        currency: crate::currency::Currency<'a>,
        text: &str,
        round: Round,
    ) -> Result<Self, MoneyError> {
        let (code, amount) = format::split_code_amount(text)?;
        if code != currency.code() {
            return Err(MoneyError::CurrencyMismatch);
        }
        Self::parse_amount(currency, amount, round)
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
    /// plus [`MoneyError::Inexact`] and [`MoneyError::Overflow`] like [`Self::parse`].
    pub fn parse_registered(text: &str, round: Round) -> Result<Self, MoneyError> {
        let (code, amount) = format::split_code_amount(text)?;
        let currency = *crate::currency::Currency::find(code)?;
        Self::parse_amount(currency, amount, round)
    }

    /// Parses a plain decimal amount with no currency code, rounded to the currency's minor scale.
    ///
    /// # Errors
    ///
    /// Returns [`MoneyError::InvalidAmount`] for malformed text,
    /// [`MoneyError::Inexact`] when the rounding mode is [`Round::Unnecessary`] and rounding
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

    /// Returns a wrapper that formats the amount without the currency code (see [`AmountDisplay`]).
    #[must_use]
    pub fn display_amount(&self) -> AmountDisplay<&Self> {
        AmountDisplay(self)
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

impl<C: StaticCurrency> Money<C, Minor<i64>> {
    /// Widens this amount to [`Minor<i128>`](crate::Minor).
    ///
    /// # Examples
    ///
    /// ```
    /// use karats::{define_currency, Money, Minor};
    ///
    /// define_currency!(Usd, "USD", 2);
    /// let wide: Money<Usd, Minor<i128>> = Money::<Usd>::from_minor(42).to_minor_i128();
    /// assert_eq!(wide.raw(), 42);
    /// ```
    #[must_use]
    pub fn to_minor_i128(self) -> Money<C, Minor<i128>> {
        Money::new_raw(self.raw as i128)
    }
}

impl<C: StaticCurrency> From<Money<C, Minor<i64>>> for Money<C, Minor<i128>> {
    fn from(value: Money<C, Minor<i64>>) -> Self {
        value.to_minor_i128()
    }
}

impl<C: StaticCurrency> TryFrom<Money<C, Minor<i128>>> for Money<C, Minor<i64>> {
    type Error = MoneyError;

    fn try_from(value: Money<C, Minor<i128>>) -> Result<Self, Self::Error> {
        value.to_minor_i64()
    }
}

impl<C: StaticCurrency> Money<C, Minor<i64>> {
    #[must_use]
    /// Converts this amount into [`Fixed<i64, SCALE>`](crate::Fixed).
    ///
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] or [`MoneyError::Inexact`] when the conversion
    /// does not fit or is inexact for the given [`Round`].
    pub fn to_fixed_i64<const SCALE: u8>(
        self,
        round: Round,
    ) -> Result<Money<C, Fixed<i64, SCALE>>, MoneyError> {
        let wide = crate::math::rescale::rescale_i64(
            self.raw,
            u32::from(C::INFO.scale()),
            u32::from(SCALE),
            round,
        )?;
        Ok(Money::new_raw(wide))
    }

    #[must_use]
    /// Converts this amount into [`Fixed<i128, SCALE>`](crate::Fixed).
    ///
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] or [`MoneyError::Inexact`] when the conversion
    /// does not fit or is inexact for the given [`Round`].
    pub fn to_fixed_i128<const SCALE: u8>(
        self,
        round: Round,
    ) -> Result<Money<C, Fixed<i128, SCALE>>, MoneyError> {
        let raw = crate::math::rescale::rescale_i64_to_i128(
            self.raw,
            u32::from(C::INFO.scale()),
            u32::from(SCALE),
            round,
        )?;
        Ok(Money::new_raw(raw))
    }

    #[cfg(feature = "decimal")]
    #[cfg_attr(docsrs, doc(cfg(feature = "decimal")))]
    /// Converts this amount into [`Dec`](crate::Dec). Requires the `decimal` feature.
    ///
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] when the value does not fit,
    /// [`MoneyError::Inexact`] under [`Round::Unnecessary`] when rounding would
    /// drop a nonzero digit.
    pub fn to_dec(self, round: Round) -> Result<Money<C, crate::store::Dec>, MoneyError> {
        let raw = crate::math::dec::decimal_from_i128(
            i128::from(self.raw),
            u32::from(C::INFO.scale()),
            round,
        )?;
        Ok(Money::new_raw(raw))
    }
}

impl<'a> AnyMoney<'a, Minor<i64>> {
    /// Widens this amount to [`Minor<i128>`](crate::Minor).
    #[must_use]
    pub fn to_minor_i128(self) -> AnyMoney<'a, Minor<i128>> {
        AnyMoney::from_raw(self.currency, i128::from(self.raw))
    }
}

impl<'a> From<AnyMoney<'a, Minor<i64>>> for AnyMoney<'a, Minor<i128>> {
    fn from(value: AnyMoney<'a, Minor<i64>>) -> Self {
        value.to_minor_i128()
    }
}

impl<'a> TryFrom<AnyMoney<'a, Minor<i128>>> for AnyMoney<'a, Minor<i64>> {
    type Error = MoneyError;

    fn try_from(value: AnyMoney<'a, Minor<i128>>) -> Result<Self, Self::Error> {
        value.to_minor_i64()
    }
}

impl<'a> AnyMoney<'a, Minor<i64>> {
    /// Converts this amount into [`Fixed<i64, SCALE>`](crate::Fixed).
    ///
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] or [`MoneyError::Inexact`] when the conversion
    /// does not fit or is inexact for the given [`Round`].
    pub fn to_fixed_i64<const SCALE: u8>(
        self,
        round: Round,
    ) -> Result<AnyMoney<'a, Fixed<i64, SCALE>>, MoneyError> {
        let wide = crate::math::rescale::rescale_i64(
            self.raw,
            u32::from(self.currency.scale()),
            u32::from(SCALE),
            round,
        )?;
        Ok(AnyMoney::from_raw(self.currency, wide))
    }

    /// Converts this amount into [`Fixed<i128, SCALE>`](crate::Fixed).
    ///
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] or [`MoneyError::Inexact`] when the conversion
    /// does not fit or is inexact for the given [`Round`].
    pub fn to_fixed_i128<const SCALE: u8>(
        self,
        round: Round,
    ) -> Result<AnyMoney<'a, Fixed<i128, SCALE>>, MoneyError> {
        let raw = crate::math::rescale::rescale_i64_to_i128(
            self.raw,
            u32::from(self.currency.scale()),
            u32::from(SCALE),
            round,
        )?;
        Ok(AnyMoney::from_raw(self.currency, raw))
    }

    #[cfg(feature = "decimal")]
    #[cfg_attr(docsrs, doc(cfg(feature = "decimal")))]
    /// Converts this amount into [`Dec`](crate::Dec). Requires the `decimal` feature.
    ///
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] when the value does not fit,
    /// [`MoneyError::Inexact`] under [`Round::Unnecessary`] when rounding would
    /// drop a nonzero digit.
    pub fn to_dec(self, round: Round) -> Result<AnyMoney<'a, crate::store::Dec>, MoneyError> {
        let raw = crate::math::dec::decimal_from_i128(
            i128::from(self.raw),
            u32::from(self.currency.scale()),
            round,
        )?;
        Ok(AnyMoney::from_raw(self.currency, raw))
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
    /// Creates a zero amount in `currency`.
    #[must_use]
    pub fn zero(currency: crate::currency::Currency<'a>) -> Self {
        Self::from_raw(currency, 0)
    }

    /// Creates an amount from an `i64` minor-unit count.
    #[must_use]
    pub fn from_minor(currency: crate::currency::Currency<'a>, minor: i64) -> Self {
        Self::from_raw(currency, minor as i128)
    }

    /// Creates an amount from a whole number of major units.
    #[must_use]
    pub fn from_major(currency: crate::currency::Currency<'a>, major: i64) -> Self {
        let factor = crate::math::pow10::pow10_i128(currency.scale() as u32).unwrap();
        Self::from_raw(currency, (major as i128) * factor)
    }

    /// Parses display text `CODE amount` for the given `currency` (case-sensitive code).
    ///
    /// # Errors
    ///
    /// Returns [`MoneyError::InvalidAmount`] when the tag is missing, the spacing is wrong,
    /// or the amount is malformed;
    /// [`MoneyError::CurrencyMismatch`] when the code is not the expected currency;
    /// [`MoneyError::Inexact`] when the rounding mode is [`Round::Unnecessary`] and a nonzero digit
    /// would be discarded;
    /// and [`MoneyError::Overflow`] when the result does not fit.
    pub fn parse(
        currency: crate::currency::Currency<'a>,
        text: &str,
        round: Round,
    ) -> Result<Self, MoneyError> {
        let (code, amount) = format::split_code_amount(text)?;
        if code != currency.code() {
            return Err(MoneyError::CurrencyMismatch);
        }
        Self::parse_amount(currency, amount, round)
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
    /// plus [`MoneyError::Inexact`] and [`MoneyError::Overflow`] like [`Self::parse`].
    pub fn parse_registered(text: &str, round: Round) -> Result<Self, MoneyError> {
        let (code, amount) = format::split_code_amount(text)?;
        let currency = *crate::currency::Currency::find(code)?;
        Self::parse_amount(currency, amount, round)
    }

    /// Parses a plain decimal amount with no currency code, rounded to the currency's minor scale.
    ///
    /// # Errors
    ///
    /// Returns [`MoneyError::InvalidAmount`] for malformed text,
    /// [`MoneyError::Inexact`] when the rounding mode is [`Round::Unnecessary`] and rounding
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

    /// Returns a wrapper that formats the amount without the currency code (see [`AmountDisplay`]).
    #[must_use]
    pub fn display_amount(&self) -> AmountDisplay<&Self> {
        AmountDisplay(self)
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

    /// Converts this amount into [`Fixed<i64, SCALE>`](crate::Fixed).
    ///
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] or [`MoneyError::Inexact`] when the conversion
    /// does not fit or is inexact for the given [`Round`].
    pub fn to_fixed_i64<const SCALE: u8>(
        self,
        round: Round,
    ) -> Result<Money<C, Fixed<i64, SCALE>>, MoneyError> {
        let wide = i64::try_from(crate::math::rescale::rescale_i128(
            self.raw,
            u32::from(C::INFO.scale()),
            u32::from(SCALE),
            round,
        )?)
        .map_err(|_| MoneyError::Overflow)?;
        Ok(Money::new_raw(wide))
    }

    /// Converts this amount into [`Fixed<i128, SCALE>`](crate::Fixed).
    ///
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] or [`MoneyError::Inexact`] when the conversion
    /// does not fit or is inexact for the given [`Round`].
    pub fn to_fixed_i128<const SCALE: u8>(
        self,
        round: Round,
    ) -> Result<Money<C, Fixed<i128, SCALE>>, MoneyError> {
        let raw = crate::math::rescale::rescale_i128(
            self.raw,
            u32::from(C::INFO.scale()),
            u32::from(SCALE),
            round,
        )?;
        Ok(Money::new_raw(raw))
    }

    #[cfg(feature = "decimal")]
    #[cfg_attr(docsrs, doc(cfg(feature = "decimal")))]
    /// Converts this amount into [`Dec`](crate::Dec). Requires the `decimal` feature.
    ///
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] when the value does not fit,
    /// [`MoneyError::Inexact`] under [`Round::Unnecessary`] when rounding would
    /// drop a nonzero digit.
    pub fn to_dec(self, round: Round) -> Result<Money<C, crate::store::Dec>, MoneyError> {
        let raw = crate::math::dec::decimal_from_i128(self.raw, u32::from(C::INFO.scale()), round)?;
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

    /// Converts this amount into [`Fixed<i64, SCALE>`](crate::Fixed).
    ///
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] or [`MoneyError::Inexact`] when the conversion
    /// does not fit or is inexact for the given [`Round`].
    pub fn to_fixed_i64<const SCALE: u8>(
        self,
        round: Round,
    ) -> Result<AnyMoney<'a, Fixed<i64, SCALE>>, MoneyError> {
        let wide = i64::try_from(crate::math::rescale::rescale_i128(
            self.raw,
            u32::from(self.currency.scale()),
            u32::from(SCALE),
            round,
        )?)
        .map_err(|_| MoneyError::Overflow)?;
        Ok(AnyMoney::from_raw(self.currency, wide))
    }

    /// Converts this amount into [`Fixed<i128, SCALE>`](crate::Fixed).
    ///
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] or [`MoneyError::Inexact`] when the conversion
    /// does not fit or is inexact for the given [`Round`].
    pub fn to_fixed_i128<const SCALE: u8>(
        self,
        round: Round,
    ) -> Result<AnyMoney<'a, Fixed<i128, SCALE>>, MoneyError> {
        let raw = crate::math::rescale::rescale_i128(
            self.raw,
            u32::from(self.currency.scale()),
            u32::from(SCALE),
            round,
        )?;
        Ok(AnyMoney::from_raw(self.currency, raw))
    }

    #[cfg(feature = "decimal")]
    #[cfg_attr(docsrs, doc(cfg(feature = "decimal")))]
    /// Converts this amount into [`Dec`](crate::Dec). Requires the `decimal` feature.
    ///
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] when the value does not fit,
    /// [`MoneyError::Inexact`] under [`Round::Unnecessary`] when rounding would
    /// drop a nonzero digit.
    pub fn to_dec(self, round: Round) -> Result<AnyMoney<'a, crate::store::Dec>, MoneyError> {
        let raw =
            crate::math::dec::decimal_from_i128(self.raw, u32::from(self.currency.scale()), round)?;
        Ok(AnyMoney::from_raw(self.currency, raw))
    }
}

impl<C: StaticCurrency> Default for Money<C, Minor<i64>> {
    fn default() -> Self {
        Self::zero()
    }
}

impl<C: StaticCurrency> Money<C, Minor<i64>> {
    /// Creates a zero amount for `C`.
    #[must_use]
    pub fn zero() -> Self {
        Self::new_raw(0)
    }
    /// Creates an amount from an `i64` minor-unit count.
    #[must_use]
    pub fn from_minor(minor: i64) -> Self {
        Self::new_raw(minor)
    }

    /// Parses display text `CODE amount` for `C` (case-sensitive code).
    ///
    /// # Errors
    ///
    /// Returns [`MoneyError::InvalidAmount`] when the tag is missing, the spacing is wrong,
    /// or the amount is malformed;
    /// [`MoneyError::CurrencyMismatch`] when the code is not the expected currency;
    /// [`MoneyError::Inexact`] when the rounding mode is [`Round::Unnecessary`] and a nonzero digit
    /// would be discarded;
    /// and [`MoneyError::Overflow`] when the result does not fit.
    pub fn parse(text: &str, round: Round) -> Result<Self, MoneyError> {
        let (code, amount) = format::split_code_amount(text)?;
        if code != C::INFO.code() {
            return Err(MoneyError::CurrencyMismatch);
        }
        Self::parse_amount(amount, round)
    }

    /// Parses a plain decimal amount with no currency code, rounded to the currency's minor scale.
    ///
    /// # Errors
    ///
    /// Returns [`MoneyError::InvalidAmount`] for malformed text,
    /// [`MoneyError::Inexact`] when the rounding mode is [`Round::Unnecessary`] and rounding
    /// would discard a nonzero digit, and [`MoneyError::Overflow`] when the result
    /// does not fit.
    pub fn parse_amount(amount: &str, round: Round) -> Result<Self, MoneyError> {
        C::INFO.parse(amount, round).map(Self::from_minor)
    }

    /// Returns a wrapper that formats the amount without the currency code (see [`AmountDisplay`]).
    #[must_use]
    pub fn display_amount(&self) -> AmountDisplay<&Self> {
        AmountDisplay(self)
    }

    /// Creates an amount from a whole number of major units.
    ///
    /// `from_major(1)` for a scale-2 currency is `100` minor units.
    ///
    /// # Panics
    ///
    /// Panics when `major * 10^scale` does not fit in `i64`.
    ///
    /// # Examples
    ///
    /// ```
    /// use karats::{define_currency, Money};
    ///
    /// define_currency!(Usd, "USD", 2);
    /// assert_eq!(Money::<Usd>::from_major(19).raw(), 1_900);
    /// ```
    ///
    /// ```should_panic
    /// use karats::{define_currency, Money};
    /// define_currency!(Usd, "USD", 2);
    /// let _ = Money::<Usd>::from_major(i64::MAX);
    /// ```
    #[must_use]
    pub fn from_major(major: i64) -> Self {
        match C::INFO.major_to_minor(major) {
            Some(minor) => Self::from_minor(minor),
            None => panic!("money from_major overflowed"),
        }
    }
}

impl<C: StaticCurrency> Default for Money<C, Minor<i128>> {
    fn default() -> Self {
        Self::zero()
    }
}

impl<C: StaticCurrency> Money<C, Minor<i128>> {
    /// Creates a zero amount for `C`.
    #[must_use]
    pub fn zero() -> Self {
        Self::new_raw(0)
    }
    /// Creates an amount from an `i64` minor-unit count.
    #[must_use]
    pub fn from_minor(minor: i64) -> Self {
        Self::new_raw(minor as i128)
    }

    /// Parses display text `CODE amount` for `C` (case-sensitive code).
    ///
    /// # Errors
    ///
    /// Returns [`MoneyError::InvalidAmount`] when the tag is missing, the spacing is wrong,
    /// or the amount is malformed;
    /// [`MoneyError::CurrencyMismatch`] when the code is not the expected currency;
    /// [`MoneyError::Inexact`] when the rounding mode is [`Round::Unnecessary`] and a nonzero digit
    /// would be discarded;
    /// and [`MoneyError::Overflow`] when the result does not fit.
    pub fn parse(text: &str, round: Round) -> Result<Self, MoneyError> {
        let (code, amount) = format::split_code_amount(text)?;
        if code != C::INFO.code() {
            return Err(MoneyError::CurrencyMismatch);
        }
        Self::parse_amount(amount, round)
    }

    /// Parses a plain decimal amount with no currency code, rounded to the currency's minor scale.
    ///
    /// # Errors
    ///
    /// Returns [`MoneyError::InvalidAmount`] for malformed text,
    /// [`MoneyError::Inexact`] when the rounding mode is [`Round::Unnecessary`] and rounding
    /// would discard a nonzero digit, and [`MoneyError::Overflow`] when the result
    /// does not fit.
    pub fn parse_amount(amount: &str, round: Round) -> Result<Self, MoneyError> {
        crate::text::parse_i128(amount, u32::from(C::INFO.scale()), round).map(Self::new_raw)
    }

    /// Returns a wrapper that formats the amount without the currency code (see [`AmountDisplay`]).
    #[must_use]
    pub fn display_amount(&self) -> AmountDisplay<&Self> {
        AmountDisplay(self)
    }

    /// Creates an amount from a whole number of major units, as an `i128` minor count.
    ///
    /// A legal currency scale (`0..=15`) times an `i64` major always fits in `i128`.
    /// Counts outside `i64` still use [`from_raw`](crate::Money::from_raw); this
    /// method takes an `i64` major, not an `i128` minor count.
    #[must_use]
    pub fn from_major(major: i64) -> Self {
        let factor = crate::math::pow10::pow10_i128(C::INFO.scale() as u32)
            .expect("currency scale is at most MAX_CURRENCY_SCALE");
        Self::new_raw((major as i128) * factor)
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
    use crate::text::write_display_to_buf;
    use crate::{AnyMoney, Money, StaticCurrency, define_currency};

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
        assert_show(
            "-92233720368547758.08",
            Money::<DaUsd>::from_raw(i64::MIN).display_amount(),
        );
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
        assert_show(
            "DAUSD 19.99",
            Money::<DaUsd, Minor<i128>>::from_minor(1_999),
        );
        assert_show(
            "DAUSD -1701411834604692317316873037158841057.28",
            Money::<DaUsd, Minor<i128>>::from_raw(i128::MIN),
        );
    }

    #[test]
    fn minor_i128_any_display() {
        let c = *DaUsd::INFO;
        assert_show(
            "DAUSD 19.99",
            AnyMoney::<Minor<i128>>::from_raw(c, 1_999_i128),
        );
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
    use crate::{AnyMoney, Money, StaticCurrency, define_currency};

    define_currency!(DaUsd, "DAUSD", 2);

    #[test]
    fn parse_display_round_trip() {
        use crate::text::write_display_to_buf;
        let m = Money::<DaUsd>::from_minor(1_999);
        let mut buf = [0u8; 128];
        let len = write_display_to_buf(m, &mut buf);
        let text = unsafe { core::str::from_utf8_unchecked(&buf[..len]) };
        assert_eq!(
            Money::<DaUsd>::parse(text, Round::Unnecessary)
                .unwrap()
                .raw(),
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
    use crate::text::write_display_to_buf;
    use crate::{AnyMoney, Money, StaticCurrency, define_currency};

    define_currency!(DaUsd, "DAUSD", 2);

    #[test]
    fn minor_parse_amount() {
        let c = *DaUsd::INFO;
        assert_eq!(
            Money::<DaUsd>::parse_amount("1.005", Round::HalfUp)
                .unwrap()
                .raw(),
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
            Money::<DaUsd>::parse_amount(text, Round::Unnecessary)
                .unwrap()
                .raw(),
            m.raw()
        );
        assert_eq!(
            AnyMoney::<Minor<i128>>::parse_amount(c, "19.99", Round::Unnecessary)
                .unwrap()
                .raw(),
            1_999_i128
        );
        assert_eq!(
            Money::<DaUsd>::parse_amount(".5", Round::Unnecessary)
                .unwrap()
                .raw(),
            50
        );
        assert_eq!(
            Money::<DaUsd>::parse_amount("1.", Round::Unnecessary)
                .unwrap()
                .raw(),
            100
        );
        assert_eq!(
            AnyMoney::<Minor<i64>>::parse_amount(c, "-.5", Round::Unnecessary)
                .unwrap()
                .raw(),
            -50
        );
        assert_eq!(
            AnyMoney::<Minor<i128>>::parse_amount(c, "-1.", Round::Unnecessary)
                .unwrap()
                .raw(),
            -100_i128
        );
        assert_eq!(
            Money::<DaUsd>::parse_amount("+1.5", Round::Unnecessary)
                .unwrap()
                .raw(),
            150
        );
        for bad in ["", ".", "-.", "+", "+.", "++1", " 1", "1 ", "1e2", "1_0"] {
            assert_eq!(
                Money::<DaUsd>::parse_amount(bad, Round::Down),
                Err(MoneyError::InvalidAmount),
                "{bad}"
            );
        }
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
