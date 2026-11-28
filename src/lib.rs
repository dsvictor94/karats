//! Typed money.
//!
//! [`Money<C, R>`](Money) stores only the amount. `C` is a zero-sized currency
//! marker and `R` is the [store](#stores). The value in memory is [`R::Raw`](Store::Raw)
//! (`Money<Usd>` is one `i64`). [`AnyMoney`] is that amount plus a borrowed
//! [`Currency`]. [`CurrencyGuard`] brands a runtime currency so amounts of that
//! brand add like static [`Money`], with the check done once at the boundary.
//!
//! Minimum supported Rust version: **1.85** (edition 2024).
//!
//! For `wasm32-unknown-unknown`, use `default-features = false` and enable the
//! features you need **without** the `registry` feature (`linkme` is unsupported
//! there). `Currency::find` and registry-backed `AnyMoney` parsing/serde are
//! unavailable without `registry`; static [`Money`], [`CurrencyGuard`], and
//! typed serde still work.
//!
//! # Quick start
//!
//! ```
//! use karats::{define_currency, Money, StaticCurrency};
//!
//! define_currency!(Usd, "USD", 2);
//!
//! let price = Money::<Usd>::from_minor(1_999);
//! let line = price * 3i64;
//! assert_eq!(line.raw(), 5_997);
//! assert_eq!(price.to_string(), "USD 19.99");
//! assert_eq!(Usd::INFO.code(), "USD");
//! ```
//!
//! `price * 3` is right-hand scalar multiplication. An unsuffixed `3` infers as
//! `i64` because that is the only integer scalar. The product is exact: it does
//! not take a [`Round`], and it panics when the exact product does not fit.
//!
//! # Flavors
//!
//! The three flavors share checked arithmetic, sign helpers, and (on integer
//! stores) split and allocate. They differ in where the currency lives.
//!
//! ## [`Money<C, R>`](Money)
//!
//! `C: `[`StaticCurrency`] is a marker from [`define_currency`]. The currency
//! is not stored. Adding `Money<Usd>` to `Money<Eur>` does not compile, and
//! neither does adding two different stores. This is the default for a known
//! currency. `Money<Usd>` means `Money<Usd, Minor<i64>>`.
//!
//! ## [`AnyMoney<R>`](AnyMoney)
//!
//! The amount plus a borrowed [`Currency`] (code and scale). Use it for a row
//! that has left a guard, or that has not entered one. There is no `+`:
//! [`AnyMoney::checked_add`] returns [`MoneyError::CurrencyMismatch`] when code
//! or scale differs. [`PartialOrd`] is `None` on a mismatch. There is no [`Ord`].
//!
//! ## [`CurrencyGuard`]
//!
//! `Currency::find` (with `registry`) or [`Currency::new`] supplies the code and scale.
//! [`generativity::make_guard`] mints a lifetime, and [`CurrencyGuard::bind`]
//! ties them together. Amounts are `Money<BrandedCurrency<'id>, R>`. Two
//! `make_guard!` calls are two types, even for the same code.
//! [`CurrencyGuard::try_adopt`] compares code and scale once. After `Ok`, `+`
//! is a type check. A branded amount is not a serde type; persist it with
//! [`CurrencyGuard::to_any`] or [`CurrencyGuard::try_into_static`].
//!
//! # Stores
//!
//! `R` chooses the representation. Stores do not convert inside `+`. Cast with
//! `to_*`, or change a [`Fixed`] scale with [`Money::rescale`].
//!
//! | Store | Raw value | Scale | Use |
//! |---|---|---|---|
//! | [`Minor<i64>`](Minor) | minor-unit count | [`Currency`] scale | Prices. About 92 quadrillion USD dollars before overflow. |
//! | [`Minor<i128>`](Minor) | minor-unit count | [`Currency`] scale | Ledger sums. `from_minor` still takes `i64`; wider counts use [`Money::from_raw`]. |
//! | [`Fixed<i64, SCALE>`](Fixed) or [`Fixed<i128, SCALE>`](Fixed) | integer at `SCALE` | const generic, `0..=15`, independent of the currency | Fuel prices, FX intermediates, tax bases finer or coarser than the cash unit. |
//! | `Dec` | `rust_decimal::Decimal` | inside the decimal (storage, not currency) | Callers who already speak `rust_decimal`. Feature `decimal`. |
//!
//! [`Minor`] and [`Fixed`] are different types even when `SCALE` equals the
//! currency scale. `Dec` is not a scalar. `f64` is not a scalar.
//!
//! # Defining a currency
//!
//! [`define_currency`] builds a zero-sized [`StaticCurrency`] and checks the code
//! and scale at compile time. With the default `registry` feature it also
//! publishes the marker for `Currency::find` when `registry` is enabled.
//!
//! ```
//! use karats::{define_currency, StaticCurrency};
//!
//! define_currency!(ExampleAud, "XAU2", 2);
//! assert_eq!(ExampleAud::INFO.scale(), 2);
//! assert_eq!(ExampleAud::INFO.code(), "XAU2");
//! ```
//!
//! With `registry`, lookup is case-sensitive. Two registrations of the same code
//! at different scales make `Currency::find` return [`MoneyError::ConflictingCurrency`].
//! Scales are `0..=`[`MAX_CURRENCY_SCALE`] (15).
//!
//! The `iso` feature (on by default) defines ISO 4217 markers; with `registry`
//! they are published for `Currency::find`.
//!
//! # Rounding
//!
//! [`Round`] is an argument of the operation that needs it. It is not stored
//! and it is not a type parameter. Names follow `java.math.RoundingMode`, plus
//! two tie directions from moneyphp. [`Round::Unnecessary`] is
//! [`MoneyError::Inexact`] when a discarded digit is nonzero. A trailing zero
//! is not a discarded digit.
//!
//! [`Display`](core::fmt::Display) writes the stored scale. It does not round
//! and it does not change the value.
//!
//! # Checked operations and operators
//!
//! Checked methods return [`MoneyError`]. Operators panic on overflow in every
//! profile, including release. They do not wrap.
//!
//! | Operation | Checked | Operator |
//! |---|---|---|
//! | add, sub, negate | [`Money::checked_add`], [`Money::checked_sub`], [`Money::checked_neg`] | `+`, `-`, unary `-`, and the `+=` / `-=` forms |
//! | scalar multiply | [`Money::checked_mul`] with a [`Round`] | `amount * scalar` and `*=` when [`ExactScaleBy`] holds. Right-hand only. |
//! | scalar divide | [`Money::checked_div`] with a [`Round`] | none. `amount / 2` does not compile. |
//! | remainder | [`Money::checked_rem`] | none. Sign follows the dividend, as with Rust `%`. |
//! | sum | [`Money::try_sum`] for a static marker; [`CurrencyGuard::try_sum`] for a brand | [`Sum`](core::iter::Sum) for static [`Money`] only. Panics like `+`. |
//!
//! [`ExactScaleBy<i64>`](ExactScaleBy) is implemented for every store, so
//! `amount * 3i64` is exact-or-panic. With the `decimal` feature, `Dec` also
//! implements [`ExactScaleBy`] for `rust_decimal::Decimal`. A `Decimal` scalar
//! on [`Minor`] or [`Fixed`] is only [`ScaleBy`]: call `checked_mul` with a
//! [`Round`]. There is no `scalar * amount`.
//!
//! Two amounts do not multiply or divide. Splitting uses [`Money::split_array`]
//! and friends. Parts sum to the original amount. On a tie, the lower index
//! receives the leftover unit.
//!
//! # Parsing and formatting
//!
//! [`Display`](core::fmt::Display) for static [`Money`] and for [`AnyMoney`] is
//! `CODE amount`: one ASCII space, no thousands separator, no symbol.
//! `USD 19.99`, `USD -1.99`, `JPY 500`. [`AmountDisplay`] from
//! [`Money::display_amount`] is the amount without the code.
//!
//! [`Money::parse`] reads that display text and takes a [`Round`].
//! [`Money::parse_amount`] reads the number only. [`FromStr`](core::str::FromStr)
//! for [`Money`] is `parse` with [`Round::Unnecessary`]. [`AnyMoney`]'s
//! [`FromStr`](core::str::FromStr) on [`AnyMoney`] (with `registry`) is
//! `AnyMoney::parse_registered`: the code is resolved with `Currency::find`.
//! A tag that does not match the expected currency is [`MoneyError::CurrencyMismatch`].
//! A missing tag or a bad number is [`MoneyError::InvalidAmount`].
//!
//! # Features
//!
//! The crate is `no_std`. `Display` formatting does not allocate. `ToString`,
//! `split_vec`, and `allocate_vec` need `alloc`.
//!
//! | Feature | Default | Effect |
//! |---|---|---|
//! | `std` | yes | Enables `alloc`. |
//! | `alloc` | via `std` | `String`, `Money::split_vec`, `Money::allocate_vec`. |
//! | `iso` | yes | ISO 4217 markers in the `iso` module. With `registry`, they appear in `Currency::find`. |
//! | `registry` | yes | `Currency::find`, `CURRENCY_REGISTRY`, `AnyMoney::parse_registered`, and `AnyMoney` serde decode. Requires `linkme`. |
//! | `serde` | no | `{ "currency", "amount" }` for static [`Money`] and [`AnyMoney`] (decode needs `registry`). Implies `alloc`. |
//! | `decimal` | no | `Dec` store and `rust_decimal::Decimal` scalars. `rust_decimal` is public in those signatures. |
//!
//! ## Serde
//!
//! With `serde`, the amount is a string so trailing zeros survive. Integer
//! stores accept the string only when the fractional length is exactly the
//! destination scale (`"123.5"` does not decode into scale 2). `Dec` adopts
//! the string's scale. Nothing is rounded. Typed [`Money`] rejects a `currency`
//! field that does not match `C::INFO` with [`MoneyError::CurrencyMismatch`].
//! [`AnyMoney`] decode (with `registry`) resolves the code with `Currency::find`;
//! an unknown code is [`MoneyError::InvalidCurrency`], and two scales for the
//! same code is [`MoneyError::ConflictingCurrency`]. [`BrandedCurrency`] does not
//! implement serde.
//!
//! # What does not compile
//!
//! Two amounts do not multiply or divide. Scalar division is
//! [`Money::checked_div`]. Multiplication is right-hand only.
//!
//! ```compile_fail
//! use karats::{Money, define_currency};
//! define_currency!(Usd, "USD", 2);
//! let price = Money::<Usd>::from_minor(10);
//! let _ = price * price;
//! ```
//!
//! ```compile_fail
//! use karats::{Money, define_currency};
//! define_currency!(Usd, "USD", 2);
//! let price = Money::<Usd>::from_minor(10);
//! let _ = price / price;
//! ```
//!
//! ```compile_fail
//! use karats::{Money, define_currency};
//! define_currency!(Usd, "USD", 2);
//! let price = Money::<Usd>::from_minor(10);
//! let _ = price / 2;
//! ```
//!
//! ```compile_fail
//! use karats::{Money, define_currency};
//! define_currency!(Usd, "USD", 2);
//! let price = Money::<Usd>::from_minor(10);
//! let _ = 3 * price;
//! ```
//!
//! [`AnyMoney`] follows the same rule: `amount * 3`, not `3 * amount`.
//!
//! ```compile_fail
//! use karats::{define_currency, AnyMoney, Minor};
//! define_currency!(Usd, "USD", 2);
//! let price = AnyMoney::<Minor<i64>>::from_minor(*Usd::INFO, 10);
//! let _ = 3 * price;
//! ```
//!
//! Different markers do not add.
//!
//! ```compile_fail
//! use karats::{define_currency, Money};
//! define_currency!(Usd, "USD", 2);
//! define_currency!(Eur, "EUR", 2);
//! let _ = Money::<Usd>::from_minor(1) + Money::<Eur>::from_minor(1);
//! ```
//!
//! Different stores do not add. Cast first.
//!
//! ```compile_fail
//! use karats::{define_currency, Minor, Money};
//! define_currency!(Usd, "USD", 2);
//! let minor = Money::<Usd, Minor<i64>>::from_minor(1);
//! let wide = Money::<Usd, Minor<i128>>::from_minor(1);
//! let _ = minor + wide;
//! ```

