//! Integer with an explicit decimal scale, in powers of ten of the major unit.

#![allow(clippy::double_must_use)]

#[cfg(feature = "alloc")]
extern crate alloc;

use core::fmt;
use core::marker::PhantomData;
use core::str::FromStr;

use super::sealed::Sealed;
use super::{CoreArithmetic, ExactScaleBy, ScaleBy, SplitAllocate};
use super::{Minor, Store};
use crate::amount_display::AmountDisplay;
use crate::currency::{CurrencyKind, StaticCurrency};
use crate::error::MoneyError;
use crate::text::{self as format, display_amount_scaled};

use crate::any_money::AnyMoney;
use crate::money::Money;
use crate::round::Round;

fn expect_money<T>(result: Result<T, MoneyError>) -> T {
    match result {
        Ok(value) => value,
        Err(MoneyError::Inexact) => panic!("money value is not exact"),
        Err(_) => panic!("money value overflowed"),
    }
}

/// Stores an integer at scale `SCALE` (decimal places of the major unit),
/// independent of the currency scale.
///
/// `SCALE` must be in `0..=15` ([`MAX_CURRENCY_SCALE`](crate::MAX_CURRENCY_SCALE)).
///
/// ```compile_fail
/// use karats::{Money, define_currency, Fixed};
///
/// define_currency!(Usd, "USD", 2);
/// let _ = Money::<Usd, Fixed<i64, 16>>::zero();
/// ```
#[derive(Copy, Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct Fixed<I, const SCALE: u8> {
    _i: PhantomData<fn() -> I>,
}

impl<I, const SCALE: u8> Sealed for Fixed<I, SCALE> {
    const SCALE_CHECK: () = assert!(SCALE <= crate::MAX_CURRENCY_SCALE);
}

impl<const SCALE: u8> Store for Fixed<i64, SCALE> {
    type Raw = i64;

    #[inline]
    fn checked_ratio_raw(lhs: i64, rhs: i64) -> Result<crate::Ratio, MoneyError> {
        crate::math::integer_ratio::integer_checked_ratio_i64(lhs, rhs)
    }
}

impl<const SCALE: u8> Store for Fixed<i128, SCALE> {
    type Raw = i128;

    #[inline]
    fn checked_ratio_raw(lhs: i128, rhs: i128) -> Result<crate::Ratio, MoneyError> {
        crate::math::integer_ratio::integer_checked_ratio_i128(lhs, rhs)
    }
}

impl<const SCALE: u8> CoreArithmetic for Fixed<i64, SCALE> {
    #[inline]
    fn zero_raw() -> i64 {
        0
    }
    #[inline]
    fn checked_add_raw(lhs: i64, rhs: i64) -> Result<i64, MoneyError> {
        Minor::<i64>::checked_add_raw(lhs, rhs)
    }
    #[inline]
    fn checked_sub_raw(lhs: i64, rhs: i64) -> Result<i64, MoneyError> {
        Minor::<i64>::checked_sub_raw(lhs, rhs)
    }
    #[inline]
    fn checked_neg_raw(raw: i64) -> Result<i64, MoneyError> {
        Minor::<i64>::checked_neg_raw(raw)
    }
    #[inline]
    fn checked_rem_raw(lhs: i64, rhs: i64) -> Result<i64, MoneyError> {
        Minor::<i64>::checked_rem_raw(lhs, rhs)
    }
    #[inline]
    fn is_zero_raw(raw: i64) -> bool {
        Minor::<i64>::is_zero_raw(raw)
    }
    #[inline]
    fn is_positive_raw(raw: i64) -> bool {
        Minor::<i64>::is_positive_raw(raw)
    }
    #[inline]
    fn is_negative_raw(raw: i64) -> bool {
        Minor::<i64>::is_negative_raw(raw)
    }
    #[inline]
    fn signum_raw(raw: i64) -> i8 {
        Minor::<i64>::signum_raw(raw)
    }
    #[inline]
    fn checked_abs_raw(raw: i64) -> Result<i64, MoneyError> {
        Minor::<i64>::checked_abs_raw(raw)
    }
}

