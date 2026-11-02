//! Scalars that can multiply or divide a store.
//!
//! Integer multiplication is exact on the store's lattice. A [`crate::Fraction`]
//! always takes a rounding mode. `f64` is not a scalar; see [`crate::approx`]
//! when the `approx` feature is enabled.

use crate::error::MoneyError;
use crate::fraction::Fraction;
use crate::round::{self, Round};
use crate::store::ratio::{RatioParts, div_parts_factor, mul_parts_factor};
use crate::store::{Fixed, Minor, Ratio, Store};

pub(crate) mod sealed {
    pub trait Sealed {}
}

/// Implemented for each supported scalar and store pair.
///
/// Callers do not implement this trait. The methods on [`crate::Money`] use it
/// as a bound.
pub trait ScalarFor<R: Store>: Copy + sealed::Sealed {}

#[doc(hidden)]
pub trait Apply<R: Store>: ScalarFor<R> {
    fn mul_raw(self, raw: R::Raw, round: Round) -> Result<R::Raw, MoneyError>;
    fn div_raw(self, raw: R::Raw, round: Round) -> Result<R::Raw, MoneyError>;
}

#[derive(Clone, Copy)]
struct Term {
    neg: bool,
    mag: u128,
    den: u128,
}

fn term_i128(n: i128) -> Term {
    Term {
        neg: n < 0,
        mag: n.unsigned_abs(),
        den: 1,
    }
}

fn term_u128(n: u128) -> Term {
    Term {
        neg: false,
        mag: n,
        den: 1,
    }
}

fn apply_i64(raw: i64, term: Term, round: Round, div: bool) -> Result<i64, MoneyError> {
    let (neg, mag, den) = orient(term, div)?;
    round::mul_div_i64(raw, neg, mag, den, round)
}

fn apply_i128(raw: i128, term: Term, round: Round, div: bool) -> Result<i128, MoneyError> {
    let (neg, mag, den) = orient(term, div)?;
    round::mul_div_i128(raw, neg, mag, den, round)
}

fn orient(term: Term, div: bool) -> Result<(bool, u128, u128), MoneyError> {
    if div {
        if term.mag == 0 {
            return Err(MoneyError::DivisionByZero);
        }
        // `(raw) / (mag/den) = raw * den / mag`.
        Ok((term.neg, term.den, term.mag))
    } else {
        Ok((term.neg, term.mag, term.den))
    }
}

fn apply_ratio(
    raw: RatioParts,
    term: Term,
    round: Round,
    div: bool,
) -> Result<RatioParts, MoneyError> {
    // Exact on the reduced fraction. `round` applies when casting onto a
    // lattice; an unrepresentable product is `Overflow` for every mode.
    let _ = round;
    if div {
        div_parts_factor(raw, term.neg, term.mag, term.den)
    } else {
        mul_parts_factor(raw, term.neg, term.mag, term.den)
    }
}

