//! Exact signed rationals. [`Ratio`] is the canonical reduced `i128` / `u128` pair.
//!
//! [`Display`](core::fmt::Display) is the stable canonical form (`"-3/2"`, `"0/1"`).
//! [`FromStr`](core::str::FromStr) accepts a wider grammar and always reduces
//! (see its documentation). [`Debug`](core::fmt::Debug) is for debugging, like
//! [`Money`](crate::Money).

use core::cmp::Ordering;
use core::convert::TryFrom;
use core::fmt;
use core::hash::Hash;
use core::ops::{Add, AddAssign, Div, DivAssign, Mul, MulAssign, Neg, Sub, SubAssign};
use core::str::FromStr;

use crate::error::MoneyError;
use crate::math::{I256, fit_i128_u128, gcd_u128, mul_u128};

/// A reduced signed rational: `numer / denom` with `denom >= 1`.
///
/// Parse text with [`FromStr`](core::str::FromStr). That input grammar is
/// separate from [`Display`](core::fmt::Display): unreduced fractions, leading
/// zeros, bare integers, and signed denominators are accepted on parse but do
/// not appear in display output.
#[derive(Copy, Clone, Eq, PartialEq, Hash)]
pub struct Ratio {
    numer: i128,
    denom: u128,
}

impl Ratio {
    /// Zero: `0/1`.
    pub const ZERO: Self = Self { numer: 0, denom: 1 };

    /// One: `1/1`.
    pub const ONE: Self = Self { numer: 1, denom: 1 };

    /// Builds a reduced ratio, or returns an error.
    ///
    /// `numer == 0` yields [`Self::ZERO`], even when `denom < 0`.
    ///
    /// # Errors
    ///
    /// - [`MoneyError::DivisionByZero`]: `denom == 0`.
    /// - [`MoneyError::Overflow`]: the reduced positive numerator has magnitude `2^127`.
    pub const fn try_new(numer: i128, denom: i128) -> Result<Self, MoneyError> {
        if denom == 0 {
            return Err(MoneyError::DivisionByZero);
        }
        if numer == 0 {
            return Ok(Self::ZERO);
        }
        let neg = (numer < 0) ^ (denom < 0);
        let numer_mag = numer.unsigned_abs();
        let denom_mag = denom.unsigned_abs();
        Self::from_reduced_parts(neg, numer_mag, denom_mag)
    }

    /// Builds a reduced ratio from a signed numerator and a `u128` denominator.
    ///
    /// Lossless when the denominator is already non-negative and does not need
    /// to pass through `i128` (for example `2^127`). `numer == 0` yields
    /// [`Self::ZERO`].
    ///
    /// # Errors
    ///
    /// - [`MoneyError::DivisionByZero`]: `denom == 0`.
    /// - [`MoneyError::Overflow`]: the reduced positive numerator has magnitude `2^127`.
    pub const fn try_from_parts(numer: i128, denom: u128) -> Result<Self, MoneyError> {
        if denom == 0 {
            return Err(MoneyError::DivisionByZero);
        }
        if numer == 0 {
            return Ok(Self::ZERO);
        }
        let neg = numer < 0;
        let numer_mag = numer.unsigned_abs();
        Self::from_reduced_parts(neg, numer_mag, denom)
    }

    /// Builds a reduced ratio.
    ///
    /// # Panics
    ///
    /// Panics with `"division by zero"` on [`MoneyError::DivisionByZero`] and
    /// `"ratio overflowed"` on [`MoneyError::Overflow`].
    #[must_use]
    pub const fn new(numer: i128, denom: i128) -> Self {
        match Self::try_new(numer, denom) {
            Ok(value) => value,
            Err(MoneyError::DivisionByZero) => panic!("division by zero"),
            Err(MoneyError::Overflow) => panic!("ratio overflowed"),
            Err(_) => panic!("ratio overflowed"),
        }
    }

    pub(crate) const fn from_reduced_parts(
        neg: bool,
        mut numer_mag: u128,
        mut denom_mag: u128,
    ) -> Result<Self, MoneyError> {
        let g = gcd_u128(numer_mag, denom_mag);
        numer_mag /= g;
        denom_mag /= g;
        if !neg && numer_mag == 1u128 << 127 {
            return Err(MoneyError::Overflow);
        }
        match fit_i128_u128(neg, numer_mag) {
            Ok(numer) => Ok(Self {
                numer,
                denom: denom_mag,
            }),
            Err(error) => Err(error),
        }
    }

    /// The reduced signed numerator.
    #[must_use]
    pub const fn numer(self) -> i128 {
        self.numer
    }

    /// The reduced denominator (always at least `1`).
    #[must_use]
    pub const fn denom(self) -> u128 {
        self.denom
    }

    /// Reports whether this ratio is zero.
    #[must_use]
    pub const fn is_zero(self) -> bool {
        self.numer == 0
    }

    /// Reports whether this ratio is greater than zero.
    #[must_use]
    pub const fn is_positive(self) -> bool {
        self.numer > 0
    }

    /// Reports whether this ratio is less than zero.
    #[must_use]
    pub const fn is_negative(self) -> bool {
        self.numer < 0
    }

    /// Returns `-1`, `0`, or `1` according to the sign of this ratio.
    #[must_use]
    pub const fn signum(self) -> i8 {
        self.numer.signum() as i8
    }

