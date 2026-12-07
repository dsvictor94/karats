# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.1.0] - 2026-12-07

### Added

- Initial release.
- **Money types:** `Money` for static currency markers, `AnyMoney` for runtime currencies.
- **Branded currencies:** `CurrencyGuard` keeps runtime currencies checked at compile time.
- **Stores:** `Fixed`, `Minor`, and `Dec` (with `decimal`).
- **Arithmetic:** `checked_add`, `checked_sub`, `checked_neg`, `checked_abs`, `checked_mul`, `checked_div`, `checked_rem`, `try_sum`/`sum`, and `+` `-` `*` with `+=` `-=` `*=`.
- **Rounding:** `rescale` with ten `Round` modes: `HalfEven`, `HalfUp`, `HalfDown`, `HalfCeiling`, `HalfFloor`, `Up`, `Down`, `Ceiling`, `Floor`, `Unnecessary`.
- **Splitting and allocation:** `split_array`, `split_into`, `split_vec`, `allocate_into`, `allocate_vec`.
- **Features:** `iso` (ISO 4217 table), `decimal`, `serde`.
- **Platform:** `no_std`, MSRV 1.85.

[0.1.0]: https://github.com/dsvictor94/karats/releases/tag/v0.1.0
