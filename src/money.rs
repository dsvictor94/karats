//! Amounts. [`Money`] stores only the raw value. [`AnyMoney`] also stores a [`Currency`].

use core::cmp::Ordering;
use core::fmt;
use core::hash::{Hash, Hasher};
use core::marker::PhantomData;
use core::ops::{Add, Div, Mul, Neg, Sub};
use core::str::FromStr;

use crate::cast::CastFrom;
use crate::currency::{Currency, CurrencyKind, StaticCurrency};
use crate::error::MoneyError;
use crate::format;
use crate::fraction::Fraction;
use crate::round::Round;
use crate::scalar::Apply;
use crate::split;
use crate::store::minor::{self, Minor};
use crate::store::ratio::{Ratio, RatioParts, normalize};
use crate::store::{Fixed, Store, StoreOps};
use crate::wide::mul_u128;

/// An amount in currency `C` stored under `R`.
///
/// `#[repr(transparent)]` and a zero-sized phantom make this the same size and
/// ABI as `R::Raw`. The phantom is invariant in `C`, so two generativity brands
/// do not unify.
#[repr(transparent)]
pub struct Money<C: CurrencyKind, R: Store = Minor<i64>> {
    raw: R::Raw,
    _currency: PhantomData<fn(C) -> C>,
}

impl<C: CurrencyKind, R: Store> Money<C, R> {
    pub(crate) const fn from_raw(raw: R::Raw) -> Self {
        Self {
            raw,
            _currency: PhantomData,
        }
    }

    /// Stored amount. For [`Minor`] this is the subunit count, not the scale.
    pub const fn minor_units(self) -> R::Raw {
        self.raw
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

impl<C, R> fmt::Display for Money<C, R>
where
    C: StaticCurrency,
    R: StoreOps,
{
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(C::INFO.code())?;
        f.write_str(" ")?;
        R::write_amount(self.raw, C::INFO.scale(), f)
    }
}

impl<C, R> Money<C, R>
where
    C: CurrencyKind,
    R: StoreOps,
{
    pub fn checked_rem(self, rhs: Self) -> Result<Self, MoneyError> {
        R::rem(self.raw, rhs.raw).map(Self::from_raw)
    }

    pub fn checked_ratio(self, rhs: Self) -> Result<Fraction, MoneyError> {
        R::ratio(self.raw, rhs.raw)
    }

    /// Empty input is zero in `C`.
    pub fn try_sum(iter: impl IntoIterator<Item = Self>) -> Result<Self, MoneyError> {
        let mut acc = R::zero();
        for item in iter {
            acc = R::add(acc, item.raw)?;
        }
        Ok(Self::from_raw(acc))
    }

    pub fn is_zero(self) -> bool {
        R::is_zero(self.raw)
    }

    pub fn is_positive(self) -> bool {
        R::signum(self.raw) > 0
    }

    pub fn is_negative(self) -> bool {
        R::signum(self.raw) < 0
    }

    pub fn signum(self) -> i8 {
        R::signum(self.raw)
    }

    pub fn abs(self) -> Result<Self, MoneyError> {
        R::abs(self.raw).map(Self::from_raw)
    }

    pub fn min(self, other: Self) -> Self
    where
        R::Raw: Ord,
    {
        if self.raw <= other.raw { self } else { other }
    }

    pub fn max(self, other: Self) -> Self
    where
        R::Raw: Ord,
    {
        if self.raw >= other.raw { self } else { other }
    }

    pub fn clamp(self, min: Self, max: Self) -> Self
    where
        R::Raw: Ord,
    {
        assert!(min.raw <= max.raw, "clamp min greater than max");
        self.max(min).min(max)
    }
}

impl<C, R> Money<C, R>
where
    C: CurrencyKind,
    R: Store,
{
    pub fn checked_mul<S>(self, scalar: S, round: Round) -> Result<Self, MoneyError>
    where
        S: Apply<R>,
    {
        scalar.mul_raw(self.raw, round).map(Self::from_raw)
    }

    pub fn checked_div<S>(self, scalar: S, round: Round) -> Result<Self, MoneyError>
    where
        S: Apply<R>,
    {
        scalar.div_raw(self.raw, round).map(Self::from_raw)
    }

    /// [`Self::checked_mul`] with [`Round::Unnecessary`].
    pub fn checked_mul_exact<S>(self, scalar: S) -> Result<Self, MoneyError>
    where
        S: Apply<R>,
    {
        self.checked_mul(scalar, Round::Unnecessary)
    }
}

impl<C: CurrencyKind> Money<C, Minor<i64>> {
    pub const fn checked_add(self, rhs: Self) -> Result<Self, MoneyError> {
        match minor::add_i64(self.raw, rhs.raw) {
            Ok(raw) => Ok(Self::from_raw(raw)),
            Err(err) => Err(err),
        }
    }
    pub const fn checked_sub(self, rhs: Self) -> Result<Self, MoneyError> {
        match minor::sub_i64(self.raw, rhs.raw) {
            Ok(raw) => Ok(Self::from_raw(raw)),
            Err(err) => Err(err),
        }
    }
    pub const fn checked_neg(self) -> Result<Self, MoneyError> {
        match minor::neg_i64(self.raw) {
            Ok(raw) => Ok(Self::from_raw(raw)),
            Err(err) => Err(err),
        }
    }
    pub const fn minor(self) -> i64 {
        self.raw
    }

