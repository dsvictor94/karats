# karats

Money where the currency lives in the type, even when it's only known at runtime.

[![crates.io](https://img.shields.io/crates/v/karats.svg)](https://crates.io/crates/karats)
[![docs.rs](https://docs.rs/karats/badge.svg)](https://docs.rs/karats)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)
[![MSRV 1.85](https://img.shields.io/badge/MSRV-1.85-blue.svg)](https://github.com/dsvictor94/karats)

A price is an amount plus a currency. karats puts the currency code and the scale on a marker, and stores the amount in the store you pick. Same static marker means `+` is a type check. A currency that shows up at runtime rides along on `AnyMoney`, and `CurrencyGuard` brands it so the rest of that scope type-checks too.

## Install

```toml
[dependencies]
karats = "0.1"
```

Default features are `std` and `iso`. MSRV is 1.85.

## Static marker

`Money<C>` is `Money<C, Minor<i64>>`: an `i64` count of minor units at the marker's scale. The `iso` feature (on by default) provides the ISO 4217 List One national and regional markers, including `Usd` at scale 2.

```rust
use karats::{Money, Usd};

let price = Money::<Usd>::from_minor(1_999);
let line = price * 3;
assert_eq!(line.raw(), 5_997);
assert_eq!(line.to_string(), "USD 59.97");
```

`price * 3` multiplies on the right by an `i64`. The operator keeps an exact product and panics when that product does not fit in the store. When the product may need a rounding mode, call `checked_mul`.

`define_currency!` builds a static marker and checks the currency code and the scale at compile time. Scales run from 0 through 15 (`MAX_CURRENCY_SCALE`).

```rust
use karats::{Money, StaticCurrency, define_currency};

define_currency!(AcmeCredit, "ACME", 2);

assert_eq!(AcmeCredit::INFO.code(), "ACME");
assert_eq!(AcmeCredit::INFO.scale(), 2);
assert_eq!(Money::<AcmeCredit>::from_major(5).to_string(), "ACME 5.00");
```

## Runtime currency

`AnyMoney` keeps the amount next to a borrowed `Currency` (currency code and scale). The default store is `Minor<i64>`, a minor-unit count. `checked_add` returns `MoneyError::CurrencyMismatch` when the code or the scale differs, and `MoneyError::Overflow` when the sum does not fit in the store.

```rust
use karats::{AnyMoney, Currency, Minor, MoneyError};

fn charge(unit: AnyMoney<'_>, qty: i64) -> Result<AnyMoney<'_>, MoneyError> {
    let line = unit * qty;
    let fee = AnyMoney::<Minor<i64>>::from_minor(unit.currency(), 50);
    line.checked_add(fee)
}

fn main() -> Result<(), MoneyError> {
    let usd = Currency::new("USD", 2);
    let price = AnyMoney::<Minor<i64>>::from_minor(usd, 1_999);
    assert_eq!(charge(price, 3)?.to_string(), "USD 60.47");

    let eur = Currency::new("EUR", 2);
    assert_eq!(
        price.checked_add(AnyMoney::<Minor<i64>>::from_minor(eur, 1)),
        Err(MoneyError::CurrencyMismatch)
    );
    Ok(())
}
```

`Currency::new` panics with `"invalid currency code or scale"` when the code or the scale is rejected. `Currency::try_new` returns `MoneyError::InvalidCurrency` for the same rejection. `Currency::find` reads the registry and returns `MoneyError::InvalidCurrency` when the currency code is unknown. Lookup matches the registered spelling (`"USD"`).

With `iso`, the registry starts as `iso::ALL`. The first lookup locks that table in place. Call `set_registry!` before any lookup to install a different table, for example `set_registry!(..iso::ALL, AcmeCredit)`. A second install panics with `"karats registry already set"`. Duplicate currency codes panic with `"duplicate currency code in registry"`.

## Branded currency

`CurrencyGuard` binds one runtime `Currency` to a brand minted by `generativity::make_guard!`. Amounts are `Money<BrandedCurrency<'id>, R>`. The brand is the marker, so amounts from the same guard add with `+`.

```rust
use karats::{Currency, CurrencyGuard, MoneyError, Round};

fn main() -> Result<(), MoneyError> {
    let currency = *Currency::find("USD")?;
    karats::generativity::make_guard!(brand);
    let guard = CurrencyGuard::bind(brand, currency);

    let price = guard.parse("USD 19.99", Round::Unnecessary)?;
    let line = price * 3 + guard.from_minor(50);
    assert_eq!(guard.to_any(line).to_string(), "USD 60.47");

    karats::generativity::make_guard!(other);
    let eur = CurrencyGuard::bind(other, *Currency::find("EUR")?);
    assert_eq!(
        guard.try_adopt(&eur, eur.from_minor(1)),
        Err(MoneyError::CurrencyMismatch)
    );
    Ok(())
}
```

Each `make_guard!` mints a fresh marker, so `+` asks for the same brand. `try_adopt` compares the currency code and the scale once, and returns `MoneyError::CurrencyMismatch` when they differ. After `Ok`, the amount carries the destination brand. `Round::Unnecessary` returns `MoneyError::Inexact` when parsing would discard a nonzero digit. Save a branded amount through `to_any` (runtime `AnyMoney`) or `try_into_static` (a static marker with the same code and scale).

## Stores

`R` is the store: the representation of the amount.

| Store | Raw value | Scale |
|---|---|---|
| `Minor<i64>` (the default) | minor-unit count | the currency's scale |
| `Minor<i128>` | minor-unit count | the currency's scale |
| `Fixed<i64, SCALE>` or `Fixed<i128, SCALE>` | integer at `SCALE` | const generic `0..=15`, chosen separately from the currency scale |
| `Dec` (feature `decimal`) | `rust_decimal::Decimal` | the decimal's own scale |

`from_minor` takes an `i64` minor-unit count. A wider `Minor<i128>` count comes from `from_raw`. Cast between stores with the `to_*` methods. Change a `Fixed` scale with `rescale` and a rounding mode.

## Features

| Feature | Default | Effect |
|---|---|---|
| `std` | yes | Enables `alloc` |
| `alloc` | via `std` | `ToString`, `split_vec`, and `allocate_vec` |
| `iso` | yes | ISO 4217 static markers and the default registry `iso::ALL` |
| `serde` | no | `{ "currency", "amount" }` for static `Money` and `AnyMoney`. Enables `alloc` |
| `decimal` | no | The `Dec` store and `rust_decimal::Decimal` scalars |

```toml
karats = { version = "0.1", features = ["serde", "decimal"] }
```

With `serde`, the amount string keeps the store's scale, trailing zeros included (`"123.50"` at scale 2). An integer store accepts that string when the fractional length equals the scale, and returns `MoneyError::InvalidAmount` for any other length. A currency code that differs from the static marker returns `MoneyError::CurrencyMismatch`. `AnyMoney` resolves the code through `Currency::find`.

```rust
use karats::{Money, Usd};

let price = Money::<Usd>::from_minor(12_350);
let json = serde_json::to_string(&price).unwrap();
assert_eq!(json, r#"{"currency":"USD","amount":"123.50"}"#);
let back: Money<Usd> = serde_json::from_str(&json).unwrap();
assert_eq!(back, price);
```

That snippet needs the `serde` feature and `serde_json`.

`Dec` stores a `rust_decimal::Decimal`. This snippet needs the `decimal` feature:

```rust
use karats::{Dec, Money, Usd};

let price = Money::<Usd, Dec>::from_minor(1_999);
assert_eq!(price.to_string(), "USD 19.99");
```

### `no_std`

Build with `default-features = false`. `Display` writes the currency code and the amount into the formatter. `ToString`, `split_vec`, and `allocate_vec` need the `alloc` feature, which `std` turns on.

Where `target_has_atomic = "ptr"` holds, including `wasm32-unknown-unknown`, `set_registry!` installs the registry. On every other target, install once with `unsafe { set_registry_unchecked!(/* markers */) }` before any lookup.

## MSRV

1.85. The crate uses edition 2024.

## License

Licensed under the [MIT license](LICENSE).

## Further reading

Design notes for the store, the registry, and the rounding modes: [DESIGN.md](DESIGN.md).

API reference: <https://docs.rs/karats>.