macro_rules! impl_int_scalar {
    ($($ty:ty => $kind:ident),+ $(,)?) => {$(
        impl sealed::Sealed for $ty {}

        impl ScalarFor<Minor<i64>> for $ty {}
        impl ScalarFor<Minor<i128>> for $ty {}
        impl<const SCALE: u8> ScalarFor<Fixed<i64, SCALE>> for $ty {}
        impl<const SCALE: u8> ScalarFor<Fixed<i128, SCALE>> for $ty {}
        impl ScalarFor<Ratio<i128>> for $ty {}

        impl Apply<Minor<i64>> for $ty {
            fn mul_raw(self, raw: i64, round: Round) -> Result<i64, MoneyError> {
                apply_i64(raw, term_of(self), round, false)
            }
            fn div_raw(self, raw: i64, round: Round) -> Result<i64, MoneyError> {
                apply_i64(raw, term_of(self), round, true)
            }
        }
        impl Apply<Minor<i128>> for $ty {
            fn mul_raw(self, raw: i128, round: Round) -> Result<i128, MoneyError> {
                apply_i128(raw, term_of(self), round, false)
            }
            fn div_raw(self, raw: i128, round: Round) -> Result<i128, MoneyError> {
                apply_i128(raw, term_of(self), round, true)
            }
        }
        impl<const SCALE: u8> Apply<Fixed<i64, SCALE>> for $ty {
            fn mul_raw(self, raw: i64, round: Round) -> Result<i64, MoneyError> {
                apply_i64(raw, term_of(self), round, false)
            }
            fn div_raw(self, raw: i64, round: Round) -> Result<i64, MoneyError> {
                apply_i64(raw, term_of(self), round, true)
            }
        }
        impl<const SCALE: u8> Apply<Fixed<i128, SCALE>> for $ty {
            fn mul_raw(self, raw: i128, round: Round) -> Result<i128, MoneyError> {
                apply_i128(raw, term_of(self), round, false)
            }
            fn div_raw(self, raw: i128, round: Round) -> Result<i128, MoneyError> {
                apply_i128(raw, term_of(self), round, true)
            }
        }
        impl Apply<Ratio<i128>> for $ty {
            fn mul_raw(self, raw: RatioParts, round: Round) -> Result<RatioParts, MoneyError> {
                apply_ratio(raw, term_of(self), round, false)
            }
            fn div_raw(self, raw: RatioParts, round: Round) -> Result<RatioParts, MoneyError> {
                apply_ratio(raw, term_of(self), round, true)
            }
        }
    )+};
}

fn term_of<T: IntoTerm>(value: T) -> Term {
    value.into_term()
}

trait IntoTerm: Copy {
    fn into_term(self) -> Term;
}

macro_rules! into_signed {
    ($($ty:ty),+) => {$(
        impl IntoTerm for $ty {
            fn into_term(self) -> Term {
                term_i128(i128::from(self))
            }
        }
    )+};
}

macro_rules! into_unsigned {
    ($($ty:ty),+) => {$(
        impl IntoTerm for $ty {
            fn into_term(self) -> Term {
                term_u128(u128::from(self))
            }
        }
    )+};
}

into_signed!(i8, i16, i32, i64, i128);
into_unsigned!(u8, u16, u32, u64, u128);

impl IntoTerm for isize {
    fn into_term(self) -> Term {
        term_i128(self as i128)
    }
}

impl IntoTerm for usize {
    fn into_term(self) -> Term {
        term_u128(self as u128)
    }
}

impl_int_scalar!(
    i8 => signed,
    i16 => signed,
    i32 => signed,
    i64 => signed,
    i128 => signed,
    isize => signed,
    u8 => unsigned,
    u16 => unsigned,
    u32 => unsigned,
    u64 => unsigned,
    u128 => unsigned,
    usize => unsigned,
);

impl sealed::Sealed for Fraction {}

impl IntoTerm for Fraction {
    fn into_term(self) -> Term {
        Term {
            neg: self.numerator() < 0,
            mag: self.numerator().unsigned_abs(),
            den: self.denominator(),
        }
    }
}

impl ScalarFor<Minor<i64>> for Fraction {}
impl ScalarFor<Minor<i128>> for Fraction {}
impl<const SCALE: u8> ScalarFor<Fixed<i64, SCALE>> for Fraction {}
impl<const SCALE: u8> ScalarFor<Fixed<i128, SCALE>> for Fraction {}
impl ScalarFor<Ratio<i128>> for Fraction {}

