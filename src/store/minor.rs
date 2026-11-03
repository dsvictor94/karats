//! Integer count of minor units. The scale is read from the currency, not stored.

use core::fmt;
use core::marker::PhantomData;
use core::ops::{Add, Div, Mul, Neg, Sub};
use core::str::FromStr;

use super::sealed::Sealed;
use super::{Fixed, Ratio, Store};
use crate::currency::{CurrencyKind, StaticCurrency};
use crate::error::MoneyError;
use crate::format::{self, write_scaled};
use crate::fraction::Fraction;
use crate::money::{AnyMoney, Money, raw_slice_mut};
use crate::round::{Round, mul_div_fit};
use crate::scalar::{Factor, ScalarFor, orient};
use crate::split;

/// Minor-unit store. `I` is `i64` or `i128`.
#[derive(Copy, Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct Minor<I> {
    _i: PhantomData<fn() -> I>,
}

impl<I> Sealed for Minor<I> {}

impl Store for Minor<i64> {
    type Raw = i64;
}

impl Store for Minor<i128> {
    type Raw = i128;
}

pub(crate) const fn add_i64(a: i64, b: i64) -> Result<i64, MoneyError> {
    match a.checked_add(b) {
        Some(v) => Ok(v),
        None => Err(MoneyError::Overflow),
    }
}

pub(crate) const fn sub_i64(a: i64, b: i64) -> Result<i64, MoneyError> {
    match a.checked_sub(b) {
        Some(v) => Ok(v),
        None => Err(MoneyError::Overflow),
    }
}

pub(crate) const fn neg_i64(a: i64) -> Result<i64, MoneyError> {
    match a.checked_neg() {
        Some(v) => Ok(v),
        None => Err(MoneyError::Overflow),
    }
}

pub(crate) const fn add_i128(a: i128, b: i128) -> Result<i128, MoneyError> {
    match a.checked_add(b) {
        Some(v) => Ok(v),
        None => Err(MoneyError::Overflow),
    }
}

pub(crate) const fn sub_i128(a: i128, b: i128) -> Result<i128, MoneyError> {
    match a.checked_sub(b) {
        Some(v) => Ok(v),
        None => Err(MoneyError::Overflow),
    }
}

pub(crate) const fn neg_i128(a: i128) -> Result<i128, MoneyError> {
    match a.checked_neg() {
        Some(v) => Ok(v),
        None => Err(MoneyError::Overflow),
    }
}

pub(crate) fn rem_i64(a: i64, b: i64) -> Result<i64, MoneyError> {
    if b == 0 {
        return Err(MoneyError::DivisionByZero);
    }
    if a == i64::MIN && b == -1 {
        return Ok(0);
    }
    Ok(a % b)
}

pub(crate) fn rem_i128(a: i128, b: i128) -> Result<i128, MoneyError> {
    if b == 0 {
        return Err(MoneyError::DivisionByZero);
    }
    if a == i128::MIN && b == -1 {
        return Ok(0);
    }
    Ok(a % b)
}

pub(crate) fn ratio_ints(a: i128, b: i128) -> Result<Fraction, MoneyError> {
    if b == 0 {
        return Err(MoneyError::DivisionByZero);
    }
    let neg = (a < 0) ^ (b < 0);
    let mut num = a.unsigned_abs();
    let mut den = b.unsigned_abs();
    let g = crate::wide::gcd_u128(num, den);
    num /= g;
    den /= g;
    let numer = if num == 1u128 << 127 {
        if neg {
            i128::MIN
        } else {
            return Err(MoneyError::Overflow);
        }
    } else if neg {
        -(num as i128)
    } else {
        num as i128
    };
    Ok(Fraction::from_reduced(numer, den))
}

/// `Minor<i64>` and `Fixed<i64, _>` share this multiply. The product is an
/// `i128`, then fitted back to `i64`. `U256` is only used inside `mul_div_fit`
/// for the rational rounding step, same as before this layout change.
pub(crate) fn apply_i64(
    raw: i64,
    factor: Factor,
    round: Round,
    div: bool,
) -> Result<i64, MoneyError> {
    match factor {
        Factor::Ratio { neg, mag, den } => {
            let (neg, mag, den) = orient(neg, mag, den, div)?;
            let wide = mul_div_fit(i128::from(raw), neg, mag, den, round, true)?;
            i64::try_from(wide).map_err(|_| MoneyError::Overflow)
        }
        #[cfg(feature = "approx")]
        Factor::Approx(value) => {
            let wide = crate::approx::apply_f64(i128::from(raw), value, round, div)?;
            i64::try_from(wide).map_err(|_| MoneyError::Overflow)
        }
    }
}

/// `Minor<i128>` and `Fixed<i128, _>`. The rounded result stays in `i128`;
/// it is not narrowed through `i64`.
pub(crate) fn apply_i128(
    raw: i128,
    factor: Factor,
    round: Round,
    div: bool,
) -> Result<i128, MoneyError> {
    match factor {
        Factor::Ratio { neg, mag, den } => {
            let (neg, mag, den) = orient(neg, mag, den, div)?;
            mul_div_fit(raw, neg, mag, den, round, false)
        }
        #[cfg(feature = "approx")]
        Factor::Approx(value) => crate::approx::apply_f64(raw, value, round, div),
    }
}

fn write_i64(raw: i64, currency_scale: u8, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    write_scaled(i128::from(raw), u32::from(currency_scale), f)
}

fn write_i128(raw: i128, currency_scale: u8, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    write_scaled(raw, u32::from(currency_scale), f)
}

