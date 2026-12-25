//! `{ "currency": "USD", "amount": "123.50" }`.
//!
//! Requires the `serde` feature (`alloc` is enabled).
//!
//! The amount string keeps the store's scale, including trailing zeros.
//! Integer stores accept an amount string whose fractional length equals the store
//! scale. `Dec` keeps the string's scale when it fits in `rust_decimal`. Persist a
//! branded amount with [`CurrencyGuard::to_any`](crate::CurrencyGuard::to_any) or
//! [`CurrencyGuard::try_into_static`](crate::CurrencyGuard::try_into_static).
//!
//! [`Money`] deserialization matches the `currency` field to [`StaticCurrency::INFO`]
//! (code only; no global lookup). [`AnyMoney`] deserialization resolves the
//! `currency` field with [`Currency::find`].
//!
//! [`Ratio`] serializes as canonical [`Display`](core::fmt::Display) text and
//! deserializes only strings that round-trip that form. Canonical-looking operands
//! whose magnitude does not fit in `i128`/`u128` (for example
//! `"340282366920938463463374607431768211456/1"`) fail with
//! [`MoneyError::Overflow`] (`"money value overflowed"`), not
//! [`MoneyError::InvalidRatio`].

use alloc::string::{String, ToString};

use serde::de::{self, Deserializer};
use serde::ser::{SerializeStruct, Serializer};
use serde::{Deserialize, Serialize};

use crate::any_money::AnyMoney;
use crate::currency::Currency;
use crate::currency::StaticCurrency;
use crate::error::MoneyError;
use crate::money::Money;
use crate::ratio::Ratio;
#[cfg(feature = "decimal")]
use crate::round::Round;
use crate::store::{Fixed, Minor};
use crate::text;

#[cfg(feature = "decimal")]
use crate::store::Dec;
#[cfg(feature = "decimal")]
use rust_decimal::Decimal;

fn money_error<E: de::Error>(err: MoneyError) -> E {
    E::custom(err)
}

fn strict_ratio<E: de::Error>(text: &str) -> Result<Ratio, E> {
    use core::str::FromStr;
    let parsed = Ratio::from_str(text).map_err(money_error)?;
    if text != parsed.to_string() {
        return Err(money_error(MoneyError::InvalidRatio));
    }
    Ok(parsed)
}

struct RatioVisitor;

impl de::Visitor<'_> for RatioVisitor {
    type Value = Ratio;

    fn expecting(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        formatter.write_str("canonical ratio display text")
    }

    fn visit_str<E: de::Error>(self, v: &str) -> Result<Self::Value, E> {
        strict_ratio(v)
    }
}

#[cfg_attr(docsrs, doc(cfg(feature = "serde")))]
impl Serialize for Ratio {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.to_string())
    }
}

#[cfg_attr(docsrs, doc(cfg(feature = "serde")))]
impl<'de> Deserialize<'de> for Ratio {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_str(RatioVisitor)
    }
}

fn emit<S: Serializer>(serializer: S, currency: &str, amount: &str) -> Result<S::Ok, S::Error> {
    let mut state = serializer.serialize_struct("Money", 2)?;
    state.serialize_field("currency", currency)?;
    state.serialize_field("amount", amount)?;
    state.end()
}

#[derive(Deserialize)]
struct Wire {
    currency: String,
    amount: String,
}

fn require_marker_code<C: StaticCurrency, E: de::Error>(code: &str) -> Result<(), E> {
    if code == C::INFO.code() {
        Ok(())
    } else {
        Err(money_error(MoneyError::CurrencyMismatch))
    }
}

fn strict_i64<E: de::Error>(text: &str, scale: u32) -> Result<i64, E> {
    text::parse_strict_i64(text, scale).map_err(money_error)
}

fn strict_i128<E: de::Error>(text: &str, scale: u32) -> Result<i128, E> {
    text::parse_strict_i128(text, scale).map_err(money_error)
}