    pub fn split_array<const N: usize>(self) -> Result<[Self; N], MoneyError> {
        let mut raw = [0i64; N];
        split::split_i64(self.raw, &mut raw)?;
        Ok(raw.map(Self::from_raw))
    }
    pub fn split_into(self, out: &mut [Self]) -> Result<(), MoneyError> {
        split::split_i64(self.raw, raw_slice_mut(out))
    }
    pub fn allocate_into(self, weights: &[u32], out: &mut [Self]) -> Result<(), MoneyError> {
        split::allocate_i64(self.raw, weights, raw_slice_mut(out))
    }
    #[cfg(feature = "alloc")]
    pub fn split_vec(self, n: usize) -> Result<alloc::vec::Vec<Self>, MoneyError> {
        let mut raw = alloc::vec![0; n];
        split::split_i64(self.raw, &mut raw)?;
        Ok(raw.into_iter().map(Self::from_raw).collect())
    }
    #[cfg(feature = "alloc")]
    pub fn allocate(self, weights: &[u32]) -> Result<alloc::vec::Vec<Self>, MoneyError> {
        let mut raw = alloc::vec![0; weights.len()];
        split::allocate_i64(self.raw, weights, &mut raw)?;
        Ok(raw.into_iter().map(Self::from_raw).collect())
    }
}

impl<C: StaticCurrency> Money<C, Minor<i64>> {
    pub const fn zero() -> Self {
        Self::from_raw(0)
    }
    pub const fn from_minor(minor: i64) -> Self {
        Self::from_raw(minor)
    }
    pub const fn from_major(major: i64) -> Result<Self, MoneyError> {
        let Some(factor) = C::INFO.scale_factor() else {
            return if major == 0 {
                Ok(Self::from_minor(0))
            } else {
                Err(MoneyError::Overflow)
            };
        };
        match major.checked_mul(factor) {
            Some(minor) => Ok(Self::from_minor(minor)),
            None => Err(MoneyError::Overflow),
        }
    }
    /// `minor_part` must be in `0..10^scale`. `major` is non-negative.
    pub const fn from_units(
        negative: bool,
        major: i64,
        minor_part: i64,
    ) -> Result<Self, MoneyError> {
        if major < 0 || minor_part < 0 {
            return Err(MoneyError::Inexact);
        }
        let Some(factor) = C::INFO.scale_factor() else {
            return if major == 0 && minor_part == 0 {
                Ok(Self::from_minor(0))
            } else {
                Err(MoneyError::Overflow)
            };
        };
        if minor_part >= factor {
            return Err(MoneyError::Inexact);
        }
        let Some(scaled) = major.checked_mul(factor) else {
            return Err(MoneyError::Overflow);
        };
        let Some(combined) = scaled.checked_add(minor_part) else {
            return Err(MoneyError::Overflow);
        };
        let Some(signed) = (if negative {
            combined.checked_neg()
        } else {
            Some(combined)
        }) else {
            return Err(MoneyError::Overflow);
        };
        Ok(Self::from_minor(signed))
    }
}

impl<C: CurrencyKind> Money<C, Minor<i128>> {
    pub const fn checked_add(self, rhs: Self) -> Result<Self, MoneyError> {
        match minor::add_i128(self.raw, rhs.raw) {
            Ok(raw) => Ok(Self::from_raw(raw)),
            Err(err) => Err(err),
        }
    }
    pub const fn checked_sub(self, rhs: Self) -> Result<Self, MoneyError> {
        match minor::sub_i128(self.raw, rhs.raw) {
            Ok(raw) => Ok(Self::from_raw(raw)),
            Err(err) => Err(err),
        }
    }
    pub const fn checked_neg(self) -> Result<Self, MoneyError> {
        match minor::neg_i128(self.raw) {
            Ok(raw) => Ok(Self::from_raw(raw)),
            Err(err) => Err(err),
        }
    }
    pub const fn minor(self) -> i128 {
        self.raw
    }
    pub fn split_array<const N: usize>(self) -> Result<[Self; N], MoneyError> {
        let mut raw = [0i128; N];
        split::split_i128(self.raw, &mut raw)?;
        Ok(raw.map(Self::from_raw))
    }
    pub fn split_into(self, out: &mut [Self]) -> Result<(), MoneyError> {
        split::split_i128(self.raw, raw_slice_mut(out))
    }
    pub fn allocate_into(self, weights: &[u32], out: &mut [Self]) -> Result<(), MoneyError> {
        split::allocate_i128(self.raw, weights, raw_slice_mut(out))
    }
    #[cfg(feature = "alloc")]
    pub fn split_vec(self, n: usize) -> Result<alloc::vec::Vec<Self>, MoneyError> {
        let mut raw = alloc::vec![0; n];
        split::split_i128(self.raw, &mut raw)?;
        Ok(raw.into_iter().map(Self::from_raw).collect())
    }
    #[cfg(feature = "alloc")]
    pub fn allocate(self, weights: &[u32]) -> Result<alloc::vec::Vec<Self>, MoneyError> {
        let mut raw = alloc::vec![0; weights.len()];
        split::allocate_i128(self.raw, weights, &mut raw)?;
        Ok(raw.into_iter().map(Self::from_raw).collect())
    }
}

impl<C: StaticCurrency> Money<C, Minor<i128>> {
    pub const fn zero() -> Self {
        Self::from_raw(0)
    }
    pub const fn from_minor(minor: i128) -> Self {
        Self::from_raw(minor)
    }
    pub const fn from_major(major: i64) -> Result<Self, MoneyError> {
        match Money::<C, Minor<i64>>::from_major(major) {
            Ok(narrow) => Ok(Self::from_minor(narrow.minor() as i128)),
            Err(err) => Err(err),
        }
    }
}

impl<C: CurrencyKind, const SCALE: u8> Money<C, Fixed<i64, SCALE>> {
    pub const fn from_fixed(raw: i64) -> Self {
        Self::from_raw(raw)
    }
    pub const fn fixed(self) -> i64 {
        self.raw
    }
    pub const fn checked_add(self, rhs: Self) -> Result<Self, MoneyError> {
        match minor::add_i64(self.raw, rhs.raw) {
            Ok(raw) => Ok(Self::from_raw(raw)),
            Err(err) => Err(err),
        }
    }
    pub const fn checked_sub(self, rhs: Self) -> Result<Self, MoneyError> {
        match minor::sub_i64(self.raw, rhs.raw) {
            Ok(raw) => Ok(Self::from_raw(raw)),
            Err(err) => Err(err),
        }
    }
    pub const fn checked_neg(self) -> Result<Self, MoneyError> {
        match minor::neg_i64(self.raw) {
            Ok(raw) => Ok(Self::from_raw(raw)),
            Err(err) => Err(err),
        }
    }
    pub fn rescale<const TO: u8>(
        self,
        round: Round,
    ) -> Result<Money<C, Fixed<i64, TO>>, MoneyError> {
        let scaled = crate::store::rescale_int(
            i128::from(self.raw),
            u32::from(SCALE),
            u32::from(TO),
            round,
        )?;
        let raw = i64::try_from(scaled).map_err(|_| MoneyError::Overflow)?;
        Ok(Money::from_raw(raw))
    }
    pub fn split_array<const N: usize>(self) -> Result<[Self; N], MoneyError> {
        let mut raw = [0i64; N];
        split::split_i64(self.raw, &mut raw)?;
        Ok(raw.map(Self::from_raw))
    }
    pub fn split_into(self, out: &mut [Self]) -> Result<(), MoneyError> {
        split::split_i64(self.raw, raw_slice_mut(out))
    }
    pub fn allocate_into(self, weights: &[u32], out: &mut [Self]) -> Result<(), MoneyError> {
        split::allocate_i64(self.raw, weights, raw_slice_mut(out))
    }
}

impl<C: CurrencyKind, const SCALE: u8> Money<C, Fixed<i128, SCALE>> {
    pub const fn from_fixed(raw: i128) -> Self {
        Self::from_raw(raw)
    }
    pub const fn fixed(self) -> i128 {
        self.raw
    }
    pub const fn checked_add(self, rhs: Self) -> Result<Self, MoneyError> {
        match minor::add_i128(self.raw, rhs.raw) {
            Ok(raw) => Ok(Self::from_raw(raw)),
            Err(err) => Err(err),
        }
    }
    pub const fn checked_sub(self, rhs: Self) -> Result<Self, MoneyError> {
        match minor::sub_i128(self.raw, rhs.raw) {
            Ok(raw) => Ok(Self::from_raw(raw)),
            Err(err) => Err(err),
        }
    }
    pub const fn checked_neg(self) -> Result<Self, MoneyError> {
        match minor::neg_i128(self.raw) {
            Ok(raw) => Ok(Self::from_raw(raw)),
            Err(err) => Err(err),
        }
    }
    pub fn rescale<const TO: u8>(
        self,
        round: Round,
    ) -> Result<Money<C, Fixed<i128, TO>>, MoneyError> {
        let raw = crate::store::rescale_int(self.raw, u32::from(SCALE), u32::from(TO), round)?;
        Ok(Money::from_raw(raw))
    }
    pub fn split_array<const N: usize>(self) -> Result<[Self; N], MoneyError> {
        let mut raw = [0i128; N];
        split::split_i128(self.raw, &mut raw)?;
        Ok(raw.map(Self::from_raw))
    }
    pub fn split_into(self, out: &mut [Self]) -> Result<(), MoneyError> {
        split::split_i128(self.raw, raw_slice_mut(out))
    }
    pub fn allocate_into(self, weights: &[u32], out: &mut [Self]) -> Result<(), MoneyError> {
        split::allocate_i128(self.raw, weights, raw_slice_mut(out))
    }
}

impl<C: CurrencyKind> Money<C, Ratio<i128>> {
    pub fn from_ratio(num: i128, den: u128) -> Result<Self, MoneyError> {
        normalize(num, den).map(Self::from_raw)
    }
    pub const fn parts(self) -> RatioParts {
        self.raw
    }
    pub fn checked_add(self, rhs: Self) -> Result<Self, MoneyError> {
        <Ratio<i128> as StoreOps>::add(self.raw, rhs.raw).map(Self::from_raw)
    }
    pub fn checked_sub(self, rhs: Self) -> Result<Self, MoneyError> {
        <Ratio<i128> as StoreOps>::sub(self.raw, rhs.raw).map(Self::from_raw)
    }
    pub fn checked_neg(self) -> Result<Self, MoneyError> {
        <Ratio<i128> as StoreOps>::neg(self.raw).map(Self::from_raw)
    }
}

impl<C, R> Money<C, R>
where
    C: StaticCurrency,
    R: Store,
{
    pub fn currency() -> &'static Currency<'static> {
        C::INFO
    }

    pub fn as_any(&self) -> AnyMoney<'static, R> {
        AnyMoney {
            currency: *C::INFO,
            raw: self.raw,
        }
    }

