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

/// A [`Currency`] tied to one `generativity` brand.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct CurrencyGuard<'id, 'a> {
    id: Id<'id>,
    currency: Currency<'a>,
}

impl<'id, 'a> CurrencyGuard<'id, 'a> {
    /// Consumes the unique guard. The currency is code and scale only.
    ///
    /// Only [`generativity::Guard::new`](generativity::Guard::new) forges a
    /// brand without the guarantees of [`generativity::make_guard!`].
    pub fn bind(guard: generativity::Guard<'id>, currency: Currency<'a>) -> Self {
        Self {
            id: guard.into(),
            currency,
        }
    }

    pub fn currency(&self) -> Currency<'a> {
        let _ = &self.id;
        self.currency
    }

    pub fn from_minor<I>(&self, minor: I) -> Money<BrandedCurrency<'id>, Minor<I>>
    where
        Minor<I>: Store<Raw = I>,
    {
        Money::from_raw(minor)
    }

    pub fn from_fixed<const SCALE: u8>(
        &self,
        raw: i64,
    ) -> Money<BrandedCurrency<'id>, Fixed<i64, SCALE>> {
        Money::from_raw(raw)
    }

    pub fn from_fixed_i128<const SCALE: u8>(
        &self,
        raw: i128,
    ) -> Money<BrandedCurrency<'id>, Fixed<i128, SCALE>> {
        Money::from_raw(raw)
    }

    #[cfg(feature = "decimal")]
    pub fn from_decimal(
        &self,
        raw: rust_decimal::Decimal,
    ) -> Money<BrandedCurrency<'id>, crate::store::Dec> {
        Money::from_raw(raw)
    }

    pub fn zero<I>(&self) -> Money<BrandedCurrency<'id>, Minor<I>>
    where
        Minor<I>: Store<Raw = I>,
        I: Default,
    {
        Money::from_raw(I::default())
    }

    /// Sum of branded minor amounts at this guard's currency. An empty iterator is zero.
    pub fn try_sum_minor_i64(
        &self,
        iter: impl IntoIterator<Item = Money<BrandedCurrency<'id>, Minor<i64>>>,
    ) -> Result<Money<BrandedCurrency<'id>, Minor<i64>>, MoneyError> {
        let mut acc = self.zero::<i64>();
        for item in iter {
            acc = acc.checked_add(item)?;
        }
        Ok(acc)
    }

    pub fn try_sum_minor_i128(
        &self,
        iter: impl IntoIterator<Item = Money<BrandedCurrency<'id>, Minor<i128>>>,
    ) -> Result<Money<BrandedCurrency<'id>, Minor<i128>>, MoneyError> {
        let mut acc = self.zero::<i128>();
        for item in iter {
            acc = acc.checked_add(item)?;
        }
        Ok(acc)
    }

    pub fn from_major(&self, major: i64) -> Result<Money<BrandedCurrency<'id>>, MoneyError> {
        let minor = self
            .currency
            .major_to_minor(major)
            .ok_or(MoneyError::Overflow)?;
        Ok(self.from_minor(minor))
    }

    pub fn parse(
        &self,
        amount: &str,
        round: Round,
    ) -> Result<Money<BrandedCurrency<'id>>, MoneyError> {
        self.currency
            .parse(amount, round)
            .map(|minor| self.from_minor(minor))
    }

    #[cfg(feature = "alloc")]
    pub fn format_minor(
        &self,
        money: &Money<BrandedCurrency<'id>, Minor<i64>>,
    ) -> alloc::string::String {
        crate::format::format_scaled(i128::from(money.raw()), u32::from(self.currency.scale()))
    }

    #[cfg(feature = "alloc")]
    pub fn format_minor_i128(
        &self,
        money: &Money<BrandedCurrency<'id>, Minor<i128>>,
    ) -> alloc::string::String {
        crate::format::format_scaled(money.raw(), u32::from(self.currency.scale()))
    }

    #[cfg(feature = "alloc")]
    pub fn format_fixed_i64<const SCALE: u8>(
        &self,
        money: &Money<BrandedCurrency<'id>, Fixed<i64, SCALE>>,
    ) -> alloc::string::String {
        let _ = self;
        crate::format::format_scaled(i128::from(money.raw()), u32::from(SCALE))
    }

    #[cfg(feature = "alloc")]
    pub fn format_fixed_i128<const SCALE: u8>(
        &self,
        money: &Money<BrandedCurrency<'id>, Fixed<i128, SCALE>>,
    ) -> alloc::string::String {
        let _ = self;
        crate::format::format_scaled(money.raw(), u32::from(SCALE))
    }

    #[cfg(all(feature = "alloc", feature = "decimal"))]
    pub fn format_dec(
        &self,
        money: &Money<BrandedCurrency<'id>, crate::store::Dec>,
    ) -> alloc::string::String {
        let _ = self;
        let dec = money.decimal();
        crate::format::format_scaled(dec.mantissa(), dec.scale())
    }

    pub fn try_from_static<C: StaticCurrency, R: Store>(
        &self,
        money: Money<C, R>,
    ) -> Result<Money<BrandedCurrency<'id>, R>, MoneyError> {
        self.matches(*C::INFO)?;
        Ok(Money::from_raw(money.raw()))
    }

    pub fn try_into_static<C: StaticCurrency, R: Store>(
        &self,
        money: Money<BrandedCurrency<'id>, R>,
    ) -> Result<Money<C, R>, MoneyError> {
        self.matches(*C::INFO)?;
        Ok(Money::from_raw(money.raw()))
    }

    pub fn try_adopt<'other, R: Store>(
        &self,
        other: &CurrencyGuard<'other, '_>,
        money: Money<BrandedCurrency<'other>, R>,
    ) -> Result<Money<BrandedCurrency<'id>, R>, MoneyError> {
        self.matches(other.currency)?;
        Ok(Money::from_raw(money.raw()))
    }

    pub fn try_brand<R: Store>(
        &self,
        any: &AnyMoney<'_, R>,
    ) -> Result<Money<BrandedCurrency<'id>, R>, MoneyError> {
        self.matches(any.currency())?;
        Ok(Money::from_raw(any.raw()))
    }

    pub fn to_any<R: Store>(&self, money: Money<BrandedCurrency<'id>, R>) -> AnyMoney<'a, R> {
        AnyMoney::new(self.currency, money.raw())
    }

    pub fn cast_minor_i64_to_minor_i128(
        &self,
        money: Money<BrandedCurrency<'id>, Minor<i64>>,
        _round: Round,
    ) -> Result<Money<BrandedCurrency<'id>, Minor<i128>>, MoneyError> {
        let _ = self;
        Ok(Money::from_raw(i128::from(money.raw())))
    }

    pub fn cast_minor_i64_to_fixed_i64<const SCALE: u8>(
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

    pub fn cast_minor_i128_to_minor_i64(
        &self,
        money: Money<BrandedCurrency<'id>, Minor<i128>>,
        _round: Round,
    ) -> Result<Money<BrandedCurrency<'id>, Minor<i64>>, MoneyError> {
        let _ = self;
        Ok(Money::from_raw(
            i64::try_from(money.raw()).map_err(|_| MoneyError::Overflow)?,
        ))
    }

    pub fn cast_fixed_i64_to_minor_i64<const SRC: u8>(
        &self,
        money: Money<BrandedCurrency<'id>, Fixed<i64, SRC>>,
        round: Round,
    ) -> Result<Money<BrandedCurrency<'id>, Minor<i64>>, MoneyError> {
        let wide = crate::cast::rescale_i64(
            money.raw(),
            u32::from(SRC),
            u32::from(self.currency.scale()),
            round,
        )?;
        Ok(Money::from_raw(wide))
    }

    #[cfg(feature = "decimal")]
    pub fn cast_minor_i64_to_dec(
        &self,
        money: Money<BrandedCurrency<'id>, Minor<i64>>,
    ) -> Result<Money<BrandedCurrency<'id>, crate::store::Dec>, MoneyError> {
        let raw = rust_decimal::Decimal::try_from_i128_with_scale(
            i128::from(money.raw()),
            u32::from(self.currency.scale()),
        )
        .map_err(|_| MoneyError::Overflow)?;
        Ok(Money::from_raw(raw))
    }

    #[cfg(feature = "decimal")]
    pub fn cast_dec_to_minor_i64(
        &self,
        money: Money<BrandedCurrency<'id>, crate::store::Dec>,
        round: Round,
    ) -> Result<Money<BrandedCurrency<'id>, Minor<i64>>, MoneyError> {
        let wide =
            crate::store::decimal::decimal_to_int(money.decimal(), self.currency.scale(), round)?;
        Ok(Money::from_raw(
            i64::try_from(wide).map_err(|_| MoneyError::Overflow)?,
        ))
    }

    fn matches(&self, other: Currency<'_>) -> Result<(), MoneyError> {
        if self.currency == other {
            Ok(())
        } else {
            Err(MoneyError::CurrencyMismatch)
        }
    }
}
