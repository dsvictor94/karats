//! `rust_decimal::Decimal` store. Scale lives in the decimal, not in the currency.
//!
//! [`Eq`](Eq), [`Hash`](core::hash::Hash), and [`Ord`](Ord) follow `rust_decimal`:
//! `1.50` and `1.5` compare and hash equal. [`Display`](core::fmt::Display) and
//! serde keep the stored scale, so those two values can still render differently.

#![allow(clippy::double_must_use)]

use core::fmt;
use core::str::FromStr;

use super::sealed::Sealed;
use super::{CoreArithmetic, ExactScaleBy, ScaleBy, Store};
use crate::amount_display::AmountDisplay;
use crate::currency::StaticCurrency;
use crate::error::MoneyError;
use crate::text::{self as format, display_amount_scaled};

use crate::any_money::AnyMoney;
use crate::money::Money;
use crate::round::Round;
use crate::store::{Fixed, Minor};
use rust_decimal::Decimal;

fn expect_money<T>(result: Result<T, MoneyError>) -> T {
    match result {
        Ok(value) => value,
        Err(MoneyError::Inexact) => panic!("money value is not exact"),
        Err(_) => panic!("money value overflowed"),
    }
}

/// Stores amounts as `rust_decimal::Decimal` (16 bytes). Requires the `decimal` feature.
#[cfg_attr(docsrs, doc(cfg(feature = "decimal")))]
#[derive(Copy, Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct Dec;

impl Sealed for Dec {}

impl Store for Dec {
    type Raw = Decimal;

    #[inline]
    fn checked_ratio_raw(lhs: Decimal, rhs: Decimal) -> Result<crate::Ratio, MoneyError> {
        crate::math::dec::dec_checked_ratio_raw(lhs, rhs)
    }
}

impl CoreArithmetic for Dec {
    #[inline]
    fn zero_raw() -> Decimal {
        Decimal::ZERO
    }
    #[inline]
    fn checked_add_raw(lhs: Decimal, rhs: Decimal) -> Result<Decimal, MoneyError> {
        lhs.checked_add(rhs).ok_or(MoneyError::Overflow)
    }
    #[inline]
    fn checked_sub_raw(lhs: Decimal, rhs: Decimal) -> Result<Decimal, MoneyError> {
        lhs.checked_sub(rhs).ok_or(MoneyError::Overflow)
    }
    #[inline]
    fn checked_neg_raw(raw: Decimal) -> Result<Decimal, MoneyError> {
        Ok(-raw)
    }
    #[inline]
    fn checked_rem_raw(lhs: Decimal, rhs: Decimal) -> Result<Decimal, MoneyError> {
        if rhs.is_zero() {
            return Err(MoneyError::DivisionByZero);
        }
        lhs.checked_rem(rhs).ok_or(MoneyError::Overflow)
    }
    #[inline]
    fn is_zero_raw(raw: Decimal) -> bool {
        raw.is_zero()
    }
    #[inline]
    fn is_positive_raw(raw: Decimal) -> bool {
        !raw.is_zero() && !raw.is_sign_negative()
    }
    #[inline]
    fn is_negative_raw(raw: Decimal) -> bool {
        !raw.is_zero() && raw.is_sign_negative()
    }
    #[inline]
    fn signum_raw(raw: Decimal) -> i8 {
        if raw.is_zero() {
            0
        } else if raw.is_sign_negative() {
            -1
        } else {
            1
        }
    }
    #[inline]
    fn checked_abs_raw(raw: Decimal) -> Result<Decimal, MoneyError> {
        Ok(raw.abs())
    }
}

impl ScaleBy<i64> for Dec {
    #[inline]
    fn checked_mul_raw(raw: Decimal, scalar: i64, round: Round) -> Result<Decimal, MoneyError> {
        crate::math::dec::dec_checked_mul_raw_i64(raw, scalar, round)
    }
    #[inline]
    fn checked_div_raw(raw: Decimal, scalar: i64, round: Round) -> Result<Decimal, MoneyError> {
        crate::math::dec::dec_checked_div_raw_i64(raw, scalar, round)
    }
}