    pub fn cast<R2>(self, round: Round) -> Result<Money<C, R2>, MoneyError>
    where
        R2: Store + CastFrom<R>,
    {
        R2::cast_from(self.raw, C::INFO.scale(), round).map(Money::from_raw)
    }

    pub fn to_minor<I>(self, round: Round) -> Result<Money<C, Minor<I>>, MoneyError>
    where
        Minor<I>: Store + CastFrom<R>,
    {
        self.cast(round)
    }

    pub fn to_fixed<I, const SCALE: u8>(
        self,
        round: Round,
    ) -> Result<Money<C, Fixed<I, SCALE>>, MoneyError>
    where
        Fixed<I, SCALE>: Store + CastFrom<R>,
    {
        self.cast(round)
    }

    pub fn to_ratio(self) -> Result<Money<C, Ratio<i128>>, MoneyError>
    where
        Ratio<i128>: CastFrom<R>,
    {
        self.cast(Round::Unnecessary)
    }

    pub fn checked_eq_value<R2>(self, other: Money<C, R2>) -> Result<bool, MoneyError>
    where
        R: StoreOps,
        R2: StoreOps,
    {
        let (n1, d1) = R::eq_value_ratio(self.raw, C::INFO.scale())?;
        let (n2, d2) = R2::eq_value_ratio(other.minor_units(), C::INFO.scale())?;
        if n1 == 0 && n2 == 0 {
            return Ok(true);
        }
        if (n1 < 0) != (n2 < 0) {
            return Ok(false);
        }
        Ok(mul_u128(n1.unsigned_abs(), d2) == mul_u128(n2.unsigned_abs(), d1))
    }
}