impl<const SCALE: u8> CoreArithmetic for Fixed<i128, SCALE> {
    #[inline]
    fn zero_raw() -> i128 {
        0
    }
    #[inline]
    fn checked_add_raw(lhs: i128, rhs: i128) -> Result<i128, MoneyError> {
        Minor::<i128>::checked_add_raw(lhs, rhs)
    }
    #[inline]
    fn checked_sub_raw(lhs: i128, rhs: i128) -> Result<i128, MoneyError> {
        Minor::<i128>::checked_sub_raw(lhs, rhs)
    }
    #[inline]
    fn checked_neg_raw(raw: i128) -> Result<i128, MoneyError> {
        Minor::<i128>::checked_neg_raw(raw)
    }
    #[inline]
    fn checked_rem_raw(lhs: i128, rhs: i128) -> Result<i128, MoneyError> {
        Minor::<i128>::checked_rem_raw(lhs, rhs)
    }
    #[inline]
    fn is_zero_raw(raw: i128) -> bool {
        Minor::<i128>::is_zero_raw(raw)
    }
    #[inline]
    fn is_positive_raw(raw: i128) -> bool {
        Minor::<i128>::is_positive_raw(raw)
    }
    #[inline]
    fn is_negative_raw(raw: i128) -> bool {
        Minor::<i128>::is_negative_raw(raw)
    }
    #[inline]
    fn signum_raw(raw: i128) -> i8 {
        Minor::<i128>::signum_raw(raw)
    }
    #[inline]
    fn checked_abs_raw(raw: i128) -> Result<i128, MoneyError> {
        Minor::<i128>::checked_abs_raw(raw)
    }
}

impl<const SCALE: u8> SplitAllocate for Fixed<i64, SCALE> {
    #[inline]
    fn mul_div_rem(raw: i64, num: u32, den: u128) -> Result<(i64, u128), MoneyError> {
        crate::store::split::mul_div_rem_i64(raw, num, den)
    }

    #[inline]
    fn one_raw() -> i64 {
        1
    }
}

impl<const SCALE: u8> SplitAllocate for Fixed<i128, SCALE> {
    #[inline]
    fn mul_div_rem(raw: i128, num: u32, den: u128) -> Result<(i128, u128), MoneyError> {
        crate::store::split::mul_div_rem_i128(raw, num, den)
    }

    #[inline]
    fn one_raw() -> i128 {
        1
    }
}

impl<const SCALE: u8> ScaleBy<i64> for Fixed<i64, SCALE> {
    #[inline]
    fn checked_mul_raw(raw: i64, scalar: i64, _round: Round) -> Result<i64, MoneyError> {
        raw.checked_mul(scalar).ok_or(MoneyError::Overflow)
    }
    #[inline]
    fn checked_div_raw(raw: i64, scalar: i64, round: Round) -> Result<i64, MoneyError> {
        crate::math::div::div_i64_i64(raw, scalar, round)
    }
}

impl<const SCALE: u8> ScaleBy<i64> for Fixed<i128, SCALE> {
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

impl<const SCALE: u8> ExactScaleBy<i64> for Fixed<i64, SCALE> {}

impl<const SCALE: u8> ExactScaleBy<i64> for Fixed<i128, SCALE> {}

impl<const SCALE: u8> ScaleBy<crate::Ratio> for Fixed<i64, SCALE> {
    #[inline]
    fn checked_mul_raw(raw: i64, scalar: crate::Ratio, round: Round) -> Result<i64, MoneyError> {
        crate::math::ratio_scale::integer_scale_mul_i64(raw, scalar, round)
    }
    #[inline]
    fn checked_div_raw(raw: i64, scalar: crate::Ratio, round: Round) -> Result<i64, MoneyError> {
        crate::math::ratio_scale::integer_scale_div_i64(raw, scalar, round)
    }
}

impl<const SCALE: u8> ScaleBy<crate::Ratio> for Fixed<i128, SCALE> {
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
impl<const SCALE: u8> ScaleBy<rust_decimal::Decimal> for Fixed<i64, SCALE> {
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
impl<const SCALE: u8> ScaleBy<rust_decimal::Decimal> for Fixed<i128, SCALE> {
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

impl<C: StaticCurrency, const SCALE: u8> fmt::Display for Money<C, Fixed<i64, SCALE>> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} ", C::INFO.code())?;
        fmt::Display::fmt(&self.display_amount(), f)
    }
}

impl<C: StaticCurrency, const SCALE: u8> fmt::Display
    for AmountDisplay<&Money<C, Fixed<i64, SCALE>>>
{
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        display_amount_scaled(i128::from(self.0.raw), u32::from(SCALE), f)
    }
}

impl<'a, const SCALE: u8> AnyMoney<'a, Fixed<i64, SCALE>> {
    /// Creates a zero amount in `currency`.
    #[must_use]
    pub fn zero(currency: crate::currency::Currency<'a>) -> Self {
        Self::from_raw(currency, 0)
    }