impl ScaleBy<Decimal> for Dec {
    #[inline]
    fn checked_mul_raw(raw: Decimal, scalar: Decimal, round: Round) -> Result<Decimal, MoneyError> {
        crate::math::dec::dec_checked_mul_raw_decimal(raw, scalar, round)
    }
    #[inline]
    fn checked_div_raw(raw: Decimal, scalar: Decimal, round: Round) -> Result<Decimal, MoneyError> {
        crate::math::dec::dec_checked_div_raw_decimal(raw, scalar, round)
    }
}

impl ExactScaleBy<i64> for Dec {}

impl ExactScaleBy<Decimal> for Dec {}

impl ScaleBy<crate::Ratio> for Dec {
    #[inline]
    fn checked_mul_raw(
        raw: Decimal,
        scalar: crate::Ratio,
        round: Round,
    ) -> Result<Decimal, MoneyError> {
        crate::math::dec::dec_scale_mul_ratio(raw, scalar, round)
    }
    #[inline]
    fn checked_div_raw(
        raw: Decimal,
        scalar: crate::Ratio,
        round: Round,
    ) -> Result<Decimal, MoneyError> {
        crate::math::dec::dec_scale_div_ratio(raw, scalar, round)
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
    /// Creates a zero amount in `currency`.
    pub fn zero(currency: crate::currency::Currency<'a>) -> Self {
        Self::from_raw(currency, Decimal::ZERO)
    }

    /// Whole major units (no currency scale).
    pub fn from_major(currency: crate::currency::Currency<'a>, major: i64) -> Self {
        Self::from_raw(currency, Decimal::from(major))
    }

    /// Creates an amount from an `i64` minor-unit count at the currency scale.
    pub fn from_minor(currency: crate::currency::Currency<'a>, minor: i64) -> Self {
        let raw = expect_money(crate::math::dec::decimal_from_i128(
            i128::from(minor),
            u32::from(currency.scale()),
            Round::Unnecessary,
        ));
        Self::from_raw(currency, raw)
    }

    /// Parses display text `CODE amount` for the given `currency` (case-sensitive code).
    ///
    /// # Errors
    ///
    /// Returns [`MoneyError::InvalidAmount`] when the tag is missing, the spacing is wrong,
    /// or the amount is malformed;
    /// [`MoneyError::CurrencyMismatch`] when the code is not the expected currency;
    /// [`MoneyError::Overflow`] when the coefficient does not fit;
    /// and [`MoneyError::Inexact`] when the rounding mode is [`Round::Unnecessary`] and a nonzero digit
    /// would be discarded.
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
    /// registry (case-sensitive) and then parses the amount into the [`Dec`](crate::Dec) store.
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

    /// Parses a plain decimal amount with no currency code; scale is kept in the [`Dec`](crate::Dec) store.
    ///
    /// # Errors
    ///
    /// Returns [`MoneyError::InvalidAmount`] when the text is malformed,
    /// [`MoneyError::Overflow`] when the integer part overflows or the rounded
    /// value does not fit, and [`MoneyError::Inexact`] under [`Round::Unnecessary`]
    /// when rounding would be required.
    pub fn parse_amount(
        currency: crate::currency::Currency<'a>,
        amount: &str,
        round: Round,
    ) -> Result<Self, MoneyError> {
        parse_decimal_amount(amount, round).map(|raw| Self::from_raw(currency, raw))
    }

    /// Returns a wrapper that formats the amount without the currency code (see [`AmountDisplay`]).
    pub fn display_amount(&self) -> AmountDisplay<&Self> {
        AmountDisplay(self)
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

// `*` is the exact product. It panics when that product's coefficient does not
// fit in 96 bits or its scale does not fit in 28 without dropping a nonzero
// digit. Callers who want a rounded result use `checked_mul`.

impl<C: StaticCurrency> Default for Money<C, Dec> {
    fn default() -> Self {
        Self::zero()
    }
}

impl<C: StaticCurrency> Money<C, Dec> {
    /// Creates a zero amount for `C`.
    #[must_use]
    pub fn zero() -> Self {
        Self::new_raw(Decimal::ZERO)
    }

    /// Whole major units (no currency scale).
    pub fn from_major(major: i64) -> Self {
        Self::new_raw(Decimal::from(major))
    }

    /// Creates an amount from an `i64` minor-unit count at `C`'s scale.
    pub fn from_minor(minor: i64) -> Self {
        let raw = expect_money(crate::math::dec::decimal_from_i128(
            i128::from(minor),
            u32::from(C::INFO.scale()),
            Round::Unnecessary,
        ));
        Self::new_raw(raw)
    }

    /// Parse into [`Dec`](crate::Dec).
    ///
    /// Parses display text `CODE amount` for `C` (case-sensitive code).
    ///
    /// # Errors
    ///
    /// Returns [`MoneyError::InvalidAmount`] when the tag is missing, the spacing is wrong,
    /// or the amount is malformed;
    /// [`MoneyError::CurrencyMismatch`] when the code is not the expected currency;
    /// [`MoneyError::Overflow`] when the coefficient does not fit;
    /// and [`MoneyError::Inexact`] when the rounding mode is [`Round::Unnecessary`] and a nonzero digit
    /// would be discarded.
    pub fn parse(text: &str, round: Round) -> Result<Self, MoneyError> {
        let (code, amount) = format::split_code_amount(text)?;
        if code != C::INFO.code() {
            return Err(MoneyError::CurrencyMismatch);
        }
        Self::parse_amount(amount, round)
    }

    /// Parses a plain decimal amount with no currency code; scale is kept in the [`Dec`](crate::Dec) store.
    ///
    /// # Errors
    ///
    /// Returns [`MoneyError::InvalidAmount`] when the text is malformed,
    /// [`MoneyError::Overflow`] when the integer part overflows or the rounded
    /// value does not fit, and [`MoneyError::Inexact`] under [`Round::Unnecessary`]
    /// when rounding would be required.
    pub fn parse_amount(amount: &str, round: Round) -> Result<Self, MoneyError> {
        parse_decimal_amount(amount, round).map(Self::new_raw)
    }

    /// Returns a wrapper that formats the amount without the currency code (see [`AmountDisplay`]).
    pub fn display_amount(&self) -> AmountDisplay<&Self> {
        AmountDisplay(self)
    }

    /// Converts this amount into [`Minor<i64>`](crate::Minor).
    ///
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] or [`MoneyError::Inexact`] when the conversion does not fit or is inexact for the given [`Round`].
    pub fn to_minor_i64(self, round: Round) -> Result<Money<C, Minor<i64>>, MoneyError> {
        let wide = decimal_to_int(self.raw, C::INFO.scale(), round)?;
        Ok(Money::new_raw(
            i64::try_from(wide).map_err(|_| MoneyError::Overflow)?,
        ))
    }

    /// Converts this amount into [`Minor<i128>`](crate::Minor).
    ///
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] or [`MoneyError::Inexact`] when the conversion does not fit or is inexact for the given [`Round`].
    pub fn to_minor_i128(self, round: Round) -> Result<Money<C, Minor<i128>>, MoneyError> {
        let raw = decimal_to_int(self.raw, C::INFO.scale(), round)?;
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
        let wide = decimal_to_int(self.raw, SCALE, round)?;
        Ok(Money::new_raw(
            i64::try_from(wide).map_err(|_| MoneyError::Overflow)?,
        ))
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
        let raw = decimal_to_int(self.raw, SCALE, round)?;
        Ok(Money::new_raw(raw))
    }
}

impl<'a> AnyMoney<'a, Dec> {
    /// Converts this amount into [`Minor<i64>`](crate::Minor).
    ///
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

