//! Bind one runtime [`Currency`] to a unique generativity brand.
//!
//! Amounts minted by the guard are [`Money<BrandedCurrency<'id>, _>`](crate::Money).
//! The brand is the lifetime. The amount is still only the raw value.

use core::fmt;
use core::marker::PhantomData;

use generativity::Id;

use crate::cast::CastFrom;
use crate::currency::{Currency, CurrencyKind, StaticCurrency};
use crate::error::MoneyError;
use crate::money::{AnyMoney, Money};
use crate::round::Round;
use crate::store::{Minor, Store, WriteAmount};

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
pub struct CurrencyGuard<'id, 'a> {
    id: Id<'id>,
    currency: Currency<'a>,
}

impl<'id, 'a> CurrencyGuard<'id, 'a> {
    /// Consumes the unique guard. The currency is code and scale only.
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

    pub fn zero<I>(&self) -> Money<BrandedCurrency<'id>, Minor<I>>
    where
        Minor<I>: Store<Raw = I>,
        I: Default,
    {
        Money::from_raw(I::default())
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
    pub fn format_minor<R: WriteAmount>(
        &self,
        money: &Money<BrandedCurrency<'id>, R>,
    ) -> alloc::string::String {
        alloc::format!(
            "{}",
            AmountFmt {
                money,
                scale: self.currency.scale()
            }
        )
    }

    pub fn try_from_static<C: StaticCurrency, R: Store>(
        &self,
        money: Money<C, R>,
    ) -> Result<Money<BrandedCurrency<'id>, R>, MoneyError> {
        self.matches(*C::INFO)?;
        Ok(Money::from_raw(money.minor_units()))
    }

    pub fn try_into_static<C: StaticCurrency, R: Store>(
        &self,
        money: Money<BrandedCurrency<'id>, R>,
    ) -> Result<Money<C, R>, MoneyError> {
        self.matches(*C::INFO)?;
        Ok(Money::from_raw(money.minor_units()))
    }

    pub fn try_adopt<'other, R: Store>(
        &self,
        other: &CurrencyGuard<'other, '_>,
        money: Money<BrandedCurrency<'other>, R>,
    ) -> Result<Money<BrandedCurrency<'id>, R>, MoneyError> {
        self.matches(other.currency)?;
        Ok(Money::from_raw(money.minor_units()))
    }

    pub fn try_brand<R: Store>(
        &self,
        any: &AnyMoney<'_, R>,
    ) -> Result<Money<BrandedCurrency<'id>, R>, MoneyError> {
        self.matches(any.currency())?;
        Ok(Money::from_raw(*any.container()))
    }

    pub fn to_any<R: Store>(&self, money: Money<BrandedCurrency<'id>, R>) -> AnyMoney<'a, R> {
        AnyMoney::new(self.currency, money.minor_units())
    }

    /// Cast that needs this guard's scale, for example into or out of [`Minor`].
    pub fn cast<R, R2>(
        &self,
        money: Money<BrandedCurrency<'id>, R>,
        round: Round,
    ) -> Result<Money<BrandedCurrency<'id>, R2>, MoneyError>
    where
        R: Store,
        R2: Store + CastFrom<R>,
    {
        R2::cast_from(money.minor_units(), self.currency.scale(), round).map(Money::from_raw)
    }

    fn matches(&self, other: Currency<'_>) -> Result<(), MoneyError> {
        if self.currency == other {
            Ok(())
        } else {
            Err(MoneyError::CurrencyMismatch)
        }
    }
}

struct AmountFmt<'m, 'id, R: WriteAmount> {
    money: &'m Money<BrandedCurrency<'id>, R>,
    scale: u8,
}

impl<R: WriteAmount> fmt::Display for AmountFmt<'_, '_, R> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        R::write_amount(self.money.minor_units(), self.scale, f)
    }
}
