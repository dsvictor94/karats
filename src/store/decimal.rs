//! `rust_decimal::Decimal` store. Scale lives in the decimal, not in the currency.

use core::fmt;
use core::ops::{Add, Div, Mul, Neg, Sub};

use num_traits::{CheckedAdd, CheckedRem, CheckedSub};

use super::minor::scaled_ratio;
use super::sealed::Sealed;
use super::{Store, SumRaw, WriteAmount};
use crate::cast::CastFrom;
use crate::currency::{CurrencyKind, StaticCurrency};
use crate::error::MoneyError;
use crate::format::write_scaled;
use crate::fraction::Fraction;
use crate::money::{AnyMoney, Money};
use crate::round::{Round, mul_div_fit, round_div_i128};
use crate::scalar::{Factor, ScalarFor, orient};
use crate::store::ratio::{self, RatioParts, normalize};
use crate::store::{Fixed, Minor, Ratio, rescale_int};
use crate::wide::pow10_u128;
use rust_decimal::Decimal;

/// Optional decimal store. Sixteen bytes. Enable the `decimal` feature.
#[derive(Copy, Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct Dec;

impl Sealed for Dec {}

impl Store for Dec {
    type Raw = Decimal;
}

fn checked(value: Option<Decimal>) -> Result<Decimal, MoneyError> {
    value.ok_or(MoneyError::Overflow)
}

fn dec_ratio(raw: Decimal) -> Result<Fraction, MoneyError> {
    let (num, den) = scaled_ratio(raw.mantissa(), raw.scale())?;
    Fraction::new(num, den)
}

fn add_dec(a: Decimal, b: Decimal) -> Result<Decimal, MoneyError> {
    checked(CheckedAdd::checked_add(&a, &b))
}

fn sub_dec(a: Decimal, b: Decimal) -> Result<Decimal, MoneyError> {
    checked(CheckedSub::checked_sub(&a, &b))
}

fn neg_dec(a: Decimal) -> Result<Decimal, MoneyError> {
    Ok(-a)
}

fn rem_dec(a: Decimal, b: Decimal) -> Result<Decimal, MoneyError> {
    if b.is_zero() {
        return Err(MoneyError::DivisionByZero);
    }
    checked(CheckedRem::checked_rem(&a, &b))
}

fn ratio_dec(a: Decimal, b: Decimal) -> Result<Fraction, MoneyError> {
    if b.is_zero() {
        return Err(MoneyError::DivisionByZero);
    }
    let left = dec_ratio(a)?;
    let right = dec_ratio(b)?;
    // (n1/d1) / (n2/d2) = (n1*d2) / (d1*|n2|), reduced before fitting.
    let neg = (left.numerator() < 0) ^ (right.numerator() < 0);
    let parts = ratio::mul_parts_factor(
        RatioParts::new_reduced(left.numerator(), left.denominator()),
        neg ^ (left.numerator() < 0),
        right.denominator(),
        right.numerator().unsigned_abs(),
    )?;
    Ok(Fraction::from_reduced(
        parts.numerator(),
        parts.denominator(),
    ))
}

fn apply_dec(raw: Decimal, factor: Factor, round: Round, div: bool) -> Result<Decimal, MoneyError> {
    match factor {
        Factor::Ratio { neg, mag, den } => {
            let (neg, mag, den) = orient(neg, mag, den, div)?;
            let numer = mul_div_fit(raw.mantissa(), neg, mag, den, round, false)?;
            Decimal::try_from_i128_with_scale(numer, raw.scale()).map_err(|_| MoneyError::Overflow)
        }
        #[cfg(feature = "approx")]
        Factor::Approx(value) => apply_approx(raw, value, round, div),
    }
}

