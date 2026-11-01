//! Decimal text for minor-unit integers.
//!
//! [`parse_i128`] accepts an optional sign and one dot, then rounds to `scale`.
//! [`parse_strict_i128`] accepts that text only when the fractional length is
//! already `scale`. Neither accepts a currency code, spaces, or grouping marks.

use core::fmt;

use crate::error::MoneyError;
use crate::round::{Round, round_div_u256};
use crate::wide::{U256, fit_i128, pow10};

#[cfg(feature = "alloc")]
use alloc::string::String;

struct Scanned {
    neg: bool,
    digits: U256,
    frac_len: u32,
}

fn scan(text: &str) -> Result<Scanned, MoneyError> {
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
    let mut digits = U256::ZERO;
    let mut saw_digit = false;
    let mut saw_dot = false;
    let mut frac_len = 0u32;
    while i < bytes.len() {
        let b = bytes[i];
        if b == b'.' {
            if saw_dot {
                return Err(MoneyError::Inexact);
            }
            saw_dot = true;
        } else if b.is_ascii_digit() {
            saw_digit = true;
            digits = digits.mul_u128(10).map_err(|_| MoneyError::Overflow)?;
            digits = digits.checked_add_u128(u128::from(b - b'0'))?;
            if saw_dot {
                frac_len = frac_len.checked_add(1).ok_or(MoneyError::Overflow)?;
            }
        } else {
            return Err(MoneyError::Inexact);
        }
        i += 1;
    }
    if !saw_digit {
        return Err(MoneyError::Inexact);
    }
    if digits.is_zero() {
        neg = false;
    }
    Ok(Scanned {
        neg,
        digits,
        frac_len,
    })
}

pub(crate) fn parse_i128(text: &str, scale: u32, round: Round) -> Result<i128, MoneyError> {
    let scanned = scan(text)?;
    if scanned.frac_len <= scale {
        let pad = scale - scanned.frac_len;
        let factor = pow10(pad)?;
        let mag = scanned.digits.mul_u128(if factor.hi == 0 {
            factor.lo
        } else {
            // `10^pad` for `pad > 38` does not fit in `u128`. A nonzero
            // significand times that factor does not fit in `i128`.
            if !scanned.digits.is_zero() {
                return Err(MoneyError::Overflow);
            }
            1
        })?;
        // `mul_u128` above used `factor.lo` when the factor fits. When the
        // factor does not fit we only get here for a zero significand.
        if factor.hi != 0 {
            return Ok(0);
        }
        fit_i128(scanned.neg, mag)
    } else {
        let extra = scanned.frac_len - scale;
        let den = pow10(extra)?;
        round_div_u256(scanned.digits, den, scanned.neg, round)
    }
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
