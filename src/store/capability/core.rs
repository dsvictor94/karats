use crate::error::MoneyError;
use crate::store::Store;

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