#[cfg(feature = "approx")]
fn apply_approx(raw: Decimal, factor: f64, round: Round, div: bool) -> Result<Decimal, MoneyError> {
    if div && factor == 0.0 {
        return Err(MoneyError::DivisionByZero);
    }
    let scale_factor = if div { 1.0 / factor } else { factor };
    let value = raw.mantissa() as f64 / 10f64.powi(raw.scale() as i32) * scale_factor;
    let scale = raw.scale();
    let scaled = value * 10f64.powi(scale as i32);
    let mantissa = crate::approx::round_f64(scaled, round)?;
    Decimal::try_from_i128_with_scale(mantissa, scale).map_err(|_| MoneyError::Overflow)
}

fn write_dec(raw: Decimal, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    write_scaled(raw.mantissa(), raw.scale(), f)
}

fn sign_dec(raw: Decimal) -> i8 {
    if raw.is_zero() {
        0
    } else if raw.is_sign_negative() {
        -1
    } else {
        1
    }
}

impl SumRaw for Dec {
    fn zero_raw() -> Decimal {
        Decimal::ZERO
    }
    fn add_raw(a: Decimal, b: Decimal) -> Result<Decimal, MoneyError> {
        add_dec(a, b)
    }
}

impl WriteAmount for Dec {
    fn write_amount(raw: Decimal, _currency_scale: u8, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write_dec(raw, f)
    }
}

impl<C: CurrencyKind> Money<C, Dec> {
    pub fn from_decimal(raw: Decimal) -> Self {
        Self::from_raw(raw)
    }
    pub fn decimal(self) -> Decimal {
        self.raw
    }
    pub fn checked_add(self, rhs: Self) -> Result<Self, MoneyError> {
        add_dec(self.raw, rhs.raw).map(Self::from_raw)
    }
    pub fn checked_sub(self, rhs: Self) -> Result<Self, MoneyError> {
        sub_dec(self.raw, rhs.raw).map(Self::from_raw)
    }
    pub fn checked_neg(self) -> Result<Self, MoneyError> {
        neg_dec(self.raw).map(Self::from_raw)
    }
    pub fn checked_rem(self, rhs: Self) -> Result<Self, MoneyError> {
        rem_dec(self.raw, rhs.raw).map(Self::from_raw)
    }
    pub fn checked_ratio(self, rhs: Self) -> Result<Fraction, MoneyError> {
        ratio_dec(self.raw, rhs.raw)
    }
    /// Empty input is zero in `C`.
    pub fn try_sum(iter: impl IntoIterator<Item = Self>) -> Result<Self, MoneyError> {
        let mut acc = Self::from_raw(Decimal::ZERO);
        for item in iter {
            acc = acc.checked_add(item)?;
        }
        Ok(acc)
    }
    pub fn is_zero(self) -> bool {
        self.raw.is_zero()
    }
    pub fn is_positive(self) -> bool {
        sign_dec(self.raw) > 0
    }
    pub fn is_negative(self) -> bool {
        sign_dec(self.raw) < 0
    }
    pub fn signum(self) -> i8 {
        sign_dec(self.raw)
    }
    pub fn abs(self) -> Result<Self, MoneyError> {
        Ok(Self::from_raw(self.raw.abs()))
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
        S: ScalarFor<Dec>,
    {
        apply_dec(self.raw, scalar.factor()?, round, false).map(Self::from_raw)
    }
    pub fn checked_div<S>(self, scalar: S, round: Round) -> Result<Self, MoneyError>
    where
        S: ScalarFor<Dec>,
    {
        apply_dec(self.raw, scalar.factor()?, round, true).map(Self::from_raw)
    }
    /// [`Self::checked_mul`] with [`Round::Unnecessary`].
    pub fn checked_mul_exact<S>(self, scalar: S) -> Result<Self, MoneyError>
    where
        S: ScalarFor<Dec>,
    {
        self.checked_mul(scalar, Round::Unnecessary)
    }
}

impl<C: StaticCurrency> fmt::Display for Money<C, Dec> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(C::INFO.code())?;
        f.write_str(" ")?;
        write_dec(self.raw, f)
    }
}

