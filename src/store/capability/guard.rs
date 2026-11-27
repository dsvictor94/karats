#![allow(private_bounds)]

use crate::error::MoneyError;
use crate::guard::{BrandedCurrency, CurrencyGuard};
use crate::money::Money;
use crate::store::Store;

use super::core::CoreArithmetic;
use super::zero::ZeroRaw;

impl<'id, S> CurrencyGuard<'id, '_, S>
where
    S: Store + ZeroRaw,
{
    #[must_use]
    pub fn zero(&self) -> Money<BrandedCurrency<'id>, S> {
        let _ = self;
        Money::new_raw(S::zero_raw())
    }
}

impl<'id, S> CurrencyGuard<'id, '_, S>
where
    S: Store + CoreArithmetic + ZeroRaw,
{
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] when any checked addition fails.
    pub fn try_sum(
        &self,
        iter: impl IntoIterator<Item = Money<BrandedCurrency<'id>, S>>,
    ) -> Result<Money<BrandedCurrency<'id>, S>, MoneyError> {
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
        iter: impl IntoIterator<Item = Money<BrandedCurrency<'id>, S>>,
    ) -> Money<BrandedCurrency<'id>, S> {
        self.try_sum(iter).expect("money sum overflowed")
    }
}