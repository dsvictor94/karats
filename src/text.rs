//! Decimal text for minor-unit integers.
//!
//! [`parse_i64`] and [`parse_i128`] accept an optional `+` or `-`, one dot, then
//! round to `scale`. Shorthand amounts are allowed: `".5"` is `0.5` and
//! `"1."` is the integer with no fractional digits (zeros toward the store
//! scale). The strict parsers accept that text only when the fractional length
//! is already `scale`. None of them accept a currency code, grouping marks,
//! underscores, exponent letters, a sign past the first byte, or surrounding
//! whitespace.
//!
//! Digits accumulate in `u64` for an `i64` result and in `u128` for an `i128`
//! result. Both magnitudes fit in that unsigned width, so the scan never needs
//! a 256-bit limb.

use core::fmt;

use crate::error::MoneyError;
use crate::math::pow10::{pow10_u64, pow10_u128};
use crate::math::{fit_i64_u64, fit_i128_u128};
use crate::round::{self, Half, Round};

/// Digits past the target scale, compared with half a minor unit.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Tail {
    /// No discarded digit yet.
    Exact,
    /// Discarded digits seen, and every one of them is zero.
    Zeros,
    /// Nonzero and strictly below half.
    Below,
    /// Exactly half. Later nonzero digits promote this to [`Tail::Above`].
    Half,
    /// Strictly above half.
    Above,
}

/// The first discarded digit is the tenths place. A later `5` after a `0` is
/// `0.05`, which is below half, not a tie.
fn observe(tail: Tail, digit: u8) -> Tail {
    match tail {
        Tail::Exact | Tail::Zeros => match digit {
            0 => Tail::Zeros,
            1..=4 => Tail::Below,
            5 if matches!(tail, Tail::Exact) => Tail::Half,
            5 => Tail::Below,
            _ if matches!(tail, Tail::Exact) => Tail::Above,
            _ => Tail::Below,
        },
        Tail::Half if digit == 0 => Tail::Half,
        Tail::Half => Tail::Above,
        other => other,
    }
}

fn bump_tail(odd: bool, neg: bool, tail: Tail, round: Round) -> Result<bool, MoneyError> {
    if matches!(tail, Tail::Exact | Tail::Zeros) {
        return Ok(false);
    }
    let half = match tail {
        Tail::Below => Half::Less,
        Tail::Half => Half::Equal,
        Tail::Above => Half::Greater,
        Tail::Exact | Tail::Zeros => unreachable!(),
    };
    round::should_bump(odd, neg, round, half)
}

trait Digits: Copy {
    type Out;
    const ZERO: Self;
    fn is_zero(self) -> bool;
    fn is_odd(self) -> bool;
    fn mul10_add(self, digit: u8) -> Result<Self, MoneyError>;
    fn mul_pow10(self, exp: u32) -> Result<Self, MoneyError>;
    fn add_one(self) -> Result<Self, MoneyError>;
    fn fit(self, neg: bool) -> Result<Self::Out, MoneyError>;
}

impl Digits for u64 {
    type Out = i64;
    const ZERO: Self = 0;

    fn is_zero(self) -> bool {
        self == 0
    }
    fn is_odd(self) -> bool {
        self & 1 == 1
    }
    fn mul10_add(self, digit: u8) -> Result<Self, MoneyError> {
        self.checked_mul(10)
            .and_then(|value| value.checked_add(u64::from(digit)))
            .ok_or(MoneyError::Overflow)
    }
    fn mul_pow10(self, exp: u32) -> Result<Self, MoneyError> {
        if self == 0 || exp == 0 {
            return Ok(self);
        }
        let factor = pow10_u64(exp).ok_or(MoneyError::Overflow)?;
        self.checked_mul(factor).ok_or(MoneyError::Overflow)
    }
    fn add_one(self) -> Result<Self, MoneyError> {
        self.checked_add(1).ok_or(MoneyError::Overflow)
    }
    fn fit(self, neg: bool) -> Result<i64, MoneyError> {
        fit_i64_u64(neg, self)
    }
}

impl Digits for u128 {
    type Out = i128;
    const ZERO: Self = 0;

    fn is_zero(self) -> bool {
        self == 0
    }
    fn is_odd(self) -> bool {
        self & 1 == 1
    }
    fn mul10_add(self, digit: u8) -> Result<Self, MoneyError> {
        self.checked_mul(10)
            .and_then(|value| value.checked_add(u128::from(digit)))
            .ok_or(MoneyError::Overflow)
    }
    fn mul_pow10(self, exp: u32) -> Result<Self, MoneyError> {
        if self == 0 || exp == 0 {
            return Ok(self);
        }
        let factor = pow10_u128(exp).ok_or(MoneyError::Overflow)?;
        self.checked_mul(factor).ok_or(MoneyError::Overflow)
    }
    fn add_one(self) -> Result<Self, MoneyError> {
        self.checked_add(1).ok_or(MoneyError::Overflow)
    }
    fn fit(self, neg: bool) -> Result<i128, MoneyError> {
        fit_i128_u128(neg, self)
    }
}

