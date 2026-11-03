//! Storage formats. Users do not implement [`Store`].

use crate::error::MoneyError;
use crate::round::Round;

pub(crate) mod fixed;
pub(crate) mod minor;
pub(crate) mod ratio;

#[cfg(feature = "decimal")]
pub(crate) mod decimal;

pub use fixed::Fixed;
pub use minor::Minor;
pub use ratio::{Ratio, RatioParts};

#[cfg(feature = "decimal")]
pub use decimal::Dec;

mod sealed {
    pub trait Sealed {}
}

/// How an amount is stored. The raw value is the only word inside [`crate::Money`].
pub trait Store: Copy + sealed::Sealed {
    type Raw: Copy;
}

pub(crate) fn rescale_int(
    value: i128,
    from: u32,
    to: u32,
    round: Round,
) -> Result<i128, MoneyError> {
    use crate::round::round_div_u256;
    use crate::wide::{U256, mul_u128, pow10};

    if from == to || value == 0 {
        return Ok(value);
    }
    let neg = value < 0;
    let mag = value.unsigned_abs();
    if to > from {
        let exp = to - from;
        // `10^39` already exceeds `i128::MAX`, so a nonzero product cannot fit.
        if exp > 38 {
            return Err(MoneyError::Overflow);
        }
        let factor = pow10(exp)?;
        let prod = mul_u128(mag, factor.lo);
        crate::wide::fit_i128(neg, prod)
    } else {
        let exp = from - to;
        if exp > 77 {
            // `|value| < 10^exp / 2`, so the quotient is 0 and the remainder is
            // nonzero and below half. `1/4` has that same rounding decision.
            return round_div_u256(U256::from_u128(1), U256::from_u128(4), neg, round);
        }
        let factor = pow10(exp)?;
        round_div_u256(U256::from_u128(mag), factor, neg, round)
    }
}

pub(crate) fn fit_width(value: i128, into_i64: bool) -> Result<i128, MoneyError> {
    if into_i64 {
        i64::try_from(value)
            .map(i128::from)
            .map_err(|_| MoneyError::Overflow)
    } else {
        Ok(value)
    }
}
