//! Exact rational in major units. Thirty-two bytes, reduced, denominator positive.
//!
//! Store marker is [`Dense`]; raw amount is [`num_rational::Ratio<i128>`], same
//! pattern as [`super::Dec`] / `rust_decimal::Decimal`. Add/sub/mul/div use
//! `num_traits` checked ops on that raw type, like the other stores.

use core::cmp::Ordering;
use core::fmt;
use core::marker::PhantomData;
use core::ops::{Add, Div, Mul, Neg, Sub};

use num_rational::Ratio;
use num_traits::{CheckedAdd, CheckedDiv, CheckedMul, CheckedSub};

use super::sealed::Sealed;
use super::{Fixed, Minor, Store};
use crate::currency::{CurrencyKind, StaticCurrency};
use crate::error::MoneyError;
use crate::money::{AnyMoney, Money};
use crate::round::Round;
use crate::scalar::ScalarFor;
use crate::wide::fit_i128_u128;
use crate::wide::{cross_cmp, gcd_u128, mul_u128};

/// Exact rational store (`safe-money` Dense). `I` is `i128` in v1.
#[derive(Copy, Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct Dense<I> {
    _i: PhantomData<fn() -> I>,
}

impl Sealed for Dense<i128> {}

impl Store for Dense<i128> {
    type Raw = Ratio<i128>;
}

/// Validated `Ratio<i128>`: reduce, keep a positive denominator, fit in `i128`.
///
/// Prefer this over [`Ratio::new`] / [`Ratio::new_raw`] at crate boundaries —
/// those are unchecked or panic on sharp edges (`0` denom, `MIN/-1`, …).
pub fn ratio(num: i128, den: u128) -> Result<Ratio<i128>, MoneyError> {
    normalize(num, den)
}

pub(crate) fn new_reduced(num: i128, den: u128) -> Ratio<i128> {
    debug_assert!(den > 0 && den <= i128::MAX as u128);
    Ratio::new_raw(num, den as i128)
}

pub(crate) fn zero_ratio() -> Ratio<i128> {
    Ratio::new_raw(0, 1)
}

pub(crate) fn numer(r: Ratio<i128>) -> i128 {
    *r.numer()
}

pub(crate) fn denom(r: Ratio<i128>) -> u128 {
    *r.denom() as u128
}

pub(crate) fn checked_add_ratio(a: Ratio<i128>, b: Ratio<i128>) -> Result<Ratio<i128>, MoneyError> {
    CheckedAdd::checked_add(&a, &b).ok_or(MoneyError::Overflow)
}

pub(crate) fn checked_sub_ratio(a: Ratio<i128>, b: Ratio<i128>) -> Result<Ratio<i128>, MoneyError> {
    CheckedSub::checked_sub(&a, &b).ok_or(MoneyError::Overflow)
}

pub(crate) fn checked_mul_ratio(a: Ratio<i128>, b: Ratio<i128>) -> Result<Ratio<i128>, MoneyError> {
    a.checked_mul(&b).ok_or(MoneyError::Overflow)
}

pub(crate) fn checked_div_ratio(a: Ratio<i128>, b: Ratio<i128>) -> Result<Ratio<i128>, MoneyError> {
    if numer(b) == 0 {
        return Err(MoneyError::DivisionByZero);
    }
    a.checked_div(&b).ok_or(MoneyError::Overflow)
}

pub(crate) fn normalize(num: i128, den: u128) -> Result<Ratio<i128>, MoneyError> {
    if den == 0 {
        return Err(MoneyError::InvalidFraction);
    }
    if num == 0 {
        return Ok(zero_ratio());
    }
    let g = gcd_u128(num.unsigned_abs(), den);
    let den = den / g;
    if den > i128::MAX as u128 {
        return Err(MoneyError::Overflow);
    }
    let num = div_exact_num(num, g);
    Ok(new_reduced(num, den))
}

const fn div_exact_num(num: i128, g: u128) -> i128 {
    if num == i128::MIN && g == (1u128 << 127) {
        return -1;
    }
    num / g as i128
}

