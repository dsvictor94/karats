//! Exact rational in major units. Thirty-two bytes, reduced, denominator positive.
//!
//! Raw storage is [`num_rational::Ratio<i128>`] behind [`RatioParts`]. Add/sub keep
//! a wide path so a representable reduced sum is not rejected as a false overflow
//! (`CheckedAdd` on `Ratio<i128>` can fail for e.g. `MAX/2 + MAX/2`). Mul/div use
//! `CheckedMul` / `CheckedDiv`, which cross-cancel first.

use core::cmp::Ordering;
use core::fmt;
use core::hash::{Hash, Hasher};
use core::marker::PhantomData;
use core::ops::{Add, Div, Mul, Neg, Sub};

use num_rational::Ratio as NrRatio;
use num_traits::{CheckedDiv, CheckedMul};

use super::sealed::Sealed;
use super::{Fixed, Minor, Store};
use crate::currency::{CurrencyKind, StaticCurrency};
use crate::error::MoneyError;
use crate::money::{AnyMoney, Money};
use crate::round::Round;
use crate::scalar::ScalarFor;
use crate::wide::fit_i128_u128;
use crate::wide::{U256, cross_cmp, gcd_u128, gcd_u256, mul_u128};

/// Exact rational store. `I` is `i128` in v1.
#[derive(Copy, Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct Ratio<I> {
    _i: PhantomData<fn() -> I>,
}

/// Reduced `num/den` in major units. Denominator is positive and `<= i128::MAX`.
#[derive(Copy, Clone, Debug)]
pub struct RatioParts {
    inner: NrRatio<i128>,
}

impl RatioParts {
    /// Rejects a zero denominator, reduces, and requires the reduced denominator
    /// to fit in a positive [`i128`].
    ///
    /// This is the scalar constructor (`875/10_000` is 8.75%) and the validated
    /// boundary into `num_rational::Ratio<i128>`. [`NrRatio::new`] is not used
    /// for arbitrary inputs.
    pub fn new(num: i128, den: u128) -> Result<Self, MoneyError> {
        normalize(num, den)
    }

    pub(crate) const fn new_reduced(num: i128, den: u128) -> Self {
        debug_assert!(den > 0 && den <= i128::MAX as u128);
        Self {
            inner: NrRatio::new_raw(num, den as i128),
        }
    }

    pub(crate) const fn zero() -> Self {
        Self {
            inner: NrRatio::new_raw(0, 1),
        }
    }

    pub(crate) fn from_inner(inner: NrRatio<i128>) -> Self {
        debug_assert!(*inner.denom() > 0);
        Self { inner }
    }

    pub const fn numerator(self) -> i128 {
        *self.inner.numer()
    }

    /// Positive reduced denominator; always `<= i128::MAX`.
    pub const fn denominator(self) -> u128 {
        *self.inner.denom() as u128
    }

    /// Exact product via `CheckedMul` (cross-cancels first).
    pub(crate) fn checked_mul_ratio(self, rhs: Self) -> Result<Self, MoneyError> {
        self.inner
            .checked_mul(&rhs.inner)
            .map(Self::from_inner)
            .ok_or(MoneyError::Overflow)
    }

    /// Exact quotient via `CheckedDiv`.
    pub(crate) fn checked_div_ratio(self, rhs: Self) -> Result<Self, MoneyError> {
        if rhs.numerator() == 0 {
            return Err(MoneyError::DivisionByZero);
        }
        self.inner
            .checked_div(&rhs.inner)
            .map(Self::from_inner)
            .ok_or(MoneyError::Overflow)
    }
}

impl PartialEq for RatioParts {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other) == Ordering::Equal
    }
}

impl Eq for RatioParts {}

impl Hash for RatioParts {
    fn hash<H: Hasher>(&self, state: &mut H) {
        // Constructors store a reduced fraction, so the parts are canonical.
        self.numerator().hash(state);
        self.denominator().hash(state);
    }
}

