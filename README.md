# karats

Money where the currency lives in the type, even when it's only known at runtime.

[![crates.io](https://img.shields.io/crates/v/karats.svg)](https://crates.io/crates/karats)
[![docs.rs](https://docs.rs/karats/badge.svg)](https://docs.rs/karats)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)
[![MSRV 1.85](https://img.shields.io/badge/MSRV-1.85-blue.svg)](https://github.com/dsvictor94/karats)

## Install

```toml
[dependencies]
karats = "0.1"
```

The examples below use the default features, `std` and `iso`.

## A price

`Money<Usd>` is an amount of US dollars. `Usd` is a static marker from the ISO 4217 table: the currency code and the scale live on the marker, and the value is a count of minor units (cents). Two amounts add when they share that marker.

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

A 5% discount on an $11.10 book is 55.5 cents. Pass a rounding mode when the result can fall between minor units. `HalfEven` moves a tie to the even minor unit. `HalfDown` moves it toward zero.

```rust
use karats::{Money, Round, Usd};

let book = Money::<Usd>::from_minor(1_110);
let five_percent = book.checked_mul(5, Round::Unnecessary)?;
let discount = five_percent.checked_div(100, Round::HalfEven)?;
```

`discount` is `USD 0.56`. The same division with `Round::HalfDown` is `USD 0.55`.

## Splitting a bill

`split_array` divides an amount into equal parts. The parts sum to the original. Leftover minor units go to the earlier shares.

```rust
use karats::{Money, Usd};

let bill = Money::<Usd>::from_minor(5_000);
let shares = bill.split_array::<3>()?;
```

A $50.00 dinner comes out as `USD 16.67`, `USD 16.67`, and `USD 16.66`.

## A currency code from config

`AnyMoney` keeps the amount next to a `Currency` borrowed from the currency code you read at runtime. `Currency::find` looks that code up in the registry. With `iso`, the registry starts as the ISO 4217 table. An unknown code returns `MoneyError::InvalidCurrency`.

```rust
use karats::{AnyMoney, Currency, Minor};

let code = "EUR";
let currency = *Currency::find(code)?;
let fare = AnyMoney::<Minor<i64>>::from_minor(currency, 2_450);
```

`fare` prints `EUR 24.50`. The default store is `Minor<i64>`, a minor-unit count at the currency's scale. `Fixed` stores an integer at its own scale. `Dec`, behind the `decimal` feature, stores a `rust_decimal::Decimal`.

## Checked at compile time again

`CurrencyGuard` binds that runtime `Currency` to a fresh marker from `make_guard!`. Amounts from the same guard add with `+`, the same way static `Money` does.

```rust
use karats::{Currency, CurrencyGuard};

let currency = *Currency::find("USD")?;
karats::generativity::make_guard!(brand);
let guard = CurrencyGuard::bind(brand, currency);
let coffee = guard.from_minor(350);
let pastry = guard.from_minor(275);
let tab = coffee + pastry;
```

`guard.to_any(tab)` prints `USD 6.25`.

## Features

| Feature | Default | Effect |
|---|---|---|
| `std` | yes | Enables `alloc` |
| `iso` | yes | ISO 4217 markers and the default registry |
| `decimal` | no | The `Dec` store |
| `serde` | no | `{ "currency", "amount" }` for `Money` and `AnyMoney` |

Build with `default-features = false` for `no_std`. MSRV is 1.85.

## License

Licensed under the [MIT license](LICENSE).
