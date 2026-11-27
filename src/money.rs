//! Amounts. [`Money`] stores only the raw value. [`AnyMoney`](crate::AnyMoney) also stores a [`Currency`].
//!
//! Arithmetic, casts, and splitting are inherent methods delegated to store capabilities.
//!
//! [`Money`]'s [`Display`](core::fmt::Display) is stable (`USD 19.99`). [`Debug`] is
//! unstable and names the currency marker type.

#![allow(clippy::double_must_use, private_bounds)]

#[cfg(feature = "alloc")]
extern crate alloc;

use core::cmp::Ordering;
use core::fmt;
use core::hash::{Hash, Hasher};
use core::iter::Sum;
use core::marker::PhantomData;
use core::ops::{Add, AddAssign, Mul, MulAssign, Neg, Sub, SubAssign};

use crate::any_money::AnyMoney;
use crate::currency::{Currency, CurrencyKind, StaticCurrency};
use crate::error::{self, MoneyError};
use crate::round::Round;
use crate::store::ScaleBy;
use crate::store::{CoreArithmetic, SplitAllocate};
use crate::store::{Minor, Store};

/// An amount in currency `C` stored under `R`.
///
/// `#[repr(transparent)]` and a zero-sized phantom make this the same size and
/// ABI as `R::Raw`. The phantom is invariant in `C`, so two generativity brands
/// do not unify.
#[repr(transparent)]
pub struct Money<C: CurrencyKind, R: Store = Minor<i64>> {
    pub(crate) raw: R::Raw,
    _currency: PhantomData<fn(C) -> C>,
}

impl<C: CurrencyKind, R: Store> Money<C, R> {
    pub(crate) const fn new_raw(raw: R::Raw) -> Self {
        let _ = <R as crate::store::sealed::Sealed>::SCALE_CHECK;
        Self {
            raw,
            _currency: PhantomData,
        }
    }

    /// Stored raw amount for store `R`: subunit count for [`Minor`], scaled
    /// integer for [`Fixed`](crate::Fixed); with the `decimal` feature, `Dec` uses
    /// `rust_decimal::Decimal`.
    pub fn raw(self) -> R::Raw {
        self.raw
    }
}

impl<C: StaticCurrency, R: Store> Money<C, R> {
    /// Infallible constructor from the store's raw representation.
    ///
    /// Branded amounts use [`CurrencyGuard::from_raw`](crate::CurrencyGuard::from_raw).
    pub fn from_raw(raw: R::Raw) -> Self {
        Self::new_raw(raw)
    }
}

impl<C: CurrencyKind, R: Store> Copy for Money<C, R> {}

impl<C: CurrencyKind, R: Store> Clone for Money<C, R> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<C, R> PartialEq for Money<C, R>
where
    C: CurrencyKind,
    R: Store,
    R::Raw: PartialEq,
{
    fn eq(&self, other: &Self) -> bool {
        self.raw == other.raw
    }
}

impl<C, R> Eq for Money<C, R>
where
    C: CurrencyKind,
    R: Store,
    R::Raw: Eq,
{
}

impl<C, R> PartialOrd for Money<C, R>
where
    C: CurrencyKind,
    R: Store,
    R::Raw: PartialOrd,
{
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        self.raw.partial_cmp(&other.raw)
    }
}

impl<C, R> Ord for Money<C, R>
where
    C: CurrencyKind,
    R: Store,
    R::Raw: Ord,
{
    fn cmp(&self, other: &Self) -> Ordering {
        self.raw.cmp(&other.raw)
    }
}

impl<C, R> Hash for Money<C, R>
where
    C: CurrencyKind,
    R: Store,
    R::Raw: Hash,
{
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.raw.hash(state);
    }
}

impl<C, R> fmt::Debug for Money<C, R>
where
    C: CurrencyKind,
    R: Store,
    R::Raw: fmt::Debug,
{
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Money")
            .field("raw", &self.raw)
            .field("currency", &core::any::type_name::<C>())
            .finish()
    }
}

