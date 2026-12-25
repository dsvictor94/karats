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
use crate::store::{CoreArithmetic, ExactScaleBy, ScaleBy, SplitAllocate};
use crate::store::{Minor, Store};

/// An amount plus the [`Currency`] it was denominated in.
///
/// A mismatch is a [`MoneyError::CurrencyMismatch`],
/// which only [`Result`](Result) can carry. Scalar `*` is right-hand only
/// (`amount * 3`), same as [`Money`](crate::Money).
///
/// [`Eq`](Eq) compares code, scale, and the raw value. [`PartialOrd`] compares
/// the raw amount when [`currency`](Self::currency) matches (same code and scale)
/// and returns `None` on a mismatch. [`Hash`](core::hash::Hash)
/// covers the currency and the raw amount.
#[derive(Clone, Copy, Debug)]
pub struct AnyMoney<'a, R: Store = Minor<i64>> {
    pub(crate) currency: Currency<'a>,
    pub(crate) raw: R::Raw,
}

impl<'a, R: Store> AnyMoney<'a, R> {
    /// Creates a value from the store's raw representation.
    ///
    /// # Examples
    ///
    /// ```
    /// use karats::{AnyMoney, Currency};
    ///
    /// let amt: AnyMoney = AnyMoney::from_raw(Currency::new("USD", 2), 500);
    /// assert_eq!(amt.raw(), 500);
    /// ```
    pub fn from_raw(currency: Currency<'a>, raw: R::Raw) -> Self {
        let () = <R as crate::store::sealed::Sealed>::SCALE_CHECK;
        Self { currency, raw }
    }

    /// Returns the currency description carried by this value.
    pub fn currency(self) -> Currency<'a> {
        self.currency
    }

    /// Returns the stored raw amount.
    pub fn raw(self) -> R::Raw {
        self.raw
    }

    /// Converts into static [`Money`](crate::Money) when the currency matches `C`.
    ///
    /// # Errors
    ///
    /// Returns [`MoneyError::CurrencyMismatch`] when the currency does not match.
    ///
    /// # Examples
    ///
    /// ```
    /// use karats::{define_currency, AnyMoney, Currency, Money, MoneyError};
    ///
    /// define_currency!(Usd, "USD", 2);
    /// let any = AnyMoney::from_raw(Currency::new("USD", 2), 100);
    /// let usd: Money<Usd> = any.try_into_static()?;
    /// assert_eq!(usd.raw(), 100);
    /// let eur: AnyMoney = AnyMoney::from_raw(Currency::new("EUR", 2), 1);
    /// assert_eq!(eur.try_into_static::<Usd>(), Err(MoneyError::CurrencyMismatch));
    /// # Ok::<(), MoneyError>(())
    /// ```
    pub fn try_into_static<C: StaticCurrency>(self) -> Result<Money<C, R>, MoneyError> {
        if self.currency != *C::INFO {
            return Err(MoneyError::CurrencyMismatch);
        }
        Ok(Money::from_raw(self.raw))
    }
}