impl<C: StaticCurrency> FromStr for Money<C, Minor<i64>> {
    type Err = MoneyError;
    fn from_str(text: &str) -> Result<Self, MoneyError> {
        C::INFO
            .parse(text, Round::Unnecessary)
            .map(Self::from_minor)
    }
}

impl<C: StaticCurrency> FromStr for Money<C, Minor<i128>> {
    type Err = MoneyError;
    fn from_str(text: &str) -> Result<Self, MoneyError> {
        format::parse_i128(text, u32::from(C::INFO.scale()), Round::Unnecessary)
            .map(Self::from_minor)
    }
}

impl<C: StaticCurrency, const SCALE: u8> FromStr for Money<C, Fixed<i64, SCALE>> {
    type Err = MoneyError;
    fn from_str(text: &str) -> Result<Self, MoneyError> {
        let raw = format::parse_i128(text, u32::from(SCALE), Round::Unnecessary)?;
        i64::try_from(raw)
            .map(Self::from_fixed)
            .map_err(|_| MoneyError::Overflow)
    }
}

/// `Money` is `repr(transparent)` over `R::Raw`, so a slice of amounts is a
/// slice of raw values.
fn raw_slice_mut<C: CurrencyKind, R: Store>(slice: &mut [Money<C, R>]) -> &mut [R::Raw] {
    let ptr = slice.as_mut_ptr() as *mut R::Raw;
    // SAFETY: `Money<C, R>` has the same layout as `R::Raw`. The phantom is a
    // ZST and the struct is `repr(transparent)`. The length is unchanged.
    unsafe { core::slice::from_raw_parts_mut(ptr, slice.len()) }
}

