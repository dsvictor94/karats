//! Typed amounts of money.
//!
//! [`Money<C, R>`](Money) stores only the amount. The currency `C` is a
//! zero-sized marker, either a [`StaticCurrency`] declared with
//! [`define_currency`] or a [`BrandedCurrency`] minted by [`CurrencyGuard`].
//! [`AnyMoney`] is the same amount plus a borrowed [`Currency`].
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
//! assert_eq!(line.minor(), 5_997);
//! assert_eq!(price.to_string(), "USD 19.99");
//! assert_eq!(Usd::INFO.code(), "USD");
//! ```
//!
//! With the `rational` feature, [`num_rational::Ratio`] rates and the [`Dense`]
//! store are available (same shape as `decimal` / [`Dec`](store::Dec)):
//!
//! ```
//! # #[cfg(feature = "rational")]
//! # {
//! use karats::{define_currency, ratio, Dense, Money, Round};
//!
//! define_currency!(Usd, "USD", 2);
//!
//! let line = Money::<Usd>::from_minor(5_997);
//! let tax = line
//!     .checked_mul(ratio(875, 10_000).unwrap(), Round::HalfUp)
//!     .unwrap();
//! assert_eq!(line.checked_add(tax).unwrap().minor(), 6_522);
//! let _dense = Money::<Usd, Dense<i128>>::from_ratio(ratio(1, 2).unwrap());
//! # }
//! ```
//!
//! Two amounts do not multiply. `*` is scalar multiplication.
//!
//! ```compile_fail
//! use karats::{Money, Usd};
//! let price = Money::<Usd>::from_minor(10);
//! let _ = price * price;
//! ```

#![no_std]

#[cfg(feature = "alloc")]
extern crate alloc;

#[cfg(feature = "std")]
extern crate std;

mod cast;
mod currency;
mod error;
mod format;
mod guard;
mod money;
mod pow10;
mod round;
mod scalar;
mod split;
mod store;
mod wide;

#[cfg(feature = "iso")]
mod iso;

#[cfg(feature = "serde")]
mod serde_impl;

#[doc(hidden)]
pub use linkme;
#[doc(hidden)]
pub use paste;

pub use generativity;

#[doc(hidden)]
pub use currency::CURRENCY_REGISTRY;
pub use currency::{Currency, CurrencyKind, StaticCurrency};
pub use error::MoneyError;
pub use guard::{BrandedCurrency, CurrencyGuard};
pub use money::{AnyMoney, Money};
pub use round::Round;
pub use scalar::ScalarFor;
pub use store::{Fixed, Minor, Store};

#[cfg(feature = "rational")]
pub use store::{Dense, ratio};

#[cfg(feature = "decimal")]
pub use store::Dec;

#[cfg(feature = "iso")]
pub use iso::*;
