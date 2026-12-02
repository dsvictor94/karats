# karats

Typed money for Rust. The currency is a compile-time type and the in-memory value is only the amount.

`Money<C, R>` stores `R::Raw` and nothing else. `C` is a zero-sized marker from [`define_currency!`] or a [`BrandedCurrency`] minted by [`CurrencyGuard`]. `R` is the store: minor units, a fixed scale, or (optionally) a `rust_decimal` value. The spec is [DESIGN.md](DESIGN.md).

```rust
use karats::{define_currency, Money};

define_currency!(Usd, "USD", 2);

let price = Money::<Usd>::from_minor(1_999);
let line = price * 3i64;
assert_eq!(line.raw(), 5_997);
assert_eq!(price.to_string(), "USD 19.99");
```

`Money` implements right-hand `Mul<i64>` on every store (`price * 3`, not `3 * price`). The operator does not take a [`Round`]: the product must be exact, or it panics. An unsuffixed `3` infers as `i64`, the only integer scalar. On `Dec`, `Mul` is also implemented for `rust_decimal::Decimal` and panics when the exact coefficient or scale does not fit. On `Minor` and `Fixed`, a `Decimal` scalar has no `*`. Call `checked_mul` with an explicit `Round`.

`Minor<i64>` is the default store (cash minor units). `Minor<i128>` is the wider minor-unit count. `Fixed<I, SCALE>` is an integer at an explicit scale, independent of the currency. `Dec` (feature `decimal`) stores a `rust_decimal::Decimal`. `Money<C, _>` is a static marker, `AnyMoney` borrows a `Currency`, and `CurrencyGuard` brands a runtime currency for the scope of one `make_guard!`.

The crate is `no_std`. MSRV is 1.85. `Display` does not allocate. `ToString`, `split_vec`, and `allocate_vec` need `alloc` (enabled by `std`).

For **`wasm32-unknown-unknown`**, default features (`std`, `iso`) work; use `set_registry!` before any [`Currency::find`] (wasm has pointer atomics). On targets **without** pointer atomics (for example `thumbv6m-none-eabi`), use `unsafe { set_registry_unchecked!(…) }` once before any lookup.

## Runtime currencies

[`Currency::find`] scans the global registry. On atomic targets, the **first lookup** locks the default table ([`iso::ALL`] when `iso` is on) in place; call `set_registry!` / [`set_registry`] **before any lookup** to install a custom table. A later `set_registry` panics. On targets without pointer atomics, use `unsafe { set_registry_unchecked!(…) }` once before any lookup. Lookup is case-sensitive. Duplicate or conflicting codes in a table make `set_registry`, `set_registry!`, and `set_registry_unchecked` **panic** at install time. [`iso::ALL`] is checked at compile time for unique codes.

```rust
use karats::{define_currency, Currency, iso};

define_currency!(MyCoin, "MYC", 2);
karats::set_registry!(..iso::ALL, MyCoin);
assert_eq!(Currency::find("MYC").unwrap().code(), "MYC");
```

```rust
use karats::{Currency, CurrencyGuard, Round};

let currency = *Currency::find("USD").unwrap();
karats::generativity::make_guard!(guard);
let guard = CurrencyGuard::bind(guard, currency);
let price = guard.parse("USD 19.99", Round::Unnecessary).unwrap();
assert_eq!(guard.to_any(price).display_amount().to_string(), "19.99");
```

Two `make_guard!` calls are two types, even when both codes are USD. [`CurrencyGuard::try_adopt`] compares code and scale once. Branded folds use [`CurrencyGuard::try_sum`] / [`sum`] on the guard for the store in use (switch stores with [`with_store`](karats::CurrencyGuard::with_store)), not `Iterator::sum`. Cast between stores with the guard's `to_*` methods, matching static [`Money`](karats::Money) (`C: StaticCurrency`). On branded [`Fixed`](karats::Fixed), change scale with [`rescale`](karats::Money::rescale) on the value. A branded amount is not a serde type; persist it with `to_any` or `try_into_static`.

