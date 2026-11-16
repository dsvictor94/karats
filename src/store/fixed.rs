//! Integer with an explicit decimal scale, in powers of ten of the major unit.

#![allow(clippy::double_must_use)]

use core::fmt;
use core::iter::Sum;
use core::marker::PhantomData;
use core::ops::{Add, AddAssign, Mul, MulAssign, Neg, Sub, SubAssign};
use core::str::FromStr;

use super::minor;
use super::sealed::Sealed;
use super::{Minor, Store};
use crate::currency::{CurrencyKind, StaticCurrency};
use crate::error::MoneyError;
use crate::amount_display::AmountDisplay;
use crate::format::{self, display_amount_scaled};

use crate::money::{AnyMoney, Money, raw_slice_mut};
use crate::round::Round;
use crate::scalar::ScalarFor;
use crate::split;

fn expect_money<T>(result: Result<T, MoneyError>) -> T {
    match result {
        Ok(value) => value,
        Err(MoneyError::Inexact) => panic!("money value is not exact"),
        Err(_) => panic!("money value overflowed"),
    }
}

/// Fixed-scale store. `SCALE` is the number of digits after the major unit,
/// independent of the currency's scale.
///
/// `SCALE` must be in `0..=[`MAX_CURRENCY_SCALE`](crate::MAX_CURRENCY_SCALE)` (15).
///
/// ```compile_fail
/// use karats::{Money, define_currency, Fixed};
///
/// define_currency!(Usd, "USD", 2);
/// let _ = Money::<Usd, Fixed<i64, 16>>::zero();
/// ```
#[derive(Copy, Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct Fixed<I, const SCALE: u8> {
    _i: PhantomData<fn() -> I>,
}

impl<I, const SCALE: u8> Sealed for Fixed<I, SCALE> {
    const SCALE_CHECK: () = assert!(SCALE <= crate::MAX_CURRENCY_SCALE);
}

impl<const SCALE: u8> Store for Fixed<i64, SCALE> {
    type Raw = i64;
}

impl<const SCALE: u8> Store for Fixed<i128, SCALE> {
    type Raw = i128;
}

impl<C: CurrencyKind, const SCALE: u8> Money<C, Fixed<i64, SCALE>> {
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] when the operation does not fit.
    pub const fn checked_add(self, rhs: Self) -> Result<Self, MoneyError> {
        match self.raw.checked_add(rhs.raw) {
            Some(raw) => Ok(Self::new_raw(raw)),
            None => Err(MoneyError::Overflow),
        }
    }
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] when the operation does not fit.
    pub const fn checked_sub(self, rhs: Self) -> Result<Self, MoneyError> {
        match self.raw.checked_sub(rhs.raw) {
            Some(raw) => Ok(Self::new_raw(raw)),
            None => Err(MoneyError::Overflow),
        }
    }
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] when the operation does not fit.
    pub const fn checked_neg(self) -> Result<Self, MoneyError> {
        match self.raw.checked_neg() {
            Some(raw) => Ok(Self::new_raw(raw)),
            None => Err(MoneyError::Overflow),
        }
    }
    /// # Errors
    ///
    /// Returns [`MoneyError::DivisionByZero`] when the divisor is zero.
    pub fn checked_rem(self, rhs: Self) -> Result<Self, MoneyError> {
        minor::rem_i64(self.raw, rhs.raw).map(Self::new_raw)
    }
    pub fn is_zero(self) -> bool {
        self.raw == 0
    }
    pub fn is_positive(self) -> bool {
        self.raw > 0
    }
    pub fn is_negative(self) -> bool {
        self.raw < 0
    }
    /// Returns `-1`, `0`, or `1` according to the sign of the fixed count.
    pub fn signum(self) -> i8 {
        self.raw.signum() as i8
    }
    #[must_use]
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] when the operation does not fit.
    pub fn checked_abs(self) -> Result<Self, MoneyError> {
        self.raw
            .checked_abs()
            .map(Self::new_raw)
            .ok_or(MoneyError::Overflow)
    }
    #[must_use]
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] or [`MoneyError::Inexact`] when the product does not fit or is not exact for the given [`Round`].
    pub fn checked_mul<S>(self, scalar: S, round: Round) -> Result<Self, MoneyError>
    where
        S: ScalarFor<Fixed<i64, SCALE>>,
    {
        S::mul(self.raw, scalar, round).map(Self::new_raw)
    }
    #[must_use]
    /// # Errors
    ///
    /// Returns [`MoneyError::DivisionByZero`] when the divisor is zero, [`MoneyError::Inexact`] when the quotient is not exact for the given [`Round`], and [`MoneyError::Overflow`] when the result does not fit.
    pub fn checked_div<S>(self, scalar: S, round: Round) -> Result<Self, MoneyError>
    where
        S: ScalarFor<Fixed<i64, SCALE>>,
    {
        S::div(self.raw, scalar, round).map(Self::new_raw)
    }
    #[must_use]
    /// # Errors
    ///
    /// Returns [`MoneyError::SplitByZero`] when `N` is zero.
    pub fn split_array<const N: usize>(self) -> Result<[Self; N], MoneyError> {
        let mut raw = [0; N];
        split::split_i64(self.raw, &mut raw)?;
        Ok(raw.map(Self::new_raw))
    }
    /// # Errors
    ///
    /// Returns [`MoneyError::SplitByZero`] when `out` is empty.
    pub fn split_into(self, out: &mut [Self]) -> Result<(), MoneyError> {
        split::split_i64(self.raw, raw_slice_mut(out))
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
        split::allocate_i64(self.raw, weights, raw_slice_mut(out))
    }
    #[cfg(feature = "alloc")]
    #[must_use]
    /// # Errors
    ///
    /// Returns [`MoneyError::SplitByZero`] when `n` is zero.
    pub fn split_vec(self, n: usize) -> Result<alloc::vec::Vec<Self>, MoneyError> {
        let mut raw = alloc::vec![0; n];
        split::split_i64(self.raw, &mut raw)?;
        Ok(raw.into_iter().map(Self::new_raw).collect())
    }
    #[cfg(feature = "alloc")]
    #[must_use]
    /// # Errors
    ///
    /// Returns [`MoneyError::EmptyAllocation`] when `weights` is empty,
    /// [`MoneyError::ZeroWeightSum`] when weights sum to zero, and
    /// [`MoneyError::Overflow`] when allocation does not fit.
    pub fn allocate_vec(self, weights: &[u32]) -> Result<alloc::vec::Vec<Self>, MoneyError> {
        let mut raw = alloc::vec![0; weights.len()];
        split::allocate_i64(self.raw, weights, &mut raw)?;
        Ok(raw.into_iter().map(Self::new_raw).collect())
    }
}

impl<C: StaticCurrency, const SCALE: u8> fmt::Display for Money<C, Fixed<i64, SCALE>> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} ", C::INFO.code())?;
        fmt::Display::fmt(&self.display_amount(), f)
    }
}

impl<C: StaticCurrency, const SCALE: u8> fmt::Display
    for AmountDisplay<&Money<C, Fixed<i64, SCALE>>>
{
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        display_amount_scaled(i128::from(self.0.raw), u32::from(SCALE), f)
    }
}

impl<'a, const SCALE: u8> AnyMoney<'a, Fixed<i64, SCALE>> {
    /// Zero in `currency`.
    pub const fn zero(currency: crate::currency::Currency<'a>) -> Self {
        Self::from_raw(currency, 0)
    }

    /// # Panics
    ///
    /// Panics when the minor count does not fit at this fixed scale or is not exact.
    pub fn from_minor(currency: crate::currency::Currency<'a>, minor: i64) -> Self {
        let raw = expect_money(crate::cast::rescale_i64(
            minor,
            u32::from(currency.scale()),
            u32::from(SCALE),
            Round::Unnecessary,
        ));
        Self::from_raw(currency, raw)
    }

    /// # Panics
    ///
    /// Panics when `major * 10^SCALE` does not fit.
    pub fn from_major(currency: crate::currency::Currency<'a>, major: i64) -> Self {
        let Some(factor) = crate::pow10::pow10_i64(u32::from(SCALE)) else {
            if major == 0 {
                return Self::from_raw(currency, 0);
            }
            panic!("money value overflowed");
        };
        let Some(raw) = major.checked_mul(factor) else {
            panic!("money value overflowed");
        };
        Self::from_raw(currency, raw)
    }

    /// # Errors
    ///
    /// Returns [`MoneyError::InvalidAmount`] for malformed text,
    /// [`MoneyError::Inexact`] when `round` is [`Round::Unnecessary`] and rounding
    /// would discard a nonzero digit, and [`MoneyError::Overflow`] when the result
    /// does not fit.
    pub fn parse(
        currency: crate::currency::Currency<'a>,
        amount: &str,
        round: Round,
    ) -> Result<Self, MoneyError> {
        currency
            .parse_fixed_i64::<SCALE>(amount, round)
            .map(|raw| Self::from_raw(currency, raw))
    }

