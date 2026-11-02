//! Integer count of minor units. The scale is read from the currency, not stored.

use core::fmt;
use core::marker::PhantomData;
use core::str::FromStr;

use super::sealed::Sealed;
use super::{Store, SumRaw, WriteAmount, impl_money_ops, impl_store_cast};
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

impl SumRaw for Minor<i64> {
    fn zero_raw() -> i64 {
        0
    }
    fn add_raw(a: i64, b: i64) -> Result<i64, MoneyError> {
        add_i64(a, b)
    }
}

impl SumRaw for Minor<i128> {
    fn zero_raw() -> i128 {
        0
    }
    fn add_raw(a: i128, b: i128) -> Result<i128, MoneyError> {
        add_i128(a, b)
    }
}

impl WriteAmount for Minor<i64> {
    fn write_amount(raw: i64, currency_scale: u8, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write_i64(raw, currency_scale, f)
    }
}

impl WriteAmount for Minor<i128> {
    fn write_amount(raw: i128, currency_scale: u8, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write_i128(raw, currency_scale, f)
    }
}

macro_rules! impl_minor {
    ($raw:ty, $add:path, $sub:path, $neg:path, $rem:path, $apply:path, $split:path, $split_each:path, $alloc:path, $alloc_each:path, $write:path) => {
        impl<C: CurrencyKind> Money<C, Minor<$raw>> {
            pub const fn checked_add(self, rhs: Self) -> Result<Self, MoneyError> {
                match $add(self.raw, rhs.raw) {
                    Ok(raw) => Ok(Self::from_raw(raw)),
                    Err(err) => Err(err),
                }
            }
            pub const fn checked_sub(self, rhs: Self) -> Result<Self, MoneyError> {
                match $sub(self.raw, rhs.raw) {
                    Ok(raw) => Ok(Self::from_raw(raw)),
                    Err(err) => Err(err),
                }
            }
            pub const fn checked_neg(self) -> Result<Self, MoneyError> {
                match $neg(self.raw) {
                    Ok(raw) => Ok(Self::from_raw(raw)),
                    Err(err) => Err(err),
                }
            }
            pub const fn minor(self) -> $raw {
                self.raw
            }

            pub fn checked_rem(self, rhs: Self) -> Result<Self, MoneyError> {
                $rem(self.raw, rhs.raw).map(Self::from_raw)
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
                self.raw.checked_abs().map(Self::from_raw).ok_or(MoneyError::Overflow)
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
                S: ScalarFor<Minor<$raw>>,
            {
                $apply(self.raw, scalar.factor()?, round, false).map(Self::from_raw)
            }
            pub fn checked_div<S>(self, scalar: S, round: Round) -> Result<Self, MoneyError>
            where
                S: ScalarFor<Minor<$raw>>,
            {
                $apply(self.raw, scalar.factor()?, round, true).map(Self::from_raw)
            }
            /// [`Self::checked_mul`] with [`Round::Unnecessary`].
            pub fn checked_mul_exact<S>(self, scalar: S) -> Result<Self, MoneyError>
            where
                S: ScalarFor<Minor<$raw>>,
            {
                self.checked_mul(scalar, Round::Unnecessary)
            }

            pub fn split_array<const N: usize>(self) -> Result<[Self; N], MoneyError> {
                let mut raw = [0 as $raw; N];
                $split(self.raw, &mut raw)?;
                Ok(raw.map(Self::from_raw))
            }
            pub fn split_into(self, out: &mut [Self]) -> Result<(), MoneyError> {
                $split(self.raw, raw_slice_mut(out))
            }
            pub fn allocate_into(self, weights: &[u32], out: &mut [Self]) -> Result<(), MoneyError> {
                $alloc(self.raw, weights, raw_slice_mut(out))
            }
            #[cfg(feature = "alloc")]
            pub fn split_vec(self, n: usize) -> Result<alloc::vec::Vec<Self>, MoneyError> {
                let mut raw = alloc::vec![0 as $raw; n];
                $split(self.raw, &mut raw)?;
                Ok(raw.into_iter().map(Self::from_raw).collect())
            }
            #[cfg(feature = "alloc")]
            pub fn allocate(self, weights: &[u32]) -> Result<alloc::vec::Vec<Self>, MoneyError> {
                let mut raw = alloc::vec![0 as $raw; weights.len()];
                $alloc(self.raw, weights, &mut raw)?;
                Ok(raw.into_iter().map(Self::from_raw).collect())
            }
        }

        impl<C: StaticCurrency> fmt::Display for Money<C, Minor<$raw>> {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(C::INFO.code())?;
                f.write_str(" ")?;
                $write(self.raw, C::INFO.scale(), f)
            }
        }

        impl<'a> AnyMoney<'a, Minor<$raw>> {
            fn same(&self, other: &AnyMoney<'_, Minor<$raw>>) -> Result<(), MoneyError> {
                if self.currency == other.currency {
                    Ok(())
                } else {
                    Err(MoneyError::CurrencyMismatch)
                }
            }

            pub fn checked_neg(&self) -> Result<Self, MoneyError> {
                $neg(self.raw).map(|raw| Self {
                    currency: self.currency,
                    raw,
                })
            }
            pub fn checked_add(&self, rhs: &AnyMoney<'_, Minor<$raw>>) -> Result<Self, MoneyError> {
                self.same(rhs)?;
                $add(self.raw, rhs.raw).map(|raw| Self {
                    currency: self.currency,
                    raw,
                })
            }
            pub fn checked_sub(&self, rhs: &AnyMoney<'_, Minor<$raw>>) -> Result<Self, MoneyError> {
                self.same(rhs)?;
                $sub(self.raw, rhs.raw).map(|raw| Self {
                    currency: self.currency,
                    raw,
                })
            }
            pub fn checked_mul<S: ScalarFor<Minor<$raw>>>(
                &self,
                scalar: S,
                round: Round,
            ) -> Result<Self, MoneyError> {
                $apply(self.raw, scalar.factor()?, round, false).map(|raw| Self {
                    currency: self.currency,
                    raw,
                })
            }
            pub fn checked_div<S: ScalarFor<Minor<$raw>>>(
                &self,
                scalar: S,
                round: Round,
            ) -> Result<Self, MoneyError> {
                $apply(self.raw, scalar.factor()?, round, true).map(|raw| Self {
                    currency: self.currency,
                    raw,
                })
            }
            pub fn checked_mul_exact<S: ScalarFor<Minor<$raw>>>(
                &self,
                scalar: S,
            ) -> Result<Self, MoneyError> {
                self.checked_mul(scalar, Round::Unnecessary)
            }
            pub fn checked_ratio(
                &self,
                rhs: &AnyMoney<'_, Minor<$raw>>,
            ) -> Result<Fraction, MoneyError> {
                self.same(rhs)?;
                ratio_ints(i128::from(self.raw), i128::from(rhs.raw))
            }
            pub fn checked_rem(&self, rhs: &AnyMoney<'_, Minor<$raw>>) -> Result<Self, MoneyError> {
                self.same(rhs)?;
                $rem(self.raw, rhs.raw).map(|raw| Self {
                    currency: self.currency,
                    raw,
                })
            }

            pub fn split_array<const N: usize>(&self) -> Result<[Self; N], MoneyError> {
                let mut raw = [0 as $raw; N];
                $split(self.raw, &mut raw)?;
                let currency = self.currency;
                Ok(raw.map(|raw| Self { currency, raw }))
            }
            pub fn split_into(&self, out: &mut [Self]) -> Result<(), MoneyError> {
                let currency = self.currency;
                let ptr = out.as_mut_ptr();
                $split_each(self.raw, out.len(), |index, raw| {
                    // SAFETY: `index` is in range, and the callback does not hold a
                    // reference across calls.
                    unsafe { ptr.add(index).write(Self { currency, raw }) };
                    Ok(())
                })
            }
            pub fn allocate_into(
                &self,
                weights: &[u32],
                out: &mut [Self],
            ) -> Result<(), MoneyError> {
                let currency = self.currency;
                let ptr = out.as_mut_ptr();
                $alloc_each(self.raw, weights, out.len(), |index, raw| {
                    unsafe { ptr.add(index).write(Self { currency, raw }) };
                    Ok(())
                })
            }
        }

        impl fmt::Display for AnyMoney<'_, Minor<$raw>> {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(self.currency.code())?;
                f.write_str(" ")?;
                $write(self.raw, self.currency.scale(), f)
            }
        }

        impl_money_ops!({C: CurrencyKind} Money<C, Minor<$raw>>);
        impl_store_cast!([] Minor<$raw>);
    };
}

impl_minor!(
    i64,
    add_i64,
    sub_i64,
    neg_i64,
    rem_i64,
    apply_i64,
    split::split_i64,
    split::split_i64_each,
    split::allocate_i64,
    split::allocate_i64_each,
    write_i64
);
impl_minor!(
    i128,
    add_i128,
    sub_i128,
    neg_i128,
    rem_i128,
    apply_i128,
    split::split_i128,
    split::split_i128_each,
    split::allocate_i128,
    split::allocate_i128_each,
    write_i128
);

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
