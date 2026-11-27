//! [`AnyMoney`]: an amount plus a borrowed [`Currency`](crate::Currency).
//!
//! Arithmetic and splitting are inherent methods delegated to store capabilities.

#![allow(clippy::double_must_use, private_bounds)]

#[cfg(feature = "alloc")]
extern crate alloc;

use core::cmp::Ordering;
use core::hash::{Hash, Hasher};
use core::ops::{Mul, MulAssign, Neg};

use crate::currency::{Currency, StaticCurrency};
use crate::error::{self, MoneyError};
use crate::money::Money;
use crate::round::Round;
use crate::store::ScaleBy;
use crate::store::{CoreArithmetic, SplitAllocate};
use crate::store::{Minor, Store};

/// An amount plus the [`Currency`] it was denominated in.
///
/// There is no `+` operator. A mismatch is a [`MoneyError::CurrencyMismatch`],
/// which only `Result` can carry.
///
/// [`PartialOrd`] compares the raw amount when [`currency`](Self::currency) matches
/// (same code and scale) and returns `None` on a mismatch. There is no [`Ord`].
#[derive(Clone, Copy, Debug)]
pub struct AnyMoney<'a, R: Store = Minor<i64>> {
    pub(crate) currency: Currency<'a>,
    pub(crate) raw: R::Raw,
}

impl<'a, R: Store> AnyMoney<'a, R> {
    pub fn from_raw(currency: Currency<'a>, raw: R::Raw) -> Self {
        let _ = <R as crate::store::sealed::Sealed>::SCALE_CHECK;
        Self { currency, raw }
    }

    pub fn currency(self) -> Currency<'a> {
        self.currency
    }

    pub fn raw(self) -> R::Raw {
        self.raw
    }

    /// # Errors
    ///
    /// Returns [`MoneyError::CurrencyMismatch`] when the currency does not match.
    pub fn try_into_static<C: StaticCurrency>(self) -> Result<Money<C, R>, MoneyError> {
        if self.currency != *C::INFO {
            return Err(MoneyError::CurrencyMismatch);
        }
        Ok(Money::from_raw(self.raw))
    }
}

impl<R> PartialEq for AnyMoney<'_, R>
where
    R: Store,
    R::Raw: PartialEq,
{
    fn eq(&self, other: &Self) -> bool {
        self.currency == other.currency && self.raw == other.raw
    }
}

impl<R> Eq for AnyMoney<'_, R>
where
    R: Store,
    R::Raw: Eq,
{
}

impl<R> PartialOrd for AnyMoney<'_, R>
where
    R: Store,
    R::Raw: PartialOrd,
{
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        if self.currency != other.currency {
            return None;
        }
        self.raw.partial_cmp(&other.raw)
    }
}

impl<R> Hash for AnyMoney<'_, R>
where
    R: Store,
    R::Raw: Hash,
{
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.currency.hash(state);
        self.raw.hash(state);
    }
}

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
        S::checked_add_raw(self.raw, rhs.raw).map(|raw| Self {
            currency: self.currency,
            raw,
        })
    }
    /// # Errors
    ///
    /// Returns [`MoneyError::CurrencyMismatch`] when the currencies differ and
    /// [`MoneyError::Overflow`] when the result does not fit.
    pub fn checked_sub(self, rhs: AnyMoney<'_, S>) -> Result<Self, MoneyError> {
        same_currency(self.currency, rhs.currency)?;
        S::checked_sub_raw(self.raw, rhs.raw).map(|raw| Self {
            currency: self.currency,
            raw,
        })
    }
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] or [`MoneyError::Inexact`] when the product
    /// does not fit or is not exact for the given [`Round`].
    pub fn checked_mul<Scl: Copy>(
        self,
        scalar: Scl,
        round: Round,
    ) -> Result<Self, MoneyError>
    where
        S: ScaleBy<Scl>,
    {
        S::checked_mul_raw(self.raw, scalar, round).map(|raw| Self {
            currency: self.currency,
            raw,
        })
    }
    /// # Errors
    ///
    /// Returns [`MoneyError::DivisionByZero`] when the divisor is zero,
    /// [`MoneyError::Inexact`] when the quotient is not exact for the given [`Round`],
    /// and [`MoneyError::Overflow`] when the result does not fit.
    pub fn checked_div<Scl: Copy>(
        self,
        scalar: Scl,
        round: Round,
    ) -> Result<Self, MoneyError>
    where
        S: ScaleBy<Scl>,
    {
        S::checked_div_raw(self.raw, scalar, round).map(|raw| Self {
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
        S::checked_abs_raw(self.raw).map(|raw| Self {
            currency: self.currency,
            raw,
        })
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
        let mut parts = crate::helpers::split::SplitParts::<S>::new(self.raw, N)?;
        Ok(core::array::from_fn(|_| Self {
            currency,
            raw: parts.next().expect("exact size iterator"),
        }))
    }
    /// # Errors
    ///
    /// Returns [`MoneyError::SplitByZero`] when `out` is empty.
    ///
    /// On error, `out` is left unchanged.
    pub fn split_into(self, out: &mut [Self]) -> Result<(), MoneyError> {
        let currency = self.currency;
        let parts = crate::helpers::split::SplitParts::<S>::new(self.raw, out.len())?;
        for (slot, raw) in out.iter_mut().zip(parts) {
            *slot = Self { currency, raw };
        }
        Ok(())
    }
    /// Distributes this amount across `out` by largest remainder using `weights`
    /// (one part per slot; `out.len()` must match `weights.len()`).
    ///
    /// On error, `out` is left unchanged.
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
        assert_eq!(
            weights.len(),
            out.len(),
            "allocate_into: weights.len() must match out.len()"
        );
        let currency = self.currency;
        let parts = crate::helpers::split::Allocation::<S>::new(self.raw, weights)?;
        for (slot, raw) in out.iter_mut().zip(parts) {
            *slot = Self { currency, raw };
        }
        Ok(())
    }

    #[cfg(feature = "alloc")]
    #[must_use]
    #[cfg_attr(docsrs, doc(cfg(feature = "alloc")))]
    /// # Errors
    ///
    /// Returns [`MoneyError::SplitByZero`] when `n` is zero.
    pub fn split_vec(self, n: usize) -> Result<alloc::vec::Vec<Self>, MoneyError> {
        let currency = self.currency;
        Ok(crate::helpers::split::SplitParts::<S>::new(self.raw, n)?
            .map(|raw| Self { currency, raw })
            .collect())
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
        Ok(crate::helpers::split::Allocation::<S>::new(self.raw, weights)?
            .map(|raw| Self { currency, raw })
            .collect())
    }
}