    /// Parse amount-only text at fixed scale `SCALE` (inverse of [`display_amount`](Self::display_amount)).
    ///
    /// # Errors
    ///
    /// Returns [`MoneyError::InvalidAmount`] for malformed text or a leading currency code,
    /// [`MoneyError::Inexact`] when `round` is [`Round::Unnecessary`] and rounding
    /// would discard a nonzero digit, and [`MoneyError::Overflow`] when the result
    /// does not fit.
    ///
    /// ```
    /// use karats::{AnyMoney, Currency, Fixed, Round};
    /// const S: u8 = 4;
    /// let usd = Currency::new("USD", 2).unwrap();
    /// let m =
    ///     AnyMoney::<Fixed<i64, S>>::parse_amount(usd, "19.9900", Round::Unnecessary).unwrap();
    /// assert_eq!(m.raw(), 199_900);
    /// ```
    pub fn parse_amount(
        currency: crate::currency::Currency<'a>,
        amount: &str,
        round: Round,
    ) -> Result<Self, MoneyError> {
        let amount = format::amount_text_without_code(amount, currency.code())?;
        currency
            .parse_fixed_i64::<SCALE>(amount, round)
            .map(|raw| Self::from_raw(currency, raw))
    }

    /// Amount-only text at fixed scale `SCALE` (see [`AmountDisplay`]).
    pub fn display_amount(&self) -> AmountDisplay<&Self> {
        AmountDisplay(self)
    }

    fn same(&self, other: &AnyMoney<'_, Fixed<i64, SCALE>>) -> Result<(), MoneyError> {
        if self.currency == other.currency {
            Ok(())
        } else {
            Err(MoneyError::CurrencyMismatch)
        }
    }
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] when the negation does not fit.
    pub fn checked_neg(&self) -> Result<Self, MoneyError> {
        self.raw
            .checked_neg()
            .map(|raw| Self {
                currency: self.currency,
                raw,
            })
            .ok_or(MoneyError::Overflow)
    }
    /// # Errors
    ///
    /// Returns [`MoneyError::CurrencyMismatch`] when the currencies differ and
    /// [`MoneyError::Overflow`] when the result does not fit.
    pub fn checked_add(&self, rhs: &AnyMoney<'_, Fixed<i64, SCALE>>) -> Result<Self, MoneyError> {
        self.same(rhs)?;
        self.raw
            .checked_add(rhs.raw)
            .map(|raw| Self {
                currency: self.currency,
                raw,
            })
            .ok_or(MoneyError::Overflow)
    }
    /// # Errors
    ///
    /// Returns [`MoneyError::CurrencyMismatch`] when the currencies differ and
    /// [`MoneyError::Overflow`] when the result does not fit.
    pub fn checked_sub(&self, rhs: &AnyMoney<'_, Fixed<i64, SCALE>>) -> Result<Self, MoneyError> {
        self.same(rhs)?;
        self.raw
            .checked_sub(rhs.raw)
            .map(|raw| Self {
                currency: self.currency,
                raw,
            })
            .ok_or(MoneyError::Overflow)
    }
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] or [`MoneyError::Inexact`] when the product
    /// does not fit or is not exact for the given [`Round`].
    pub fn checked_mul<S: ScalarFor<Fixed<i64, SCALE>>>(
        &self,
        scalar: S,
        round: Round,
    ) -> Result<Self, MoneyError> {
        S::mul(self.raw, scalar, round).map(|raw| Self {
            currency: self.currency,
            raw,
        })
    }
    /// # Errors
    ///
    /// Returns [`MoneyError::DivisionByZero`] when the divisor is zero,
    /// [`MoneyError::Inexact`] when the quotient is not exact for the given [`Round`],
    /// and [`MoneyError::Overflow`] when the result does not fit.
    pub fn checked_div<S: ScalarFor<Fixed<i64, SCALE>>>(
        &self,
        scalar: S,
        round: Round,
    ) -> Result<Self, MoneyError> {
        S::div(self.raw, scalar, round).map(|raw| Self {
            currency: self.currency,
            raw,
        })
    }
    /// # Errors
    ///
    /// Returns [`MoneyError::CurrencyMismatch`] when the currencies differ and
    /// [`MoneyError::DivisionByZero`] when the divisor is zero.
    pub fn checked_rem(&self, rhs: &AnyMoney<'_, Fixed<i64, SCALE>>) -> Result<Self, MoneyError> {
        self.same(rhs)?;
        minor::rem_i64(self.raw, rhs.raw).map(|raw| Self {
            currency: self.currency,
            raw,
        })
    }

    /// True when the fixed count is zero.
    pub fn is_zero(&self) -> bool {
        self.raw == 0
    }
    /// True when the fixed count is positive.
    pub fn is_positive(&self) -> bool {
        self.raw > 0
    }
    /// True when the fixed count is negative.
    pub fn is_negative(&self) -> bool {
        self.raw < 0
    }
    /// Returns `-1`, `0`, or `1` according to the sign of the fixed count.
    pub fn signum(&self) -> i8 {
        self.raw.signum() as i8
    }
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] when the operation does not fit.
    pub fn checked_abs(&self) -> Result<Self, MoneyError> {
        self.raw
            .checked_abs()
            .map(|raw| Self {
                currency: self.currency,
                raw,
            })
            .ok_or(MoneyError::Overflow)
    }
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] or [`MoneyError::Inexact`] when the conversion
    /// does not fit or is inexact for the given [`Round`].
    pub fn rescale<const TO: u8>(&self, round: Round) -> Result<AnyMoney<'a, Fixed<i64, TO>>, MoneyError> {
        let raw = crate::cast::rescale_i64(self.raw, u32::from(SCALE), u32::from(TO), round)?;
        Ok(AnyMoney::from_raw(self.currency, raw))
    }

    /// # Errors
    ///
    /// Returns [`MoneyError::SplitByZero`] when `N` is zero.
    pub fn split_array<const N: usize>(&self) -> Result<[Self; N], MoneyError> {
        let mut raw = [0; N];
        split::split_i64(self.raw, &mut raw)?;
        let currency = self.currency;
        Ok(raw.map(|raw| Self { currency, raw }))
    }
    /// # Errors
    ///
    /// Returns [`MoneyError::SplitByZero`] when `out` is empty.
    pub fn split_into(&self, out: &mut [Self]) -> Result<(), MoneyError> {
        let currency = self.currency;
        let ptr = out.as_mut_ptr();
        split::split_i64_each(self.raw, out.len(), |index, raw| {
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
    pub fn allocate_into(&self, weights: &[u32], out: &mut [Self]) -> Result<(), MoneyError> {
        let currency = self.currency;
        let ptr = out.as_mut_ptr();
        split::allocate_i64_each(self.raw, weights, out.len(), |index, raw| {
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
    pub fn split_vec(&self, n: usize) -> Result<alloc::vec::Vec<Self>, MoneyError> {
        let mut raw = alloc::vec![0; n];
        split::split_i64(self.raw, &mut raw)?;
        let currency = self.currency;
        Ok(raw.into_iter().map(|raw| Self { currency, raw }).collect())
    }

    #[cfg(feature = "alloc")]
    #[must_use]
    #[cfg_attr(docsrs, doc(cfg(feature = "alloc")))]
    /// # Errors
    ///
    /// Returns [`MoneyError::EmptyAllocation`] when `weights` is empty,
    /// [`MoneyError::ZeroWeightSum`] when weights sum to zero, and
    /// [`MoneyError::Overflow`] when allocation does not fit.
    pub fn allocate_vec(
        &self,
        weights: &[u32],
    ) -> Result<alloc::vec::Vec<Self>, MoneyError> {
        let mut raw = alloc::vec![0; weights.len()];
        split::allocate_i64(self.raw, weights, &mut raw)?;
        let currency = self.currency;
        Ok(raw.into_iter().map(|raw| Self { currency, raw }).collect())
    }

    /// Every item must match `currency`. An empty iterator is zero in that currency.
    ///
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] or [`MoneyError::CurrencyMismatch`] when the
    /// sum does not fit or a currency differs.
    pub fn try_sum<'b>(
        currency: crate::currency::Currency<'a>,
        iter: impl IntoIterator<Item = AnyMoney<'b, Fixed<i64, SCALE>>>,
    ) -> Result<Self, MoneyError> {
        let mut acc = 0i64;
        for item in iter {
            if item.currency != currency {
                return Err(MoneyError::CurrencyMismatch);
            }
            acc = acc.checked_add(item.raw).ok_or(MoneyError::Overflow)?;
        }
        Ok(Self { currency, raw: acc })
    }
}

impl<const SCALE: u8> fmt::Display for AnyMoney<'_, Fixed<i64, SCALE>> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} ", self.currency.code())?;
        fmt::Display::fmt(&self.display_amount(), f)
    }
}

impl<const SCALE: u8> fmt::Display for AmountDisplay<&AnyMoney<'_, Fixed<i64, SCALE>>> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        display_amount_scaled(i128::from(self.0.raw), u32::from(SCALE), f)
    }
}