macro_rules! int_arith {
    ([$($gen:tt)*] $ty:ty) => {
        impl<$($gen)*> Add for $ty {
            type Output = Self;
            fn add(self, rhs: Self) -> Self {
                self.checked_add(rhs).expect("money addition overflowed")
            }
        }
        impl<$($gen)*> Sub for $ty {
            type Output = Self;
            fn sub(self, rhs: Self) -> Self {
                self.checked_sub(rhs).expect("money subtraction overflowed")
            }
        }
        impl<$($gen)*> Neg for $ty {
            type Output = Self;
            fn neg(self) -> Self {
                self.checked_neg().expect("money negation overflowed")
            }
        }
        impl<$($gen)*> Div for $ty {
            type Output = Fraction;
            fn div(self, rhs: Self) -> Fraction {
                self.checked_ratio(rhs).expect("money division failed")
            }
        }
    };
}

int_arith!([C: CurrencyKind] Money<C, Minor<i64>>);
int_arith!([C: CurrencyKind] Money<C, Minor<i128>>);
int_arith!([C: CurrencyKind, const SCALE: u8] Money<C, Fixed<i64, SCALE>>);
int_arith!([C: CurrencyKind, const SCALE: u8] Money<C, Fixed<i128, SCALE>>);
int_arith!([C: CurrencyKind] Money<C, Ratio<i128>>);

