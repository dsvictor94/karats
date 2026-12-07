# karats

Money where the currency lives in the type, even when it's only known at runtime.

[![crates.io](https://img.shields.io/crates/v/karats.svg)](https://crates.io/crates/karats)
[![docs.rs](https://docs.rs/karats/badge.svg)](https://docs.rs/karats)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)
[![MSRV 1.85](https://img.shields.io/badge/MSRV-1.85-blue.svg)](https://github.com/dsvictor94/karats)

## Why karats

- **Zero-sized markers.** A currency mismatch is a type error. `Money<Usd>` is 8 bytes, the same size as its `i64` count of minor units, and the `Usd` marker is 0 bytes.
- **Runtime currencies stay apart.** `CurrencyGuard` brands a currency known only at runtime. Two brands stay distinct, and moving an amount across them checks the currency code and the scale once.
- **Exact arithmetic.** Checked methods return `MoneyError::Overflow` when the result does not fit the store. `+`, `-`, and an integer `*` panic on that overflow.
- **Overflow only when the result doesn't fit.** An `i64` times an integer overflows when that product does not fit `i64`. A `Decimal` factor is multiplied in a wider integer, so that call overflows when the final value does not fit.
- **You pick the rounding mode.** `Round` is an argument of the operation that can lose precision.
- **The store is the precision.** `Minor` counts the currency's minor units, `Fixed` uses a scale you choose, and `Dec` (feature `decimal`) keeps a floating decimal scale. An exact fraction store is planned.

## Install

```toml
[dependencies]
karats = "0.1"
```

The examples below use the default features, `std` and `iso`, except the `Dec` snippet, which needs `decimal`.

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

## Buyer and seller

A marketplace reads two currency codes at runtime. Each code is branded with its own `CurrencyGuard`, so the buyer's quote and the seller's payout are different types. `+` requires the same brand. EUR and USD both have scale 2, so a rate of 1.08 scales the euro minor-unit count, and `buyer.from_minor` mints the dollars. `try_adopt` is the check that the currency code and the scale already match; it returns `MoneyError::CurrencyMismatch` here.

```rust
use karats::{Currency, CurrencyGuard, MoneyError, Round};

let buyer_currency = *Currency::find("USD")?;
let seller_currency = *Currency::find("EUR")?;

karats::generativity::make_guard!(buyer_brand);
karats::generativity::make_guard!(seller_brand);
let buyer = CurrencyGuard::bind(buyer_brand, buyer_currency);
let seller = CurrencyGuard::bind(seller_brand, seller_currency);

let payout = seller.from_minor(9_200);
let converted = payout
    .checked_mul(108, Round::Unnecessary)?
    .checked_div(100, Round::HalfEven)?;
let settled = buyer.from_minor(converted.raw());
assert_eq!(
    buyer.try_adopt(&seller, payout),
    Err(MoneyError::CurrencyMismatch)
);
```

`seller.to_any(payout)` prints `EUR 92.00`. `buyer.to_any(settled)` prints `USD 99.36`. Adding those two amounts fails to compile:

```rust
// let _ = settled + payout;
```

`Currency::find` reads the registry. With `iso`, that table starts as the ISO 4217 codes. An unknown code returns `MoneyError::InvalidCurrency`. `AnyMoney` carries that `Currency` beside the amount once the value has left the guard.

## Choosing a store

`Money<Usd>` uses `Minor<i64>`: one minor unit per cent. `Fixed` keeps a scale of your choice, finer or coarser than that. Three gallons at $3.455 stay exact at scale 3, and the charge rounds to cents once.

```rust
use karats::{Fixed, Money, Round, Usd};

let per_gallon = Money::<Usd, Fixed<i64, 3>>::parse_amount("3.455", Round::Unnecessary)?;
let fill = per_gallon * 3;
let charge = fill.to_minor_i64(Round::HalfEven)?;
```

`fill` is `USD 10.365`. `charge` is `USD 10.36`. `Round::HalfUp` charges `USD 10.37`.

`Dec` (feature `decimal`) keeps a floating decimal scale through several steps. A $1.25 item with two 10% markups is `1.25 × 1.1 × 1.1`.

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

`exact` is `USD 1.5125`, and `charge` is `USD 1.51`. Rounding to cents after the first markup (`USD 1.38`) and then applying the second 10% charges `USD 1.52`.

## Features

| Feature | Default | Effect |
|---|---|---|
| `std` | yes | Enables `alloc` |
| `iso` | yes | ISO 4217 markers and the default registry |
| `decimal` | no | The `Dec` store and `Decimal` factors |
| `serde` | no | `{ "currency", "amount" }` for `Money` and `AnyMoney` |

Build with `default-features = false` for `no_std`. MSRV is 1.85.

## License

Licensed under the [MIT license](LICENSE).