impl<'a, const SCALE: u8> Neg for AnyMoney<'a, Fixed<i64, SCALE>> {
    type Output = Self;
    /// # Panics
    ///
    /// Panics on overflow (same as `checked_neg`).
    fn neg(self) -> Self {
        Self::checked_neg(&self).expect("money negation overflowed")
    }
}

impl<'a, const SCALE: u8> Mul<i64> for AnyMoney<'a, Fixed<i64, SCALE>> {
    type Output = Self;
    /// # Panics
    ///
    /// Panics when the product is not exact or does not fit.
    fn mul(self, rhs: i64) -> Self {
        crate::error::expect_mul_exact(self.checked_mul(rhs, Round::Unnecessary))
    }
}

impl<'a, const SCALE: u8> Mul<AnyMoney<'a, Fixed<i64, SCALE>>> for i64 {
    type Output = AnyMoney<'a, Fixed<i64, SCALE>>;
    /// # Panics
    ///
    /// Panics when the product is not exact or does not fit.
    fn mul(self, rhs: AnyMoney<'a, Fixed<i64, SCALE>>) -> AnyMoney<'a, Fixed<i64, SCALE>> {
        crate::error::expect_mul_exact(rhs.checked_mul(self, Round::Unnecessary))
    }
}

impl<'a, const SCALE: u8> MulAssign<i64> for AnyMoney<'a, Fixed<i64, SCALE>> {
    /// # Panics
    ///
    /// Panics when the product is not exact or does not fit (same as [`Mul`]).
    fn mul_assign(&mut self, rhs: i64) {
        *self = *self * rhs;
    }
}

impl<C: CurrencyKind, const SCALE: u8> Add for Money<C, Fixed<i64, SCALE>> {
    type Output = Self;
    /// # Panics
    ///
    /// Panics on overflow (same as `checked_add`).
    fn add(self, rhs: Self) -> Self {
        self.checked_add(rhs).expect("money addition overflowed")
    }
}

impl<C: CurrencyKind, const SCALE: u8> Sub for Money<C, Fixed<i64, SCALE>> {
    type Output = Self;
    /// # Panics
    ///
    /// Panics on overflow (same as `checked_sub`).
    fn sub(self, rhs: Self) -> Self {
        self.checked_sub(rhs).expect("money subtraction overflowed")
    }
}

impl<C: CurrencyKind, const SCALE: u8> Neg for Money<C, Fixed<i64, SCALE>> {
    type Output = Self;
    /// # Panics
    ///
    /// Panics on overflow (same as `checked_neg`).
    fn neg(self) -> Self {
        self.checked_neg().expect("money negation overflowed")
    }
}

impl<C: CurrencyKind, const SCALE: u8> Mul<i64> for Money<C, Fixed<i64, SCALE>> {
    type Output = Self;
    /// # Panics
    ///
    /// Panics when the product is not exact or does not fit.
    fn mul(self, rhs: i64) -> Self {
        crate::error::expect_mul_exact(self.checked_mul(rhs, Round::Unnecessary))
    }
}

impl<C: CurrencyKind, const SCALE: u8> Mul<Money<C, Fixed<i64, SCALE>>> for i64 {
    type Output = Money<C, Fixed<i64, SCALE>>;
    /// # Panics
    ///
    /// Panics when the product is not exact or does not fit.
    fn mul(self, rhs: Money<C, Fixed<i64, SCALE>>) -> Money<C, Fixed<i64, SCALE>> {
        crate::error::expect_mul_exact(rhs.checked_mul(self, Round::Unnecessary))
    }
}

impl<C: CurrencyKind, const SCALE: u8> AddAssign for Money<C, Fixed<i64, SCALE>> {
    fn add_assign(&mut self, rhs: Self) {
        *self = *self + rhs;
    }
}

impl<C: CurrencyKind, const SCALE: u8> SubAssign for Money<C, Fixed<i64, SCALE>> {
    fn sub_assign(&mut self, rhs: Self) {
        *self = *self - rhs;
    }
}

impl<C: CurrencyKind, const SCALE: u8> MulAssign<i64> for Money<C, Fixed<i64, SCALE>> {
    /// # Panics
    ///
    /// Panics when the product is not exact or does not fit (same as [`Mul`]).
    fn mul_assign(&mut self, rhs: i64) {
        *self = *self * rhs;
    }
}

impl<C: StaticCurrency, const SCALE: u8> Sum for Money<C, Fixed<i64, SCALE>> {
    /// # Panics
    ///
    /// Panics when any addition in the fold overflows (same as the `+` operator).
    fn sum<I: Iterator<Item = Self>>(iter: I) -> Self {
        iter.fold(Self::new_raw(0), |acc, item| acc + item)
    }
}

impl<C: StaticCurrency, const SRC: u8> Money<C, Fixed<i64, SRC>> {
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] or [`MoneyError::Inexact`] when the conversion does not fit or is inexact for the given [`Round`].
    pub fn to_minor_i64(self, round: Round) -> Result<Money<C, Minor<i64>>, MoneyError> {
        let wide =
            crate::cast::rescale_i64(self.raw, u32::from(SRC), u32::from(C::INFO.scale()), round)?;
        Ok(Money::new_raw(wide))
    }

    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] or [`MoneyError::Inexact`] when the conversion does not fit or is inexact for the given [`Round`].
    pub fn to_minor_i128(self, round: Round) -> Result<Money<C, Minor<i128>>, MoneyError> {
        let raw = crate::cast::rescale_i64_to_i128(
            self.raw,
            u32::from(SRC),
            u32::from(C::INFO.scale()),
            round,
        )?;
        Ok(Money::new_raw(raw))
    }

    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] or [`MoneyError::Inexact`] when the conversion
    /// does not fit or is inexact for the given [`Round`].
    pub fn to_fixed_i128<const SCALE: u8>(
        self,
        round: Round,
    ) -> Result<Money<C, Fixed<i128, SCALE>>, MoneyError> {
        let raw =
            crate::cast::rescale_i64_to_i128(self.raw, u32::from(SRC), u32::from(SCALE), round)?;
        Ok(Money::new_raw(raw))
    }

    #[cfg(feature = "decimal")]
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] when the value does not fit,
    /// [`MoneyError::Inexact`] under [`Round::Unnecessary`] when rounding would
    /// drop a nonzero digit.
    pub fn to_dec(self, round: Round) -> Result<Money<C, crate::store::Dec>, MoneyError> {
        let raw = crate::scalar::decimal_from_i128(i128::from(self.raw), u32::from(SRC), round)?;
        Ok(Money::new_raw(raw))
    }
}

impl<'a, const SRC: u8> AnyMoney<'a, Fixed<i64, SRC>> {
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] or [`MoneyError::Inexact`] when the conversion does not fit or is inexact for the given [`Round`].
    pub fn to_minor_i64(self, round: Round) -> Result<AnyMoney<'a, Minor<i64>>, MoneyError> {
        let wide = crate::cast::rescale_i64(
            self.raw,
            u32::from(SRC),
            u32::from(self.currency.scale()),
            round,
        )?;
        Ok(AnyMoney::from_raw(self.currency, wide))
    }

    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] or [`MoneyError::Inexact`] when the conversion does not fit or is inexact for the given [`Round`].
    pub fn to_minor_i128(self, round: Round) -> Result<AnyMoney<'a, Minor<i128>>, MoneyError> {
        let raw = crate::cast::rescale_i64_to_i128(
            self.raw,
            u32::from(SRC),
            u32::from(self.currency.scale()),
            round,
        )?;
        Ok(AnyMoney::from_raw(self.currency, raw))
    }

    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] or [`MoneyError::Inexact`] when the conversion
    /// does not fit or is inexact for the given [`Round`].
    pub fn to_fixed_i128<const SCALE: u8>(
        self,
        round: Round,
    ) -> Result<AnyMoney<'a, Fixed<i128, SCALE>>, MoneyError> {
        let raw =
            crate::cast::rescale_i64_to_i128(self.raw, u32::from(SRC), u32::from(SCALE), round)?;
        Ok(AnyMoney::from_raw(self.currency, raw))
    }

    #[cfg(feature = "decimal")]
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] when the value does not fit,
    /// [`MoneyError::Inexact`] under [`Round::Unnecessary`] when rounding would
    /// drop a nonzero digit.
    pub fn to_dec(self, round: Round) -> Result<AnyMoney<'a, crate::store::Dec>, MoneyError> {
        let raw = crate::scalar::decimal_from_i128(i128::from(self.raw), u32::from(SRC), round)?;
        Ok(AnyMoney::from_raw(self.currency, raw))
    }
}