    /// Creates an amount from an `i64` minor-unit count.
    ///
    /// # Panics
    ///
    /// Panics when the minor count does not fit at this fixed scale or is not exact.
    #[must_use]
    pub fn from_minor(currency: crate::currency::Currency<'a>, minor: i64) -> Self {
        let raw = expect_money(crate::math::rescale::rescale_i64(
            minor,
            u32::from(currency.scale()),
            u32::from(SCALE),
            Round::Unnecessary,
        ));
        Self::from_raw(currency, raw)
    }

    /// Creates an amount from a whole number of major units.
    ///
    /// # Panics
    ///
    /// Panics when `major * 10^SCALE` does not fit.
    #[must_use]
    pub fn from_major(currency: crate::currency::Currency<'a>, major: i64) -> Self {
        let Some(factor) = crate::math::pow10::pow10_i64(u32::from(SCALE)) else {
            if major == 0 {
                return Self::from_raw(currency, 0);
            }
            panic!("money value overflowed");
        };
        let Some(raw) = major.checked_mul(factor) else {
            panic!("money value overflowed");
        };
        Self::from_raw(currency, raw)
    }

    /// Parses display text `CODE amount` (one ASCII space, case-sensitive code).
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
    /// registry (case-sensitive) and then parses the amount at fixed scale `SCALE`.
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

    /// Parses a plain decimal amount with no currency code, rounded to fixed scale `SCALE`.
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
        currency
            .parse_fixed_i64::<SCALE>(amount, round)
            .map(|raw| Self::from_raw(currency, raw))
    }

    /// Returns a wrapper that formats the amount without the currency code (see [`AmountDisplay`]).
    #[must_use]
    pub fn display_amount(&self) -> AmountDisplay<&Self> {
        AmountDisplay(self)
    }

    /// Changes the fixed scale, keeping the same integer width.
    ///
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] or [`MoneyError::Inexact`] when the conversion
    /// does not fit or is inexact for the given [`Round`].
    pub fn rescale<const TO: u8>(
        self,
        round: Round,
    ) -> Result<AnyMoney<'a, Fixed<i64, TO>>, MoneyError> {
        let raw =
            crate::math::rescale::rescale_i64(self.raw, u32::from(SCALE), u32::from(TO), round)?;
        Ok(AnyMoney::from_raw(self.currency, raw))
    }
}

impl<const SCALE: u8> fmt::Display for AnyMoney<'_, Fixed<i64, SCALE>> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} ", self.currency.code())?;
        fmt::Display::fmt(&self.display_amount(), f)
    }
}

impl<const SCALE: u8> fmt::Display for AmountDisplay<&AnyMoney<'_, Fixed<i64, SCALE>>> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        display_amount_scaled(i128::from(self.0.raw), u32::from(SCALE), f)
    }
}

impl<C: StaticCurrency, const SRC: u8> Money<C, Fixed<i64, SRC>> {
    /// Converts this amount into [`Minor<i64>`](crate::Minor).
    ///
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] or [`MoneyError::Inexact`] when the conversion does not fit or is inexact for the given [`Round`].
    pub fn to_minor_i64(self, round: Round) -> Result<Money<C, Minor<i64>>, MoneyError> {
        let wide = crate::math::rescale::rescale_i64(
            self.raw,
            u32::from(SRC),
            u32::from(C::INFO.scale()),
            round,
        )?;
        Ok(Money::new_raw(wide))
    }

    /// Converts this amount into [`Minor<i128>`](crate::Minor).
    ///
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] or [`MoneyError::Inexact`] when the conversion does not fit or is inexact for the given [`Round`].
    pub fn to_minor_i128(self, round: Round) -> Result<Money<C, Minor<i128>>, MoneyError> {
        let raw = crate::math::rescale::rescale_i64_to_i128(
            self.raw,
            u32::from(SRC),
            u32::from(C::INFO.scale()),
            round,
        )?;
        Ok(Money::new_raw(raw))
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
        let raw = crate::math::rescale::rescale_i64_to_i128(
            self.raw,
            u32::from(SRC),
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
        let raw = crate::math::dec::decimal_from_i128(i128::from(self.raw), u32::from(SRC), round)?;
        Ok(Money::new_raw(raw))
    }
}