#[cfg_attr(docsrs, doc(cfg(feature = "serde")))]
impl<C: StaticCurrency> Serialize for Money<C, Minor<i64>> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let amount = self.display_amount().to_string();
        emit(serializer, C::INFO.code(), &amount)
    }
}
#[cfg_attr(docsrs, doc(cfg(feature = "serde")))]
impl<'de, C: StaticCurrency> Deserialize<'de> for Money<C, Minor<i64>> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let wire = Wire::deserialize(deserializer)?;
        require_marker_code::<C, D::Error>(&wire.currency)?;
        let raw = strict_i64::<D::Error>(&wire.amount, u32::from(C::INFO.scale()))?;
        Ok(Money::<C, Minor<i64>>::from_minor(raw))
    }
}

#[cfg_attr(docsrs, doc(cfg(feature = "serde")))]
impl<C: StaticCurrency> Serialize for Money<C, Minor<i128>> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let amount = self.display_amount().to_string();
        emit(serializer, C::INFO.code(), &amount)
    }
}
#[cfg_attr(docsrs, doc(cfg(feature = "serde")))]
impl<'de, C: StaticCurrency> Deserialize<'de> for Money<C, Minor<i128>> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let wire = Wire::deserialize(deserializer)?;
        require_marker_code::<C, D::Error>(&wire.currency)?;
        let raw = strict_i128::<D::Error>(&wire.amount, u32::from(C::INFO.scale()))?;
        Ok(Money::<C, Minor<i128>>::from_raw(raw))
    }
}

#[cfg_attr(docsrs, doc(cfg(feature = "serde")))]
impl<C: StaticCurrency, const SCALE: u8> Serialize for Money<C, Fixed<i64, SCALE>> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let amount = self.display_amount().to_string();
        emit(serializer, C::INFO.code(), &amount)
    }
}
#[cfg_attr(docsrs, doc(cfg(feature = "serde")))]
impl<'de, C: StaticCurrency, const SCALE: u8> Deserialize<'de> for Money<C, Fixed<i64, SCALE>> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let wire = Wire::deserialize(deserializer)?;
        require_marker_code::<C, D::Error>(&wire.currency)?;
        let raw = strict_i64::<D::Error>(&wire.amount, u32::from(SCALE))?;
        Ok(Money::<C, Fixed<i64, SCALE>>::from_raw(raw))
    }
}

#[cfg_attr(docsrs, doc(cfg(feature = "serde")))]
impl<C: StaticCurrency, const SCALE: u8> Serialize for Money<C, Fixed<i128, SCALE>> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let amount = self.display_amount().to_string();
        emit(serializer, C::INFO.code(), &amount)
    }
}
#[cfg_attr(docsrs, doc(cfg(feature = "serde")))]
impl<'de, C: StaticCurrency, const SCALE: u8> Deserialize<'de> for Money<C, Fixed<i128, SCALE>> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let wire = Wire::deserialize(deserializer)?;
        require_marker_code::<C, D::Error>(&wire.currency)?;
        let raw = strict_i128::<D::Error>(&wire.amount, u32::from(SCALE))?;
        Ok(Money::<C, Fixed<i128, SCALE>>::from_raw(raw))
    }
}

#[cfg_attr(docsrs, doc(cfg(feature = "serde")))]
impl Serialize for AnyMoney<'_, Minor<i64>> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let amount = self.display_amount().to_string();
        emit(serializer, self.currency().code(), &amount)
    }
}
#[cfg_attr(docsrs, doc(cfg(feature = "serde")))]
#[allow(clippy::needless_lifetimes)]
impl<'de, 'a> Deserialize<'de> for AnyMoney<'a, Minor<i64>> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let wire = Wire::deserialize(deserializer)?;
        let found = Currency::find(&wire.currency).map_err(money_error)?;
        let raw = strict_i64::<D::Error>(&wire.amount, u32::from(found.scale()))?;
        Ok(AnyMoney::from_raw(*found, raw))
    }
}
#[cfg_attr(docsrs, doc(cfg(feature = "serde")))]
impl Serialize for AnyMoney<'_, Minor<i128>> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let amount = self.display_amount().to_string();
        emit(serializer, self.currency().code(), &amount)
    }
}
#[cfg_attr(docsrs, doc(cfg(feature = "serde")))]
#[allow(clippy::needless_lifetimes)]
impl<'de, 'a> Deserialize<'de> for AnyMoney<'a, Minor<i128>> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let wire = Wire::deserialize(deserializer)?;
        let found = Currency::find(&wire.currency).map_err(money_error)?;
        let raw = strict_i128::<D::Error>(&wire.amount, u32::from(found.scale()))?;
        Ok(AnyMoney::from_raw(*found, raw))
    }
}