pub(crate) fn neg_parts(a: Ratio<i128>) -> Result<Ratio<i128>, MoneyError> {
    // Match integer stores: `i128::MIN` has no representable negation.
    let num = numer(a).checked_neg().ok_or(MoneyError::Overflow)?;
    Ok(new_reduced(num, denom(a)))
}

/// Multiply `parts` by an unreduced signed factor `±num_mag/den`.
///
/// Uses `CheckedMul` after validating the factor into `Ratio<i128>`. Cross-cancel
/// before multiply avoids false intermediate overflow for representable products.
pub(crate) fn mul_parts_factor(
    parts: Ratio<i128>,
    num_neg: bool,
    num_mag: u128,
    den: u128,
) -> Result<Ratio<i128>, MoneyError> {
    if den == 0 {
        return Err(MoneyError::DivisionByZero);
    }
    if num_mag == 0 || numer(parts) == 0 {
        return Ok(zero_ratio());
    }
    let factor_num = fit_i128_u128(num_neg, num_mag)?;
    let factor = normalize(factor_num, den)?;
    checked_mul_ratio(parts, factor)
}

fn trunc_quot(a: Ratio<i128>, b: Ratio<i128>) -> Result<i128, MoneyError> {
    if numer(b) == 0 {
        return Err(MoneyError::DivisionByZero);
    }
    // |a/b| = |a.num| * b.den / (|b.num| * a.den), toward zero.
    let an = numer(a).unsigned_abs();
    let bn = numer(b).unsigned_abs();
    let neg = (numer(a) < 0) ^ (numer(b) < 0);
    if let (Some(numer), Some(denom)) = (an.checked_mul(denom(b)), bn.checked_mul(denom(a))) {
        if denom == 0 {
            return Err(MoneyError::DivisionByZero);
        }
        return fit_i128_u128(neg, numer / denom);
    }
    let numer = mul_u128(an, denom(b));
    let denom = mul_u128(bn, denom(a));
    let (q, _) = numer.div_rem(denom)?;
    crate::wide::fit_i128(neg, q)
}

pub(crate) fn rem_parts(a: Ratio<i128>, b: Ratio<i128>) -> Result<Ratio<i128>, MoneyError> {
    let q = trunc_quot(a, b)?;
    let q_neg = q < 0;
    let q_mag = q.unsigned_abs();
    let product = mul_parts_factor(b, q_neg, q_mag, 1)?;
    checked_sub_ratio(a, product)
}

fn ratio_of(a: Ratio<i128>, b: Ratio<i128>) -> Result<Ratio<i128>, MoneyError> {
    checked_div_ratio(a, b)
}

pub(crate) fn same_value(a: Ratio<i128>, b: Ratio<i128>) -> bool {
    let (n1, d1) = (numer(a), denom(a));
    let (n2, d2) = (numer(b), denom(b));
    if n1 == 0 && n2 == 0 {
        return true;
    }
    if (n1 < 0) != (n2 < 0) {
        return false;
    }
    cross_cmp(n1.unsigned_abs(), d1, n2.unsigned_abs(), d2) == Ordering::Equal
}

