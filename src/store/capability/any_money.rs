#![allow(clippy::double_must_use, private_bounds)]

#[cfg(feature = "alloc")]
extern crate alloc;

use crate::currency::Currency;
use crate::error::MoneyError;
use crate::money::AnyMoney;
use crate::round::Round;
use crate::scalar::ScalarFor;
use crate::store::Store;

use super::core::CoreArithmetic;
use super::split::SplitAllocate;
use super::zero::ZeroRaw;

fn same_currency<'a>(
    lhs: Currency<'a>,
    rhs: Currency<'_>,
) -> Result<(), MoneyError> {
    if lhs == rhs {
        Ok(())
    } else {
        Err(MoneyError::CurrencyMismatch)
    }
}

impl<'a, S> AnyMoney<'a, S>
where
    S: Store + CoreArithmetic,
{
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] when the negation does not fit.
    pub fn checked_neg(self) -> Result<Self, MoneyError> {
        S::checked_neg_raw(self.raw).map(|raw| Self {
            currency: self.currency,
            raw,
        })
    }
    /// # Errors
    ///
    /// Returns [`MoneyError::CurrencyMismatch`] when the currencies differ and
    /// [`MoneyError::Overflow`] when the result does not fit.
    pub fn checked_add(self, rhs: AnyMoney<'_, S>) -> Result<Self, MoneyError> {
        same_currency(self.currency, rhs.currency)?;
        S::checked_add_raw(self.raw, rhs.raw)
            .map(|raw| Self {
                currency: self.currency,
                raw,
            })
            .map_err(|e| e)
    }
    /// # Errors
    ///
    /// Returns [`MoneyError::CurrencyMismatch`] when the currencies differ and
    /// [`MoneyError::Overflow`] when the result does not fit.
    pub fn checked_sub(self, rhs: AnyMoney<'_, S>) -> Result<Self, MoneyError> {
        same_currency(self.currency, rhs.currency)?;
        S::checked_sub_raw(self.raw, rhs.raw)
            .map(|raw| Self {
                currency: self.currency,
                raw,
            })
            .map_err(|e| e)
    }
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] or [`MoneyError::Inexact`] when the product
    /// does not fit or is not exact for the given [`Round`].
    pub fn checked_mul<Scl: ScalarFor<S>>(
        self,
        scalar: Scl,
        round: Round,
    ) -> Result<Self, MoneyError> {
        Scl::mul(self.raw, scalar, round).map(|raw| Self {
            currency: self.currency,
            raw,
        })
    }
    /// # Errors
    ///
    /// Returns [`MoneyError::DivisionByZero`] when the divisor is zero,
    /// [`MoneyError::Inexact`] when the quotient is not exact for the given [`Round`],
    /// and [`MoneyError::Overflow`] when the result does not fit.
    pub fn checked_div<Scl: ScalarFor<S>>(
        self,
        scalar: Scl,
        round: Round,
    ) -> Result<Self, MoneyError> {
        Scl::div(self.raw, scalar, round).map(|raw| Self {
            currency: self.currency,
            raw,
        })
    }
    /// # Errors
    ///
    /// Returns [`MoneyError::CurrencyMismatch`] when the currencies differ and
    /// [`MoneyError::DivisionByZero`] when the divisor is zero.
    pub fn checked_rem(self, rhs: AnyMoney<'_, S>) -> Result<Self, MoneyError> {
        same_currency(self.currency, rhs.currency)?;
        S::checked_rem_raw(self.raw, rhs.raw).map(|raw| Self {
            currency: self.currency,
            raw,
        })
    }

    pub fn is_zero(self) -> bool {
        S::is_zero_raw(self.raw)
    }
    pub fn is_positive(self) -> bool {
        S::is_positive_raw(self.raw)
    }
    pub fn is_negative(self) -> bool {
        S::is_negative_raw(self.raw)
    }
    pub fn signum(self) -> i8 {
        S::signum_raw(self.raw)
    }
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] when the operation does not fit.
    pub fn checked_abs(self) -> Result<Self, MoneyError> {
        S::checked_abs_raw(self.raw)
            .map(|raw| Self {
                currency: self.currency,
                raw,
            })
            .map_err(|e| e)
    }
}