    /// Negates this ratio.
    ///
    /// [`Self::ZERO`] stays zero.
    ///
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] when the negated numerator would not fit in
    /// `i128`, including `i128::MIN / d` when `d` is odd.
    pub fn checked_neg(self) -> Result<Self, MoneyError> {
        if self.is_zero() {
            return Ok(Self::ZERO);
        }
        let mag = self.numer.unsigned_abs();
        let neg = self.numer > 0;
        fit_i128_u128(neg, mag).map(|numer| Self {
            numer,
            denom: self.denom,
        })
    }

    /// Absolute value.
    ///
    /// Non-negative ratios are returned unchanged.
    ///
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] when the magnitude would not fit as a
    /// non-negative `i128` numerator, including `i128::MIN / d` when `d` is odd.
    pub fn checked_abs(self) -> Result<Self, MoneyError> {
        if self.numer >= 0 {
            return Ok(self);
        }
        fit_i128_u128(false, self.numer.unsigned_abs()).map(|numer| Self {
            numer,
            denom: self.denom,
        })
    }

    /// Multiplicative inverse.
    ///
    /// # Errors
    ///
    /// Returns [`MoneyError::DivisionByZero`] when this ratio is zero, and
    /// [`MoneyError::Overflow`] when the reciprocal does not reduce into
    /// `(i128, u128)` (for example `1 / 2^127`).
    pub fn checked_recip(self) -> Result<Self, MoneyError> {
        if self.is_zero() {
            return Err(MoneyError::DivisionByZero);
        }
        let neg = self.numer < 0;
        Self::from_reduced_parts(neg, self.denom, self.numer.unsigned_abs())
    }

    /// Exact sum.
    ///
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] when the reduced sum does not fit in
    /// `i128` / `u128`.
    pub fn checked_add(self, rhs: Self) -> Result<Self, MoneyError> {
        self.checked_add_sub(rhs, false)
    }

    /// Exact difference.
    ///
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] when the reduced difference does not fit in
    /// `i128` / `u128`, including negation overflow when subtracting from zero.
    pub fn checked_sub(self, rhs: Self) -> Result<Self, MoneyError> {
        self.checked_add_sub(rhs, true)
    }

    /// Exact product.
    ///
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] when the reduced product does not fit in
    /// `i128` / `u128`.
    pub fn checked_mul(self, rhs: Self) -> Result<Self, MoneyError> {
        if self.is_zero() || rhs.is_zero() {
            return Ok(Self::ZERO);
        }
        let neg = (self.numer < 0) ^ (rhs.numer < 0);
        let n1 = self.numer.unsigned_abs();
        let n2 = rhs.numer.unsigned_abs();
        let g1 = gcd_u128(n1, rhs.denom);
        let g2 = gcd_u128(n2, self.denom);
        let numer_mag = (n1 / g1).checked_mul(n2 / g2).ok_or(MoneyError::Overflow)?;
        let denom_mag = (self.denom / g2)
            .checked_mul(rhs.denom / g1)
            .ok_or(MoneyError::Overflow)?;
        Self::from_reduced_parts(neg, numer_mag, denom_mag)
    }

    /// Exact quotient.
    ///
    /// [`Self::ZERO`] divided by a non-zero ratio is [`Self::ZERO`].
    ///
    /// # Errors
    ///
    /// Returns [`MoneyError::DivisionByZero`] when `rhs` is zero, and
    /// [`MoneyError::Overflow`] when the reduced quotient does not fit in
    /// `i128` / `u128`.
    pub fn checked_div(self, rhs: Self) -> Result<Self, MoneyError> {
        if rhs.is_zero() {
            return Err(MoneyError::DivisionByZero);
        }
        if self.is_zero() {
            return Ok(Self::ZERO);
        }
        let neg = (self.numer < 0) ^ (rhs.numer < 0);
        let n1 = self.numer.unsigned_abs();
        let n2 = rhs.numer.unsigned_abs();
        let g1 = gcd_u128(n1, n2);
        let g2 = gcd_u128(self.denom, rhs.denom);
        let numer_mag = (n1 / g1)
            .checked_mul(rhs.denom / g2)
            .ok_or(MoneyError::Overflow)?;
        let denom_mag = (self.denom / g2)
            .checked_mul(n2 / g1)
            .ok_or(MoneyError::Overflow)?;
        Self::from_reduced_parts(neg, numer_mag, denom_mag)
    }

    fn checked_add_sub(self, rhs: Self, subtract: bool) -> Result<Self, MoneyError> {
        if rhs.is_zero() {
            return Ok(self);
        }
        if self.is_zero() {
            return if subtract { rhs.checked_neg() } else { Ok(rhs) };
        }
        let g = gcd_u128(self.denom, rhs.denom);
        let d1p = self.denom / g;
        let d2p = rhs.denom / g;
        let t1 = I256::from_i128_mul_u128(self.numer, d2p);
        let t2 = I256::from_i128_mul_u128(rhs.numer, d1p);
        let sum = if subtract {
            t1.checked_sub(t2)?
        } else {
            t1.checked_add(t2)?
        };
        if sum.is_zero() {
            return Ok(Self::ZERO);
        }
        let rem = sum.rem_u128(g)?;
        let g2 = gcd_u128(rem, g);
        let numer = sum.div_exact_u128(g2)?;
        let denom_mag = d1p
            .checked_mul(d2p)
            .ok_or(MoneyError::Overflow)?
            .checked_mul(g / g2)
            .ok_or(MoneyError::Overflow)?;
        let neg = numer < 0;
        Self::from_reduced_parts(neg, numer.unsigned_abs(), denom_mag)
    }

    /// `parts` percent: `parts / 100`, reduced (for example `5` → `1/20`).
    #[must_use]
    pub const fn percent(parts: i128) -> Self {
        Self::from_unit_denominator(parts, 100)
    }

    /// `parts` basis points: `parts / 10_000`, reduced (for example `25` → `1/400`).
    #[must_use]
    pub const fn basis_points(parts: i128) -> Self {
        Self::from_unit_denominator(parts, 10_000)
    }

    const fn from_unit_denominator(parts: i128, unit: u128) -> Self {
        if parts == 0 {
            return Self::ZERO;
        }
        let neg = parts < 0;
        let numer_mag = parts.unsigned_abs();
        match Self::from_reduced_parts(neg, numer_mag, unit) {
            Ok(value) => value,
            Err(MoneyError::Overflow) => panic!("ratio overflowed"),
            Err(_) => panic!("ratio overflowed"),
        }
    }

    /// Rounds this ratio onto `i128` with one pass.
    ///
    /// When `denom == 1`, the value is already exact. When `denom >= 2`,
    /// `|numer / denom| <= 2^126`, so the rounded magnitude always fits `i128`.
    ///
    /// # Errors
    ///
    /// Returns [`MoneyError::Inexact`] under [`Round::Unnecessary`](crate::Round::Unnecessary)
    /// when `denom > 1`.
    ///
    /// ```
    /// use karats::{MoneyError, Ratio, Round};
    ///
    /// assert_eq!(Ratio::ZERO.to_i128(Round::Unnecessary).unwrap(), 0);
    /// assert_eq!(Ratio::try_from_parts(5, 2).unwrap().to_i128(Round::Down).unwrap(), 2);
    /// assert_eq!(
    ///     Ratio::try_from_parts(1, 3).unwrap().to_i128(Round::Unnecessary),
    ///     Err(MoneyError::Inexact)
    /// );
    /// ```
    pub fn to_i128(self, round: crate::Round) -> Result<i128, MoneyError> {
        crate::math::ratio_out::i128_from_ratio(self.numer, self.denom, round)
    }

    /// Rounds this ratio onto `i64` with one pass.
    ///
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] when the rounded value would lie outside
    /// `i64::MIN..=i64::MAX`, including under [`Round::Unnecessary`](crate::Round::Unnecessary)
    /// when the exact rational is strictly outside that range (this takes precedence
    /// over [`MoneyError::Inexact`]).
    ///
    /// Returns [`MoneyError::Inexact`] under [`Round::Unnecessary`](crate::Round::Unnecessary)
    /// when the value lies inside `i64::MIN..=i64::MAX` but is not an integer.
    ///
    /// ```
    /// use karats::{MoneyError, Ratio, Round};
    ///
    /// let over = Ratio::try_from_parts((i64::MAX as i128 * 2) + 1, 2).unwrap();
    /// assert_eq!(over.to_i64(Round::Down).unwrap(), i64::MAX);
    /// assert_eq!(over.to_i64(Round::Up), Err(MoneyError::Overflow));
    /// assert_eq!(over.to_i64(Round::Unnecessary), Err(MoneyError::Overflow));
    /// ```
    pub fn to_i64(self, round: crate::Round) -> Result<i64, MoneyError> {
        crate::math::ratio_out::i64_from_ratio(self.numer, self.denom, round)
    }

    /// Rounds this ratio onto IEEE-754 `f64` with one pass using integer arithmetic.
    ///
    /// [`Self::ZERO`] maps to positive zero (`+0.0`), regardless of `round`.
    /// Nonzero ratios lie in `(2^-128, 2^127]` (magnitude at least `1 / u128::MAX`,
    /// at most `2^127`), inside the normal finite `f64` range; this conversion
    /// never produces subnormals, infinities, or NaNs.
    ///
    /// # Errors
    ///
    /// Returns [`MoneyError::Inexact`] under [`Round::Unnecessary`](crate::Round::Unnecessary)
    /// when the rational is not exactly representable as `f64`.
    ///
    /// ```
    /// use karats::{MoneyError, Ratio, Round};
    ///
    /// assert_eq!(Ratio::ZERO.to_f64(Round::Unnecessary).unwrap(), 0.0);
    /// assert_eq!(Ratio::try_from_parts(3, 2).unwrap().to_f64(Round::Unnecessary).unwrap(), 1.5);
    /// assert_eq!(
    ///     Ratio::try_from_parts(1, 3).unwrap().to_f64(Round::Unnecessary),
    ///     Err(MoneyError::Inexact)
    /// );
    /// ```
    pub fn to_f64(self, round: crate::Round) -> Result<f64, MoneyError> {
        crate::math::ratio_out::f64_from_ratio(self.numer, self.denom, round)
    }

    /// Converts this ratio to [`Decimal`](rust_decimal::Decimal).
    ///
    /// Exact values that fit in a `Decimal` (scale ≤ 28 and a 96-bit coefficient)
    /// keep their natural scale and ignore `round`. When the exact value does not
    /// fit but can be represented after one rounding at some scale ≤ 28, that
    /// rounding is applied; [`Round::Unnecessary`](crate::Round::Unnecessary) then
    /// yields [`MoneyError::Inexact`]. Values with `|self| ≥ 2^96`, or whose
    /// rounded coefficient would reach `2^96`, return [`MoneyError::Overflow`] even
    /// under [`Round::Unnecessary`](crate::Round::Unnecessary).
    ///
    /// # Errors
    ///
    /// - [`MoneyError::Inexact`]: `round` is [`Round::Unnecessary`](crate::Round::Unnecessary)
    ///   and the exact rational does not fit in a [`Decimal`](rust_decimal::Decimal) (for example
    ///   a non-terminating fraction, a terminating value whose natural scale exceeds 28, or one
    ///   whose natural-scale coefficient exceeds 96 bits).
    /// - [`MoneyError::Overflow`]: `|self| ≥ 2^96` (no `Decimal` mantissa can represent the
    ///   magnitude at any scale), even under [`Round::Unnecessary`](crate::Round::Unnecessary),
    ///   consistent with `Dec` [`Decimal`](rust_decimal::Decimal) division. The same error applies
    ///   when rounding would raise the coefficient to `2^96` or above (for example `(2^97 - 1) / 2`
    ///   under [`Round::HalfUp`](crate::Round::HalfUp) or
    ///   [`Round::HalfEven`](crate::Round::HalfEven)).
    #[cfg(feature = "decimal")]
    #[cfg_attr(docsrs, doc(cfg(feature = "decimal")))]
    pub fn to_decimal(self, round: crate::Round) -> Result<rust_decimal::Decimal, MoneyError> {
        crate::math::dec::decimal_from_ratio(self.numer, self.denom, round)
    }
}