impl<C, R> Money<C, R>
where
    C: StaticCurrency,
    R: Store,
{
    pub fn currency(self) -> &'static Currency<'static> {
        let _ = self;
        C::INFO
    }

    pub fn to_any(self) -> AnyMoney<'static, R> {
        AnyMoney {
            currency: *C::INFO,
            raw: self.raw,
        }
    }
}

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
        Scl: Copy,
        S: ScaleBy<Scl>,
    {
        S::checked_mul_raw(self.raw, scalar, round).map(Self::new_raw)
    }
    #[must_use]
    /// # Errors
    ///
    /// Returns [`MoneyError::DivisionByZero`] when the divisor is zero, [`MoneyError::Inexact`] when the quotient is not exact for the given [`Round`], and [`MoneyError::Overflow`] when the result does not fit.
    pub fn checked_div<Scl>(self, scalar: Scl, round: Round) -> Result<Self, MoneyError>
    where
        Scl: Copy,
        S: ScaleBy<Scl>,
    {
        S::checked_div_raw(self.raw, scalar, round).map(Self::new_raw)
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
        let mut parts = crate::split::SplitParts::<S>::new(self.raw, N)?;
        Ok(core::array::from_fn(|_| {
            Self::new_raw(parts.next().expect("exact size iterator"))
        }))
    }
    /// # Errors
    ///
    /// Returns [`MoneyError::SplitByZero`] when `out` is empty.
    ///
    /// On error, `out` is left unchanged.
    pub fn split_into(self, out: &mut [Self]) -> Result<(), MoneyError> {
        let parts = crate::split::SplitParts::<S>::new(self.raw, out.len())?;
        for (slot, raw) in out.iter_mut().zip(parts) {
            *slot = Self::new_raw(raw);
        }
        Ok(())
    }
    /// Distributes this amount across `out` by largest remainder using `weights`
    /// (one part per slot; `out.len()` must match `weights.len()`).
    ///
    /// On error, `out` is left unchanged.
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
        assert_eq!(
            weights.len(),
            out.len(),
            "allocate_into: weights.len() must match out.len()"
        );
        let parts = crate::split::Allocation::<S>::new(self.raw, weights)?;
        for (slot, raw) in out.iter_mut().zip(parts) {
            *slot = Self::new_raw(raw);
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
        Ok(crate::split::SplitParts::<S>::new(self.raw, n)?
            .map(Self::new_raw)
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
        Ok(crate::split::Allocation::<S>::new(self.raw, weights)?
            .map(Self::new_raw)
            .collect())
    }
}

impl<C: StaticCurrency, S> Money<C, S>
where
    S: Store + CoreArithmetic,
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

impl<C: CurrencyKind, S> Add for Money<C, S>
where
    S: Store + CoreArithmetic,
{
    type Output = Self;
    /// # Panics
    ///
    /// Panics on overflow (same as `checked_add`).
    fn add(self, rhs: Self) -> Self {
        self.checked_add(rhs).expect("money addition overflowed")
    }
}

impl<C: CurrencyKind, S> Sub for Money<C, S>
where
    S: Store + CoreArithmetic,
{
    type Output = Self;
    /// # Panics
    ///
    /// Panics on overflow (same as `checked_sub`).
    fn sub(self, rhs: Self) -> Self {
        self.checked_sub(rhs).expect("money subtraction overflowed")
    }
}

impl<C: CurrencyKind, S> Neg for Money<C, S>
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

impl<C: CurrencyKind, S> Mul<i64> for Money<C, S>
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

impl<C: CurrencyKind, S> Mul<Money<C, S>> for i64
where
    S: Store + CoreArithmetic,
    S: ScaleBy<i64>,
{
    type Output = Money<C, S>;
    /// # Panics
    ///
    /// Panics when the product is not exact or does not fit.
    fn mul(self, rhs: Money<C, S>) -> Money<C, S> {
        error::expect_mul_exact(rhs.checked_mul(self, Round::Unnecessary))
    }
}