impl<C: CurrencyKind> Money<C, Minor<i64>> {
    pub const fn checked_add(self, rhs: Self) -> Result<Self, MoneyError> {
        match add_i64(self.raw, rhs.raw) {
            Ok(raw) => Ok(Self::from_raw(raw)),
            Err(err) => Err(err),
        }
    }
    pub const fn checked_sub(self, rhs: Self) -> Result<Self, MoneyError> {
        match sub_i64(self.raw, rhs.raw) {
            Ok(raw) => Ok(Self::from_raw(raw)),
            Err(err) => Err(err),
        }
    }
    pub const fn checked_neg(self) -> Result<Self, MoneyError> {
        match neg_i64(self.raw) {
            Ok(raw) => Ok(Self::from_raw(raw)),
            Err(err) => Err(err),
        }
    }
    pub const fn minor(self) -> i64 {
        self.raw
    }

    pub fn checked_rem(self, rhs: Self) -> Result<Self, MoneyError> {
        rem_i64(self.raw, rhs.raw).map(Self::from_raw)
    }
    pub fn checked_ratio(self, rhs: Self) -> Result<Fraction, MoneyError> {
        ratio_ints(i128::from(self.raw), i128::from(rhs.raw))
    }
    /// Empty input is zero in `C`.
    pub fn try_sum(iter: impl IntoIterator<Item = Self>) -> Result<Self, MoneyError> {
        let mut acc = Self::from_raw(0);
        for item in iter {
            acc = acc.checked_add(item)?;
        }
        Ok(acc)
    }
    pub fn is_zero(self) -> bool {
        self.raw == 0
    }
    pub fn is_positive(self) -> bool {
        self.raw > 0
    }
    pub fn is_negative(self) -> bool {
        self.raw < 0
    }
    pub fn signum(self) -> i8 {
        self.raw.signum() as i8
    }
    pub fn abs(self) -> Result<Self, MoneyError> {
        self.raw
            .checked_abs()
            .map(Self::from_raw)
            .ok_or(MoneyError::Overflow)
    }
    pub fn min(self, other: Self) -> Self {
        if self.raw <= other.raw { self } else { other }
    }
    pub fn max(self, other: Self) -> Self {
        if self.raw >= other.raw { self } else { other }
    }
    pub fn clamp(self, min: Self, max: Self) -> Self {
        assert!(min.raw <= max.raw, "clamp min greater than max");
        self.max(min).min(max)
    }

    pub fn checked_mul<S>(self, scalar: S, round: Round) -> Result<Self, MoneyError>
    where
        S: ScalarFor<Minor<i64>>,
    {
        apply_i64(self.raw, scalar.factor()?, round, false).map(Self::from_raw)
    }
    pub fn checked_div<S>(self, scalar: S, round: Round) -> Result<Self, MoneyError>
    where
        S: ScalarFor<Minor<i64>>,
    {
        apply_i64(self.raw, scalar.factor()?, round, true).map(Self::from_raw)
    }
    /// [`Self::checked_mul`] with [`Round::Unnecessary`].
    pub fn checked_mul_exact<S>(self, scalar: S) -> Result<Self, MoneyError>
    where
        S: ScalarFor<Minor<i64>>,
    {
        self.checked_mul(scalar, Round::Unnecessary)
    }

    pub fn split_array<const N: usize>(self) -> Result<[Self; N], MoneyError> {
        let mut raw = [0; N];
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

impl<C: StaticCurrency> fmt::Display for Money<C, Minor<i64>> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(C::INFO.code())?;
        f.write_str(" ")?;
        write_i64(self.raw, C::INFO.scale(), f)
    }
}

impl<'a> AnyMoney<'a, Minor<i64>> {
    fn same(&self, other: &AnyMoney<'_, Minor<i64>>) -> Result<(), MoneyError> {
        if self.currency == other.currency {
            Ok(())
        } else {
            Err(MoneyError::CurrencyMismatch)
        }
    }

    pub fn checked_neg(&self) -> Result<Self, MoneyError> {
        neg_i64(self.raw).map(|raw| Self {
            currency: self.currency,
            raw,
        })
    }
    pub fn checked_add(&self, rhs: &AnyMoney<'_, Minor<i64>>) -> Result<Self, MoneyError> {
        self.same(rhs)?;
        add_i64(self.raw, rhs.raw).map(|raw| Self {
            currency: self.currency,
            raw,
        })
    }
    pub fn checked_sub(&self, rhs: &AnyMoney<'_, Minor<i64>>) -> Result<Self, MoneyError> {
        self.same(rhs)?;
        sub_i64(self.raw, rhs.raw).map(|raw| Self {
            currency: self.currency,
            raw,
        })
    }
    pub fn checked_mul<S: ScalarFor<Minor<i64>>>(
        &self,
        scalar: S,
        round: Round,
    ) -> Result<Self, MoneyError> {
        apply_i64(self.raw, scalar.factor()?, round, false).map(|raw| Self {
            currency: self.currency,
            raw,
        })
    }
    pub fn checked_div<S: ScalarFor<Minor<i64>>>(
        &self,
        scalar: S,
        round: Round,
    ) -> Result<Self, MoneyError> {
        apply_i64(self.raw, scalar.factor()?, round, true).map(|raw| Self {
            currency: self.currency,
            raw,
        })
    }
    pub fn checked_mul_exact<S: ScalarFor<Minor<i64>>>(
        &self,
        scalar: S,
    ) -> Result<Self, MoneyError> {
        self.checked_mul(scalar, Round::Unnecessary)
    }
    pub fn checked_ratio(&self, rhs: &AnyMoney<'_, Minor<i64>>) -> Result<Fraction, MoneyError> {
        self.same(rhs)?;
        ratio_ints(i128::from(self.raw), i128::from(rhs.raw))
    }
    pub fn checked_rem(&self, rhs: &AnyMoney<'_, Minor<i64>>) -> Result<Self, MoneyError> {
        self.same(rhs)?;
        rem_i64(self.raw, rhs.raw).map(|raw| Self {
            currency: self.currency,
            raw,
        })
    }