impl<'a, const SRC: u8> AnyMoney<'a, Fixed<i64, SRC>> {
    /// Converts this amount into [`Minor<i64>`](crate::Minor).
    ///
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] or [`MoneyError::Inexact`] when the conversion does not fit or is inexact for the given [`Round`].
    pub fn to_minor_i64(self, round: Round) -> Result<AnyMoney<'a, Minor<i64>>, MoneyError> {
        let wide = crate::math::rescale::rescale_i64(
            self.raw,
            u32::from(SRC),
            u32::from(self.currency.scale()),
            round,
        )?;
        Ok(AnyMoney::from_raw(self.currency, wide))
    }

    /// Converts this amount into [`Minor<i128>`](crate::Minor).
    ///
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] or [`MoneyError::Inexact`] when the conversion does not fit or is inexact for the given [`Round`].
    pub fn to_minor_i128(self, round: Round) -> Result<AnyMoney<'a, Minor<i128>>, MoneyError> {
        let raw = crate::math::rescale::rescale_i64_to_i128(
            self.raw,
            u32::from(SRC),
            u32::from(self.currency.scale()),
            round,
        )?;
        Ok(AnyMoney::from_raw(self.currency, raw))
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
            u32::from(SRC),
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
        let raw = crate::math::dec::decimal_from_i128(i128::from(self.raw), u32::from(SRC), round)?;
        Ok(AnyMoney::from_raw(self.currency, raw))
    }
}

impl<C: StaticCurrency, const SCALE: u8> fmt::Display for Money<C, Fixed<i128, SCALE>> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} ", C::INFO.code())?;
        fmt::Display::fmt(&self.display_amount(), f)
    }
}

impl<C: StaticCurrency, const SCALE: u8> fmt::Display
    for AmountDisplay<&Money<C, Fixed<i128, SCALE>>>
{
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        display_amount_scaled(self.0.raw, u32::from(SCALE), f)
    }
}

impl<'a, const SCALE: u8> AnyMoney<'a, Fixed<i128, SCALE>> {
    /// Creates a zero amount in `currency`.
    #[must_use]
    pub fn zero(currency: crate::currency::Currency<'a>) -> Self {
        Self::from_raw(currency, 0)
    }

    /// Creates an amount from an `i64` minor-unit count.
    ///
    /// # Panics
    ///
    /// Panics when the minor count does not fit at this fixed scale or is not exact.
    #[must_use]
    pub fn from_minor(currency: crate::currency::Currency<'a>, minor: i64) -> Self {
        let raw = expect_money(crate::math::rescale::rescale_i64_to_i128(
            minor,
            u32::from(currency.scale()),
            u32::from(SCALE),
            Round::Unnecessary,
        ));
        Self::from_raw(currency, raw)
    }

    /// Creates an amount from a whole number of major units.
    #[must_use]
    pub fn from_major(currency: crate::currency::Currency<'a>, major: i64) -> Self {
        let Some(factor) = crate::math::pow10::pow10_i128(u32::from(SCALE)) else {
            if major == 0 {
                return Self::from_raw(currency, 0);
            }
            panic!("money value overflowed");
        };
        let Some(raw) = (major as i128).checked_mul(factor) else {
            panic!("money value overflowed");
        };
        Self::from_raw(currency, raw)
    }

    /// Parses display text `CODE amount` (one ASCII space, case-sensitive code).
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
    /// registry (case-sensitive) and then parses the amount at fixed scale `SCALE`.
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

    /// Parses a plain decimal amount with no currency code, rounded to fixed scale `SCALE`.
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
        currency
            .parse_fixed_i128::<SCALE>(amount, round)
            .map(|raw| Self::from_raw(currency, raw))
    }

    /// Returns a wrapper that formats the amount without the currency code (see [`AmountDisplay`]).
    #[must_use]
    pub fn display_amount(&self) -> AmountDisplay<&Self> {
        AmountDisplay(self)
    }

    /// Changes the fixed scale, keeping the same integer width.
    ///
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] or [`MoneyError::Inexact`] when the conversion
    /// does not fit or is inexact for the given [`Round`].
    pub fn rescale<const TO: u8>(
        self,
        round: Round,
    ) -> Result<AnyMoney<'a, Fixed<i128, TO>>, MoneyError> {
        let raw =
            crate::math::rescale::rescale_i128(self.raw, u32::from(SCALE), u32::from(TO), round)?;
        Ok(AnyMoney::from_raw(self.currency, raw))
    }
}

