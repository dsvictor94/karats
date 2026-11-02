//! Decimal text for minor-unit integers.
//!
//! [`parse_i128`] accepts an optional sign and one dot, then rounds to `scale`.
//! [`parse_strict_i128`] accepts that text only when the fractional length is
//! already `scale`. Neither accepts a currency code, spaces, or grouping marks.

use core::fmt;

use crate::error::MoneyError;
use crate::round::Round;
use crate::wide::{U256, fit_i128, pow10};

#[cfg(feature = "alloc")]
use alloc::string::String;

/// Digits past the target scale, compared with half a minor unit.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Tail {
    /// No discarded digit, or only zeros.
    Exact,
    /// Nonzero and strictly below half.
    Below,
    /// Exactly half. Later nonzero digits promote this to [`Tail::Above`].
    Half,
    /// Strictly above half.
    Above,
}

fn observe(tail: Tail, digit: u8) -> Tail {
    match tail {
        Tail::Exact => match digit {
            0 => Tail::Exact,
            1..=4 => Tail::Below,
            5 => Tail::Half,
            _ => Tail::Above,
        },
        Tail::Half if digit == 0 => Tail::Half,
        Tail::Half => Tail::Above,
        other => other,
    }
}

fn bump_tail(acc: &U256, neg: bool, tail: Tail, round: Round) -> Result<bool, MoneyError> {
    if tail == Tail::Exact {
        return Ok(false);
    }
    if round == Round::Unnecessary {
        return Err(MoneyError::Inexact);
    }
    let bump = match tail {
        Tail::Exact => false,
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
            Round::HalfEven => acc.is_odd(),
            Round::Unnecessary => false,
        },
    };
    Ok(bump)
}

pub(crate) fn parse_i128(text: &str, scale: u32, round: Round) -> Result<i128, MoneyError> {
    let bytes = text.as_bytes();
    if bytes.is_empty() {
        return Err(MoneyError::Inexact);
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
        return Err(MoneyError::Inexact);
    }
    let mut acc = U256::ZERO;
    let mut frac_placed = 0u32;
    let mut seen_dot = false;
    let mut saw_digit = false;
    let mut tail = Tail::Exact;
    while i < bytes.len() {
        let b = bytes[i];
        i += 1;
        if b == b'.' {
            if seen_dot {
                return Err(MoneyError::Inexact);
            }
            seen_dot = true;
            continue;
        }
        if !b.is_ascii_digit() {
            return Err(MoneyError::Inexact);
        }
        saw_digit = true;
        let digit = b - b'0';
        if !seen_dot {
            if digit == 0 && acc.is_zero() {
                continue;
            }
            acc = acc.mul_u128(10).map_err(|_| MoneyError::Overflow)?;
            acc = acc.checked_add_u128(u128::from(digit))?;
        } else if frac_placed < scale && tail == Tail::Exact {
            acc = acc.mul_u128(10).map_err(|_| MoneyError::Overflow)?;
            acc = acc.checked_add_u128(u128::from(digit))?;
            frac_placed += 1;
        } else {
            // Extra fractional digits only affect the single rounding decision.
            tail = observe(tail, digit);
        }
    }
    if !saw_digit {
        return Err(MoneyError::Inexact);
    }
    if frac_placed < scale {
        let pad = scale - frac_placed;
        if !acc.is_zero() {
            if pad > 38 {
                // `10^39` already exceeds `i128::MAX`, so any nonzero value does.
                return Err(MoneyError::Overflow);
            }
            let factor = pow10(pad)?;
            acc = acc.mul_u128(factor.lo)?;
        }
    }
    if acc.is_zero() {
        neg = false;
    }
    if bump_tail(&acc, neg, tail, round)? {
        acc = acc.checked_add_u128(1)?;
    }
    fit_i128(neg, acc)
}

/// Fractional length must equal `scale`. No rounding.
#[cfg_attr(not(feature = "serde"), allow(dead_code))]
pub(crate) fn parse_strict_i128(text: &str, scale: u32) -> Result<i128, MoneyError> {
    let bytes = text.as_bytes();
    if bytes.is_empty() {
        return Err(MoneyError::Inexact);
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
        return Err(MoneyError::Inexact);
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
    let mut digits = U256::ZERO;
    for b in int_part.bytes().chain(frac_part.bytes()) {
        digits = digits.mul_u128(10)?;
        digits = digits.checked_add_u128(u128::from(b - b'0'))?;
    }
    if digits.is_zero() {
        neg = false;
    }
    fit_i128(neg, digits)
}

pub(crate) fn write_scaled(minor: i128, scale: u32, f: &mut fmt::Formatter<'_>) -> fmt::Result {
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

fn write_int(neg: bool, abs: u128, f: &mut fmt::Formatter<'_>) -> fmt::Result {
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
    f: &mut fmt::Formatter<'_>,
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

struct Scaled(i128, u32);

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
    fn rejects_junk() {
        for text in ["", "USD 1", "1,00", "1 00", "1.2.3", "-", ".", "1e2"] {
            assert_eq!(
                parse_i128(text, 2, Round::Down),
                Err(MoneyError::Inexact),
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
