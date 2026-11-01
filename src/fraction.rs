//! A reduced rational scalar. `875/10_000` is 8.75%. There is no percent type
//! and no basis-point type.

use crate::error::MoneyError;

/// Exact ratio `num/den` with `den > 0`, reduced by the greatest common divisor.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub struct Fraction {
    num: i128,
    den: u128,
}

impl Fraction {
    /// Rejects a zero denominator and reduces the fraction.
    pub const fn new(num: i128, den: u128) -> Result<Self, MoneyError> {
        if den == 0 {
            return Err(MoneyError::InvalidFraction);
        }
        if num == 0 {
            return Ok(Self { num: 0, den: 1 });
        }
        let g = gcd_const(num.unsigned_abs(), den);
        let den = den / g;
        let num = div_exact(num, g);
        Ok(Self { num, den })
    }

    pub(crate) const fn from_reduced(num: i128, den: u128) -> Self {
        Self { num, den }
    }

    pub const fn numerator(self) -> i128 {
        self.num
    }

    pub const fn denominator(self) -> u128 {
        self.den
    }
}

const fn gcd_const(mut a: u128, mut b: u128) -> u128 {
    while b != 0 {
        let r = a % b;
        a = b;
        b = r;
    }
    a
}

const fn div_exact(num: i128, g: u128) -> i128 {
    if num == i128::MIN && g == (1u128 << 127) {
        return -1;
    }
    num / g as i128
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reduces_and_rejects_zero() {
        let f = Fraction::new(875, 10_000).unwrap();
        assert_eq!(f.numerator(), 7);
        assert_eq!(f.denominator(), 80);
        assert_eq!(Fraction::new(1, 0), Err(MoneyError::InvalidFraction));
        assert_eq!(Fraction::new(0, 5).unwrap().denominator(), 1);
        assert_eq!(Fraction::new(-2, 4).unwrap().numerator(), -1);
    }
}