impl<const SCALE: u8> fmt::Display for AnyMoney<'_, Fixed<i128, SCALE>> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} ", self.currency.code())?;
        fmt::Display::fmt(&self.display_amount(), f)
    }
}

impl<const SCALE: u8> fmt::Display for AmountDisplay<&AnyMoney<'_, Fixed<i128, SCALE>>> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        display_amount_scaled(self.0.raw, u32::from(SCALE), f)
    }
}

impl<C: StaticCurrency, const SRC: u8> Money<C, Fixed<i128, SRC>> {
    /// Converts this amount into [`Minor<i64>`](crate::Minor).
    ///
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] or [`MoneyError::Inexact`] when the conversion does not fit or is inexact for the given [`Round`].
    pub fn to_minor_i64(self, round: Round) -> Result<Money<C, Minor<i64>>, MoneyError> {
        let wide = i64::try_from(crate::math::rescale::rescale_i128(
            self.raw,
            u32::from(SRC),
            u32::from(C::INFO.scale()),
            round,
        )?)
        .map_err(|_| MoneyError::Overflow)?;
        Ok(Money::new_raw(wide))
    }

    /// Converts this amount into [`Minor<i128>`](crate::Minor).
    ///
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] or [`MoneyError::Inexact`] when the conversion does not fit or is inexact for the given [`Round`].
    pub fn to_minor_i128(self, round: Round) -> Result<Money<C, Minor<i128>>, MoneyError> {
        let raw = crate::math::rescale::rescale_i128(
            self.raw,
            u32::from(SRC),
            u32::from(C::INFO.scale()),
            round,
        )?;
        Ok(Money::new_raw(raw))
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
            u32::from(SRC),
            u32::from(SCALE),
            round,
        )?)
        .map_err(|_| MoneyError::Overflow)?;
        Ok(Money::new_raw(wide))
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
        let raw = crate::math::dec::decimal_from_i128(self.raw, u32::from(SRC), round)?;
        Ok(Money::new_raw(raw))
    }
}

impl<'a, const SRC: u8> AnyMoney<'a, Fixed<i128, SRC>> {
    /// Converts this amount into [`Minor<i64>`](crate::Minor).
    ///
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] or [`MoneyError::Inexact`] when the conversion does not fit or is inexact for the given [`Round`].
    pub fn to_minor_i64(self, round: Round) -> Result<AnyMoney<'a, Minor<i64>>, MoneyError> {
        let wide = i64::try_from(crate::math::rescale::rescale_i128(
            self.raw,
            u32::from(SRC),
            u32::from(self.currency.scale()),
            round,
        )?)
        .map_err(|_| MoneyError::Overflow)?;
        Ok(AnyMoney::from_raw(self.currency, wide))
    }

    /// Converts this amount into [`Minor<i128>`](crate::Minor).
    ///
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] or [`MoneyError::Inexact`] when the conversion does not fit or is inexact for the given [`Round`].
    pub fn to_minor_i128(self, round: Round) -> Result<AnyMoney<'a, Minor<i128>>, MoneyError> {
        let raw = crate::math::rescale::rescale_i128(
            self.raw,
            u32::from(SRC),
            u32::from(self.currency.scale()),
            round,
        )?;
        Ok(AnyMoney::from_raw(self.currency, raw))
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
            u32::from(SRC),
            u32::from(SCALE),
            round,
        )?)
        .map_err(|_| MoneyError::Overflow)?;
        Ok(AnyMoney::from_raw(self.currency, wide))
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
        let raw = crate::math::dec::decimal_from_i128(self.raw, u32::from(SRC), round)?;
        Ok(AnyMoney::from_raw(self.currency, raw))
    }
}

