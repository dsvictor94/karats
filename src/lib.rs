//! Typed amounts of money.
//!
//! [`Money<C, M>`](Money) is an amount in currency `C` stored under mode `M`.
//! [`Rounded`] stores whole minor units. [`AnyMoney`] is that amount with the
//! currency chosen at runtime.
//!
//! Currencies known at compile time are declared with [`define_currency`].
//! A runtime [`Currency`] can be bound to typed [`Money`] through [`CurrencyGuard`].
//!
//! A new storage or rounding strategy implements [`Mode`] in its own file.
//! Arithmetic for that mode lives there too, so adding an operation does not
//! change [`Money`].
//!
//! # Example
//!
//! ```
//! use karats::{define_currency, Money, Rounded, StaticCurrency};
//!
//! define_currency!(Usd, "USD", 2);
//!
//! let price = Money::<Usd, Rounded<i32>>::from_minor_units(199);
//! let tax = Money::<Usd, Rounded<i32>>::from_minor_units(16);
//! assert_eq!((price + tax).minor_units(), 215);
//! assert_eq!(Usd::INFO.code(), "USD");
//! ```

mod currency;
mod guard;
mod mode;
mod money;

/// Re-exported so [`define_currency`] can register currencies without making
/// every downstream crate depend on `inventory` directly.
#[doc(hidden)]
pub extern crate inventory;

pub use currency::{
    currency_by_code, registered_currencies, Currency, CurrencyKind, RegisteredCurrency,
    StaticCurrency,
};
pub use guard::{BrandedCurrency, CurrencyGuard, CurrencyMismatch};
pub use mode::{Mode, Rounded};
pub use money::{AnyMoney, Money};
