//! Alphabetic code and scale. A static marker stores this as [`StaticCurrency::INFO`]
//! and [`Money`](crate::Money) does not.

use crate::error::MoneyError;
use crate::round::Round;
use crate::text as format;

/// Largest supported currency scale. Scales fit in four bits (`0..=15`).
pub const MAX_CURRENCY_SCALE: u8 = 15;

/// Alphabetic code and scale. Nothing else.
///
/// No numeric ISO code and no symbol. The code is borrowed, so a static marker
/// holds `Currency<'static>` and a runtime code borrows the input. [`Money`](crate::Money)
/// does not store a [`Currency`]. [`AnyMoney`](crate::AnyMoney) and
/// [`CurrencyGuard`](crate::CurrencyGuard) do.
///
/// # Examples
///
/// ```
/// use karats::{Currency, MoneyError};
///
/// assert!(Currency::new("", 2).is_err());
/// assert!(Currency::new("US$", 2).is_err());
/// assert_eq!(Currency::new("USD", 16), Err(MoneyError::InvalidCurrency));
/// assert_eq!(Currency::new("USD", 2).unwrap().scale(), 2);
/// ```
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
    /// and scales above [`MAX_CURRENCY_SCALE`].
    ///
    /// # Errors
    ///
    /// Returns [`MoneyError::InvalidCurrency`] when the code or scale is rejected.
    pub const fn new(code: &'a str, scale: u8) -> Result<Self, MoneyError> {
        if code.is_empty() || code.len() > 16 || scale > MAX_CURRENCY_SCALE || !code.is_ascii() {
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

    /// Alphabetic code, borrowed from the input that built this value.
    pub fn code(self) -> &'a str {
        self.code
    }

    /// Decimal places. 2 for USD, 0 for JPY, 3 for BHD.
    pub fn scale(self) -> u8 {
        self.scale
    }

    /// `10^scale` as `i64`. `None` only when `scale` is out of range for [`Self::new`].
    pub(crate) const fn scale_factor(self) -> Option<i64> {
        crate::math::pow10::pow10_i64(self.scale as u32)
    }

    /// Whole major units as minor counts in `i64`.
    ///
    /// Returns `None` when the product overflows `i64`.
    pub(crate) const fn major_to_minor(self, major: i64) -> Option<i64> {
        match self.scale_factor() {
            Some(factor) => major.checked_mul(factor),
            None => None,
        }
    }

    /// Truncating division into major units and a remainder minor part.
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) const fn split_minor(self, minor: i64) -> (i64, i64) {
        let factor = self.scale_factor().expect("currency scale fits in i64");
        (minor / factor, minor % factor)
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
    pub(crate) fn parse(&self, amount: &str, round: Round) -> Result<i64, MoneyError> {
        format::parse_i64(amount, u32::from(self.scale), round)
    }

    /// Parse into a minor count as `i128` at this currency's scale.
    ///
    /// # Errors
    ///
    /// Same as [`Self::parse`].
    pub(crate) fn parse_minor_i128(&self, amount: &str, round: Round) -> Result<i128, MoneyError> {
        format::parse_i128(amount, u32::from(self.scale()), round)
    }

    /// Parse into [`Fixed<i64, SCALE>`](crate::Fixed) at scale `SCALE`.
    ///
    /// # Errors
    ///
    /// Same as [`Self::parse`].
    pub(crate) fn parse_fixed_i64<const SCALE: u8>(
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
    pub(crate) fn parse_fixed_i128<const SCALE: u8>(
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
    pub(crate) fn parse_dec(
        &self,
        amount: &str,
        round: Round,
    ) -> Result<rust_decimal::Decimal, MoneyError> {
        let _ = self;
        crate::math::dec::parse_decimal_text(amount, round)
    }
}

#[cfg(feature = "registry")]
#[cfg_attr(docsrs, doc(cfg(feature = "registry")))]
impl Currency<'static> {
    /// Case-sensitive lookup of a [`define_currency`](crate::define_currency) entry.
    ///
    /// The match is the registered spelling (`"USD"`, not `"usd"`). Two entries
    /// with the same code and the same scale are interchangeable. Two entries
    /// with the same code and different scales are an error. `find` does not
    /// pick one.
    ///
    /// # Errors
    ///
    /// Returns [`MoneyError::InvalidCurrency`] when `code` is empty or unknown,
    /// and [`MoneyError::ConflictingCurrency`] when the code is registered at
    /// two scales.
    ///
    /// # Examples
    ///
    /// ```
    /// use karats::{define_currency, Currency, MoneyError};
    ///
    /// define_currency!(DocUsd, "DOCUSD", 2);
    /// define_currency!(DocUsdFine, "DOCUSD", 4);
    /// assert_eq!(Currency::find("DOCUSD"), Err(MoneyError::ConflictingCurrency));
    /// assert_eq!(Currency::find("docusd"), Err(MoneyError::InvalidCurrency));
    /// assert_eq!(Currency::find(""), Err(MoneyError::InvalidCurrency));
    /// ```
    pub fn find(code: &str) -> Result<&'static Currency<'static>, MoneyError> {
        if code.is_empty() {
            return Err(MoneyError::InvalidCurrency);
        }
        let mut found: Option<&'static Currency<'static>> = None;
        for &entry in crate::CURRENCY_REGISTRY {
            if entry.code() == code {
                match found {
                    None => found = Some(entry),
                    Some(prev) if prev != entry => {
                        return Err(MoneyError::ConflictingCurrency);
                    }
                    Some(_) => {}
                }
            }
        }
        found.ok_or(MoneyError::InvalidCurrency)
    }
}

pub(crate) mod sealed {
    /// Sealed supertrait of [`crate::CurrencyKind`].
    ///
    /// Implemented by [`define_currency`](crate::define_currency) markers and
    /// [`BrandedCurrency`](crate::BrandedCurrency). Downstream crates cannot
    /// implement it.
    pub trait Sealed {}
}

/// Kind of currency marker carried by [`Money`](crate::Money).
///
/// Sealed. Implemented by [`define_currency`](crate::define_currency) markers and
/// by [`BrandedCurrency`](crate::BrandedCurrency). Downstream crates cannot
/// implement it.
pub trait CurrencyKind: sealed::Sealed {}

/// Currency description for a zero-sized marker type.
///
/// Sealed, because it requires [`CurrencyKind`]. The only implementors are
/// [`define_currency`](crate::define_currency) markers. [`BrandedCurrency`](crate::BrandedCurrency)
/// is a [`CurrencyKind`] and not a [`StaticCurrency`]: it has no [`INFO`](Self::INFO).
pub trait StaticCurrency: CurrencyKind + 'static {
    /// Code and scale for this marker. One address per registration.
    const INFO: &'static Currency<'static>;
}