impl<C: CurrencyKind, const SCALE: u8> Money<C, Fixed<i128, SCALE>> {
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] when the operation does not fit.
    pub const fn checked_add(self, rhs: Self) -> Result<Self, MoneyError> {
        match self.raw.checked_add(rhs.raw) {
            Some(raw) => Ok(Self::new_raw(raw)),
            None => Err(MoneyError::Overflow),
        }
    }
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] when the operation does not fit.
    pub const fn checked_sub(self, rhs: Self) -> Result<Self, MoneyError> {
        match self.raw.checked_sub(rhs.raw) {
            Some(raw) => Ok(Self::new_raw(raw)),
            None => Err(MoneyError::Overflow),
        }
    }
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] when the operation does not fit.
    pub const fn checked_neg(self) -> Result<Self, MoneyError> {
        match self.raw.checked_neg() {
            Some(raw) => Ok(Self::new_raw(raw)),
            None => Err(MoneyError::Overflow),
        }
    }
    /// # Errors
    ///
    /// Returns [`MoneyError::DivisionByZero`] when the divisor is zero.
    pub fn checked_rem(self, rhs: Self) -> Result<Self, MoneyError> {
        minor::rem_i128(self.raw, rhs.raw).map(Self::new_raw)
    }
    pub fn is_zero(self) -> bool {
        self.raw == 0
    }
    pub fn is_positive(self) -> bool {
        self.raw > 0
    }
    pub fn is_negative(self) -> bool {
        self.raw < 0
    }
    /// Returns `-1`, `0`, or `1` according to the sign of the fixed count.
    pub fn signum(self) -> i8 {
        self.raw.signum() as i8
    }
    #[must_use]
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] when the operation does not fit.
    pub fn checked_abs(self) -> Result<Self, MoneyError> {
        self.raw
            .checked_abs()
            .map(Self::new_raw)
            .ok_or(MoneyError::Overflow)
    }
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] or [`MoneyError::Inexact`] when the product does not fit or is not exact for the given [`Round`].
    pub fn checked_mul<S>(self, scalar: S, round: Round) -> Result<Self, MoneyError>
    where
        S: ScalarFor<Fixed<i128, SCALE>>,
    {
        S::mul(self.raw, scalar, round).map(Self::new_raw)
    }
    /// # Errors
    ///
    /// Returns [`MoneyError::DivisionByZero`] when the divisor is zero, [`MoneyError::Inexact`] when the quotient is not exact for the given [`Round`], and [`MoneyError::Overflow`] when the result does not fit.
    pub fn checked_div<S>(self, scalar: S, round: Round) -> Result<Self, MoneyError>
    where
        S: ScalarFor<Fixed<i128, SCALE>>,
    {
        S::div(self.raw, scalar, round).map(Self::new_raw)
    }
    /// # Errors
    ///
    /// Returns [`MoneyError::SplitByZero`] when `N` is zero.
    pub fn split_array<const N: usize>(self) -> Result<[Self; N], MoneyError> {
        let mut raw = [0; N];
        split::split_i128(self.raw, &mut raw)?;
        Ok(raw.map(Self::new_raw))
    }
    /// # Errors
    ///
    /// Returns [`MoneyError::SplitByZero`] when `out` is empty.
    pub fn split_into(self, out: &mut [Self]) -> Result<(), MoneyError> {
        split::split_i128(self.raw, raw_slice_mut(out))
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
        split::allocate_i128(self.raw, weights, raw_slice_mut(out))
    }
    #[cfg(feature = "alloc")]
    #[must_use]
    /// # Errors
    ///
    /// Returns [`MoneyError::SplitByZero`] when `n` is zero.
    pub fn split_vec(self, n: usize) -> Result<alloc::vec::Vec<Self>, MoneyError> {
        let mut raw = alloc::vec![0; n];
        split::split_i128(self.raw, &mut raw)?;
        Ok(raw.into_iter().map(Self::new_raw).collect())
    }
    #[cfg(feature = "alloc")]
    #[must_use]
    /// # Errors
    ///
    /// Returns [`MoneyError::EmptyAllocation`] when `weights` is empty,
    /// [`MoneyError::ZeroWeightSum`] when weights sum to zero, and
    /// [`MoneyError::Overflow`] when allocation does not fit.
    pub fn allocate_vec(self, weights: &[u32]) -> Result<alloc::vec::Vec<Self>, MoneyError> {
        let mut raw = alloc::vec![0; weights.len()];
        split::allocate_i128(self.raw, weights, &mut raw)?;
        Ok(raw.into_iter().map(Self::new_raw).collect())
    }
}

impl<C: StaticCurrency, const SCALE: u8> fmt::Display for Money<C, Fixed<i128, SCALE>> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} ", C::INFO.code())?;
        fmt::Display::fmt(&self.display_amount(), f)
    }
}

impl<C: StaticCurrency, const SCALE: u8> fmt::Display
    for AmountDisplay<&Money<C, Fixed<i128, SCALE>>>
{
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        display_amount_scaled(self.0.raw, u32::from(SCALE), f)
    }
}

impl<'a, const SCALE: u8> AnyMoney<'a, Fixed<i128, SCALE>> {
    /// Zero in `currency`.
    pub const fn zero(currency: crate::currency::Currency<'a>) -> Self {
        Self::from_raw(currency, 0)
    }

    /// # Panics
    ///
    /// Panics when the minor count does not fit at this fixed scale or is not exact.
    pub fn from_minor(currency: crate::currency::Currency<'a>, minor: i64) -> Self {
        let raw = expect_money(crate::cast::rescale_i64_to_i128(
            minor,
            u32::from(currency.scale()),
            u32::from(SCALE),
            Round::Unnecessary,
        ));
        Self::from_raw(currency, raw)
    }

    /// # Panics
    ///
    /// Panics when `major * 10^SCALE` does not fit.
    pub fn from_major(currency: crate::currency::Currency<'a>, major: i64) -> Self {
        let Some(factor) = crate::pow10::pow10_i128(u32::from(SCALE)) else {
            if major == 0 {
                return Self::from_raw(currency, 0);
            }
            panic!("money value overflowed");
        };
        let Some(raw) = (major as i128).checked_mul(factor) else {
            panic!("money value overflowed");
        };
        Self::from_raw(currency, raw)
    }

    /// # Errors
    ///
    /// Returns [`MoneyError::InvalidAmount`] for malformed text,
    /// [`MoneyError::Inexact`] when `round` is [`Round::Unnecessary`] and rounding
    /// would discard a nonzero digit, and [`MoneyError::Overflow`] when the result
    /// does not fit.
    pub fn parse(
        currency: crate::currency::Currency<'a>,
        amount: &str,
        round: Round,
    ) -> Result<Self, MoneyError> {
        currency
            .parse_fixed_i128::<SCALE>(amount, round)
            .map(|raw| Self::from_raw(currency, raw))
    }

    /// Parse amount-only text at fixed scale `SCALE` (inverse of [`display_amount`](Self::display_amount)).
    ///
    /// # Errors
    ///
    /// Returns [`MoneyError::InvalidAmount`] for malformed text or a leading currency code,
    /// [`MoneyError::Inexact`] when `round` is [`Round::Unnecessary`] and rounding
    /// would discard a nonzero digit, and [`MoneyError::Overflow`] when the result
    /// does not fit.
    ///
    /// ```
    /// use karats::{AnyMoney, Currency, Fixed, Round};
    /// const S: u8 = 4;
    /// let usd = Currency::new("USD", 2).unwrap();
    /// let m =
    ///     AnyMoney::<Fixed<i128, S>>::parse_amount(usd, "19.9900", Round::Unnecessary).unwrap();
    /// assert_eq!(m.raw(), 199_900_i128);
    /// ```
    pub fn parse_amount(
        currency: crate::currency::Currency<'a>,
        amount: &str,
        round: Round,
    ) -> Result<Self, MoneyError> {
        let amount = format::amount_text_without_code(amount, currency.code())?;
        currency
            .parse_fixed_i128::<SCALE>(amount, round)
            .map(|raw| Self::from_raw(currency, raw))
    }

    /// Amount-only text at fixed scale `SCALE` (see [`AmountDisplay`]).
    pub fn display_amount(&self) -> AmountDisplay<&Self> {
        AmountDisplay(self)
    }