impl<C: CurrencyKind> Money<C, Dense<i128>> {
    /// Wrap a raw ratio. Prefer [`ratio`] for construction — same shape as
    /// `Money::from_decimal` for the `Dec` store.
    pub const fn from_ratio(raw: Ratio<i128>) -> Self {
        Self::from_raw(raw)
    }
    /// The raw [`num_rational::Ratio`]. Same shape as `Money::decimal` for `Dec`.
    pub const fn ratio(self) -> Ratio<i128> {
        self.raw
    }
    pub fn checked_add(self, rhs: Self) -> Result<Self, MoneyError> {
        CheckedAdd::checked_add(&self.raw, &rhs.raw)
            .map(Self::from_raw)
            .ok_or(MoneyError::Overflow)
    }
    pub fn checked_sub(self, rhs: Self) -> Result<Self, MoneyError> {
        CheckedSub::checked_sub(&self.raw, &rhs.raw)
            .map(Self::from_raw)
            .ok_or(MoneyError::Overflow)
    }
    pub fn checked_neg(self) -> Result<Self, MoneyError> {
        neg_parts(self.raw).map(Self::from_raw)
    }
    pub fn checked_rem(self, rhs: Self) -> Result<Self, MoneyError> {
        rem_parts(self.raw, rhs.raw).map(Self::from_raw)
    }
    pub fn checked_ratio(self, rhs: Self) -> Result<Ratio<i128>, MoneyError> {
        ratio_of(self.raw, rhs.raw)
    }
    /// Empty input is zero in `C`.
    pub fn try_sum(iter: impl IntoIterator<Item = Self>) -> Result<Self, MoneyError> {
        let mut acc = Self::from_raw(zero_ratio());
        for item in iter {
            acc = acc.checked_add(item)?;
        }
        Ok(acc)
    }
    pub fn is_zero(self) -> bool {
        numer(self.raw) == 0
    }
    pub fn is_positive(self) -> bool {
        numer(self.raw) > 0
    }
    pub fn is_negative(self) -> bool {
        numer(self.raw) < 0
    }
    pub fn signum(self) -> i8 {
        numer(self.raw).signum() as i8
    }
    pub fn abs(self) -> Result<Self, MoneyError> {
        if numer(self.raw) < 0 {
            neg_parts(self.raw).map(Self::from_raw)
        } else {
            Ok(self)
        }
    }
    pub fn min(self, other: Self) -> Self {
        if self.raw <= other.raw { self } else { other }
    }
    pub fn max(self, other: Self) -> Self {
        if self.raw >= other.raw { self } else { other }
    }
    pub fn clamp(self, min: Self, max: Self) -> Self {
        assert!(min.raw <= max.raw, "clamp min greater than max");
        self.max(min).min(max)
    }
    pub fn checked_mul<S>(self, scalar: S, round: Round) -> Result<Self, MoneyError>
    where
        S: ScalarFor<Dense<i128>>,
    {
        S::mul(self.raw, scalar, round).map(Self::from_raw)
    }
    pub fn checked_div<S>(self, scalar: S, round: Round) -> Result<Self, MoneyError>
    where
        S: ScalarFor<Dense<i128>>,
    {
        S::div(self.raw, scalar, round).map(Self::from_raw)
    }
    /// [`Self::checked_mul`] with [`Round::Unnecessary`].
    pub fn checked_mul_exact<S>(self, scalar: S) -> Result<Self, MoneyError>
    where
        S: ScalarFor<Dense<i128>>,
    {
        self.checked_mul(scalar, Round::Unnecessary)
    }
}

impl<C: StaticCurrency> fmt::Display for Money<C, Dense<i128>> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(C::INFO.code())?;
        f.write_str(" ")?;
        write!(f, "{}/{}", numer(self.raw), denom(self.raw))
    }
}