impl Apply<Minor<i64>> for Fraction {
    fn mul_raw(self, raw: i64, round: Round) -> Result<i64, MoneyError> {
        apply_i64(raw, self.into_term(), round, false)
    }
    fn div_raw(self, raw: i64, round: Round) -> Result<i64, MoneyError> {
        apply_i64(raw, self.into_term(), round, true)
    }
}
impl Apply<Minor<i128>> for Fraction {
    fn mul_raw(self, raw: i128, round: Round) -> Result<i128, MoneyError> {
        apply_i128(raw, self.into_term(), round, false)
    }
    fn div_raw(self, raw: i128, round: Round) -> Result<i128, MoneyError> {
        apply_i128(raw, self.into_term(), round, true)
    }
}
impl<const SCALE: u8> Apply<Fixed<i64, SCALE>> for Fraction {
    fn mul_raw(self, raw: i64, round: Round) -> Result<i64, MoneyError> {
        apply_i64(raw, self.into_term(), round, false)
    }
    fn div_raw(self, raw: i64, round: Round) -> Result<i64, MoneyError> {
        apply_i64(raw, self.into_term(), round, true)
    }
}
impl<const SCALE: u8> Apply<Fixed<i128, SCALE>> for Fraction {
    fn mul_raw(self, raw: i128, round: Round) -> Result<i128, MoneyError> {
        apply_i128(raw, self.into_term(), round, false)
    }
    fn div_raw(self, raw: i128, round: Round) -> Result<i128, MoneyError> {
        apply_i128(raw, self.into_term(), round, true)
    }
}
impl Apply<Ratio<i128>> for Fraction {
    fn mul_raw(self, raw: RatioParts, round: Round) -> Result<RatioParts, MoneyError> {
        apply_ratio(raw, self.into_term(), round, false)
    }
    fn div_raw(self, raw: RatioParts, round: Round) -> Result<RatioParts, MoneyError> {
        apply_ratio(raw, self.into_term(), round, true)
    }
}

#[cfg(feature = "decimal")]
mod decimal_scalar {
    use rust_decimal::Decimal;

    use super::*;
    use crate::pow10::pow10_u128;
    use crate::round;
    use crate::store::Dec;

    pub(crate) fn apply_to_decimal(
        raw: Decimal,
        term: Term,
        round: Round,
        div: bool,
    ) -> Result<Decimal, MoneyError> {
        let (neg, mag, den) = orient(term, div)?;
        let numer = round::mul_div_i128(raw.mantissa(), neg, mag, den, round)?;
        Decimal::try_from_i128_with_scale(numer, raw.scale()).map_err(|_| MoneyError::Overflow)
    }

    fn decimal_term(dec: Decimal) -> Result<Term, MoneyError> {
        if dec.is_zero() {
            return Ok(Term {
                neg: false,
                mag: 0,
                den: 1,
            });
        }
        Ok(Term {
            neg: dec.is_sign_negative(),
            mag: dec.mantissa().unsigned_abs(),
            den: pow10_u128(dec.scale())?,
        })
    }

    macro_rules! dec_int {
        ($($ty:ty),+) => {$(
            impl ScalarFor<Dec> for $ty {}
            impl Apply<Dec> for $ty {
                fn mul_raw(self, raw: Decimal, round: Round) -> Result<Decimal, MoneyError> {
                    apply_to_decimal(raw, term_of(self), round, false)
                }
                fn div_raw(self, raw: Decimal, round: Round) -> Result<Decimal, MoneyError> {
                    apply_to_decimal(raw, term_of(self), round, true)
                }
            }
        )+};
    }
    dec_int!(
        i8, i16, i32, i64, i128, isize, u8, u16, u32, u64, u128, usize
    );

    impl ScalarFor<Dec> for Fraction {}
    impl Apply<Dec> for Fraction {
        fn mul_raw(self, raw: Decimal, round: Round) -> Result<Decimal, MoneyError> {
            apply_to_decimal(raw, self.into_term(), round, false)
        }
        fn div_raw(self, raw: Decimal, round: Round) -> Result<Decimal, MoneyError> {
            apply_to_decimal(raw, self.into_term(), round, true)
        }
    }

    impl sealed::Sealed for Decimal {}

    fn orient_decimal(dec: Decimal, div: bool) -> Result<(bool, u128, u128), MoneyError> {
        let term = decimal_term(dec)?;
        if div {
            if term.mag == 0 {
                return Err(MoneyError::DivisionByZero);
            }
            // raw / (mag/den) = raw * den / mag, with the decimal's sign.
            Ok((term.neg, term.den, term.mag))
        } else {
            Ok((term.neg, term.mag, term.den))
        }
    }