impl<'a> AnyMoney<'a, Dec> {
    fn same(&self, other: &AnyMoney<'_, Dec>) -> Result<(), MoneyError> {
        if self.currency == other.currency {
            Ok(())
        } else {
            Err(MoneyError::CurrencyMismatch)
        }
    }
    pub fn checked_neg(&self) -> Result<Self, MoneyError> {
        neg_dec(self.raw).map(|raw| Self {
            currency: self.currency,
            raw,
        })
    }
    pub fn checked_add(&self, rhs: &AnyMoney<'_, Dec>) -> Result<Self, MoneyError> {
        self.same(rhs)?;
        add_dec(self.raw, rhs.raw).map(|raw| Self {
            currency: self.currency,
            raw,
        })
    }
    pub fn checked_sub(&self, rhs: &AnyMoney<'_, Dec>) -> Result<Self, MoneyError> {
        self.same(rhs)?;
        sub_dec(self.raw, rhs.raw).map(|raw| Self {
            currency: self.currency,
            raw,
        })
    }
    pub fn checked_mul<S: ScalarFor<Dec>>(
        &self,
        scalar: S,
        round: Round,
    ) -> Result<Self, MoneyError> {
        apply_dec(self.raw, scalar.factor()?, round, false).map(|raw| Self {
            currency: self.currency,
            raw,
        })
    }
    pub fn checked_div<S: ScalarFor<Dec>>(
        &self,
        scalar: S,
        round: Round,
    ) -> Result<Self, MoneyError> {
        apply_dec(self.raw, scalar.factor()?, round, true).map(|raw| Self {
            currency: self.currency,
            raw,
        })
    }
    pub fn checked_mul_exact<S: ScalarFor<Dec>>(&self, scalar: S) -> Result<Self, MoneyError> {
        self.checked_mul(scalar, Round::Unnecessary)
    }
    pub fn checked_ratio(&self, rhs: &AnyMoney<'_, Dec>) -> Result<Fraction, MoneyError> {
        self.same(rhs)?;
        ratio_dec(self.raw, rhs.raw)
    }
    pub fn checked_rem(&self, rhs: &AnyMoney<'_, Dec>) -> Result<Self, MoneyError> {
        self.same(rhs)?;
        rem_dec(self.raw, rhs.raw).map(|raw| Self {
            currency: self.currency,
            raw,
        })
    }
}

impl fmt::Display for AnyMoney<'_, Dec> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.currency.code())?;
        f.write_str(" ")?;
        write_dec(self.raw, f)
    }
}

impl<C: CurrencyKind> Add for Money<C, Dec> {
    type Output = Self;
    fn add(self, rhs: Self) -> Self {
        self.checked_add(rhs).expect("money addition overflowed")
    }
}

impl<C: CurrencyKind> Sub for Money<C, Dec> {
    type Output = Self;
    fn sub(self, rhs: Self) -> Self {
        self.checked_sub(rhs).expect("money subtraction overflowed")
    }
}

impl<C: CurrencyKind> Neg for Money<C, Dec> {
    type Output = Self;
    fn neg(self) -> Self {
        self.checked_neg().expect("money negation overflowed")
    }
}

impl<C: CurrencyKind> Div for Money<C, Dec> {
    type Output = Fraction;
    fn div(self, rhs: Self) -> Fraction {
        self.checked_ratio(rhs).expect("money division failed")
    }
}

impl<C: CurrencyKind> Mul<i8> for Money<C, Dec> {
    type Output = Self;
    fn mul(self, rhs: i8) -> Self {
        self.checked_mul_exact(rhs)
            .expect("money multiplication overflowed")
    }
}

impl<C: CurrencyKind> Mul<Money<C, Dec>> for i8 {
    type Output = Money<C, Dec>;
    fn mul(self, rhs: Money<C, Dec>) -> Money<C, Dec> {
        rhs.checked_mul_exact(self)
            .expect("money multiplication overflowed")
    }
}

impl<C: CurrencyKind> Mul<i16> for Money<C, Dec> {
    type Output = Self;
    fn mul(self, rhs: i16) -> Self {
        self.checked_mul_exact(rhs)
            .expect("money multiplication overflowed")
    }
}