    pub fn split_array<const N: usize>(&self) -> Result<[Self; N], MoneyError> {
        let mut raw = [0; N];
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
        split::allocate_i64_each(self.raw, weights, out.len(), |index, raw| {
            unsafe { ptr.add(index).write(Self { currency, raw }) };
            Ok(())
        })
    }

    /// Every item must match `currency`. An empty iterator is zero in that currency.
    pub fn checked_sum<'b>(
        currency: crate::currency::Currency<'a>,
        iter: impl IntoIterator<Item = AnyMoney<'b, Minor<i64>>>,
    ) -> Result<Self, MoneyError> {
        let mut acc = 0i64;
        for item in iter {
            if item.currency != currency {
                return Err(MoneyError::CurrencyMismatch);
            }
            acc = add_i64(acc, item.raw)?;
        }
        Ok(Self { currency, raw: acc })
    }
}

impl fmt::Display for AnyMoney<'_, Minor<i64>> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.currency.code())?;
        f.write_str(" ")?;
        write_i64(self.raw, self.currency.scale(), f)
    }
}

impl<C: CurrencyKind> Add for Money<C, Minor<i64>> {
    type Output = Self;
    fn add(self, rhs: Self) -> Self {
        self.checked_add(rhs).expect("money addition overflowed")
    }
}

impl<C: CurrencyKind> Sub for Money<C, Minor<i64>> {
    type Output = Self;
    fn sub(self, rhs: Self) -> Self {
        self.checked_sub(rhs).expect("money subtraction overflowed")
    }
}

impl<C: CurrencyKind> Neg for Money<C, Minor<i64>> {
    type Output = Self;
    fn neg(self) -> Self {
        self.checked_neg().expect("money negation overflowed")
    }
}

impl<C: CurrencyKind> Div for Money<C, Minor<i64>> {
    type Output = Fraction;
    fn div(self, rhs: Self) -> Fraction {
        self.checked_ratio(rhs).expect("money division failed")
    }
}

impl<C: CurrencyKind> Mul<i8> for Money<C, Minor<i64>> {
    type Output = Self;
    fn mul(self, rhs: i8) -> Self {
        self.checked_mul_exact(rhs)
            .expect("money multiplication overflowed")
    }
}

impl<C: CurrencyKind> Mul<Money<C, Minor<i64>>> for i8 {
    type Output = Money<C, Minor<i64>>;
    fn mul(self, rhs: Money<C, Minor<i64>>) -> Money<C, Minor<i64>> {
        rhs.checked_mul_exact(self)
            .expect("money multiplication overflowed")
    }
}

impl<C: CurrencyKind> Mul<i16> for Money<C, Minor<i64>> {
    type Output = Self;
    fn mul(self, rhs: i16) -> Self {
        self.checked_mul_exact(rhs)
            .expect("money multiplication overflowed")
    }
}

impl<C: CurrencyKind> Mul<Money<C, Minor<i64>>> for i16 {
    type Output = Money<C, Minor<i64>>;
    fn mul(self, rhs: Money<C, Minor<i64>>) -> Money<C, Minor<i64>> {
        rhs.checked_mul_exact(self)
            .expect("money multiplication overflowed")
    }
}

impl<C: CurrencyKind> Mul<i32> for Money<C, Minor<i64>> {
    type Output = Self;
    fn mul(self, rhs: i32) -> Self {
        self.checked_mul_exact(rhs)
            .expect("money multiplication overflowed")
    }
}

impl<C: CurrencyKind> Mul<Money<C, Minor<i64>>> for i32 {
    type Output = Money<C, Minor<i64>>;
    fn mul(self, rhs: Money<C, Minor<i64>>) -> Money<C, Minor<i64>> {
        rhs.checked_mul_exact(self)
            .expect("money multiplication overflowed")
    }
}

impl<C: CurrencyKind> Mul<i64> for Money<C, Minor<i64>> {
    type Output = Self;
    fn mul(self, rhs: i64) -> Self {
        self.checked_mul_exact(rhs)
            .expect("money multiplication overflowed")
    }
}

impl<C: CurrencyKind> Mul<Money<C, Minor<i64>>> for i64 {
    type Output = Money<C, Minor<i64>>;
    fn mul(self, rhs: Money<C, Minor<i64>>) -> Money<C, Minor<i64>> {
        rhs.checked_mul_exact(self)
            .expect("money multiplication overflowed")
    }
}

impl<C: CurrencyKind> Mul<i128> for Money<C, Minor<i64>> {
    type Output = Self;
    fn mul(self, rhs: i128) -> Self {
        self.checked_mul_exact(rhs)
            .expect("money multiplication overflowed")
    }
}

impl<C: CurrencyKind> Mul<Money<C, Minor<i64>>> for i128 {
    type Output = Money<C, Minor<i64>>;
    fn mul(self, rhs: Money<C, Minor<i64>>) -> Money<C, Minor<i64>> {
        rhs.checked_mul_exact(self)
            .expect("money multiplication overflowed")
    }
}

impl<C: CurrencyKind> Mul<isize> for Money<C, Minor<i64>> {
    type Output = Self;
    fn mul(self, rhs: isize) -> Self {
        self.checked_mul_exact(rhs)
            .expect("money multiplication overflowed")
    }
}

impl<C: CurrencyKind> Mul<Money<C, Minor<i64>>> for isize {
    type Output = Money<C, Minor<i64>>;
    fn mul(self, rhs: Money<C, Minor<i64>>) -> Money<C, Minor<i64>> {
        rhs.checked_mul_exact(self)
            .expect("money multiplication overflowed")
    }
}

impl<C: CurrencyKind> Mul<u8> for Money<C, Minor<i64>> {
    type Output = Self;
    fn mul(self, rhs: u8) -> Self {
        self.checked_mul_exact(rhs)
            .expect("money multiplication overflowed")
    }
}

