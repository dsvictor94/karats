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

const fn code_char_valid(byte: u8) -> bool {
    byte.is_ascii_alphanumeric()
}

impl<'a> Currency<'a> {
    /// Rejects codes that are not ASCII letters or digits, length outside `1..=16`,
    /// and scales above 38.
    ///
    /// # Errors
    ///
    /// Returns [`MoneyError::InvalidCurrency`] when the code or scale is rejected.
    pub const fn new(code: &'a str, scale: u8) -> Result<Self, MoneyError> {
        if code.is_empty() || code.len() > 16 || scale > 38 || !code.is_ascii() {
            return Err(MoneyError::InvalidCurrency);
        }
        let bytes = code.as_bytes();
        let mut i = 0;
        while i < bytes.len() {
            if !code_char_valid(bytes[i]) {
                return Err(MoneyError::InvalidCurrency);
            }
            i += 1;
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

    /// `10^scale` as `i64`. `None` when `scale > 18`.
    pub const fn scale_factor(self) -> Option<i64> {
        crate::pow10::pow10_i64(self.scale as u32)
    }

    /// Whole major units scaled into minor counts as `i128`.
    ///
    /// # Errors
    ///
    /// Returns [`MoneyError::Overflow`] when the result does not fit in `i128`.
    pub fn major_to_minor_i128(self, major: i64) -> Result<i128, MoneyError> {
        let Some(factor) = crate::pow10::pow10_i128(u32::from(self.scale())) else {
            return if major == 0 {
                Ok(0)
            } else {
                Err(MoneyError::Overflow)
            };
        };
        (major as i128)
            .checked_mul(factor)
            .ok_or(MoneyError::Overflow)
    }

    /// Whole major units as minor counts in `i64`.
    ///
    /// Uses `i64` arithmetic; returns `None` when the scale is above 18
    /// (except `0` major maps to `Some(0)`) or the product overflows. For scales
    /// up to 38, including [`Dec`](crate::Dec) and [`Fixed`](crate::Fixed), use
    /// [`Self::major_to_minor_i128`].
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
    ///
    /// # Errors
    ///
    /// Returns [`MoneyError::InvalidAmount`] for malformed text,
    /// [`MoneyError::Inexact`] when `round` is [`Round::Unnecessary`] and rounding
    /// would discard a nonzero digit, and [`MoneyError::Overflow`] when the result
    /// does not fit.
    pub fn parse(&self, amount: &str, round: Round) -> Result<i64, MoneyError> {
        format::parse_i64(amount, u32::from(self.scale), round)
    }

    /// Parse into a minor count as `i128` at this currency's scale.
    ///
    /// # Errors
    ///
    /// Same as [`Self::parse`].
    pub fn parse_minor_i128(&self, amount: &str, round: Round) -> Result<i128, MoneyError> {
        format::parse_i128(amount, u32::from(self.scale()), round)
    }

    /// Parse into [`Fixed<i64, SCALE>`](crate::Fixed) at scale `SCALE`.
    ///
    /// # Errors
    ///
    /// Same as [`Self::parse`].
    pub fn parse_fixed_i64<const SCALE: u8>(
        &self,
        amount: &str,
        round: Round,
    ) -> Result<i64, MoneyError> {
        format::parse_i64(amount, u32::from(SCALE), round)
    }

    /// Parse into [`Fixed<i128, SCALE>`](crate::Fixed) at scale `SCALE`.
    ///
    /// # Errors
    ///
    /// Same as [`Self::parse`].
    pub fn parse_fixed_i128<const SCALE: u8>(
        &self,
        amount: &str,
        round: Round,
    ) -> Result<i128, MoneyError> {
        format::parse_i128(amount, u32::from(SCALE), round)
    }

    /// Parse into a [`rust_decimal::Decimal`](rust_decimal::Decimal) amount.
    ///
    /// Keeps the exact value while scale ≤ 28 and the coefficient fits in 96 bits.
    /// Otherwise rounds once with `round`.
    ///
    /// # Errors
    ///
    /// Returns [`MoneyError::InvalidAmount`] when the text is malformed,
    /// [`MoneyError::Overflow`] when the integer part overflows or the rounded
    /// value does not fit, and [`MoneyError::Inexact`] under [`Round::Unnecessary`]
    /// when rounding would be required.
    #[cfg(feature = "decimal")]
    #[cfg_attr(docsrs, doc(cfg(feature = "decimal")))]
    pub fn parse_dec(
        &self,
        amount: &str,
        round: Round,
    ) -> Result<rust_decimal::Decimal, MoneyError> {
        let _ = self;
        crate::scalar::parse_decimal_text(amount, round)
    }

    #[cfg(feature = "alloc")]
    #[cfg_attr(docsrs, doc(cfg(feature = "alloc")))]
    pub fn format_minor(&self, minor: i64) -> alloc::string::String {
        format_scaled(i128::from(minor), u32::from(self.scale))
    }
}

impl Currency<'static> {
    /// ASCII case-insensitive lookup of a [`define_currency!`](crate::define_currency) entry.
    ///
    /// Two entries with the same spelling at different scales, or two different
    /// spellings that match case-insensitively, are
    /// [`MoneyError::ConflictingCurrency`].
    ///
    /// # Errors
    ///
    /// Returns [`MoneyError::InvalidCurrency`] when `code` is empty or unknown,
    /// and [`MoneyError::ConflictingCurrency`] on ambiguous registration.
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
                Some(prev) if prev.scale() != entry.scale() || prev.code() != entry.code() => {
                    return Err(MoneyError::ConflictingCurrency);
                }
                Some(_) => {}
            }
        }
        found.ok_or(MoneyError::InvalidCurrency)
    }
}

