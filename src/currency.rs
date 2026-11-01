//! Alphabetic code and scale. A static marker stores this as [`StaticCurrency::INFO`]
//! and [`Money`](crate::Money) does not.

use crate::error::MoneyError;
use crate::format;
use crate::round::Round;

#[cfg(feature = "alloc")]
use crate::format::format_scaled;

/// Alphabetic code and scale. Nothing else.
#[derive(Copy, Clone, Debug, Eq, PartialEq, Hash)]
pub struct Currency<'a> {
    code: &'a str,
    scale: u8,
}

impl<'a> Currency<'a> {
    /// Rejects an empty code, a code longer than 16 bytes, a non-ASCII code,
    /// and a scale above 38.
    pub const fn new(code: &'a str, scale: u8) -> Result<Self, MoneyError> {
        if code.is_empty() || code.len() > 16 || scale > 38 || !is_ascii(code) {
            return Err(MoneyError::InvalidCurrency);
        }
        Ok(Self { code, scale })
    }

    pub const fn code(self) -> &'a str {
        self.code
    }

    /// Decimal places. 2 for USD, 0 for JPY, 3 for BHD.
    pub const fn scale(self) -> u8 {
        self.scale
    }

    /// Forwarding alias of [`Self::scale`].
    pub const fn minor_units(self) -> u8 {
        self.scale
    }

    /// `10^scale` as `i64`. `None` when `scale > 18`.
    pub const fn scale_factor(self) -> Option<i64> {
        if self.scale > 18 {
            return None;
        }
        let mut acc: i64 = 1;
        let mut i = 0;
        while i < self.scale {
            acc *= 10;
            i += 1;
        }
        Some(acc)
    }

    pub const fn major_to_minor(self, major: i64) -> Option<i64> {
        match self.scale_factor() {
            Some(factor) => major.checked_mul(factor),
            None => {
                if major == 0 {
                    Some(0)
                } else {
                    None
                }
            }
        }
    }

    /// Truncating division into major units and a remainder minor part.
    ///
    /// When the scale is above 18, `10^scale` does not fit in `i64`, and every
    /// `i64` minor count is strictly smaller than one major unit, so the major
    /// part is `0`.
    pub const fn split_minor(self, minor: i64) -> (i64, i64) {
        match self.scale_factor() {
            Some(factor) => (minor / factor, minor % factor),
            None => (0, minor),
        }
    }

    /// Parse an amount at this scale. Extra fractional digits are rounded
    /// with `round`. [`Round::Unnecessary`] fails with [`MoneyError::Inexact`]
    /// when a discarded digit is nonzero.
    pub fn parse(&self, amount: &str, round: Round) -> Result<i64, MoneyError> {
        let wide = format::parse_i128(amount, u32::from(self.scale), round)?;
        i64::try_from(wide).map_err(|_| MoneyError::Overflow)
    }

    #[cfg(feature = "alloc")]
    pub fn format_minor(&self, minor: i64) -> alloc::string::String {
        format_scaled(i128::from(minor), u32::from(self.scale))
    }
}

impl Currency<'static> {
    /// ASCII case-insensitive lookup of a [`define_currency!`](crate::define_currency) entry.
    ///
    /// `"usd"` and `"USD"` both return the registered spelling. Two entries
    /// with the same code and different scales are [`MoneyError::ConflictingCurrency`].
    pub fn find(code: &str) -> Result<&'static Currency<'static>, MoneyError> {
        if code.is_empty() {
            return Err(MoneyError::InvalidCurrency);
        }
        let mut found: Option<&'static Currency<'static>> = None;
        for entry in CURRENCY_REGISTRY {
            if !entry.code().eq_ignore_ascii_case(code) {
                continue;
            }
            match found {
                None => found = Some(entry),
                Some(prev) if prev.scale() != entry.scale() => {
                    return Err(MoneyError::ConflictingCurrency);
                }
                Some(_) => {}
            }
        }
        found.ok_or(MoneyError::InvalidCurrency)
    }
}

const fn is_ascii(code: &str) -> bool {
    let bytes = code.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] > 127 {
            return false;
        }
        i += 1;
    }
    true
}

/// Type-level currency. Static markers and [`crate::BrandedCurrency`] both implement this.
///
/// The trait is open so [`define_currency!`](crate::define_currency) can implement
/// it in downstream crates. Prefer the macro.
pub trait CurrencyKind: Copy + Send + Sync {}

/// A marker that carries no runtime data. `INFO` is the description.
pub trait StaticCurrency: CurrencyKind + 'static {
    const INFO: &'static Currency<'static>;
}

#[doc(hidden)]
#[linkme::distributed_slice]
pub static CURRENCY_REGISTRY: [&'static Currency<'static>] = [..];

/// Defines a static currency marker and publishes it for [`Currency::find`].
///
/// ```
/// use karats::{define_currency, Currency, StaticCurrency};
///
/// define_currency!(ExampleAud, "XAU2", 2);
/// assert_eq!(ExampleAud::INFO.scale(), 2);
/// assert_eq!(Currency::find("xau2").unwrap().code(), "XAU2");
/// ```
#[macro_export]
macro_rules! define_currency {
    ($name:ident, $code:literal, $scale:expr) => {
        $crate::paste::paste! {
            #[derive(Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
            pub struct $name;

            impl $crate::CurrencyKind for $name {}

            #[allow(non_upper_case_globals)]
            static [<$name _INFO>]: $crate::Currency<'static> =
                match $crate::Currency::new($code, $scale) {
                    Ok(currency) => currency,
                    Err(_) => panic!("define_currency received an invalid code or scale"),
                };

            impl $crate::StaticCurrency for $name {
                const INFO: &'static $crate::Currency<'static> = &[<$name _INFO>];
            }

            #[$crate::linkme::distributed_slice($crate::CURRENCY_REGISTRY)]
            #[allow(non_upper_case_globals)]
            static [<$name _REG>]: &'static $crate::Currency<'static> = &[<$name _INFO>];
        }
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_rejects_bad_descriptions() {
        assert!(Currency::new("", 2).is_err());
        assert!(Currency::new("ABCDEFGHIJKLMNOPQ", 2).is_err());
        assert!(Currency::new("US€", 2).is_err());
        assert!(Currency::new("USD", 39).is_err());
        assert_eq!(Currency::new("USD", 2).unwrap().minor_units(), 2);
    }

    #[test]
    fn scale_factor_and_split() {
        let usd = Currency::new("USD", 2).unwrap();
        assert_eq!(usd.scale_factor(), Some(100));
        assert_eq!(usd.major_to_minor(19), Some(1900));
        assert_eq!(usd.split_minor(-199), (-1, -99));
        assert_eq!(usd.major_to_minor(i64::MAX), None);
        let fine = Currency::new("FINE", 19).unwrap();
        assert_eq!(fine.scale_factor(), None);
        assert_eq!(fine.split_minor(50), (0, 50));
    }

    #[test]
    fn parses_and_formats() {
        let usd = Currency::new("USD", 2).unwrap();
        assert_eq!(usd.parse("1.005", Round::HalfUp).unwrap(), 101);
        assert_eq!(usd.parse("1.005", Round::HalfEven).unwrap(), 100);
        assert_eq!(usd.format_minor(-199), "-1.99");
        assert!(usd.parse("USD 1.00", Round::Down).is_err());
    }
}