impl<C: CurrencyKind> Mul<Money<C, Minor<i64>>> for u8 {
    type Output = Money<C, Minor<i64>>;
    fn mul(self, rhs: Money<C, Minor<i64>>) -> Money<C, Minor<i64>> {
        rhs.checked_mul_exact(self)
            .expect("money multiplication overflowed")
    }
}

impl<C: CurrencyKind> Mul<u16> for Money<C, Minor<i64>> {
    type Output = Self;
    fn mul(self, rhs: u16) -> Self {
        self.checked_mul_exact(rhs)
            .expect("money multiplication overflowed")
    }
}

impl<C: CurrencyKind> Mul<Money<C, Minor<i64>>> for u16 {
    type Output = Money<C, Minor<i64>>;
    fn mul(self, rhs: Money<C, Minor<i64>>) -> Money<C, Minor<i64>> {
        rhs.checked_mul_exact(self)
            .expect("money multiplication overflowed")
    }
}

impl<C: CurrencyKind> Mul<u32> for Money<C, Minor<i64>> {
    type Output = Self;
    fn mul(self, rhs: u32) -> Self {
        self.checked_mul_exact(rhs)
            .expect("money multiplication overflowed")
    }
}

impl<C: CurrencyKind> Mul<Money<C, Minor<i64>>> for u32 {
    type Output = Money<C, Minor<i64>>;
    fn mul(self, rhs: Money<C, Minor<i64>>) -> Money<C, Minor<i64>> {
        rhs.checked_mul_exact(self)
            .expect("money multiplication overflowed")
    }
}

impl<C: CurrencyKind> Mul<u64> for Money<C, Minor<i64>> {
    type Output = Self;
    fn mul(self, rhs: u64) -> Self {
        self.checked_mul_exact(rhs)
            .expect("money multiplication overflowed")
    }
}

impl<C: CurrencyKind> Mul<Money<C, Minor<i64>>> for u64 {
    type Output = Money<C, Minor<i64>>;
    fn mul(self, rhs: Money<C, Minor<i64>>) -> Money<C, Minor<i64>> {
        rhs.checked_mul_exact(self)
            .expect("money multiplication overflowed")
    }
}

impl<C: CurrencyKind> Mul<u128> for Money<C, Minor<i64>> {
    type Output = Self;
    fn mul(self, rhs: u128) -> Self {
        self.checked_mul_exact(rhs)
            .expect("money multiplication overflowed")
    }
}

impl<C: CurrencyKind> Mul<Money<C, Minor<i64>>> for u128 {
    type Output = Money<C, Minor<i64>>;
    fn mul(self, rhs: Money<C, Minor<i64>>) -> Money<C, Minor<i64>> {
        rhs.checked_mul_exact(self)
            .expect("money multiplication overflowed")
    }
}

impl<C: CurrencyKind> Mul<usize> for Money<C, Minor<i64>> {
    type Output = Self;
    fn mul(self, rhs: usize) -> Self {
        self.checked_mul_exact(rhs)
            .expect("money multiplication overflowed")
    }
}

impl<C: CurrencyKind> Mul<Money<C, Minor<i64>>> for usize {
    type Output = Money<C, Minor<i64>>;
    fn mul(self, rhs: Money<C, Minor<i64>>) -> Money<C, Minor<i64>> {
        rhs.checked_mul_exact(self)
            .expect("money multiplication overflowed")
    }
}

impl<C: StaticCurrency> Money<C, Minor<i64>> {
    pub fn to_minor_i64(self, _round: Round) -> Result<Money<C, Minor<i64>>, MoneyError> {
        Ok(self)
    }

    pub fn to_minor_i128(self, _round: Round) -> Result<Money<C, Minor<i128>>, MoneyError> {
        Ok(Money::from_raw(i128::from(self.raw)))
    }

    pub fn to_fixed_i64<const SCALE: u8>(
        self,
        round: Round,
    ) -> Result<Money<C, Fixed<i64, SCALE>>, MoneyError> {
        let wide = crate::cast::int_to_int(
            i128::from(self.raw),
            u32::from(C::INFO.scale()),
            u32::from(SCALE),
            round,
            true,
        )?;
        Ok(Money::from_raw(crate::cast::fit_i64(wide)?))
    }

    pub fn to_fixed_i128<const SCALE: u8>(
        self,
        round: Round,
    ) -> Result<Money<C, Fixed<i128, SCALE>>, MoneyError> {
        let raw = crate::cast::int_to_int(
            i128::from(self.raw),
            u32::from(C::INFO.scale()),
            u32::from(SCALE),
            round,
            false,
        )?;
        Ok(Money::from_raw(raw))
    }

    pub fn to_ratio(self) -> Result<Money<C, Ratio<i128>>, MoneyError> {
        let parts = crate::cast::int_to_ratio(i128::from(self.raw), u32::from(C::INFO.scale()))?;
        Ok(Money::from_raw(parts))
    }

    #[cfg(feature = "decimal")]
    pub fn to_dec(self, _round: Round) -> Result<Money<C, crate::store::Dec>, MoneyError> {
        let raw = crate::store::decimal::decimal_from_int(i128::from(self.raw), C::INFO.scale())?;
        Ok(Money::from_raw(raw))
    }

    pub fn checked_eq_value(self, other: Money<C, Ratio<i128>>) -> Result<bool, MoneyError> {
        let left = self.to_ratio()?;
        Ok(super::ratio::same_value(left.parts(), other.parts()))
    }
}

