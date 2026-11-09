//! Scalars that can multiply or divide a store.
//!
//! Approved scalar types are [`i64`], (behind `rational`) [`num_rational::Ratio`],
//! and (behind `decimal`) [`rust_decimal::Decimal`]. [`ScalarFor`] is the public
//! bound that keeps a single `checked_mul` / `checked_div` name per store while
//! dispatching statically to the concrete scalar. Each store/scalar pair has
//! its own arithmetic: native integer ops for `i64`, numerator/denominator
//! math for [`num_rational::Ratio`] / [`Dense`](crate::Dense), and mantissa/scale
//! math for `Decimal`. There is no intermediate factor enum and no universal
//! mul-div engine.

use crate::cast::div_i64_native;
use crate::error::MoneyError;
use crate::round::{self, Round};
#[cfg(feature = "rational")]
use crate::store::dense::{self, Dense};
use crate::store::{Fixed, Minor, Store};
#[cfg(any(feature = "rational", feature = "decimal"))]
use crate::wide::{self, div_mod_u192, gcd_u128, mul_u64_u128, mul_u128};
#[cfg(feature = "rational")]
use num_rational::Ratio;

pub(crate) mod sealed {
    pub trait Sealed {}
}

/// Supported scalar for store `R`.
///
/// Callers do not implement this trait. Prefer UFCS at the call site:
/// `<S as ScalarFor<R>>::mul(raw, scalar, round)`.
pub trait ScalarFor<R: Store>: Copy + sealed::Sealed {
    /// Multiply amount `a` by scalar `b`.
    fn mul(a: R::Raw, b: Self, round: Round) -> Result<R::Raw, MoneyError>;
    /// Divide amount `a` by scalar `b`.
    fn div(a: R::Raw, b: Self, round: Round) -> Result<R::Raw, MoneyError>;
}

impl sealed::Sealed for i64 {}

#[cfg(feature = "rational")]
impl sealed::Sealed for Ratio<i128> {}

#[cfg(feature = "decimal")]
impl sealed::Sealed for rust_decimal::Decimal {}

// ---------------------------------------------------------------------------
// Integer amounts × i64: native checked_mul / checked_div + rem
// ---------------------------------------------------------------------------

fn mul_i64_i64(a: i64, b: i64, _round: Round) -> Result<i64, MoneyError> {
    a.checked_mul(b).ok_or(MoneyError::Overflow)
}

fn div_i64_i64(a: i64, b: i64, round: Round) -> Result<i64, MoneyError> {
    div_i64_native(a, b, round)
}

fn mul_i128_i64(a: i128, b: i64, _round: Round) -> Result<i128, MoneyError> {
    a.checked_mul(i128::from(b)).ok_or(MoneyError::Overflow)
}

fn div_i128_i64(a: i128, b: i64, round: Round) -> Result<i128, MoneyError> {
    if b == 0 {
        return Err(MoneyError::DivisionByZero);
    }
    let divisor = i128::from(b);
    let quot = a.checked_div(divisor).ok_or(MoneyError::Overflow)?;
    let rem = a % divisor;
    if rem == 0 {
        return Ok(quot);
    }
    let neg = (a < 0) ^ (b < 0);
    let bump = round::should_bump(
        (quot & 1) != 0,
        neg,
        round,
        round::half_u128(rem.unsigned_abs(), divisor.unsigned_abs()),
    )?;
    if !bump {
        return Ok(quot);
    }
    if neg {
        quot.checked_sub(1).ok_or(MoneyError::Overflow)
    } else {
        quot.checked_add(1).ok_or(MoneyError::Overflow)
    }
}

// ---------------------------------------------------------------------------
// Integer amounts × Ratio<i128>: cancel against amount, then num/den arithmetic
// ---------------------------------------------------------------------------

#[cfg(feature = "rational")]
fn mul_i64_ratio(a: i64, b: Ratio<i128>, round: Round) -> Result<i64, MoneyError> {
    scale_i64_by_ratio(
        a,
        dense::numer(b) < 0,
        dense::numer(b).unsigned_abs(),
        dense::denom(b),
        round,
    )
}

#[cfg(feature = "rational")]
fn div_i64_ratio(a: i64, b: Ratio<i128>, round: Round) -> Result<i64, MoneyError> {
    let mag = dense::numer(b).unsigned_abs();
    if mag == 0 {
        return Err(MoneyError::DivisionByZero);
    }
    scale_i64_by_ratio(a, dense::numer(b) < 0, dense::denom(b), mag, round)
}

