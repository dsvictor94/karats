//! Amounts. [`Money`] stores only the raw value. [`AnyMoney`](crate::AnyMoney) also stores a [`Currency`].
//!
//! Arithmetic, casts, and splitting are inherent methods delegated to store capabilities.
//!
//! [`Display`](core::fmt::Display) for a static amount is `CODE amount` (`USD 19.99`).
//! [`Debug`](core::fmt::Debug) prints the marker type name. Parse [`Display`] or serde
//! for a stable form.

#![allow(clippy::double_must_use, private_bounds)]

#[cfg(feature = "alloc")]
extern crate alloc;

use core::cmp::Ordering;
use core::fmt;
use core::hash::{Hash, Hasher};
use core::iter::Sum;
use core::marker::PhantomData;
use core::ops::{Add, AddAssign, Mul, MulAssign, Neg, Sub, SubAssign};

use crate::any_money::AnyMoney;
use crate::currency::{Currency, CurrencyKind, StaticCurrency};
use crate::error::{self, MoneyError};
use crate::round::Round;
use crate::store::{CoreArithmetic, ExactScaleBy, ScaleBy, SplitAllocate};
use crate::store::{Minor, Store};

/// An amount in currency `C` stored under `R`.
///
/// `#[repr(transparent)]` and a zero-sized phantom make this the same size and
/// ABI as [`R::Raw`](crate::Store::Raw). The phantom is invariant in `C`, so two
/// [`BrandedCurrency`](crate::BrandedCurrency) brands are distinct per lifetime.
///
/// The default store is [`Minor<i64>`](crate::Minor): `Money<Usd>` counts USD minor units.
/// Ledger totals should use [`Minor<i128>`](crate::Minor). Values are [`Copy`](Copy).
/// `+` and `-` panic on overflow in every profile. Scalar `*` is right-hand only
/// (`price * 3`) and only when [`ExactScaleBy`](crate::ExactScaleBy) holds.
/// Product and quotient take a scalar ([`checked_mul`](Self::checked_mul),
/// [`checked_div`](Self::checked_div)).
#[repr(transparent)]
pub struct Money<C: CurrencyKind, R: Store = Minor<i64>> {
    pub(crate) raw: R::Raw,
    _currency: PhantomData<fn(C) -> C>,
}

impl<C: CurrencyKind, R: Store> Money<C, R> {
    pub(crate) const fn new_raw(raw: R::Raw) -> Self {
        let () = <R as crate::store::sealed::Sealed>::SCALE_CHECK;
        Self {
            raw,
            _currency: PhantomData,
        }
    }

    /// Stored raw amount for store `R`.
    ///
    /// A minor-unit count for [`Minor`](crate::Minor), a scaled integer for
    /// [`Fixed`](crate::Fixed), and `rust_decimal::Decimal` for `Dec`
    /// (feature `decimal`).
    pub fn raw(self) -> R::Raw {
        self.raw
    }
}

impl<C: StaticCurrency, R: Store> Money<C, R> {
    /// Creates a value from the store's raw representation.
    ///
    /// Stores `raw` as given (no scaling). [`Minor<i128>`](crate::Minor) values outside `i64`
    /// use this instead of [`from_minor`](Self::from_minor). Branded amounts use
    /// [`CurrencyGuard::from_raw`](crate::CurrencyGuard::from_raw). A
    /// [`Fixed`](crate::Fixed) scale above [`MAX_CURRENCY_SCALE`](crate::MAX_CURRENCY_SCALE)
    /// fails to compile when a value is built.
    ///
    /// # Examples
    ///
    /// ```
    /// use karats::{define_currency, Money};
    ///
    /// define_currency!(Usd, "USD", 2);
    /// let cents = Money::<Usd>::from_raw(1_999);
    /// assert_eq!(cents.raw(), 1_999);
    /// ```
    pub fn from_raw(raw: R::Raw) -> Self {
        Self::new_raw(raw)
    }
}

impl<C: CurrencyKind, R: Store> Copy for Money<C, R> {}

impl<C: CurrencyKind, R: Store> Clone for Money<C, R> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<C, R> PartialEq for Money<C, R>
where
    C: CurrencyKind,
    R: Store,
    R::Raw: PartialEq,
{
    fn eq(&self, other: &Self) -> bool {
        self.raw == other.raw
    }
}

