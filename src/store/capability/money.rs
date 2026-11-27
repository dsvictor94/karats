#![allow(clippy::double_must_use, private_bounds)]

#[cfg(feature = "alloc")]
extern crate alloc;

use crate::currency::{CurrencyKind, StaticCurrency};
use crate::error::MoneyError;
use crate::money::{raw_slice_mut, Money};
use crate::round::Round;
use crate::scalar::ScalarFor;
use crate::store::Store;

use super::core::CoreArithmetic;
use super::split::SplitAllocate;
use super::zero::ZeroRaw;

impl<C: CurrencyKind, S> Money<C, S>
where
    S: Store + CoreArithmetic,
{
    #[must_use]
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] when the operation does not fit.
    pub fn checked_add(self, rhs: Self) -> Result<Self, MoneyError> {
        S::checked_add_raw(self.raw, rhs.raw).map(Self::new_raw)
    }
    #[must_use]
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] when the operation does not fit.
    pub fn checked_sub(self, rhs: Self) -> Result<Self, MoneyError> {
        S::checked_sub_raw(self.raw, rhs.raw).map(Self::new_raw)
    }
    #[must_use]
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] when the operation does not fit.
    pub fn checked_neg(self) -> Result<Self, MoneyError> {
        S::checked_neg_raw(self.raw).map(Self::new_raw)
    }
    #[must_use]
    /// # Errors
    ///
    /// Returns [`MoneyError::DivisionByZero`] when the divisor is zero.
    pub fn checked_rem(self, rhs: Self) -> Result<Self, MoneyError> {
        S::checked_rem_raw(self.raw, rhs.raw).map(Self::new_raw)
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
    /// Returns `-1`, `0`, or `1` according to the sign of the stored amount.
    pub fn signum(self) -> i8 {
        S::signum_raw(self.raw)
    }
    #[must_use]
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] when the operation does not fit.
    pub fn checked_abs(self) -> Result<Self, MoneyError> {
        S::checked_abs_raw(self.raw).map(Self::new_raw)
    }
    #[must_use]
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] or [`MoneyError::Inexact`] when the product does not fit or is not exact for the given [`Round`].
    pub fn checked_mul<Scl>(self, scalar: Scl, round: Round) -> Result<Self, MoneyError>
    where
        Scl: ScalarFor<S>,
    {
        Scl::mul(self.raw, scalar, round).map(Self::new_raw)
    }
    #[must_use]
    /// # Errors
    ///
    /// Returns [`MoneyError::DivisionByZero`] when the divisor is zero, [`MoneyError::Inexact`] when the quotient is not exact for the given [`Round`], and [`MoneyError::Overflow`] when the result does not fit.
    pub fn checked_div<Scl>(self, scalar: Scl, round: Round) -> Result<Self, MoneyError>
    where
        Scl: ScalarFor<S>,
    {
        Scl::div(self.raw, scalar, round).map(Self::new_raw)
    }
}

impl<C: CurrencyKind, S> Money<C, S>
where
    S: Store + SplitAllocate,
{
    #[must_use]
    /// # Errors
    ///
    /// Returns [`MoneyError::SplitByZero`] when `N` is zero.
    pub fn split_array<const N: usize>(self) -> Result<[Self; N], MoneyError> {
        S::split_array_raw::<N>(self.raw).map(|raw| raw.map(Self::new_raw))
    }
    /// # Errors
    ///
    /// Returns [`MoneyError::SplitByZero`] when `out` is empty.
    pub fn split_into(self, out: &mut [Self]) -> Result<(), MoneyError> {
        S::split_into_raw(self.raw, raw_slice_mut(out))
    }
    /// Distributes this amount across `out` by largest remainder using `weights`
    /// (one part per slot; `out.len()` must match `weights.len()`).
    ///
    /// On error, `out` may hold a partial or unspecified allocation.
    #[must_use]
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
        S::allocate_into_raw(self.raw, weights, raw_slice_mut(out))
    }
    #[cfg(feature = "alloc")]
    #[must_use]
    #[cfg_attr(docsrs, doc(cfg(feature = "alloc")))]
    /// # Errors
    ///
    /// Returns [`MoneyError::SplitByZero`] when `n` is zero.
    pub fn split_vec(self, n: usize) -> Result<alloc::vec::Vec<Self>, MoneyError> {
        S::split_vec_raw(self.raw, n)
            .map(|raw| raw.into_iter().map(Self::new_raw).collect())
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
        S::allocate_vec_raw(self.raw, weights)
            .map(|raw| raw.into_iter().map(Self::new_raw).collect())
    }
}

impl<C: StaticCurrency, S> Money<C, S>
where
    S: Store + CoreArithmetic + ZeroRaw,
{
    /// Empty input is zero in `C`.
    #[must_use]
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] when the sum does not fit.
    pub fn try_sum(iter: impl IntoIterator<Item = Self>) -> Result<Self, MoneyError> {
        let mut acc = Self::new_raw(S::zero_raw());
        for item in iter {
            acc = acc.checked_add(item)?;
        }
        Ok(acc)
    }
}