pub(crate) mod sealed {
    /// Implemented only by [`define_currency!`](crate::define_currency) and
    /// [`crate::BrandedCurrency`].
    #[doc(hidden)]
    pub trait Sealed {}
}

/// Type-level currency. Static markers and [`crate::BrandedCurrency`] both implement this.
///
/// Implement via [`define_currency!`](crate::define_currency) only.
pub trait CurrencyKind: Copy + Send + Sync + sealed::Sealed {}

/// A marker that carries no runtime data. `INFO` is the description.
///
/// Implement via [`define_currency!`](crate::define_currency) only.
pub trait StaticCurrency: CurrencyKind + 'static {
    const INFO: &'static Currency<'static>;
}

#[doc(hidden)]
#[linkme::distributed_slice]
pub static CURRENCY_REGISTRY: [&'static Currency<'static>] = [..];

/// Defines a static currency marker and publishes it for [`Currency::find`].
///
/// When a code is registered once, [`Currency::find`] returns the same
/// `&'static Currency` pointer, at the same address, as the marker's
/// [`StaticCurrency::INFO`] (same as [`core::ptr::eq`] between the two).
///
/// Downstream crates need only depend on `karats`; they must not add a direct
/// `linkme` dependency.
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
    ($(#[$attr:meta])* $name:ident, $code:literal, $scale:expr) => {
        $crate::define_currency!($(#[$attr])* pub $name, $code, $scale);
    };
    ($(#[$attr:meta])* $vis:vis $name:ident, $code:literal, $scale:expr) => {
        $(#[$attr])*
        #[doc = concat!($code, ", scale ", stringify!($scale))]
        #[derive(Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
        $vis struct $name;

        impl $crate::currency_sealed::Sealed for $name {}

        impl $crate::CurrencyKind for $name {}

        impl $crate::StaticCurrency for $name {
            const INFO: &'static $crate::Currency<'static> = {
                static STORAGE: $crate::Currency<'static> =
                    match $crate::Currency::new($code, $scale) {
                        ::core::result::Result::Ok(currency) => currency,
                        ::core::result::Result::Err(_) => {
                            ::core::panic!("define_currency received an invalid code or scale");
                        }
                    };
                &STORAGE
            };
        }

        const _: () = {
            #[$crate::linkme::distributed_slice($crate::CURRENCY_REGISTRY)]
            #[linkme(crate = $crate::linkme)]
            #[allow(non_upper_case_globals)]
            static REG: &'static $crate::Currency<'static> =
                <$name as $crate::StaticCurrency>::INFO;
        };

        impl $name {
            /// This marker's [`Currency`]($crate::Currency) description.
            pub const INFO: &'static $crate::Currency<'static> =
                <Self as $crate::StaticCurrency>::INFO;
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
        assert!(Currency::new("US D", 2).is_err());
        assert!(Currency::new("US$", 2).is_err());
        assert!(Currency::new("USD", 39).is_err());
        assert_eq!(Currency::new("USD", 2).unwrap().scale(), 2);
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
        assert!(usd.parse("USD 1.00", Round::Down).is_err());
        #[cfg(feature = "alloc")]
        assert_eq!(usd.format_minor(-199), "-1.99");
    }
}