#[cfg_attr(docsrs, doc(cfg(feature = "serde")))]
impl<const SCALE: u8> Serialize for AnyMoney<'_, Fixed<i64, SCALE>> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let amount = self.display_amount().to_string();
        emit(serializer, self.currency().code(), &amount)
    }
}
#[cfg_attr(docsrs, doc(cfg(feature = "serde")))]
#[allow(clippy::needless_lifetimes)]
impl<'de, 'a, const SCALE: u8> Deserialize<'de> for AnyMoney<'a, Fixed<i64, SCALE>> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let wire = Wire::deserialize(deserializer)?;
        let found = Currency::find(&wire.currency).map_err(money_error)?;
        let raw = strict_i64::<D::Error>(&wire.amount, u32::from(SCALE))?;
        Ok(AnyMoney::from_raw(*found, raw))
    }
}
#[cfg_attr(docsrs, doc(cfg(feature = "serde")))]
impl<const SCALE: u8> Serialize for AnyMoney<'_, Fixed<i128, SCALE>> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let amount = self.display_amount().to_string();
        emit(serializer, self.currency().code(), &amount)
    }
}
#[cfg_attr(docsrs, doc(cfg(feature = "serde")))]
#[allow(clippy::needless_lifetimes)]
impl<'de, 'a, const SCALE: u8> Deserialize<'de> for AnyMoney<'a, Fixed<i128, SCALE>> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let wire = Wire::deserialize(deserializer)?;
        let found = Currency::find(&wire.currency).map_err(money_error)?;
        let raw = strict_i128::<D::Error>(&wire.amount, u32::from(SCALE))?;
        Ok(AnyMoney::from_raw(*found, raw))
    }
}

#[cfg(feature = "decimal")]
#[cfg_attr(docsrs, doc(cfg(all(feature = "serde", feature = "decimal"))))]
impl<C: StaticCurrency> Serialize for Money<C, Dec> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let amount = self.display_amount().to_string();
        emit(serializer, C::INFO.code(), &amount)
    }
}
#[cfg(feature = "decimal")]
#[cfg_attr(docsrs, doc(cfg(all(feature = "serde", feature = "decimal"))))]
impl<'de, C: StaticCurrency> Deserialize<'de> for Money<C, Dec> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let wire = Wire::deserialize(deserializer)?;
        require_marker_code::<C, D::Error>(&wire.currency)?;
        let dec = parse_decimal(&wire.amount).map_err(money_error)?;
        Ok(Money::from_raw(dec))
    }
}
#[cfg(feature = "decimal")]
#[cfg_attr(docsrs, doc(cfg(all(feature = "serde", feature = "decimal"))))]
impl Serialize for AnyMoney<'_, Dec> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let amount = self.display_amount().to_string();
        emit(serializer, self.currency().code(), &amount)
    }
}
#[cfg(feature = "decimal")]
#[cfg_attr(docsrs, doc(cfg(all(feature = "serde", feature = "decimal"))))]
#[allow(clippy::needless_lifetimes)]
impl<'de, 'a> Deserialize<'de> for AnyMoney<'a, Dec> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let wire = Wire::deserialize(deserializer)?;
        let found = Currency::find(&wire.currency).map_err(money_error)?;
        let dec = parse_decimal(&wire.amount).map_err(money_error)?;
        Ok(AnyMoney::from_raw(*found, dec))
    }
}

#[cfg(feature = "decimal")]
fn parse_decimal(text: &str) -> Result<Decimal, MoneyError> {
    crate::math::dec::parse_decimal_text(text, Round::Unnecessary)
}