#[cfg(feature = "rational")]
fn mul_i128_ratio(a: i128, b: Ratio<i128>, round: Round) -> Result<i128, MoneyError> {
    scale_i128_by_ratio(
        a,
        dense::numer(b) < 0,
        dense::numer(b).unsigned_abs(),
        dense::denom(b),
        round,
    )
}

#[cfg(feature = "rational")]
fn div_i128_ratio(a: i128, b: Ratio<i128>, round: Round) -> Result<i128, MoneyError> {
    let mag = dense::numer(b).unsigned_abs();
    if mag == 0 {
        return Err(MoneyError::DivisionByZero);
    }
    scale_i128_by_ratio(a, dense::numer(b) < 0, dense::denom(b), mag, round)
}

/// `round(a * num_mag / den)` with Ratio<i128>-style cancellation against `|a|`.
#[cfg(any(feature = "rational", feature = "decimal"))]
fn scale_i64_by_ratio(
    a: i64,
    num_neg: bool,
    mut num_mag: u128,
    mut den: u128,
    round: Round,
) -> Result<i64, MoneyError> {
    if den == 0 {
        return Err(MoneyError::DivisionByZero);
    }
    if a == 0 || num_mag == 0 {
        return Ok(0);
    }
    let mut av = u128::from(a.unsigned_abs());
    let g = gcd_u128(av, den);
    av /= g;
    den /= g;
    let g = gcd_u128(num_mag, den);
    num_mag /= g;
    den /= g;
    let neg = (a < 0) ^ num_neg;
    scale_i64_mags(neg, av, num_mag, den, round)
}

#[cfg(any(feature = "rational", feature = "decimal"))]
fn scale_i64_mags(
    neg: bool,
    av: u128,
    num_mag: u128,
    den: u128,
    round: Round,
) -> Result<i64, MoneyError> {
    if den == 1 {
        // Exact `|av| * num_mag` with sign `neg`.
        if let Some(prod) = av.checked_mul(num_mag) {
            return round::finish_i64(neg, prod, 0, 1, round);
        }
        // Product exceeds u128: for den==1 the rounded result is the product,
        // which cannot fit in i64 when it does not fit in u128.
        return Err(MoneyError::Overflow);
    }
    if num_mag == 1 {
        return round::finish_i64(neg, av / den, av % den, den, round);
    }
    if num_mag <= u128::MAX / av {
        let prod = av * num_mag;
        return round::finish_i64(neg, prod / den, prod % den, den, round);
    }
    // `|i64| * u128` is at most 192 bits.
    let (hi, lo) = mul_u64_u128(av as u64, num_mag);
    let (quot, rem) = div_mod_u192(hi, lo, den);
    match quot {
        None => {
            if rem != 0 {
                round::should_bump(false, neg, round, round::half_u128(rem, den))?;
            }
            Err(MoneyError::Overflow)
        }
        Some(q) => round::finish_i64(neg, q, rem, den, round),
    }
}

#[cfg(any(feature = "rational", feature = "decimal"))]
fn scale_i128_by_ratio(
    a: i128,
    num_neg: bool,
    mut num_mag: u128,
    mut den: u128,
    round: Round,
) -> Result<i128, MoneyError> {
    if den == 0 {
        return Err(MoneyError::DivisionByZero);
    }
    if a == 0 || num_mag == 0 {
        return Ok(0);
    }
    let mut av = a.unsigned_abs();
    let g = gcd_u128(av, den);
    av /= g;
    den /= g;
    let g = gcd_u128(num_mag, den);
    num_mag /= g;
    den /= g;
    let neg = (a < 0) ^ num_neg;

    if den == 1 {
        if let Some(prod) = av.checked_mul(num_mag) {
            return round::finish_i128(neg, prod, 0, 1, round);
        }
        // Exact product wider than u128: fit the 256-bit magnitude (no remainder).
        return wide::fit_i128(neg, mul_u128(av, num_mag));
    }
    if num_mag == 1 {
        return round::finish_i128(neg, av / den, av % den, den, round);
    }
    if num_mag <= u128::MAX / av {
        let prod = av * num_mag;
        return round::finish_i128(neg, prod / den, prod % den, den, round);
    }
    let (quot, rem) = mul_u128(av, num_mag).div_rem_u128(den)?;
    round::finish_u256(neg, quot, rem, den, round)
}

