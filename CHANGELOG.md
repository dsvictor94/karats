# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.1.0] - 2026-12-07

### Added

- Initial release.
- `Money` with static currency markers.
- `AnyMoney` for runtime currencies.
- Branded currencies via `CurrencyGuard`.
- Stores: `Fixed`, `Minor`, `Dec` (`decimal`).
- `checked_add`, `checked_sub`, `checked_neg`, `checked_abs`, `checked_mul`, `checked_div`, `checked_rem`, `try_sum`, `sum`; `+`, `-`, `+=`, `-=`, `*`, `*=`.
- `rescale`; `Round`: `HalfEven`, `HalfUp`, `HalfDown`, `HalfCeiling`, `HalfFloor`, `Up`, `Down`, `Ceiling`, `Floor`, `Unnecessary`.
- `split_array`, `split_into`, `split_vec`, `allocate_into`, `allocate_vec`.
- ISO 4217 table behind `iso`.
- `decimal` and `serde` features; `no_std`, MSRV 1.85.

[0.1.0]: https://github.com/dsvictor94/karats/releases/tag/v0.1.0
