//! Bind one runtime [`Currency`] to a unique generativity brand.
//!
//! Amounts minted by the guard are [`Money<BrandedCurrency<'id>, _>`](crate::Money).
//! The brand is the lifetime. The amount is still only the raw value.

use core::fmt;
use core::marker::PhantomData;

use generativity::Id;

use crate::currency::{Currency, CurrencyKind, StaticCurrency};
use crate::error::MoneyError;
use crate::money::{AnyMoney, Money};
use crate::round::Round;
#[cfg(feature = "decimal")]
use crate::store::Dec;
use crate::store::{Fixed, Minor, Store};

/// Zero-sized marker. Invariant in `'id` because it holds [`Id<'id>`].
///
/// No public constructor. Only [`CurrencyGuard`] mints a lifetime that names one.
#[derive(PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct BrandedCurrency<'id> {
    _brand: PhantomData<Id<'id>>,
}

impl Copy for BrandedCurrency<'_> {}
impl Clone for BrandedCurrency<'_> {
    fn clone(&self) -> Self {
        *self
    }
}

impl fmt::Debug for BrandedCurrency<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("BrandedCurrency")
    }
}

impl crate::currency::sealed::Sealed for BrandedCurrency<'_> {}

impl CurrencyKind for BrandedCurrency<'_> {}

/// A [`Currency`] tied to one `generativity` brand and a default [`Store`].
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct CurrencyGuard<'id, 'a, R: Store = Minor<i64>> {
    id: Id<'id>,
    currency: Currency<'a>,
    _store: PhantomData<fn(R) -> R>,
}

impl<'id, 'a, R: Store> CurrencyGuard<'id, 'a, R> {
    #[must_use]
    pub fn with_store<S: Store>(&self) -> CurrencyGuard<'id, 'a, S> {
        CurrencyGuard {
            id: self.id,
            currency: self.currency,
            _store: PhantomData,
        }
    }

    pub fn currency(&self) -> Currency<'a> {
        let _ = &self.id;
        self.currency
    }

    /// Wraps `raw` as branded money in store `R`.
    #[must_use]
    pub fn from_raw(&self, raw: R::Raw) -> Money<BrandedCurrency<'id>, R> {
        let _ = self;
        Money::new_raw(raw)
    }

    /// # Errors
    ///
    /// Returns [`MoneyError::CurrencyMismatch`] when `any` does not match this guard's currency.
    pub fn try_brand(
        &self,
        any: &AnyMoney<'_, R>,
    ) -> Result<Money<BrandedCurrency<'id>, R>, MoneyError> {
        self.matches(any.currency())?;
        Ok(Money::new_raw(any.raw()))
    }

    pub fn to_any(&self, money: Money<BrandedCurrency<'id>, R>) -> AnyMoney<'a, R> {
        AnyMoney::from_raw(self.currency, money.raw())
    }

    /// # Errors
    ///
    /// Returns [`MoneyError::CurrencyMismatch`] when `C::INFO` differs from this guard's currency.
    pub fn try_from_static<C: StaticCurrency>(
        &self,
        money: Money<C, R>,
    ) -> Result<Money<BrandedCurrency<'id>, R>, MoneyError> {
        self.matches(*C::INFO)?;
        Ok(Money::new_raw(money.raw()))
    }

    /// # Errors
    ///
    /// Returns [`MoneyError::CurrencyMismatch`] when this guard's currency differs from `C::INFO`.
    pub fn try_into_static<C: StaticCurrency>(
        &self,
        money: Money<BrandedCurrency<'id>, R>,
    ) -> Result<Money<C, R>, MoneyError> {
        self.matches(*C::INFO)?;
        Ok(Money::new_raw(money.raw()))
    }

    /// # Errors
    ///
    /// Returns [`MoneyError::CurrencyMismatch`] when the other guard's currency differs.
    pub fn try_adopt<'other>(
        &self,
        other: &CurrencyGuard<'other, '_, R>,
        money: Money<BrandedCurrency<'other>, R>,
    ) -> Result<Money<BrandedCurrency<'id>, R>, MoneyError> {
        self.matches(other.currency)?;
        Ok(Money::new_raw(money.raw()))
    }

    fn matches(&self, other: Currency<'_>) -> Result<(), MoneyError> {
        if self.currency == other {
            Ok(())
        } else {
            Err(MoneyError::CurrencyMismatch)
        }
    }
}