/// Optional leading `+` or `-` without surrounding whitespace.
pub(crate) fn amount_sign_start(text: &str) -> Result<(bool, usize), MoneyError> {
    let bytes = text.as_bytes();
    if bytes.is_empty() {
        return Err(MoneyError::InvalidAmount);
    }
    if bytes[0].is_ascii_whitespace() || bytes[bytes.len() - 1].is_ascii_whitespace() {
        return Err(MoneyError::InvalidAmount);
    }
    match bytes[0] {
        b'+' => Ok((false, 1)),
        b'-' => Ok((true, 1)),
        _ => Ok((false, 0)),
    }
}

#[inline]
pub(crate) fn amount_byte_rejected(b: u8) -> bool {
    b.is_ascii_whitespace() || matches!(b, b'e' | b'E' | b'_' | b'+' | b'-')
}

/// Splits strict `CODE amount` display text: one ASCII space, nonempty code and amount, no
/// further spaces in the amount.
pub(crate) fn split_code_amount(text: &str) -> Result<(&str, &str), MoneyError> {
    let Some((code, rest)) = text.split_once(' ') else {
        return Err(MoneyError::InvalidAmount);
    };
    if code.is_empty() || rest.is_empty() || rest.contains(' ') {
        return Err(MoneyError::InvalidAmount);
    }
    Ok((code, rest))
}

fn parse_digits<A: Digits>(text: &str, scale: u32, round: Round) -> Result<A::Out, MoneyError> {
    let (mut neg, start) = amount_sign_start(text)?;
    let bytes = text.as_bytes();
    let mut i = start;
    if i >= bytes.len() {
        return Err(MoneyError::InvalidAmount);
    }
    let mut acc = A::ZERO;
    let mut frac_placed = 0u32;
    let mut seen_dot = false;
    let mut saw_digit = false;
    let mut tail = Tail::Exact;
    while i < bytes.len() {
        let b = bytes[i];
        i += 1;
        if b == b'.' {
            if seen_dot {
                return Err(MoneyError::InvalidAmount);
            }
            seen_dot = true;
            continue;
        }
        if amount_byte_rejected(b) || !b.is_ascii_digit() {
            return Err(MoneyError::InvalidAmount);
        }
        saw_digit = true;
        let digit = b - b'0';
        if !seen_dot {
            if digit == 0 && acc.is_zero() {
                continue;
            }
            acc = acc.mul10_add(digit)?;
        } else if frac_placed < scale && tail == Tail::Exact {
            acc = acc.mul10_add(digit)?;
            frac_placed += 1;
        } else {
            // Extra fractional digits only affect the single rounding decision.
            tail = observe(tail, digit);
        }
    }
    if !saw_digit {
        return Err(MoneyError::InvalidAmount);
    }
    if frac_placed < scale {
        acc = acc.mul_pow10(scale - frac_placed)?;
    }
    // A truncated zero still has a sign: "-0.5" is a negative half, not a
    // positive one. Clear the sign only when the rounded magnitude is zero.
    if bump_tail(acc.is_odd(), neg, tail, round)? {
        acc = acc.add_one()?;
    }
    if acc.is_zero() {
        neg = false;
    }
    acc.fit(neg)
}

pub(crate) fn parse_i64(text: &str, scale: u32, round: Round) -> Result<i64, MoneyError> {
    parse_digits::<u64>(text, scale, round)
}

pub(crate) fn parse_i128(text: &str, scale: u32, round: Round) -> Result<i128, MoneyError> {
    parse_digits::<u128>(text, scale, round)
}

#[cfg(any(feature = "serde", test))]
fn parse_strict_digits<A: Digits>(text: &str, scale: u32) -> Result<A::Out, MoneyError> {
    let bytes = text.as_bytes();
    if bytes.is_empty() {
        return Err(MoneyError::InvalidAmount);
    }
    let mut i = 0;
    let mut neg = false;
    match bytes[0] {
        b'+' => i = 1,
        b'-' => {
            neg = true;
            i = 1;
        }
        _ => {}
    }
    if i >= bytes.len() {
        return Err(MoneyError::InvalidAmount);
    }
    let rest = &text[i..];
    let (int_part, frac_part) = if scale == 0 {
        if rest.contains('.') {
            return Err(MoneyError::InvalidAmount);
        }
        (rest, "")
    } else {
        let Some((int_part, frac_part)) = rest.split_once('.') else {
            return Err(MoneyError::InvalidAmount);
        };
        if frac_part.len() != scale as usize || frac_part.contains('.') {
            return Err(MoneyError::InvalidAmount);
        }
        (int_part, frac_part)
    };
    if int_part.is_empty() || !int_part.bytes().all(|b| b.is_ascii_digit()) {
        return Err(MoneyError::InvalidAmount);
    }
    if !frac_part.bytes().all(|b| b.is_ascii_digit()) {
        return Err(MoneyError::InvalidAmount);
    }
    let mut digits = A::ZERO;
    for b in int_part.bytes().chain(frac_part.bytes()) {
        digits = digits.mul10_add(b - b'0')?;
    }
    if digits.is_zero() {
        neg = false;
    }
    digits.fit(neg)
}

