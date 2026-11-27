//! Storage formats. Users do not implement [`Store`].
//!
//! [`CoreArithmetic`], [`SplitAllocate`], [`ScaleBy`], and [`ExactScaleBy`] are sealed capability
//! traits over store raw values. Implementations live on each store module;
//! blanket inherent methods live on [`Money`](crate::Money), [`AnyMoney`](crate::AnyMoney),
//! and [`CurrencyGuard`](crate::CurrencyGuard).

pub(crate) mod fixed;
pub(crate) mod minor;

pub(crate) mod split;

#[cfg(feature = "decimal")]
pub(crate) mod dec;
#[cfg(feature = "decimal")]
pub(crate) mod dec_arith;

pub use fixed::Fixed;
pub use minor::Minor;

#[cfg(feature = "decimal")]
pub use dec::Dec;

pub(crate) mod sealed {
    pub trait Sealed {
        const SCALE_CHECK: () = ();
    }
}

use crate::error::MoneyError;
use crate::round::Round;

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

/// Multiply or divide a store's raw amount by a scalar.
///
/// Approved scalars are [`i64`] and, with the `decimal` feature,
/// [`rust_decimal::Decimal`]. Like [`Store`], this trait is sealed so only
/// karats-provided stores implement it; it may be unsealed later to support
/// custom scalar types.
pub trait ScaleBy<Scl: Copy>: Store + sealed::Sealed {
    #[doc(hidden)]
    fn checked_mul_raw(raw: Self::Raw, scalar: Scl, round: Round) -> Result<Self::Raw, MoneyError>;
    #[doc(hidden)]
    fn checked_div_raw(raw: Self::Raw, scalar: Scl, round: Round) -> Result<Self::Raw, MoneyError>;
}

/// Store and scalar pair whose multiplication is exact without a [`Round`].
///
/// Marks combinations that may use [`Money`](crate::Money)'s `*` and `*=` operators
/// (`money * scalar`, `money *= scalar`). Pairs that can round or leave the store
/// lattice (for example `Decimal` on integer stores) implement [`ScaleBy`] only and
/// require [`Money::checked_mul`](crate::Money::checked_mul) with an explicit
/// [`Round`](crate::Round).
pub trait ExactScaleBy<Scl: Copy>: ScaleBy<Scl> {}