/// Registered [`define_currency!`] entries, collected at link time when the
/// `registry` feature is enabled.
#[cfg(feature = "registry")]
#[cfg_attr(docsrs, doc(cfg(feature = "registry")))]
#[doc(hidden)]
#[linkme::distributed_slice]
pub static CURRENCY_REGISTRY: [&'static Currency<'static>] = [..];

#[cfg(feature = "registry")]
#[doc(hidden)]
#[macro_export]
macro_rules! __define_currency_register {
    ($name:ident) => {
        const _: () = {
            #[$crate::linkme::distributed_slice($crate::CURRENCY_REGISTRY)]
            #[linkme(crate = $crate::linkme)]
            #[allow(non_upper_case_globals)]
            static REG: &'static $crate::Currency<'static> =
                <$name as $crate::StaticCurrency>::INFO;
        };
    };
}

#[cfg(not(feature = "registry"))]
#[doc(hidden)]
#[macro_export]
macro_rules! __define_currency_register {
    ($name:ident) => {};
}

/// Defines a static currency marker. With the default `registry` feature, the
/// marker is also published for `Currency::find` when `registry` is enabled.
///
/// Downstream crates need only depend on `karats`; they must not add a direct
/// `linkme` dependency. A scale above [`MAX_CURRENCY_SCALE`], an empty code, or
/// a code that is not 1 to 16 ASCII letters or digits fails to compile.
///
/// ```
/// use karats::{define_currency, StaticCurrency};
///
/// define_currency!(ExampleAud, "XAU2", 2);
/// assert_eq!(ExampleAud::INFO.scale(), 2);
/// assert_eq!(ExampleAud::INFO.code(), "XAU2");
/// ```
///
/// ```compile_fail
/// use karats::define_currency;
/// define_currency!(Bad, "BAD", 16);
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

        $crate::__define_currency_register!($name);

        impl $name {
            /// This marker's [`Currency`]($crate::Currency) description.
            #[allow(dead_code)]
            pub const INFO: &'static $crate::Currency<'static> =
                <Self as $crate::StaticCurrency>::INFO;
        }
    };
}

#[cfg(all(test, not(feature = "registry")))]
mod without_registry {
    use crate::define_currency;

    define_currency!(NoRegTest, "NOREG", 2);

    #[test]
    fn define_currency_sets_info_without_registry() {
        assert_eq!(NoRegTest::INFO.code(), "NOREG");
        assert_eq!(NoRegTest::INFO.scale(), 2);
    }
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
        assert!(Currency::new("USD", 16).is_err());
        assert_eq!(
            Currency::new("USD", MAX_CURRENCY_SCALE).unwrap().scale(),
            15
        );
        assert_eq!(Currency::new("USD", 2).unwrap().scale(), 2);
    }

    #[test]
    fn scale_factor_and_split() {
        let usd = Currency::new("USD", 2).unwrap();
        assert_eq!(usd.scale_factor(), Some(100));
        assert_eq!(usd.major_to_minor(19), Some(1900));
        assert_eq!(usd.split_minor(-199), (-1, -99));
        assert_eq!(usd.major_to_minor(i64::MAX), None);
        let fine = Currency::new("FINE", 15).unwrap();
        assert_eq!(fine.scale_factor(), Some(1_000_000_000_000_000));
        assert_eq!(fine.split_minor(50), (0, 50));
    }

    #[test]
    fn parses_and_formats() {
        let usd = Currency::new("USD", 2).unwrap();
        assert_eq!(usd.parse("1.005", Round::HalfUp).unwrap(), 101);
        assert_eq!(usd.parse("1.005", Round::HalfEven).unwrap(), 100);
        assert!(usd.parse("USD 1.00", Round::Down).is_err());
        #[cfg(feature = "alloc")]
        {
            use alloc::string::ToString;

            use crate::any_money::AnyMoney;
            use crate::store::Minor;

            assert_eq!(
                AnyMoney::<Minor<i64>>::from_minor(usd, -199)
                    .display_amount()
                    .to_string(),
                "-1.99"
            );
        }
    }
}
