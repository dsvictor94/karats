//! Decimal text for minor-unit integers.
//!
//! [`parse_i64`] and [`parse_i128`] accept an optional sign and one dot, then
//! round to `scale`. The strict parsers accept that text only when the
//! fractional length is already `scale`. None of them accept a currency code,
//! spaces, or grouping marks.
//!
//! Digits accumulate in `u64` for an `i64` result and in `u128` for an `i128`
//! result. Both magnitudes fit in that unsigned width, so the scan never needs
//! a 256-bit limb.

use core::fmt;

use crate::error::MoneyError;
use crate::pow10::{pow10_u64, pow10_u128};
use crate::round::Round;
use crate::wide::{fit_i64_u64, fit_i128_u128};

#[cfg(feature = "alloc")]
use alloc::string::String;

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
    if round == Round::Unnecessary {
        return Err(MoneyError::Inexact);
    }
    let bump = match tail {
        Tail::Exact | Tail::Zeros => false,
        Tail::Below => match round {
            Round::Up => true,
            Round::Ceiling => !neg,
            Round::Floor => neg,
            _ => false,
        },
        Tail::Above => match round {
            Round::Down => false,
            Round::Floor => neg,
            Round::Ceiling => !neg,
            _ => true,
        },
        Tail::Half => match round {
            Round::Down | Round::HalfDown => false,
            Round::Up | Round::HalfUp => true,
            Round::Ceiling | Round::HalfCeiling => !neg,
            Round::Floor | Round::HalfFloor => neg,
            Round::HalfEven => odd,
            Round::Unnecessary => false,
        },
    };
    Ok(bump)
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
        let factor = pow10_u128(exp)?;
        self.checked_mul(factor).ok_or(MoneyError::Overflow)
    }
    fn add_one(self) -> Result<Self, MoneyError> {
        self.checked_add(1).ok_or(MoneyError::Overflow)
    }
    fn fit(self, neg: bool) -> Result<i128, MoneyError> {
        fit_i128_u128(neg, self)
    }
}

/// If `text` starts with `code` (case-sensitive) then ASCII space, returns the amount suffix.
pub(crate) fn strip_code_prefix<'t>(text: &'t str, code: &str) -> &'t str {
    if let Some(rest) = text.strip_prefix(code) {
        if let Some(amount) = rest.strip_prefix(' ') {
            return amount;
        }
    }
    text
}

/// Splits `code amount` display text. Both parts must be nonempty.
pub(crate) fn split_code_amount(text: &str) -> Result<(&str, &str), MoneyError> {
    let Some((code, rest)) = text.split_once(' ') else {
        return Err(MoneyError::InvalidAmount);
    };
    if code.is_empty() || rest.is_empty() {
        return Err(MoneyError::InvalidAmount);
    }
    Ok((code, rest))
}