    fn same(&self, other: &AnyMoney<'_, Fixed<i128, SCALE>>) -> Result<(), MoneyError> {
        if self.currency == other.currency {
            Ok(())
        } else {
            Err(MoneyError::CurrencyMismatch)
        }
    }
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] when the negation does not fit.
    pub fn checked_neg(&self) -> Result<Self, MoneyError> {
        self.raw
            .checked_neg()
            .map(|raw| Self {
                currency: self.currency,
                raw,
            })
            .ok_or(MoneyError::Overflow)
    }
    /// # Errors
    ///
    /// Returns [`MoneyError::CurrencyMismatch`] when the currencies differ and
    /// [`MoneyError::Overflow`] when the result does not fit.
    pub fn checked_add(&self, rhs: &AnyMoney<'_, Fixed<i128, SCALE>>) -> Result<Self, MoneyError> {
        self.same(rhs)?;
        self.raw
            .checked_add(rhs.raw)
            .map(|raw| Self {
                currency: self.currency,
                raw,
            })
            .ok_or(MoneyError::Overflow)
    }
    /// # Errors
    ///
    /// Returns [`MoneyError::CurrencyMismatch`] when the currencies differ and
    /// [`MoneyError::Overflow`] when the result does not fit.
    pub fn checked_sub(&self, rhs: &AnyMoney<'_, Fixed<i128, SCALE>>) -> Result<Self, MoneyError> {
        self.same(rhs)?;
        self.raw
            .checked_sub(rhs.raw)
            .map(|raw| Self {
                currency: self.currency,
                raw,
            })
            .ok_or(MoneyError::Overflow)
    }
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] or [`MoneyError::Inexact`] when the product
    /// does not fit or is not exact for the given [`Round`].
    pub fn checked_mul<S: ScalarFor<Fixed<i128, SCALE>>>(
        &self,
        scalar: S,
        round: Round,
    ) -> Result<Self, MoneyError> {
        S::mul(self.raw, scalar, round).map(|raw| Self {
            currency: self.currency,
            raw,
        })
    }
    /// # Errors
    ///
    /// Returns [`MoneyError::DivisionByZero`] when the divisor is zero,
    /// [`MoneyError::Inexact`] when the quotient is not exact for the given [`Round`],
    /// and [`MoneyError::Overflow`] when the result does not fit.
    pub fn checked_div<S: ScalarFor<Fixed<i128, SCALE>>>(
        &self,
        scalar: S,
        round: Round,
    ) -> Result<Self, MoneyError> {
        S::div(self.raw, scalar, round).map(|raw| Self {
            currency: self.currency,
            raw,
        })
    }
    /// # Errors
    ///
    /// Returns [`MoneyError::CurrencyMismatch`] when the currencies differ and
    /// [`MoneyError::DivisionByZero`] when the divisor is zero.
    pub fn checked_rem(&self, rhs: &AnyMoney<'_, Fixed<i128, SCALE>>) -> Result<Self, MoneyError> {
        self.same(rhs)?;
        minor::rem_i128(self.raw, rhs.raw).map(|raw| Self {
            currency: self.currency,
            raw,
        })
    }

    /// True when the fixed count is zero.
    pub fn is_zero(&self) -> bool {
        self.raw == 0
    }
    /// True when the fixed count is positive.
    pub fn is_positive(&self) -> bool {
        self.raw > 0
    }
    /// True when the fixed count is negative.
    pub fn is_negative(&self) -> bool {
        self.raw < 0
    }
    /// Returns `-1`, `0`, or `1` according to the sign of the fixed count.
    pub fn signum(&self) -> i8 {
        self.raw.signum() as i8
    }
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] when the operation does not fit.
    pub fn checked_abs(&self) -> Result<Self, MoneyError> {
        self.raw
            .checked_abs()
            .map(|raw| Self {
                currency: self.currency,
                raw,
            })
            .ok_or(MoneyError::Overflow)
    }
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] or [`MoneyError::Inexact`] when the conversion
    /// does not fit or is inexact for the given [`Round`].
    pub fn rescale<const TO: u8>(
        &self,
        round: Round,
    ) -> Result<AnyMoney<'a, Fixed<i128, TO>>, MoneyError> {
        let raw = crate::cast::rescale_i128(self.raw, u32::from(SCALE), u32::from(TO), round)?;
        Ok(AnyMoney::from_raw(self.currency, raw))
    }

    /// # Errors
    ///
    /// Returns [`MoneyError::SplitByZero`] when `N` is zero.
    pub fn split_array<const N: usize>(&self) -> Result<[Self; N], MoneyError> {
        let mut raw = [0; N];
        split::split_i128(self.raw, &mut raw)?;
        let currency = self.currency;
        Ok(raw.map(|raw| Self { currency, raw }))
    }
    /// # Errors
    ///
    /// Returns [`MoneyError::SplitByZero`] when `out` is empty.
    pub fn split_into(&self, out: &mut [Self]) -> Result<(), MoneyError> {
        let currency = self.currency;
        let ptr = out.as_mut_ptr();
        split::split_i128_each(self.raw, out.len(), |index, raw| {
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
    pub fn allocate_into(&self, weights: &[u32], out: &mut [Self]) -> Result<(), MoneyError> {
        let currency = self.currency;
        let ptr = out.as_mut_ptr();
        split::allocate_i128_each(self.raw, weights, out.len(), |index, raw| {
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
    pub fn split_vec(&self, n: usize) -> Result<alloc::vec::Vec<Self>, MoneyError> {
        let mut raw = alloc::vec![0; n];
        split::split_i128(self.raw, &mut raw)?;
        let currency = self.currency;
        Ok(raw.into_iter().map(|raw| Self { currency, raw }).collect())
    }

    #[cfg(feature = "alloc")]
    #[must_use]
    #[cfg_attr(docsrs, doc(cfg(feature = "alloc")))]
    /// # Errors
    ///
    /// Returns [`MoneyError::EmptyAllocation`] when `weights` is empty,
    /// [`MoneyError::ZeroWeightSum`] when weights sum to zero, and
    /// [`MoneyError::Overflow`] when allocation does not fit.
    pub fn allocate_vec(
        &self,
        weights: &[u32],
    ) -> Result<alloc::vec::Vec<Self>, MoneyError> {
        let mut raw = alloc::vec![0; weights.len()];
        split::allocate_i128(self.raw, weights, &mut raw)?;
        let currency = self.currency;
        Ok(raw.into_iter().map(|raw| Self { currency, raw }).collect())
    }

    /// Every item must match `currency`. An empty iterator is zero in that currency.
    ///
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] or [`MoneyError::CurrencyMismatch`] when the
    /// sum does not fit or a currency differs.
    pub fn try_sum<'b>(
        currency: crate::currency::Currency<'a>,
        iter: impl IntoIterator<Item = AnyMoney<'b, Fixed<i128, SCALE>>>,
    ) -> Result<Self, MoneyError> {
        let mut acc = 0i128;
        for item in iter {
            if item.currency != currency {
                return Err(MoneyError::CurrencyMismatch);
            }
            acc = acc.checked_add(item.raw).ok_or(MoneyError::Overflow)?;
        }
        Ok(Self { currency, raw: acc })
    }
}

impl<const SCALE: u8> fmt::Display for AnyMoney<'_, Fixed<i128, SCALE>> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} ", self.currency.code())?;
        fmt::Display::fmt(&self.display_amount(), f)
    }
}

impl<const SCALE: u8> fmt::Display for AmountDisplay<&AnyMoney<'_, Fixed<i128, SCALE>>> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        display_amount_scaled(self.0.raw, u32::from(SCALE), f)
    }
}

impl<'a, const SCALE: u8> Neg for AnyMoney<'a, Fixed<i128, SCALE>> {
    type Output = Self;
    /// # Panics
    ///
    /// Panics on overflow (same as `checked_neg`).
    fn neg(self) -> Self {
        Self::checked_neg(&self).expect("money negation overflowed")
    }
}

impl<'a, const SCALE: u8> Mul<i64> for AnyMoney<'a, Fixed<i128, SCALE>> {
    type Output = Self;
    /// # Panics
    ///
    /// Panics when the product is not exact or does not fit.
    fn mul(self, rhs: i64) -> Self {
        crate::error::expect_mul_exact(self.checked_mul(rhs, Round::Unnecessary))
    }
}