impl<C: CurrencyKind> Mul<Money<C, Dec>> for i16 {
    type Output = Money<C, Dec>;
    fn mul(self, rhs: Money<C, Dec>) -> Money<C, Dec> {
        rhs.checked_mul_exact(self)
            .expect("money multiplication overflowed")
    }
}

impl<C: CurrencyKind> Mul<i32> for Money<C, Dec> {
    type Output = Self;
    fn mul(self, rhs: i32) -> Self {
        self.checked_mul_exact(rhs)
            .expect("money multiplication overflowed")
    }
}

impl<C: CurrencyKind> Mul<Money<C, Dec>> for i32 {
    type Output = Money<C, Dec>;
    fn mul(self, rhs: Money<C, Dec>) -> Money<C, Dec> {
        rhs.checked_mul_exact(self)
            .expect("money multiplication overflowed")
    }
}

impl<C: CurrencyKind> Mul<i64> for Money<C, Dec> {
    type Output = Self;
    fn mul(self, rhs: i64) -> Self {
        self.checked_mul_exact(rhs)
            .expect("money multiplication overflowed")
    }
}

impl<C: CurrencyKind> Mul<Money<C, Dec>> for i64 {
    type Output = Money<C, Dec>;
    fn mul(self, rhs: Money<C, Dec>) -> Money<C, Dec> {
        rhs.checked_mul_exact(self)
            .expect("money multiplication overflowed")
    }
}

impl<C: CurrencyKind> Mul<i128> for Money<C, Dec> {
    type Output = Self;
    fn mul(self, rhs: i128) -> Self {
        self.checked_mul_exact(rhs)
            .expect("money multiplication overflowed")
    }
}

impl<C: CurrencyKind> Mul<Money<C, Dec>> for i128 {
    type Output = Money<C, Dec>;
    fn mul(self, rhs: Money<C, Dec>) -> Money<C, Dec> {
        rhs.checked_mul_exact(self)
            .expect("money multiplication overflowed")
    }
}

impl<C: CurrencyKind> Mul<isize> for Money<C, Dec> {
    type Output = Self;
    fn mul(self, rhs: isize) -> Self {
        self.checked_mul_exact(rhs)
            .expect("money multiplication overflowed")
    }
}

impl<C: CurrencyKind> Mul<Money<C, Dec>> for isize {
    type Output = Money<C, Dec>;
    fn mul(self, rhs: Money<C, Dec>) -> Money<C, Dec> {
        rhs.checked_mul_exact(self)
            .expect("money multiplication overflowed")
    }
}

impl<C: CurrencyKind> Mul<u8> for Money<C, Dec> {
    type Output = Self;
    fn mul(self, rhs: u8) -> Self {
        self.checked_mul_exact(rhs)
            .expect("money multiplication overflowed")
    }
}

impl<C: CurrencyKind> Mul<Money<C, Dec>> for u8 {
    type Output = Money<C, Dec>;
    fn mul(self, rhs: Money<C, Dec>) -> Money<C, Dec> {
        rhs.checked_mul_exact(self)
            .expect("money multiplication overflowed")
    }
}

impl<C: CurrencyKind> Mul<u16> for Money<C, Dec> {
    type Output = Self;
    fn mul(self, rhs: u16) -> Self {
        self.checked_mul_exact(rhs)
            .expect("money multiplication overflowed")
    }
}

impl<C: CurrencyKind> Mul<Money<C, Dec>> for u16 {
    type Output = Money<C, Dec>;
    fn mul(self, rhs: Money<C, Dec>) -> Money<C, Dec> {
        rhs.checked_mul_exact(self)
            .expect("money multiplication overflowed")
    }
}

impl<C: CurrencyKind> Mul<u32> for Money<C, Dec> {
    type Output = Self;
    fn mul(self, rhs: u32) -> Self {
        self.checked_mul_exact(rhs)
            .expect("money multiplication overflowed")
    }
}