impl<'a> AnyMoney<'a, Dense<i128>> {
    fn same(&self, other: &AnyMoney<'_, Dense<i128>>) -> Result<(), MoneyError> {
        if self.currency == other.currency {
            Ok(())
        } else {
            Err(MoneyError::CurrencyMismatch)
        }
    }
    pub fn checked_neg(&self) -> Result<Self, MoneyError> {
        neg_parts(self.raw).map(|raw| Self {
            currency: self.currency,
            raw,
        })
    }
    pub fn checked_add(&self, rhs: &AnyMoney<'_, Dense<i128>>) -> Result<Self, MoneyError> {
        self.same(rhs)?;
        CheckedAdd::checked_add(&self.raw, &rhs.raw)
            .map(|raw| Self {
                currency: self.currency,
                raw,
            })
            .ok_or(MoneyError::Overflow)
    }
    pub fn checked_sub(&self, rhs: &AnyMoney<'_, Dense<i128>>) -> Result<Self, MoneyError> {
        self.same(rhs)?;
        CheckedSub::checked_sub(&self.raw, &rhs.raw)
            .map(|raw| Self {
                currency: self.currency,
                raw,
            })
            .ok_or(MoneyError::Overflow)
    }
    pub fn checked_mul<S: ScalarFor<Dense<i128>>>(
        &self,
        scalar: S,
        round: Round,
    ) -> Result<Self, MoneyError> {
        S::mul(self.raw, scalar, round).map(|raw| Self {
            currency: self.currency,
            raw,
        })
    }
    pub fn checked_div<S: ScalarFor<Dense<i128>>>(
        &self,
        scalar: S,
        round: Round,
    ) -> Result<Self, MoneyError> {
        S::div(self.raw, scalar, round).map(|raw| Self {
            currency: self.currency,
            raw,
        })
    }
    pub fn checked_mul_exact<S: ScalarFor<Dense<i128>>>(
        &self,
        scalar: S,
    ) -> Result<Self, MoneyError> {
        self.checked_mul(scalar, Round::Unnecessary)
    }
    pub fn checked_ratio(
        &self,
        rhs: &AnyMoney<'_, Dense<i128>>,
    ) -> Result<Ratio<i128>, MoneyError> {
        self.same(rhs)?;
        ratio_of(self.raw, rhs.raw)
    }
    pub fn checked_rem(&self, rhs: &AnyMoney<'_, Dense<i128>>) -> Result<Self, MoneyError> {
        self.same(rhs)?;
        rem_parts(self.raw, rhs.raw).map(|raw| Self {
            currency: self.currency,
            raw,
        })
    }

    /// Every item must match `currency`. An empty iterator is zero in that currency.
    pub fn checked_sum<'b>(
        currency: crate::currency::Currency<'a>,
        iter: impl IntoIterator<Item = AnyMoney<'b, Dense<i128>>>,
    ) -> Result<Self, MoneyError> {
        let mut acc = zero_ratio();
        for item in iter {
            if item.currency != currency {
                return Err(MoneyError::CurrencyMismatch);
            }
            acc = CheckedAdd::checked_add(&acc, &item.raw).ok_or(MoneyError::Overflow)?;
        }
        Ok(Self { currency, raw: acc })
    }
}

impl fmt::Display for AnyMoney<'_, Dense<i128>> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.currency.code())?;
        f.write_str(" ")?;
        write!(f, "{}/{}", numer(self.raw), denom(self.raw))
    }
}

impl<C: CurrencyKind> Add for Money<C, Dense<i128>> {
    type Output = Self;
    fn add(self, rhs: Self) -> Self {
        self.checked_add(rhs).expect("money addition overflowed")
    }
}

impl<C: CurrencyKind> Sub for Money<C, Dense<i128>> {
    type Output = Self;
    fn sub(self, rhs: Self) -> Self {
        self.checked_sub(rhs).expect("money subtraction overflowed")
    }
}

impl<C: CurrencyKind> Neg for Money<C, Dense<i128>> {
    type Output = Self;
    fn neg(self) -> Self {
        self.checked_neg().expect("money negation overflowed")
    }
}

impl<C: CurrencyKind> Div for Money<C, Dense<i128>> {
    type Output = Ratio<i128>;
    fn div(self, rhs: Self) -> Ratio<i128> {
        self.checked_ratio(rhs).expect("money division failed")
    }
}

impl<C: CurrencyKind> Mul<i64> for Money<C, Dense<i128>> {
    type Output = Self;
    fn mul(self, rhs: i64) -> Self {
        self.checked_mul_exact(rhs)
            .expect("money multiplication overflowed")
    }
}

impl<C: CurrencyKind> Mul<Money<C, Dense<i128>>> for i64 {
    type Output = Money<C, Dense<i128>>;
    fn mul(self, rhs: Money<C, Dense<i128>>) -> Money<C, Dense<i128>> {
        rhs.checked_mul_exact(self)
            .expect("money multiplication overflowed")
    }
}

impl<C: CurrencyKind> Mul<Ratio<i128>> for Money<C, Dense<i128>> {
    type Output = Self;
    fn mul(self, rhs: Ratio<i128>) -> Self {
        self.checked_mul_exact(rhs)
            .expect("money multiplication overflowed")
    }
}

