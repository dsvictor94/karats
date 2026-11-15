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
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] when the operation does not fit.
    pub fn from_raw(&self, raw: R::Raw) -> Money<BrandedCurrency<'id>, R> {
        let _ = self;
        Money::from_raw(raw)
    }

    /// # Errors
    ///
    /// Returns [`MoneyError::CurrencyMismatch`] when `any` does not match this guard's currency.
    pub fn try_brand(
        &self,
        any: &AnyMoney<'_, R>,
    ) -> Result<Money<BrandedCurrency<'id>, R>, MoneyError> {
        self.matches(any.currency())?;
        Ok(Money::from_raw(any.raw()))
    }

    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] when the operation does not fit.
    pub fn to_any(&self, money: Money<BrandedCurrency<'id>, R>) -> AnyMoney<'a, R> {
        AnyMoney::new(self.currency, money.raw())
    }

    /// # Errors
    ///
    /// Returns [`MoneyError::CurrencyMismatch`] when `C::INFO` differs from this guard's currency.
    pub fn try_from_static<C: StaticCurrency>(
        &self,
        money: Money<C, R>,
    ) -> Result<Money<BrandedCurrency<'id>, R>, MoneyError> {
        self.matches(*C::INFO)?;
        Ok(Money::from_raw(money.raw()))
    }

    /// # Errors
    ///
    /// Returns [`MoneyError::CurrencyMismatch`] when this guard's currency differs from `C::INFO`.
    pub fn try_into_static<C: StaticCurrency>(
        &self,
        money: Money<BrandedCurrency<'id>, R>,
    ) -> Result<Money<C, R>, MoneyError> {
        self.matches(*C::INFO)?;
        Ok(Money::from_raw(money.raw()))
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
        Ok(Money::from_raw(money.raw()))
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
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] when the operation does not fit.
    pub fn zero(&self) -> Money<BrandedCurrency<'id>, Minor<i64>> {
        Money::from_raw(0i64)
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

    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] when major units do not fit in minor units.
    pub fn from_major(
        &self,
        major: i64,
    ) -> Result<Money<BrandedCurrency<'id>, Minor<i64>>, MoneyError> {
        let minor = self
            .currency
            .major_to_minor(major)
            .ok_or(MoneyError::Overflow)?;
        Ok(self.from_raw(minor))
    }

    /// Parse at this currency's scale into [`Minor<i64>`](crate::Minor) (the default store).
    ///
    /// # Errors
    ///
    /// Same as [`Currency::parse`](crate::Currency::parse).
    pub fn parse(
        &self,
        amount: &str,
        round: Round,
    ) -> Result<Money<BrandedCurrency<'id>, Minor<i64>>, MoneyError> {
        self.currency
            .parse(amount, round)
            .map(|minor| self.from_raw(minor))
    }

    #[cfg(feature = "alloc")]
    #[cfg_attr(docsrs, doc(cfg(feature = "alloc")))]
    pub fn format(&self, money: &Money<BrandedCurrency<'id>, Minor<i64>>) -> alloc::string::String {
        crate::format::format_scaled(i128::from(money.raw()), u32::from(self.currency.scale()))
    }

    /// Identity on [`Minor<i64>`](crate::Minor); `round` is ignored.
    ///
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] or [`MoneyError::Inexact`] when the conversion
    /// does not fit or is inexact for the given [`Round`].
    pub fn to_minor_i64(
        &self,
        money: Money<BrandedCurrency<'id>, Minor<i64>>,
        _round: Round,
    ) -> Result<Money<BrandedCurrency<'id>, Minor<i64>>, MoneyError> {
        let _ = self;
        Ok(money)
    }

    /// Widens to [`Minor<i128>`](crate::Minor); `round` is ignored.
    ///
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] or [`MoneyError::Inexact`] when the conversion
    /// does not fit or is inexact for the given [`Round`].
    pub fn to_minor_i128(
        &self,
        money: Money<BrandedCurrency<'id>, Minor<i64>>,
        _round: Round,
    ) -> Result<Money<BrandedCurrency<'id>, Minor<i128>>, MoneyError> {
        let _ = self;
        Ok(Money::from_raw(i128::from(money.raw())))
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
        Ok(Money::from_raw(wide))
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
        Ok(Money::from_raw(raw))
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
        Ok(Money::from_raw(raw))
    }
}