impl<C, R> Eq for Money<C, R>
where
    C: CurrencyKind,
    R: Store,
    R::Raw: Eq,
{
}

impl<C, R> PartialOrd for Money<C, R>
where
    C: CurrencyKind,
    R: Store,
    R::Raw: PartialOrd,
{
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        self.raw.partial_cmp(&other.raw)
    }
}

impl<C, R> Ord for Money<C, R>
where
    C: CurrencyKind,
    R: Store,
    R::Raw: Ord,
{
    fn cmp(&self, other: &Self) -> Ordering {
        self.raw.cmp(&other.raw)
    }
}

impl<C, R> Hash for Money<C, R>
where
    C: CurrencyKind,
    R: Store,
    R::Raw: Hash,
{
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.raw.hash(state);
    }
}

impl<C, R> fmt::Debug for Money<C, R>
where
    C: CurrencyKind,
    R: Store,
    R::Raw: fmt::Debug,
{
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Money")
            .field("raw", &self.raw)
            .field("currency", &core::any::type_name::<C>())
            .finish()
    }
}

impl<C, R> Money<C, R>
where
    C: StaticCurrency,
    R: Store,
{
    /// The marker's [`StaticCurrency::INFO`].
    ///
    /// Reads `C::INFO` only. For [`BrandedCurrency`](crate::BrandedCurrency), use
    /// [`CurrencyGuard::currency`](crate::CurrencyGuard::currency) for code and scale.
    pub fn currency(self) -> &'static Currency<'static> {
        let _ = self;
        C::INFO
    }

    /// Copies this amount next to `C::INFO`.
    ///
    /// The result borrows the marker's `'static` [`Currency`](crate::Currency).
    pub fn to_any(self) -> AnyMoney<'static, R> {
        AnyMoney {
            currency: *C::INFO,
            raw: self.raw,
        }
    }
}

impl<C: StaticCurrency, R: Store> From<Money<C, R>> for AnyMoney<'static, R> {
    fn from(value: Money<C, R>) -> Self {
        value.to_any()
    }
}