    /// Converts this amount into [`Minor<i128>`](crate::Minor).
    ///
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] or [`MoneyError::Inexact`] when the conversion does not fit or is inexact for the given [`Round`].
    pub fn to_minor_i128(self, round: Round) -> Result<AnyMoney<'a, Minor<i128>>, MoneyError> {
        let raw = decimal_to_int(self.raw, self.currency.scale(), round)?;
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
        let wide = decimal_to_int(self.raw, SCALE, round)?;
        Ok(AnyMoney::from_raw(
            self.currency,
            i64::try_from(wide).map_err(|_| MoneyError::Overflow)?,
        ))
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
        let raw = decimal_to_int(self.raw, SCALE, round)?;
        Ok(AnyMoney::from_raw(self.currency, raw))
    }
}

pub(crate) fn decimal_to_int(raw: Decimal, to_scale: u8, round: Round) -> Result<i128, MoneyError> {
    crate::math::rescale::rescale_i128(raw.mantissa(), raw.scale(), u32::from(to_scale), round)
}

impl<C: StaticCurrency> FromStr for Money<C, Dec> {
    type Err = MoneyError;
    fn from_str(text: &str) -> Result<Self, MoneyError> {
        Self::parse(text, Round::Unnecessary)
    }
}

impl FromStr for AnyMoney<'_, Dec> {
    type Err = MoneyError;
    fn from_str(text: &str) -> Result<Self, MoneyError> {
        Self::parse_registered(text, Round::Unnecessary)
    }
}