impl<'id> CurrencyGuard<'id, '_, Minor<i128>> {
    #[must_use]
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] when the operation does not fit.
    pub fn zero(&self) -> Money<BrandedCurrency<'id>, Minor<i128>> {
        Money::from_raw(0i128)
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

    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] when major units do not fit in minor units.
    pub fn from_major(
        &self,
        major: i64,
    ) -> Result<Money<BrandedCurrency<'id>, Minor<i128>>, MoneyError> {
        let Some(factor) = crate::pow10::pow10_i128(self.currency.scale() as u32) else {
            return if major == 0 {
                Ok(self.zero())
            } else {
                Err(MoneyError::Overflow)
            };
        };
        match (major as i128).checked_mul(factor) {
            Some(minor) => Ok(self.from_raw(minor)),
            None => Err(MoneyError::Overflow),
        }
    }

    /// Parse at this currency's scale into [`Minor<i128>`](crate::Minor).
    ///
    /// # Errors
    ///
    /// Same as [`Currency::parse_minor_i128`](crate::Currency::parse_minor_i128).
    pub fn parse(
        &self,
        amount: &str,
        round: Round,
    ) -> Result<Money<BrandedCurrency<'id>, Minor<i128>>, MoneyError> {
        self.currency
            .parse_minor_i128(amount, round)
            .map(|minor| self.from_raw(minor))
    }

    #[cfg(feature = "alloc")]
    #[cfg_attr(docsrs, doc(cfg(feature = "alloc")))]
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] when the operation does not fit.
    pub fn format(
        &self,
        money: &Money<BrandedCurrency<'id>, Minor<i128>>,
    ) -> alloc::string::String {
        crate::format::format_scaled(money.raw(), u32::from(self.currency.scale()))
    }

    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] or [`MoneyError::Inexact`] when the conversion
    /// does not fit or is inexact for the given [`Round`].
    pub fn to_minor_i64(
        &self,
        money: Money<BrandedCurrency<'id>, Minor<i128>>,
        _round: Round,
    ) -> Result<Money<BrandedCurrency<'id>, Minor<i64>>, MoneyError> {
        let _ = self;
        Ok(Money::from_raw(
            i64::try_from(money.raw()).map_err(|_| MoneyError::Overflow)?,
        ))
    }

    /// Widens to [`Minor<i128>`](crate::Minor); `round` is ignored.
    ///
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] or [`MoneyError::Inexact`] when the conversion
    /// does not fit or is inexact for the given [`Round`].
    pub fn to_minor_i128(
        &self,
        money: Money<BrandedCurrency<'id>, Minor<i128>>,
        _round: Round,
    ) -> Result<Money<BrandedCurrency<'id>, Minor<i128>>, MoneyError> {
        let _ = self;
        Ok(money)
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
        Ok(Money::from_raw(wide))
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
        Ok(Money::from_raw(raw))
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
        Ok(Money::from_raw(raw))
    }
}

