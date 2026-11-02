//! Explicit `f64` scalars. Not exported from the crate root.
//!
//! The wrapper exists so a binary float cannot be passed to [`crate::Money::checked_mul`]
//! by accident. The rounding decision still uses integer remainders after the
//! float product is split into a truncated magnitude and a fraction.

use crate::error::MoneyError;
use crate::round::{Round, round_div_u128};
use crate::scalar::sealed::Sealed;
use crate::scalar::{Apply, ScalarFor};
use crate::store::ratio::RatioParts;
use crate::store::{Fixed, Minor, Ratio};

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

impl Sealed for ApproxF64 {}

fn round_f64(value: f64, round: Round) -> Result<i128, MoneyError> {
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
    round_div_u128(neg, numer, den, round)
}

fn scale_f64(raw: f64, factor: f64, round: Round) -> Result<i128, MoneyError> {
    round_f64(raw * factor, round)
}

fn apply_f64<T>(raw: f64, factor: f64, round: Round) -> Result<T, MoneyError>
where
    T: TryFrom<i128>,
{
    let wide = scale_f64(raw, factor, round)?;
    T::try_from(wide).map_err(|_| MoneyError::Overflow)
}

impl ScalarFor<Minor<i64>> for ApproxF64 {}
impl Apply<Minor<i64>> for ApproxF64 {
    fn mul_raw(self, raw: i64, round: Round) -> Result<i64, MoneyError> {
        apply_f64(raw as f64, self.0, round)
    }
    fn div_raw(self, raw: i64, round: Round) -> Result<i64, MoneyError> {
        if self.0 == 0.0 {
            return Err(MoneyError::DivisionByZero);
        }
        apply_f64(raw as f64, 1.0 / self.0, round)
    }
}
impl ScalarFor<Minor<i128>> for ApproxF64 {}
impl Apply<Minor<i128>> for ApproxF64 {
    fn mul_raw(self, raw: i128, round: Round) -> Result<i128, MoneyError> {
        apply_f64(raw as f64, self.0, round)
    }
    fn div_raw(self, raw: i128, round: Round) -> Result<i128, MoneyError> {
        if self.0 == 0.0 {
            return Err(MoneyError::DivisionByZero);
        }
        apply_f64(raw as f64, 1.0 / self.0, round)
    }
}
impl<const SCALE: u8> ScalarFor<Fixed<i64, SCALE>> for ApproxF64 {}
impl<const SCALE: u8> Apply<Fixed<i64, SCALE>> for ApproxF64 {
    fn mul_raw(self, raw: i64, round: Round) -> Result<i64, MoneyError> {
        apply_f64(raw as f64, self.0, round)
    }
    fn div_raw(self, raw: i64, round: Round) -> Result<i64, MoneyError> {
        if self.0 == 0.0 {
            return Err(MoneyError::DivisionByZero);
        }
        apply_f64(raw as f64, 1.0 / self.0, round)
    }
}
impl<const SCALE: u8> ScalarFor<Fixed<i128, SCALE>> for ApproxF64 {}
impl<const SCALE: u8> Apply<Fixed<i128, SCALE>> for ApproxF64 {
    fn mul_raw(self, raw: i128, round: Round) -> Result<i128, MoneyError> {
        apply_f64(raw as f64, self.0, round)
    }
    fn div_raw(self, raw: i128, round: Round) -> Result<i128, MoneyError> {
        if self.0 == 0.0 {
            return Err(MoneyError::DivisionByZero);
        }
        apply_f64(raw as f64, 1.0 / self.0, round)
    }
}

impl ScalarFor<Ratio<i128>> for ApproxF64 {}
impl Apply<Ratio<i128>> for ApproxF64 {
    fn mul_raw(self, raw: RatioParts, round: Round) -> Result<RatioParts, MoneyError> {
        let value = raw.numerator() as f64 / raw.denominator() as f64 * self.0;
        let whole = round_f64(value, round)?;
        Ok(RatioParts::new_reduced(whole, 1))
    }
    fn div_raw(self, raw: RatioParts, round: Round) -> Result<RatioParts, MoneyError> {
        if self.0 == 0.0 {
            return Err(MoneyError::DivisionByZero);
        }
        let value = raw.numerator() as f64 / raw.denominator() as f64 / self.0;
        let whole = round_f64(value, round)?;
        Ok(RatioParts::new_reduced(whole, 1))
    }
}

#[cfg(feature = "decimal")]
mod decimal_approx {
    use super::*;
    use crate::store::Dec;
    use rust_decimal::Decimal;

    impl ScalarFor<Dec> for ApproxF64 {}
    impl Apply<Dec> for ApproxF64 {
        fn mul_raw(self, raw: Decimal, round: Round) -> Result<Decimal, MoneyError> {
            let value = raw.mantissa() as f64 / 10f64.powi(raw.scale() as i32) * self.0;
            let scale = raw.scale();
            let scaled = value * 10f64.powi(scale as i32);
            let mantissa = round_f64(scaled, round)?;
            Decimal::try_from_i128_with_scale(mantissa, scale).map_err(|_| MoneyError::Overflow)
        }
        fn div_raw(self, raw: Decimal, round: Round) -> Result<Decimal, MoneyError> {
            if self.0 == 0.0 {
                return Err(MoneyError::DivisionByZero);
            }
            Apply::<Dec>::mul_raw(ApproxF64(1.0 / self.0), raw, round)
        }
    }
}