impl<C: StaticCurrency, R: Store> TryFrom<AnyMoney<'_, R>> for Money<C, R> {
    type Error = MoneyError;

    fn try_from(value: AnyMoney<'_, R>) -> Result<Self, MoneyError> {
        value.try_into_static()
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

fn same_currency(lhs: Currency<'_>, rhs: Currency<'_>) -> Result<(), MoneyError> {
    if lhs == rhs {
        Ok(())
    } else {
        Err(MoneyError::CurrencyMismatch)
    }
}

impl<S> AnyMoney<'_, S>
where
    S: Store + CoreArithmetic,
{
    /// Negates this amount.
    ///
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] when the negation does not fit.
    pub fn checked_neg(self) -> Result<Self, MoneyError> {
        S::checked_neg_raw(self.raw).map(|raw| Self {
            currency: self.currency,
            raw,
        })
    }
    /// Adds `rhs` when both values share a code and a scale.
    ///
    /// The result keeps `self`'s currency.
    ///
    /// # Errors
    ///
    /// Returns [`MoneyError::CurrencyMismatch`] when the code or scale differs,
    /// and [`MoneyError::Overflow`] when the sum does not fit.
    ///
    /// # Examples
    ///
    /// ```
    /// use karats::{AnyMoney, Currency, Minor, MoneyError};
    ///
    /// let usd = Currency::new("USD", 2);
    /// let eur = Currency::new("EUR", 2);
    /// let mills = Currency::new("USD", 3);
    /// let price = AnyMoney::<Minor<i64>>::from_minor(usd, 10);
    /// assert_eq!(
    ///     price.checked_add(AnyMoney::<Minor<i64>>::from_minor(eur, 1)),
    ///     Err(MoneyError::CurrencyMismatch)
    /// );
    /// assert_eq!(
    ///     price.checked_add(AnyMoney::<Minor<i64>>::from_minor(mills, 1)),
    ///     Err(MoneyError::CurrencyMismatch)
    /// );
    /// assert_eq!(
    ///     price.partial_cmp(&AnyMoney::<Minor<i64>>::from_minor(eur, 10)),
    ///     None
    /// );
    /// assert!(price < AnyMoney::<Minor<i64>>::from_minor(usd, 11));
    /// ```
    pub fn checked_add(self, rhs: AnyMoney<'_, S>) -> Result<Self, MoneyError> {
        same_currency(self.currency, rhs.currency)?;
        S::checked_add_raw(self.raw, rhs.raw).map(|raw| Self {
            currency: self.currency,
            raw,
        })
    }
    /// Subtracts `rhs`.
    ///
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
    /// Multiplies by `scalar`, using the rounding mode when the product is not exact.
    /// On `Dec`, and for a `Decimal` scalar, one rounding is applied when the exact
    /// coefficient or scale does not fit. A [`crate::Ratio`] scalar on any store applies one
    /// rounding from the exact rational when the result is not exact.
    ///
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] when the product does not fit, and
    /// [`MoneyError::Inexact`] when the rounding mode is [`Round::Unnecessary`] and a nonzero
    /// digit would be discarded. When the exact product is not an integer and does not fit,
    /// [`Round::Unnecessary`] returns [`MoneyError::Inexact`].
    /// On `Dec`, a coefficient with magnitude at or above `2^96` yields
    /// [`MoneyError::Overflow`] even under [`Round::Unnecessary`]; [`Minor`](crate::Minor) and
    /// [`Fixed`](crate::Fixed) report [`MoneyError::Inexact`] before [`MoneyError::Overflow`].
    pub fn checked_mul<Scl: Copy>(self, scalar: Scl, round: Round) -> Result<Self, MoneyError>
    where
        S: ScaleBy<Scl>,
    {
        S::checked_mul_raw(self.raw, scalar, round).map(|raw| Self {
            currency: self.currency,
            raw,
        })
    }
    /// Divides by `scalar`, rounding the quotient with the rounding mode.
    ///
    /// # Errors
    ///
    /// Returns [`MoneyError::DivisionByZero`] when `scalar` is zero,
    /// [`MoneyError::Inexact`] when the rounding mode is [`Round::Unnecessary`] and the
    /// quotient is not exact, and [`MoneyError::Overflow`] when the result does not fit.
    /// On `Dec`, a coefficient with magnitude at or above `2^96` yields
    /// [`MoneyError::Overflow`] even under [`Round::Unnecessary`]; [`Minor`](crate::Minor) and
    /// [`Fixed`](crate::Fixed) report [`MoneyError::Inexact`] before [`MoneyError::Overflow`].
    pub fn checked_div<Scl: Copy>(self, scalar: Scl, round: Round) -> Result<Self, MoneyError>
    where
        S: ScaleBy<Scl>,
    {
        S::checked_div_raw(self.raw, scalar, round).map(|raw| Self {
            currency: self.currency,
            raw,
        })
    }
    /// Remainder of this amount divided by `rhs`. The sign matches `self`, as with Rust `%`.
    ///
    /// # Errors
    ///
    /// Returns [`MoneyError::CurrencyMismatch`] when the currencies differ,
    /// [`MoneyError::DivisionByZero`] when the divisor is zero, and
    /// [`MoneyError::Overflow`] when a `Dec` remainder does not fit.
    pub fn checked_rem(self, rhs: AnyMoney<'_, S>) -> Result<Self, MoneyError> {
        same_currency(self.currency, rhs.currency)?;
        S::checked_rem_raw(self.raw, rhs.raw).map(|raw| Self {
            currency: self.currency,
            raw,
        })
    }
    #[must_use]
    /// Exact share of `rhs` represented by `self`, when code and scale match.
    ///
    /// [`MoneyError::CurrencyMismatch`] is returned before
    /// [`MoneyError::DivisionByZero`], so `USD 10 / EUR 0` is a currency error,
    /// not division by zero.
    ///
    /// # Errors
    ///
    /// Returns [`MoneyError::CurrencyMismatch`] when the code or scale differs,
    /// [`MoneyError::DivisionByZero`] when `rhs` is zero (same currency), and
    /// [`MoneyError::Overflow`] when the quotient does not fit in [`crate::Ratio`].
    pub fn checked_ratio(self, rhs: AnyMoney<'_, S>) -> Result<crate::Ratio, MoneyError> {
        same_currency(self.currency, rhs.currency)?;
        S::checked_ratio_raw(self.raw, rhs.raw)
    }

    /// Reports whether the stored amount is zero.
    pub fn is_zero(self) -> bool {
        S::is_zero_raw(self.raw)
    }
    /// Reports whether the stored amount is greater than zero.
    pub fn is_positive(self) -> bool {
        S::is_positive_raw(self.raw)
    }
    /// Reports whether the stored amount is less than zero.
    pub fn is_negative(self) -> bool {
        S::is_negative_raw(self.raw)
    }
    /// Returns `-1`, `0`, or `1` for the sign of the stored amount.
    pub fn signum(self) -> i8 {
        S::signum_raw(self.raw)
    }
    /// Absolute value of this amount.
    ///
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