macro_rules! scalar_mul {
    ([$($gen:tt)*] $ty:ty) => {
        scalar_mul!(@int [$($gen)*] $ty; i8);
        scalar_mul!(@int [$($gen)*] $ty; i16);
        scalar_mul!(@int [$($gen)*] $ty; i32);
        scalar_mul!(@int [$($gen)*] $ty; i64);
        scalar_mul!(@int [$($gen)*] $ty; i128);
        scalar_mul!(@int [$($gen)*] $ty; isize);
        scalar_mul!(@int [$($gen)*] $ty; u8);
        scalar_mul!(@int [$($gen)*] $ty; u16);
        scalar_mul!(@int [$($gen)*] $ty; u32);
        scalar_mul!(@int [$($gen)*] $ty; u64);
        scalar_mul!(@int [$($gen)*] $ty; u128);
        scalar_mul!(@int [$($gen)*] $ty; usize);
    };
    (@int [$($gen:tt)*] $ty:ty; $int:ty) => {
        impl<$($gen)*> Mul<$int> for $ty {
            type Output = Self;
            fn mul(self, rhs: $int) -> Self {
                self.checked_mul_exact(rhs).expect("money multiplication overflowed")
            }
        }
        impl<$($gen)*> Mul<$ty> for $int {
            type Output = $ty;
            fn mul(self, rhs: $ty) -> $ty {
                rhs.checked_mul_exact(self).expect("money multiplication overflowed")
            }
        }
    };
}

scalar_mul!([C: CurrencyKind] Money<C, Minor<i64>>);
scalar_mul!([C: CurrencyKind] Money<C, Minor<i128>>);
scalar_mul!([C: CurrencyKind, const SCALE: u8] Money<C, Fixed<i64, SCALE>>);
scalar_mul!([C: CurrencyKind, const SCALE: u8] Money<C, Fixed<i128, SCALE>>);
scalar_mul!([C: CurrencyKind] Money<C, Ratio<i128>>);

#[cfg(feature = "decimal")]
impl<C: CurrencyKind> Money<C, crate::store::Dec> {
    pub fn from_decimal(raw: rust_decimal::Decimal) -> Self {
        Self::from_raw(raw)
    }

    pub fn decimal(self) -> rust_decimal::Decimal {
        self.raw
    }

    pub fn checked_add(self, rhs: Self) -> Result<Self, MoneyError> {
        <crate::store::Dec as StoreOps>::add(self.raw, rhs.raw).map(Self::from_raw)
    }

    pub fn checked_sub(self, rhs: Self) -> Result<Self, MoneyError> {
        <crate::store::Dec as StoreOps>::sub(self.raw, rhs.raw).map(Self::from_raw)
    }

    pub fn checked_neg(self) -> Result<Self, MoneyError> {
        <crate::store::Dec as StoreOps>::neg(self.raw).map(Self::from_raw)
    }
}

#[cfg(feature = "decimal")]
int_arith!([C: CurrencyKind] Money<C, crate::store::Dec>);
#[cfg(feature = "decimal")]
scalar_mul!([C: CurrencyKind] Money<C, crate::store::Dec>);

/// An amount plus the [`Currency`] it was denominated in.
///
/// There is no `+` operator. A mismatch is a [`MoneyError::CurrencyMismatch`],
/// which only `Result` can carry.
#[derive(Clone, Copy, Debug)]
pub struct AnyMoney<'a, R: Store = Minor<i64>> {
    currency: Currency<'a>,
    raw: R::Raw,
}

impl<'a, R: Store> AnyMoney<'a, R> {
    pub const fn new(currency: Currency<'a>, raw: R::Raw) -> Self {
        Self { currency, raw }
    }