impl<C: CurrencyKind, S> Money<C, S>
where
    S: Store + CoreArithmetic,
{
    #[must_use]
    /// Adds `rhs`.
    ///
    /// Both amounts share `C` and `R`.
    ///
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] when the sum does not fit in the store.
    ///
    /// # Examples
    ///
    /// ```
    /// use karats::{define_currency, Money, MoneyError};
    ///
    /// define_currency!(Usd, "USD", 2);
    /// let max = Money::<Usd>::from_minor(i64::MAX);
    /// assert_eq!(
    ///     max.checked_add(Money::<Usd>::from_minor(1)),
    ///     Err(MoneyError::Overflow)
    /// );
    /// ```
    pub fn checked_add(self, rhs: Self) -> Result<Self, MoneyError> {
        S::checked_add_raw(self.raw, rhs.raw).map(Self::new_raw)
    }
    #[must_use]
    /// Subtracts `rhs`.
    ///
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] when the operation does not fit.
    pub fn checked_sub(self, rhs: Self) -> Result<Self, MoneyError> {
        S::checked_sub_raw(self.raw, rhs.raw).map(Self::new_raw)
    }
    #[must_use]
    /// Negates this amount.
    ///
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] when the negation does not fit, including
    /// for `i64::MIN` and `i128::MIN`.
    ///
    /// # Examples
    ///
    /// ```
    /// use karats::{define_currency, Money, MoneyError};
    ///
    /// define_currency!(Usd, "USD", 2);
    /// assert_eq!(
    ///     Money::<Usd>::from_minor(i64::MIN).checked_neg(),
    ///     Err(MoneyError::Overflow)
    /// );
    /// ```
    pub fn checked_neg(self) -> Result<Self, MoneyError> {
        S::checked_neg_raw(self.raw).map(Self::new_raw)
    }
    #[must_use]
    /// Remainder of this amount divided by `rhs`.
    ///
    /// The sign matches `self`, as with Rust `%`. On integer stores, `i64::MIN`
    /// divided by `-1` is `Ok(0)`. On `Dec` the remainder can also
    /// overflow the decimal coefficient.
    ///
    /// # Errors
    ///
    /// Returns [`MoneyError::DivisionByZero`] when `rhs` is zero, and
    /// [`MoneyError::Overflow`] when a `Dec` remainder does not fit.
    ///
    /// # Examples
    ///
    /// ```
    /// # fn main() -> Result<(), karats::MoneyError> {
    /// use karats::{define_currency, Money, MoneyError};
    ///
    /// define_currency!(Usd, "USD", 2);
    /// let cents = Money::<Usd>::from_minor(-5);
    /// assert_eq!(cents.checked_rem(Money::<Usd>::from_minor(2))?.raw(), -1);
    /// assert_eq!(
    ///     Money::<Usd>::from_minor(i64::MIN)
    ///         .checked_rem(Money::<Usd>::from_minor(-1))?
    ///         .raw(),
    ///     0
    /// );
    /// assert_eq!(
    ///     cents.checked_rem(Money::<Usd>::from_minor(0)),
    ///     Err(MoneyError::DivisionByZero)
    /// );
    /// # Ok(())
    /// # }
    /// ```
    pub fn checked_rem(self, rhs: Self) -> Result<Self, MoneyError> {
        S::checked_rem_raw(self.raw, rhs.raw).map(Self::new_raw)
    }
    #[must_use]
    /// Exact share of `rhs` represented by `self`: `self / rhs` as a [`crate::Ratio`].
    ///
    /// Both operands must use the same store `S`. On [`Minor`](crate::Minor) and
    /// [`Fixed`](crate::Fixed) the currency scale is not consulted: the raw
    /// integers define the quotient. On `Dec`, differing `Decimal::scale()`
    /// values on the two operands are folded into the ratio.
    ///
    /// There is no `Div` operator between two amounts; use this method.
    ///
    /// # Errors
    ///
    /// Returns [`MoneyError::DivisionByZero`] when `rhs` is zero and
    /// [`MoneyError::Overflow`] when the reduced quotient does not fit in
    /// [`crate::Ratio`].
    ///
    /// # Examples
    ///
    /// ```
    /// # fn main() -> Result<(), karats::MoneyError> {
    /// use karats::{define_currency, Money, Ratio, Round};
    ///
    /// define_currency!(Usd, "USD", 2);
    /// let total = Money::<Usd>::from_minor(100);
    /// let part = Money::<Usd>::from_minor(25);
    /// let share = part.checked_ratio(total)?;
    /// assert_eq!(share, Ratio::try_from_parts(1, 4).unwrap());
    /// assert_eq!(
    ///     total.checked_mul(share, Round::Unnecessary)?.raw(),
    ///     part.raw()
    /// );
    /// # Ok(())
    /// # }
    /// ```
    pub fn checked_ratio(self, rhs: Self) -> Result<crate::Ratio, MoneyError> {
        S::checked_ratio_raw(self.raw, rhs.raw)
    }
    /// Reports whether the stored amount is zero.
    pub fn is_zero(self) -> bool {
        S::is_zero_raw(self.raw)
    }
    /// Reports whether the stored amount is greater than zero.
    pub fn is_positive(self) -> bool {
        S::is_positive_raw(self.raw)
    }
    /// Reports whether the stored amount is less than zero.
    pub fn is_negative(self) -> bool {
        S::is_negative_raw(self.raw)
    }
    /// Returns `-1`, `0`, or `1` according to the sign of the stored amount.
    pub fn signum(self) -> i8 {
        S::signum_raw(self.raw)
    }
    #[must_use]
    /// Absolute value of this amount.
    ///
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] when the operation does not fit.
    pub fn checked_abs(self) -> Result<Self, MoneyError> {
        S::checked_abs_raw(self.raw).map(Self::new_raw)
    }
    #[must_use]
    /// Multiplies by `scalar`, using the rounding mode when the exact product needs rounding.
    ///
    /// Requires [`ScaleBy<Scl>`](crate::ScaleBy). An `i64` product on [`Minor`](crate::Minor)
    /// or [`Fixed`](crate::Fixed) is exact when it fits: `round` is ignored in that case.
    /// On `Dec`, and for a `Decimal` scalar, one rounding is applied when the exact
    /// coefficient or scale does not fit. A [`crate::Ratio`] scalar on any store applies one
    /// rounding from the exact rational when the result is not exact.
    ///
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] when the product does not fit, and
    /// [`MoneyError::Inexact`] when the rounding mode is [`Round::Unnecessary`] and a nonzero
    /// digit would be discarded. When the exact product is not an integer and does not fit,
    /// [`Round::Unnecessary`] returns [`MoneyError::Inexact`].
    /// On `Dec`, a coefficient with magnitude at or above `2^96` yields
    /// [`MoneyError::Overflow`] even under [`Round::Unnecessary`]; [`Minor`](crate::Minor) and
    /// [`Fixed`](crate::Fixed) report [`MoneyError::Inexact`] before [`MoneyError::Overflow`].
    ///
    /// # Examples
    ///
    /// ```
    /// # fn main() -> Result<(), karats::MoneyError> {
    /// use karats::{define_currency, Money, MoneyError, Round};
    ///
    /// define_currency!(Usd, "USD", 2);
    /// let price = Money::<Usd>::from_minor(100);
    /// assert_eq!(price.checked_mul(3, Round::Unnecessary)?.raw(), 300);
    /// assert_eq!(
    ///     Money::<Usd>::from_minor(i64::MAX).checked_mul(2, Round::Down),
    ///     Err(MoneyError::Overflow)
    /// );
    /// # Ok(())
    /// # }
    /// ```
    pub fn checked_mul<Scl>(self, scalar: Scl, round: Round) -> Result<Self, MoneyError>
    where
        Scl: Copy,
        S: ScaleBy<Scl>,
    {
        S::checked_mul_raw(self.raw, scalar, round).map(Self::new_raw)
    }
    #[must_use]
    /// Divides by `scalar`, rounding the quotient with the rounding mode.
    ///
    /// Requires [`ScaleBy<Scl>`](crate::ScaleBy).
    ///
    /// # Errors
    ///
    /// Returns [`MoneyError::DivisionByZero`] when `scalar` is zero,
    /// [`MoneyError::Inexact`] when the rounding mode is [`Round::Unnecessary`] and the
    /// quotient is not exact, and [`MoneyError::Overflow`] when the result does not fit.
    /// On `Dec`, a coefficient with magnitude at or above `2^96` yields
    /// [`MoneyError::Overflow`] even under [`Round::Unnecessary`]; [`Minor`](crate::Minor) and
    /// [`Fixed`](crate::Fixed) report [`MoneyError::Inexact`] before [`MoneyError::Overflow`].
    ///
    /// # Examples
    ///
    /// Five minor units divided by two is 2.5. Half-even keeps the even quotient.
    /// Half-up moves away from zero.
    ///
    /// ```
    /// # fn main() -> Result<(), karats::MoneyError> {
    /// use karats::{define_currency, Money, MoneyError, Round};
    ///
    /// define_currency!(Usd, "USD", 2);
    /// let cents = Money::<Usd>::from_minor(5);
    /// assert_eq!(cents.checked_div(2, Round::HalfEven)?.raw(), 2);
    /// assert_eq!(cents.checked_div(2, Round::HalfUp)?.raw(), 3);
    /// assert_eq!(
    ///     cents.checked_div(2, Round::Unnecessary),
    ///     Err(MoneyError::Inexact)
    /// );
    /// assert_eq!(
    ///     cents.checked_div(0, Round::Down),
    ///     Err(MoneyError::DivisionByZero)
    /// );
    /// # Ok(())
    /// # }
    /// ```
    pub fn checked_div<Scl>(self, scalar: Scl, round: Round) -> Result<Self, MoneyError>
    where
        Scl: Copy,
        S: ScaleBy<Scl>,
    {
        S::checked_div_raw(self.raw, scalar, round).map(Self::new_raw)
    }
}

