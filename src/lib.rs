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
//! Default features are `std` and `iso`. For `no_std`, including
//! `wasm32-unknown-unknown`, depend with `default-features = false`. With `iso`,
//! [`Currency::find`] uses `iso::ALL` until `set_registry` or `set_registry!`
//! installs another table. Install that table before the first lookup. The first
//! lookup locks the table that is installed.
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
//! `i64` because that is the only integer scalar. The `*` operator takes no [`Round`]
//! and panics when the exact product does not fit.
//!
//! # The three amount types
//!
//! The three flavors share checked arithmetic, sign helpers, and (on integer
//! stores) split and allocate. They differ in where the currency lives.
//!
//! ## [`Money<C, R>`](Money)
//!
//! `C: `[`StaticCurrency`] is a marker from [`define_currency`]. Only
//! [`R::Raw`](Store::Raw) is stored. `+` and `-` require the same marker and the same store (see
//! `compile_fail` examples below). This is the default for a known
//! currency. `Money<Usd>` means `Money<Usd, Minor<i64>>`.
//!
//! ## [`AnyMoney<R>`](AnyMoney)
//!
//! The amount plus a borrowed [`Currency`] (code and scale). Use it for a row
//! that has left a guard, or that has not entered one.
//! [`AnyMoney::checked_add`] returns [`MoneyError::CurrencyMismatch`] when code
//! or scale differs. `partial_cmp` returns `None` when the code or the scale differs.
//!
//! ## [`CurrencyGuard`]
//!
//! [`Currency::find`] looks up a registered code (fallible). [`Currency::new`] builds a
//! code and scale the caller already knows and panics when they are rejected.
//! [`generativity::make_guard`] mints a lifetime, and [`CurrencyGuard::bind`]
//! ties them together. Amounts are `Money<BrandedCurrency<'id>, R>`. Two
//! `make_guard!` calls are two types, even for the same code.
//! [`CurrencyGuard::try_adopt`] compares code and scale once. After `Ok`, `+`
//! is a type check. Persist branded amounts with
//! [`CurrencyGuard::to_any`] or [`CurrencyGuard::try_into_static`] for serde.
//!
//! # Stores
//!
//! `R` chooses the representation. `+` and `-` keep `R`; cast with `to_*`, or
//! change a [`Fixed`] scale with [`Money::rescale`].
//!
//! | Store | Raw value | Scale | Use |
//! |---|---|---|---|
//! | [`Minor<i64>`](Minor) | minor-unit count | [`Currency`] scale | Prices. About 92 quadrillion US dollars before overflow. |
//! | [`Minor<i128>`](Minor) | minor-unit count | [`Currency`] scale | Ledger sums. `from_minor` still takes `i64`; wider counts use [`Money::from_raw`]. |
//! | [`Fixed<i64, SCALE>`](Fixed) or [`Fixed<i128, SCALE>`](Fixed) | integer at `SCALE` | const generic, `0..=15`, independent of the currency | Fuel prices, FX intermediates, tax bases finer or coarser than the cash unit. |
//! | `Dec` | `rust_decimal::Decimal` | inside the decimal (storage, not currency) | Callers who already speak `rust_decimal`. Feature `decimal`. |
//!
//! [`Minor`] and [`Fixed`] are different types even when `SCALE` equals the
//! currency scale. The `*` operator is [`ExactScaleBy`]: `i64` on every store, and
//! `rust_decimal::Decimal` on `Dec` (feature `decimal`). An `f64`, a [`Ratio`], or a
//! `Dec` amount is outside that set. A [`Ratio`] on any store, and a
//! `Decimal` scalar on [`Minor`] or [`Fixed`] (feature `decimal`), go through
//! [`Money::checked_mul`] and [`Money::checked_div`] with a [`Round`].
//!
//! # Defining a currency
//!
//! [`define_currency`] builds a zero-sized [`StaticCurrency`] and checks the code
//! and scale at compile time. Add markers with `set_registry!` or `set_registry`
//! (call `set_registry!` before the first lookup to replace the default
//! `iso::ALL` table when `iso` is enabled).
//!
//! ```
//! use karats::{define_currency, StaticCurrency};
//!
//! define_currency!(ExampleAud, "XAU2", 2);
//! assert_eq!(ExampleAud::INFO.scale(), 2);
//! assert_eq!(ExampleAud::INFO.code(), "XAU2");
//! ```
//!
//! Lookup is case-sensitive. Install paths reject duplicate codes. Scales are
//! `0..=`[`MAX_CURRENCY_SCALE`] (15).
//!
//! The `iso` feature (on by default) supplies `iso::ALL` as the
//! default registry until `set_registry` installs a custom table.
//!
//! # Rounding
//!
//! [`Round`] is an argument of the operation that needs it; amounts carry no
//! rounding mode. Names follow `java.math.RoundingMode`, plus two tie
//! directions from moneyphp. [`Round::Unnecessary`] is [`MoneyError::Inexact`]
//! when a discarded digit is nonzero. A trailing zero counts as exact.
//!
//! [`Display`](core::fmt::Display) prints the stored digits at the stored scale.
//!
//! # Checked operations and operators
//!
//! Checked methods return [`MoneyError`]. Operators panic on overflow in every
//! profile, including release.
//!
//! | Operation | Checked | Operator |
//! |---|---|---|
//! | add, sub, negate | [`Money::checked_add`], [`Money::checked_sub`], [`Money::checked_neg`] | `+`, `-`, unary `-`, and the `+=` / `-=` forms |
//! | scalar multiply | [`Money::checked_mul`] with a [`Round`] | `amount * scalar` and `*=` when [`ExactScaleBy`] holds. Right-hand only. |
//! | scalar divide | [`Money::checked_div`] with a [`Round`] | none. |
//! | remainder | [`Money::checked_rem`] | none. Sign follows the dividend, as with Rust `%`. |
//! | amount ratio | [`Money::checked_ratio`] | none. Dividing two amounts is always explicit (no `Div` between two [`Money`] values). |
//! | sum | [`Money::try_sum`] for a static marker; [`CurrencyGuard::try_sum`] for a brand | [`Sum`](core::iter::Sum) for static [`Money`] only. Panics like `+`. |
//!
//! [`ExactScaleBy<i64>`](ExactScaleBy) is implemented for every store, so
//! `amount * 3i64` is exact-or-panic. With the `decimal` feature, `Dec` also
//! implements [`ExactScaleBy`] for `rust_decimal::Decimal`. A [`Ratio`] scalar is
//! only [`ScaleBy`] on every store. A `Decimal` scalar is only [`ScaleBy`] on
//! [`Minor`] and [`Fixed`]. In those cases call [`Money::checked_mul`] or
//! [`Money::checked_div`] with a [`Round`].
//!
//! Product and quotient take a scalar ([`Money::checked_mul`],
//! [`Money::checked_div`]). [`Money::checked_ratio`] divides two amounts in the
//! same store into a [`Ratio`]. Splitting uses [`Money::split_array`]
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
//! for [`Money`] is `parse` with [`Round::Unnecessary`]. [`FromStr`](core::str::FromStr)
//! for [`AnyMoney`] is `AnyMoney::parse_registered`: the code is resolved with
//! `Currency::find`.
//! A display tag whose currency differs from the expected marker returns
//! [`MoneyError::CurrencyMismatch`].
//! A missing tag or a bad number is [`MoneyError::InvalidAmount`].
//!
//! # Features
//!
//! The crate is `no_std`. [`Display`](core::fmt::Display) writes into the
//! formatter; `ToString`, `split_vec`, and `allocate_vec` need `alloc`.
//!
//! | Feature | Default | Effect |
//! |---|---|---|
//! | `std` | yes | Enables `alloc`. |
//! | `alloc` | via `std` | `String`, `Money::split_vec`, `Money::allocate_vec`. |
//! | `iso` | yes | ISO 4217 List One national/regional markers (155) in `iso` and default `iso::ALL` registry; splice with `set_registry!(..iso::ALL, …)`. |
//! | `serde` | no | `{ "currency", "amount" }` for static [`Money`] and [`AnyMoney`]; canonical [`Ratio`] display text. Implies `alloc`. |
//! | `decimal` | no | `Dec` store and `rust_decimal::Decimal` scalars. `rust_decimal` is public in those signatures. |
//!
//! ## Serde
//!
//! With `serde`, the amount is a string so trailing zeros survive. Integer
//! stores accept the string only when the fractional length is exactly the
//! destination scale (`"123.50"` matches scale 2; `"123.5"` and `"123.500"` are
//! [`MoneyError::InvalidAmount`]). On `Dec`, the
//! amount string keeps its scale only while it fits in `rust_decimal`'s limits
//! (scale at most 28 and a 96-bit coefficient). Past that, exact trailing zeros
//! may be dropped so the coefficient fits; a nonzero digit beyond that limit is
//! [`MoneyError::Inexact`] on strict parse paths when rounding would be required.
//! A `currency` field must match `C::INFO.code()` or deserialization returns
//! [`MoneyError::CurrencyMismatch`]. [`AnyMoney`] decode resolves the code with
//! `Currency::find`; an unknown code is [`MoneyError::InvalidCurrency`]. Serde
//! implementations are on [`Money`] and [`AnyMoney`]. [`Ratio`] serializes as its
//! [`Display`](core::fmt::Display) string (for example `"-3/2"`, `"0/1"`). Deserialize
//! accepts only that canonical form: exactly one `/`, no whitespace or leading `+`,
//! reduced numerator and denominator, and no negative denominator string such as
//! `"3/-2"`. Bare integers, unreduced fractions, and leading zeros are rejected.
//! Operands that overflow `i128`/`u128` (for example
//! `"340282366920938463463374607431768211456/1"`) report
//! [`MoneyError::Overflow`] instead of [`MoneyError::InvalidRatio`].
//!
//! # Compile-fail examples
//!
//! Scalar division is [`Money::checked_div`]. Multiplication is right-hand only
//! (`amount * scalar`).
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
//! ```compile_fail
//! use karats::{define_currency, Money};
//! define_currency!(Usd, "USD", 2);
//! define_currency!(Eur, "EUR", 2);
//! let _ = Money::<Usd>::from_minor(1) + Money::<Eur>::from_minor(1);
//! ```
//!
//! Cast with `to_*` before adding two stores.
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
pub mod __private {
    //! Implementation details for exported macros. Not a stable API.

