//! Integer division with a single rounding decision.

use crate::error::MoneyError;
#[cfg(feature = "decimal")]
use crate::math::u256::U256;
use crate::math::fit_i128_u128;
use crate::round::{self, Round};

/// Native toward-zero `i64` division, then one rounding decision.
pub(crate) fn div_i64_i64(a: i64, b: i64, round: Round) -> Result<i64, MoneyError> {
    if b == 0 {
        return Err(MoneyError::DivisionByZero);
    }
    let quot = a.checked_div(b).ok_or(MoneyError::Overflow)?;
    let rem = a % b;
    if rem == 0 {
        return Ok(quot);
    }
    let neg = (a < 0) ^ (b < 0);
    let bump = round::should_bump(
        (quot & 1) != 0,
        neg,
        round,
        round::half_u128(u128::from(rem.unsigned_abs()), u128::from(b.unsigned_abs())),
    )?;
    if !bump {
        return Ok(quot);
    }
    if neg {
        quot.checked_sub(1).ok_or(MoneyError::Overflow)
    } else {
        quot.checked_add(1).ok_or(MoneyError::Overflow)
    }
}

#[inline]
pub(crate) fn div_i128_i64(a: i128, b: i64, round: Round) -> Result<i128, MoneyError> {
    if b == 0 {
        return Err(MoneyError::DivisionByZero);
    }
    let divisor = i128::from(b);
    let quot = a.checked_div(divisor).ok_or(MoneyError::Overflow)?;
    let rem = a % divisor;
    if rem == 0 {
        return Ok(quot);
    }
    let neg = (a < 0) ^ (b < 0);
    let bump = round::should_bump(
        (quot & 1) != 0,
        neg,
        round,
        round::half_u128(rem.unsigned_abs(), divisor.unsigned_abs()),
    )?;
    if !bump {
        return Ok(quot);
    }
    if neg {
        quot.checked_sub(1).ok_or(MoneyError::Overflow)
    } else {
        quot.checked_add(1).ok_or(MoneyError::Overflow)
    }
}

/// Divide an `i128` by a positive `u128` magnitude with one rounding.
pub(in crate::math) fn div_i128_by_u128(a: i128, den: u128, round: Round) -> Result<i128, MoneyError> {
    if den == 0 {
        return Err(MoneyError::DivisionByZero);
    }
    let neg = a < 0;
    let mag = a.unsigned_abs();
    finish_i128(neg, mag / den, mag % den, den, round)
}

/// Apply [`should_bump`] to an unsigned truncated quotient and fit `i64`.
#[cfg(feature = "decimal")]
pub(crate) fn finish_i64(
    neg: bool,
    quot: u128,
    rem: u128,
    den: u128,
    round: Round,
) -> Result<i64, MoneyError> {
    let wide = finish_i128(neg, quot, rem, den, round)?;
    i64::try_from(wide).map_err(|_| MoneyError::Overflow)
}

/// Apply [`should_bump`] to an unsigned truncated quotient and fit `i128`.
pub(crate) fn finish_i128(
    neg: bool,
    quot: u128,
    rem: u128,
    den: u128,
    round: Round,
) -> Result<i128, MoneyError> {
    let mag = if rem != 0 {
        let bump = round::should_bump((quot & 1) == 1, neg, round, round::half_u128(rem, den))?;
        if bump {
            quot.checked_add(1).ok_or(MoneyError::Overflow)?
        } else {
            quot
        }
    } else {
        quot
    };
    fit_i128_u128(neg, mag)
}