// ---------------------------------------------------------------------------
// Ratio amounts: exact num/den algebra (rounding unused)
// ---------------------------------------------------------------------------

#[cfg(feature = "rational")]
fn mul_ratio_i64(a: Ratio<i128>, b: i64, _round: Round) -> Result<Ratio<i128>, MoneyError> {
    dense::mul_parts_factor(a, b < 0, i128::from(b).unsigned_abs(), 1)
}

#[cfg(feature = "rational")]
fn div_ratio_i64(a: Ratio<i128>, b: i64, _round: Round) -> Result<Ratio<i128>, MoneyError> {
    if b == 0 {
        return Err(MoneyError::DivisionByZero);
    }
    dense::mul_parts_factor(a, b < 0, 1, i128::from(b).unsigned_abs())
}

#[cfg(feature = "rational")]
fn mul_ratio_ratio(
    a: Ratio<i128>,
    b: Ratio<i128>,
    _round: Round,
) -> Result<Ratio<i128>, MoneyError> {
    dense::mul_parts_factor(
        a,
        dense::numer(b) < 0,
        dense::numer(b).unsigned_abs(),
        dense::denom(b),
    )
}

#[cfg(feature = "rational")]
fn div_ratio_ratio(
    a: Ratio<i128>,
    b: Ratio<i128>,
    _round: Round,
) -> Result<Ratio<i128>, MoneyError> {
    let mag = dense::numer(b).unsigned_abs();
    if mag == 0 {
        return Err(MoneyError::DivisionByZero);
    }
    dense::mul_parts_factor(a, dense::numer(b) < 0, dense::denom(b), mag)
}

// ---------------------------------------------------------------------------
// ScalarFor impls — Minor / Fixed share raw integer width; bodies are local
// ---------------------------------------------------------------------------

impl ScalarFor<Minor<i64>> for i64 {
    fn mul(a: i64, b: Self, round: Round) -> Result<i64, MoneyError> {
        mul_i64_i64(a, b, round)
    }
    fn div(a: i64, b: Self, round: Round) -> Result<i64, MoneyError> {
        div_i64_i64(a, b, round)
    }
}
impl ScalarFor<Minor<i128>> for i64 {
    fn mul(a: i128, b: Self, round: Round) -> Result<i128, MoneyError> {
        mul_i128_i64(a, b, round)
    }
    fn div(a: i128, b: Self, round: Round) -> Result<i128, MoneyError> {
        div_i128_i64(a, b, round)
    }
}
impl<const SCALE: u8> ScalarFor<Fixed<i64, SCALE>> for i64 {
    fn mul(a: i64, b: Self, round: Round) -> Result<i64, MoneyError> {
        mul_i64_i64(a, b, round)
    }
    fn div(a: i64, b: Self, round: Round) -> Result<i64, MoneyError> {
        div_i64_i64(a, b, round)
    }
}
impl<const SCALE: u8> ScalarFor<Fixed<i128, SCALE>> for i64 {
    fn mul(a: i128, b: Self, round: Round) -> Result<i128, MoneyError> {
        mul_i128_i64(a, b, round)
    }
    fn div(a: i128, b: Self, round: Round) -> Result<i128, MoneyError> {
        div_i128_i64(a, b, round)
    }
}
#[cfg(feature = "rational")]
impl ScalarFor<Dense<i128>> for i64 {
    fn mul(a: Ratio<i128>, b: Self, round: Round) -> Result<Ratio<i128>, MoneyError> {
        mul_ratio_i64(a, b, round)
    }
    fn div(a: Ratio<i128>, b: Self, round: Round) -> Result<Ratio<i128>, MoneyError> {
        div_ratio_i64(a, b, round)
    }
}