impl PartialOrd for RatioParts {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for RatioParts {
    fn cmp(&self, other: &Self) -> Ordering {
        let (n1, d1) = (self.numerator(), self.denominator());
        let (n2, d2) = (other.numerator(), other.denominator());
        match (n1.signum(), n2.signum()) {
            (0, 0) => Ordering::Equal,
            (1 | 0, -1) => Ordering::Greater,
            (-1, 1 | 0) => Ordering::Less,
            (sign, _) => {
                let ord = cross_cmp(n1.unsigned_abs(), d1, n2.unsigned_abs(), d2);
                if sign < 0 { ord.reverse() } else { ord }
            }
        }
    }
}

impl Sealed for Ratio<i128> {}

impl Store for Ratio<i128> {
    type Raw = RatioParts;
}

#[derive(Clone, Copy)]
struct Signed {
    neg: bool,
    mag: U256,
}

fn mul_signed_u128(num: i128, den: u128) -> Signed {
    if num == 0 || den == 0 {
        return Signed {
            neg: false,
            mag: U256::ZERO,
        };
    }
    Signed {
        neg: num < 0,
        mag: mul_u128(num.unsigned_abs(), den),
    }
}

fn add_signed(a: Signed, b: Signed) -> Result<Signed, MoneyError> {
    match (a.neg, b.neg) {
        (false, false) => Ok(Signed {
            neg: false,
            mag: checked_add(a.mag, b.mag)?,
        }),
        (true, true) => Ok(Signed {
            neg: true,
            mag: checked_add(a.mag, b.mag)?,
        }),
        (false, true) => Ok(sub_mag(a.mag, b.mag)),
        (true, false) => Ok(sub_mag(b.mag, a.mag)),
    }
}

fn checked_add(a: U256, b: U256) -> Result<U256, MoneyError> {
    let (lo, carry) = a.lo.overflowing_add(b.lo);
    let (hi, ov1) = a.hi.overflowing_add(b.hi);
    let (hi, ov2) = hi.overflowing_add(u128::from(carry));
    if ov1 || ov2 {
        Err(MoneyError::Overflow)
    } else {
        Ok(U256 { hi, lo })
    }
}

fn sub_mag(a: U256, b: U256) -> Signed {
    if a >= b {
        Signed {
            neg: false,
            mag: a.wrapping_sub(b),
        }
    } else {
        Signed {
            neg: true,
            mag: b.wrapping_sub(a),
        }
    }
}

fn reduce(num: Signed, den: U256) -> Result<RatioParts, MoneyError> {
    if den.is_zero() {
        return Err(MoneyError::DivisionByZero);
    }
    if num.mag.is_zero() {
        return Ok(RatioParts::zero());
    }
    let g = gcd_u256(num.mag, den)?;
    let (num_q, _) = num.mag.div_rem(g)?;
    let (den_q, _) = den.div_rem(g)?;
    if den_q.is_zero() {
        return Err(MoneyError::DivisionByZero);
    }
    let numerator = crate::wide::fit_i128(num.neg, num_q)?;
    if den_q.hi != 0 || den_q.lo > i128::MAX as u128 {
        return Err(MoneyError::Overflow);
    }
    Ok(RatioParts::new_reduced(numerator, den_q.lo))
}

pub(crate) fn normalize(num: i128, den: u128) -> Result<RatioParts, MoneyError> {
    if den == 0 {
        return Err(MoneyError::InvalidFraction);
    }
    if num == 0 {
        return Ok(RatioParts::zero());
    }
    let g = gcd_u128(num.unsigned_abs(), den);
    let den = den / g;
    if den > i128::MAX as u128 {
        return Err(MoneyError::Overflow);
    }
    let num = div_exact_num(num, g);
    Ok(RatioParts::new_reduced(num, den))
}

const fn div_exact_num(num: i128, g: u128) -> i128 {
    if num == i128::MIN && g == (1u128 << 127) {
        return -1;
    }
    num / g as i128
}

fn mul_i128_u128(num: i128, factor: u128) -> Option<i128> {
    if num == 0 || factor == 0 {
        return Some(0);
    }
    if factor <= i128::MAX as u128 {
        return num.checked_mul(factor as i128);
    }
    if num == -1 && factor == 1u128 << 127 {
        return Some(i128::MIN);
    }
    None
}

/// Sum in `i128` when every product fits. `None` means the caller should use
/// the 256-bit path instead of reporting a false overflow.
fn try_narrow_sum(
    a: RatioParts,
    b: RatioParts,
    subtract: bool,
) -> Option<Result<RatioParts, MoneyError>> {
    let g = gcd_u128(a.denominator(), b.denominator());
    let b_reduced = b.denominator() / g;
    let a_reduced = a.denominator() / g;
    let left = mul_i128_u128(a.numerator(), b_reduced)?;
    let right = mul_i128_u128(b.numerator(), a_reduced)?;
    let num = if subtract {
        left.checked_sub(right)?
    } else {
        left.checked_add(right)?
    };
    let den = a.denominator().checked_mul(b_reduced)?;
    Some(normalize(num, den))
}

pub(crate) fn add_parts(a: RatioParts, b: RatioParts) -> Result<RatioParts, MoneyError> {
    if let Some(narrow) = try_narrow_sum(a, b, false) {
        return narrow;
    }
    // a/b + c/d = (a*(d/g) + c*(b/g)) / lcm(b, d), with g = gcd(b, d).
    // Wide path: `CheckedAdd` on `Ratio<i128>` false-overflows for representable
    // sums such as `MAX/2 + MAX/2`.
    let g = gcd_u128(a.denominator(), b.denominator());
    let b_reduced = b.denominator() / g;
    let a_reduced = a.denominator() / g;
    let left = mul_signed_u128(a.numerator(), b_reduced);
    let right = mul_signed_u128(b.numerator(), a_reduced);
    let num = add_signed(left, right)?;
    let den = mul_u128(a.denominator(), b_reduced);
    reduce(num, den)
}

pub(crate) fn sub_parts(a: RatioParts, b: RatioParts) -> Result<RatioParts, MoneyError> {
    if let Some(narrow) = try_narrow_sum(a, b, true) {
        return narrow;
    }
    let g = gcd_u128(a.denominator(), b.denominator());
    let b_reduced = b.denominator() / g;
    let a_reduced = a.denominator() / g;
    let left = mul_signed_u128(a.numerator(), b_reduced);
    let mut right = mul_signed_u128(b.numerator(), a_reduced);
    right.neg = !right.neg && !right.mag.is_zero();
    let num = add_signed(left, right)?;
    let den = mul_u128(a.denominator(), b_reduced);
    reduce(num, den)
}

pub(crate) fn neg_parts(a: RatioParts) -> Result<RatioParts, MoneyError> {
    let num = a.numerator();
    if num != i128::MIN {
        return Ok(RatioParts::new_reduced(-num, a.denominator()));
    }
    // `-(MIN / den) = 2^127 / den`. Reduce with a `u128` gcd; no product is wider
    // than the magnitude itself. `Neg` on `Ratio<i128>` would overflow on MIN.
    let mag = 1u128 << 127;
    let g = gcd_u128(mag, a.denominator());
    let numer = fit_i128_u128(false, mag / g)?;
    Ok(RatioParts::new_reduced(numer, a.denominator() / g))
}

/// Multiply `parts` by an unreduced signed factor `±num_mag/den`.
///
/// Uses `CheckedMul` after validating the factor into `Ratio<i128>`. Cross-cancel
/// before multiply avoids false intermediate overflow for representable products.
pub(crate) fn mul_parts_factor(
    parts: RatioParts,
    num_neg: bool,
    num_mag: u128,
    den: u128,
) -> Result<RatioParts, MoneyError> {
    if den == 0 {
        return Err(MoneyError::DivisionByZero);
    }
    if num_mag == 0 || parts.numerator() == 0 {
        return Ok(RatioParts::zero());
    }
    let factor_num = fit_i128_u128(num_neg, num_mag)?;
    let factor = normalize(factor_num, den)?;
    parts.checked_mul_ratio(factor)
}

fn trunc_quot(a: RatioParts, b: RatioParts) -> Result<i128, MoneyError> {
    if b.numerator() == 0 {
        return Err(MoneyError::DivisionByZero);
    }
    // |a/b| = |a.num| * b.den / (|b.num| * a.den), toward zero.
    let an = a.numerator().unsigned_abs();
    let bn = b.numerator().unsigned_abs();
    let neg = (a.numerator() < 0) ^ (b.numerator() < 0);
    if let (Some(numer), Some(denom)) = (
        an.checked_mul(b.denominator()),
        bn.checked_mul(a.denominator()),
    ) {
        if denom == 0 {
            return Err(MoneyError::DivisionByZero);
        }
        return fit_i128_u128(neg, numer / denom);
    }
    let numer = mul_u128(an, b.denominator());
    let denom = mul_u128(bn, a.denominator());
    let (q, _) = numer.div_rem(denom)?;
    crate::wide::fit_i128(neg, q)
}

pub(crate) fn rem_parts(a: RatioParts, b: RatioParts) -> Result<RatioParts, MoneyError> {
    let q = trunc_quot(a, b)?;
    let q_neg = q < 0;
    let q_mag = q.unsigned_abs();
    let product = mul_parts_factor(b, q_neg, q_mag, 1)?;
    sub_parts(a, product)
}

fn ratio_of(a: RatioParts, b: RatioParts) -> Result<RatioParts, MoneyError> {
    a.checked_div_ratio(b)
}

pub(crate) fn same_value(a: RatioParts, b: RatioParts) -> bool {
    let (n1, d1) = (a.numerator(), a.denominator());
    let (n2, d2) = (b.numerator(), b.denominator());
    if n1 == 0 && n2 == 0 {
        return true;
    }
    if (n1 < 0) != (n2 < 0) {
        return false;
    }
    cross_cmp(n1.unsigned_abs(), d1, n2.unsigned_abs(), d2) == Ordering::Equal
}

impl<C: CurrencyKind> Money<C, Ratio<i128>> {
    pub fn from_ratio(num: i128, den: u128) -> Result<Self, MoneyError> {
        normalize(num, den).map(Self::from_raw)
    }
    pub const fn parts(self) -> RatioParts {
        self.raw
    }
    pub fn checked_add(self, rhs: Self) -> Result<Self, MoneyError> {
        add_parts(self.raw, rhs.raw).map(Self::from_raw)
    }
    pub fn checked_sub(self, rhs: Self) -> Result<Self, MoneyError> {
        sub_parts(self.raw, rhs.raw).map(Self::from_raw)
    }
    pub fn checked_neg(self) -> Result<Self, MoneyError> {
        neg_parts(self.raw).map(Self::from_raw)
    }
    pub fn checked_rem(self, rhs: Self) -> Result<Self, MoneyError> {
        rem_parts(self.raw, rhs.raw).map(Self::from_raw)
    }
    pub fn checked_ratio(self, rhs: Self) -> Result<RatioParts, MoneyError> {
        ratio_of(self.raw, rhs.raw)
    }
    /// Empty input is zero in `C`.
    pub fn try_sum(iter: impl IntoIterator<Item = Self>) -> Result<Self, MoneyError> {
        let mut acc = Self::from_raw(RatioParts::zero());
        for item in iter {
            acc = acc.checked_add(item)?;
        }
        Ok(acc)
    }
    pub fn is_zero(self) -> bool {
        self.raw.numerator() == 0
    }
    pub fn is_positive(self) -> bool {
        self.raw.numerator() > 0
    }
    pub fn is_negative(self) -> bool {
        self.raw.numerator() < 0
    }
    pub fn signum(self) -> i8 {
        self.raw.numerator().signum() as i8
    }
    pub fn abs(self) -> Result<Self, MoneyError> {
        if self.raw.numerator() < 0 {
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
        S: ScalarFor<Ratio<i128>>,
    {
        S::mul(self.raw, scalar, round).map(Self::from_raw)
    }
    pub fn checked_div<S>(self, scalar: S, round: Round) -> Result<Self, MoneyError>
    where
        S: ScalarFor<Ratio<i128>>,
    {
        S::div(self.raw, scalar, round).map(Self::from_raw)
    }
    /// [`Self::checked_mul`] with [`Round::Unnecessary`].
    pub fn checked_mul_exact<S>(self, scalar: S) -> Result<Self, MoneyError>
    where
        S: ScalarFor<Ratio<i128>>,
    {
        self.checked_mul(scalar, Round::Unnecessary)
    }
}

impl<C: StaticCurrency> fmt::Display for Money<C, Ratio<i128>> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(C::INFO.code())?;
        f.write_str(" ")?;
        write!(f, "{}/{}", self.raw.numerator(), self.raw.denominator())
    }
}

impl<'a> AnyMoney<'a, Ratio<i128>> {
    fn same(&self, other: &AnyMoney<'_, Ratio<i128>>) -> Result<(), MoneyError> {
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
    pub fn checked_add(&self, rhs: &AnyMoney<'_, Ratio<i128>>) -> Result<Self, MoneyError> {
        self.same(rhs)?;
        add_parts(self.raw, rhs.raw).map(|raw| Self {
            currency: self.currency,
            raw,
        })
    }
    pub fn checked_sub(&self, rhs: &AnyMoney<'_, Ratio<i128>>) -> Result<Self, MoneyError> {
        self.same(rhs)?;
        sub_parts(self.raw, rhs.raw).map(|raw| Self {
            currency: self.currency,
            raw,
        })
    }
    pub fn checked_mul<S: ScalarFor<Ratio<i128>>>(
        &self,
        scalar: S,
        round: Round,
    ) -> Result<Self, MoneyError> {
        S::mul(self.raw, scalar, round).map(|raw| Self {
            currency: self.currency,
            raw,
        })
    }
    pub fn checked_div<S: ScalarFor<Ratio<i128>>>(
        &self,
        scalar: S,
        round: Round,
    ) -> Result<Self, MoneyError> {
        S::div(self.raw, scalar, round).map(|raw| Self {
            currency: self.currency,
            raw,
        })
    }
    pub fn checked_mul_exact<S: ScalarFor<Ratio<i128>>>(
        &self,
        scalar: S,
    ) -> Result<Self, MoneyError> {
        self.checked_mul(scalar, Round::Unnecessary)
    }
    pub fn checked_ratio(&self, rhs: &AnyMoney<'_, Ratio<i128>>) -> Result<RatioParts, MoneyError> {
        self.same(rhs)?;
        ratio_of(self.raw, rhs.raw)
    }
    pub fn checked_rem(&self, rhs: &AnyMoney<'_, Ratio<i128>>) -> Result<Self, MoneyError> {
        self.same(rhs)?;
        rem_parts(self.raw, rhs.raw).map(|raw| Self {
            currency: self.currency,
            raw,
        })
    }

    /// Every item must match `currency`. An empty iterator is zero in that currency.
    pub fn checked_sum<'b>(
        currency: crate::currency::Currency<'a>,
        iter: impl IntoIterator<Item = AnyMoney<'b, Ratio<i128>>>,
    ) -> Result<Self, MoneyError> {
        let mut acc = RatioParts::zero();
        for item in iter {
            if item.currency != currency {
                return Err(MoneyError::CurrencyMismatch);
            }
            acc = add_parts(acc, item.raw)?;
        }
        Ok(Self { currency, raw: acc })
    }
}

impl fmt::Display for AnyMoney<'_, Ratio<i128>> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.currency.code())?;
        f.write_str(" ")?;
        write!(f, "{}/{}", self.raw.numerator(), self.raw.denominator())
    }
}