/// Apply rounding to a 256-bit truncated quotient.
#[cfg(feature = "decimal")]
pub(crate) fn finish_u256(
    neg: bool,
    quot: U256,
    rem: u128,
    den: u128,
    round: Round,
) -> Result<i128, MoneyError> {
    let quot = if rem != 0 {
        let bump = round::should_bump(quot.is_odd(), neg, round, round::half_u128(rem, den))?;
        if bump {
            quot.checked_add_u128(1)?
        } else {
            quot
        }
    } else {
        quot
    };
    if quot.hi() != 0 {
        return Err(MoneyError::Overflow);
    }
    fit_i128_u128(neg, quot.lo())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn decide(numer: i32, den: u128, round: Round) -> i128 {
        let neg = numer < 0;
        let numer = u128::from(numer.unsigned_abs());
        finish_i128(neg, numer / den, numer % den, den, round).unwrap()
    }

    fn row(numer: i32, den: u128, expected: [i128; 9]) {
        let modes = [
            Round::HalfEven,
            Round::HalfUp,
            Round::HalfDown,
            Round::HalfCeiling,
            Round::HalfFloor,
            Round::Up,
            Round::Down,
            Round::Ceiling,
            Round::Floor,
        ];
        for (mode, exp) in modes.into_iter().zip(expected) {
            assert_eq!(decide(numer, den, mode), exp, "{numer}/{den} via {mode:?}");
        }
    }

    #[test]
    fn rounding_table() {
        row(3, 2, [2, 2, 1, 2, 1, 2, 1, 2, 1]);
        row(5, 2, [2, 3, 2, 3, 2, 3, 2, 3, 2]);
        row(-3, 2, [-2, -2, -1, -1, -2, -2, -1, -1, -2]);
        row(-5, 2, [-2, -3, -2, -2, -3, -3, -2, -2, -3]);
        row(11, 10, [1, 1, 1, 1, 1, 2, 1, 2, 1]);
        row(-11, 10, [-1, -1, -1, -1, -1, -2, -1, -1, -2]);
    }

    #[test]
    fn unnecessary_rejects_nonzero_remainder() {
        assert_eq!(finish_i128(false, 5, 0, 2, Round::Unnecessary).unwrap(), 5);
        assert_eq!(
            finish_i128(false, 0, 1, 2, Round::Unnecessary),
            Err(MoneyError::Inexact)
        );
    }

    #[test]
    fn integer_mul_uses_checked_native_mul() {
        use crate::currency::CurrencyKind;
        use crate::money::Money;
        use crate::store::Minor;

        #[derive(Copy, Clone)]
        struct Marker;
        impl crate::currency::sealed::Sealed for Marker {}
        impl CurrencyKind for Marker {}

        fn minor(raw: i64) -> Money<Marker, Minor<i64>> {
            Money::new_raw(raw)
        }

        assert_eq!(
            minor(100)
                .checked_mul(3i64, Round::Unnecessary)
                .unwrap()
                .raw(),
            300
        );
        assert_eq!(
            minor(i64::MAX).checked_mul(2i64, Round::Down),
            Err(MoneyError::Overflow)
        );
        assert_eq!(
            minor(1)
                .checked_mul(i64::MIN, Round::Unnecessary)
                .unwrap()
                .raw(),
            i64::MIN
        );
        assert_eq!(
            minor(-1).checked_mul(i64::MIN, Round::Down),
            Err(MoneyError::Overflow)
        );
    }

    #[test]
    fn integer_div_uses_native_quot_rem() {
        use crate::currency::CurrencyKind;
        use crate::money::Money;
        use crate::store::Minor;

        #[derive(Copy, Clone)]
        struct Marker;
        impl crate::currency::sealed::Sealed for Marker {}
        impl CurrencyKind for Marker {}

        fn minor(raw: i64) -> Money<Marker, Minor<i64>> {
            Money::new_raw(raw)
        }

        assert_eq!(minor(10).checked_div(3i64, Round::Down).unwrap().raw(), 3);
        assert_eq!(minor(10).checked_div(3i64, Round::Up).unwrap().raw(), 4);
        assert_eq!(
            minor(i64::MIN).checked_div(-1i64, Round::Down),
            Err(MoneyError::Overflow)
        );
        assert_eq!(
            Money::<Marker, Minor<i128>>::new_raw(i128::MIN)
                .checked_div(2i64, Round::Down)
                .unwrap()
                .raw(),
            i128::MIN / 2
        );
    }

    #[test]
    fn native_i64_division_handles_min() {
        assert_eq!(
            div_i64_i64(i64::MIN, -1, Round::Down),
            Err(MoneyError::Overflow)
        );
        assert_eq!(
            div_i64_i64(i64::MIN, 2, Round::Down).unwrap(),
            i64::MIN / 2
        );
        assert_eq!(
            div_i128_by_u128(i128::MIN, 2, Round::Down).unwrap(),
            i128::MIN / 2
        );
    }
}