impl<C: CurrencyKind> Mul<Money<C, Dense<i128>>> for Ratio<i128> {
    type Output = Money<C, Dense<i128>>;
    fn mul(self, rhs: Money<C, Dense<i128>>) -> Money<C, Dense<i128>> {
        rhs.checked_mul_exact(self)
            .expect("money multiplication overflowed")
    }
}

#[cfg(feature = "decimal")]
impl<C: CurrencyKind> Mul<rust_decimal::Decimal> for Money<C, Dense<i128>> {
    type Output = Self;
    fn mul(self, rhs: rust_decimal::Decimal) -> Self {
        self.checked_mul_exact(rhs)
            .expect("money multiplication overflowed")
    }
}

#[cfg(feature = "decimal")]
impl<C: CurrencyKind> Mul<Money<C, Dense<i128>>> for rust_decimal::Decimal {
    type Output = Money<C, Dense<i128>>;
    fn mul(self, rhs: Money<C, Dense<i128>>) -> Money<C, Dense<i128>> {
        rhs.checked_mul_exact(self)
            .expect("money multiplication overflowed")
    }
}

impl<C: StaticCurrency> Money<C, Dense<i128>> {
    pub fn to_minor_i64(self, round: Round) -> Result<Money<C, Minor<i64>>, MoneyError> {
        let wide = crate::cast::ratio_to_int(self.raw, u32::from(C::INFO.scale()), round, true)?;
        Ok(Money::from_raw(
            i64::try_from(wide).map_err(|_| MoneyError::Overflow)?,
        ))
    }

    pub fn to_minor_i128(self, round: Round) -> Result<Money<C, Minor<i128>>, MoneyError> {
        let raw = crate::cast::ratio_to_int(self.raw, u32::from(C::INFO.scale()), round, false)?;
        Ok(Money::from_raw(raw))
    }

    pub fn to_fixed_i64<const SCALE: u8>(
        self,
        round: Round,
    ) -> Result<Money<C, Fixed<i64, SCALE>>, MoneyError> {
        let wide = crate::cast::ratio_to_int(self.raw, u32::from(SCALE), round, true)?;
        Ok(Money::from_raw(
            i64::try_from(wide).map_err(|_| MoneyError::Overflow)?,
        ))
    }

    pub fn to_fixed_i128<const SCALE: u8>(
        self,
        round: Round,
    ) -> Result<Money<C, Fixed<i128, SCALE>>, MoneyError> {
        let raw = crate::cast::ratio_to_int(self.raw, u32::from(SCALE), round, false)?;
        Ok(Money::from_raw(raw))
    }

    pub fn to_dense(self) -> Result<Money<C, Dense<i128>>, MoneyError> {
        let parts = normalize(numer(self.raw), denom(self.raw))?;
        Ok(Money::from_raw(parts))
    }

    #[cfg(feature = "decimal")]
    pub fn to_dec(self, round: Round) -> Result<Money<C, crate::store::Dec>, MoneyError> {
        let raw = crate::store::decimal::decimal_from_ratio(self.raw, C::INFO.scale(), round)?;
        Ok(Money::from_raw(raw))
    }

    pub fn checked_eq_value(self, other: Money<C, Dense<i128>>) -> Result<bool, MoneyError> {
        let left = self.to_dense()?;
        Ok(same_value(left.ratio(), other.ratio()))
    }
}