impl<C: CurrencyKind, S> Money<C, S>
where
    S: Store + SplitAllocate,
{
    #[must_use]
    /// Splits this amount into `N` parts that sum to the original.
    ///
    /// Equal split gives each part the same base share, then hands one leftover
    /// unit to the lowest indices. A negative amount keeps its sign on every part.
    /// Integer stores only ([`Minor`](crate::Minor) and [`Fixed`](crate::Fixed)).
    ///
    /// # Errors
    ///
    /// Returns [`MoneyError::SplitByZero`] when `N` is zero.
    ///
    /// # Examples
    ///
    /// ```
    /// # fn main() -> Result<(), karats::MoneyError> {
    /// use karats::{define_currency, Money, MoneyError};
    ///
    /// define_currency!(Usd, "USD", 2);
    /// assert_eq!(
    ///     Money::<Usd>::from_minor(5)
    ///         .split_array::<2>()?
    ///         .map(|part| part.raw()),
    ///     [3, 2]
    /// );
    /// assert_eq!(
    ///     Money::<Usd>::from_minor(-5)
    ///         .split_array::<2>()?
    ///         .map(|part| part.raw()),
    ///     [-3, -2]
    /// );
    /// assert_eq!(
    ///     Money::<Usd>::from_minor(1).split_array::<0>(),
    ///     Err(MoneyError::SplitByZero)
    /// );
    /// # Ok(())
    /// # }
    /// ```
    pub fn split_array<const N: usize>(self) -> Result<[Self; N], MoneyError> {
        let mut parts = crate::store::split::SplitParts::<S>::new(self.raw, N)?;
        Ok(core::array::from_fn(|_| {
            Self::new_raw(parts.next().expect("exact size iterator"))
        }))
    }
    /// Splits into `out.len()` parts that sum to this amount.
    ///
    /// # Errors
    ///
    /// Returns [`MoneyError::SplitByZero`] when `out` is empty.
    ///
    /// On error, `out` is left unchanged.
    pub fn split_into(self, out: &mut [Self]) -> Result<(), MoneyError> {
        let parts = crate::store::split::SplitParts::<S>::new(self.raw, out.len())?;
        for (slot, raw) in out.iter_mut().zip(parts) {
            *slot = Self::new_raw(raw);
        }
        Ok(())
    }
    /// Allocates this amount across `out` by largest remainder.
    ///
    /// Each weight `w_i` receives `(amount * w_i) / sum(weights)`, then leftover
    /// units go to the largest lost remainders. Ties break toward the lower index.
    /// A zero weight stays zero. On error, `out` is left unchanged.
    /// `weights.len()` must equal `out.len()`.
    ///
    /// # Errors
    ///
    /// Returns [`MoneyError::EmptyAllocation`] when `weights` is empty,
    /// [`MoneyError::ZeroWeightSum`] when the weights sum to zero.
    ///
    /// # Panics
    ///
    /// Panics when `weights.len()` does not match `out.len()`.
    ///
    /// # Examples
    ///
    /// Five minor units in the ratio 70:30 is `[4, 1]`. Swapping the weights gives
    /// `[2, 3]`: both remainders tie, so the earlier index takes the extra minor unit.
    ///
    /// ```
    /// # fn main() -> Result<(), karats::MoneyError> {
    /// use karats::{define_currency, Money, MoneyError};
    ///
    /// define_currency!(Usd, "USD", 2);
    /// let cash = Money::<Usd>::from_minor(5);
    /// let mut out = [Money::<Usd>::zero(), Money::<Usd>::zero()];
    /// cash.allocate_into(&[70, 30], &mut out)?;
    /// assert_eq!(out.map(|part| part.raw()), [4, 1]);
    /// cash.allocate_into(&[30, 70], &mut out)?;
    /// assert_eq!(out.map(|part| part.raw()), [2, 3]);
    ///
    /// let sentinel = Money::<Usd>::from_raw(7);
    /// let mut held = [sentinel, sentinel];
    /// assert_eq!(
    ///     cash.allocate_into(&[0, 0], &mut held),
    ///     Err(MoneyError::ZeroWeightSum)
    /// );
    /// assert_eq!(held, [sentinel, sentinel]);
    /// assert_eq!(
    ///     cash.allocate_into(&[], &mut []),
    ///     Err(MoneyError::EmptyAllocation)
    /// );
    /// # Ok(())
    /// # }
    /// ```
    #[must_use]
    pub fn allocate_into(self, weights: &[u32], out: &mut [Self]) -> Result<(), MoneyError> {
        assert_eq!(
            weights.len(),
            out.len(),
            "allocate_into: weights.len() must match out.len()"
        );
        let parts = crate::store::split::Allocation::<S>::new(self.raw, weights)?;
        for (slot, raw) in out.iter_mut().zip(parts) {
            *slot = Self::new_raw(raw);
        }
        Ok(())
    }
    #[cfg(feature = "alloc")]
    #[must_use]
    #[cfg_attr(docsrs, doc(cfg(feature = "alloc")))]
    /// Splits into `n` parts that sum to this amount.
    ///
    /// # Errors
    ///
    /// Returns [`MoneyError::SplitByZero`] when `n` is zero.
    pub fn split_vec(self, n: usize) -> Result<alloc::vec::Vec<Self>, MoneyError> {
        Ok(crate::store::split::SplitParts::<S>::new(self.raw, n)?
            .map(Self::new_raw)
            .collect())
    }
    #[cfg(feature = "alloc")]
    #[must_use]
    #[cfg_attr(docsrs, doc(cfg(feature = "alloc")))]
    /// Allocates this amount by largest remainder into a new vector.
    ///
    /// # Errors
    ///
    /// Returns [`MoneyError::EmptyAllocation`] when `weights` is empty,
    /// [`MoneyError::ZeroWeightSum`] when weights sum to zero.
    pub fn allocate_vec(self, weights: &[u32]) -> Result<alloc::vec::Vec<Self>, MoneyError> {
        Ok(
            crate::store::split::Allocation::<S>::new(self.raw, weights)?
                .map(Self::new_raw)
                .collect(),
        )
    }
}

