//! Exact rational in major units. Thirty-two bytes, reduced, denominator positive.

use core::cmp::Ordering;
use core::fmt;
use core::hash::{Hash, Hasher};
use core::marker::PhantomData;
use core::ops::{Add, Div, Mul, Neg, Sub};

use super::sealed::Sealed;
use super::{Fixed, Minor, Store};
use crate::currency::{CurrencyKind, StaticCurrency};
use crate::error::MoneyError;
use crate::fraction::Fraction;
use crate::money::{AnyMoney, Money};
use crate::round::{Round, fit_i128_u128};
use crate::scalar::{Factor, ScalarFor};
use crate::wide::{U256, cross_cmp, gcd_u128, gcd_u256, mul_u128};

/// Exact rational store. `I` is `i128` in v1.
#[derive(Copy, Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct Ratio<I> {
    _i: PhantomData<fn() -> I>,
}

/// Reduced `num/den` in major units. `den` is always positive.
#[derive(Copy, Clone, Debug)]
pub struct RatioParts {
    num: i128,
    den: u128,
}

impl RatioParts {
    pub(crate) const fn new_reduced(num: i128, den: u128) -> Self {
        Self { num, den }
    }

    pub const fn numerator(self) -> i128 {
        self.num
    }

    pub const fn denominator(self) -> u128 {
        self.den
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
        self.num.hash(state);
        self.den.hash(state);
    }
}