impl<'a, const SCALE: u8> Mul<AnyMoney<'a, Fixed<i128, SCALE>>> for i64 {
    type Output = AnyMoney<'a, Fixed<i128, SCALE>>;
    /// # Panics
    ///
    /// Panics when the product is not exact or does not fit.
    fn mul(self, rhs: AnyMoney<'a, Fixed<i128, SCALE>>) -> AnyMoney<'a, Fixed<i128, SCALE>> {
        crate::error::expect_mul_exact(rhs.checked_mul(self, Round::Unnecessary))
    }
}

impl<'a, const SCALE: u8> MulAssign<i64> for AnyMoney<'a, Fixed<i128, SCALE>> {
    /// # Panics
    ///
    /// Panics when the product is not exact or does not fit (same as [`Mul`]).
    fn mul_assign(&mut self, rhs: i64) {
        *self = *self * rhs;
    }
}

impl<C: CurrencyKind, const SCALE: u8> Add for Money<C, Fixed<i128, SCALE>> {
    type Output = Self;
    /// # Panics
    ///
    /// Panics on overflow (same as `checked_add`).
    fn add(self, rhs: Self) -> Self {
        self.checked_add(rhs).expect("money addition overflowed")
    }
}

impl<C: CurrencyKind, const SCALE: u8> Sub for Money<C, Fixed<i128, SCALE>> {
    type Output = Self;
    /// # Panics
    ///
    /// Panics on overflow (same as `checked_sub`).
    fn sub(self, rhs: Self) -> Self {
        self.checked_sub(rhs).expect("money subtraction overflowed")
    }
}

impl<C: CurrencyKind, const SCALE: u8> Neg for Money<C, Fixed<i128, SCALE>> {
    type Output = Self;
    /// # Panics
    ///
    /// Panics on overflow (same as `checked_neg`).
    fn neg(self) -> Self {
        self.checked_neg().expect("money negation overflowed")
    }
}

impl<C: CurrencyKind, const SCALE: u8> Mul<i64> for Money<C, Fixed<i128, SCALE>> {
    type Output = Self;
    /// # Panics
    ///
    /// Panics when the product is not exact or does not fit.
    fn mul(self, rhs: i64) -> Self {
        crate::error::expect_mul_exact(self.checked_mul(rhs, Round::Unnecessary))
    }
}

impl<C: CurrencyKind, const SCALE: u8> Mul<Money<C, Fixed<i128, SCALE>>> for i64 {
    type Output = Money<C, Fixed<i128, SCALE>>;
    /// # Panics
    ///
    /// Panics when the product is not exact or does not fit.
    fn mul(self, rhs: Money<C, Fixed<i128, SCALE>>) -> Money<C, Fixed<i128, SCALE>> {
        crate::error::expect_mul_exact(rhs.checked_mul(self, Round::Unnecessary))
    }
}

impl<C: CurrencyKind, const SCALE: u8> AddAssign for Money<C, Fixed<i128, SCALE>> {
    fn add_assign(&mut self, rhs: Self) {
        *self = *self + rhs;
    }
}

impl<C: CurrencyKind, const SCALE: u8> SubAssign for Money<C, Fixed<i128, SCALE>> {
    fn sub_assign(&mut self, rhs: Self) {
        *self = *self - rhs;
    }
}

impl<C: CurrencyKind, const SCALE: u8> MulAssign<i64> for Money<C, Fixed<i128, SCALE>> {
    /// # Panics
    ///
    /// Panics when the product is not exact or does not fit (same as [`Mul`]).
    fn mul_assign(&mut self, rhs: i64) {
        *self = *self * rhs;
    }
}

impl<C: StaticCurrency, const SCALE: u8> Sum for Money<C, Fixed<i128, SCALE>> {
    /// # Panics
    ///
    /// Panics when any addition in the fold overflows (same as the `+` operator).
    fn sum<I: Iterator<Item = Self>>(iter: I) -> Self {
        iter.fold(Self::new_raw(0), |acc, item| acc + item)
    }
}

impl<C: StaticCurrency, const SRC: u8> Money<C, Fixed<i128, SRC>> {
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] or [`MoneyError::Inexact`] when the conversion does not fit or is inexact for the given [`Round`].
    pub fn to_minor_i64(self, round: Round) -> Result<Money<C, Minor<i64>>, MoneyError> {
        let wide = i64::try_from(crate::cast::rescale_i128(
            self.raw,
            u32::from(SRC),
            u32::from(C::INFO.scale()),
            round,
        )?)
        .map_err(|_| MoneyError::Overflow)?;
        Ok(Money::new_raw(wide))
    }

    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] or [`MoneyError::Inexact`] when the conversion does not fit or is inexact for the given [`Round`].
    pub fn to_minor_i128(self, round: Round) -> Result<Money<C, Minor<i128>>, MoneyError> {
        let raw =
            crate::cast::rescale_i128(self.raw, u32::from(SRC), u32::from(C::INFO.scale()), round)?;
        Ok(Money::new_raw(raw))
    }

    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] or [`MoneyError::Inexact`] when the conversion
    /// does not fit or is inexact for the given [`Round`].
    pub fn to_fixed_i64<const SCALE: u8>(
        self,
        round: Round,
    ) -> Result<Money<C, Fixed<i64, SCALE>>, MoneyError> {
        let wide = i64::try_from(crate::cast::rescale_i128(
            self.raw,
            u32::from(SRC),
            u32::from(SCALE),
            round,
        )?)
        .map_err(|_| MoneyError::Overflow)?;
        Ok(Money::new_raw(wide))
    }

    #[cfg(feature = "decimal")]
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] when the value does not fit,
    /// [`MoneyError::Inexact`] under [`Round::Unnecessary`] when rounding would
    /// drop a nonzero digit.
    pub fn to_dec(self, round: Round) -> Result<Money<C, crate::store::Dec>, MoneyError> {
        let raw = crate::scalar::decimal_from_i128(self.raw, u32::from(SRC), round)?;
        Ok(Money::new_raw(raw))
    }
}

impl<'a, const SRC: u8> AnyMoney<'a, Fixed<i128, SRC>> {
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] or [`MoneyError::Inexact`] when the conversion does not fit or is inexact for the given [`Round`].
    pub fn to_minor_i64(self, round: Round) -> Result<AnyMoney<'a, Minor<i64>>, MoneyError> {
        let wide = i64::try_from(crate::cast::rescale_i128(
            self.raw,
            u32::from(SRC),
            u32::from(self.currency.scale()),
            round,
        )?)
        .map_err(|_| MoneyError::Overflow)?;
        Ok(AnyMoney::from_raw(self.currency, wide))
    }

    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] or [`MoneyError::Inexact`] when the conversion does not fit or is inexact for the given [`Round`].
    pub fn to_minor_i128(self, round: Round) -> Result<AnyMoney<'a, Minor<i128>>, MoneyError> {
        let raw = crate::cast::rescale_i128(
            self.raw,
            u32::from(SRC),
            u32::from(self.currency.scale()),
            round,
        )?;
        Ok(AnyMoney::from_raw(self.currency, raw))
    }

    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] or [`MoneyError::Inexact`] when the conversion
    /// does not fit or is inexact for the given [`Round`].
    pub fn to_fixed_i64<const SCALE: u8>(
        self,
        round: Round,
    ) -> Result<AnyMoney<'a, Fixed<i64, SCALE>>, MoneyError> {
        let wide = i64::try_from(crate::cast::rescale_i128(
            self.raw,
            u32::from(SRC),
            u32::from(SCALE),
            round,
        )?)
        .map_err(|_| MoneyError::Overflow)?;
        Ok(AnyMoney::from_raw(self.currency, wide))
    }

    #[cfg(feature = "decimal")]
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] when the value does not fit,
    /// [`MoneyError::Inexact`] under [`Round::Unnecessary`] when rounding would
    /// drop a nonzero digit.
    pub fn to_dec(self, round: Round) -> Result<AnyMoney<'a, crate::store::Dec>, MoneyError> {
        let raw = crate::scalar::decimal_from_i128(self.raw, u32::from(SRC), round)?;
        Ok(AnyMoney::from_raw(self.currency, raw))
    }
}

impl<C: CurrencyKind, const SCALE: u8> Money<C, Fixed<i64, SCALE>> {
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] or [`MoneyError::Inexact`] when the conversion
    /// does not fit or is inexact for the given [`Round`].
    pub fn rescale<const TO: u8>(
        self,
        round: Round,
    ) -> Result<Money<C, Fixed<i64, TO>>, MoneyError> {
        let raw = crate::cast::rescale_i64(self.raw, u32::from(SCALE), u32::from(TO), round)?;
        Ok(Money::new_raw(raw))
    }
}

impl<C: CurrencyKind, const SCALE: u8> Money<C, Fixed<i128, SCALE>> {
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] or [`MoneyError::Inexact`] when the conversion
    /// does not fit or is inexact for the given [`Round`].
    pub fn rescale<const TO: u8>(
        self,
        round: Round,
    ) -> Result<Money<C, Fixed<i128, TO>>, MoneyError> {
        let raw = crate::cast::rescale_i128(self.raw, u32::from(SCALE), u32::from(TO), round)?;
        Ok(Money::new_raw(raw))
    }
}

