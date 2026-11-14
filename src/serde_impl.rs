//! `{ "currency": "USD", "amount": "123.50" }`.
//!
//! Requires the `serde` feature (`alloc` is enabled).
//!
//! The amount string keeps the store's scale, including trailing zeros.
//! Deserialization does not round: the fractional length must already match.
//! [`crate::BrandedCurrency`] is not a serde type.
//!
//! An unregistered `currency` field fails with [`MoneyError::InvalidCurrency`].
//! A known code at the wrong scale for a typed [`Money`] fails with
//! [`MoneyError::CurrencyMismatch`].

use alloc::string::String;

use serde::de::{self, Deserializer};
use serde::ser::{SerializeStruct, Serializer};
use serde::{Deserialize, Serialize};

use crate::currency::{Currency, StaticCurrency};
use crate::error::MoneyError;
use crate::format::{self, format_scaled};
use crate::money::{AnyMoney, Money};
use crate::store::{Fixed, Minor};
#[cfg(feature = "decimal")]
use crate::wide::fit_i128_u128;

#[cfg(feature = "decimal")]
use crate::store::Dec;
#[cfg(feature = "decimal")]
use rust_decimal::Decimal;

fn money_error<E: de::Error>(err: MoneyError) -> E {
    E::custom(err)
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

fn require_static<C: StaticCurrency, E: de::Error>(found: &Currency<'static>) -> Result<(), E> {
    if found == C::INFO {
        Ok(())
    } else {
        Err(money_error(MoneyError::CurrencyMismatch))
    }
}

fn strict_i64<E: de::Error>(text: &str, scale: u32) -> Result<i64, E> {
    format::parse_strict_i64(text, scale).map_err(money_error)
}

fn strict_i128<E: de::Error>(text: &str, scale: u32) -> Result<i128, E> {
    format::parse_strict_i128(text, scale).map_err(money_error)
}

impl<C: StaticCurrency> Serialize for Money<C, Minor<i64>> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let amount = format_scaled(i128::from(self.minor()), u32::from(C::INFO.scale()));
        emit(serializer, C::INFO.code(), &amount)
    }
}
impl<'de, C: StaticCurrency> Deserialize<'de> for Money<C, Minor<i64>> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let wire = Wire::deserialize(deserializer)?;
        let found = Currency::find(&wire.currency).map_err(money_error)?;
        require_static::<C, D::Error>(found)?;
        let raw = strict_i64::<D::Error>(&wire.amount, u32::from(found.scale()))?;
        Ok(Money::<C, Minor<i64>>::from_minor(raw))
    }
}

impl<C: StaticCurrency> Serialize for Money<C, Minor<i128>> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let amount = format_scaled(self.minor(), u32::from(C::INFO.scale()));
        emit(serializer, C::INFO.code(), &amount)
    }
}
impl<'de, C: StaticCurrency> Deserialize<'de> for Money<C, Minor<i128>> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let wire = Wire::deserialize(deserializer)?;
        let found = Currency::find(&wire.currency).map_err(money_error)?;
        require_static::<C, D::Error>(found)?;
        let raw = strict_i128::<D::Error>(&wire.amount, u32::from(found.scale()))?;
        Ok(Money::<C, Minor<i128>>::from_minor(raw))
    }
}

impl<C: StaticCurrency, const SCALE: u8> Serialize for Money<C, Fixed<i64, SCALE>> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let amount = format_scaled(i128::from(self.fixed()), u32::from(SCALE));
        emit(serializer, C::INFO.code(), &amount)
    }
}
impl<'de, C: StaticCurrency, const SCALE: u8> Deserialize<'de> for Money<C, Fixed<i64, SCALE>> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let wire = Wire::deserialize(deserializer)?;
        let found = Currency::find(&wire.currency).map_err(money_error)?;
        require_static::<C, D::Error>(found)?;
        let raw = strict_i64::<D::Error>(&wire.amount, u32::from(SCALE))?;
        Ok(Money::<C, Fixed<i64, SCALE>>::from_fixed(raw))
    }
}

impl<C: StaticCurrency, const SCALE: u8> Serialize for Money<C, Fixed<i128, SCALE>> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let amount = format_scaled(self.fixed(), u32::from(SCALE));
        emit(serializer, C::INFO.code(), &amount)
    }
}
impl<'de, C: StaticCurrency, const SCALE: u8> Deserialize<'de> for Money<C, Fixed<i128, SCALE>> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let wire = Wire::deserialize(deserializer)?;
        let found = Currency::find(&wire.currency).map_err(money_error)?;
        require_static::<C, D::Error>(found)?;
        let raw = strict_i128::<D::Error>(&wire.amount, u32::from(SCALE))?;
        Ok(Money::<C, Fixed<i128, SCALE>>::from_fixed(raw))
    }
}