impl<'id, 'a> CurrencyGuard<'id, 'a, Minor<i64>> {
    /// Consumes the unique guard. The currency is code and scale only.
    ///
    /// Only [`generativity::Guard::new`](generativity::Guard::new) forges a
    /// brand without the guarantees of [`generativity::make_guard!`].
    pub fn bind(guard: generativity::Guard<'id>, currency: Currency<'a>) -> Self {
        Self {
            id: guard.into(),
            currency,
            _store: PhantomData,
        }
    }
}

impl<'id> CurrencyGuard<'id, '_, Minor<i64>> {
    #[must_use]
    pub fn zero(&self) -> Money<BrandedCurrency<'id>, Minor<i64>> {
        Money::new_raw(0i64)
    }

    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] when any checked addition fails.
    pub fn try_sum(
        &self,
        iter: impl IntoIterator<Item = Money<BrandedCurrency<'id>, Minor<i64>>>,
    ) -> Result<Money<BrandedCurrency<'id>, Minor<i64>>, MoneyError> {
        let mut acc = self.zero();
        for item in iter {
            acc = acc.checked_add(item)?;
        }
        Ok(acc)
    }

    /// # Panics
    ///
    /// Panics when [`Self::try_sum`] would return [`MoneyError::Overflow`].
    pub fn sum(
        &self,
        iter: impl IntoIterator<Item = Money<BrandedCurrency<'id>, Minor<i64>>>,
    ) -> Money<BrandedCurrency<'id>, Minor<i64>> {
        self.try_sum(iter).expect("money sum overflowed")
    }

    /// # Panics
    ///
    /// Panics when major units do not fit in minor units.
    pub fn from_major(&self, major: i64) -> Money<BrandedCurrency<'id>, Minor<i64>> {
        self.from_raw(
            self.currency
                .major_to_minor(major)
                .expect("money value overflowed"),
        )
    }

    /// Minor units at this currency's scale.
    pub fn from_minor(&self, minor: i64) -> Money<BrandedCurrency<'id>, Minor<i64>> {
        self.from_raw(minor)
    }

    /// Parses a plain decimal amount at this currency's minor scale (no code tag).
    ///
    /// # Errors
    ///
    /// Same as [`Money::parse_amount`](crate::Money::parse_amount) on [`Minor<i64>`](crate::Minor).
    pub fn parse_amount(
        &self,
        amount: &str,
        round: Round,
    ) -> Result<Money<BrandedCurrency<'id>, Minor<i64>>, MoneyError> {
        self.currency
            .parse(amount, round)
            .map(|minor| self.from_raw(minor))
    }

    /// Parses display text `CODE amount` for this guard's currency (case-sensitive code).
    ///
    /// # Errors
    ///
    /// Returns [`MoneyError::InvalidAmount`] for malformed text, a missing code tag, or bad spacing;
    /// [`MoneyError::CurrencyMismatch`] when the code does not match the expected currency.
    /// or extra spaces in the tag; [`MoneyError::Inexact`] when `round` is [`Round::Unnecessary`]
    /// and rounding would discard a nonzero digit; and [`MoneyError::Overflow`] when the result
    /// does not fit.
    pub fn parse(
        &self,
        text: &str,
        round: Round,
    ) -> Result<Money<BrandedCurrency<'id>, Minor<i64>>, MoneyError> {
        let (code, amount) = crate::format::split_code_amount(text)?;
        if code != self.currency.code() {
            return Err(MoneyError::CurrencyMismatch);
        }
        self.parse_amount(amount, round)
    }

    /// Widens to [`Minor<i128>`](crate::Minor).
    #[must_use]
    pub fn to_minor_i128(
        &self,
        money: Money<BrandedCurrency<'id>, Minor<i64>>,
    ) -> Money<BrandedCurrency<'id>, Minor<i128>> {
        let _ = self;
        Money::new_raw(i128::from(money.raw()))
    }

    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] or [`MoneyError::Inexact`] when the conversion
    /// does not fit or is inexact for the given [`Round`].
    pub fn to_fixed_i64<const SCALE: u8>(
        &self,
        money: Money<BrandedCurrency<'id>, Minor<i64>>,
        round: Round,
    ) -> Result<Money<BrandedCurrency<'id>, Fixed<i64, SCALE>>, MoneyError> {
        let wide = crate::cast::rescale_i64(
            money.raw(),
            u32::from(self.currency.scale()),
            u32::from(SCALE),
            round,
        )?;
        Ok(Money::new_raw(wide))
    }

    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] or [`MoneyError::Inexact`] when the conversion
    /// does not fit or is inexact for the given [`Round`].
    pub fn to_fixed_i128<const SCALE: u8>(
        &self,
        money: Money<BrandedCurrency<'id>, Minor<i64>>,
        round: Round,
    ) -> Result<Money<BrandedCurrency<'id>, Fixed<i128, SCALE>>, MoneyError> {
        let raw = crate::cast::rescale_i64_to_i128(
            money.raw(),
            u32::from(self.currency.scale()),
            u32::from(SCALE),
            round,
        )?;
        Ok(Money::new_raw(raw))
    }

    #[cfg(feature = "decimal")]
    #[cfg_attr(docsrs, doc(cfg(feature = "decimal")))]
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] when the value does not fit,
    /// [`MoneyError::Inexact`] under [`Round::Unnecessary`] when rounding would
    /// drop a nonzero digit.
    pub fn to_dec(
        &self,
        money: Money<BrandedCurrency<'id>, Minor<i64>>,
        round: Round,
    ) -> Result<Money<BrandedCurrency<'id>, Dec>, MoneyError> {
        let raw = crate::scalar::decimal_from_i128(
            i128::from(money.raw()),
            u32::from(self.currency.scale()),
            round,
        )?;
        Ok(Money::new_raw(raw))
    }
}

