# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.1.1](https://github.com/dsvictor94/karats/compare/v0.1.0...v0.1.1) - 2026-12-18

### Fixed

- Corrected minimum dependency versions in `Cargo.toml` to match the lowest versions that build: `rust_decimal` `1.14.3`, `serde` `1.0.113`, and `generativity` `1.0.0` ([#5](https://github.com/dsvictor94/karats/pull/5)).

## [0.1.0] - 2026-12-07

### Added

- Initial release.
- **Money types:** `Money` for currencies known at compile time, `AnyMoney` for currencies known only at runtime.
- **Branded currencies:** `CurrencyGuard` keeps runtime currencies checked at compile time.
- **Stores:** `Fixed`, `Minor`, and `Dec` (with `decimal`).
- **Constructors:** create money from minor or major units, or parse it from a string.
- **Arithmetic:** `checked_add`, `checked_sub`, `checked_neg`, `checked_abs`, `checked_mul`, `checked_div`, `checked_rem`, `try_sum`, and the `+`, `-`, `*` operators.
- **Rounding:** `HalfEven`, `HalfUp`, `HalfDown`, `HalfCeiling`, `HalfFloor`, `Up`, `Down`, `Ceiling`, `Floor`, and `Unnecessary`, applied wherever a result can lose precision.
- **Conversions:** between stores and scales, and between static and runtime currencies.
- **Splitting and allocation:** split an amount evenly or allocate it by ratios, with the parts summing to the original.
- **Features:** `std`, `alloc`, `iso` (ISO 4217 table), `decimal`, and `serde`.
- **Platform:** `no_std`, MSRV 1.85.

[0.1.0]: https://github.com/dsvictor94/karats/releases/tag/v0.1.0