impl<C: StaticCurrency, const SCALE: u8> Money<C, Fixed<i64, SCALE>> {
    /// Zero in `C`.
    pub const fn zero() -> Self {
        Self::new_raw(0)
    }

    /// # Panics
    ///
    /// Panics when the minor count does not fit at this fixed scale or is not exact.
    pub fn from_minor(minor: i64) -> Self {
        let raw = expect_money(crate::cast::rescale_i64(
            minor,
            u32::from(C::INFO.scale()),
            u32::from(SCALE),
            Round::Unnecessary,
        ));
        Self::new_raw(raw)
    }

    /// # Panics
    ///
    /// Panics when `major * 10^SCALE` does not fit.
    pub fn from_major(major: i64) -> Self {
        let Some(factor) = crate::pow10::pow10_i64(u32::from(SCALE)) else {
            if major == 0 {
                return Self::new_raw(0);
            }
            panic!("money value overflowed");
        };
        let Some(raw) = major.checked_mul(factor) else {
            panic!("money value overflowed");
        };
        Self::new_raw(raw)
    }

    /// # Errors
    ///
    /// Returns [`MoneyError::InvalidAmount`] for malformed text,
    /// [`MoneyError::Inexact`] when `round` is [`Round::Unnecessary`] and rounding
    /// would discard a nonzero digit, and [`MoneyError::Overflow`] when the result
    /// does not fit.
    pub fn parse(amount: &str, round: Round) -> Result<Self, MoneyError> {
        C::INFO
            .parse_fixed_i64::<SCALE>(amount, round)
            .map(Self::new_raw)
    }

    /// Parse amount-only text at fixed scale `SCALE` (inverse of [`display_amount`](Self::display_amount)).
    ///
    /// # Errors
    ///
    /// Returns [`MoneyError::InvalidAmount`] for malformed text or a leading currency code,
    /// [`MoneyError::Inexact`] when `round` is [`Round::Unnecessary`] and rounding
    /// would discard a nonzero digit, and [`MoneyError::Overflow`] when the result
    /// does not fit.
    ///
    /// ```
    /// use karats::{define_currency, Fixed, Money, Round};
    /// define_currency!(DocUsd, "DUS3", 2);
    /// let m =
    ///     Money::<DocUsd, Fixed<i64, 4>>::parse_amount("19.9900", Round::Unnecessary).unwrap();
    /// assert_eq!(m.raw(), 199_900);
    /// ```
    pub fn parse_amount(amount: &str, round: Round) -> Result<Self, MoneyError> {
        let amount = format::amount_text_without_code(amount, C::INFO.code())?;
        C::INFO
            .parse_fixed_i64::<SCALE>(amount, round)
            .map(Self::new_raw)
    }

    /// Amount-only text at fixed scale `SCALE` (see [`AmountDisplay`]).
    pub fn display_amount(&self) -> AmountDisplay<&Self> {
        AmountDisplay(self)
    }

    /// Empty input is zero in `C`.
    #[must_use]
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] when the sum does not fit.
    pub fn try_sum(iter: impl IntoIterator<Item = Self>) -> Result<Self, MoneyError> {
        let mut acc = Self::new_raw(0);
        for item in iter {
            acc = acc.checked_add(item)?;
        }
        Ok(acc)
    }
}

impl<C: StaticCurrency, const SCALE: u8> Money<C, Fixed<i128, SCALE>> {
    /// Zero in `C`.
    pub const fn zero() -> Self {
        Self::new_raw(0)
    }

    /// # Panics
    ///
    /// Panics when the minor count does not fit at this fixed scale or is not exact.
    pub fn from_minor(minor: i64) -> Self {
        let raw = expect_money(crate::cast::rescale_i64_to_i128(
            minor,
            u32::from(C::INFO.scale()),
            u32::from(SCALE),
            Round::Unnecessary,
        ));
        Self::new_raw(raw)
    }

    /// # Panics
    ///
    /// Panics when `major * 10^SCALE` does not fit.
    pub fn from_major(major: i64) -> Self {
        let Some(factor) = crate::pow10::pow10_i128(u32::from(SCALE)) else {
            if major == 0 {
                return Self::new_raw(0);
            }
            panic!("money value overflowed");
        };
        let Some(raw) = (major as i128).checked_mul(factor) else {
            panic!("money value overflowed");
        };
        Self::new_raw(raw)
    }

    /// # Errors
    ///
    /// Returns [`MoneyError::InvalidAmount`] for malformed text,
    /// [`MoneyError::Inexact`] when `round` is [`Round::Unnecessary`] and rounding
    /// would discard a nonzero digit, and [`MoneyError::Overflow`] when the result
    /// does not fit.
    pub fn parse(amount: &str, round: Round) -> Result<Self, MoneyError> {
        C::INFO
            .parse_fixed_i128::<SCALE>(amount, round)
            .map(Self::new_raw)
    }

    /// Parse amount-only text at fixed scale `SCALE` (inverse of [`display_amount`](Self::display_amount)).
    ///
    /// # Errors
    ///
    /// Returns [`MoneyError::InvalidAmount`] for malformed text or a leading currency code,
    /// [`MoneyError::Inexact`] when `round` is [`Round::Unnecessary`] and rounding
    /// would discard a nonzero digit, and [`MoneyError::Overflow`] when the result
    /// does not fit.
    ///
    /// ```
    /// use karats::{define_currency, Fixed, Money, Round};
    /// define_currency!(DocUsd, "DUS4", 2);
    /// let m =
    ///     Money::<DocUsd, Fixed<i128, 4>>::parse_amount("19.9900", Round::Unnecessary).unwrap();
    /// assert_eq!(m.raw(), 199_900_i128);
    /// ```
    pub fn parse_amount(amount: &str, round: Round) -> Result<Self, MoneyError> {
        let amount = format::amount_text_without_code(amount, C::INFO.code())?;
        C::INFO
            .parse_fixed_i128::<SCALE>(amount, round)
            .map(Self::new_raw)
    }

    /// Amount-only text at fixed scale `SCALE` (see [`AmountDisplay`]).
    pub fn display_amount(&self) -> AmountDisplay<&Self> {
        AmountDisplay(self)
    }

    /// Empty input is zero in `C`.
    #[must_use]
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] when the sum does not fit.
    pub fn try_sum(iter: impl IntoIterator<Item = Self>) -> Result<Self, MoneyError> {
        let mut acc = Self::new_raw(0);
        for item in iter {
            acc = acc.checked_add(item)?;
        }
        Ok(acc)
    }
}

impl<C: StaticCurrency, const SCALE: u8> FromStr for Money<C, Fixed<i64, SCALE>> {
    type Err = MoneyError;
    fn from_str(text: &str) -> Result<Self, MoneyError> {
        let amount = format::strip_code_prefix(text, C::INFO.code());
        format::parse_i64(amount, u32::from(SCALE), Round::Unnecessary).map(Self::new_raw)
    }
}

impl<C: StaticCurrency, const SCALE: u8> FromStr for Money<C, Fixed<i128, SCALE>> {
    type Err = MoneyError;
    fn from_str(text: &str) -> Result<Self, MoneyError> {
        let amount = format::strip_code_prefix(text, C::INFO.code());
        format::parse_i128(amount, u32::from(SCALE), Round::Unnecessary).map(Self::new_raw)
    }
}

impl<const SCALE: u8> FromStr for AnyMoney<'_, Fixed<i64, SCALE>> {
    type Err = MoneyError;
    fn from_str(text: &str) -> Result<Self, MoneyError> {
        let (code, amount) = format::split_code_amount(text)?;
        let currency = *crate::currency::Currency::find(code)?;
        let raw = format::parse_i64(amount, u32::from(SCALE), Round::Unnecessary)?;
        Ok(Self::from_raw(currency, raw))
    }
}

impl<const SCALE: u8> FromStr for AnyMoney<'_, Fixed<i128, SCALE>> {
    type Err = MoneyError;
    fn from_str(text: &str) -> Result<Self, MoneyError> {
        let (code, amount) = format::split_code_amount(text)?;
        let currency = *crate::currency::Currency::find(code)?;
        let raw = format::parse_i128(amount, u32::from(SCALE), Round::Unnecessary)?;
        Ok(Self::from_raw(currency, raw))
    }
}

#[cfg(test)]
mod display_amount_tests {
    use super::*;
    use crate::format::write_display_to_buf;
    use crate::{define_currency, AnyMoney, Money};

    define_currency!(DaUsd, "FAUSD", 2);

