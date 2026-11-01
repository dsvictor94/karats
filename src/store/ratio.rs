//! Exact rational in major units. Thirty-two bytes, reduced, denominator positive.

use core::cmp::Ordering;
use core::fmt;
use core::hash::{Hash, Hasher};
use core::marker::PhantomData;

use super::sealed::Sealed;
use super::{Store, StoreOps};
use crate::error::MoneyError;
use crate::fraction::Fraction;
use crate::wide::{U256, gcd_u128, gcd_u256, mul_u128};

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
                let left = mul_u128(self.num.unsigned_abs(), other.den);
                let right = mul_u128(other.num.unsigned_abs(), self.den);
                let ord = left.cmp(&right);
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

pub(crate) fn add_parts(a: RatioParts, b: RatioParts) -> Result<RatioParts, MoneyError> {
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
    if a.num == i128::MIN {
        // `-(MIN / den) = 2^127 / den`, which reduces.
        return reduce(
            Signed {
                neg: false,
                mag: U256::from_u128(1u128 << 127),
            },
            U256::from_u128(a.den),
        );
    }
    Ok(RatioParts {
        num: -a.num,
        den: a.den,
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
    reduce(
        Signed {
            neg,
            mag: mul_u128(n1, n2),
        },
        mul_u128(d1, d2),
    )
}

pub(crate) fn div_parts_factor(
    parts: RatioParts,
    num_neg: bool,
    num_mag: u128,
    den: u128,
) -> Result<RatioParts, MoneyError> {
    if num_mag == 0 {
        return Err(MoneyError::DivisionByZero);
    }
    // (n/d) / (fn/fd) = (n*fd) / (d*fn)
    mul_parts_factor(parts, num_neg, den, num_mag)
}

fn trunc_quot(a: RatioParts, b: RatioParts) -> Result<i128, MoneyError> {
    if b.num == 0 {
        return Err(MoneyError::DivisionByZero);
    }
    // |a/b| = |a.num| * b.den / (|b.num| * a.den), toward zero.
    let numer = mul_u128(a.num.unsigned_abs(), b.den);
    let denom = mul_u128(b.num.unsigned_abs(), a.den);
    let (q, _) = numer.div_rem(denom)?;
    let neg = (a.num < 0) ^ (b.num < 0);
    crate::wide::fit_i128(neg, q)
}

pub(crate) fn rem_parts(a: RatioParts, b: RatioParts) -> Result<RatioParts, MoneyError> {
    let q = trunc_quot(a, b)?;
    let q_neg = q < 0;
    let q_mag = q.unsigned_abs();
    let product = mul_parts_factor(b, q_neg, q_mag, 1)?;
    sub_parts(a, product)
}

impl StoreOps for Ratio<i128> {
    fn zero() -> Self::Raw {
        RatioParts { num: 0, den: 1 }
    }
    fn add(a: Self::Raw, b: Self::Raw) -> Result<Self::Raw, MoneyError> {
        add_parts(a, b)
    }
    fn sub(a: Self::Raw, b: Self::Raw) -> Result<Self::Raw, MoneyError> {
        sub_parts(a, b)
    }
    fn neg(a: Self::Raw) -> Result<Self::Raw, MoneyError> {
        neg_parts(a)
    }
    fn rem(a: Self::Raw, b: Self::Raw) -> Result<Self::Raw, MoneyError> {
        rem_parts(a, b)
    }
    fn ratio(a: Self::Raw, b: Self::Raw) -> Result<Fraction, MoneyError> {
        if b.num == 0 {
            return Err(MoneyError::DivisionByZero);
        }
        // (a/b) = (a.num * b.den) / (a.den * b.num)
        let num_mag = mul_u128(a.num.unsigned_abs(), b.den);
        let den_mag = mul_u128(a.den, b.num.unsigned_abs());
        let neg = (a.num < 0) ^ (b.num < 0);
        let reduced = reduce(Signed { neg, mag: num_mag }, den_mag)?;
        Ok(Fraction::from_reduced(reduced.num, reduced.den))
    }
    fn write_amount(
        raw: Self::Raw,
        _currency_scale: u8,
        f: &mut fmt::Formatter<'_>,
    ) -> fmt::Result {
        write!(f, "{}/{}", raw.num, raw.den)
    }
    fn eq_value_ratio(raw: Self::Raw, _currency_scale: u8) -> Result<(i128, u128), MoneyError> {
        Ok((raw.num, raw.den))
    }
    fn is_zero(raw: Self::Raw) -> bool {
        raw.num == 0
    }
    fn signum(raw: Self::Raw) -> i8 {
        raw.num.signum() as i8
    }
    fn abs(raw: Self::Raw) -> Result<Self::Raw, MoneyError> {
        Ok(RatioParts {
            num: raw.num.checked_abs().ok_or(MoneyError::Overflow)?,
            den: raw.den,
        })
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
    fn negation_and_subtraction_of_min_reduce() {
        let min_half = normalize(i128::MIN, 2).unwrap();
        let flipped = neg_parts(min_half).unwrap();
        assert_eq!(flipped.numerator(), 1i128 << 126);
        assert_eq!(flipped.denominator(), 1);
        let zero = sub_parts(min_half, min_half).unwrap();
        assert_eq!(zero.numerator(), 0);
    }
}
