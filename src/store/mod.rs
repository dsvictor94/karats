//! Storage formats. Users do not implement [`Store`].
//!
//! [`CoreArithmetic`] and [`SplitAllocate`] are sealed capability traits over store
//! raw values. Implementations live on each store module; blanket inherent methods
//! live on [`Money`](crate::Money), [`AnyMoney`](crate::AnyMoney), and
//! [`CurrencyGuard`](crate::CurrencyGuard).

pub(crate) mod fixed;
pub(crate) mod minor;

#[cfg(feature = "decimal")]
pub(crate) mod decimal;

pub use fixed::Fixed;
pub use minor::Minor;

#[cfg(feature = "decimal")]
pub use decimal::Dec;

pub(crate) mod sealed {
    pub trait Sealed {
        const SCALE_CHECK: () = ();
    }
}

use crate::error::MoneyError;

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

/// Equal split and weighted allocate on integer stores (`Dec` omits this capability).
pub(crate) trait SplitAllocate: CoreArithmetic {
    /// Computes truncating `(raw * num) / den` (toward zero) and the non-negative
    /// remainder magnitude `(|raw| * num) % den` (strictly less than `den`).
    fn mul_div_rem(raw: Self::Raw, num: u32, den: u128) -> Result<(Self::Raw, u128), MoneyError>;

    /// One raw unit (used to step parts away from zero when distributing leftover units).
    fn one_raw() -> Self::Raw;
}

/// How an amount is stored. The raw value is the only word inside [`crate::Money`].
pub trait Store: Copy + sealed::Sealed {
    type Raw: Copy;
}