impl<'id> CurrencyGuard<'id, '_, Minor<i128>> {
    #[must_use]
    pub fn zero(&self) -> Money<BrandedCurrency<'id>, Minor<i128>> {
        Money::new_raw(0i128)
    }

    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] when any checked addition fails.
    pub fn try_sum(
        &self,
        iter: impl IntoIterator<Item = Money<BrandedCurrency<'id>, Minor<i128>>>,
    ) -> Result<Money<BrandedCurrency<'id>, Minor<i128>>, MoneyError> {
        let mut acc = self.zero();
        for item in iter {
            acc = acc.checked_add(item)?;
        }
        Ok(acc)
    }

    /// # Panics
    ///
    /// Panics when [`Self::try_sum`] would return [`MoneyError::Overflow`].
    pub fn sum(
        &self,
        iter: impl IntoIterator<Item = Money<BrandedCurrency<'id>, Minor<i128>>>,
    ) -> Money<BrandedCurrency<'id>, Minor<i128>> {
        self.try_sum(iter).expect("money sum overflowed")
    }

    pub fn from_major(&self, major: i64) -> Money<BrandedCurrency<'id>, Minor<i128>> {
        let factor = crate::pow10::pow10_i128(self.currency.scale() as u32).unwrap();
        self.from_raw((major as i128) * factor)
    }

    /// Minor units at this currency's scale (sign-extended to `i128`).
    pub fn from_minor(&self, minor: i64) -> Money<BrandedCurrency<'id>, Minor<i128>> {
        self.from_raw(i128::from(minor))
    }

    /// Parses a plain decimal amount at this currency's minor scale (no code tag).
    pub fn parse_amount(
        &self,
        amount: &str,
        round: Round,
    ) -> Result<Money<BrandedCurrency<'id>, Minor<i128>>, MoneyError> {
        self.currency
            .parse_minor_i128(amount, round)
            .map(|minor| self.from_raw(minor))
    }

    /// Parse at this currency's scale into [`Minor<i128>`](crate::Minor).
    ///
    /// # Errors
    ///
    /// Returns [`MoneyError::InvalidAmount`] for malformed text,
    /// [`MoneyError::Inexact`] when `round` is [`Round::Unnecessary`] and rounding
    /// would discard a nonzero digit, and [`MoneyError::Overflow`] when the result
    /// does not fit.
    pub fn parse(
        &self,
        text: &str,
        round: Round,
    ) -> Result<Money<BrandedCurrency<'id>, Minor<i128>>, MoneyError> {
        let (code, amount) = crate::format::split_code_amount(text)?;
        if code != self.currency.code() {
            return Err(MoneyError::CurrencyMismatch);
        }
        self.parse_amount(amount, round)
    }

      /// Narrows to [`Minor<i64>`](crate::Minor).
    ///
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] when the value does not fit in `i64`.
    pub fn to_minor_i64(
        &self,
        money: Money<BrandedCurrency<'id>, Minor<i128>>,
    ) -> Result<Money<BrandedCurrency<'id>, Minor<i64>>, MoneyError> {
        let _ = self;
        Ok(Money::new_raw(
            i64::try_from(money.raw()).map_err(|_| MoneyError::Overflow)?,
        ))
    }

    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] or [`MoneyError::Inexact`] when the conversion
    /// does not fit or is inexact for the given [`Round`].
    pub fn to_fixed_i64<const SCALE: u8>(
        &self,
        money: Money<BrandedCurrency<'id>, Minor<i128>>,
        round: Round,
    ) -> Result<Money<BrandedCurrency<'id>, Fixed<i64, SCALE>>, MoneyError> {
        let wide = i64::try_from(crate::cast::rescale_i128(
            money.raw(),
            u32::from(self.currency.scale()),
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
        &self,
        money: Money<BrandedCurrency<'id>, Minor<i128>>,
        round: Round,
    ) -> Result<Money<BrandedCurrency<'id>, Fixed<i128, SCALE>>, MoneyError> {
        let raw = crate::cast::rescale_i128(
            money.raw(),
            u32::from(self.currency.scale()),
            u32::from(SCALE),
            round,
        )?;
        Ok(Money::new_raw(raw))
    }

    #[cfg(feature = "decimal")]
    #[cfg_attr(docsrs, doc(cfg(feature = "decimal")))]
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] when the value does not fit,
    /// [`MoneyError::Inexact`] under [`Round::Unnecessary`] when rounding would
    /// drop a nonzero digit.
    pub fn to_dec(
        &self,
        money: Money<BrandedCurrency<'id>, Minor<i128>>,
        round: Round,
    ) -> Result<Money<BrandedCurrency<'id>, Dec>, MoneyError> {
        let raw =
            crate::scalar::decimal_from_i128(money.raw(), u32::from(self.currency.scale()), round)?;
        Ok(Money::new_raw(raw))
    }
}

