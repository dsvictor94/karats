use crate::error::MoneyError;
use crate::store::Store;

/// Checked arithmetic, sign queries, and the zero raw value for a store.
pub(crate) trait CoreArithmetic: Store {
    fn zero_raw() -> Self::Raw;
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