impl<C: CurrencyKind> Add for Money<C, Ratio<i128>> {
    type Output = Self;
    fn add(self, rhs: Self) -> Self {
        self.checked_add(rhs).expect("money addition overflowed")
    }
}

impl<C: CurrencyKind> Sub for Money<C, Ratio<i128>> {
    type Output = Self;
    fn sub(self, rhs: Self) -> Self {
        self.checked_sub(rhs).expect("money subtraction overflowed")
    }
}

impl<C: CurrencyKind> Neg for Money<C, Ratio<i128>> {
    type Output = Self;
    fn neg(self) -> Self {
        self.checked_neg().expect("money negation overflowed")
    }
}

impl<C: CurrencyKind> Div for Money<C, Ratio<i128>> {
    type Output = RatioParts;
    fn div(self, rhs: Self) -> RatioParts {
        self.checked_ratio(rhs).expect("money division failed")
    }
}

impl<C: CurrencyKind> Mul<i64> for Money<C, Ratio<i128>> {
    type Output = Self;
    fn mul(self, rhs: i64) -> Self {
        self.checked_mul_exact(rhs)
            .expect("money multiplication overflowed")
    }
}

impl<C: CurrencyKind> Mul<Money<C, Ratio<i128>>> for i64 {
    type Output = Money<C, Ratio<i128>>;
    fn mul(self, rhs: Money<C, Ratio<i128>>) -> Money<C, Ratio<i128>> {
        rhs.checked_mul_exact(self)
            .expect("money multiplication overflowed")
    }
}