impl<'id, const SCALE: u8> CurrencyGuard<'id, '_, Fixed<i64, SCALE>> {
    #[must_use]
    pub fn zero(&self) -> Money<BrandedCurrency<'id>, Fixed<i64, SCALE>> {
        Money::new_raw(0i64)
    }

    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] when any checked addition fails.
    pub fn try_sum(
        &self,
        iter: impl IntoIterator<Item = Money<BrandedCurrency<'id>, Fixed<i64, SCALE>>>,
    ) -> Result<Money<BrandedCurrency<'id>, Fixed<i64, SCALE>>, MoneyError> {
        let mut acc = self.zero();
        for item in iter {
            acc = acc.checked_add(item)?;
        }
        Ok(acc)
    }

    /// # Panics
    ///
    /// Panics when [`Self::try_sum`] would return [`MoneyError::Overflow`].
    pub fn sum(
        &self,
        iter: impl IntoIterator<Item = Money<BrandedCurrency<'id>, Fixed<i64, SCALE>>>,
    ) -> Money<BrandedCurrency<'id>, Fixed<i64, SCALE>> {
        self.try_sum(iter).expect("money sum overflowed")
    }

    /// Whole major units stored at fixed scale `SCALE`.
    ///
    /// # Panics
    ///
    /// Panics when the scaled major does not fit in the store.
    pub fn from_major(&self, major: i64) -> Money<BrandedCurrency<'id>, Fixed<i64, SCALE>> {
        let Some(factor) = crate::pow10::pow10_i64(u32::from(SCALE)) else {
            if major == 0 {
                return self.zero();
            }
            panic!("money value overflowed");
        };
        let raw = major
            .checked_mul(factor)
            .expect("money value overflowed");
        self.from_raw(raw)
    }

    /// Minor units at this currency's scale, stored at fixed scale `SCALE`.
    ///
    /// # Panics
    ///
    /// Panics when the minor count does not fit at this fixed scale or is not exact.
    pub fn from_minor(&self, minor: i64) -> Money<BrandedCurrency<'id>, Fixed<i64, SCALE>> {
        let wide = match crate::cast::rescale_i64(
            minor,
            u32::from(self.currency.scale()),
            u32::from(SCALE),
            Round::Unnecessary,
        ) {
            Ok(wide) => wide,
            Err(e) => panic!("{}", e),
        };
        self.from_raw(wide)
    }

    /// Parses a plain decimal amount at fixed scale `SCALE` (no code tag).
    pub fn parse_amount(
        &self,
        amount: &str,
        round: Round,
    ) -> Result<Money<BrandedCurrency<'id>, Fixed<i64, SCALE>>, MoneyError> {
        self.currency
            .parse_fixed_i64::<SCALE>(amount, round)
            .map(|raw| self.from_raw(raw))
    }

    /// Parse at fixed scale `SCALE`.
    ///
    /// # Errors
    ///
    /// Returns [`MoneyError::InvalidAmount`] for malformed text,
    /// [`MoneyError::Inexact`] when `round` is [`Round::Unnecessary`] and rounding
    /// would discard a nonzero digit, and [`MoneyError::Overflow`] when the result
    /// does not fit.
    pub fn parse(
        &self,
        text: &str,
        round: Round,
    ) -> Result<Money<BrandedCurrency<'id>, Fixed<i64, SCALE>>, MoneyError> {
        let (code, amount) = crate::format::split_code_amount(text)?;
        if code != self.currency.code() {
            return Err(MoneyError::CurrencyMismatch);
        }
        self.parse_amount(amount, round)
    }

    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] or [`MoneyError::Inexact`] when the conversion
    /// does not fit or is inexact for the given [`Round`].
    pub fn to_minor_i64(
        &self,
        money: Money<BrandedCurrency<'id>, Fixed<i64, SCALE>>,
        round: Round,
    ) -> Result<Money<BrandedCurrency<'id>, Minor<i64>>, MoneyError> {
        let wide = crate::cast::rescale_i64(
            money.raw(),
            u32::from(SCALE),
            u32::from(self.currency.scale()),
            round,
        )?;
        Ok(Money::new_raw(wide))
    }

    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] or [`MoneyError::Inexact`] when the conversion
    /// does not fit or is inexact for the given [`Round`].
    pub fn to_minor_i128(
        &self,
        money: Money<BrandedCurrency<'id>, Fixed<i64, SCALE>>,
        round: Round,
    ) -> Result<Money<BrandedCurrency<'id>, Minor<i128>>, MoneyError> {
        let raw = crate::cast::rescale_i64_to_i128(
            money.raw(),
            u32::from(SCALE),
            u32::from(self.currency.scale()),
            round,
        )?;
        Ok(Money::new_raw(raw))
    }

    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] or [`MoneyError::Inexact`] when the conversion
    /// does not fit or is inexact for the given [`Round`].
    pub fn to_fixed_i128<const TO: u8>(
        &self,
        money: Money<BrandedCurrency<'id>, Fixed<i64, SCALE>>,
        round: Round,
    ) -> Result<Money<BrandedCurrency<'id>, Fixed<i128, TO>>, MoneyError> {
        let _ = self;
        let raw =
            crate::cast::rescale_i64_to_i128(money.raw(), u32::from(SCALE), u32::from(TO), round)?;
        Ok(Money::new_raw(raw))
    }

    #[cfg(feature = "decimal")]
    #[cfg_attr(docsrs, doc(cfg(feature = "decimal")))]
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] when the value does not fit,
    /// [`MoneyError::Inexact`] under [`Round::Unnecessary`] when rounding would
    /// drop a nonzero digit.
    pub fn to_dec(
        &self,
        money: Money<BrandedCurrency<'id>, Fixed<i64, SCALE>>,
        round: Round,
    ) -> Result<Money<BrandedCurrency<'id>, Dec>, MoneyError> {
        let raw =
            crate::scalar::decimal_from_i128(i128::from(money.raw()), u32::from(SCALE), round)?;
        Ok(Money::new_raw(raw))
    }
}