impl<C: CurrencyKind, S> AddAssign for Money<C, S>
where
    S: Store + CoreArithmetic,
{
    fn add_assign(&mut self, rhs: Self) {
        *self = self.checked_add(rhs).expect("money addition overflowed");
    }
}

impl<C: CurrencyKind, S> SubAssign for Money<C, S>
where
    S: Store + CoreArithmetic,
{
    fn sub_assign(&mut self, rhs: Self) {
        *self = self.checked_sub(rhs).expect("money subtraction overflowed");
    }
}

impl<C: CurrencyKind, S> MulAssign<i64> for Money<C, S>
where
    S: Store + CoreArithmetic,
    S: ScaleBy<i64>,
{
    fn mul_assign(&mut self, rhs: i64) {
        *self = error::expect_mul_exact(self.checked_mul(rhs, Round::Unnecessary));
    }
}

impl<C: StaticCurrency, S> Sum for Money<C, S>
where
    S: Store + CoreArithmetic,
{
    /// # Panics
    ///
    /// Panics when any addition in the fold overflows (same as the `+` operator).
    fn sum<I: Iterator<Item = Self>>(iter: I) -> Self {
        iter.fold(Self::new_raw(S::zero_raw()), |acc, item| acc + item)
    }
}

#[cfg(feature = "decimal")]
mod dec_ops {
    use super::*;
    use crate::store::Dec;
    use rust_decimal::Decimal;

    impl<C: CurrencyKind> Mul<Decimal> for Money<C, Dec>
    where
        Dec: ScaleBy<Decimal>,
    {
        type Output = Money<C, Dec>;
        /// # Panics
        ///
        /// Panics when the product is not exact or does not fit.
        fn mul(self, rhs: Decimal) -> Self {
            error::expect_mul_exact(self.checked_mul(rhs, Round::Unnecessary))
        }
    }

    impl<C: CurrencyKind> Mul<Money<C, Dec>> for Decimal
    where
        Dec: ScaleBy<Decimal>,
    {
        type Output = Money<C, Dec>;
        /// # Panics
        ///
        /// Panics when the product is not exact or does not fit.
        fn mul(self, rhs: Money<C, Dec>) -> Money<C, Dec> {
            error::expect_mul_exact(rhs.checked_mul(self, Round::Unnecessary))
        }
    }

    impl<C: CurrencyKind> MulAssign<Decimal> for Money<C, Dec>
    where
        Dec: ScaleBy<Decimal>,
    {
        fn mul_assign(&mut self, rhs: Decimal) {
            *self = error::expect_mul_exact(self.checked_mul(rhs, Round::Unnecessary));
        }
    }
}

#[cfg(test)]
mod split_into_tests {
    use super::*;
    use crate::{define_currency, MoneyError};

    define_currency!(TUsd, "TUSD", 2);

    fn sentinel() -> Money<TUsd> {
        Money::from_raw(0xdead)
    }

    #[test]
    fn split_into_err_leaves_out_unchanged() {
        let cash = Money::<TUsd>::from_minor(100);
        let mut out: [Money<TUsd>; 0] = [];
        assert_eq!(cash.split_into(&mut out), Err(MoneyError::SplitByZero));
    }

    #[test]
    fn allocate_into_err_leaves_out_unchanged() {
        let cash = Money::<TUsd>::from_minor(100);
        let mut out = [sentinel(), sentinel()];
        assert_eq!(
            cash.allocate_into(&[0, 0], &mut out),
            Err(MoneyError::ZeroWeightSum)
        );
        assert_eq!(out, [sentinel(), sentinel()]);

        let mut empty: [Money<TUsd>; 0] = [];
        assert_eq!(
            cash.allocate_into(&[], &mut empty),
            Err(MoneyError::EmptyAllocation)
        );
    }
}
