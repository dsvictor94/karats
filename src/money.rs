//! Amounts. [`Money`] stores only the raw value. [`AnyMoney`] also stores a [`Currency`].
//!
//! Arithmetic, casts, and splitting are inherent methods provided per store (see `store::capability`).
//!
//! [`Money`]'s [`Display`](core::fmt::Display) is stable (`USD 19.99`). [`Debug`] is
//! unstable and names the currency marker type.

use core::cmp::Ordering;
use core::fmt;
use core::hash::{Hash, Hasher};
use core::marker::PhantomData;

use crate::currency::{Currency, CurrencyKind, StaticCurrency};
use crate::error::MoneyError;
use crate::store::{Minor, Store};

/// An amount in currency `C` stored under `R`.
///
/// `#[repr(transparent)]` and a zero-sized phantom make this the same size and
/// ABI as `R::Raw`. The phantom is invariant in `C`, so two generativity brands
/// do not unify.
#[repr(transparent)]
pub struct Money<C: CurrencyKind, R: Store = Minor<i64>> {
    pub(crate) raw: R::Raw,
    _currency: PhantomData<fn(C) -> C>,
}

impl<C: CurrencyKind, R: Store> Money<C, R> {
    pub(crate) const fn new_raw(raw: R::Raw) -> Self {
        let _ = <R as crate::store::sealed::Sealed>::SCALE_CHECK;
        Self {
            raw,
            _currency: PhantomData,
        }
    }

    /// Stored raw amount for store `R`: subunit count for [`Minor`], scaled
    /// integer for [`Fixed`](crate::Fixed); with the `decimal` feature, `Dec` uses
    /// `rust_decimal::Decimal`.
    pub fn raw(self) -> R::Raw {
        self.raw
    }
}

impl<C: StaticCurrency, R: Store> Money<C, R> {
    /// Infallible constructor from the store's raw representation.
    ///
    /// Branded amounts use [`CurrencyGuard::from_raw`](crate::CurrencyGuard::from_raw).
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
    pub fn currency(self) -> &'static Currency<'static> {
        let _ = self;
        C::INFO
    }

    pub fn to_any(self) -> AnyMoney<'static, R> {
        AnyMoney {
            currency: *C::INFO,
            raw: self.raw,
        }
    }
}

/// `Money` is `repr(transparent)` over `R::Raw`, so a slice of amounts is a
/// slice of raw values.
pub(crate) fn raw_slice_mut<C: CurrencyKind, R: Store>(slice: &mut [Money<C, R>]) -> &mut [R::Raw] {
    let ptr = slice.as_mut_ptr() as *mut R::Raw;
    // SAFETY: `Money<C, R>` has the same layout as `R::Raw`. The phantom is a
    // ZST and the struct is `repr(transparent)`. The length is unchanged.
    unsafe { core::slice::from_raw_parts_mut(ptr, slice.len()) }
}

/// An amount plus the [`Currency`] it was denominated in.
///
/// There is no `+` operator. A mismatch is a [`MoneyError::CurrencyMismatch`],
/// which only `Result` can carry.
///
/// [`PartialOrd`] compares the raw amount when [`currency`](Self::currency) matches
/// (same code and scale) and returns `None` on a mismatch. There is no [`Ord`].
#[derive(Clone, Copy, Debug)]
pub struct AnyMoney<'a, R: Store = Minor<i64>> {
    pub(crate) currency: Currency<'a>,
    pub(crate) raw: R::Raw,
}

impl<'a, R: Store> AnyMoney<'a, R> {
    pub fn from_raw(currency: Currency<'a>, raw: R::Raw) -> Self {
        let _ = <R as crate::store::sealed::Sealed>::SCALE_CHECK;
        Self { currency, raw }
    }

    pub fn currency(self) -> Currency<'a> {
        self.currency
    }

    pub fn raw(self) -> R::Raw {
        self.raw
    }

    /// # Errors
    ///
    /// Returns [`MoneyError::CurrencyMismatch`] when the currency does not match.
    pub fn try_into_static<C: StaticCurrency>(self) -> Result<Money<C, R>, MoneyError> {
        if self.currency != *C::INFO {
            return Err(MoneyError::CurrencyMismatch);
        }
        Ok(Money::from_raw(self.raw))
    }
}

impl<R> PartialEq for AnyMoney<'_, R>
where
    R: Store,
    R::Raw: PartialEq,
{
    fn eq(&self, other: &Self) -> bool {
        self.currency == other.currency && self.raw == other.raw
    }
}

impl<R> Eq for AnyMoney<'_, R>
where
    R: Store,
    R::Raw: Eq,
{
}

impl<R> PartialOrd for AnyMoney<'_, R>
where
    R: Store,
    R::Raw: PartialOrd,
{
    fn partial_cmp(&self, other: &Self) -> Option<core::cmp::Ordering> {
        if self.currency != other.currency {
            return None;
        }
        self.raw.partial_cmp(&other.raw)
    }
}

impl<R> Hash for AnyMoney<'_, R>
where
    R: Store,
    R::Raw: Hash,
{
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.currency.hash(state);
        self.raw.hash(state);
    }
}