#[cfg(feature = "decimal")]
#[cfg_attr(docsrs, doc(cfg(feature = "decimal")))]
impl From<rust_decimal::Decimal> for Ratio {
    /// Exact conversion: `mantissa / 10^scale`, reduced.
    ///
    /// Every safe [`Decimal`](rust_decimal::Decimal) guarantees `scale ≤ 28`, so
    /// `10^scale` fits in `u128` and `|mantissa| < 2^96 < i128::MAX`; the rational
    /// always reduces into a [`Ratio`] without error.
    fn from(value: rust_decimal::Decimal) -> Self {
        let scale = value.scale();
        let mantissa = value.mantissa();
        let denom = crate::math::pow10::pow10_u128(scale)
            .expect("Decimal scale ≤ 28 implies 10^scale fits in u128");
        Self::try_from_parts(mantissa, denom)
            .expect("Decimal mantissa and 10^scale always reduce into Ratio")
    }
}

impl Default for Ratio {
    fn default() -> Self {
        Self::ZERO
    }
}

macro_rules! ratio_from_int {
    ($($ty:ty),* $(,)?) => {$(
        impl From<$ty> for Ratio {
            #[inline]
            fn from(n: $ty) -> Self {
                Self {
                    numer: i128::from(n),
                    denom: 1,
                }
            }
        }
    )*};
}

ratio_from_int!(i8, i16, i32, i64, u8, u16, u32, u64);

impl From<i128> for Ratio {
    #[inline]
    fn from(n: i128) -> Self {
        Self { numer: n, denom: 1 }
    }
}

impl From<isize> for Ratio {
    #[inline]
    fn from(n: isize) -> Self {
        Self {
            numer: isize_to_i128(n),
            denom: 1,
        }
    }
}

impl From<usize> for Ratio {
    #[inline]
    fn from(n: usize) -> Self {
        Self {
            numer: usize_to_i128(n),
            denom: 1,
        }
    }
}

const fn isize_to_i128(n: isize) -> i128 {
    n as i128
}

const fn usize_to_i128(n: usize) -> i128 {
    n as i128
}

impl TryFrom<u128> for Ratio {
    type Error = MoneyError;

    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] when `value` exceeds [`i128::MAX`].
    fn try_from(value: u128) -> Result<Self, Self::Error> {
        i128::try_from(value)
            .map(Ratio::from)
            .map_err(|_| MoneyError::Overflow)
    }
}

fn expect_ratio<T>(result: Result<T, MoneyError>, overflow_msg: &'static str) -> T {
    match result {
        Ok(value) => value,
        Err(MoneyError::DivisionByZero) => panic!("division by zero"),
        Err(MoneyError::Overflow) => panic!("{overflow_msg}"),
        Err(_) => panic!("{overflow_msg}"),
    }
}

impl Add for Ratio {
    type Output = Self;

    /// Adds two ratios.
    ///
    /// # Panics
    ///
    /// Panics with `"ratio addition overflowed"` on overflow, in debug and release.
    /// Same condition as [`Ratio::checked_add`].
    fn add(self, rhs: Self) -> Self {
        expect_ratio(self.checked_add(rhs), "ratio addition overflowed")
    }
}

impl Sub for Ratio {
    type Output = Self;

    /// Subtracts `rhs` from this ratio.
    ///
    /// # Panics
    ///
    /// Panics with `"ratio subtraction overflowed"` on overflow, in debug and release.
    /// Same condition as [`Ratio::checked_sub`].
    fn sub(self, rhs: Self) -> Self {
        expect_ratio(self.checked_sub(rhs), "ratio subtraction overflowed")
    }
}

impl Mul for Ratio {
    type Output = Self;