impl<'id, const SCALE: u8> CurrencyGuard<'id, '_, Fixed<i128, SCALE>> {
    #[must_use]
    pub fn zero(&self) -> Money<BrandedCurrency<'id>, Fixed<i128, SCALE>> {
        Money::new_raw(0i128)
    }

    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] when any checked addition fails.
    pub fn try_sum(
        &self,
        iter: impl IntoIterator<Item = Money<BrandedCurrency<'id>, Fixed<i128, SCALE>>>,
    ) -> Result<Money<BrandedCurrency<'id>, Fixed<i128, SCALE>>, MoneyError> {
        let mut acc = self.zero();
        for item in iter {
            acc = acc.checked_add(item)?;
        }
        Ok(acc)
    }

    /// # Panics
    ///
    /// Panics when [`Self::try_sum`] would return [`MoneyError::Overflow`].
    pub fn sum(
        &self,
        iter: impl IntoIterator<Item = Money<BrandedCurrency<'id>, Fixed<i128, SCALE>>>,
    ) -> Money<BrandedCurrency<'id>, Fixed<i128, SCALE>> {
        self.try_sum(iter).expect("money sum overflowed")
    }

    /// Whole major units stored at fixed scale `SCALE`.
    ///
    /// # Panics
    ///
    /// Panics when the scaled major does not fit in the store.
    pub fn from_major(&self, major: i64) -> Money<BrandedCurrency<'id>, Fixed<i128, SCALE>> {
        let Some(factor) = crate::pow10::pow10_i128(u32::from(SCALE)) else {
            if major == 0 {
                return self.zero();
            }
            panic!("money value overflowed");
        };
        let raw = (major as i128)
            .checked_mul(factor)
            .expect("money value overflowed");
        self.from_raw(raw)
    }

    /// Minor units at this currency's scale, stored at fixed scale `SCALE`.
    ///
    /// # Panics
    ///
    /// Panics when the minor count does not fit at this fixed scale or is not exact.
    pub fn from_minor(&self, minor: i64) -> Money<BrandedCurrency<'id>, Fixed<i128, SCALE>> {
        let raw = match crate::cast::rescale_i64_to_i128(
            minor,
            u32::from(self.currency.scale()),
            u32::from(SCALE),
            Round::Unnecessary,
        ) {
            Ok(raw) => raw,
            Err(e) => panic!("{}", e),
        };
        self.from_raw(raw)
    }

    /// Parses a plain decimal amount at fixed scale `SCALE` (no code tag).
    pub fn parse_amount(
        &self,
        amount: &str,
        round: Round,
    ) -> Result<Money<BrandedCurrency<'id>, Fixed<i128, SCALE>>, MoneyError> {
        self.currency
            .parse_fixed_i128::<SCALE>(amount, round)
            .map(|raw| self.from_raw(raw))
    }

    /// Parse at fixed scale `SCALE`.
    ///
    /// # Errors
    ///
    /// Returns [`MoneyError::InvalidAmount`] for malformed text,
    /// [`MoneyError::Inexact`] when `round` is [`Round::Unnecessary`] and rounding
    /// would discard a nonzero digit, and [`MoneyError::Overflow`] when the result
    /// does not fit.
    pub fn parse(
        &self,
        text: &str,
        round: Round,
    ) -> Result<Money<BrandedCurrency<'id>, Fixed<i128, SCALE>>, MoneyError> {
        let (code, amount) = crate::format::split_code_amount(text)?;
        if code != self.currency.code() {
            return Err(MoneyError::CurrencyMismatch);
        }
        self.parse_amount(amount, round)
    }

    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] or [`MoneyError::Inexact`] when the conversion
    /// does not fit or is inexact for the given [`Round`].
    pub fn to_minor_i64(
        &self,
        money: Money<BrandedCurrency<'id>, Fixed<i128, SCALE>>,
        round: Round,
    ) -> Result<Money<BrandedCurrency<'id>, Minor<i64>>, MoneyError> {
        let wide = i64::try_from(crate::cast::rescale_i128(
            money.raw(),
            u32::from(SCALE),
            u32::from(self.currency.scale()),
            round,
        )?)
        .map_err(|_| MoneyError::Overflow)?;
        Ok(Money::new_raw(wide))
    }

    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] or [`MoneyError::Inexact`] when the conversion
    /// does not fit or is inexact for the given [`Round`].
    pub fn to_minor_i128(
        &self,
        money: Money<BrandedCurrency<'id>, Fixed<i128, SCALE>>,
        round: Round,
    ) -> Result<Money<BrandedCurrency<'id>, Minor<i128>>, MoneyError> {
        let raw = crate::cast::rescale_i128(
            money.raw(),
            u32::from(SCALE),
            u32::from(self.currency.scale()),
            round,
        )?;
        Ok(Money::new_raw(raw))
    }

    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] or [`MoneyError::Inexact`] when the conversion
    /// does not fit or is inexact for the given [`Round`].
    pub fn to_fixed_i64<const TO: u8>(
        &self,
        money: Money<BrandedCurrency<'id>, Fixed<i128, SCALE>>,
        round: Round,
    ) -> Result<Money<BrandedCurrency<'id>, Fixed<i64, TO>>, MoneyError> {
        let _ = self;
        let wide = i64::try_from(crate::cast::rescale_i128(
            money.raw(),
            u32::from(SCALE),
            u32::from(TO),
            round,
        )?)
        .map_err(|_| MoneyError::Overflow)?;
        Ok(Money::new_raw(wide))
    }

    #[cfg(feature = "decimal")]
    #[cfg_attr(docsrs, doc(cfg(feature = "decimal")))]
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] when the value does not fit,
    /// [`MoneyError::Inexact`] under [`Round::Unnecessary`] when rounding would
    /// drop a nonzero digit.
    pub fn to_dec(
        &self,
        money: Money<BrandedCurrency<'id>, Fixed<i128, SCALE>>,
        round: Round,
    ) -> Result<Money<BrandedCurrency<'id>, Dec>, MoneyError> {
        let raw = crate::scalar::decimal_from_i128(money.raw(), u32::from(SCALE), round)?;
        Ok(Money::new_raw(raw))
    }
}