    impl ScalarFor<Minor<i64>> for Decimal {}
    impl Apply<Minor<i64>> for Decimal {
        fn mul_raw(self, raw: i64, round: Round) -> Result<i64, MoneyError> {
            let (neg, mag, den) = orient_decimal(self, false)?;
            round::mul_div_i64(raw, neg, mag, den, round)
        }
        fn div_raw(self, raw: i64, round: Round) -> Result<i64, MoneyError> {
            let (neg, mag, den) = orient_decimal(self, true)?;
            round::mul_div_i64(raw, neg, mag, den, round)
        }
    }
    impl ScalarFor<Minor<i128>> for Decimal {}
    impl Apply<Minor<i128>> for Decimal {
        fn mul_raw(self, raw: i128, round: Round) -> Result<i128, MoneyError> {
            let (neg, mag, den) = orient_decimal(self, false)?;
            round::mul_div_i128(raw, neg, mag, den, round)
        }
        fn div_raw(self, raw: i128, round: Round) -> Result<i128, MoneyError> {
            let (neg, mag, den) = orient_decimal(self, true)?;
            round::mul_div_i128(raw, neg, mag, den, round)
        }
    }
    impl<const SCALE: u8> ScalarFor<Fixed<i64, SCALE>> for Decimal {}
    impl<const SCALE: u8> Apply<Fixed<i64, SCALE>> for Decimal {
        fn mul_raw(self, raw: i64, round: Round) -> Result<i64, MoneyError> {
            let (neg, mag, den) = orient_decimal(self, false)?;
            round::mul_div_i64(raw, neg, mag, den, round)
        }
        fn div_raw(self, raw: i64, round: Round) -> Result<i64, MoneyError> {
            let (neg, mag, den) = orient_decimal(self, true)?;
            round::mul_div_i64(raw, neg, mag, den, round)
        }
    }
    impl<const SCALE: u8> ScalarFor<Fixed<i128, SCALE>> for Decimal {}
    impl<const SCALE: u8> Apply<Fixed<i128, SCALE>> for Decimal {
        fn mul_raw(self, raw: i128, round: Round) -> Result<i128, MoneyError> {
            let (neg, mag, den) = orient_decimal(self, false)?;
            round::mul_div_i128(raw, neg, mag, den, round)
        }
        fn div_raw(self, raw: i128, round: Round) -> Result<i128, MoneyError> {
            let (neg, mag, den) = orient_decimal(self, true)?;
            round::mul_div_i128(raw, neg, mag, den, round)
        }
    }
    impl ScalarFor<Ratio<i128>> for Decimal {}
    impl Apply<Ratio<i128>> for Decimal {
        fn mul_raw(self, raw: RatioParts, round: Round) -> Result<RatioParts, MoneyError> {
            let term = decimal_term(self)?;
            let mut result = apply_ratio(raw, term, round, false)?;
            let _ = &mut result;
            Ok(result)
        }
        fn div_raw(self, raw: RatioParts, round: Round) -> Result<RatioParts, MoneyError> {
            let term = decimal_term(self)?;
            apply_ratio(raw, term, round, true)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn integer_mul_is_exact() {
        assert_eq!(
            apply_i64(100, term_i128(3), Round::Unnecessary, false).unwrap(),
            300
        );
        assert_eq!(
            apply_i64(i64::MAX, term_i128(2), Round::Down, false),
            Err(MoneyError::Overflow)
        );
    }

    #[test]
    fn fraction_rounds() {
        let tax = Fraction::new(875, 10_000).unwrap();
        // 1999 cents * 8.75% = 174.9125 → half up 175
        assert_eq!(
            apply_i64(1999, tax.into_term(), Round::HalfUp, false).unwrap(),
            175
        );
        assert_eq!(
            apply_i64(1999, tax.into_term(), Round::Down, false).unwrap(),
            174
        );
    }
}