impl<C: StaticCurrency, S> Money<C, S>
where
    S: Store + CoreArithmetic,
{
    /// Sums the items.
    ///
    /// An empty iterator is zero in `C`. This is only implemented for
    /// [`StaticCurrency`]. A brand uses [`CurrencyGuard::try_sum`](crate::CurrencyGuard::try_sum).
    ///
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] when the sum does not fit.
    ///
    /// # Examples
    ///
    /// ```
    /// # fn main() -> Result<(), karats::MoneyError> {
    /// use karats::{define_currency, Money, MoneyError};
    ///
    /// define_currency!(Usd, "USD", 2);
    /// let rows = [
    ///     Money::<Usd>::from_minor(100),
    ///     Money::<Usd>::from_minor(50),
    /// ];
    /// assert_eq!(Money::try_sum(rows)?.raw(), 150);
    /// assert_eq!(Money::<Usd>::try_sum(core::iter::empty())?.raw(), 0);
    /// assert_eq!(
    ///     Money::try_sum([Money::<Usd>::from_minor(i64::MAX), Money::<Usd>::from_minor(1)]),
    ///     Err(MoneyError::Overflow)
    /// );
    /// # Ok(())
    /// # }
    /// ```
    #[must_use]
    pub fn try_sum(iter: impl IntoIterator<Item = Self>) -> Result<Self, MoneyError> {
        let mut acc = Self::new_raw(S::zero_raw());
        for item in iter {
            acc = acc.checked_add(item)?;
        }
        Ok(acc)
    }
}