impl<'id, const SCALE: u8> CurrencyGuard<'id, '_, Fixed<i64, SCALE>> {
    #[must_use]
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] when the operation does not fit.
    pub fn zero(&self) -> Money<BrandedCurrency<'id>, Fixed<i64, SCALE>> {
        Money::from_raw(0i64)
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

    /// Whole major units at this currency's scale, stored at fixed scale `SCALE`.
    ///
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] or [`MoneyError::Inexact`] when the conversion
    /// does not fit or is inexact at [`Round::Unnecessary`].
    pub fn from_major(
        &self,
        major: i64,
    ) -> Result<Money<BrandedCurrency<'id>, Fixed<i64, SCALE>>, MoneyError> {
        let minor = self
            .currency
            .major_to_minor(major)
            .ok_or(MoneyError::Overflow)?;
        let wide = crate::cast::rescale_i64(
            minor,
            u32::from(self.currency.scale()),
            u32::from(SCALE),
            Round::Unnecessary,
        )?;
        Ok(self.from_raw(wide))
    }

    /// Parse at fixed scale `SCALE`.
    ///
    /// # Errors
    ///
    /// Same as [`Currency::parse_fixed_i64`](crate::Currency::parse_fixed_i64).
    pub fn parse(
        &self,
        amount: &str,
        round: Round,
    ) -> Result<Money<BrandedCurrency<'id>, Fixed<i64, SCALE>>, MoneyError> {
        self.currency
            .parse_fixed_i64::<SCALE>(amount, round)
            .map(|raw| self.from_raw(raw))
    }

    #[cfg(feature = "alloc")]
    #[cfg_attr(docsrs, doc(cfg(feature = "alloc")))]
    pub fn format(
        &self,
        money: &Money<BrandedCurrency<'id>, Fixed<i64, SCALE>>,
    ) -> alloc::string::String {
        let _ = self;
        crate::format::format_scaled(i128::from(money.raw()), u32::from(SCALE))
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
        Ok(Money::from_raw(wide))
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
        Ok(Money::from_raw(raw))
    }

    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] or [`MoneyError::Inexact`] when the conversion
    /// does not fit or is inexact for the given [`Round`].
    pub fn to_fixed_i64<const TO: u8>(
        &self,
        money: Money<BrandedCurrency<'id>, Fixed<i64, SCALE>>,
        round: Round,
    ) -> Result<Money<BrandedCurrency<'id>, Fixed<i64, TO>>, MoneyError> {
        let wide = crate::cast::rescale_i64(money.raw(), u32::from(SCALE), u32::from(TO), round)?;
        Ok(Money::from_raw(wide))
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
        let raw =
            crate::cast::rescale_i64_to_i128(money.raw(), u32::from(SCALE), u32::from(TO), round)?;
        Ok(Money::from_raw(raw))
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
        Ok(Money::from_raw(raw))
    }
}

impl<'id, const SCALE: u8> CurrencyGuard<'id, '_, Fixed<i128, SCALE>> {
    #[must_use]
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] when the operation does not fit.
    pub fn zero(&self) -> Money<BrandedCurrency<'id>, Fixed<i128, SCALE>> {
        Money::from_raw(0i128)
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

    /// Whole major units at this currency's scale, stored at fixed scale `SCALE`.
    ///
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] or [`MoneyError::Inexact`] when the conversion
    /// does not fit or is inexact at [`Round::Unnecessary`].
    pub fn from_major(
        &self,
        major: i64,
    ) -> Result<Money<BrandedCurrency<'id>, Fixed<i128, SCALE>>, MoneyError> {
        let minor = self
            .currency
            .major_to_minor(major)
            .ok_or(MoneyError::Overflow)?;
        let raw = crate::cast::rescale_i64_to_i128(
            minor,
            u32::from(self.currency.scale()),
            u32::from(SCALE),
            Round::Unnecessary,
        )?;
        Ok(self.from_raw(raw))
    }

    /// Parse at fixed scale `SCALE`.
    ///
    /// # Errors
    ///
    /// Same as [`Currency::parse_fixed_i128`](crate::Currency::parse_fixed_i128).
    pub fn parse(
        &self,
        amount: &str,
        round: Round,
    ) -> Result<Money<BrandedCurrency<'id>, Fixed<i128, SCALE>>, MoneyError> {
        self.currency
            .parse_fixed_i128::<SCALE>(amount, round)
            .map(|raw| self.from_raw(raw))
    }

    #[cfg(feature = "alloc")]
    #[cfg_attr(docsrs, doc(cfg(feature = "alloc")))]
    pub fn format(
        &self,
        money: &Money<BrandedCurrency<'id>, Fixed<i128, SCALE>>,
    ) -> alloc::string::String {
        let _ = self;
        crate::format::format_scaled(money.raw(), u32::from(SCALE))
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
        Ok(Money::from_raw(wide))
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
        Ok(Money::from_raw(raw))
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
        let wide = i64::try_from(crate::cast::rescale_i128(
            money.raw(),
            u32::from(SCALE),
            u32::from(TO),
            round,
        )?)
        .map_err(|_| MoneyError::Overflow)?;
        Ok(Money::from_raw(wide))
    }

    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] or [`MoneyError::Inexact`] when the conversion
    /// does not fit or is inexact for the given [`Round`].
    pub fn to_fixed_i128<const TO: u8>(
        &self,
        money: Money<BrandedCurrency<'id>, Fixed<i128, SCALE>>,
        round: Round,
    ) -> Result<Money<BrandedCurrency<'id>, Fixed<i128, TO>>, MoneyError> {
        let raw = crate::cast::rescale_i128(money.raw(), u32::from(SCALE), u32::from(TO), round)?;
        Ok(Money::from_raw(raw))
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
        Ok(Money::from_raw(raw))
    }
}

