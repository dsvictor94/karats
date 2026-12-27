//! Exact ratio from two integers in the same store.

use crate::error::MoneyError;
use crate::ratio::Ratio;

#[inline]
pub(crate) fn integer_checked_ratio_i64(lhs: i64, rhs: i64) -> Result<Ratio, MoneyError> {
    if rhs == 0 {
        return Err(MoneyError::DivisionByZero);
    }
    if lhs == 0 {
        return Ok(Ratio::ZERO);
    }
    Ratio::try_new(i128::from(lhs), i128::from(rhs))
}

#[inline]
pub(crate) fn integer_checked_ratio_i128(lhs: i128, rhs: i128) -> Result<Ratio, MoneyError> {
    if rhs == 0 {
        return Err(MoneyError::DivisionByZero);
    }
    if lhs == 0 {
        return Ok(Ratio::ZERO);
    }
    Ratio::try_new(lhs, rhs)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ratio::Ratio;

    const I128_MIN_U: u128 = 1u128 << 127;

    #[test]
    fn i64_basic() {
        assert_eq!(
            integer_checked_ratio_i64(6, 4),
            Ok(Ratio::try_from_parts(3, 2).unwrap())
        );
        assert_eq!(integer_checked_ratio_i64(0, 5), Ok(Ratio::ZERO));
        assert_eq!(
            integer_checked_ratio_i64(1, 0),
            Err(MoneyError::DivisionByZero)
        );
    }

    #[test]
    fn i128_extremes() {
        assert_eq!(
            integer_checked_ratio_i128(i128::MIN, i128::MIN),
            Ok(Ratio::ONE)
        );
        assert_eq!(
            integer_checked_ratio_i128(i128::MIN, -1),
            Err(MoneyError::Overflow)
        );
        assert_eq!(
            integer_checked_ratio_i128(1, i128::MIN),
            Ok(Ratio::try_from_parts(-1, I128_MIN_U).unwrap())
        );
    }
}