fn parse_digits<A: Digits>(text: &str, scale: u32, round: Round) -> Result<A::Out, MoneyError> {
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
        if !b.is_ascii_digit() {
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
            return Err(MoneyError::Inexact);
        }
        (rest, "")
    } else {
        let Some((int_part, frac_part)) = rest.split_once('.') else {
            return Err(MoneyError::Inexact);
        };
        if frac_part.len() != scale as usize || frac_part.contains('.') {
            return Err(MoneyError::Inexact);
        }
        (int_part, frac_part)
    };
    if int_part.is_empty() || !int_part.bytes().all(|b| b.is_ascii_digit()) {
        return Err(MoneyError::Inexact);
    }
    if !frac_part.bytes().all(|b| b.is_ascii_digit()) {
        return Err(MoneyError::Inexact);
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
#[cfg_attr(not(feature = "serde"), allow(dead_code))]
pub(crate) fn parse_strict_i64(text: &str, scale: u32) -> Result<i64, MoneyError> {
    parse_strict_digits::<u64>(text, scale)
}

/// Fractional length must equal `scale`. No rounding.
#[cfg_attr(not(feature = "serde"), allow(dead_code))]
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
/// [`Formatter::pad_integral`](fmt::Formatter::pad_integral). Precision does not
/// alter the digit string.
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
        let factor = crate::pow10::pow10_u128(scale).map_err(|_| fmt::Error)?;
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

#[cfg(feature = "decimal")]
/// Amount-only text for the [`Dec`](crate::Dec) store at the decimal's stored scale.
pub(crate) fn display_amount_decimal(
    raw: rust_decimal::Decimal,
    f: &mut fmt::Formatter<'_>,
) -> fmt::Result {
    let mut buf = [0u8; 48];
    let mut writer = StackWrite {
        buf: &mut buf,
        pos: 0,
    };
    core::fmt::Write::write_fmt(&mut writer, format_args!("{raw}"))?;
    let len = writer.pos;
    let text = core::str::from_utf8(&buf[..len]).map_err(|_| fmt::Error)?;
    let digits = text.strip_prefix('-').unwrap_or(text);
    let nonnegative = !raw.is_sign_negative() || raw.is_zero();
    f.pad_integral(nonnegative, "", digits)
}

#[cfg(test)]
pub(crate) fn write_display_to_buf<T: fmt::Display>(value: T, buf: &mut [u8; 128]) -> usize {
    let mut writer = StackWrite { buf, pos: 0 };
    core::fmt::Write::write_fmt(&mut writer, format_args!("{value}"))
        .expect("amount format fits test buffer");
    writer.pos
}

pub(crate) fn write_scaled(
    minor: i128,
    scale: u32,
    f: &mut (impl fmt::Write + ?Sized),
) -> fmt::Result {
    let neg = minor < 0;
    let abs = minor.unsigned_abs();
    if scale == 0 {
        return write_int(neg, abs, f);
    }
    // Build the digit string of the absolute value, padded so the fractional
    // part has exactly `scale` digits. Stack buffer: 40 digits of `u128` plus
    // the scale, capped so a pathological scale still formats.
    const MAX_DIGITS: usize = 96;
    let mut buf = [0u8; MAX_DIGITS];
    let mut n = abs;
    let mut len = 0;
    if n == 0 {
        buf[0] = b'0';
        len = 1;
    } else {
        while n > 0 {
            if len >= MAX_DIGITS {
                return Err(fmt::Error);
            }
            buf[len] = b'0' + (n % 10) as u8;
            n /= 10;
            len += 1;
        }
    }
    let scale_us = scale as usize;
    let body = scale_us + 1;
    let width = body.max(len);
    if width + usize::from(neg) + 1 > 128 && scale_us > MAX_DIGITS {
        // Extremely wide scales are written digit by digit.
        return write_wide(neg, &buf[..len], scale_us, f);
    }
    if neg {
        f.write_str("-")?;
    }
    if len <= scale_us {
        f.write_str("0.")?;
        for _ in 0..(scale_us - len) {
            f.write_str("0")?;
        }
        for i in (0..len).rev() {
            f.write_str(core::str::from_utf8(&[buf[i]]).unwrap())?;
        }
        Ok(())
    } else {
        for i in (scale_us..len).rev() {
            f.write_str(core::str::from_utf8(&[buf[i]]).unwrap())?;
        }
        f.write_str(".")?;
        for i in (0..scale_us).rev() {
            f.write_str(core::str::from_utf8(&[buf[i]]).unwrap())?;
        }
        Ok(())
    }
}

fn write_int(neg: bool, abs: u128, f: &mut (impl fmt::Write + ?Sized)) -> fmt::Result {
    let mut buf = [0u8; 40];
    let mut n = abs;
    let mut len = 0;
    if n == 0 {
        return f.write_str("0");
    }
    while n > 0 {
        buf[len] = b'0' + (n % 10) as u8;
        n /= 10;
        len += 1;
    }
    if neg {
        f.write_str("-")?;
    }
    for i in (0..len).rev() {
        f.write_str(core::str::from_utf8(&[buf[i]]).unwrap())?;
    }
    Ok(())
}

fn write_wide(
    neg: bool,
    digits_le: &[u8],
    scale: usize,
    f: &mut (impl fmt::Write + ?Sized),
) -> fmt::Result {
    if neg {
        f.write_str("-")?;
    }
    let len = digits_le.len();
    if len <= scale {
        f.write_str("0.")?;
        for _ in 0..(scale - len) {
            f.write_str("0")?;
        }
        for i in (0..len).rev() {
            f.write_str(core::str::from_utf8(&[digits_le[i]]).unwrap())?;
        }
    } else {
        for i in (scale..len).rev() {
            f.write_str(core::str::from_utf8(&[digits_le[i]]).unwrap())?;
        }
        f.write_str(".")?;
        for i in (0..scale).rev() {
            f.write_str(core::str::from_utf8(&[digits_le[i]]).unwrap())?;
        }
    }
    Ok(())
}

#[cfg(feature = "alloc")]
pub(crate) fn format_scaled(minor: i128, scale: u32) -> String {
    use core::fmt::Write;
    let mut out = String::new();
    let _ = write!(out, "{}", Scaled(minor, scale));
    out
}

#[cfg(feature = "alloc")]
struct Scaled(i128, u32);

#[cfg(feature = "alloc")]
impl fmt::Display for Scaled {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write_scaled(self.0, self.1, f)
    }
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
        for text in ["", "USD 1", "1,00", "1 00", "1.2.3", "-", ".", "1e2"] {
            assert_eq!(
                parse_i128(text, 2, Round::Down),
                Err(MoneyError::InvalidAmount),
                "{text}"
            );
        }
    }

    #[test]
    fn strict_scale() {
        assert_eq!(parse_strict_i128("123.50", 2).unwrap(), 12350);
        assert_eq!(parse_strict_i128("123", 0).unwrap(), 123);
        assert_eq!(parse_strict_i128("123.5", 2), Err(MoneyError::Inexact));
        assert_eq!(parse_strict_i128("123.500", 2), Err(MoneyError::Inexact));
        assert_eq!(parse_strict_i128("123", 2), Err(MoneyError::Inexact));
        assert_eq!(parse_strict_i128("123.00", 0), Err(MoneyError::Inexact));
    }

    #[cfg(feature = "alloc")]
    #[test]
    fn formats_design_examples() {
        assert_eq!(format_scaled(-199, 2), "-1.99");
        assert_eq!(format_scaled(1999, 2), "19.99");
        assert_eq!(format_scaled(500, 0), "500");
        assert_eq!(format_scaled(1234, 3), "1.234");
        assert_eq!(format_scaled(0, 2), "0.00");
        assert_eq!(format_scaled(5, 2), "0.05");
        assert_eq!(format_scaled(-5, 2), "-0.05");
    }
}