    /// Multiplies two ratios.
    ///
    /// # Panics
    ///
    /// Panics with `"ratio multiplication overflowed"` on overflow, in debug and release.
    /// Same condition as [`Ratio::checked_mul`].
    fn mul(self, rhs: Self) -> Self {
        expect_ratio(self.checked_mul(rhs), "ratio multiplication overflowed")
    }
}

impl Div for Ratio {
    type Output = Self;

    /// Divides this ratio by `rhs`.
    ///
    /// # Panics
    ///
    /// Panics with `"division by zero"` when `rhs` is zero, and with
    /// `"ratio division overflowed"` when the exact quotient does not fit, in debug
    /// and release. Same condition as [`Ratio::checked_div`].
    fn div(self, rhs: Self) -> Self {
        expect_ratio(self.checked_div(rhs), "ratio division overflowed")
    }
}

impl Neg for Ratio {
    type Output = Self;

    /// Negates this ratio.
    ///
    /// # Panics
    ///
    /// Panics with `"ratio negation overflowed"` on overflow, in debug and release.
    /// Same condition as [`Ratio::checked_neg`].
    fn neg(self) -> Self {
        expect_ratio(self.checked_neg(), "ratio negation overflowed")
    }
}

impl AddAssign for Ratio {
    /// Adds `rhs` into this binding.
    ///
    /// # Panics
    ///
    /// Panics on overflow, in debug and release. Same condition as `+`.
    fn add_assign(&mut self, rhs: Self) {
        *self = expect_ratio(self.checked_add(rhs), "ratio addition overflowed");
    }
}

impl SubAssign for Ratio {
    /// Subtracts `rhs` from this binding.
    ///
    /// # Panics
    ///
    /// Panics on overflow, in debug and release. Same condition as `-`.
    fn sub_assign(&mut self, rhs: Self) {
        *self = expect_ratio(self.checked_sub(rhs), "ratio subtraction overflowed");
    }
}

impl MulAssign for Ratio {
    /// Multiplies this binding by `rhs`.
    ///
    /// # Panics
    ///
    /// Panics on overflow, in debug and release. Same condition as `*`.
    fn mul_assign(&mut self, rhs: Self) {
        *self = expect_ratio(self.checked_mul(rhs), "ratio multiplication overflowed");
    }
}

impl DivAssign for Ratio {
    /// Divides this binding by `rhs`.
    ///
    /// # Panics
    ///
    /// Panics with `"division by zero"` when `rhs` is zero, and with
    /// `"ratio division overflowed"` when the exact quotient does not fit, in debug
    /// and release. Same condition as `/`.
    fn div_assign(&mut self, rhs: Self) {
        *self = expect_ratio(self.checked_div(rhs), "ratio division overflowed");
    }
}

impl PartialOrd for Ratio {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Ratio {
    fn cmp(&self, other: &Self) -> Ordering {
        ratio_cmp(self.numer, self.denom, other.numer, other.denom)
    }
}

fn ratio_cmp(n1: i128, d1: u128, n2: i128, d2: u128) -> Ordering {
    match n1.signum().cmp(&n2.signum()) {
        Ordering::Less => Ordering::Less,
        Ordering::Greater => Ordering::Greater,
        Ordering::Equal => {
            if n1 == 0 {
                return Ordering::Equal;
            }
            let left = mul_u128(n1.unsigned_abs(), d2);
            let right = mul_u128(n2.unsigned_abs(), d1);
            let ord = left.cmp(&right);
            if n1 > 0 { ord } else { ord.reverse() }
        }
    }
}

impl fmt::Display for Ratio {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}/{}", self.numer, self.denom)
    }
}

impl fmt::Debug for Ratio {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Ratio")
            .field("numer", &self.numer)
            .field("denom", &self.denom)
            .finish()
    }
}

impl FromStr for Ratio {
    type Err = MoneyError;

    /// Parses a ratio from text.
    ///
    /// This grammar is wider than [`Display`](fmt::Display): values are reduced
    /// and the sign lives in the numerator; the stored denominator is always
    /// positive.
    ///
    /// # Accepted grammar
    ///
    /// - No leading, trailing, or internal ASCII whitespace.
    /// - Optional leading `+` or `-` on the numerator and, when present, on the
    ///   denominator after `/`.
    /// - Optional `/` followed by a denominator; omission means denominator `1`
    ///   (`"3"` is `3/1`).
    /// - Decimal digits only in each part; leading zeros are allowed (`"007/02"`).
    /// - Unreduced fractions are reduced (`"6/4"` becomes `3/2`).
    /// - Signed denominators combine with the numerator sign (`"3/-2"` is `-3/2`).
    /// - `u128` denominators are supported (for example `2^127`).
    ///
    /// Rejects empty input, decimals (`.`…), percents (`%`), exponent letters
    /// (`e` / `E`), and more than one `/`.
    ///
    /// # Errors
    ///
    /// - [`MoneyError::InvalidRatio`]: malformed syntax (see above).
    /// - [`MoneyError::DivisionByZero`]: denominator magnitude is zero (`"1/0"`,
    ///   `"0/0"`, `…/-0`).
    /// - [`MoneyError::Overflow`]: a decimal magnitude exceeds `u128`, or the
    ///   reduced value does not fit in `i128` (including positive `2^127`).
    fn from_str(text: &str) -> Result<Self, Self::Err> {
        parse_ratio(text)
    }
}

fn parse_ratio(text: &str) -> Result<Ratio, MoneyError> {
    if text.is_empty() {
        return Err(MoneyError::InvalidRatio);
    }
    let bytes = text.as_bytes();
    if bytes[0].is_ascii_whitespace() || bytes[bytes.len() - 1].is_ascii_whitespace() {
        return Err(MoneyError::InvalidRatio);
    }
    for &b in bytes {
        if b.is_ascii_whitespace() {
            return Err(MoneyError::InvalidRatio);
        }
        if b == b'.' || b == b'%' || b == b'e' || b == b'E' {
            return Err(MoneyError::InvalidRatio);
        }
    }
    let slash = text.chars().filter(|c| *c == '/').count();
    if slash > 1 {
        return Err(MoneyError::InvalidRatio);
    }
    if let Some((left, right)) = text.split_once('/') {
        if right.is_empty() {
            return Err(MoneyError::InvalidRatio);
        }
        let (numer_neg, numer_mag) = parse_signed_mag_u128(left)?;
        let (denom_neg, denom_mag) = parse_signed_mag_u128(right)?;
        if denom_mag == 0 {
            return Err(MoneyError::DivisionByZero);
        }
        if numer_mag == 0 {
            return Ok(Ratio::ZERO);
        }
        Ratio::from_reduced_parts(numer_neg ^ denom_neg, numer_mag, denom_mag)
    } else {
        let (neg, mag) = parse_signed_mag_i128(text)?;
        let numer = fit_i128_u128(neg, mag)?;
        Ratio::try_from_parts(numer, 1)
    }
}

fn parse_signed_mag_i128(text: &str) -> Result<(bool, u128), MoneyError> {
    if text.is_empty() {
        return Err(MoneyError::InvalidRatio);
    }
    let (neg, rest) = sign_prefix(text)?;
    let mag = scan_u128_digits(rest)?;
    if !neg && mag > i128::MAX as u128 {
        return Err(MoneyError::Overflow);
    }
    Ok((neg, mag))
}