impl<'a, S> AnyMoney<'a, S>
where
    S: Store + SplitAllocate,
{
    /// # Errors
    ///
    /// Returns [`MoneyError::SplitByZero`] when `N` is zero.
    pub fn split_array<const N: usize>(self) -> Result<[Self; N], MoneyError> {
        let currency = self.currency;
        S::split_array_raw::<N>(self.raw).map(|raw| raw.map(|raw| Self { currency, raw }))
    }
    /// # Errors
    ///
    /// Returns [`MoneyError::SplitByZero`] when `out` is empty.
    pub fn split_into(self, out: &mut [Self]) -> Result<(), MoneyError> {
        let currency = self.currency;
        let ptr = out.as_mut_ptr();
        S::split_each(self.raw, out.len(), move |index, raw| {
            // SAFETY: `index` is in range, and the callback does not hold a
            // reference across calls.
            unsafe { ptr.add(index).write(Self { currency, raw }) };
            Ok(())
        })
    }
    /// Distributes this amount across `out` by largest remainder using `weights`
    /// (one part per slot; `out.len()` must match `weights.len()`).
    ///
    /// On error, `out` may hold a partial or unspecified allocation.
    /// # Errors
    ///
    /// Returns [`MoneyError::EmptyAllocation`] when `weights` is empty,
    /// [`MoneyError::ZeroWeightSum`] when weights sum to zero, and
    /// [`MoneyError::Overflow`] when allocation does not fit.
    ///
    /// # Panics
    ///
    /// Panics when `weights.len()` does not match `out.len()`.
    pub fn allocate_into(self, weights: &[u32], out: &mut [Self]) -> Result<(), MoneyError> {
        let currency = self.currency;
        let ptr = out.as_mut_ptr();
        S::allocate_each(self.raw, weights, out.len(), move |index, raw| {
            unsafe { ptr.add(index).write(Self { currency, raw }) };
            Ok(())
        })
    }

    #[cfg(feature = "alloc")]
    #[must_use]
    #[cfg_attr(docsrs, doc(cfg(feature = "alloc")))]
    /// # Errors
    ///
    /// Returns [`MoneyError::SplitByZero`] when `n` is zero.
    pub fn split_vec(self, n: usize) -> Result<alloc::vec::Vec<Self>, MoneyError> {
        let currency = self.currency;
        S::split_vec_raw(self.raw, n)
            .map(|raw| raw.into_iter().map(|raw| Self { currency, raw }).collect())
    }

    #[cfg(feature = "alloc")]
    #[must_use]
    #[cfg_attr(docsrs, doc(cfg(feature = "alloc")))]
    /// # Errors
    ///
    /// Returns [`MoneyError::EmptyAllocation`] when `weights` is empty,
    /// [`MoneyError::ZeroWeightSum`] when weights sum to zero, and
    /// [`MoneyError::Overflow`] when allocation does not fit.
    pub fn allocate_vec(self, weights: &[u32]) -> Result<alloc::vec::Vec<Self>, MoneyError> {
        let currency = self.currency;
        S::allocate_vec_raw(self.raw, weights)
            .map(|raw| raw.into_iter().map(|raw| Self { currency, raw }).collect())
    }
}

impl<'a, S> AnyMoney<'a, S>
where
    S: Store + CoreArithmetic + ZeroRaw,
{
    /// Every item must match `currency`. An empty iterator is zero in that currency.
    #[must_use]
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] or [`MoneyError::CurrencyMismatch`] when the
    /// sum does not fit or a currency differs.
    pub fn try_sum<'b>(
        currency: Currency<'a>,
        iter: impl IntoIterator<Item = AnyMoney<'b, S>>,
    ) -> Result<Self, MoneyError> {
        let mut acc = S::zero_raw();
        for item in iter {
            if item.currency != currency {
                return Err(MoneyError::CurrencyMismatch);
            }
            acc = S::checked_add_raw(acc, item.raw)?;
        }
        Ok(Self { currency, raw: acc })
    }
}