impl<S> AnyMoney<'_, S>
where
    S: Store + SplitAllocate,
{
    /// Splits into `N` parts that sum to this amount.
    ///
    /// # Errors
    ///
    /// Returns [`MoneyError::SplitByZero`] when `N` is zero.
    pub fn split_array<const N: usize>(self) -> Result<[Self; N], MoneyError> {
        let currency = self.currency;
        let mut parts = crate::store::split::SplitParts::<S>::new(self.raw, N)?;
        Ok(core::array::from_fn(|_| Self {
            currency,
            raw: parts.next().expect("exact size iterator"),
        }))
    }
    /// Splits into `out.len()` parts that sum to this amount.
    ///
    /// # Errors
    ///
    /// Returns [`MoneyError::SplitByZero`] when `out` is empty.
    ///
    /// On error, `out` is left unchanged.
    pub fn split_into(self, out: &mut [Self]) -> Result<(), MoneyError> {
        let currency = self.currency;
        let parts = crate::store::split::SplitParts::<S>::new(self.raw, out.len())?;
        for (slot, raw) in out.iter_mut().zip(parts) {
            *slot = Self { currency, raw };
        }
        Ok(())
    }
    /// Allocates this amount across `out` by largest remainder.
    ///
    /// Same rules as [`Money::allocate_into`](crate::Money::allocate_into). Every
    /// part copies this value's currency. On error, `out` is left unchanged.
    ///
    /// # Errors
    ///
    /// Returns [`MoneyError::EmptyAllocation`] when `weights` is empty,
    /// [`MoneyError::ZeroWeightSum`] when the weights sum to zero.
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
        let parts = crate::store::split::Allocation::<S>::new(self.raw, weights)?;
        for (slot, raw) in out.iter_mut().zip(parts) {
            *slot = Self { currency, raw };
        }
        Ok(())
    }

    #[cfg(feature = "alloc")]
    #[must_use]
    #[cfg_attr(docsrs, doc(cfg(feature = "alloc")))]
    /// Splits into `n` parts that sum to this amount.
    ///
    /// # Errors
    ///
    /// Returns [`MoneyError::SplitByZero`] when `n` is zero.
    pub fn split_vec(self, n: usize) -> Result<alloc::vec::Vec<Self>, MoneyError> {
        let currency = self.currency;
        Ok(crate::store::split::SplitParts::<S>::new(self.raw, n)?
            .map(|raw| Self { currency, raw })
            .collect())
    }

    #[cfg(feature = "alloc")]
    #[must_use]
    #[cfg_attr(docsrs, doc(cfg(feature = "alloc")))]
    /// Allocates this amount by largest remainder into a new vector.
    ///
    /// # Errors
    ///
    /// Returns [`MoneyError::EmptyAllocation`] when `weights` is empty,
    /// [`MoneyError::ZeroWeightSum`] when weights sum to zero.
    pub fn allocate_vec(self, weights: &[u32]) -> Result<alloc::vec::Vec<Self>, MoneyError> {
        let currency = self.currency;
        Ok(
            crate::store::split::Allocation::<S>::new(self.raw, weights)?
                .map(|raw| Self { currency, raw })
                .collect(),
        )
    }
}