#[cfg(feature = "rational")]
impl ScalarFor<Minor<i64>> for Ratio<i128> {
    fn mul(a: i64, b: Self, round: Round) -> Result<i64, MoneyError> {
        mul_i64_ratio(a, b, round)
    }
    fn div(a: i64, b: Self, round: Round) -> Result<i64, MoneyError> {
        div_i64_ratio(a, b, round)
    }
}
#[cfg(feature = "rational")]
impl ScalarFor<Minor<i128>> for Ratio<i128> {
    fn mul(a: i128, b: Self, round: Round) -> Result<i128, MoneyError> {
        mul_i128_ratio(a, b, round)
    }
    fn div(a: i128, b: Self, round: Round) -> Result<i128, MoneyError> {
        div_i128_ratio(a, b, round)
    }
}
#[cfg(feature = "rational")]
impl<const SCALE: u8> ScalarFor<Fixed<i64, SCALE>> for Ratio<i128> {
    fn mul(a: i64, b: Self, round: Round) -> Result<i64, MoneyError> {
        mul_i64_ratio(a, b, round)
    }
    fn div(a: i64, b: Self, round: Round) -> Result<i64, MoneyError> {
        div_i64_ratio(a, b, round)
    }
}
#[cfg(feature = "rational")]
impl<const SCALE: u8> ScalarFor<Fixed<i128, SCALE>> for Ratio<i128> {
    fn mul(a: i128, b: Self, round: Round) -> Result<i128, MoneyError> {
        mul_i128_ratio(a, b, round)
    }
    fn div(a: i128, b: Self, round: Round) -> Result<i128, MoneyError> {
        div_i128_ratio(a, b, round)
    }
}
#[cfg(feature = "rational")]
impl ScalarFor<Dense<i128>> for Ratio<i128> {
    fn mul(a: Ratio<i128>, b: Self, round: Round) -> Result<Ratio<i128>, MoneyError> {
        mul_ratio_ratio(a, b, round)
    }
    fn div(a: Ratio<i128>, b: Self, round: Round) -> Result<Ratio<i128>, MoneyError> {
        div_ratio_ratio(a, b, round)
    }
}

#[cfg(feature = "decimal")]
mod decimal_scalar {
    use rust_decimal::Decimal;

    use super::*;
    use crate::pow10::pow10_u128;
    use crate::store::Dec;

    // Decimal scalar: mantissa / 10^scale — not a Ratio<i128> value.
    fn mul_i64_decimal(a: i64, b: Decimal, round: Round) -> Result<i64, MoneyError> {
        if b.is_zero() {
            return Ok(0);
        }
        scale_i64_by_ratio(
            a,
            b.is_sign_negative(),
            b.mantissa().unsigned_abs(),
            pow10_u128(b.scale())?,
            round,
        )
    }

    fn div_i64_decimal(a: i64, b: Decimal, round: Round) -> Result<i64, MoneyError> {
        if b.is_zero() {
            return Err(MoneyError::DivisionByZero);
        }
        scale_i64_by_ratio(
            a,
            b.is_sign_negative(),
            pow10_u128(b.scale())?,
            b.mantissa().unsigned_abs(),
            round,
        )
    }

    fn mul_i128_decimal(a: i128, b: Decimal, round: Round) -> Result<i128, MoneyError> {
        if b.is_zero() {
            return Ok(0);
        }
        scale_i128_by_ratio(
            a,
            b.is_sign_negative(),
            b.mantissa().unsigned_abs(),
            pow10_u128(b.scale())?,
            round,
        )
    }

    fn div_i128_decimal(a: i128, b: Decimal, round: Round) -> Result<i128, MoneyError> {
        if b.is_zero() {
            return Err(MoneyError::DivisionByZero);
        }
        scale_i128_by_ratio(
            a,
            b.is_sign_negative(),
            pow10_u128(b.scale())?,
            b.mantissa().unsigned_abs(),
            round,
        )
    }

    #[cfg(feature = "rational")]
    fn mul_ratio_decimal(
        a: Ratio<i128>,
        b: Decimal,
        _round: Round,
    ) -> Result<Ratio<i128>, MoneyError> {
        if b.is_zero() {
            return Ok(dense::zero_ratio());
        }
        dense::mul_parts_factor(
            a,
            b.is_sign_negative(),
            b.mantissa().unsigned_abs(),
            pow10_u128(b.scale())?,
        )
    }

    #[cfg(feature = "rational")]
    fn div_ratio_decimal(
        a: Ratio<i128>,
        b: Decimal,
        _round: Round,
    ) -> Result<Ratio<i128>, MoneyError> {
        if b.is_zero() {
            return Err(MoneyError::DivisionByZero);
        }
        dense::mul_parts_factor(
            a,
            b.is_sign_negative(),
            pow10_u128(b.scale())?,
            b.mantissa().unsigned_abs(),
        )
    }