impl<C: CurrencyKind, const SCALE: u8> Money<C, Fixed<i64, SCALE>> {
    /// Changes the fixed scale, keeping the `i64` width.
    ///
    /// Widening that only appends zeros is exact. Narrowing uses the rounding mode.
    /// [`Round::Unnecessary`](crate::Round::Unnecessary) fails when a nonzero digit
    /// would be discarded. Brands use this method too (`C: CurrencyKind`).
    ///
    /// # Errors
    ///
    /// Returns [`MoneyError::Inexact`] when the rounding mode is [`Round::Unnecessary`] and
    /// the scale change is not exact, and [`MoneyError::Overflow`] when the
    /// result does not fit in `i64`.
    ///
    /// # Examples
    ///
    /// Five units at scale 3 are half a scale-2 unit. Half-even stays on the
    /// even quotient. Half-up moves away from zero.
    ///
    /// ```
    /// # fn main() -> Result<(), karats::MoneyError> {
    /// use karats::{define_currency, Fixed, Money, MoneyError, Round};
    ///
    /// define_currency!(Usd, "USD", 2);
    /// let half = Money::<Usd, Fixed<i64, 3>>::from_raw(5);
    /// assert_eq!(half.rescale::<2>(Round::HalfEven)?.raw(), 0);
    /// assert_eq!(half.rescale::<2>(Round::HalfUp)?.raw(), 1);
    /// assert_eq!(
    ///     half.rescale::<2>(Round::Unnecessary),
    ///     Err(MoneyError::Inexact)
    /// );
    /// # Ok(())
    /// # }
    /// ```
    pub fn rescale<const TO: u8>(
        self,
        round: Round,
    ) -> Result<Money<C, Fixed<i64, TO>>, MoneyError> {
        let raw =
            crate::math::rescale::rescale_i64(self.raw, u32::from(SCALE), u32::from(TO), round)?;
        Ok(Money::new_raw(raw))
    }
}

impl<C: CurrencyKind, const SCALE: u8> Money<C, Fixed<i128, SCALE>> {
    /// Changes the fixed scale, keeping the same integer width.
    ///
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] or [`MoneyError::Inexact`] when the conversion
    /// does not fit or is inexact for the given [`Round`].
    pub fn rescale<const TO: u8>(
        self,
        round: Round,
    ) -> Result<Money<C, Fixed<i128, TO>>, MoneyError> {
        let raw =
            crate::math::rescale::rescale_i128(self.raw, u32::from(SCALE), u32::from(TO), round)?;
        Ok(Money::new_raw(raw))
    }
}

impl<C: StaticCurrency, const SCALE: u8> Default for Money<C, Fixed<i64, SCALE>> {
    fn default() -> Self {
        Self::zero()
    }
}

impl<C: StaticCurrency, const SCALE: u8> Money<C, Fixed<i64, SCALE>> {
    /// Creates a zero amount for `C`.
    #[must_use]
    pub fn zero() -> Self {
        Self::new_raw(0)
    }

    /// Creates an amount from an `i64` minor-unit count.
    ///
    /// # Panics
    ///
    /// Panics when the minor count does not fit at this fixed scale or is not exact.
    #[must_use]
    pub fn from_minor(minor: i64) -> Self {
        let raw = expect_money(crate::math::rescale::rescale_i64(
            minor,
            u32::from(C::INFO.scale()),
            u32::from(SCALE),
            Round::Unnecessary,
        ));
        Self::new_raw(raw)
    }

    /// Creates an amount from a whole number of major units.
    ///
    /// # Panics
    ///
    /// Panics when `major * 10^SCALE` does not fit.
    #[must_use]
    pub fn from_major(major: i64) -> Self {
        let Some(factor) = crate::math::pow10::pow10_i64(u32::from(SCALE)) else {
            if major == 0 {
                return Self::new_raw(0);
            }
            panic!("money value overflowed");
        };
        let Some(raw) = major.checked_mul(factor) else {
            panic!("money value overflowed");
        };
        Self::new_raw(raw)
    }

    /// Parses display text `CODE amount` (one ASCII space, case-sensitive code).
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

    /// Parses a plain decimal amount with no currency code, rounded to fixed scale `SCALE`.
    ///
    /// # Errors
    ///
    /// Returns [`MoneyError::InvalidAmount`] for malformed text,
    /// [`MoneyError::Inexact`] when the rounding mode is [`Round::Unnecessary`] and rounding
    /// would discard a nonzero digit, and [`MoneyError::Overflow`] when the result
    /// does not fit.
    pub fn parse_amount(amount: &str, round: Round) -> Result<Self, MoneyError> {
        C::INFO
            .parse_fixed_i64::<SCALE>(amount, round)
            .map(Self::new_raw)
    }

    /// Returns a wrapper that formats the amount without the currency code (see [`AmountDisplay`]).
    #[must_use]
    pub fn display_amount(&self) -> AmountDisplay<&Self> {
        AmountDisplay(self)
    }
}

impl<C: StaticCurrency, const SCALE: u8> Default for Money<C, Fixed<i128, SCALE>> {
    fn default() -> Self {
        Self::zero()
    }
}

impl<C: StaticCurrency, const SCALE: u8> Money<C, Fixed<i128, SCALE>> {
    /// Creates a zero amount for `C`.
    #[must_use]
    pub fn zero() -> Self {
        Self::new_raw(0)
    }