impl<'a> AnyMoney<'a, Minor<i64>> {
    pub fn to_minor_i64(&self, _round: Round) -> Result<AnyMoney<'a, Minor<i64>>, MoneyError> {
        Ok(*self)
    }

    pub fn to_minor_i128(&self, _round: Round) -> Result<AnyMoney<'a, Minor<i128>>, MoneyError> {
        Ok(AnyMoney::new(self.currency, i128::from(self.raw)))
    }

    pub fn to_fixed_i64<const SCALE: u8>(
        &self,
        round: Round,
    ) -> Result<AnyMoney<'a, Fixed<i64, SCALE>>, MoneyError> {
        let wide = crate::cast::int_to_int(
            i128::from(self.raw),
            u32::from(self.currency.scale()),
            u32::from(SCALE),
            round,
            true,
        )?;
        Ok(AnyMoney::new(self.currency, crate::cast::fit_i64(wide)?))
    }

    pub fn to_fixed_i128<const SCALE: u8>(
        &self,
        round: Round,
    ) -> Result<AnyMoney<'a, Fixed<i128, SCALE>>, MoneyError> {
        let raw = crate::cast::int_to_int(
            i128::from(self.raw),
            u32::from(self.currency.scale()),
            u32::from(SCALE),
            round,
            false,
        )?;
        Ok(AnyMoney::new(self.currency, raw))
    }

    pub fn to_ratio(&self) -> Result<AnyMoney<'a, Ratio<i128>>, MoneyError> {
        let parts =
            crate::cast::int_to_ratio(i128::from(self.raw), u32::from(self.currency.scale()))?;
        Ok(AnyMoney::new(self.currency, parts))
    }

    #[cfg(feature = "decimal")]
    pub fn to_dec(&self, _round: Round) -> Result<AnyMoney<'a, crate::store::Dec>, MoneyError> {
        let raw =
            crate::store::decimal::decimal_from_int(i128::from(self.raw), self.currency.scale())?;
        Ok(AnyMoney::new(self.currency, raw))
    }
}

impl<C: CurrencyKind> Money<C, Minor<i128>> {
    pub const fn checked_add(self, rhs: Self) -> Result<Self, MoneyError> {
        match add_i128(self.raw, rhs.raw) {
            Ok(raw) => Ok(Self::from_raw(raw)),
            Err(err) => Err(err),
        }
    }
    pub const fn checked_sub(self, rhs: Self) -> Result<Self, MoneyError> {
        match sub_i128(self.raw, rhs.raw) {
            Ok(raw) => Ok(Self::from_raw(raw)),
            Err(err) => Err(err),
        }
    }
    pub const fn checked_neg(self) -> Result<Self, MoneyError> {
        match neg_i128(self.raw) {
            Ok(raw) => Ok(Self::from_raw(raw)),
            Err(err) => Err(err),
        }
    }
    pub const fn minor(self) -> i128 {
        self.raw
    }

    pub fn checked_rem(self, rhs: Self) -> Result<Self, MoneyError> {
        rem_i128(self.raw, rhs.raw).map(Self::from_raw)
    }
    pub fn checked_ratio(self, rhs: Self) -> Result<Fraction, MoneyError> {
        ratio_ints(self.raw, rhs.raw)
    }
    /// Empty input is zero in `C`.
    pub fn try_sum(iter: impl IntoIterator<Item = Self>) -> Result<Self, MoneyError> {
        let mut acc = Self::from_raw(0);
        for item in iter {
            acc = acc.checked_add(item)?;
        }
        Ok(acc)
    }
    pub fn is_zero(self) -> bool {
        self.raw == 0
    }
    pub fn is_positive(self) -> bool {
        self.raw > 0
    }
    pub fn is_negative(self) -> bool {
        self.raw < 0
    }
    pub fn signum(self) -> i8 {
        self.raw.signum() as i8
    }
    pub fn abs(self) -> Result<Self, MoneyError> {
        self.raw
            .checked_abs()
            .map(Self::from_raw)
            .ok_or(MoneyError::Overflow)
    }
    pub fn min(self, other: Self) -> Self {
        if self.raw <= other.raw { self } else { other }
    }
    pub fn max(self, other: Self) -> Self {
        if self.raw >= other.raw { self } else { other }
    }
    pub fn clamp(self, min: Self, max: Self) -> Self {
        assert!(min.raw <= max.raw, "clamp min greater than max");
        self.max(min).min(max)
    }

    pub fn checked_mul<S>(self, scalar: S, round: Round) -> Result<Self, MoneyError>
    where
        S: ScalarFor<Minor<i128>>,
    {
        apply_i128(self.raw, scalar.factor()?, round, false).map(Self::from_raw)
    }
    pub fn checked_div<S>(self, scalar: S, round: Round) -> Result<Self, MoneyError>
    where
        S: ScalarFor<Minor<i128>>,
    {
        apply_i128(self.raw, scalar.factor()?, round, true).map(Self::from_raw)
    }
    /// [`Self::checked_mul`] with [`Round::Unnecessary`].
    pub fn checked_mul_exact<S>(self, scalar: S) -> Result<Self, MoneyError>
    where
        S: ScalarFor<Minor<i128>>,
    {
        self.checked_mul(scalar, Round::Unnecessary)
    }

    pub fn split_array<const N: usize>(self) -> Result<[Self; N], MoneyError> {
        let mut raw = [0; N];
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

impl<C: StaticCurrency> fmt::Display for Money<C, Minor<i128>> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(C::INFO.code())?;
        f.write_str(" ")?;
        write_i128(self.raw, C::INFO.scale(), f)
    }
}

impl<'a> AnyMoney<'a, Minor<i128>> {
    fn same(&self, other: &AnyMoney<'_, Minor<i128>>) -> Result<(), MoneyError> {
        if self.currency == other.currency {
            Ok(())
        } else {
            Err(MoneyError::CurrencyMismatch)
        }
    }