/// Fractional length must equal `scale`. No rounding.
#[cfg(any(feature = "serde", test))]
pub(crate) fn parse_strict_i64(text: &str, scale: u32) -> Result<i64, MoneyError> {
    parse_strict_digits::<u64>(text, scale)
}

/// Fractional length must equal `scale`. No rounding.
#[cfg(any(feature = "serde", test))]
pub(crate) fn parse_strict_i128(text: &str, scale: u32) -> Result<i128, MoneyError> {
    parse_strict_digits::<u128>(text, scale)
}

struct StackWrite<'a> {
    buf: &'a mut [u8],
    pos: usize,
}

impl fmt::Write for StackWrite<'_> {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        let bytes = s.as_bytes();
        if self.pos.saturating_add(bytes.len()) > self.buf.len() {
            return Err(fmt::Error);
        }
        self.buf[self.pos..self.pos + bytes.len()].copy_from_slice(bytes);
        self.pos += bytes.len();
        Ok(())
    }
}

/// Writes scaled major-unit digits for [`AmountDisplay`](crate::AmountDisplay).
///
/// Signs, `+`, width, fill, and `0` (zero-fill after the sign) are handled by
/// [`Formatter::pad_integral`](fmt::Formatter::pad_integral). Precision leaves the
/// digit string unchanged.
pub(crate) fn display_amount_scaled(
    raw: i128,
    scale: u32,
    f: &mut fmt::Formatter<'_>,
) -> fmt::Result {
    let mut buf = [0u8; 48];
    let mut writer = StackWrite {
        buf: &mut buf,
        pos: 0,
    };
    let abs = raw.unsigned_abs();
    if scale == 0 {
        core::fmt::Write::write_fmt(&mut writer, format_args!("{abs}"))?;
    } else {
        let factor = crate::math::pow10::pow10_u128(scale).ok_or(fmt::Error)?;
        let int_part = abs / factor;
        let frac_part = abs % factor;
        core::fmt::Write::write_fmt(
            &mut writer,
            format_args!("{int_part}.{frac_part:0scale$}", scale = scale as usize),
        )?;
    }
    let len = writer.pos;
    let digits = core::str::from_utf8(&buf[..len]).map_err(|_| fmt::Error)?;
    f.pad_integral(raw >= 0, "", digits)
}