impl<C: CurrencyKind> Mul<RatioParts> for Money<C, Ratio<i128>> {
    type Output = Self;
    fn mul(self, rhs: RatioParts) -> Self {
        self.checked_mul_exact(rhs)
            .expect("money multiplication overflowed")
    }
}

impl<C: CurrencyKind> Mul<Money<C, Ratio<i128>>> for RatioParts {
    type Output = Money<C, Ratio<i128>>;
    fn mul(self, rhs: Money<C, Ratio<i128>>) -> Money<C, Ratio<i128>> {
        rhs.checked_mul_exact(self)
            .expect("money multiplication overflowed")
    }
}

#[cfg(feature = "decimal")]
impl<C: CurrencyKind> Mul<rust_decimal::Decimal> for Money<C, Ratio<i128>> {
    type Output = Self;
    fn mul(self, rhs: rust_decimal::Decimal) -> Self {
        self.checked_mul_exact(rhs)
            .expect("money multiplication overflowed")
    }
}

#[cfg(feature = "decimal")]
impl<C: CurrencyKind> Mul<Money<C, Ratio<i128>>> for rust_decimal::Decimal {
    type Output = Money<C, Ratio<i128>>;
    fn mul(self, rhs: Money<C, Ratio<i128>>) -> Money<C, Ratio<i128>> {
        rhs.checked_mul_exact(self)
            .expect("money multiplication overflowed")
    }
}

