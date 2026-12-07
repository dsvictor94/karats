# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.1.0] - 2026-12-07

### Added

- Initial release of typed money for Rust.
- `Money<C, R>` stores the amount in a store (`Minor`, `Fixed`, or `Dec`) while the currency code and the scale live on a static marker.
- `AnyMoney` carries a runtime `Currency` beside the amount. `CurrencyGuard` brands that currency so later `+` and `*` use the brand as the marker.
- ISO 4217 List One national and regional markers, and the default registry `iso::ALL`, behind the `iso` feature.
- Ten rounding modes, checked arithmetic, split and allocate, optional `serde` (`{ "currency", "amount" }`), and a `no_std` build (MSRV 1.85).