#![no_std]
#![warn(missing_docs)]
#![warn(rustdoc::broken_intra_doc_links)]
#![cfg_attr(docsrs, feature(doc_cfg))]

#[cfg(feature = "alloc")]
extern crate alloc;

#[cfg(feature = "std")]
extern crate std;

mod amount_display;
mod currency;

#[doc(hidden)]
/// Sealed currency bound used by [`define_currency`](crate::define_currency).
pub mod currency_sealed {
    /// Not for downstream implementation.
    ///
    /// [`define_currency`](crate::define_currency) markers and
    /// [`BrandedCurrency`](crate::BrandedCurrency) are the implementors.
    pub use crate::currency::sealed::Sealed;
}
mod any_money;
mod error;
mod guard;
mod math;
mod money;
mod round;
mod store;
mod text;

#[cfg(feature = "iso")]
#[cfg_attr(docsrs, doc(cfg(feature = "iso")))]
pub mod iso;

#[cfg(feature = "serde")]
#[cfg_attr(docsrs, doc(cfg(feature = "serde")))]
mod serde_impl;

/// Supported [`generativity`](https://docs.rs/generativity) surface.
///
/// [`make_guard`](crate::generativity::make_guard) mints the brand.
/// [`CurrencyGuard::bind`](crate::CurrencyGuard::bind) consumes it.
pub mod generativity {
    /// Lifetime token consumed by [`CurrencyGuard::bind`](crate::CurrencyGuard::bind).
    ///
    /// Produce one with [`make_guard`].
    /// `Guard::new` forges a brand outside that macro and is not the supported path.
    pub use ::generativity::Guard;
    /// Safe way to mint a unique [`Guard`] for
    /// [`CurrencyGuard::bind`](crate::CurrencyGuard::bind).
    pub use ::generativity::make_guard;
}

