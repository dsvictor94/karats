//! Storage formats. [`Store`] is sealed.
//!
//! [`ScaleBy`], [`ExactScaleBy`], [`CoreArithmetic`], and [`SplitAllocate`] are
//! sealed. Inherent methods on [`Money`](crate::Money), [`AnyMoney`](crate::AnyMoney),
//! and [`CurrencyGuard`](crate::CurrencyGuard) are the public surface.

pub(crate) mod fixed;
pub(crate) mod minor;

pub(crate) mod split;

#[cfg(feature = "decimal")]
pub(crate) mod dec;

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
use crate::ratio::Ratio;
use crate::round::Round;

/// Checked arithmetic, sign queries, and the zero raw value for a store.
///
/// Sealed. Implemented for [`Minor<i64>`](crate::Minor), [`Minor<i128>`](crate::Minor),
/// [`Fixed<i64, SCALE>`](crate::Fixed), [`Fixed<i128, SCALE>`](crate::Fixed), and,
/// with the `decimal` feature, `Dec`. Not implemented downstream.
pub trait CoreArithmetic: Store + sealed::Sealed {
    #[doc(hidden)]
    fn zero_raw() -> Self::Raw;
    #[doc(hidden)]
    fn checked_add_raw(lhs: Self::Raw, rhs: Self::Raw) -> Result<Self::Raw, MoneyError>;
    #[doc(hidden)]
    fn checked_sub_raw(lhs: Self::Raw, rhs: Self::Raw) -> Result<Self::Raw, MoneyError>;
    #[doc(hidden)]
    fn checked_neg_raw(raw: Self::Raw) -> Result<Self::Raw, MoneyError>;
    #[doc(hidden)]
    fn checked_rem_raw(lhs: Self::Raw, rhs: Self::Raw) -> Result<Self::Raw, MoneyError>;
    #[doc(hidden)]
    fn is_zero_raw(raw: Self::Raw) -> bool;
    #[doc(hidden)]
    fn is_positive_raw(raw: Self::Raw) -> bool;
    #[doc(hidden)]
    fn is_negative_raw(raw: Self::Raw) -> bool;
    #[doc(hidden)]
    fn signum_raw(raw: Self::Raw) -> i8;
    #[doc(hidden)]
    fn checked_abs_raw(raw: Self::Raw) -> Result<Self::Raw, MoneyError>;
}

/// Equal split and weighted allocate on integer stores.
///
/// Sealed. Implemented for [`Minor`](crate::Minor) and [`Fixed`](crate::Fixed),
/// both `i64` and `i128`. Not implemented for `Dec`: round onto an
/// integer store first, then split. Not implemented downstream.
pub trait SplitAllocate: CoreArithmetic {
    /// Computes truncating `(raw * num) / den` (toward zero) and the non-negative
    /// remainder magnitude `(|raw| * num) % den` (strictly less than `den`).
    #[doc(hidden)]
    fn mul_div_rem(raw: Self::Raw, num: u32, den: u128) -> Result<(Self::Raw, u128), MoneyError>;

    /// One raw unit (used to step parts away from zero when distributing leftover units).
    #[doc(hidden)]
    fn one_raw() -> Self::Raw;
}

/// How an amount is stored. The raw value is the only word inside [`crate::Money`].
///
/// Sealed. The implementors are:
///
/// - [`Minor<i64>`](Minor) and [`Minor<i128>`](Minor)
/// - [`Fixed<i64, SCALE>`](Fixed) and [`Fixed<i128, SCALE>`](Fixed), with
///   `SCALE` in `0..=`[`MAX_CURRENCY_SCALE`](crate::MAX_CURRENCY_SCALE)
/// - `Dec`, feature `decimal`
///
/// Sealed; implementors are listed above.
pub trait Store: Copy + sealed::Sealed {
    /// The only word stored in [`Money`](crate::Money) and [`AnyMoney`](crate::AnyMoney).
    ///
    /// `i64` or `i128` for [`Minor`] and [`Fixed`]. With the `decimal` feature,
    /// `Dec` stores a `rust_decimal::Decimal`.
    type Raw: Copy;

    /// Exact quotient of two raw amounts in this store as a [`Ratio`].
    #[doc(hidden)]
    fn checked_ratio_raw(lhs: Self::Raw, rhs: Self::Raw) -> Result<Ratio, MoneyError>;
}

/// Multiply or divide a store's raw amount by a scalar.
///
/// Sealed, same implementors as [`Store`]. Approved scalars are [`i64`],
/// [`crate::Ratio`], and, with the `decimal` feature, `rust_decimal::Decimal`.
/// Every store implements `ScaleBy<i64>` and `ScaleBy<Ratio>`. With `decimal`,
/// every store also implements `ScaleBy<Decimal>`. [`crate::Ratio`] is only
/// [`ScaleBy`], not [`ExactScaleBy`].
///
/// On `Dec`, scaling by a [`Ratio`](crate::Ratio) uses one rounding from the exact
/// rational product. Zero `rust_decimal::Decimal` amounts keep their scale. Coefficients that
/// do not fit in the 96-bit mantissa return [`MoneyError::Overflow`] even under
/// [`Round::Unnecessary`](crate::Round::Unnecessary); integer stores report
/// [`MoneyError::Inexact`](crate::MoneyError::Inexact) before overflow.
///
/// Callers use [`Money::checked_mul`](crate::Money::checked_mul) and
/// [`Money::checked_div`](crate::Money::checked_div). The raw methods exist so
/// those inherent methods can share one name.
pub trait ScaleBy<Scl: Copy>: Store + sealed::Sealed {
    /// `raw * scalar`, rounded with the rounding mode when the product is not exact.
    #[doc(hidden)]
    fn checked_mul_raw(raw: Self::Raw, scalar: Scl, round: Round) -> Result<Self::Raw, MoneyError>;
    /// `raw / scalar`, rounded with the rounding mode.
    #[doc(hidden)]
    fn checked_div_raw(raw: Self::Raw, scalar: Scl, round: Round) -> Result<Self::Raw, MoneyError>;
}

/// Store and scalar pair whose multiplication is exact without a [`Round`].
///
/// Sealed marker. Implemented for `i64` on every store. With the `decimal`
/// feature, also implemented for `rust_decimal::Decimal` on `Dec`
/// only. A `Decimal` scalar on [`Minor`] or [`Fixed`] implements [`ScaleBy`].
///
/// The marker enables `amount * scalar` and `amount *= scalar` on
/// [`Money`](crate::Money) and the matching right-hand operators on
/// [`AnyMoney`](crate::AnyMoney). [`crate::Ratio`] is only [`ScaleBy`], not
/// [`ExactScaleBy`].
pub trait ExactScaleBy<Scl: Copy>: ScaleBy<Scl> {}