impl PartialOrd for RatioParts {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for RatioParts {
    fn cmp(&self, other: &Self) -> Ordering {
        match (self.num.signum(), other.num.signum()) {
            (0, 0) => Ordering::Equal,
            (1 | 0, -1) => Ordering::Greater,
            (-1, 1 | 0) => Ordering::Less,
            (sign, _) => {
                let ord = cross_cmp(
                    self.num.unsigned_abs(),
                    self.den,
                    other.num.unsigned_abs(),
                    other.den,
                );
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
        return Ok(RatioParts { num: 0, den: 1 });
    }
    let g = gcd_u256(num.mag, den)?;
    let (num_q, _) = num.mag.div_rem(g)?;
    let (den_q, _) = den.div_rem(g)?;
    if den_q.is_zero() {
        return Err(MoneyError::DivisionByZero);
    }
    let numerator = crate::wide::fit_i128(num.neg, num_q)?;
    if den_q.hi != 0 {
        return Err(MoneyError::Overflow);
    }
    Ok(RatioParts {
        num: numerator,
        den: den_q.lo,
    })
}

pub(crate) fn normalize(num: i128, den: u128) -> Result<RatioParts, MoneyError> {
    if den == 0 {
        return Err(MoneyError::InvalidFraction);
    }
    let fraction = Fraction::new(num, den)?;
    Ok(RatioParts {
        num: fraction.numerator(),
        den: fraction.denominator(),
    })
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
    let g = gcd_u128(a.den, b.den);
    let b_reduced = b.den / g;
    let a_reduced = a.den / g;
    let left = mul_i128_u128(a.num, b_reduced)?;
    let right = mul_i128_u128(b.num, a_reduced)?;
    let num = if subtract {
        left.checked_sub(right)?
    } else {
        left.checked_add(right)?
    };
    let den = a.den.checked_mul(b_reduced)?;
    Some(normalize(num, den))
}

fn normalize_mag(neg: bool, num: u128, den: u128) -> Result<RatioParts, MoneyError> {
    if den == 0 {
        return Err(MoneyError::DivisionByZero);
    }
    if num == 0 {
        return Ok(RatioParts { num: 0, den: 1 });
    }
    let g = gcd_u128(num, den);
    Ok(RatioParts {
        num: fit_i128_u128(neg, num / g)?,
        den: den / g,
    })
}

pub(crate) fn add_parts(a: RatioParts, b: RatioParts) -> Result<RatioParts, MoneyError> {
    if let Some(narrow) = try_narrow_sum(a, b, false) {
        return narrow;
    }
    // a/b + c/d = (a*(d/g) + c*(b/g)) / lcm(b, d), with g = gcd(b, d).
    let g = gcd_u128(a.den, b.den);
    let b_reduced = b.den / g;
    let a_reduced = a.den / g;
    let left = mul_signed_u128(a.num, b_reduced);
    let right = mul_signed_u128(b.num, a_reduced);
    let num = add_signed(left, right)?;
    let den = mul_u128(a.den, b_reduced);
    reduce(num, den)
}

pub(crate) fn sub_parts(a: RatioParts, b: RatioParts) -> Result<RatioParts, MoneyError> {
    if let Some(narrow) = try_narrow_sum(a, b, true) {
        return narrow;
    }
    let flipped = RatioParts {
        num: b.num,
        den: b.den,
    };
    // Subtract by adding the negation without `checked_neg` on `i128::MIN`.
    let g = gcd_u128(a.den, flipped.den);
    let b_reduced = flipped.den / g;
    let a_reduced = a.den / g;
    let left = mul_signed_u128(a.num, b_reduced);
    let mut right = mul_signed_u128(flipped.num, a_reduced);
    right.neg = !right.neg && !right.mag.is_zero();
    let num = add_signed(left, right)?;
    let den = mul_u128(a.den, b_reduced);
    reduce(num, den)
}

pub(crate) fn neg_parts(a: RatioParts) -> Result<RatioParts, MoneyError> {
    if a.num != i128::MIN {
        return Ok(RatioParts {
            num: -a.num,
            den: a.den,
        });
    }
    // `-(MIN / den) = 2^127 / den`. Reduce with a `u128` gcd; no product is wider
    // than the magnitude itself.
    let mag = 1u128 << 127;
    let g = gcd_u128(mag, a.den);
    let numer = fit_i128_u128(false, mag / g)?;
    Ok(RatioParts {
        num: numer,
        den: a.den / g,
    })
}

pub(crate) fn mul_parts_factor(
    parts: RatioParts,
    num_neg: bool,
    num_mag: u128,
    den: u128,
) -> Result<RatioParts, MoneyError> {
    if den == 0 {
        return Err(MoneyError::DivisionByZero);
    }
    if num_mag == 0 || parts.num == 0 {
        return Ok(RatioParts { num: 0, den: 1 });
    }
    // Cancel before multiplying so a reducible product is not rejected.
    let mut n1 = parts.num.unsigned_abs();
    let mut n2 = num_mag;
    let mut d1 = parts.den;
    let mut d2 = den;
    let g = gcd_u128(n1, d1);
    n1 /= g;
    d1 /= g;
    let g = gcd_u128(n1, d2);
    n1 /= g;
    d2 /= g;
    let g = gcd_u128(n2, d1);
    n2 /= g;
    d1 /= g;
    let g = gcd_u128(n2, d2);
    n2 /= g;
    d2 /= g;
    let neg = (parts.num < 0) ^ num_neg;
    if let (Some(num), Some(den)) = (n1.checked_mul(n2), d1.checked_mul(d2)) {
        return normalize_mag(neg, num, den);
    }
    reduce(
        Signed {
            neg,
            mag: mul_u128(n1, n2),
        },
        mul_u128(d1, d2),
    )
}

fn trunc_quot(a: RatioParts, b: RatioParts) -> Result<i128, MoneyError> {
    if b.num == 0 {
        return Err(MoneyError::DivisionByZero);
    }
    // |a/b| = |a.num| * b.den / (|b.num| * a.den), toward zero.
    let an = a.num.unsigned_abs();
    let bn = b.num.unsigned_abs();
    let neg = (a.num < 0) ^ (b.num < 0);
    if let (Some(numer), Some(denom)) = (an.checked_mul(b.den), bn.checked_mul(a.den)) {
        if denom == 0 {
            return Err(MoneyError::DivisionByZero);
        }
        return fit_i128_u128(neg, numer / denom);
    }
    let numer = mul_u128(an, b.den);
    let denom = mul_u128(bn, a.den);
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

fn ratio_of(a: RatioParts, b: RatioParts) -> Result<Fraction, MoneyError> {
    if b.num == 0 {
        return Err(MoneyError::DivisionByZero);
    }
    // (a/b) = (a.num * b.den) / (a.den * b.num)
    let neg = (a.num < 0) ^ (b.num < 0);
    let num_abs = a.num.unsigned_abs();
    let den_abs = b.num.unsigned_abs();
    let reduced =
        if let (Some(num), Some(den)) = (num_abs.checked_mul(b.den), a.den.checked_mul(den_abs)) {
            normalize_mag(neg, num, den)?
        } else {
            reduce(
                Signed {
                    neg,
                    mag: mul_u128(num_abs, b.den),
                },
                mul_u128(a.den, den_abs),
            )?
        };
    Ok(Fraction::from_reduced(reduced.num, reduced.den))
}

pub(crate) fn apply_factor(
    raw: RatioParts,
    factor: Factor,
    round: Round,
    div: bool,
) -> Result<RatioParts, MoneyError> {
    match factor {
        Factor::Ratio { neg, mag, den } => {
            // Exact on the reduced fraction. `round` applies when casting onto a
            // lattice; an unrepresentable product is `Overflow` for every mode.
            let _ = round;
            if div {
                if mag == 0 {
                    return Err(MoneyError::DivisionByZero);
                }
                // (n/d) / (mag/den) = (n*den) / (d*mag)
                mul_parts_factor(raw, neg, den, mag)
            } else {
                mul_parts_factor(raw, neg, mag, den)
            }
        }
        #[cfg(feature = "approx")]
        Factor::Approx(value) => crate::approx::apply_f64_ratio(raw, value, round, div),
    }
}

pub(crate) fn same_value(a: RatioParts, b: RatioParts) -> bool {
    let (n1, d1) = (a.num, a.den);
    let (n2, d2) = (b.num, b.den);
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
    pub fn checked_ratio(self, rhs: Self) -> Result<Fraction, MoneyError> {
        ratio_of(self.raw, rhs.raw)
    }
    /// Empty input is zero in `C`.
    pub fn try_sum(iter: impl IntoIterator<Item = Self>) -> Result<Self, MoneyError> {
        let mut acc = Self::from_raw(RatioParts { num: 0, den: 1 });
        for item in iter {
            acc = acc.checked_add(item)?;
        }
        Ok(acc)
    }
    pub fn is_zero(self) -> bool {
        self.raw.num == 0
    }
    pub fn is_positive(self) -> bool {
        self.raw.num > 0
    }
    pub fn is_negative(self) -> bool {
        self.raw.num < 0
    }
    pub fn signum(self) -> i8 {
        self.raw.num.signum() as i8
    }
    pub fn abs(self) -> Result<Self, MoneyError> {
        if self.raw.num < 0 {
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
        apply_factor(self.raw, scalar.factor()?, round, false).map(Self::from_raw)
    }
    pub fn checked_div<S>(self, scalar: S, round: Round) -> Result<Self, MoneyError>
    where
        S: ScalarFor<Ratio<i128>>,
    {
        apply_factor(self.raw, scalar.factor()?, round, true).map(Self::from_raw)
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
        write!(f, "{}/{}", self.raw.num, self.raw.den)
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
        apply_factor(self.raw, scalar.factor()?, round, false).map(|raw| Self {
            currency: self.currency,
            raw,
        })
    }
    pub fn checked_div<S: ScalarFor<Ratio<i128>>>(
        &self,
        scalar: S,
        round: Round,
    ) -> Result<Self, MoneyError> {
        apply_factor(self.raw, scalar.factor()?, round, true).map(|raw| Self {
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
    pub fn checked_ratio(&self, rhs: &AnyMoney<'_, Ratio<i128>>) -> Result<Fraction, MoneyError> {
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
        let mut acc = RatioParts { num: 0, den: 1 };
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
        write!(f, "{}/{}", self.raw.num, self.raw.den)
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
    type Output = Fraction;
    fn div(self, rhs: Self) -> Fraction {
        self.checked_ratio(rhs).expect("money division failed")
    }
}

impl<C: CurrencyKind> Mul<i8> for Money<C, Ratio<i128>> {
    type Output = Self;
    fn mul(self, rhs: i8) -> Self {
        self.checked_mul_exact(rhs)
            .expect("money multiplication overflowed")
    }
}

impl<C: CurrencyKind> Mul<Money<C, Ratio<i128>>> for i8 {
    type Output = Money<C, Ratio<i128>>;
    fn mul(self, rhs: Money<C, Ratio<i128>>) -> Money<C, Ratio<i128>> {
        rhs.checked_mul_exact(self)
            .expect("money multiplication overflowed")
    }
}

impl<C: CurrencyKind> Mul<i16> for Money<C, Ratio<i128>> {
    type Output = Self;
    fn mul(self, rhs: i16) -> Self {
        self.checked_mul_exact(rhs)
            .expect("money multiplication overflowed")
    }
}

impl<C: CurrencyKind> Mul<Money<C, Ratio<i128>>> for i16 {
    type Output = Money<C, Ratio<i128>>;
    fn mul(self, rhs: Money<C, Ratio<i128>>) -> Money<C, Ratio<i128>> {
        rhs.checked_mul_exact(self)
            .expect("money multiplication overflowed")
    }
}

impl<C: CurrencyKind> Mul<i32> for Money<C, Ratio<i128>> {
    type Output = Self;
    fn mul(self, rhs: i32) -> Self {
        self.checked_mul_exact(rhs)
            .expect("money multiplication overflowed")
    }
}

impl<C: CurrencyKind> Mul<Money<C, Ratio<i128>>> for i32 {
    type Output = Money<C, Ratio<i128>>;
    fn mul(self, rhs: Money<C, Ratio<i128>>) -> Money<C, Ratio<i128>> {
        rhs.checked_mul_exact(self)
            .expect("money multiplication overflowed")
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

impl<C: CurrencyKind> Mul<i128> for Money<C, Ratio<i128>> {
    type Output = Self;
    fn mul(self, rhs: i128) -> Self {
        self.checked_mul_exact(rhs)
            .expect("money multiplication overflowed")
    }
}

impl<C: CurrencyKind> Mul<Money<C, Ratio<i128>>> for i128 {
    type Output = Money<C, Ratio<i128>>;
    fn mul(self, rhs: Money<C, Ratio<i128>>) -> Money<C, Ratio<i128>> {
        rhs.checked_mul_exact(self)
            .expect("money multiplication overflowed")
    }
}

impl<C: CurrencyKind> Mul<isize> for Money<C, Ratio<i128>> {
    type Output = Self;
    fn mul(self, rhs: isize) -> Self {
        self.checked_mul_exact(rhs)
            .expect("money multiplication overflowed")
    }
}

impl<C: CurrencyKind> Mul<Money<C, Ratio<i128>>> for isize {
    type Output = Money<C, Ratio<i128>>;
    fn mul(self, rhs: Money<C, Ratio<i128>>) -> Money<C, Ratio<i128>> {
        rhs.checked_mul_exact(self)
            .expect("money multiplication overflowed")
    }
}

impl<C: CurrencyKind> Mul<u8> for Money<C, Ratio<i128>> {
    type Output = Self;
    fn mul(self, rhs: u8) -> Self {
        self.checked_mul_exact(rhs)
            .expect("money multiplication overflowed")
    }
}

impl<C: CurrencyKind> Mul<Money<C, Ratio<i128>>> for u8 {
    type Output = Money<C, Ratio<i128>>;
    fn mul(self, rhs: Money<C, Ratio<i128>>) -> Money<C, Ratio<i128>> {
        rhs.checked_mul_exact(self)
            .expect("money multiplication overflowed")
    }
}

impl<C: CurrencyKind> Mul<u16> for Money<C, Ratio<i128>> {
    type Output = Self;
    fn mul(self, rhs: u16) -> Self {
        self.checked_mul_exact(rhs)
            .expect("money multiplication overflowed")
    }
}

impl<C: CurrencyKind> Mul<Money<C, Ratio<i128>>> for u16 {
    type Output = Money<C, Ratio<i128>>;
    fn mul(self, rhs: Money<C, Ratio<i128>>) -> Money<C, Ratio<i128>> {
        rhs.checked_mul_exact(self)
            .expect("money multiplication overflowed")
    }
}

impl<C: CurrencyKind> Mul<u32> for Money<C, Ratio<i128>> {
    type Output = Self;
    fn mul(self, rhs: u32) -> Self {
        self.checked_mul_exact(rhs)
            .expect("money multiplication overflowed")
    }
}

impl<C: CurrencyKind> Mul<Money<C, Ratio<i128>>> for u32 {
    type Output = Money<C, Ratio<i128>>;
    fn mul(self, rhs: Money<C, Ratio<i128>>) -> Money<C, Ratio<i128>> {
        rhs.checked_mul_exact(self)
            .expect("money multiplication overflowed")
    }
}

impl<C: CurrencyKind> Mul<u64> for Money<C, Ratio<i128>> {
    type Output = Self;
    fn mul(self, rhs: u64) -> Self {
        self.checked_mul_exact(rhs)
            .expect("money multiplication overflowed")
    }
}

impl<C: CurrencyKind> Mul<Money<C, Ratio<i128>>> for u64 {
    type Output = Money<C, Ratio<i128>>;
    fn mul(self, rhs: Money<C, Ratio<i128>>) -> Money<C, Ratio<i128>> {
        rhs.checked_mul_exact(self)
            .expect("money multiplication overflowed")
    }
}

impl<C: CurrencyKind> Mul<u128> for Money<C, Ratio<i128>> {
    type Output = Self;
    fn mul(self, rhs: u128) -> Self {
        self.checked_mul_exact(rhs)
            .expect("money multiplication overflowed")
    }
}

impl<C: CurrencyKind> Mul<Money<C, Ratio<i128>>> for u128 {
    type Output = Money<C, Ratio<i128>>;
    fn mul(self, rhs: Money<C, Ratio<i128>>) -> Money<C, Ratio<i128>> {
        rhs.checked_mul_exact(self)
            .expect("money multiplication overflowed")
    }
}

impl<C: CurrencyKind> Mul<usize> for Money<C, Ratio<i128>> {
    type Output = Self;
    fn mul(self, rhs: usize) -> Self {
        self.checked_mul_exact(rhs)
            .expect("money multiplication overflowed")
    }
}

impl<C: CurrencyKind> Mul<Money<C, Ratio<i128>>> for usize {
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
        let parts = normalize(self.raw.num, self.raw.den)?;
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
        let parts = normalize(self.raw.num, self.raw.den)?;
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
