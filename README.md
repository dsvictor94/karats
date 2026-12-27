# karats

Money where the currency lives in the type, even when it's only known at runtime.

[![crates.io](https://img.shields.io/crates/v/karats.svg)](https://crates.io/crates/karats)
[![docs.rs](https://docs.rs/karats/badge.svg)](https://docs.rs/karats)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)
[![MSRV 1.85](https://img.shields.io/badge/MSRV-1.85-blue.svg)](https://github.com/dsvictor94/karats)

## Why karats

- **Zero-sized markers.** A currency mismatch is a type error. `Money<Usd>` is 8 bytes, the same size as its `i64` count of minor units, and the `Usd` marker is 0 bytes.
- **Runtime currencies stay apart.** `CurrencyGuard` brands a currency known only at runtime. Two brands stay distinct, and moving an amount across them checks the currency code and the scale once.
- **Exact arithmetic.** Checked methods return `MoneyError::Overflow` when the result does not fit the store. `+`, `-`, and `*` panic on that overflow.
- **You pick the rounding mode.** `Round` is an argument of each operation that can lose precision.
- **The store is the precision.** `Minor` counts the currency's minor units, `Fixed` uses a scale you choose, and `Dec` (feature `decimal`) stores a `rust_decimal::Decimal` whose scale follows the value.

## Install

```toml
[dependencies]
karats = "0.1"
```

The examples below use the default features, `std` and `iso`. The `Dec` snippet needs feature `decimal` and a direct `rust_decimal` dependency. Snippets that use `?` belong in a function that returns `Result<(), karats::MoneyError>`.

## A price

`Money<Usd>` is an amount of US dollars. `Usd` is a static marker from the ISO 4217 table: the currency code and the scale live on the marker, and the value is a count of minor units. Two amounts add when they share that marker.

```rust
use karats::{Eur, Money, Usd};

let book = Money::<Usd>::from_minor(1_999);
let shipping = Money::<Usd>::from_minor(450);
let total = book + shipping;
let euro = Money::<Eur>::from_minor(1_850);
```

`total` prints `USD 24.49`. `euro` prints `EUR 18.50`. Adding them fails to compile, because the markers differ:

```rust
// let _mixed = book + euro;
```

## Rounding

A 5% discount on an $11.10 book is 55.5 cents. The caller passes the rounding mode. `HalfEven` moves a tie to the even minor unit. `HalfDown` moves it toward zero.

```rust
use karats::{Money, Ratio, Round, Usd};

let book = Money::<Usd>::from_minor(1_110);
let discount = book.checked_mul(Ratio::percent(5), Round::HalfEven)?;
```

`discount` is `USD 0.56`. The same multiplication with `Round::HalfDown` is `USD 0.55`.

To turn one amount into a share of another in the same store, `checked_ratio` returns an exact reduced `Ratio` (there is no `/` between two money values). The same type rounds out to scalars with `to_i64`, `to_i128`, `to_f64`, and `to_decimal` (feature `decimal`), using the same `Round` modes.

## Splitting a bill

`split_array` divides an amount into equal parts. The parts sum to the original. Leftover minor units go to the earlier shares.

```rust
use karats::{Money, Usd};

let bill = Money::<Usd>::from_minor(5_000);
let shares = bill.split_array::<3>()?;
```

A $50.00 dinner comes out as `USD 16.67`, `USD 16.67`, and `USD 16.66`.

## Buyer and seller

A marketplace reads two currency codes at runtime and brands each one. The buyer's quote and the seller's payout stay different types. `try_adopt` compares the currency code and the scale once and returns `MoneyError::CurrencyMismatch` here. `quote + payout` fails to compile.

```rust
use karats::{Currency, CurrencyGuard, MoneyError};

let buyer_currency = *Currency::find("USD")?;
let seller_currency = *Currency::find("EUR")?;

karats::generativity::make_guard!(buyer_brand);
karats::generativity::make_guard!(seller_brand);
let buyer = CurrencyGuard::bind(buyer_brand, buyer_currency);
let seller = CurrencyGuard::bind(seller_brand, seller_currency);

let quote = buyer.from_minor(10_000);
let payout = seller.from_minor(9_200);
assert_eq!(
    buyer.try_adopt(&seller, payout),
    Err(MoneyError::CurrencyMismatch)
);
```

`buyer.to_any(quote)` prints `USD 100.00`. `seller.to_any(payout)` prints `EUR 92.00`.

## Choosing a store

`Money<Usd>` uses `Minor<i64>`: one minor unit per cent. `Fixed` keeps a scale you choose. Three gallons at $3.455 stay exact at scale 3, and the charge rounds to cents once.

```rust
use karats::{Fixed, Money, Round, Usd};

let per_gallon = Money::<Usd, Fixed<i64, 3>>::parse_amount("3.455", Round::Unnecessary)?;
let fill = per_gallon * 3;
let charge = fill.to_minor_i64(Round::HalfEven)?;
```

`fill` is `USD 10.365`. `charge` is `USD 10.36`. `Round::HalfUp` charges `USD 10.37`.

`Dec` (feature `decimal`) stores a `rust_decimal::Decimal` whose scale follows the value, so a multi-step product keeps the digits it needs. A $1.25 item with two 10% markups is `1.25 × 1.1 × 1.1`.

```toml
[dependencies]
karats = { version = "0.1", features = ["decimal"] }
rust_decimal = "1"
```

```rust
use karats::{Dec, Money, Round, Usd};
use rust_decimal::Decimal;

let price = Money::<Usd, Dec>::parse_amount("1.25", Round::Unnecessary)?;
let rate = Decimal::new(11, 1);
let exact = price
    .checked_mul(rate, Round::Unnecessary)?
    .checked_mul(rate, Round::Unnecessary)?;
let charge = exact.to_minor_i64(Round::HalfEven)?;
```

`exact` is `USD 1.5125`, and `charge` is `USD 1.51`. Round to cents with `HalfEven` after the first markup (`USD 1.38`), apply the second 10%, and round to cents again: `USD 1.52`.

## Features

| Feature | Default | Effect |
|---|---|---|
| `std` | yes | Enables `alloc` |
| `alloc` | via `std` | `String`, `split_vec`, `allocate_vec` |
| `iso` | yes | ISO 4217 markers and the default registry |
| `decimal` | no | The `Dec` store and `Decimal` scalars |
| `serde` | no | `{ "currency", "amount" }` for `Money` and `AnyMoney`; canonical `Ratio` display text (for example `"3/2"`) |

`no_std` is `default-features = false`. For the ISO markers and `String` without `std`: `default-features = false, features = ["alloc", "iso"]`. MSRV is 1.85.

## License

Licensed under the [MIT license](LICENSE).