impl<'a> AnyMoney<'a, Dense<i128>> {
    pub fn to_minor_i64(&self, round: Round) -> Result<AnyMoney<'a, Minor<i64>>, MoneyError> {
        let wide =
            crate::cast::ratio_to_int(self.raw, u32::from(self.currency.scale()), round, true)?;
        Ok(AnyMoney::new(
            self.currency,
            i64::try_from(wide).map_err(|_| MoneyError::Overflow)?,
        ))
    }

    pub fn to_minor_i128(&self, round: Round) -> Result<AnyMoney<'a, Minor<i128>>, MoneyError> {
        let raw =
            crate::cast::ratio_to_int(self.raw, u32::from(self.currency.scale()), round, false)?;
        Ok(AnyMoney::new(self.currency, raw))
    }

    pub fn to_fixed_i64<const SCALE: u8>(
        &self,
        round: Round,
    ) -> Result<AnyMoney<'a, Fixed<i64, SCALE>>, MoneyError> {
        let wide = crate::cast::ratio_to_int(self.raw, u32::from(SCALE), round, true)?;
        Ok(AnyMoney::new(
            self.currency,
            i64::try_from(wide).map_err(|_| MoneyError::Overflow)?,
        ))
    }

    pub fn to_fixed_i128<const SCALE: u8>(
        &self,
        round: Round,
    ) -> Result<AnyMoney<'a, Fixed<i128, SCALE>>, MoneyError> {
        let raw = crate::cast::ratio_to_int(self.raw, u32::from(SCALE), round, false)?;
        Ok(AnyMoney::new(self.currency, raw))
    }

    pub fn to_dense(&self) -> Result<AnyMoney<'a, Dense<i128>>, MoneyError> {
        let parts = normalize(numer(self.raw), denom(self.raw))?;
        Ok(AnyMoney::new(self.currency, parts))
    }

    #[cfg(feature = "decimal")]
    pub fn to_dec(&self, round: Round) -> Result<AnyMoney<'a, crate::store::Dec>, MoneyError> {
        let raw =
            crate::store::decimal::decimal_from_ratio(self.raw, self.currency.scale(), round)?;
        Ok(AnyMoney::new(self.currency, raw))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reduces_and_rejects_zero() {
        let f = ratio(875, 10_000).unwrap();
        assert_eq!(numer(f), 7);
        assert_eq!(denom(f), 80);
        assert_eq!(ratio(1, 0), Err(MoneyError::InvalidFraction));
        assert_eq!(denom(ratio(0, 5).unwrap()), 1);
        assert_eq!(numer(ratio(-2, 4).unwrap()), -1);
    }

    #[test]
    fn reduces_before_denominator_bound_check() {
        let f = ratio(i128::MIN, 1u128 << 127).unwrap();
        assert_eq!(numer(f), -1);
        assert_eq!(denom(f), 1);
        assert_eq!(ratio(1, 1u128 << 127), Err(MoneyError::Overflow));
    }

    #[test]
    fn orders_by_value() {
        let half = normalize(1, 2).unwrap();
        let third = normalize(1, 3).unwrap();
        let neg = normalize(-1, 2).unwrap();
        assert!(third < half);
        assert!(neg < third);
        assert_eq!(normalize(2, 4).unwrap(), half);
    }

    #[test]
    fn adds_exactly_via_checked_add() {
        let a = normalize(1, 2).unwrap();
        let b = normalize(1, 3).unwrap();
        let sum = checked_add_ratio(a, b).unwrap();
        assert_eq!(numer(sum), 5);
        assert_eq!(denom(sum), 6);
    }

    #[test]
    fn checked_add_matches_num_rational() {
        let half = normalize(i128::MAX, 2).unwrap();
        // Same refusal as `Ratio::checked_add` when intermediates overflow.
        assert!(CheckedAdd::checked_add(&half, &half).is_none());
        assert_eq!(checked_add_ratio(half, half), Err(MoneyError::Overflow));
        let zero = checked_sub_ratio(half, half).unwrap();
        assert_eq!(numer(zero), 0);
    }

    #[test]
    fn negation_of_min_numerator_overflows() {
        let min = normalize(i128::MIN, 1).unwrap();
        assert_eq!(neg_parts(min), Err(MoneyError::Overflow));
        let min_half = normalize(i128::MIN, 2).unwrap();
        let flipped = neg_parts(min_half).unwrap();
        assert_eq!(numer(flipped), 1i128 << 126);
        assert_eq!(denom(flipped), 1);
        let zero = checked_sub_ratio(min_half, min_half).unwrap();
        assert_eq!(numer(zero), 0);
    }
}