impl<'a, S> AnyMoney<'a, S>
where
    S: Store + CoreArithmetic,
{
    /// Sums the items in `currency`.
    ///
    /// An empty iterator is zero in `currency`. Every item must match that code
    /// and scale.
    ///
    /// # Errors
    ///
    /// Returns [`MoneyError::CurrencyMismatch`] when an item's currency differs,
    /// and [`MoneyError::Overflow`] when the sum does not fit.
    #[must_use]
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
        Ok(Self::from_raw(currency, acc))
    }
}

impl<S> Neg for AnyMoney<'_, S>
where
    S: Store + CoreArithmetic,
{
    type Output = Self;
    /// Negates this amount.
    ///
    /// # Panics
    ///
    /// Panics on overflow, in debug and release, including negating `i64::MIN`
    /// or `i128::MIN`. Same condition as [`AnyMoney::checked_neg`](Self::checked_neg).
    fn neg(self) -> Self {
        self.checked_neg().expect("money negation overflowed")
    }
}

impl<S> Mul<i64> for AnyMoney<'_, S>
where
    S: Store + CoreArithmetic + ExactScaleBy<i64>,
{
    type Output = Self;
    /// Multiplies on the right by `rhs` (`amount * scalar`).
    ///
    /// # Panics
    ///
    /// Panics when the exact product does not fit, or when keeping it would drop
    /// a nonzero digit.
    fn mul(self, rhs: i64) -> Self {
        error::expect_mul_exact(self.checked_mul(rhs, Round::Unnecessary))
    }
}

impl<S> MulAssign<i64> for AnyMoney<'_, S>
where
    S: Store + CoreArithmetic + ExactScaleBy<i64>,
{
    /// Multiplies this binding on the right by `rhs`.
    ///
    /// # Panics
    ///
    /// Panics when the exact product does not fit. Same condition as `*`.
    fn mul_assign(&mut self, rhs: i64) {
        *self = error::expect_mul_exact(self.checked_mul(rhs, Round::Unnecessary));
    }
}

#[cfg(feature = "decimal")]
#[cfg_attr(docsrs, doc(cfg(feature = "decimal")))]
mod dec_ops {
    use super::*;
    use crate::store::Dec;
    use rust_decimal::Decimal;

    #[cfg_attr(docsrs, doc(cfg(feature = "decimal")))]
    impl<'a> Mul<Decimal> for AnyMoney<'a, Dec>
    where
        Dec: ExactScaleBy<Decimal>,
    {
        type Output = AnyMoney<'a, Dec>;
        /// Multiplies on the right by `rhs` (`amount * scalar`).
        ///
        /// # Panics
        ///
        /// Panics when the exact product's coefficient does not fit in 96 bits,
        /// or its scale does not fit in 28 without dropping a nonzero digit.
        fn mul(self, rhs: Decimal) -> Self {
            error::expect_mul_exact(self.checked_mul(rhs, Round::Unnecessary))
        }
    }

    #[cfg_attr(docsrs, doc(cfg(feature = "decimal")))]
    impl MulAssign<Decimal> for AnyMoney<'_, Dec>
    where
        Dec: ExactScaleBy<Decimal>,
    {
        /// Multiplies this binding on the right by `rhs`.
        ///
        /// # Panics
        ///
        /// Panics when the exact product does not fit. Same condition as `*`.
        fn mul_assign(&mut self, rhs: Decimal) {
            *self = error::expect_mul_exact(self.checked_mul(rhs, Round::Unnecessary));
        }
    }
}