    pub fn checked_neg(&self) -> Result<Self, MoneyError> {
        neg_i128(self.raw).map(|raw| Self {
            currency: self.currency,
            raw,
        })
    }
    pub fn checked_add(&self, rhs: &AnyMoney<'_, Minor<i128>>) -> Result<Self, MoneyError> {
        self.same(rhs)?;
        add_i128(self.raw, rhs.raw).map(|raw| Self {
            currency: self.currency,
            raw,
        })
    }
    pub fn checked_sub(&self, rhs: &AnyMoney<'_, Minor<i128>>) -> Result<Self, MoneyError> {
        self.same(rhs)?;
        sub_i128(self.raw, rhs.raw).map(|raw| Self {
            currency: self.currency,
            raw,
        })
    }
    pub fn checked_mul<S: ScalarFor<Minor<i128>>>(
        &self,
        scalar: S,
        round: Round,
    ) -> Result<Self, MoneyError> {
        apply_i128(self.raw, scalar.factor()?, round, false).map(|raw| Self {
            currency: self.currency,
            raw,
        })
    }
    pub fn checked_div<S: ScalarFor<Minor<i128>>>(
        &self,
        scalar: S,
        round: Round,
    ) -> Result<Self, MoneyError> {
        apply_i128(self.raw, scalar.factor()?, round, true).map(|raw| Self {
            currency: self.currency,
            raw,
        })
    }
    pub fn checked_mul_exact<S: ScalarFor<Minor<i128>>>(
        &self,
        scalar: S,
    ) -> Result<Self, MoneyError> {
        self.checked_mul(scalar, Round::Unnecessary)
    }
    pub fn checked_ratio(&self, rhs: &AnyMoney<'_, Minor<i128>>) -> Result<Fraction, MoneyError> {
        self.same(rhs)?;
        ratio_ints(self.raw, rhs.raw)
    }
    pub fn checked_rem(&self, rhs: &AnyMoney<'_, Minor<i128>>) -> Result<Self, MoneyError> {
        self.same(rhs)?;
        rem_i128(self.raw, rhs.raw).map(|raw| Self {
            currency: self.currency,
            raw,
        })
    }

    pub fn split_array<const N: usize>(&self) -> Result<[Self; N], MoneyError> {
        let mut raw = [0; N];
        split::split_i128(self.raw, &mut raw)?;
        let currency = self.currency;
        Ok(raw.map(|raw| Self { currency, raw }))
    }
    pub fn split_into(&self, out: &mut [Self]) -> Result<(), MoneyError> {
        let currency = self.currency;
        let ptr = out.as_mut_ptr();
        split::split_i128_each(self.raw, out.len(), |index, raw| {
            // SAFETY: `index` is in range, and the callback does not hold a
            // reference across calls.
            unsafe { ptr.add(index).write(Self { currency, raw }) };
            Ok(())
        })
    }
    pub fn allocate_into(&self, weights: &[u32], out: &mut [Self]) -> Result<(), MoneyError> {
        let currency = self.currency;
        let ptr = out.as_mut_ptr();
        split::allocate_i128_each(self.raw, weights, out.len(), |index, raw| {
            unsafe { ptr.add(index).write(Self { currency, raw }) };
            Ok(())
        })
    }

    /// Every item must match `currency`. An empty iterator is zero in that currency.
    pub fn checked_sum<'b>(
        currency: crate::currency::Currency<'a>,
        iter: impl IntoIterator<Item = AnyMoney<'b, Minor<i128>>>,
    ) -> Result<Self, MoneyError> {
        let mut acc = 0i128;
        for item in iter {
            if item.currency != currency {
                return Err(MoneyError::CurrencyMismatch);
            }
            acc = add_i128(acc, item.raw)?;
        }
        Ok(Self { currency, raw: acc })
    }
}

impl fmt::Display for AnyMoney<'_, Minor<i128>> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.currency.code())?;
        f.write_str(" ")?;
        write_i128(self.raw, self.currency.scale(), f)
    }
}

impl<C: CurrencyKind> Add for Money<C, Minor<i128>> {
    type Output = Self;
    fn add(self, rhs: Self) -> Self {
        self.checked_add(rhs).expect("money addition overflowed")
    }
}

impl<C: CurrencyKind> Sub for Money<C, Minor<i128>> {
    type Output = Self;
    fn sub(self, rhs: Self) -> Self {
        self.checked_sub(rhs).expect("money subtraction overflowed")
    }
}

impl<C: CurrencyKind> Neg for Money<C, Minor<i128>> {
    type Output = Self;
    fn neg(self) -> Self {
        self.checked_neg().expect("money negation overflowed")
    }
}

impl<C: CurrencyKind> Div for Money<C, Minor<i128>> {
    type Output = Fraction;
    fn div(self, rhs: Self) -> Fraction {
        self.checked_ratio(rhs).expect("money division failed")
    }
}

impl<C: CurrencyKind> Mul<i8> for Money<C, Minor<i128>> {
    type Output = Self;
    fn mul(self, rhs: i8) -> Self {
        self.checked_mul_exact(rhs)
            .expect("money multiplication overflowed")
    }
}

impl<C: CurrencyKind> Mul<Money<C, Minor<i128>>> for i8 {
    type Output = Money<C, Minor<i128>>;
    fn mul(self, rhs: Money<C, Minor<i128>>) -> Money<C, Minor<i128>> {
        rhs.checked_mul_exact(self)
            .expect("money multiplication overflowed")
    }
}

impl<C: CurrencyKind> Mul<i16> for Money<C, Minor<i128>> {
    type Output = Self;
    fn mul(self, rhs: i16) -> Self {
        self.checked_mul_exact(rhs)
            .expect("money multiplication overflowed")
    }
}

impl<C: CurrencyKind> Mul<Money<C, Minor<i128>>> for i16 {
    type Output = Money<C, Minor<i128>>;
    fn mul(self, rhs: Money<C, Minor<i128>>) -> Money<C, Minor<i128>> {
        rhs.checked_mul_exact(self)
            .expect("money multiplication overflowed")
    }
}