fn parse_signed_mag_u128(text: &str) -> Result<(bool, u128), MoneyError> {
    if text.is_empty() {
        return Err(MoneyError::InvalidRatio);
    }
    let (neg, rest) = sign_prefix(text)?;
    let mag = scan_u128_digits(rest)?;
    Ok((neg, mag))
}

fn sign_prefix(text: &str) -> Result<(bool, &str), MoneyError> {
    let bytes = text.as_bytes();
    match bytes[0] {
        b'+' => {
            if text.len() == 1 {
                return Err(MoneyError::InvalidRatio);
            }
            Ok((false, &text[1..]))
        }
        b'-' => {
            if text.len() == 1 {
                return Err(MoneyError::InvalidRatio);
            }
            Ok((true, &text[1..]))
        }
        b'0'..=b'9' => Ok((false, text)),
        _ => Err(MoneyError::InvalidRatio),
    }
}

fn scan_u128_digits(text: &str) -> Result<u128, MoneyError> {
    if text.is_empty() {
        return Err(MoneyError::InvalidRatio);
    }
    let mut mag: u128 = 0;
    for b in text.bytes() {
        if !b.is_ascii_digit() {
            return Err(MoneyError::InvalidRatio);
        }
        mag = mag
            .checked_mul(10)
            .and_then(|value| value.checked_add(u128::from(b - b'0')))
            .ok_or(MoneyError::Overflow)?;
    }
    Ok(mag)
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::hash::Hasher;
    use core::mem::size_of;
    use core::str::FromStr;

    use crate::text::write_display_to_buf;

    const I128_MIN_U: u128 = 1u128 << 127;

    fn display_in(buf: &mut [u8; 128], r: Ratio) -> &str {
        let len = write_display_to_buf(r, buf);
        core::str::from_utf8(&buf[..len]).expect("ascii ratio display")
    }

    #[test]
    fn size_is_32_bytes() {
        assert_eq!(size_of::<Ratio>(), 32);
    }

    #[test]
    fn default_is_zero() {
        assert_eq!(Ratio::default(), Ratio::ZERO);
    }

    #[test]
    fn from_integers_builds_unit_denominator_ratio() {
        for n in [i8::MIN, 0, i8::MAX] {
            let r = Ratio::from(n);
            assert_eq!(r.numer(), i128::from(n));
            assert_eq!(r.denom(), 1);
        }
        for n in [i16::MIN, 0, i16::MAX] {
            let r = Ratio::from(n);
            assert_eq!(r.numer(), i128::from(n));
            assert_eq!(r.denom(), 1);
        }
        for n in [i32::MIN, 0, i32::MAX] {
            let r = Ratio::from(n);
            assert_eq!(r.numer(), i128::from(n));
            assert_eq!(r.denom(), 1);
        }
        for n in [i64::MIN, 0, i64::MAX] {
            let r = Ratio::from(n);
            assert_eq!(r.numer(), i128::from(n));
            assert_eq!(r.denom(), 1);
        }
        for n in [i128::MIN, 0, i128::MAX] {
            let r = Ratio::from(n);
            assert_eq!(r.numer(), n);
            assert_eq!(r.denom(), 1);
        }
        for n in [u8::MIN, 0, u8::MAX] {
            let r = Ratio::from(n);
            assert_eq!(r.numer(), i128::from(n));
            assert_eq!(r.denom(), 1);
        }
        for n in [u16::MIN, 0, u16::MAX] {
            let r = Ratio::from(n);
            assert_eq!(r.numer(), i128::from(n));
            assert_eq!(r.denom(), 1);
        }
        for n in [u32::MIN, 0, u32::MAX] {
            let r = Ratio::from(n);
            assert_eq!(r.numer(), i128::from(n));
            assert_eq!(r.denom(), 1);
        }
        for n in [u64::MIN, 0, u64::MAX] {
            let r = Ratio::from(n);
            assert_eq!(r.numer(), i128::from(n));
            assert_eq!(r.denom(), 1);
        }
        for n in [isize::MIN, 0, isize::MAX] {
            let r = Ratio::from(n);
            assert_eq!(r.numer(), isize_to_i128(n));
            assert_eq!(r.denom(), 1);
        }
        for n in [usize::MIN, 0, usize::MAX] {
            let r = Ratio::from(n);
            assert_eq!(r.numer(), usize_to_i128(n));
            assert_eq!(r.denom(), 1);
        }
    }

    #[test]
    fn try_from_u128_integer() {
        assert_eq!(Ratio::try_from(0u128), Ok(Ratio::ZERO));
        let max_i = i128::MAX as u128;
        assert_eq!(
            Ratio::try_from(max_i),
            Ok(Ratio::try_from_parts(i128::MAX, 1).unwrap())
        );
        assert_eq!(Ratio::try_from(max_i + 1), Err(MoneyError::Overflow));
        assert_eq!(Ratio::try_from(u128::MAX), Err(MoneyError::Overflow));
    }

    #[test]
    fn try_new_overflow_table() {
        assert_eq!(Ratio::try_new(i128::MIN, -1), Err(MoneyError::Overflow));
        assert_eq!(Ratio::try_new(i128::MIN, -3), Err(MoneyError::Overflow));
        assert_eq!(
            Ratio::try_new(i128::MIN, -2),
            Ok(Ratio::try_from_parts(1i128 << 126, 1).unwrap())
        );
        assert_eq!(
            Ratio::try_new(i128::MIN, 2),
            Ok(Ratio::try_from_parts(-(1i128 << 126), 1).unwrap())
        );
        assert_eq!(
            Ratio::try_new(i128::MIN, 1),
            Ok(Ratio::try_from_parts(i128::MIN, 1).unwrap())
        );
        assert_eq!(Ratio::try_new(i128::MIN, i128::MIN), Ok(Ratio::ONE));
        assert_eq!(Ratio::try_new(0, i128::MIN), Ok(Ratio::ZERO));
        assert_eq!(
            Ratio::try_new(1, i128::MIN),
            Ok(Ratio::try_from_parts(-1, I128_MIN_U).unwrap())
        );
    }

    #[test]
    fn try_new_reduction() {
        assert_eq!(
            Ratio::try_new(6, 4),
            Ok(Ratio::try_from_parts(3, 2).unwrap())
        );
        assert_eq!(Ratio::try_new(0, -5), Ok(Ratio::ZERO));
        assert_eq!(Ratio::try_new(3, 0), Err(MoneyError::DivisionByZero));
    }

    #[test]
    fn try_from_parts() {
        let via_new = Ratio::try_new(1, i128::MIN).unwrap();
        assert_eq!(Ratio::try_from_parts(-1, I128_MIN_U), Ok(via_new));
        assert_eq!(via_new.numer(), -1);
        assert_eq!(via_new.denom(), I128_MIN_U);
        assert_eq!(Ratio::try_from_parts(1, 0), Err(MoneyError::DivisionByZero));
    }

    #[cfg(feature = "std")]
    #[test]
    fn new_panics() {
        use std::any::Any;
        use std::boxed::Box;
        use std::panic::{AssertUnwindSafe, catch_unwind};
        use std::string::{String, ToString};

        fn panic_message(payload: &Box<dyn Any + Send>) -> String {
            if let Some(msg) = payload.downcast_ref::<&str>() {
                (*msg).to_string()
            } else if let Some(msg) = payload.downcast_ref::<String>() {
                msg.clone()
            } else {
                panic!("unexpected panic payload type");
            }
        }

        assert_eq!(
            panic_message(
                &catch_unwind(AssertUnwindSafe(|| {
                    let _ = Ratio::new(1, 0);
                }))
                .unwrap_err()
            ),
            "division by zero"
        );
        assert_eq!(
            panic_message(
                &catch_unwind(AssertUnwindSafe(|| {
                    let _ = Ratio::new(i128::MIN, -1);
                }))
                .unwrap_err()
            ),
            "ratio overflowed"
        );
    }

    #[test]
    fn ordering() {
        let two_thirds = Ratio::try_from_parts(2, 3).unwrap();
        let three_fifths = Ratio::try_from_parts(3, 5).unwrap();
        assert!(two_thirds > three_fifths);
        assert!(Ratio::try_from_parts(-1, 2).unwrap() < Ratio::try_from_parts(1, 3).unwrap());
        assert!(Ratio::try_from_parts(-1, 2).unwrap() > Ratio::try_from_parts(-1, 1).unwrap());
        assert_eq!(
            Ratio::try_from_parts(i128::MIN, 1)
                .unwrap()
                .cmp(&Ratio::try_from_parts(i128::MAX, 1).unwrap()),
            Ordering::Less
        );
    }

    #[test]
    fn eq_hash() {
        #[derive(Default)]
        struct BufHasher(u64);
        impl Hasher for BufHasher {
            fn write(&mut self, bytes: &[u8]) {
                for b in bytes {
                    self.0 = self.0.wrapping_mul(31).wrapping_add(u64::from(*b));
                }
            }
            fn finish(&self) -> u64 {
                self.0
            }
        }
        let a = Ratio::try_new(6, 4).unwrap();
        let b = Ratio::try_from_parts(3, 2).unwrap();
        assert_eq!(a, b);
        let mut ha = BufHasher::default();
        let mut hb = BufHasher::default();
        a.hash(&mut ha);
        b.hash(&mut hb);
        assert_eq!(ha.finish(), hb.finish());
    }

    #[test]
    fn percent_and_basis_points() {
        const FIVE_PCT: Ratio = Ratio::percent(5);
        assert_eq!(FIVE_PCT, Ratio::try_from_parts(1, 20).unwrap());
        assert_eq!(Ratio::percent(110), Ratio::try_from_parts(11, 10).unwrap());
        assert_eq!(Ratio::percent(0), Ratio::ZERO);
        assert_eq!(Ratio::percent(-25), Ratio::try_from_parts(-1, 4).unwrap());
        assert_eq!(
            Ratio::basis_points(25),
            Ratio::try_from_parts(1, 400).unwrap()
        );
        assert_eq!(Ratio::basis_points(0), Ratio::ZERO);
        // Extremes reduce into range (overflow panic in constructors is unreachable).
        let min_pct = Ratio::percent(i128::MIN);
        assert_eq!(min_pct.numer(), -(1i128 << 125));
        assert_eq!(min_pct.denom(), 25);
        let max_pct = Ratio::percent(i128::MAX);
        assert_eq!(max_pct.numer(), i128::MAX);
        assert_eq!(max_pct.denom(), 100);
        let min_bps = Ratio::basis_points(i128::MIN);
        assert_eq!(min_bps.numer(), -(1i128 << 123));
        assert_eq!(min_bps.denom(), 625);
        let max_bps = Ratio::basis_points(i128::MAX);
        assert_eq!(max_bps.numer(), i128::MAX);
        assert_eq!(max_bps.denom(), 10_000);
    }

    #[test]
    fn sign_helpers() {
        let r = Ratio::try_from_parts(3, 2).unwrap();
        assert!(!r.is_zero());
        assert!(r.is_positive());
        assert!(!r.is_negative());
        assert_eq!(r.signum(), 1);
        let z = Ratio::ZERO;
        assert!(z.is_zero());
        assert_eq!(z.signum(), 0);
        let n = Ratio::try_from_parts(-3, 2).unwrap();
        assert!(n.is_negative());
        assert_eq!(n.signum(), -1);
    }

    #[test]
    fn checked_neg_abs_recip() {
        assert_eq!(Ratio::ZERO.checked_neg(), Ok(Ratio::ZERO));
        assert_eq!(Ratio::ZERO.checked_abs(), Ok(Ratio::ZERO));
        assert_eq!(Ratio::ZERO.checked_recip(), Err(MoneyError::DivisionByZero));

        let min = Ratio::try_from_parts(i128::MIN, 1).unwrap();
        assert_eq!(min.checked_neg(), Err(MoneyError::Overflow));
        assert_eq!(min.checked_abs(), Err(MoneyError::Overflow));
        assert_eq!(
            min.checked_recip(),
            Ok(Ratio::try_from_parts(-1, I128_MIN_U).unwrap())
        );

        let min_third = Ratio::try_from_parts(i128::MIN, 3).unwrap();
        assert_eq!(min_third.checked_neg(), Err(MoneyError::Overflow));
        assert_eq!(min_third.checked_abs(), Err(MoneyError::Overflow));

        let min_half = Ratio::try_from_parts(i128::MIN, 2).unwrap();
        assert_eq!(
            min_half.checked_abs(),
            Ok(Ratio::try_from_parts(1i128 << 126, 1).unwrap())
        );

        let neg_one_over_2_127 = Ratio::try_from_parts(-1, I128_MIN_U).unwrap();
        assert_eq!(
            neg_one_over_2_127.checked_recip(),
            Ok(Ratio::try_from_parts(i128::MIN, 1).unwrap())
        );
        let one_over_2_127 = Ratio::try_from_parts(1, I128_MIN_U).unwrap();
        assert_eq!(one_over_2_127.checked_recip(), Err(MoneyError::Overflow));
    }

    #[test]
    fn checked_mul_cancel_first() {
        let min_over_3 = Ratio::try_from_parts(i128::MIN, 3).unwrap();
        let neg_three_halves = Ratio::try_from_parts(-3, 2).unwrap();
        assert_eq!(
            min_over_3.checked_mul(neg_three_halves),
            Ok(Ratio::try_from_parts(1i128 << 126, 1).unwrap())
        );
        let eleven_tenths = Ratio::percent(110);
        assert_eq!(
            eleven_tenths.checked_mul(eleven_tenths),
            Ok(Ratio::try_from_parts(121, 100).unwrap())
        );
        let huge = Ratio::try_from_parts(1, I128_MIN_U).unwrap();
        assert_eq!(huge.checked_mul(huge), Err(MoneyError::Overflow));
    }

    #[test]
    fn checked_div_cancel_first() {
        assert_eq!(
            Ratio::ONE.checked_div(Ratio::ZERO),
            Err(MoneyError::DivisionByZero)
        );
        assert_eq!(Ratio::ZERO.checked_div(Ratio::ONE), Ok(Ratio::ZERO));

        let min_over_3 = Ratio::try_from_parts(i128::MIN, 3).unwrap();
        let neg_three_halves = Ratio::try_from_parts(-3, 2).unwrap();
        let two_126 = Ratio::try_from_parts(1i128 << 126, 1).unwrap();
        assert_eq!(min_over_3.checked_mul(neg_three_halves), Ok(two_126));
        assert_eq!(two_126.checked_div(neg_three_halves), Ok(min_over_3));

        let a = Ratio::try_from_parts(22, 15).unwrap();
        let b = Ratio::try_from_parts(33, 10).unwrap();
        assert_eq!(a.checked_div(b), Ok(Ratio::try_from_parts(4, 9).unwrap()));
    }

    const MERSENNE_127: u128 = 170_141_183_460_469_231_731_687_303_715_884_105_727;

    #[test]
    fn checked_add_sub_cancel_first() {
        let one_over_p = Ratio::try_from_parts(1, MERSENNE_127).unwrap();
        let almost_one = Ratio::try_from_parts(i128::MAX - 1, MERSENNE_127).unwrap();
        assert_eq!(one_over_p.checked_add(almost_one), Ok(Ratio::ONE));

        let a = Ratio::try_from_parts(3, 7).unwrap();
        assert_eq!(a.checked_sub(a), Ok(Ratio::ZERO));
        assert_eq!(Ratio::ZERO.checked_sub(a), Ok(a.checked_neg().unwrap()));

        let big = Ratio::try_from_parts(i128::MAX, 1).unwrap();
        assert_eq!(big.checked_add(big), Err(MoneyError::Overflow));
    }

    #[test]
    fn arithmetic_operators() {
        let a = Ratio::try_from_parts(1, 3).unwrap();
        let b = Ratio::try_from_parts(1, 6).unwrap();
        assert_eq!(a + b, Ratio::try_from_parts(1, 2).unwrap());
        assert_eq!(a - b, b);
        assert_eq!(a * b, Ratio::try_from_parts(1, 18).unwrap());
        assert_eq!(a / b, Ratio::try_from_parts(2, 1).unwrap());
        assert_eq!(-a, Ratio::try_from_parts(-1, 3).unwrap());

        let mut acc = a;
        acc += b;
        assert_eq!(acc, a + b);
        acc = a;
        acc -= b;
        assert_eq!(acc, a - b);
        acc = a;
        acc *= b;
        assert_eq!(acc, a * b);
        acc = a;
        acc /= b;
        assert_eq!(acc, a / b);
    }

    #[cfg(feature = "std")]
    #[test]
    fn arithmetic_operator_panics() {
        use std::any::Any;
        use std::boxed::Box;
        use std::panic::{AssertUnwindSafe, catch_unwind};
        use std::string::{String, ToString};

        fn panic_message(payload: &Box<dyn Any + Send>) -> String {
            if let Some(msg) = payload.downcast_ref::<&str>() {
                (*msg).to_string()
            } else if let Some(msg) = payload.downcast_ref::<String>() {
                msg.clone()
            } else {
                panic!("unexpected panic payload type");
            }
        }

        fn assert_panics_with<F: FnOnce()>(f: F, expected: &str) {
            assert_eq!(
                panic_message(&catch_unwind(AssertUnwindSafe(f)).unwrap_err()),
                expected
            );
        }

        let zero = Ratio::ZERO;
        assert_panics_with(
            || {
                let _ = Ratio::ONE / zero;
            },
            "division by zero",
        );
        assert_panics_with(
            || {
                let mut one = Ratio::ONE;
                one /= zero;
            },
            "division by zero",
        );

        let min = Ratio::try_from_parts(i128::MIN, 1).unwrap();
        let max = Ratio::try_from_parts(i128::MAX, 1).unwrap();
        let huge = Ratio::try_from_parts(1, I128_MIN_U).unwrap();

        assert_panics_with(
            || {
                let _ = -min;
            },
            "ratio negation overflowed",
        );
        assert_panics_with(
            || {
                let _ = min + min;
            },
            "ratio addition overflowed",
        );
        assert_panics_with(
            || {
                let mut acc = min;
                acc += min;
            },
            "ratio addition overflowed",
        );
        assert_panics_with(
            || {
                let _ = min - max;
            },
            "ratio subtraction overflowed",
        );
        assert_panics_with(
            || {
                let mut acc = min;
                acc -= max;
            },
            "ratio subtraction overflowed",
        );
        assert_panics_with(
            || {
                let _ = huge * huge;
            },
            "ratio multiplication overflowed",
        );
        assert_panics_with(
            || {
                let mut acc = huge;
                acc *= huge;
            },
            "ratio multiplication overflowed",
        );
        assert_panics_with(
            || {
                let _ = Ratio::ONE / huge;
            },
            "ratio division overflowed",
        );
        assert_panics_with(
            || {
                let mut acc = Ratio::ONE;
                acc /= huge;
            },
            "ratio division overflowed",
        );
    }

    #[test]
    fn display_and_from_str() {
        let min_over_min = Ratio::try_new(1, i128::MIN).unwrap();
        let mut buf = [0u8; 128];
        let text = display_in(&mut buf, min_over_min);
        let mut expected_buf = [0u8; 128];
        let expected = display_in(
            &mut expected_buf,
            Ratio::try_from_parts(-1, I128_MIN_U).unwrap(),
        );
        assert_eq!(text, expected);
        assert_eq!(Ratio::from_str(text).unwrap(), min_over_min);
        assert_eq!(
            Ratio::from_str("3").unwrap(),
            Ratio::try_from_parts(3, 1).unwrap()
        );
        assert_eq!(Ratio::from_str("-0").unwrap(), Ratio::ZERO);
        assert_eq!(
            Ratio::from_str("3/-2").unwrap(),
            Ratio::try_from_parts(-3, 2).unwrap()
        );
        assert_eq!(
            Ratio::from_str("6/4").unwrap(),
            Ratio::try_from_parts(3, 2).unwrap()
        );
        assert_eq!(
            Ratio::from_str("1/340282366920938463463374607431768211455").unwrap(),
            Ratio::try_from_parts(1, u128::MAX).unwrap()
        );
        assert_eq!(display_in(&mut buf, Ratio::ZERO), "0/1");
        assert_eq!(display_in(&mut buf, Ratio::ONE), "1/1");
    }

    #[test]
    fn from_str_errors() {
        const OVER_U128: &str = "340282366920938463463374607431768211456";
        assert_eq!(Ratio::from_str(""), Err(MoneyError::InvalidRatio));
        assert_eq!(Ratio::from_str(" "), Err(MoneyError::InvalidRatio));
        assert_eq!(Ratio::from_str("1.5"), Err(MoneyError::InvalidRatio));
        assert_eq!(Ratio::from_str("5%"), Err(MoneyError::InvalidRatio));
        assert_eq!(Ratio::from_str("1e3"), Err(MoneyError::InvalidRatio));
        assert_eq!(Ratio::from_str("1/2/3"), Err(MoneyError::InvalidRatio));
        assert_eq!(Ratio::from_str("1/0"), Err(MoneyError::DivisionByZero));
        assert_eq!(Ratio::from_str("0/0"), Err(MoneyError::DivisionByZero));
        assert_eq!(Ratio::from_str(OVER_U128), Err(MoneyError::Overflow));
        assert_eq!(
            Ratio::from_str("340282366920938463463374607431768211456/1"),
            Err(MoneyError::Overflow)
        );
        assert_eq!(
            Ratio::from_str("1/340282366920938463463374607431768211456"),
            Err(MoneyError::Overflow)
        );
    }

    #[test]
    fn from_str_reduces_before_fit() {
        assert_eq!(
            Ratio::from_str("-170141183460469231731687303715884105728/-2"),
            Ok(Ratio::try_from_parts(1i128 << 126, 1).unwrap())
        );
        assert_eq!(
            Ratio::from_str("-170141183460469231731687303715884105728/-1"),
            Err(MoneyError::Overflow)
        );
        assert_eq!(
            Ratio::from_str("-170141183460469231731687303715884105728/-0"),
            Err(MoneyError::DivisionByZero)
        );
    }

    #[test]
    fn debug_is_struct() {
        use core::fmt::{self, Write};

        struct BufWriter<'a> {
            buf: &'a mut [u8],
            pos: usize,
        }
        impl Write for BufWriter<'_> {
            fn write_str(&mut self, s: &str) -> fmt::Result {
                let bytes = s.as_bytes();
                if self.pos + bytes.len() > self.buf.len() {
                    return Err(fmt::Error);
                }
                self.buf[self.pos..self.pos + bytes.len()].copy_from_slice(bytes);
                self.pos += bytes.len();
                Ok(())
            }
        }
        let r = Ratio::ONE;
        let mut buf = [0u8; 64];
        let mut writer = BufWriter {
            buf: &mut buf,
            pos: 0,
        };
        write!(writer, "{r:?}").unwrap();
        let len = writer.pos;
        let s = core::str::from_utf8(&buf[..len]).unwrap();
        assert!(s.starts_with("Ratio"));
        assert!(s.contains("numer"));
    }

    #[cfg(feature = "decimal")]
    mod decimal {
        use super::*;
        use rust_decimal::Decimal;

        use crate::Round;
        use crate::math::pow10::pow10_u128;

        fn dec(mant: i128, scale: u32) -> Decimal {
            Decimal::try_from_i128_with_scale(mant, scale).unwrap()
        }

        #[test]
        fn from_decimal() {
            assert_eq!(Ratio::from(dec(0, 0)), Ratio::ZERO);
            assert_eq!(Ratio::from(dec(150, 2)), Ratio::from(dec(15, 1)));
            assert_eq!(
                Ratio::from(Decimal::NEGATIVE_ONE),
                Ratio::try_from_parts(-1, 1).unwrap()
            );
            assert_eq!(
                Ratio::from(Decimal::MAX),
                Ratio::try_from_parts(
                    Decimal::MAX.mantissa(),
                    pow10_u128(Decimal::MAX.scale()).unwrap()
                )
                .unwrap()
            );
            assert_eq!(
                Ratio::from(Decimal::MIN),
                Ratio::try_from_parts(
                    Decimal::MIN.mantissa(),
                    pow10_u128(Decimal::MIN.scale()).unwrap()
                )
                .unwrap()
            );
            assert_eq!(
                Ratio::from(dec(1, 28)),
                Ratio::try_from_parts(1, pow10_u128(28).unwrap()).unwrap()
            );
        }

        #[test]
        fn to_decimal() {
            assert_eq!(
                Ratio::ZERO.to_decimal(Round::Unnecessary).unwrap(),
                Decimal::ZERO
            );
            assert_eq!(
                Ratio::try_from_parts(1, 2)
                    .unwrap()
                    .to_decimal(Round::Unnecessary)
                    .unwrap(),
                dec(5, 1)
            );
            assert_eq!(
                Ratio::try_from_parts(3, 4)
                    .unwrap()
                    .to_decimal(Round::Unnecessary)
                    .unwrap(),
                dec(75, 2)
            );
            assert_eq!(
                Ratio::try_from_parts(-3, 4)
                    .unwrap()
                    .to_decimal(Round::Unnecessary)
                    .unwrap(),
                dec(-75, 2)
            );
            let third = Ratio::try_from_parts(1, 3).unwrap();
            assert_eq!(
                third.to_decimal(Round::Unnecessary),
                Err(MoneyError::Inexact)
            );
            let neg_third = Ratio::try_from_parts(-1, 3).unwrap();
            assert_eq!(
                neg_third.to_decimal(Round::Unnecessary),
                Err(MoneyError::Inexact)
            );
            let ten28_third = ((10u128.pow(28) - 1) / 3) as i128;
            assert_eq!(third.to_decimal(Round::Down).unwrap(), dec(ten28_third, 28));
            assert_eq!(
                third.to_decimal(Round::Up).unwrap(),
                dec(ten28_third + 1, 28)
            );
            assert_eq!(
                third.to_decimal(Round::HalfEven).unwrap(),
                dec(ten28_third, 28)
            );
            assert_eq!(
                third.to_decimal(Round::HalfUp).unwrap(),
                dec(ten28_third, 28)
            );
            assert_eq!(
                neg_third.to_decimal(Round::Down).unwrap(),
                dec(-ten28_third, 28)
            );
            assert_eq!(
                neg_third.to_decimal(Round::Up).unwrap(),
                dec(-ten28_third - 1, 28)
            );
            let tiny = Ratio::try_from_parts(1, pow10_u128(30).unwrap()).unwrap();
            assert!(tiny.to_decimal(Round::Down).unwrap().is_zero());
            let max_denom = Ratio::try_from_parts(1, u128::MAX).unwrap();
            assert_eq!(
                max_denom.to_decimal(Round::Unnecessary),
                Err(MoneyError::Inexact)
            );
            assert_eq!(max_denom.to_decimal(Round::Down).unwrap(), Decimal::ZERO);
            for ratio in [
                Ratio::try_from_parts((1i128 << 97) + 1, 2).unwrap(),
                Ratio::try_from_parts((1i128 << 96) + 1, 1).unwrap(),
                Ratio::try_from_parts(i128::MAX, 2).unwrap(),
                Ratio::try_from_parts(i128::MAX, 3).unwrap(),
            ] {
                assert_eq!(
                    ratio.to_decimal(Round::Unnecessary),
                    Err(MoneyError::Overflow),
                    "ratio {ratio:?}"
                );
            }
            for round in [Round::Down, Round::Unnecessary, Round::HalfEven] {
                assert_eq!(
                    Ratio::try_from_parts(i128::MAX, 1)
                        .unwrap()
                        .to_decimal(round),
                    Err(MoneyError::Overflow)
                );
                assert_eq!(
                    Ratio::try_from_parts(i128::MIN, 1)
                        .unwrap()
                        .to_decimal(round),
                    Err(MoneyError::Overflow)
                );
            }
        }
    }
}