    fn assert_show<T: fmt::Display>(expected: &str, value: T) {
        let mut buf = [0u8; 128];
        let len = write_display_to_buf(value, &mut buf);
        let got = unsafe { core::str::from_utf8_unchecked(&buf[..len]) };
        assert_eq!(got, expected);
    }

    #[test]
    fn fixed_i64_money_display_amount() {
        let m = Money::<DaUsd, Fixed<i64, 4>>::from_raw(199_950);
        assert_show("19.9950", m.display_amount());
        assert_show(
            "-9223372036854775808",
            Money::<DaUsd, Fixed<i64, 0>>::from_raw(i64::MIN).display_amount(),
        );
    }

    #[test]
    fn fixed_i64_any_display_amount() {
        let c = *DaUsd::INFO;
        let any = AnyMoney::<Fixed<i64, 4>>::from_raw(c, 199_950);
        assert_show("19.9950", any.display_amount());
    }

    #[test]
    fn fixed_i128_money_display_amount() {
        let m = Money::<DaUsd, Fixed<i128, 4>>::from_raw(199_950);
        assert_show("19.9950", m.display_amount());
        assert_show(
            "-17014118346046923173168730371588410.5728",
            Money::<DaUsd, Fixed<i128, 4>>::from_raw(i128::MIN).display_amount(),
        );
    }

    #[test]
    fn fixed_i128_any_display_amount() {
        let c = *DaUsd::INFO;
        assert_show(
            "0.0000",
            AnyMoney::<Fixed<i128, 4>>::from_raw(c, 0).display_amount(),
        );
    }

    #[test]
    fn fixed_i64_money_display() {
        let m = Money::<DaUsd, Fixed<i64, 4>>::from_raw(199_950);
        assert_show("FAUSD 19.9950", m);
        assert_show("FAUSD -0.0005", Money::<DaUsd, Fixed<i64, 4>>::from_raw(-5));
        assert_show(
            "FAUSD -9223372036854775808",
            Money::<DaUsd, Fixed<i64, 0>>::from_raw(i64::MIN),
        );
    }

    #[test]
    fn fixed_i64_any_display() {
        let c = *DaUsd::INFO;
        assert_show("FAUSD 19.9950", AnyMoney::<Fixed<i64, 4>>::from_raw(c, 199_950));
        assert_show("FAUSD -0.0005", AnyMoney::<Fixed<i64, 4>>::from_raw(c, -5));
    }

    #[test]
    fn fixed_i128_money_display() {
        let m = Money::<DaUsd, Fixed<i128, 4>>::from_raw(199_950);
        assert_show("FAUSD 19.9950", m);
        assert_show(
            "FAUSD -17014118346046923173168730371588410.5728",
            Money::<DaUsd, Fixed<i128, 4>>::from_raw(i128::MIN),
        );
    }

    #[test]
    fn fixed_i128_any_display() {
        let c = *DaUsd::INFO;
        assert_show("FAUSD 0.0000", AnyMoney::<Fixed<i128, 4>>::from_raw(c, 0));
        assert_show(
            "FAUSD -17014118346046923173168730371588410.5728",
            AnyMoney::<Fixed<i128, 4>>::from_raw(c, i128::MIN),
        );
    }

    #[test]
    fn fixed_display_honors_sign_plus_and_width_on_amount_only() {
        let m = Money::<DaUsd, Fixed<i64, 4>>::from_raw(10_000);
        assert_show("FAUSD +1.0000", format_args!("{:+}", m));
        assert_show("FAUSD 00001.0000", format_args!("{:010}", m));
    }
}

#[cfg(test)]
mod parse_amount_tests {
    use super::*;
    use crate::format::write_display_to_buf;
    use crate::{define_currency, AnyMoney, Money};

    define_currency!(DaUsd, "FAUSD", 2);

    const SCALE: u8 = 4;

    #[test]
    fn fixed_i64_money_parse_amount() {
        assert_eq!(
            Money::<DaUsd, Fixed<i64, SCALE>>::parse_amount("19.9950", Round::Unnecessary)
                .unwrap()
                .raw(),
            199_950
        );
        assert_eq!(
            Money::<DaUsd, Fixed<i64, SCALE>>::parse_amount("1.00005", Round::HalfUp)
                .unwrap()
                .raw(),
            10_001
        );
        assert_eq!(
            Money::<DaUsd, Fixed<i64, SCALE>>::parse_amount("1.00001", Round::Unnecessary),
            Err(MoneyError::Inexact)
        );
        assert_eq!(
            Money::<DaUsd, Fixed<i64, SCALE>>::parse_amount("18446744073709551616", Round::Down),
            Err(MoneyError::Overflow)
        );
        assert_eq!(
            Money::<DaUsd, Fixed<i64, SCALE>>::parse_amount("FAUSD 1.0000", Round::Unnecessary),
            Err(MoneyError::InvalidAmount)
        );
        let m = Money::<DaUsd, Fixed<i64, SCALE>>::from_raw(199_950);
        let mut buf = [0u8; 128];
        let len = write_display_to_buf(m.display_amount(), &mut buf);
        let text = unsafe { core::str::from_utf8_unchecked(&buf[..len]) };
        let back =
            Money::<DaUsd, Fixed<i64, SCALE>>::parse_amount(text, Round::Unnecessary).unwrap();
        assert_eq!(back.raw(), m.raw());
    }

    #[test]
    fn fixed_i64_any_parse_amount() {
        let c = *DaUsd::INFO;
        assert_eq!(
            AnyMoney::<Fixed<i64, SCALE>>::parse_amount(c, "19.9950", Round::Unnecessary)
                .unwrap()
                .raw(),
            199_950
        );
        assert_eq!(
            AnyMoney::<Fixed<i64, SCALE>>::parse_amount(c, "FAUSD 0.0000", Round::Unnecessary),
            Err(MoneyError::InvalidAmount)
        );
        let any = AnyMoney::<Fixed<i64, SCALE>>::from_raw(c, 10_000);
        let mut buf = [0u8; 128];
        let len = write_display_to_buf(any.display_amount(), &mut buf);
        let text = unsafe { core::str::from_utf8_unchecked(&buf[..len]) };
        let back =
            AnyMoney::<Fixed<i64, SCALE>>::parse_amount(c, text, Round::Unnecessary).unwrap();
        assert_eq!(back.raw(), any.raw());
    }

    #[test]
    fn fixed_i128_money_parse_amount() {
        assert_eq!(
            Money::<DaUsd, Fixed<i128, SCALE>>::parse_amount("19.9950", Round::Unnecessary)
                .unwrap()
                .raw(),
            199_950_i128
        );
        assert_eq!(
            Money::<DaUsd, Fixed<i128, SCALE>>::parse_amount("FAUSD 1.0", Round::HalfEven),
            Err(MoneyError::InvalidAmount)
        );
        let m = Money::<DaUsd, Fixed<i128, SCALE>>::from_raw(199_950_i128);
        let mut buf = [0u8; 128];
        let len = write_display_to_buf(m.display_amount(), &mut buf);
        let text = unsafe { core::str::from_utf8_unchecked(&buf[..len]) };
        let back =
            Money::<DaUsd, Fixed<i128, SCALE>>::parse_amount(text, Round::Unnecessary).unwrap();
        assert_eq!(back.raw(), m.raw());
    }

    #[test]
    fn fixed_i128_any_parse_amount() {
        let c = *DaUsd::INFO;
        assert_eq!(
            AnyMoney::<Fixed<i128, SCALE>>::parse_amount(c, "0.0001", Round::Unnecessary)
                .unwrap()
                .raw(),
            1_i128
        );
        assert_eq!(
            AnyMoney::<Fixed<i128, SCALE>>::parse_amount(c, "0.00001", Round::Unnecessary),
            Err(MoneyError::Inexact)
        );
        let any = AnyMoney::<Fixed<i128, SCALE>>::from_raw(c, 199_950_i128);
        let mut buf = [0u8; 128];
        let len = write_display_to_buf(any.display_amount(), &mut buf);
        let text = unsafe { core::str::from_utf8_unchecked(&buf[..len]) };
        let back =
            AnyMoney::<Fixed<i128, SCALE>>::parse_amount(c, text, Round::Unnecessary).unwrap();
        assert_eq!(back.raw(), any.raw());
    }

    #[cfg(feature = "alloc")]
    #[test]
    fn fixed_parse_amount_round_trip_to_string() {
        use alloc::string::ToString;
        let m = Money::<DaUsd, Fixed<i64, SCALE>>::from_raw(199_950);
        let text = m.display_amount().to_string();
        assert_eq!(
            Money::<DaUsd, Fixed<i64, SCALE>>::parse_amount(&text, Round::Unnecessary)
                .unwrap()
                .raw(),
            m.raw()
        );
    }
}
