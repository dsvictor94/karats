use crate::error::MoneyError;
use crate::store::{Fixed, Minor, Store};
use crate::store::minor::{rem_i128, rem_i64};

/// Checked arithmetic and sign queries on a store's raw representation.
pub(crate) trait CoreArithmetic: Store {
    fn checked_add_raw(lhs: Self::Raw, rhs: Self::Raw) -> Result<Self::Raw, MoneyError>;
    fn checked_sub_raw(lhs: Self::Raw, rhs: Self::Raw) -> Result<Self::Raw, MoneyError>;
    fn checked_neg_raw(raw: Self::Raw) -> Result<Self::Raw, MoneyError>;
    fn checked_rem_raw(lhs: Self::Raw, rhs: Self::Raw) -> Result<Self::Raw, MoneyError>;
    fn is_zero_raw(raw: Self::Raw) -> bool;
    fn is_positive_raw(raw: Self::Raw) -> bool;
    fn is_negative_raw(raw: Self::Raw) -> bool;
    fn signum_raw(raw: Self::Raw) -> i8;
    fn checked_abs_raw(raw: Self::Raw) -> Result<Self::Raw, MoneyError>;
}

impl CoreArithmetic for Minor<i64> {
    fn checked_add_raw(lhs: i64, rhs: i64) -> Result<i64, MoneyError> {
        lhs.checked_add(rhs).ok_or(MoneyError::Overflow)
    }
    fn checked_sub_raw(lhs: i64, rhs: i64) -> Result<i64, MoneyError> {
        lhs.checked_sub(rhs).ok_or(MoneyError::Overflow)
    }
    fn checked_neg_raw(raw: i64) -> Result<i64, MoneyError> {
        raw.checked_neg().ok_or(MoneyError::Overflow)
    }
    fn checked_rem_raw(lhs: i64, rhs: i64) -> Result<i64, MoneyError> {
        rem_i64(lhs, rhs)
    }
    fn is_zero_raw(raw: i64) -> bool {
        raw == 0
    }
    fn is_positive_raw(raw: i64) -> bool {
        raw > 0
    }
    fn is_negative_raw(raw: i64) -> bool {
        raw < 0
    }
    fn signum_raw(raw: i64) -> i8 {
        raw.signum() as i8
    }
    fn checked_abs_raw(raw: i64) -> Result<i64, MoneyError> {
        raw.checked_abs().ok_or(MoneyError::Overflow)
    }
}

impl CoreArithmetic for Minor<i128> {
    fn checked_add_raw(lhs: i128, rhs: i128) -> Result<i128, MoneyError> {
        lhs.checked_add(rhs).ok_or(MoneyError::Overflow)
    }
    fn checked_sub_raw(lhs: i128, rhs: i128) -> Result<i128, MoneyError> {
        lhs.checked_sub(rhs).ok_or(MoneyError::Overflow)
    }
    fn checked_neg_raw(raw: i128) -> Result<i128, MoneyError> {
        raw.checked_neg().ok_or(MoneyError::Overflow)
    }
    fn checked_rem_raw(lhs: i128, rhs: i128) -> Result<i128, MoneyError> {
        rem_i128(lhs, rhs)
    }
    fn is_zero_raw(raw: i128) -> bool {
        raw == 0
    }
    fn is_positive_raw(raw: i128) -> bool {
        raw > 0
    }
    fn is_negative_raw(raw: i128) -> bool {
        raw < 0
    }
    fn signum_raw(raw: i128) -> i8 {
        raw.signum() as i8
    }
    fn checked_abs_raw(raw: i128) -> Result<i128, MoneyError> {
        raw.checked_abs().ok_or(MoneyError::Overflow)
    }
}