    /// Creates an amount from an `i64` minor-unit count.
    ///
    /// # Panics
    ///
    /// Panics when the minor count does not fit at this fixed scale or is not exact.
    #[must_use]
    pub fn from_minor(minor: i64) -> Self {
        let raw = expect_money(crate::math::rescale::rescale_i64_to_i128(
            minor,
            u32::from(C::INFO.scale()),
            u32::from(SCALE),
            Round::Unnecessary,
        ));
        Self::new_raw(raw)
    }

    /// Creates an amount from a whole number of major units.
    #[must_use]
    pub fn from_major(major: i64) -> Self {
        // `SCALE` is at most 15 and `major` is `i64`, so the product fits in `i128`.
        let factor = crate::math::pow10::pow10_i128(u32::from(SCALE))
            .expect("SCALE is at most MAX_CURRENCY_SCALE");
        Self::new_raw((major as i128) * factor)
    }

    /// Parses display text `CODE amount` (one ASCII space, case-sensitive code).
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

    /// Parses a plain decimal amount with no currency code, rounded to fixed scale `SCALE`.
    ///
    /// # Errors
    ///
    /// Returns [`MoneyError::InvalidAmount`] for malformed text,
    /// [`MoneyError::Inexact`] when the rounding mode is [`Round::Unnecessary`] and rounding
    /// would discard a nonzero digit, and [`MoneyError::Overflow`] when the result
    /// does not fit.
    pub fn parse_amount(amount: &str, round: Round) -> Result<Self, MoneyError> {
        C::INFO
            .parse_fixed_i128::<SCALE>(amount, round)
            .map(Self::new_raw)
    }

    /// Returns a wrapper that formats the amount without the currency code (see [`AmountDisplay`]).
    #[must_use]
    pub fn display_amount(&self) -> AmountDisplay<&Self> {
        AmountDisplay(self)
    }
}

impl<C: StaticCurrency, const SCALE: u8> FromStr for Money<C, Fixed<i64, SCALE>> {
    type Err = MoneyError;
    fn from_str(text: &str) -> Result<Self, MoneyError> {
        Self::parse(text, Round::Unnecessary)
    }
}

impl<C: StaticCurrency, const SCALE: u8> FromStr for Money<C, Fixed<i128, SCALE>> {
    type Err = MoneyError;
    fn from_str(text: &str) -> Result<Self, MoneyError> {
        Self::parse(text, Round::Unnecessary)
    }
}

impl<const SCALE: u8> FromStr for AnyMoney<'_, Fixed<i64, SCALE>> {
    type Err = MoneyError;
    fn from_str(text: &str) -> Result<Self, MoneyError> {
        Self::parse_registered(text, Round::Unnecessary)
    }
}