impl<C: CurrencyKind> Mul<i32> for Money<C, Minor<i128>> {
    type Output = Self;
    fn mul(self, rhs: i32) -> Self {
        self.checked_mul_exact(rhs)
            .expect("money multiplication overflowed")
    }
}

impl<C: CurrencyKind> Mul<Money<C, Minor<i128>>> for i32 {
    type Output = Money<C, Minor<i128>>;
    fn mul(self, rhs: Money<C, Minor<i128>>) -> Money<C, Minor<i128>> {
        rhs.checked_mul_exact(self)
            .expect("money multiplication overflowed")
    }
}

impl<C: CurrencyKind> Mul<i64> for Money<C, Minor<i128>> {
    type Output = Self;
    fn mul(self, rhs: i64) -> Self {
        self.checked_mul_exact(rhs)
            .expect("money multiplication overflowed")
    }
}

impl<C: CurrencyKind> Mul<Money<C, Minor<i128>>> for i64 {
    type Output = Money<C, Minor<i128>>;
    fn mul(self, rhs: Money<C, Minor<i128>>) -> Money<C, Minor<i128>> {
        rhs.checked_mul_exact(self)
            .expect("money multiplication overflowed")
    }
}

impl<C: CurrencyKind> Mul<i128> for Money<C, Minor<i128>> {
    type Output = Self;
    fn mul(self, rhs: i128) -> Self {
        self.checked_mul_exact(rhs)
            .expect("money multiplication overflowed")
    }
}

impl<C: CurrencyKind> Mul<Money<C, Minor<i128>>> for i128 {
    type Output = Money<C, Minor<i128>>;
    fn mul(self, rhs: Money<C, Minor<i128>>) -> Money<C, Minor<i128>> {
        rhs.checked_mul_exact(self)
            .expect("money multiplication overflowed")
    }
}

impl<C: CurrencyKind> Mul<isize> for Money<C, Minor<i128>> {
    type Output = Self;
    fn mul(self, rhs: isize) -> Self {
        self.checked_mul_exact(rhs)
            .expect("money multiplication overflowed")
    }
}

impl<C: CurrencyKind> Mul<Money<C, Minor<i128>>> for isize {
    type Output = Money<C, Minor<i128>>;
    fn mul(self, rhs: Money<C, Minor<i128>>) -> Money<C, Minor<i128>> {
        rhs.checked_mul_exact(self)
            .expect("money multiplication overflowed")
    }
}

impl<C: CurrencyKind> Mul<u8> for Money<C, Minor<i128>> {
    type Output = Self;
    fn mul(self, rhs: u8) -> Self {
        self.checked_mul_exact(rhs)
            .expect("money multiplication overflowed")
    }
}

impl<C: CurrencyKind> Mul<Money<C, Minor<i128>>> for u8 {
    type Output = Money<C, Minor<i128>>;
    fn mul(self, rhs: Money<C, Minor<i128>>) -> Money<C, Minor<i128>> {
        rhs.checked_mul_exact(self)
            .expect("money multiplication overflowed")
    }
}

impl<C: CurrencyKind> Mul<u16> for Money<C, Minor<i128>> {
    type Output = Self;
    fn mul(self, rhs: u16) -> Self {
        self.checked_mul_exact(rhs)
            .expect("money multiplication overflowed")
    }
}

impl<C: CurrencyKind> Mul<Money<C, Minor<i128>>> for u16 {
    type Output = Money<C, Minor<i128>>;
    fn mul(self, rhs: Money<C, Minor<i128>>) -> Money<C, Minor<i128>> {
        rhs.checked_mul_exact(self)
            .expect("money multiplication overflowed")
    }
}

impl<C: CurrencyKind> Mul<u32> for Money<C, Minor<i128>> {
    type Output = Self;
    fn mul(self, rhs: u32) -> Self {
        self.checked_mul_exact(rhs)
            .expect("money multiplication overflowed")
    }
}

impl<C: CurrencyKind> Mul<Money<C, Minor<i128>>> for u32 {
    type Output = Money<C, Minor<i128>>;
    fn mul(self, rhs: Money<C, Minor<i128>>) -> Money<C, Minor<i128>> {
        rhs.checked_mul_exact(self)
            .expect("money multiplication overflowed")
    }
}

impl<C: CurrencyKind> Mul<u64> for Money<C, Minor<i128>> {
    type Output = Self;
    fn mul(self, rhs: u64) -> Self {
        self.checked_mul_exact(rhs)
            .expect("money multiplication overflowed")
    }
}

impl<C: CurrencyKind> Mul<Money<C, Minor<i128>>> for u64 {
    type Output = Money<C, Minor<i128>>;
    fn mul(self, rhs: Money<C, Minor<i128>>) -> Money<C, Minor<i128>> {
        rhs.checked_mul_exact(self)
            .expect("money multiplication overflowed")
    }
}

impl<C: CurrencyKind> Mul<u128> for Money<C, Minor<i128>> {
    type Output = Self;
    fn mul(self, rhs: u128) -> Self {
        self.checked_mul_exact(rhs)
            .expect("money multiplication overflowed")
    }
}

impl<C: CurrencyKind> Mul<Money<C, Minor<i128>>> for u128 {
    type Output = Money<C, Minor<i128>>;
    fn mul(self, rhs: Money<C, Minor<i128>>) -> Money<C, Minor<i128>> {
        rhs.checked_mul_exact(self)
            .expect("money multiplication overflowed")
    }
}

impl<C: CurrencyKind> Mul<usize> for Money<C, Minor<i128>> {
    type Output = Self;
    fn mul(self, rhs: usize) -> Self {
        self.checked_mul_exact(rhs)
            .expect("money multiplication overflowed")
    }
}

impl<C: CurrencyKind> Mul<Money<C, Minor<i128>>> for usize {
    type Output = Money<C, Minor<i128>>;
    fn mul(self, rhs: Money<C, Minor<i128>>) -> Money<C, Minor<i128>> {
        rhs.checked_mul_exact(self)
            .expect("money multiplication overflowed")
    }
}

