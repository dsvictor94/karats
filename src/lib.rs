//! Typed amounts of money.
//!
//! [`Money<C, R>`](Money) stores only the amount. The currency `C` is a
//! zero-sized marker, either a [`StaticCurrency`] declared with
//! [`define_currency`] or a [`BrandedCurrency`] minted by [`CurrencyGuard`].
//! [`AnyMoney`] is the same amount plus a borrowed [`Currency`].
//!
//! # Features
//!
//! `default = ["std", "iso"]`. `iso` registers every ISO marker in one
//! process-wide registry, so a dependency that defines the same code at another
//! scale makes [`Currency::find`] fail with [`MoneyError::ConflictingCurrency`]
//! for the whole binary. The `decimal` feature adds the `Dec` store (`rust_decimal` is a
//! public dependency for `Decimal` in signatures). `serde` implies `alloc` and
//! serializes `{ "currency", "amount" }`; unregistered codes deserialize as
//! [`MoneyError::InvalidCurrency`] for [`AnyMoney`].
//!
//! # Example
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
//! Two amounts do not multiply or divide. `*` is right-hand scalar multiplication
//! by `i64` (`price * 3`), when the store implements [`ExactScaleBy<i64>`].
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
//! use karats::{AnyMoney, Minor, Usd};
//! let price = AnyMoney::<Minor<i64>>::from_minor(*Usd::INFO, 10);
//! let _ = 3 * price;
//! ```

#![no_std]
#![cfg_attr(docsrs, feature(doc_cfg))]

#[cfg(feature = "alloc")]
extern crate alloc;

#[cfg(feature = "std")]
extern crate std;

mod amount_display;
mod currency;

#[doc(hidden)]
pub mod currency_sealed {
    pub use crate::currency::sealed::Sealed;
}
mod error;
mod any_money;
mod guard;
mod math;
mod text;
mod money;
mod round;
mod store;

#[cfg(feature = "iso")]
pub mod iso;

#[cfg(feature = "serde")]
mod serde_impl;

/// Supported [`generativity`](https://docs.rs/generativity) surface.
pub mod generativity {
    pub use ::generativity::Guard;
    /// Safe way to mint a unique [`generativity::Guard`] for
    /// [`CurrencyGuard::bind`](crate::CurrencyGuard::bind).
    pub use ::generativity::make_guard;
}

#[doc(hidden)]
pub use linkme;

#[doc(hidden)]
pub use currency::CURRENCY_REGISTRY;
pub use currency::{Currency, CurrencyKind, StaticCurrency, MAX_CURRENCY_SCALE};
pub use amount_display::AmountDisplay;
pub use error::MoneyError;
pub use guard::{BrandedCurrency, CurrencyGuard};
pub use any_money::AnyMoney;
pub use money::Money;
pub use round::Round;
pub use store::{ExactScaleBy, Fixed, Minor, ScaleBy, Store};

#[cfg(feature = "decimal")]
#[cfg_attr(docsrs, doc(cfg(feature = "decimal")))]
pub use store::Dec;

#[cfg(feature = "iso")]
pub use iso::*;

#[cfg(feature = "decimal")]
#[cfg_attr(docsrs, doc(cfg(feature = "decimal")))]
mod compile_fail_decimal_mul_on_integer {
    //! `Decimal` scalar `*` on integer stores requires `checked_mul` with a [`Round`].
    //!
    //! ```compile_fail
    //! use karats::{Money, Usd};
    //! use rust_decimal::Decimal;
    //! fn main() {
    //!     let price = Money::<Usd>::from_minor(10);
    //!     let _ = price * Decimal::new(2, 0);
    //! }
    //! ```
}