impl<C: StaticCurrency> Money<C, Ratio<i128>> {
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

    pub fn to_ratio(self) -> Result<Money<C, Ratio<i128>>, MoneyError> {
        let parts = normalize(self.raw.numerator(), self.raw.denominator())?;
        Ok(Money::from_raw(parts))
    }

    #[cfg(feature = "decimal")]
    pub fn to_dec(self, round: Round) -> Result<Money<C, crate::store::Dec>, MoneyError> {
        let raw = crate::store::decimal::decimal_from_ratio(self.raw, C::INFO.scale(), round)?;
        Ok(Money::from_raw(raw))
    }

    pub fn checked_eq_value(self, other: Money<C, Ratio<i128>>) -> Result<bool, MoneyError> {
        let left = self.to_ratio()?;
        Ok(same_value(left.parts(), other.parts()))
    }
}

impl<'a> AnyMoney<'a, Ratio<i128>> {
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

    pub fn to_ratio(&self) -> Result<AnyMoney<'a, Ratio<i128>>, MoneyError> {
        let parts = normalize(self.raw.numerator(), self.raw.denominator())?;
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
    use num_traits::CheckedAdd;

    #[test]
    fn reduces_and_rejects_zero() {
        let f = RatioParts::new(875, 10_000).unwrap();
        assert_eq!(f.numerator(), 7);
        assert_eq!(f.denominator(), 80);
        assert_eq!(RatioParts::new(1, 0), Err(MoneyError::InvalidFraction));
        assert_eq!(RatioParts::new(0, 5).unwrap().denominator(), 1);
        assert_eq!(RatioParts::new(-2, 4).unwrap().numerator(), -1);
    }