#[cfg(feature = "decimal")]
#[cfg_attr(docsrs, doc(cfg(feature = "decimal")))]
impl<'id> CurrencyGuard<'id, '_, Dec> {
    #[must_use]
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] when the operation does not fit.
    pub fn zero(&self) -> Money<BrandedCurrency<'id>, Dec> {
        Money::from_raw(rust_decimal::Decimal::ZERO)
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

    /// Whole major units at this currency's scale, stored as [`Dec`](crate::Dec).
    ///
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] when major units do not fit.
    pub fn from_major(&self, major: i64) -> Result<Money<BrandedCurrency<'id>, Dec>, MoneyError> {
        let minor = self
            .currency
            .major_to_minor(major)
            .ok_or(MoneyError::Overflow)?;
        let raw = crate::scalar::decimal_from_i128(
            i128::from(minor),
            u32::from(self.currency.scale()),
            Round::Unnecessary,
        )?;
        Ok(self.from_raw(raw))
    }

    /// Parse into [`Dec`](crate::Dec).
    ///
    /// # Errors
    ///
    /// Same as [`Currency::parse_dec`](crate::Currency::parse_dec).
    pub fn parse(
        &self,
        amount: &str,
        round: Round,
    ) -> Result<Money<BrandedCurrency<'id>, Dec>, MoneyError> {
        self.currency
            .parse_dec(amount, round)
            .map(|raw| self.from_raw(raw))
    }

    #[cfg(feature = "alloc")]
    #[cfg_attr(docsrs, doc(cfg(feature = "alloc")))]
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] when the operation does not fit.
    pub fn format(&self, money: &Money<BrandedCurrency<'id>, Dec>) -> alloc::string::String {
        let _ = self;
        let dec = money.decimal();
        crate::format::format_scaled(dec.mantissa(), dec.scale())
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
            crate::store::decimal::decimal_to_int(money.decimal(), self.currency.scale(), round)?;
        Ok(Money::from_raw(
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
            crate::store::decimal::decimal_to_int(money.decimal(), self.currency.scale(), round)?;
        Ok(Money::from_raw(raw))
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
            money.decimal(),
            TO,
            round,
        )?)
        .map_err(|_| MoneyError::Overflow)?;
        Ok(Money::from_raw(wide))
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
        let raw = crate::store::decimal::decimal_to_int(money.decimal(), TO, round)?;
        Ok(Money::from_raw(raw))
    }

    /// Fits the value into scale ≤ 28 and a 96-bit coefficient, rounding once when needed.
    ///
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] when the value does not fit,
    /// [`MoneyError::Inexact`] under [`Round::Unnecessary`] when rounding would
    /// drop a nonzero digit.
    pub fn to_dec(
        &self,
        money: Money<BrandedCurrency<'id>, Dec>,
        round: Round,
    ) -> Result<Money<BrandedCurrency<'id>, Dec>, MoneyError> {
        let _ = self;
        crate::scalar::fit_decimal(money.decimal(), round).map(Money::from_raw)
    }
}
