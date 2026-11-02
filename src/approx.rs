//! Explicit `f64` scalars. Not exported from the crate root.
//!
//! The wrapper exists so a binary float cannot be passed to [`crate::Money::checked_mul`]
//! by accident. The rounding decision still uses integer remainders after the
//! float product is split into a truncated magnitude and a fraction.

use crate::error::MoneyError;
use crate::round::{Round, round_div_u256};
use crate::scalar::sealed::Sealed;
use crate::scalar::{Factor, ScalarFor};
use crate::store::ratio::RatioParts;
use crate::store::{Fixed, Minor, Ratio};
use crate::wide::U256;

/// A finite `f64` rate. NaN and infinity are [`MoneyError::NonFinite`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ApproxF64(f64);

impl ApproxF64 {
    pub fn new(value: f64) -> Result<Self, MoneyError> {
        if value.is_finite() {
            Ok(Self(value))
        } else {
            Err(MoneyError::NonFinite)
        }
    }

    pub fn get(self) -> f64 {
        self.0
    }
}

impl Sealed for ApproxF64 {
    fn factor(self) -> Result<Factor, MoneyError> {
        Ok(Factor::Approx(self.0))
    }
}

pub(crate) fn round_f64(value: f64, round: Round) -> Result<i128, MoneyError> {
    if !value.is_finite() {
        return Err(MoneyError::Overflow);
    }
    let neg = value.is_sign_negative();
    let abs = value.abs();
    if abs >= 1.7014118346046923e38 {
        // Larger than `i128::MAX` once converted.
        return Err(MoneyError::Overflow);
    }
    let trunc = abs.trunc();
    let q = trunc as u128;
    let frac = abs - trunc;
    let (numer, den): (u128, u128) = if frac == 0.0 {
        (q, 1)
    } else if frac == 0.5 {
        (q.saturating_mul(2).saturating_add(1), 2)
    } else if frac < 0.5 {
        (q.saturating_mul(10).saturating_add(1), 10)
    } else {
        (q.saturating_mul(10).saturating_add(6), 10)
    };
    round_div_u256(U256::from_u128(numer), U256::from_u128(den), neg, round)
}

pub(crate) fn apply_f64(
    raw: i128,
    factor: f64,
    round: Round,
    div: bool,
) -> Result<i128, MoneyError> {
    if div && factor == 0.0 {
        return Err(MoneyError::DivisionByZero);
    }
    let scale = if div { 1.0 / factor } else { factor };
    let product = (raw as f64) * scale;
    round_f64(product, round)
}

pub(crate) fn apply_f64_ratio(
    raw: RatioParts,
    factor: f64,
    round: Round,
    div: bool,
) -> Result<RatioParts, MoneyError> {
    if div && factor == 0.0 {
        return Err(MoneyError::DivisionByZero);
    }
    let value = if div {
        raw.numerator() as f64 / raw.denominator() as f64 / factor
    } else {
        raw.numerator() as f64 / raw.denominator() as f64 * factor
    };
    let whole = round_f64(value, round)?;
    Ok(RatioParts::new_reduced(whole, 1))
}

macro_rules! approx_for {
    ($($store:ty),+) => {$(
        impl ScalarFor<$store> for ApproxF64 {}
    )+};
}

approx_for!(Minor<i64>, Minor<i128>, Ratio<i128>);
impl<const SCALE: u8> ScalarFor<Fixed<i64, SCALE>> for ApproxF64 {}
impl<const SCALE: u8> ScalarFor<Fixed<i128, SCALE>> for ApproxF64 {}

#[cfg(feature = "decimal")]
impl ScalarFor<crate::store::Dec> for ApproxF64 {}