impl<C: CurrencyKind> Mul<Money<C, Dec>> for u32 {
    type Output = Money<C, Dec>;
    fn mul(self, rhs: Money<C, Dec>) -> Money<C, Dec> {
        rhs.checked_mul_exact(self)
            .expect("money multiplication overflowed")
    }
}

impl<C: CurrencyKind> Mul<u64> for Money<C, Dec> {
    type Output = Self;
    fn mul(self, rhs: u64) -> Self {
        self.checked_mul_exact(rhs)
            .expect("money multiplication overflowed")
    }
}

impl<C: CurrencyKind> Mul<Money<C, Dec>> for u64 {
    type Output = Money<C, Dec>;
    fn mul(self, rhs: Money<C, Dec>) -> Money<C, Dec> {
        rhs.checked_mul_exact(self)
            .expect("money multiplication overflowed")
    }
}

impl<C: CurrencyKind> Mul<u128> for Money<C, Dec> {
    type Output = Self;
    fn mul(self, rhs: u128) -> Self {
        self.checked_mul_exact(rhs)
            .expect("money multiplication overflowed")
    }
}

impl<C: CurrencyKind> Mul<Money<C, Dec>> for u128 {
    type Output = Money<C, Dec>;
    fn mul(self, rhs: Money<C, Dec>) -> Money<C, Dec> {
        rhs.checked_mul_exact(self)
            .expect("money multiplication overflowed")
    }
}

impl<C: CurrencyKind> Mul<usize> for Money<C, Dec> {
    type Output = Self;
    fn mul(self, rhs: usize) -> Self {
        self.checked_mul_exact(rhs)
            .expect("money multiplication overflowed")
    }
}

impl<C: CurrencyKind> Mul<Money<C, Dec>> for usize {
    type Output = Money<C, Dec>;
    fn mul(self, rhs: Money<C, Dec>) -> Money<C, Dec> {
        rhs.checked_mul_exact(self)
            .expect("money multiplication overflowed")
    }
}

impl<C: StaticCurrency> Money<C, Dec> {
    pub fn cast<R2>(self, round: Round) -> Result<Money<C, R2>, MoneyError>
    where
        R2: Store + CastFrom<Dec>,
    {
        R2::cast_from(self.minor_units(), C::INFO.scale(), round).map(Money::from_raw)
    }

    pub fn to_minor<I>(self, round: Round) -> Result<Money<C, Minor<I>>, MoneyError>
    where
        Minor<I>: Store + CastFrom<Dec>,
    {
        self.cast(round)
    }

    pub fn to_fixed<I, const SCALE: u8>(
        self,
        round: Round,
    ) -> Result<Money<C, Fixed<I, SCALE>>, MoneyError>
    where
        Fixed<I, SCALE>: Store + CastFrom<Dec>,
    {
        self.cast(round)
    }

    pub fn to_ratio(self) -> Result<Money<C, Ratio<i128>>, MoneyError>
    where
        Ratio<i128>: CastFrom<Dec>,
    {
        self.cast(Round::Unnecessary)
    }

    pub fn checked_eq_value<R2>(self, other: Money<C, R2>) -> Result<bool, MoneyError>
    where
        R2: Store,
        Ratio<i128>: CastFrom<Dec> + CastFrom<R2>,
    {
        let scale = C::INFO.scale();
        let left = <Ratio<i128> as CastFrom<Dec>>::cast_from(
            self.minor_units(),
            scale,
            Round::Unnecessary,
        )?;
        let right = <Ratio<i128> as CastFrom<R2>>::cast_from(
            other.minor_units(),
            scale,
            Round::Unnecessary,
        )?;
        Ok(ratio::same_value(left, right))
    }
}

impl<'a> AnyMoney<'a, Dec> {
    pub fn cast<R2>(&self, round: Round) -> Result<AnyMoney<'a, R2>, MoneyError>
    where
        R2: Store + CastFrom<Dec>,
    {
        R2::cast_from(*self.container(), self.currency().scale(), round)
            .map(|raw| AnyMoney::new(self.currency(), raw))
    }
}