    pub const fn currency(&self) -> Currency<'a> {
        self.currency
    }

    pub const fn container(&self) -> &R::Raw {
        &self.raw
    }

    pub fn try_bind<C: StaticCurrency>(&self) -> Result<Money<C, R>, MoneyError> {
        if self.currency != *C::INFO {
            return Err(MoneyError::CurrencyMismatch);
        }
        Ok(Money::from_raw(self.raw))
    }
}

impl<'a, R: StoreOps> AnyMoney<'a, R> {
    fn same(&self, other: &AnyMoney<'_, R>) -> Result<(), MoneyError> {
        if self.currency == other.currency {
            Ok(())
        } else {
            Err(MoneyError::CurrencyMismatch)
        }
    }

    pub fn checked_neg(&self) -> Result<Self, MoneyError> {
        R::neg(self.raw).map(|raw| Self {
            currency: self.currency,
            raw,
        })
    }
    pub fn checked_add(&self, rhs: &AnyMoney<'_, R>) -> Result<Self, MoneyError> {
        self.same(rhs)?;
        R::add(self.raw, rhs.raw).map(|raw| Self {
            currency: self.currency,
            raw,
        })
    }
    pub fn checked_sub(&self, rhs: &AnyMoney<'_, R>) -> Result<Self, MoneyError> {
        self.same(rhs)?;
        R::sub(self.raw, rhs.raw).map(|raw| Self {
            currency: self.currency,
            raw,
        })
    }
    pub fn checked_mul<S: Apply<R>>(&self, scalar: S, round: Round) -> Result<Self, MoneyError> {
        scalar.mul_raw(self.raw, round).map(|raw| Self {
            currency: self.currency,
            raw,
        })
    }
    pub fn checked_div<S: Apply<R>>(&self, scalar: S, round: Round) -> Result<Self, MoneyError> {
        scalar.div_raw(self.raw, round).map(|raw| Self {
            currency: self.currency,
            raw,
        })
    }
    pub fn checked_mul_exact<S: Apply<R>>(&self, scalar: S) -> Result<Self, MoneyError> {
        self.checked_mul(scalar, Round::Unnecessary)
    }
    pub fn checked_ratio(&self, rhs: &AnyMoney<'_, R>) -> Result<Fraction, MoneyError> {
        self.same(rhs)?;
        R::ratio(self.raw, rhs.raw)
    }
    pub fn checked_rem(&self, rhs: &AnyMoney<'_, R>) -> Result<Self, MoneyError> {
        self.same(rhs)?;
        R::rem(self.raw, rhs.raw).map(|raw| Self {
            currency: self.currency,
            raw,
        })
    }

    pub fn checked_sum<'b>(
        currency: Currency<'a>,
        iter: impl IntoIterator<Item = AnyMoney<'b, R>>,
    ) -> Result<Self, MoneyError> {
        let mut acc = R::zero();
        for item in iter {
            if item.currency != currency {
                return Err(MoneyError::CurrencyMismatch);
            }
            acc = R::add(acc, item.raw)?;
        }
        Ok(Self { currency, raw: acc })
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

impl<R: StoreOps> fmt::Display for AnyMoney<'_, R> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.currency.code())?;
        f.write_str(" ")?;
        R::write_amount(self.raw, self.currency.scale(), f)
    }
}

impl<'a, R> AnyMoney<'a, R>
where
    R: Store,
{
    pub fn cast<R2>(&self, round: Round) -> Result<AnyMoney<'a, R2>, MoneyError>
    where
        R2: Store + CastFrom<R>,
    {
        R2::cast_from(self.raw, self.currency.scale(), round).map(|raw| AnyMoney {
            currency: self.currency,
            raw,
        })
    }
}

impl<'a> AnyMoney<'a, Minor<i64>> {
    pub fn split_array<const N: usize>(&self) -> Result<[Self; N], MoneyError> {
        let mut raw = [0i64; N];
        split::split_i64(self.raw, &mut raw)?;
        let currency = self.currency;
        Ok(raw.map(|raw| Self { currency, raw }))
    }
    pub fn split_into(&self, out: &mut [Self]) -> Result<(), MoneyError> {
        let currency = self.currency;
        let ptr = out.as_mut_ptr();
        split::split_i64_each(self.raw, out.len(), |index, raw| {
            // SAFETY: `index` is in range, and the callback does not hold a
            // reference across calls.
            unsafe { ptr.add(index).write(Self { currency, raw }) };
            Ok(())
        })
    }
    pub fn allocate_into(&self, weights: &[u32], out: &mut [Self]) -> Result<(), MoneyError> {
        let currency = self.currency;
        let ptr = out.as_mut_ptr();
        split::allocate_i64_each(
            self.raw,
            weights,
            out.len(),
            |index, raw| {
                unsafe { ptr.add(index).write(Self { currency, raw }) };
                Ok(())
            },
            |index| unsafe { (*ptr.add(index)).raw },
        )
    }
}