impl<C: CurrencyKind, S> Add for Money<C, S>
where
    S: Store + CoreArithmetic,
{
    type Output = Self;
    /// Adds two amounts of the same currency and store.
    ///
    /// # Panics
    ///
    /// Panics on overflow, in debug and release. Same condition as
    /// [`Money::checked_add`](Self::checked_add).
    ///
    /// ```should_panic
    /// use karats::{define_currency, Money};
    /// define_currency!(Usd, "USD", 2);
    /// let max = Money::<Usd>::from_minor(i64::MAX);
    /// let _ = max + Money::<Usd>::from_minor(1);
    /// ```
    fn add(self, rhs: Self) -> Self {
        self.checked_add(rhs).expect("money addition overflowed")
    }
}

impl<C: CurrencyKind, S> Sub for Money<C, S>
where
    S: Store + CoreArithmetic,
{
    type Output = Self;
    /// Subtracts two amounts of the same currency and store.
    ///
    /// # Panics
    ///
    /// Panics on overflow, in debug and release. Same condition as
    /// [`Money::checked_sub`](Self::checked_sub).
    fn sub(self, rhs: Self) -> Self {
        self.checked_sub(rhs).expect("money subtraction overflowed")
    }
}

impl<C: CurrencyKind, S> Neg for Money<C, S>
where
    S: Store + CoreArithmetic,
{
    type Output = Self;
    /// Negates this amount.
    ///
    /// # Panics
    ///
    /// Panics on overflow, in debug and release, including `-i64::MIN` and
    /// `-i128::MIN`. Same condition as [`Money::checked_neg`](Self::checked_neg).
    fn neg(self) -> Self {
        self.checked_neg().expect("money negation overflowed")
    }
}