impl<const SCALE: u8> CoreArithmetic for Fixed<i64, SCALE> {
    fn checked_add_raw(lhs: i64, rhs: i64) -> Result<i64, MoneyError> {
        Minor::<i64>::checked_add_raw(lhs, rhs)
    }
    fn checked_sub_raw(lhs: i64, rhs: i64) -> Result<i64, MoneyError> {
        Minor::<i64>::checked_sub_raw(lhs, rhs)
    }
    fn checked_neg_raw(raw: i64) -> Result<i64, MoneyError> {
        Minor::<i64>::checked_neg_raw(raw)
    }
    fn checked_rem_raw(lhs: i64, rhs: i64) -> Result<i64, MoneyError> {
        Minor::<i64>::checked_rem_raw(lhs, rhs)
    }
    fn is_zero_raw(raw: i64) -> bool {
        Minor::<i64>::is_zero_raw(raw)
    }
    fn is_positive_raw(raw: i64) -> bool {
        Minor::<i64>::is_positive_raw(raw)
    }
    fn is_negative_raw(raw: i64) -> bool {
        Minor::<i64>::is_negative_raw(raw)
    }
    fn signum_raw(raw: i64) -> i8 {
        Minor::<i64>::signum_raw(raw)
    }
    fn checked_abs_raw(raw: i64) -> Result<i64, MoneyError> {
        Minor::<i64>::checked_abs_raw(raw)
    }
}

impl<const SCALE: u8> CoreArithmetic for Fixed<i128, SCALE> {
    fn checked_add_raw(lhs: i128, rhs: i128) -> Result<i128, MoneyError> {
        Minor::<i128>::checked_add_raw(lhs, rhs)
    }
    fn checked_sub_raw(lhs: i128, rhs: i128) -> Result<i128, MoneyError> {
        Minor::<i128>::checked_sub_raw(lhs, rhs)
    }
    fn checked_neg_raw(raw: i128) -> Result<i128, MoneyError> {
        Minor::<i128>::checked_neg_raw(raw)
    }
    fn checked_rem_raw(lhs: i128, rhs: i128) -> Result<i128, MoneyError> {
        Minor::<i128>::checked_rem_raw(lhs, rhs)
    }
    fn is_zero_raw(raw: i128) -> bool {
        Minor::<i128>::is_zero_raw(raw)
    }
    fn is_positive_raw(raw: i128) -> bool {
        Minor::<i128>::is_positive_raw(raw)
    }
    fn is_negative_raw(raw: i128) -> bool {
        Minor::<i128>::is_negative_raw(raw)
    }
    fn signum_raw(raw: i128) -> i8 {
        Minor::<i128>::signum_raw(raw)
    }
    fn checked_abs_raw(raw: i128) -> Result<i128, MoneyError> {
        Minor::<i128>::checked_abs_raw(raw)
    }
}

#[cfg(feature = "decimal")]
mod dec {
    use super::*;
    use crate::store::Dec;
    use rust_decimal::Decimal;

    fn rem_dec(a: Decimal, b: Decimal) -> Result<Decimal, MoneyError> {
        if b.is_zero() {
            return Err(MoneyError::DivisionByZero);
        }
        a.checked_rem(b).ok_or(MoneyError::Overflow)
    }

    impl CoreArithmetic for Dec {
        fn checked_add_raw(lhs: Decimal, rhs: Decimal) -> Result<Decimal, MoneyError> {
            lhs.checked_add(rhs).ok_or(MoneyError::Overflow)
        }
        fn checked_sub_raw(lhs: Decimal, rhs: Decimal) -> Result<Decimal, MoneyError> {
            lhs.checked_sub(rhs).ok_or(MoneyError::Overflow)
        }
        fn checked_neg_raw(raw: Decimal) -> Result<Decimal, MoneyError> {
            Ok(-raw)
        }
        fn checked_rem_raw(lhs: Decimal, rhs: Decimal) -> Result<Decimal, MoneyError> {
            rem_dec(lhs, rhs)
        }
        fn is_zero_raw(raw: Decimal) -> bool {
            raw.is_zero()
        }
        fn is_positive_raw(raw: Decimal) -> bool {
            !raw.is_zero() && !raw.is_sign_negative()
        }
        fn is_negative_raw(raw: Decimal) -> bool {
            !raw.is_zero() && raw.is_sign_negative()
        }
        fn signum_raw(raw: Decimal) -> i8 {
            if raw.is_zero() {
                0
            } else if raw.is_sign_negative() {
                -1
            } else {
                1
            }
        }
        fn checked_abs_raw(raw: Decimal) -> Result<Decimal, MoneyError> {
            Ok(raw.abs())
        }
    }
}