    fn mul_dec_i64(a: Decimal, b: i64, round: Round) -> Result<Decimal, MoneyError> {
        let numer = mul_i128_i64(a.mantissa(), b, round)?;
        Decimal::try_from_i128_with_scale(numer, a.scale()).map_err(|_| MoneyError::Overflow)
    }

    fn div_dec_i64(a: Decimal, b: i64, round: Round) -> Result<Decimal, MoneyError> {
        let numer = div_i128_i64(a.mantissa(), b, round)?;
        Decimal::try_from_i128_with_scale(numer, a.scale()).map_err(|_| MoneyError::Overflow)
    }

    #[cfg(feature = "rational")]
    fn mul_dec_ratio(a: Decimal, b: Ratio<i128>, round: Round) -> Result<Decimal, MoneyError> {
        let numer = mul_i128_ratio(a.mantissa(), b, round)?;
        Decimal::try_from_i128_with_scale(numer, a.scale()).map_err(|_| MoneyError::Overflow)
    }

    #[cfg(feature = "rational")]
    fn div_dec_ratio(a: Decimal, b: Ratio<i128>, round: Round) -> Result<Decimal, MoneyError> {
        let numer = div_i128_ratio(a.mantissa(), b, round)?;
        Decimal::try_from_i128_with_scale(numer, a.scale()).map_err(|_| MoneyError::Overflow)
    }

    fn mul_dec_decimal(a: Decimal, b: Decimal, round: Round) -> Result<Decimal, MoneyError> {
        if b.is_zero() {
            return Decimal::try_from_i128_with_scale(0, a.scale())
                .map_err(|_| MoneyError::Overflow);
        }
        let numer = scale_i128_by_ratio(
            a.mantissa(),
            b.is_sign_negative(),
            b.mantissa().unsigned_abs(),
            pow10_u128(b.scale())?,
            round,
        )?;
        Decimal::try_from_i128_with_scale(numer, a.scale()).map_err(|_| MoneyError::Overflow)
    }

    fn div_dec_decimal(a: Decimal, b: Decimal, round: Round) -> Result<Decimal, MoneyError> {
        if b.is_zero() {
            return Err(MoneyError::DivisionByZero);
        }
        let numer = scale_i128_by_ratio(
            a.mantissa(),
            b.is_sign_negative(),
            pow10_u128(b.scale())?,
            b.mantissa().unsigned_abs(),
            round,
        )?;
        Decimal::try_from_i128_with_scale(numer, a.scale()).map_err(|_| MoneyError::Overflow)
    }