fn parse_decimal_amount(text: &str, round: Round) -> Result<Decimal, MoneyError> {
    crate::math::dec::parse_decimal_text(text, round)
}

#[cfg(test)]
mod display_amount_tests {
    use super::*;
    use crate::text::write_display_to_buf;
    use crate::{AnyMoney, Money, StaticCurrency, define_currency};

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
        assert_show("7.9228162514264337593543950335", m.display_amount());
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
    use crate::text::write_display_to_buf;
    use crate::{Money, define_currency};

    define_currency!(DaUsd, "DAUSX", 2);

    #[test]
    fn dec_parse_amount() {
        assert_eq!(
            Money::<DaUsd, Dec>::parse_amount("USD 1.00", Round::Unnecessary),
            Err(MoneyError::InvalidAmount)
        );
        let m = Money::<DaUsd, Dec>::from_raw(Decimal::new(150, 2));
        let mut buf = [0u8; 128];
        let len = write_display_to_buf(m.display_amount(), &mut buf);
        let text = unsafe { core::str::from_utf8_unchecked(&buf[..len]) };
        assert_eq!(
            Money::<DaUsd, Dec>::parse_amount(text, Round::Unnecessary)
                .unwrap()
                .raw(),
            m.raw()
        );
        let half = Money::<DaUsd, Dec>::parse_amount(".5", Round::Unnecessary).unwrap();
        assert_eq!(half.raw(), Decimal::new(5, 1));
        let whole = Money::<DaUsd, Dec>::parse_amount("1.", Round::Unnecessary).unwrap();
        assert_eq!(whole.raw(), Decimal::new(1, 0));
        let neg = Money::<DaUsd, Dec>::parse_amount("-.5", Round::Unnecessary).unwrap();
        assert_eq!(neg.raw(), Decimal::new(-5, 1));
        let plus_half = Money::<DaUsd, Dec>::parse_amount("+1.5", Round::Unnecessary).unwrap();
        assert_eq!(plus_half.raw(), Decimal::new(15, 1));
        for bad in ["", ".", "-.", "+", "+.", "++1", "1e2"] {
            assert_eq!(
                Money::<DaUsd, Dec>::parse_amount(bad, Round::Down),
                Err(MoneyError::InvalidAmount),
                "{bad}"
            );
        }
    }
}