[`Currency::new`] panics on a rejected code or scale; use [`Currency::find`] for registered codes at runtime. [`AnyMoney`] uses [`zero(currency)`](karats::AnyMoney::zero) on each store (`Minor`, [`Fixed`](karats::Fixed), [`Dec`](karats::Dec)), plus [`from_minor`](karats::AnyMoney::from_minor), [`from_major`](karats::AnyMoney::from_major), and [`from_raw`](karats::AnyMoney::from_raw) for raw values. It mirrors static [`Money`](karats::Money) for sign helpers, exact right-hand scalar `*` / `*=` (`amount * scalar`, [`ExactScaleBy`](karats::ExactScaleBy) per store), [`PartialOrd`](core::cmp::PartialOrd) (same currency only), `split_vec` / `allocate_vec` (integer stores, feature `alloc`), and [`rescale`](karats::AnyMoney::rescale) on [`Fixed`](karats::Fixed). Static [`Money`](karats::Money) uses [`zero`](karats::Money::zero) (each store, including [`Dec`](karats::Dec)), [`from_minor`](karats::Money::from_minor), [`from_major`](karats::Money::from_major), and [`from_raw`](karats::Money::from_raw) (raw values above `i64` minor counts use `from_raw`). [`Money::parse`](karats::Money::parse) and [`FromStr`](core::str::FromStr) read display text (`USD 19.99`); [`parse_amount`](karats::Money::parse_amount) reads the number only. Currency scales are `divisor 10^{0..=15}` ([`MAX_CURRENCY_SCALE`](karats::MAX_CURRENCY_SCALE)).

## Serde

With the `serde` feature, static money and `AnyMoney` of `Minor`, `Fixed`, and `Dec` serialize as:

```json
{ "currency": "USD", "amount": "123.50" }
```

The amount string keeps the store's scale, including trailing zeros. Deserialization does not round.

## Where to extend

- `src/money.rs` — `Money`. `src/any_money.rs` — `AnyMoney`. `src/amount_display.rs` — amount text without the code.
- `src/store` — one module per representation (`Minor`, `Fixed`, `Dec`). Arithmetic that depends on the representation lives with the store.
- `src/round.rs` — the ten rounding modes and `half_u128` / `should_bump`. No scalar arithmetic.
- `src/math/` — rescale, division, powers of ten, `U256`, and (with `decimal`) mantissa scaling.
- `src/text.rs` — strict and rounding parse of amount text; display formatting.
- `src/store/mod.rs` — `ScaleBy<Scl>` and marker `ExactScaleBy<Scl>` for exact `money * scalar` / `*=` (right-hand only); `src/math/dec.rs` holds `Dec` raw scaling. `f64` is not a scalar.
- `src/currency.rs` — `Currency`, `StaticCurrency`, `define_currency!`, and `Currency::find`. `src/registry.rs` — runtime registry, `set_registry` / `set_registry_unchecked`, and `set_registry!` macros; default `iso::ALL`.
- `src/guard.rs` — `CurrencyGuard` and `BrandedCurrency`.
- `src/iso.rs` — ISO 4217 List One markers (165 rows) with a defined minor unit; metals, special codes, and withdrawn codes are omitted (see module docs).
- `src/store/split.rs` — largest-remainder split and allocate.

Exchange rates (`Rate<A, B>`) are specified in DESIGN.md and are not in this crate yet.

## Features

Default features are `std` and `iso`. `std` enables `alloc`. `serde` implies `alloc` and needs `std` or `alloc` for string amounts. `decimal` is independent; it adds the `Dec` store and `Decimal` scalars only when enabled.

| Feature | Default | Effect |
|---|---|---|
| `std` | yes | Pulls in `alloc` |
| `alloc` | via `std` | `ToString`, `split_vec`, `allocate_vec`. `Display` itself does not allocate |
| `iso` | yes | ISO 4217 markers and default registry [`iso::ALL`] (splice with `set_registry!(..iso::ALL, …)`) |
| `serde` | no | `{ currency, amount }` for static [`Money`] and [`AnyMoney`] |
| `decimal` | no | `Dec` store and `rust_decimal::Decimal` scalars |

```bash
cargo test
cargo test --features decimal
cargo test --features serde
cargo clippy --all-targets
cargo fmt --check
```