impl<C: StaticCurrency> Money<C, Minor<i128>> {
    pub fn to_minor_i64(self, _round: Round) -> Result<Money<C, Minor<i64>>, MoneyError> {
        Ok(Money::from_raw(crate::cast::fit_i64(self.raw)?))
    }

    pub fn to_minor_i128(self, _round: Round) -> Result<Money<C, Minor<i128>>, MoneyError> {
        Ok(self)
    }

    pub fn to_fixed_i64<const SCALE: u8>(
        self,
        round: Round,
    ) -> Result<Money<C, Fixed<i64, SCALE>>, MoneyError> {
        let wide = crate::cast::int_to_int(
            self.raw,
            u32::from(C::INFO.scale()),
            u32::from(SCALE),
            round,
            true,
        )?;
        Ok(Money::from_raw(crate::cast::fit_i64(wide)?))
    }

    pub fn to_fixed_i128<const SCALE: u8>(
        self,
        round: Round,
    ) -> Result<Money<C, Fixed<i128, SCALE>>, MoneyError> {
        let raw = crate::cast::int_to_int(
            self.raw,
            u32::from(C::INFO.scale()),
            u32::from(SCALE),
            round,
            false,
        )?;
        Ok(Money::from_raw(raw))
    }

    pub fn to_ratio(self) -> Result<Money<C, Ratio<i128>>, MoneyError> {
        let parts = crate::cast::int_to_ratio(self.raw, u32::from(C::INFO.scale()))?;
        Ok(Money::from_raw(parts))
    }

    #[cfg(feature = "decimal")]
    pub fn to_dec(self, _round: Round) -> Result<Money<C, crate::store::Dec>, MoneyError> {
        let raw = crate::store::decimal::decimal_from_int(self.raw, C::INFO.scale())?;
        Ok(Money::from_raw(raw))
    }

    pub fn checked_eq_value(self, other: Money<C, Ratio<i128>>) -> Result<bool, MoneyError> {
        let left = self.to_ratio()?;
        Ok(super::ratio::same_value(left.parts(), other.parts()))
    }
}

impl<'a> AnyMoney<'a, Minor<i128>> {
    pub fn to_minor_i64(&self, _round: Round) -> Result<AnyMoney<'a, Minor<i64>>, MoneyError> {
        Ok(AnyMoney::new(
            self.currency,
            crate::cast::fit_i64(self.raw)?,
        ))
    }

    pub fn to_minor_i128(&self, _round: Round) -> Result<AnyMoney<'a, Minor<i128>>, MoneyError> {
        Ok(*self)
    }

    pub fn to_fixed_i64<const SCALE: u8>(
        &self,
        round: Round,
    ) -> Result<AnyMoney<'a, Fixed<i64, SCALE>>, MoneyError> {
        let wide = crate::cast::int_to_int(
            self.raw,
            u32::from(self.currency.scale()),
            u32::from(SCALE),
            round,
            true,
        )?;
        Ok(AnyMoney::new(self.currency, crate::cast::fit_i64(wide)?))
    }

    pub fn to_fixed_i128<const SCALE: u8>(
        &self,
        round: Round,
    ) -> Result<AnyMoney<'a, Fixed<i128, SCALE>>, MoneyError> {
        let raw = crate::cast::int_to_int(
            self.raw,
            u32::from(self.currency.scale()),
            u32::from(SCALE),
            round,
            false,
        )?;
        Ok(AnyMoney::new(self.currency, raw))
    }

    pub fn to_ratio(&self) -> Result<AnyMoney<'a, Ratio<i128>>, MoneyError> {
        let parts = crate::cast::int_to_ratio(self.raw, u32::from(self.currency.scale()))?;
        Ok(AnyMoney::new(self.currency, parts))
    }

    #[cfg(feature = "decimal")]
    pub fn to_dec(&self, _round: Round) -> Result<AnyMoney<'a, crate::store::Dec>, MoneyError> {
        let raw = crate::store::decimal::decimal_from_int(self.raw, self.currency.scale())?;
        Ok(AnyMoney::new(self.currency, raw))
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

pub(crate) fn scaled_ratio(raw: i128, scale: u32) -> Result<(i128, u128), MoneyError> {
    if raw == 0 {
        return Ok((0, 1));
    }
    let neg = raw < 0;
    let mut mag = raw.unsigned_abs();
    let mut scale = scale;
    // Cancel factors of ten, then leftover factors of two and five, so
    // `100 / 10^40` becomes `1 / 10^38` instead of overflowing the power.
    let tens = trailing_tens(mag).min(scale);
    mag /= pow10_small(tens);
    scale -= tens;
    let twos = mag.trailing_zeros().min(scale);
    mag >>= twos;
    scale -= twos;
    while scale > 0 && mag % 5 == 0 {
        mag /= 5;
        scale -= 1;
    }
    let den = pow10_u128_checked(scale)?;
    let numer = if neg {
        if mag > i128::MAX as u128 {
            return Err(MoneyError::Overflow);
        }
        -(mag as i128)
    } else {
        i128::try_from(mag).map_err(|_| MoneyError::Overflow)?
    };
    Ok((numer, den))
}

fn trailing_tens(mut mag: u128) -> u32 {
    let mut n = 0u32;
    while mag % 10 == 0 && mag > 0 {
        mag /= 10;
        n += 1;
    }
    n
}

fn pow10_small(exp: u32) -> u128 {
    let mut acc = 1u128;
    for _ in 0..exp {
        acc *= 10;
    }
    acc
}

fn pow10_u128_checked(exp: u32) -> Result<u128, MoneyError> {
    crate::wide::pow10_u128(exp).or(Err(MoneyError::Overflow))
}
