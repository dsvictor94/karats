# karats

Typed money for Rust. The currency is a compile-time type and the in-memory value is only the amount.

`Money<C, R>` stores `R::Raw` and nothing else. `C` is a zero-sized marker from [`define_currency!`] or a [`BrandedCurrency`] minted by [`CurrencyGuard`]. `R` is the store: minor units, a fixed scale, an exact ratio (feature `rational`), or (optionally) a `rust_decimal` value. The spec is [DESIGN.md](DESIGN.md).

```rust
use karats::{define_currency, Money};

define_currency!(Usd, "USD", 2);

let price = Money::<Usd>::from_minor(1_999);
let line = price * 3i64;
assert_eq!(line.minor(), 5_997);
assert_eq!(price.to_string(), "USD 19.99");
```

With the `rational` feature, rates use `num_rational::Ratio` via [`ratio`] (same pattern as `decimal` / `rust_decimal::Decimal`):

```rust
# #[cfg(feature = "rational")] {
use karats::{define_currency, ratio, Dense, Money, Round};

define_currency!(Usd, "USD", 2);

let line = Money::<Usd>::from_minor(5_997);
let tax = line
    .checked_mul(ratio(875, 10_000).unwrap(), Round::HalfUp)
    .unwrap();
assert_eq!(line.checked_add(tax).unwrap().minor(), 6_522);
let _ = Money::<Usd, Dense<i128>>::from_ratio(ratio(1, 2).unwrap());
# }
```

`Money` implements `Mul` for `i64` on every store, and (with `rational`) for `num_rational::Ratio` / (with `decimal`) `rust_decimal::Decimal` on the `Dense` store only. Those products are exact without a rounding mode. An unsuffixed literal such as `3` therefore resolves as `i64`. Lattice stores still take `checked_mul` with an explicit `Round` for those scalars.

## Runtime currencies

[`Currency::find`] resolves a registered code, case-insensitively, including its scale. Two registrations of one code at different scales are [`MoneyError::ConflictingCurrency`].

```rust
use karats::{Currency, CurrencyGuard, Round};

let currency = *Currency::find("usd").unwrap();
karats::generativity::make_guard!(guard);
let guard = CurrencyGuard::bind(guard, currency);
let price = guard.parse("19.99", Round::Unnecessary).unwrap();
assert_eq!(guard.format_minor(&price), "19.99");
```

Two `make_guard!` calls are two types, even when both codes are USD. [`CurrencyGuard::try_adopt`] compares code and scale once. A branded amount is not a serde type; persist it with `to_any` or `try_into_static`.

## Serde

With the `serde` feature, static money and `AnyMoney` of `Minor`, `Fixed`, and `Dec` serialize as:

```json
{ "currency": "USD", "amount": "123.50" }
```

The amount string keeps the store's scale, including trailing zeros. Deserialization does not round. `Dense` is not a serde type.

## Where to extend

- `src/store` — one module per representation (`Minor`, `Fixed`, `Dense`, `Dec`). Arithmetic that depends on the representation lives with the store.
- `src/round.rs` — the ten rounding modes and bump/finish helpers. No scalar arithmetic.
- `src/scalar.rs` — `ScalarFor` for `i64`, (feature `rational`) `num_rational::Ratio`, and (feature `decimal`) `rust_decimal::Decimal`, with specialized associated `mul` / `div` per store. `f64` is not a scalar.
- `src/currency.rs` — `Currency`, `StaticCurrency`, `define_currency!`, and `Currency::find`.
- `src/guard.rs` — `CurrencyGuard` and `BrandedCurrency`.
- `src/iso.rs` — ISO 4217 markers, code and scale only. Currencies with no canonical minor unit are omitted.
- `src/split.rs` — largest-remainder split and allocate.

Exchange rates (`Rate<A, B>`) are specified in DESIGN.md and are not in this crate yet.

## Features

| Feature | Default | Effect |
|---|---|---|
| `std` | yes | Pulls in `alloc` |
| `alloc` | via `std` | `String` formatting, `split_vec`, `allocate` |
| `iso` | yes | Built-in ISO 4217 markers |
| `serde` | no | `{ currency, amount }` |
| `rational` | no | `num_rational::Ratio` scalar, `Dense` store, money÷money |
| `decimal` | no | `Dec` store and `rust_decimal::Decimal` scalars |

`rational` and `decimal` are independent. Money÷money (`checked_ratio` / `Div`) is gated by `rational` only.

```bash
cargo test
cargo test --features rational
cargo clippy --all-targets
cargo fmt --check
```