impl<const SCALE: u8> FromStr for AnyMoney<'_, Fixed<i128, SCALE>> {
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

    define_currency!(DaUsd, "FAUSD", 2);

    fn assert_show<T: fmt::Display>(expected: &str, value: T) {
        let mut buf = [0u8; 128];
        let len = write_display_to_buf(value, &mut buf);
        let got = unsafe { core::str::from_utf8_unchecked(&buf[..len]) };
        assert_eq!(got, expected);
    }

    #[test]
    fn fixed_i64_money_display_amount() {
        let m = Money::<DaUsd, Fixed<i64, 4>>::from_raw(199_950);
        assert_show("19.9950", m.display_amount());
        assert_show(
            "-9223372036854775808",
            Money::<DaUsd, Fixed<i64, 0>>::from_raw(i64::MIN).display_amount(),
        );
    }

    #[test]
    fn fixed_i64_any_display_amount() {
        let c = *DaUsd::INFO;
        let any = AnyMoney::<Fixed<i64, 4>>::from_raw(c, 199_950);
        assert_show("19.9950", any.display_amount());
    }

    #[test]
    fn fixed_i128_money_display_amount() {
        let m = Money::<DaUsd, Fixed<i128, 4>>::from_raw(199_950);
        assert_show("19.9950", m.display_amount());
        assert_show(
            "-17014118346046923173168730371588410.5728",
            Money::<DaUsd, Fixed<i128, 4>>::from_raw(i128::MIN).display_amount(),
        );
    }

    #[test]
    fn fixed_i128_any_display_amount() {
        let c = *DaUsd::INFO;
        assert_show(
            "0.0000",
            AnyMoney::<Fixed<i128, 4>>::from_raw(c, 0).display_amount(),
        );
    }

    #[test]
    fn fixed_i64_money_display() {
        let m = Money::<DaUsd, Fixed<i64, 4>>::from_raw(199_950);
        assert_show("FAUSD 19.9950", m);
        assert_show("FAUSD -0.0005", Money::<DaUsd, Fixed<i64, 4>>::from_raw(-5));
        assert_show(
            "FAUSD -9223372036854775808",
            Money::<DaUsd, Fixed<i64, 0>>::from_raw(i64::MIN),
        );
    }

    #[test]
    fn fixed_i64_any_display() {
        let c = *DaUsd::INFO;
        assert_show(
            "FAUSD 19.9950",
            AnyMoney::<Fixed<i64, 4>>::from_raw(c, 199_950),
        );
        assert_show("FAUSD -0.0005", AnyMoney::<Fixed<i64, 4>>::from_raw(c, -5));
    }

    #[test]
    fn fixed_i128_money_display() {
        let m = Money::<DaUsd, Fixed<i128, 4>>::from_raw(199_950);
        assert_show("FAUSD 19.9950", m);
        assert_show(
            "FAUSD -17014118346046923173168730371588410.5728",
            Money::<DaUsd, Fixed<i128, 4>>::from_raw(i128::MIN),
        );
    }

    #[test]
    fn fixed_i128_any_display() {
        let c = *DaUsd::INFO;
        assert_show("FAUSD 0.0000", AnyMoney::<Fixed<i128, 4>>::from_raw(c, 0));
        assert_show(
            "FAUSD -17014118346046923173168730371588410.5728",
            AnyMoney::<Fixed<i128, 4>>::from_raw(c, i128::MIN),
        );
    }

    #[test]
    fn fixed_display_honors_sign_plus_and_width_on_amount_only() {
        let m = Money::<DaUsd, Fixed<i64, 4>>::from_raw(10_000);
        assert_show("FAUSD +1.0000", format_args!("{:+}", m));
        assert_show("FAUSD 00001.0000", format_args!("{:010}", m));
    }
}

#[cfg(test)]
mod parse_amount_tests {
    use super::*;
    use crate::text::write_display_to_buf;
    use crate::{AnyMoney, Money, StaticCurrency, define_currency};

    define_currency!(DaUsd, "FAUSD", 2);

    const SCALE: u8 = 4;

    #[test]
    fn fixed_parse_amount() {
        let c = *DaUsd::INFO;
        assert_eq!(
            Money::<DaUsd, Fixed<i64, SCALE>>::parse_amount("1.00001", Round::Unnecessary),
            Err(MoneyError::Inexact)
        );
        assert_eq!(
            Money::<DaUsd, Fixed<i64, SCALE>>::parse_amount("USD 1.0000", Round::Unnecessary),
            Err(MoneyError::InvalidAmount)
        );
        let m = Money::<DaUsd, Fixed<i128, SCALE>>::from_raw(199_950_i128);
        let mut buf = [0u8; 128];
        let len = write_display_to_buf(m.display_amount(), &mut buf);
        let text = unsafe { core::str::from_utf8_unchecked(&buf[..len]) };
        assert_eq!(
            Money::<DaUsd, Fixed<i128, SCALE>>::parse_amount(text, Round::Unnecessary)
                .unwrap()
                .raw(),
            m.raw()
        );
        assert_eq!(
            AnyMoney::<Fixed<i64, SCALE>>::parse_amount(c, "19.9950", Round::Unnecessary)
                .unwrap()
                .raw(),
            199_950
        );
        assert_eq!(
            Money::<DaUsd, Fixed<i64, SCALE>>::parse_amount(".5000", Round::Unnecessary)
                .unwrap()
                .raw(),
            5_000
        );
        assert_eq!(
            Money::<DaUsd, Fixed<i128, SCALE>>::parse_amount("1.", Round::Unnecessary)
                .unwrap()
                .raw(),
            10_000_i128
        );
        assert_eq!(
            Money::<DaUsd, Fixed<i64, SCALE>>::parse_amount("+.5000", Round::Unnecessary)
                .unwrap()
                .raw(),
            5_000
        );
        for bad in ["", ".", "-.", "+", "+.", "++1"] {
            assert_eq!(
                Money::<DaUsd, Fixed<i64, SCALE>>::parse_amount(bad, Round::Down),
                Err(MoneyError::InvalidAmount),
                "{bad}"
            );
        }
    }
}