impl Serialize for AnyMoney<'_, Minor<i64>> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let amount = format_scaled(i128::from(self.raw()), u32::from(self.currency().scale()));
        emit(serializer, self.currency().code(), &amount)
    }
}
#[allow(clippy::needless_lifetimes)]
impl<'de, 'a> Deserialize<'de> for AnyMoney<'a, Minor<i64>> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let wire = Wire::deserialize(deserializer)?;
        let found = Currency::find(&wire.currency).map_err(money_error)?;
        let raw = strict_i64::<D::Error>(&wire.amount, u32::from(found.scale()))?;
        Ok(AnyMoney::new(*found, raw))
    }
}
impl Serialize for AnyMoney<'_, Minor<i128>> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let amount = format_scaled(self.raw(), u32::from(self.currency().scale()));
        emit(serializer, self.currency().code(), &amount)
    }
}
#[allow(clippy::needless_lifetimes)]
impl<'de, 'a> Deserialize<'de> for AnyMoney<'a, Minor<i128>> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let wire = Wire::deserialize(deserializer)?;
        let found = Currency::find(&wire.currency).map_err(money_error)?;
        let raw = strict_i128::<D::Error>(&wire.amount, u32::from(found.scale()))?;
        Ok(AnyMoney::new(*found, raw))
    }
}

impl<const SCALE: u8> Serialize for AnyMoney<'_, Fixed<i64, SCALE>> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let amount = format_scaled(i128::from(self.raw()), u32::from(SCALE));
        emit(serializer, self.currency().code(), &amount)
    }
}
#[allow(clippy::needless_lifetimes)]
impl<'de, 'a, const SCALE: u8> Deserialize<'de> for AnyMoney<'a, Fixed<i64, SCALE>> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let wire = Wire::deserialize(deserializer)?;
        let found = Currency::find(&wire.currency).map_err(money_error)?;
        let raw = strict_i64::<D::Error>(&wire.amount, u32::from(SCALE))?;
        Ok(AnyMoney::new(*found, raw))
    }
}
impl<const SCALE: u8> Serialize for AnyMoney<'_, Fixed<i128, SCALE>> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let amount = format_scaled(self.raw(), u32::from(SCALE));
        emit(serializer, self.currency().code(), &amount)
    }
}
#[allow(clippy::needless_lifetimes)]
impl<'de, 'a, const SCALE: u8> Deserialize<'de> for AnyMoney<'a, Fixed<i128, SCALE>> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let wire = Wire::deserialize(deserializer)?;
        let found = Currency::find(&wire.currency).map_err(money_error)?;
        let raw = strict_i128::<D::Error>(&wire.amount, u32::from(SCALE))?;
        Ok(AnyMoney::new(*found, raw))
    }
}

#[cfg(feature = "decimal")]
impl<C: StaticCurrency> Serialize for Money<C, Dec> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let dec = self.decimal();
        let amount = format_scaled(dec.mantissa(), dec.scale());
        emit(serializer, C::INFO.code(), &amount)
    }
}
#[cfg(feature = "decimal")]
impl<'de, C: StaticCurrency> Deserialize<'de> for Money<C, Dec> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let wire = Wire::deserialize(deserializer)?;
        let found = Currency::find(&wire.currency).map_err(money_error)?;
        require_static::<C, D::Error>(found)?;
        let dec = parse_decimal(&wire.amount).map_err(money_error)?;
        Ok(Money::from_decimal(dec))
    }
}
#[cfg(feature = "decimal")]
impl Serialize for AnyMoney<'_, Dec> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let dec = self.raw();
        let amount = format_scaled(dec.mantissa(), dec.scale());
        emit(serializer, self.currency().code(), &amount)
    }
}
#[cfg(feature = "decimal")]
#[allow(clippy::needless_lifetimes)]
impl<'de, 'a> Deserialize<'de> for AnyMoney<'a, Dec> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let wire = Wire::deserialize(deserializer)?;
        let found = Currency::find(&wire.currency).map_err(money_error)?;
        let dec = parse_decimal(&wire.amount).map_err(money_error)?;
        Ok(AnyMoney::new(*found, dec))
    }
}

#[cfg(feature = "decimal")]
fn parse_decimal(text: &str) -> Result<Decimal, MoneyError> {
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
    let rest = &text[i..];
    let (int_part, frac_part) = if let Some((int_part, frac_part)) = rest.split_once('.') {
        (int_part, frac_part)
    } else {
        (rest, "")
    };
    if int_part.is_empty()
        || !int_part.bytes().all(|b| b.is_ascii_digit())
        || !frac_part.bytes().all(|b| b.is_ascii_digit())
    {
        return Err(MoneyError::InvalidAmount);
    }
    let mut digits: u128 = 0;
    for b in int_part.bytes().chain(frac_part.bytes()) {
        digits = digits
            .checked_mul(10)
            .and_then(|value| value.checked_add(u128::from(b - b'0')))
            .ok_or(MoneyError::Overflow)?;
    }
    if digits == 0 {
        neg = false;
    }
    let mantissa = fit_i128_u128(neg, digits)?;
    Decimal::try_from_i128_with_scale(mantissa, frac_part.len() as u32)
        .map_err(|_| MoneyError::Overflow)
}