#[allow(dead_code)]
pub(crate) fn round_decimal(raw: Decimal, round: Round) -> Result<i128, MoneyError> {
    let den = pow10_u128(raw.scale())?;
    round_div_i128(raw.mantissa(), den, round)
}

fn from_scaled(raw: i128, scale: u32) -> Result<Decimal, MoneyError> {
    Decimal::try_from_i128_with_scale(raw, scale).map_err(|_| MoneyError::Overflow)
}

impl CastFrom<Minor<i64>> for Dec {
    fn cast_from(raw: i64, currency_scale: u8, _: Round) -> Result<Decimal, MoneyError> {
        from_scaled(i128::from(raw), u32::from(currency_scale))
    }
}
impl CastFrom<Minor<i128>> for Dec {
    fn cast_from(raw: i128, currency_scale: u8, _: Round) -> Result<Decimal, MoneyError> {
        from_scaled(raw, u32::from(currency_scale))
    }
}
impl<const SCALE: u8> CastFrom<Fixed<i64, SCALE>> for Dec {
    fn cast_from(raw: i64, _: u8, _: Round) -> Result<Decimal, MoneyError> {
        from_scaled(i128::from(raw), u32::from(SCALE))
    }
}
impl<const SCALE: u8> CastFrom<Fixed<i128, SCALE>> for Dec {
    fn cast_from(raw: i128, _: u8, _: Round) -> Result<Decimal, MoneyError> {
        from_scaled(raw, u32::from(SCALE))
    }
}
impl CastFrom<Ratio<i128>> for Dec {
    fn cast_from(raw: RatioParts, currency_scale: u8, round: Round) -> Result<Decimal, MoneyError> {
        let factor = pow10_u128(u32::from(currency_scale))?;
        let scaled = crate::round::mul_div_fit(
            raw.numerator(),
            false,
            factor,
            raw.denominator(),
            round,
            false,
        )?;
        from_scaled(scaled, u32::from(currency_scale))
    }
}

impl CastFrom<Dec> for Minor<i64> {
    fn cast_from(raw: Decimal, currency_scale: u8, round: Round) -> Result<i64, MoneyError> {
        let wide = rescale_int(
            raw.mantissa(),
            raw.scale(),
            u32::from(currency_scale),
            round,
        )?;
        i64::try_from(wide).map_err(|_| MoneyError::Overflow)
    }
}
impl CastFrom<Dec> for Minor<i128> {
    fn cast_from(raw: Decimal, currency_scale: u8, round: Round) -> Result<i128, MoneyError> {
        rescale_int(
            raw.mantissa(),
            raw.scale(),
            u32::from(currency_scale),
            round,
        )
    }
}
impl<const SCALE: u8> CastFrom<Dec> for Fixed<i64, SCALE> {
    fn cast_from(raw: Decimal, _: u8, round: Round) -> Result<i64, MoneyError> {
        let wide = rescale_int(raw.mantissa(), raw.scale(), u32::from(SCALE), round)?;
        i64::try_from(wide).map_err(|_| MoneyError::Overflow)
    }
}
impl<const SCALE: u8> CastFrom<Dec> for Fixed<i128, SCALE> {
    fn cast_from(raw: Decimal, _: u8, round: Round) -> Result<i128, MoneyError> {
        rescale_int(raw.mantissa(), raw.scale(), u32::from(SCALE), round)
    }
}
impl CastFrom<Dec> for Ratio<i128> {
    fn cast_from(raw: Decimal, _: u8, _: Round) -> Result<RatioParts, MoneyError> {
        let (num, den) = scaled_ratio(raw.mantissa(), raw.scale())?;
        normalize(num, den)
    }
}
impl CastFrom<Dec> for Dec {
    fn cast_from(raw: Decimal, _: u8, _: Round) -> Result<Decimal, MoneyError> {
        Ok(raw)
    }
}