    impl ScalarFor<Minor<i64>> for Decimal {
        fn mul(a: i64, b: Self, round: Round) -> Result<i64, MoneyError> {
            mul_i64_decimal(a, b, round)
        }
        fn div(a: i64, b: Self, round: Round) -> Result<i64, MoneyError> {
            div_i64_decimal(a, b, round)
        }
    }
    impl ScalarFor<Minor<i128>> for Decimal {
        fn mul(a: i128, b: Self, round: Round) -> Result<i128, MoneyError> {
            mul_i128_decimal(a, b, round)
        }
        fn div(a: i128, b: Self, round: Round) -> Result<i128, MoneyError> {
            div_i128_decimal(a, b, round)
        }
    }
    impl<const SCALE: u8> ScalarFor<Fixed<i64, SCALE>> for Decimal {
        fn mul(a: i64, b: Self, round: Round) -> Result<i64, MoneyError> {
            mul_i64_decimal(a, b, round)
        }
        fn div(a: i64, b: Self, round: Round) -> Result<i64, MoneyError> {
            div_i64_decimal(a, b, round)
        }
    }
    impl<const SCALE: u8> ScalarFor<Fixed<i128, SCALE>> for Decimal {
        fn mul(a: i128, b: Self, round: Round) -> Result<i128, MoneyError> {
            mul_i128_decimal(a, b, round)
        }
        fn div(a: i128, b: Self, round: Round) -> Result<i128, MoneyError> {
            div_i128_decimal(a, b, round)
        }
    }
    #[cfg(feature = "rational")]
    impl ScalarFor<Dense<i128>> for Decimal {
        fn mul(a: Ratio<i128>, b: Self, round: Round) -> Result<Ratio<i128>, MoneyError> {
            mul_ratio_decimal(a, b, round)
        }
        fn div(a: Ratio<i128>, b: Self, round: Round) -> Result<Ratio<i128>, MoneyError> {
            div_ratio_decimal(a, b, round)
        }
    }
    impl ScalarFor<Dec> for i64 {
        fn mul(a: Decimal, b: Self, round: Round) -> Result<Decimal, MoneyError> {
            mul_dec_i64(a, b, round)
        }
        fn div(a: Decimal, b: Self, round: Round) -> Result<Decimal, MoneyError> {
            div_dec_i64(a, b, round)
        }
    }
    #[cfg(feature = "rational")]
    impl ScalarFor<Dec> for Ratio<i128> {
        fn mul(a: Decimal, b: Self, round: Round) -> Result<Decimal, MoneyError> {
            mul_dec_ratio(a, b, round)
        }
        fn div(a: Decimal, b: Self, round: Round) -> Result<Decimal, MoneyError> {
            div_dec_ratio(a, b, round)
        }
    }
    impl ScalarFor<Dec> for Decimal {
        fn mul(a: Decimal, b: Self, round: Round) -> Result<Decimal, MoneyError> {
            mul_dec_decimal(a, b, round)
        }
        fn div(a: Decimal, b: Self, round: Round) -> Result<Decimal, MoneyError> {
            div_dec_decimal(a, b, round)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::currency::CurrencyKind;
    use crate::money::Money;

    #[derive(Copy, Clone)]
    struct Marker;
    impl CurrencyKind for Marker {}

    fn minor(raw: i64) -> Money<Marker, Minor<i64>> {
        Money::from_raw(raw)
    }

    #[test]
    fn integer_mul_uses_checked_native_mul() {
        assert_eq!(
            minor(100)
                .checked_mul(3i64, Round::Unnecessary)
                .unwrap()
                .minor(),
            300
        );
        assert_eq!(
            minor(i64::MAX).checked_mul(2i64, Round::Down),
            Err(MoneyError::Overflow)
        );
        assert_eq!(
            minor(1)
                .checked_mul(i64::MIN, Round::Unnecessary)
                .unwrap()
                .minor(),
            i64::MIN
        );
        assert_eq!(
            minor(-1).checked_mul(i64::MIN, Round::Down),
            Err(MoneyError::Overflow)
        );
    }

    #[test]
    fn integer_div_uses_native_quot_rem() {
        assert_eq!(minor(10).checked_div(3i64, Round::Down).unwrap().minor(), 3);
        assert_eq!(minor(10).checked_div(3i64, Round::Up).unwrap().minor(), 4);
        assert_eq!(
            minor(i64::MIN).checked_div(-1i64, Round::Down),
            Err(MoneyError::Overflow)
        );
        assert_eq!(
            Money::<Marker, Minor<i128>>::from_raw(i128::MIN)
                .checked_div(2i64, Round::Down)
                .unwrap()
                .minor(),
            i128::MIN / 2
        );
    }

    #[cfg(feature = "rational")]
    #[test]
    fn fraction_rounds_with_num_den_math() {
        let tax = crate::ratio(875, 10_000).unwrap();
        assert_eq!(
            minor(1999).checked_mul(tax, Round::HalfUp).unwrap().minor(),
            175
        );
        assert_eq!(
            minor(1999).checked_mul(tax, Round::Down).unwrap().minor(),
            174
        );
        let half = crate::ratio(-5, 2).unwrap();
        assert_eq!(
            minor(1)
                .checked_mul(half, Round::HalfCeiling)
                .unwrap()
                .minor(),
            -2
        );
        assert_eq!(
            minor(1)
                .checked_mul(half, Round::HalfFloor)
                .unwrap()
                .minor(),
            -3
        );
    }

    #[cfg(feature = "rational")]
    #[test]
    fn wide_fraction_product_then_div_fits() {
        let num = (1u128 << 65) + 1;
        let den = 1u128 << 65;
        let f = crate::ratio(num as i128, den).unwrap();
        assert_eq!(
            minor(i64::MIN).checked_mul(f, Round::Down).unwrap().minor(),
            i64::MIN
        );
        assert_eq!(
            minor(i64::MIN).checked_mul(f, Round::Up),
            Err(MoneyError::Overflow)
        );
        assert_eq!(
            minor(i64::MAX)
                .checked_mul(crate::ratio(3, 5).unwrap(), Round::Down)
                .unwrap()
                .minor(),
            (i64::MAX / 5) * 3 + ((i64::MAX % 5) * 3) / 5
        );
    }
}