    use crate::currency::Currency;

    static PLACEHOLDER_STORAGE: Currency<'static> = Currency::new("X", 0);

    /// Array filler until `set_registry!` overwrites every slot.
    pub const PLACEHOLDER: &Currency<'static> = &PLACEHOLDER_STORAGE;

    /// Const-equality for ASCII registry tables (`assert_table_unique`, macros).
    #[must_use]
    pub const fn const_eq_str(a: &str, b: &str) -> bool {
        if a.len() != b.len() {
            return false;
        }
        let ab = a.as_bytes();
        let bb = b.as_bytes();
        let mut i = 0;
        while i < ab.len() {
            if ab[i] != bb[i] {
                return false;
            }
            i += 1;
        }
        true
    }
}
mod any_money;
mod error;
mod guard;
mod math;
mod money;
mod ratio;
pub mod registry;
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
    /// Mint the brand with [`make_guard`]. [`Guard::new`](crate::generativity::Guard::new)
    /// forges a lifetime outside that macro.
    pub use ::generativity::Guard;
    /// Mints a unique [`Guard`] for
    /// [`CurrencyGuard::bind`](crate::CurrencyGuard::bind).
    pub use ::generativity::make_guard;
}

pub use amount_display::AmountDisplay;
pub use any_money::AnyMoney;
pub use currency::{Currency, CurrencyKind, MAX_CURRENCY_SCALE, StaticCurrency};
pub use error::MoneyError;
pub use guard::{BrandedCurrency, CurrencyGuard};
pub use money::Money;
pub use ratio::Ratio;
#[cfg(target_has_atomic = "ptr")]
pub use registry::set_registry;
pub use registry::set_registry_unchecked;
pub use round::Round;
pub use store::{CoreArithmetic, ExactScaleBy, Fixed, Minor, ScaleBy, SplitAllocate, Store};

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

mod compile_fail_ratio_mul_on_integer {
    //! [`Ratio`](crate::Ratio) scalar `*` on integer stores requires [`Money::checked_mul`](crate::Money::checked_mul)
    //! with a [`Round`](crate::Round); there is no [`ExactScaleBy<Ratio>`](crate::ExactScaleBy).
    //!
    //! ```compile_fail
    //! use karats::{Money, Ratio, define_currency};
    //! define_currency!(Usd, "USD", 2);
    //! let price = Money::<Usd>::from_minor(10);
    //! let _ = price * Ratio::ONE;
    //! ```
}

#[cfg(feature = "decimal")]
#[cfg_attr(docsrs, doc(cfg(feature = "decimal")))]
mod compile_fail_ratio_mul_on_dec {
    //! [`Ratio`](crate::Ratio) is [`ScaleBy`](crate::ScaleBy) only on `Dec`; there is no
    //! [`ExactScaleBy<Ratio>`](crate::ExactScaleBy).
    //!
    //! ```compile_fail
    //! use karats::{Dec, Money, Ratio, Usd};
    //! use rust_decimal::Decimal;
    //! let price = Money::<Usd, Dec>::from_raw(Decimal::ONE);
    //! let _ = price * Ratio::ONE;
    //! ```
}
