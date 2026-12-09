//! Rounding modes for an exact rational moving onto an integer.
//!
//! Names follow `java.math.RoundingMode`, plus moneyphp's two tie directions.
//! This module holds the [`Round`] policy and the small helpers that decide
//! whether a truncated quotient must be incremented. Scalar and store arithmetic
//! live on [`Money`](crate::Money) and the store traits.

use crate::error::MoneyError;

/// Rounding mode for turning an exact rational into an integer.
///
/// Passed into the operation that needs it. Amounts carry no rounding mode.
/// The ten variants are the closed set. Names follow `java.math.RoundingMode`,
/// plus moneyphp's two tie directions (`HalfCeiling`, `HalfFloor`). `HalfOdd`
/// is omitted.
///
/// Ties are the `.5` rows. The move is from the exact value onto an integer.
///
/// | Value | HalfEven | HalfUp | HalfDown | HalfCeiling | HalfFloor | Up | Down | Ceiling | Floor |
/// |---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
/// | 1.5 | 2 | 2 | 1 | 2 | 1 | 2 | 1 | 2 | 1 |
/// | 2.5 | 2 | 3 | 2 | 3 | 2 | 3 | 2 | 3 | 2 |
/// | -1.5 | -2 | -2 | -1 | -1 | -2 | -2 | -1 | -1 | -2 |
/// | -2.5 | -2 | -3 | -2 | -2 | -3 | -3 | -2 | -2 | -3 |
/// | 1.1 | 1 | 1 | 1 | 1 | 1 | 2 | 1 | 2 | 1 |
/// | -1.1 | -1 | -1 | -1 | -1 | -1 | -2 | -1 | -1 | -2 |
///
/// # Examples
///
/// ```
/// use karats::{define_currency, Money, MoneyError, Round};
///
/// define_currency!(Yen, "YEN", 0);
/// define_currency!(Usd, "USD", 2);
///
/// # fn main() -> Result<(), MoneyError> {
/// assert_eq!(Money::<Yen>::parse_amount("1.5", Round::HalfEven)?.raw(), 2);
/// assert_eq!(Money::<Yen>::parse_amount("2.5", Round::HalfEven)?.raw(), 2);
/// assert_eq!(Money::<Yen>::parse_amount("2.5", Round::HalfUp)?.raw(), 3);
/// assert_eq!(Money::<Yen>::parse_amount("-1.5", Round::Down)?.raw(), -1);
/// assert_eq!(Money::<Yen>::parse_amount("-1.1", Round::Floor)?.raw(), -2);
/// assert_eq!(Money::<Yen>::parse_amount("-1.1", Round::Ceiling)?.raw(), -1);
/// assert_eq!(Money::<Yen>::parse_amount("1.1", Round::Up)?.raw(), 2);
///
/// // Scale 2. "1.005" is 100.5 minor units: half-even stays on even 100.
/// assert_eq!(Money::<Usd>::parse_amount("1.005", Round::HalfEven)?.raw(), 100);
/// assert_eq!(Money::<Usd>::parse_amount("1.005", Round::HalfUp)?.raw(), 101);
/// assert_eq!(Money::<Usd>::parse_amount("-1.005", Round::HalfUp)?.raw(), -101);
/// // A trailing zero stays exact. A missing fraction is zeros.
/// assert_eq!(Money::<Usd>::parse_amount("1.990", Round::Unnecessary)?.raw(), 199);
/// assert_eq!(Money::<Usd>::parse_amount("1", Round::HalfEven)?.raw(), 100);
/// assert_eq!(
///     Money::<Usd>::parse_amount("1.005", Round::Unnecessary),
///     Err(MoneyError::Inexact)
/// );
/// # Ok(())
/// # }
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "PascalCase"))]
pub enum Round {
    /// Nearest value. Ties go to the even integer (IEEE 754 roundTiesToEven).
    HalfEven,
    /// Nearest value. Ties move away from zero (Java `HALF_UP`).
    HalfUp,
    /// Nearest value. Ties move toward zero (Java `HALF_DOWN`).
    HalfDown,
    /// Nearest value. Ties move toward +∞.
    HalfCeiling,
    /// Nearest value. Ties move toward −∞.
    HalfFloor,
    /// Away from zero when any discarded digit is nonzero (Java `UP`).
    Up,
    /// Toward zero (Java `DOWN`).
    Down,
    /// Toward +∞ (Java `CEILING`).
    Ceiling,
    /// Toward −∞ (Java `FLOOR`).
    Floor,
    /// [`Ok`](Result::Ok) only when the discarded part is zero. Otherwise
    /// [`MoneyError::Inexact`](crate::MoneyError::Inexact).
    Unnecessary,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Half {
    Less,
    Equal,
    Greater,
}

/// `2 * rem ? den`, without computing `2 * rem`.
pub(crate) fn half_u128(rem: u128, den: u128) -> Half {
    match rem.cmp(&(den / 2)) {
        core::cmp::Ordering::Less => Half::Less,
        core::cmp::Ordering::Greater => Half::Greater,
        core::cmp::Ordering::Equal => {
            if den % 2 == 0 {
                Half::Equal
            } else {
                Half::Less
            }
        }
    }
}

/// Whether the truncated-toward-zero quotient should move one unit away from
/// zero to satisfy `round`. `rem` must be nonzero. [`Round::Unnecessary`] is
/// [`MoneyError::Inexact`].
pub(crate) fn should_bump(
    quot_odd: bool,
    neg: bool,
    round: Round,
    half: Half,
) -> Result<bool, MoneyError> {
    let bump = match round {
        Round::Unnecessary => return Err(MoneyError::Inexact),
        Round::Down => false,
        Round::Up => true,
        Round::Ceiling => !neg,
        Round::Floor => neg,
        Round::HalfUp => matches!(half, Half::Equal | Half::Greater),
        Round::HalfDown => matches!(half, Half::Greater),
        Round::HalfEven => match half {
            Half::Less => false,
            Half::Greater => true,
            Half::Equal => quot_odd,
        },
        Round::HalfCeiling => {
            if neg {
                matches!(half, Half::Greater)
            } else {
                matches!(half, Half::Equal | Half::Greater)
            }
        }
        Round::HalfFloor => {
            if neg {
                matches!(half, Half::Equal | Half::Greater)
            } else {
                matches!(half, Half::Greater)
            }
        }
    };
    Ok(bump)
}