#[cfg(test)]
pub(crate) fn write_display_to_buf<T: fmt::Display>(value: T, buf: &mut [u8; 128]) -> usize {
    let mut writer = StackWrite { buf, pos: 0 };
    core::fmt::Write::write_fmt(&mut writer, format_args!("{value}"))
        .expect("amount format fits test buffer");
    writer.pos
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_the_design_examples() {
        assert_eq!(parse_i128("1", 2, Round::Down).unwrap(), 100);
        assert_eq!(parse_i128("1", 2, Round::HalfEven).unwrap(), 100);
        assert_eq!(parse_i128("1.005", 2, Round::HalfUp).unwrap(), 101);
        assert_eq!(parse_i128("1.005", 2, Round::HalfEven).unwrap(), 100);
        assert_eq!(parse_i128("-1.9", 0, Round::Down).unwrap(), -1);
        assert_eq!(
            parse_i128("-1.9", 0, Round::Unnecessary),
            Err(MoneyError::Inexact)
        );
        assert_eq!(parse_i128("1.990", 2, Round::Unnecessary).unwrap(), 199);
        assert_eq!(parse_i128(".5", 2, Round::Unnecessary).unwrap(), 50);
        assert_eq!(parse_i128("1.", 2, Round::Unnecessary).unwrap(), 100);
        assert_eq!(parse_i128("-.5", 2, Round::Unnecessary).unwrap(), -50);
        assert_eq!(parse_i128("-1.", 2, Round::Unnecessary).unwrap(), -100);
        assert_eq!(parse_i128("+1.5", 2, Round::Unnecessary).unwrap(), 150);
        assert_eq!(parse_i128("+.5", 2, Round::Unnecessary).unwrap(), 50);
        assert_eq!(parse_i128("+1.", 2, Round::Unnecessary).unwrap(), 100);
        assert_eq!(parse_i128("+19.99", 2, Round::Unnecessary).unwrap(), 1999);
    }

    #[test]
    fn zero_then_nonzero_is_below_half() {
        assert_eq!(parse_i64("0.24505", 3, Round::HalfEven).unwrap(), 245);
        assert_eq!(parse_i128("1.25050", 2, Round::HalfUp).unwrap(), 125);
        assert_eq!(parse_i64("1.25500", 2, Round::HalfUp).unwrap(), 126);
        assert_eq!(parse_i64("1.25000", 2, Round::Unnecessary).unwrap(), 125);
    }

    #[test]
    fn trailing_nonzero_is_not_a_tie() {
        // 0.125000001 at scale 2 is 12.5000001 minor units: above a tie.
        assert_eq!(parse_i128("0.125000001", 2, Round::HalfEven).unwrap(), 13);
        assert_eq!(parse_i128("0.125", 2, Round::HalfEven).unwrap(), 12);
        assert_eq!(parse_i128("-0.125000001", 2, Round::HalfEven).unwrap(), -13);
        assert_eq!(parse_i128("-0.125", 2, Round::HalfEven).unwrap(), -12);
    }

    #[cfg(feature = "alloc")]
    #[test]
    fn long_zeros_do_not_overflow() {
        let zeros = alloc::format!("1.{}", "0".repeat(80));
        assert_eq!(parse_i128(&zeros, 2, Round::Unnecessary).unwrap(), 100);
        let leading = alloc::format!("{}1", "0".repeat(80));
        assert_eq!(parse_i128(&leading, 0, Round::Down).unwrap(), 1);
    }

    #[test]
    fn overflowing_integer_is_overflow_even_when_inexact() {
        // 2^64 does not fit in `u64`. Stop at the integer; do not scan a
        // fraction to turn this into `Inexact`.
        assert_eq!(
            parse_i64("18446744073709551616.1", 0, Round::Unnecessary),
            Err(MoneyError::Overflow)
        );
        assert_eq!(
            parse_i64("18446744073709551616.1", 0, Round::Down),
            Err(MoneyError::Overflow)
        );
        assert_eq!(
            parse_i64("18446744073709551616", 0, Round::Unnecessary),
            Err(MoneyError::Overflow)
        );
    }

    #[test]
    fn rejects_junk() {
        for text in [
            "", "+", "+.", "++1", "+-1", "-+1", " USD 1", "1 ", "USD 1", "USD 1.00", "1,00",
            "1 00", "1.2.3", "-", ".", "-.", "1e2", "1E2", "1_0",
        ] {
            assert_eq!(
                parse_i128(text, 2, Round::Down),
                Err(MoneyError::InvalidAmount),
                "{text}"
            );
        }
    }

    #[test]
    fn strict_scale() {
        assert_eq!(parse_strict_i64("12.34", 2).unwrap(), 1234);
        assert_eq!(parse_strict_i128("123.50", 2).unwrap(), 12350);
        assert_eq!(parse_strict_i128("123", 0).unwrap(), 123);
        assert_eq!(parse_strict_i64("foo", 2), Err(MoneyError::InvalidAmount));
        assert_eq!(
            parse_strict_i128("123.5", 2),
            Err(MoneyError::InvalidAmount)
        );
        assert_eq!(
            parse_strict_i128("123.500", 2),
            Err(MoneyError::InvalidAmount)
        );
        assert_eq!(parse_strict_i128("123", 2), Err(MoneyError::InvalidAmount));
        assert_eq!(
            parse_strict_i128("123.00", 0),
            Err(MoneyError::InvalidAmount)
        );
    }

    #[cfg(feature = "alloc")]
    mod amount_digits {
        use super::*;
        use alloc::string::String;

        struct AmountDigits(i128, u32);

        impl fmt::Display for AmountDigits {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                display_amount_scaled(self.0, self.1, f)
            }
        }

        pub(super) fn string(raw: i128, scale: u32) -> String {
            alloc::format!("{}", AmountDigits(raw, scale))
        }
    }

    #[cfg(feature = "alloc")]
    #[test]
    fn formats_design_examples() {
        use amount_digits::string;
        assert_eq!(string(-199, 2), "-1.99");
        assert_eq!(string(1999, 2), "19.99");
        assert_eq!(string(500, 0), "500");
        assert_eq!(string(1234, 3), "1.234");
        assert_eq!(string(0, 2), "0.00");
        assert_eq!(string(5, 2), "0.05");
        assert_eq!(string(-5, 2), "-0.05");
    }
}