    #[test]
    fn reduces_before_denominator_bound_check() {
        let f = RatioParts::new(i128::MIN, 1u128 << 127).unwrap();
        assert_eq!(f.numerator(), -1);
        assert_eq!(f.denominator(), 1);
        assert_eq!(RatioParts::new(1, 1u128 << 127), Err(MoneyError::Overflow));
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
    fn adds_exactly() {
        let a = normalize(1, 2).unwrap();
        let b = normalize(1, 3).unwrap();
        let sum = add_parts(a, b).unwrap();
        assert_eq!(sum.numerator(), 5);
        assert_eq!(sum.denominator(), 6);
    }

    #[test]
    fn wide_sum_reduces_after_the_numerator_overflows_i128() {
        let half = normalize(i128::MAX, 2).unwrap();
        // Documents that num-rational CheckedAdd false-overflows here.
        assert!(half.inner.checked_add(&half.inner).is_none());
        let sum = add_parts(half, half).unwrap();
        assert_eq!(sum.numerator(), i128::MAX);
        assert_eq!(sum.denominator(), 1);
        let zero = sub_parts(half, half).unwrap();
        assert_eq!(zero.numerator(), 0);
    }

    #[test]
    fn negation_and_subtraction_of_min_reduce() {
        let min_half = normalize(i128::MIN, 2).unwrap();
        let flipped = neg_parts(min_half).unwrap();
        assert_eq!(flipped.numerator(), 1i128 << 126);
        assert_eq!(flipped.denominator(), 1);
        let zero = sub_parts(min_half, min_half).unwrap();
        assert_eq!(zero.numerator(), 0);
    }
}