impl<'a, S> AnyMoney<'a, S>
where
    S: Store + CoreArithmetic,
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

impl<'a, S> Neg for AnyMoney<'a, S>
where
    S: Store + CoreArithmetic,
{
    type Output = Self;
    /// # Panics
    ///
    /// Panics on overflow (same as `checked_neg`).
    fn neg(self) -> Self {
        self.checked_neg().expect("money negation overflowed")
    }
}

impl<'a, S> Mul<i64> for AnyMoney<'a, S>
where
    S: Store + CoreArithmetic,
    S: ScaleBy<i64>,
{
    type Output = Self;
    /// # Panics
    ///
    /// Panics when the product is not exact or does not fit.
    fn mul(self, rhs: i64) -> Self {
        error::expect_mul_exact(self.checked_mul(rhs, Round::Unnecessary))
    }
}

impl<'a, S> Mul<AnyMoney<'a, S>> for i64
where
    S: Store + CoreArithmetic,
    S: ScaleBy<i64>,
{
    type Output = AnyMoney<'a, S>;
    /// # Panics
    ///
    /// Panics when the product is not exact or does not fit.
    fn mul(self, rhs: AnyMoney<'a, S>) -> AnyMoney<'a, S> {
        error::expect_mul_exact(rhs.checked_mul(self, Round::Unnecessary))
    }
}

impl<'a, S> MulAssign<i64> for AnyMoney<'a, S>
where
    S: Store + CoreArithmetic,
    S: ScaleBy<i64>,
{
    fn mul_assign(&mut self, rhs: i64) {
        *self = error::expect_mul_exact(self.checked_mul(rhs, Round::Unnecessary));
    }
}

#[cfg(feature = "decimal")]
mod dec_ops {
    use super::*;
    use crate::store::Dec;
    use rust_decimal::Decimal;

    impl<'a> Mul<Decimal> for AnyMoney<'a, Dec>
    where
        Dec: ScaleBy<Decimal>,
    {
        type Output = AnyMoney<'a, Dec>;
        /// # Panics
        ///
        /// Panics when the product is not exact or does not fit.
        fn mul(self, rhs: Decimal) -> Self {
            error::expect_mul_exact(self.checked_mul(rhs, Round::Unnecessary))
        }
    }

    impl<'a> Mul<AnyMoney<'a, Dec>> for Decimal
    where
        Dec: ScaleBy<Decimal>,
    {
        type Output = AnyMoney<'a, Dec>;
        /// # Panics
        ///
        /// Panics when the product is not exact or does not fit.
        fn mul(self, rhs: AnyMoney<'a, Dec>) -> AnyMoney<'a, Dec> {
            error::expect_mul_exact(rhs.checked_mul(self, Round::Unnecessary))
        }
    }

    impl<'a> MulAssign<Decimal> for AnyMoney<'a, Dec>
    where
        Dec: ScaleBy<Decimal>,
    {
        fn mul_assign(&mut self, rhs: Decimal) {
            *self = error::expect_mul_exact(self.checked_mul(rhs, Round::Unnecessary));
        }
    }
}