#[cfg(feature = "registry")]
#[cfg_attr(docsrs, doc(cfg(feature = "registry")))]
#[doc(hidden)]
/// Re-export so [`define_currency`] can register currencies without a direct `linkme` dependency.
pub use linkme;

pub use amount_display::AmountDisplay;
pub use any_money::AnyMoney;
#[cfg(feature = "registry")]
#[cfg_attr(docsrs, doc(cfg(feature = "registry")))]
#[doc(hidden)]
/// Currencies published by [`define_currency`]. Scanned by `Currency::find`.
pub use currency::CURRENCY_REGISTRY;
pub use currency::{Currency, CurrencyKind, MAX_CURRENCY_SCALE, StaticCurrency};
pub use error::MoneyError;
pub use guard::{BrandedCurrency, CurrencyGuard};
pub use money::Money;
pub use round::Round;
pub use store::{ExactScaleBy, Fixed, Minor, ScaleBy, Store};

#[cfg(feature = "decimal")]
#[cfg_attr(docsrs, doc(cfg(feature = "decimal")))]
pub use store::Dec;

#[cfg(feature = "iso")]
#[cfg_attr(docsrs, doc(cfg(feature = "iso")))]
pub use iso::*;

#[cfg(feature = "decimal")]
#[cfg_attr(docsrs, doc(cfg(feature = "decimal")))]
mod compile_fail_decimal_mul_on_integer {
    //! `Decimal` scalar `*` on integer stores requires [`Money::checked_mul`](crate::Money::checked_mul)
    //! with a [`Round`](crate::Round).
    //!
    //! ```compile_fail
    //! use karats::{Money, Usd};
    //! use rust_decimal::Decimal;
    //! let price = Money::<Usd>::from_minor(10);
    //! let _ = price * Decimal::new(2, 0);
    //! ```
}