#[cfg(feature = "decimal")]
#[cfg_attr(docsrs, doc(cfg(feature = "decimal")))]
impl<'id> CurrencyGuard<'id, '_, Dec> {
    #[must_use]
    pub fn zero(&self) -> Money<BrandedCurrency<'id>, Dec> {
        Money::new_raw(rust_decimal::Decimal::ZERO)
    }

    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] when any checked addition fails.
    pub fn try_sum(
        &self,
        iter: impl IntoIterator<Item = Money<BrandedCurrency<'id>, Dec>>,
    ) -> Result<Money<BrandedCurrency<'id>, Dec>, MoneyError> {
        let mut acc = self.zero();
        for item in iter {
            acc = acc.checked_add(item)?;
        }
        Ok(acc)
    }

    /// # Panics
    ///
    /// Panics when [`Self::try_sum`] would return [`MoneyError::Overflow`].
    pub fn sum(
        &self,
        iter: impl IntoIterator<Item = Money<BrandedCurrency<'id>, Dec>>,
    ) -> Money<BrandedCurrency<'id>, Dec> {
        self.try_sum(iter).expect("money sum overflowed")
    }

    /// Whole major units stored as [`Dec`](crate::Dec).
    #[must_use]
    pub fn from_major(&self, major: i64) -> Money<BrandedCurrency<'id>, Dec> {
        let _ = self;
        self.from_raw(rust_decimal::Decimal::from(major))
    }

    /// Minor units at this currency's scale, stored as [`Dec`](crate::Dec).
    pub fn from_minor(&self, minor: i64) -> Money<BrandedCurrency<'id>, Dec> {
        let raw = match crate::scalar::decimal_from_i128(
            i128::from(minor),
            u32::from(self.currency.scale()),
            Round::Unnecessary,
        ) {
            Ok(raw) => raw,
            Err(e) => panic!("{}", e),
        };
        self.from_raw(raw)
    }

    /// Parses a plain decimal amount into [`Dec`](crate::Dec) (no code tag).
    pub fn parse_amount(
        &self,
        amount: &str,
        round: Round,
    ) -> Result<Money<BrandedCurrency<'id>, Dec>, MoneyError> {
        self.currency
            .parse_dec(amount, round)
            .map(|raw| self.from_raw(raw))
    }

    /// Parse into [`Dec`](crate::Dec).
    ///
    /// # Errors
    ///
    /// Returns [`MoneyError::InvalidAmount`] when the text is malformed,
    /// [`MoneyError::Overflow`] when the integer part overflows or the rounded
    /// value does not fit, and [`MoneyError::Inexact`] under [`Round::Unnecessary`]
    /// when rounding would be required.
    pub fn parse(
        &self,
        text: &str,
        round: Round,
    ) -> Result<Money<BrandedCurrency<'id>, Dec>, MoneyError> {
        let (code, amount) = crate::format::split_code_amount(text)?;
        if code != self.currency.code() {
            return Err(MoneyError::CurrencyMismatch);
        }
        self.parse_amount(amount, round)
    }

    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] or [`MoneyError::Inexact`] when the conversion
    /// does not fit or is inexact for the given [`Round`].
    pub fn to_minor_i64(
        &self,
        money: Money<BrandedCurrency<'id>, Dec>,
        round: Round,
    ) -> Result<Money<BrandedCurrency<'id>, Minor<i64>>, MoneyError> {
        let wide =
            crate::store::decimal::decimal_to_int(money.raw(), self.currency.scale(), round)?;
        Ok(Money::new_raw(
            i64::try_from(wide).map_err(|_| MoneyError::Overflow)?,
        ))
    }

    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] or [`MoneyError::Inexact`] when the conversion
    /// does not fit or is inexact for the given [`Round`].
    pub fn to_minor_i128(
        &self,
        money: Money<BrandedCurrency<'id>, Dec>,
        round: Round,
    ) -> Result<Money<BrandedCurrency<'id>, Minor<i128>>, MoneyError> {
        let raw =
            crate::store::decimal::decimal_to_int(money.raw(), self.currency.scale(), round)?;
        Ok(Money::new_raw(raw))
    }

    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] or [`MoneyError::Inexact`] when the conversion
    /// does not fit or is inexact for the given [`Round`].
    pub fn to_fixed_i64<const TO: u8>(
        &self,
        money: Money<BrandedCurrency<'id>, Dec>,
        round: Round,
    ) -> Result<Money<BrandedCurrency<'id>, Fixed<i64, TO>>, MoneyError> {
        let wide = i64::try_from(crate::store::decimal::decimal_to_int(
            money.raw(),
            TO,
            round,
        )?)
        .map_err(|_| MoneyError::Overflow)?;
        Ok(Money::new_raw(wide))
    }

    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] or [`MoneyError::Inexact`] when the conversion
    /// does not fit or is inexact for the given [`Round`].
    pub fn to_fixed_i128<const TO: u8>(
        &self,
        money: Money<BrandedCurrency<'id>, Dec>,
        round: Round,
    ) -> Result<Money<BrandedCurrency<'id>, Fixed<i128, TO>>, MoneyError> {
        let raw = crate::store::decimal::decimal_to_int(money.raw(), TO, round)?;
        Ok(Money::new_raw(raw))
    }
}