impl<'a> AnyMoney<'a, Minor<i128>> {
    pub fn split_array<const N: usize>(&self) -> Result<[Self; N], MoneyError> {
        let mut raw = [0i128; N];
        split::split_i128(self.raw, &mut raw)?;
        let currency = self.currency;
        Ok(raw.map(|raw| Self { currency, raw }))
    }
    pub fn split_into(&self, out: &mut [Self]) -> Result<(), MoneyError> {
        let currency = self.currency;
        let ptr = out.as_mut_ptr();
        split::split_i128_each(self.raw, out.len(), |index, raw| {
            unsafe { ptr.add(index).write(Self { currency, raw }) };
            Ok(())
        })
    }
    pub fn allocate_into(&self, weights: &[u32], out: &mut [Self]) -> Result<(), MoneyError> {
        let currency = self.currency;
        let ptr = out.as_mut_ptr();
        split::allocate_i128_each(
            self.raw,
            weights,
            out.len(),
            |index, raw| {
                unsafe { ptr.add(index).write(Self { currency, raw }) };
                Ok(())
            },
            |index| unsafe { (*ptr.add(index)).raw },
        )
    }
}

impl<'a, const SCALE: u8> AnyMoney<'a, Fixed<i64, SCALE>> {
    pub fn split_array<const N: usize>(&self) -> Result<[Self; N], MoneyError> {
        let mut raw = [0i64; N];
        split::split_i64(self.raw, &mut raw)?;
        let currency = self.currency;
        Ok(raw.map(|raw| Self { currency, raw }))
    }
    pub fn split_into(&self, out: &mut [Self]) -> Result<(), MoneyError> {
        let currency = self.currency;
        let ptr = out.as_mut_ptr();
        split::split_i64_each(self.raw, out.len(), |index, raw| {
            unsafe { ptr.add(index).write(Self { currency, raw }) };
            Ok(())
        })
    }
    pub fn allocate_into(&self, weights: &[u32], out: &mut [Self]) -> Result<(), MoneyError> {
        let currency = self.currency;
        let ptr = out.as_mut_ptr();
        split::allocate_i64_each(
            self.raw,
            weights,
            out.len(),
            |index, raw| {
                unsafe { ptr.add(index).write(Self { currency, raw }) };
                Ok(())
            },
            |index| unsafe { (*ptr.add(index)).raw },
        )
    }
}

impl<'a, const SCALE: u8> AnyMoney<'a, Fixed<i128, SCALE>> {
    pub fn split_array<const N: usize>(&self) -> Result<[Self; N], MoneyError> {
        let mut raw = [0i128; N];
        split::split_i128(self.raw, &mut raw)?;
        let currency = self.currency;
        Ok(raw.map(|raw| Self { currency, raw }))
    }
    pub fn split_into(&self, out: &mut [Self]) -> Result<(), MoneyError> {
        let currency = self.currency;
        let ptr = out.as_mut_ptr();
        split::split_i128_each(self.raw, out.len(), |index, raw| {
            unsafe { ptr.add(index).write(Self { currency, raw }) };
            Ok(())
        })
    }
    pub fn allocate_into(&self, weights: &[u32], out: &mut [Self]) -> Result<(), MoneyError> {
        let currency = self.currency;
        let ptr = out.as_mut_ptr();
        split::allocate_i128_each(
            self.raw,
            weights,
            out.len(),
            |index, raw| {
                unsafe { ptr.add(index).write(Self { currency, raw }) };
                Ok(())
            },
            |index| unsafe { (*ptr.add(index)).raw },
        )
    }
}