impl<C: CurrencyKind, S, Scl: Copy> Mul<Scl> for Money<C, S>
where
    S: Store + CoreArithmetic + ExactScaleBy<Scl>,
{
    type Output = Self;
    /// Multiplies on the right by `rhs` (`amount * scalar`).
    ///
    /// Requires [`ExactScaleBy`](crate::ExactScaleBy).
    ///
    /// # Panics
    ///
    /// Panics when the exact product does not fit, or when keeping it would drop
    /// a nonzero digit. On `Dec` that includes a coefficient that
    /// does not fit in 96 bits or a scale above 28. Same condition as
    /// [`Money::checked_mul`](Self::checked_mul) with [`Round::Unnecessary`](crate::Round::Unnecessary).
    fn mul(self, rhs: Scl) -> Self {
        error::expect_mul_exact(self.checked_mul(rhs, Round::Unnecessary))
    }
}

impl<C: CurrencyKind, S> AddAssign for Money<C, S>
where
    S: Store + CoreArithmetic,
{
    /// Adds `rhs` into this binding.
    ///
    /// # Panics
    ///
    /// Panics on overflow, in debug and release. Same condition as `+`.
    fn add_assign(&mut self, rhs: Self) {
        *self = self.checked_add(rhs).expect("money addition overflowed");
    }
}

impl<C: CurrencyKind, S> SubAssign for Money<C, S>
where
    S: Store + CoreArithmetic,
{
    /// Subtracts `rhs` from this binding.
    ///
    /// # Panics
    ///
    /// Panics on overflow, in debug and release. Same condition as `-`.
    fn sub_assign(&mut self, rhs: Self) {
        *self = self.checked_sub(rhs).expect("money subtraction overflowed");
    }
}

impl<C: CurrencyKind, S, Scl: Copy> MulAssign<Scl> for Money<C, S>
where
    S: Store + CoreArithmetic + ExactScaleBy<Scl>,
{
    /// Multiplies this binding on the right by `rhs`.
    ///
    /// # Panics
    ///
    /// Panics when the exact product does not fit. Same condition as `*`.
    fn mul_assign(&mut self, rhs: Scl) {
        *self = error::expect_mul_exact(self.checked_mul(rhs, Round::Unnecessary));
    }
}

impl<C: StaticCurrency, S> Sum for Money<C, S>
where
    S: Store + CoreArithmetic,
{
    /// Sums the iterator, starting from zero.
    ///
    /// Only for [`StaticCurrency`]. Branded amounts use
    /// [`CurrencyGuard::sum`](crate::CurrencyGuard::sum).
    ///
    /// # Panics
    ///
    /// Panics when any addition overflows. Same condition as `+`.
    fn sum<I: Iterator<Item = Self>>(iter: I) -> Self {
        iter.fold(Self::new_raw(S::zero_raw()), |acc, item| acc + item)
    }
}

#[cfg(test)]
mod split_into_tests {
    use super::*;
    use crate::{MoneyError, define_currency};

    define_currency!(TUsd, "TUSD", 2);

    fn sentinel() -> Money<TUsd> {
        Money::from_raw(0xdead)
    }

    #[test]
    fn split_into_err_leaves_out_unchanged() {
        let cash = Money::<TUsd>::from_minor(100);
        let mut out: [Money<TUsd>; 0] = [];
        assert_eq!(cash.split_into(&mut out), Err(MoneyError::SplitByZero));
    }

    #[test]
    fn allocate_into_err_leaves_out_unchanged() {
        let cash = Money::<TUsd>::from_minor(100);
        let mut out = [sentinel(), sentinel()];
        assert_eq!(
            cash.allocate_into(&[0, 0], &mut out),
            Err(MoneyError::ZeroWeightSum)
        );
        assert_eq!(out, [sentinel(), sentinel()]);

        let mut empty: [Money<TUsd>; 0] = [];
        assert_eq!(
            cash.allocate_into(&[], &mut empty),
            Err(MoneyError::EmptyAllocation)
        );
    }
}
