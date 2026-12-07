# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.1.0] - 2026-12-07

karats is money where the currency lives in the type. A static marker makes `Money` addition a type check, `AnyMoney` carries a runtime currency beside the amount, and `CurrencyGuard` brands that currency so later arithmetic is checked at compile time.

### Added

**Core types**

- `Money<C, R>` stores the amount in store `R`. The currency code and the scale live on marker `C`. The default store is `Minor<i64>`.
- `AnyMoney<R>` pairs the amount with a borrowed `Currency`.
- `Minor<i64>` and `Minor<i128>` store a minor-unit count at the currency's scale. `Fixed<I, SCALE>` stores an integer at scale `SCALE` (`0..=15`), chosen separately from the currency scale. `Dec` stores a `rust_decimal::Decimal` with the `decimal` feature.

**Currencies**

- `StaticCurrency` is a zero-sized marker. `define_currency!` builds one and checks the currency code and the scale at compile time. Scales run from 0 through `MAX_CURRENCY_SCALE` (15).
- `Currency` holds a borrowed currency code and scale. `Currency::new` panics when the code or the scale is rejected. `Currency::try_new` returns `MoneyError::InvalidCurrency` for that rejection. `Currency::find` returns `MoneyError::InvalidCurrency` when the code is unknown.
- `CurrencyKind` is the marker kind carried by `Money`: a `StaticCurrency` or a `BrandedCurrency`.
- `BrandedCurrency` is the marker from one `CurrencyGuard`. `CurrencyGuard::bind` consumes a `generativity::make_guard!` brand and ties one runtime `Currency` to it, so amounts from the same guard add with `+`. `try_adopt` returns `MoneyError::CurrencyMismatch` when the currency code or the scale differs.

**Arithmetic**

- `checked_add`, `checked_sub`, `checked_neg`, `checked_abs`, `checked_mul`, `checked_div`, and `checked_rem` return `MoneyError::Overflow` when the result does not fit in the store. `checked_mul` and `checked_div` take a rounding mode and return `MoneyError::Inexact` when `Round::Unnecessary` would discard a nonzero digit. `checked_div` and `checked_rem` return `MoneyError::DivisionByZero` when the divisor is zero.
- On `AnyMoney`, `checked_add`, `checked_sub`, `checked_rem`, and `try_sum` return `MoneyError::CurrencyMismatch` when the currency code or the scale differs.
- `+`, `-`, `+=`, and `-=` panic on overflow, in debug and release. Right-hand `*` and `*=` (`amount * scalar`) panic when the exact product does not fit.
- `Money::try_sum`, `AnyMoney::try_sum`, and `CurrencyGuard::try_sum` sum with checked addition and return `MoneyError::Overflow` when a partial sum does not fit. `CurrencyGuard::sum` and `Iterator::sum` on static `Money` panic on that same overflow.

**Rounding**

- `Round` is the rounding mode for an operation: `HalfEven`, `HalfUp`, `HalfDown`, `HalfCeiling`, `HalfFloor`, `Up`, `Down`, `Ceiling`, `Floor`, and `Unnecessary`. `Round::Unnecessary` returns `MoneyError::Inexact` when a discarded digit is nonzero.
- `rescale` moves a `Fixed` amount onto another scale with a rounding mode. It returns `MoneyError::Inexact` when the scale change is inexact under `Round::Unnecessary`, and `MoneyError::Overflow` when the result does not fit.

**Splitting and allocation**

- `split_array`, `split_into`, and `split_vec` divide an amount into parts that sum to the original. An empty split returns `MoneyError::SplitByZero`.
- `allocate_into` and `allocate_vec` share an amount across weights, and the parts sum to the original. An empty weight list returns `MoneyError::EmptyAllocation`. Weights that sum to zero return `MoneyError::ZeroWeightSum`. `allocate_into` panics when the weight list and the output slice have different lengths.

**Registry**

- `Currency::find` looks up a currency code in the registry. The match is the registered spelling. With the `iso` feature, the registry starts as `iso::ALL`. On targets with pointer atomics, the first lookup locks that table.
- `set_registry` and `set_registry!` install a table on targets with pointer atomics. `set_registry_unchecked` installs the table on every target; call it once before any lookup. A second install on a target with pointer atomics panics with `"karats registry already set"`. Duplicate currency codes panic with `"duplicate currency code in registry"`.

**ISO 4217**

- The `iso` feature, on by default, adds 155 static markers for ISO 4217 List One national and regional currency codes, collected in `iso::ALL`.

**Decimal**

- The `decimal` feature adds the `Dec` store and accepts `rust_decimal::Decimal` as a right-hand scalar on that store. `*` panics when the exact product's coefficient does not fit in 96 bits or its scale does not fit in 28.

**Serde**

- The `serde` feature serializes static `Money` and `AnyMoney` as `{ "currency", "amount" }`. The amount string keeps the store's scale, trailing zeros included (`"123.50"` at scale 2).
- An integer store accepts that string when the fractional length equals the scale, and returns `MoneyError::InvalidAmount` for any other length. A currency code that differs from the static marker returns `MoneyError::CurrencyMismatch`. `AnyMoney` resolves the code with `Currency::find`, and an unknown code is `MoneyError::InvalidCurrency`. `Dec` deserialization parses with `Round::Unnecessary`: a value that fits `rust_decimal` keeps its scale, and a nonzero digit past that limit returns `MoneyError::Inexact`.
- A branded amount is saved through `CurrencyGuard::to_any` or `CurrencyGuard::try_into_static`.

**`no_std`**

- The crate builds as `no_std`. MSRV is 1.85 (edition 2024). `Display` writes the currency code and the amount into the formatter. The `std` feature, on by default, enables `alloc`, which `ToString`, `split_vec`, and `allocate_vec` use.

[0.1.0]: https://github.com/dsvictor94/karats/releases/tag/v0.1.0
