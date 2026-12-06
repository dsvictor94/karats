# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added

- Public sealed traits [`CoreArithmetic`] and [`SplitAllocate`] (documented, exported like [`Store`]).
- [`From`] / [`TryFrom`] for static [`Money`] ↔ [`AnyMoney`], and for widening/narrowing [`Minor<i64>`] ↔ [`Minor<i128>`] on [`Money`] and [`AnyMoney`] (inherent `to_*` methods unchanged).
- Optional `serde` support for [`Round`] (`PascalCase` names).
- Runtime currency registry: `set_registry`, `set_registry!`, `set_registry_unchecked`, `set_registry_unchecked!`, and `assert_table_unique`.
- Registry locks on the first lookup; `Currency::try_new` for fallible construction.
- API guidelines polish: `Currency` ordering, `AmountDisplay` `Debug`, static `Money::default`, `CurrencyGuard` `Hash`, docs and doctest updates, ISO `ALL`/`TRY` registry entries.
- ISO default registry (155 national/regional markers after fund exclusions): `XCG`, `ZWG`, `VED`, `KPW`, and related List One rows.

### Removed

- `linkme`-based global registry (`registry` feature and `CURRENCY_REGISTRY`).
- Withdrawn ISO List One codes from the default registry: `ANG`, `BGN`, `ZWL`.
- `XAD` (Arab Accounting Dinar) from `iso::ALL`: ISO 4217 List One flags it as a fund (`IsFund`).

### Changed

- Default registry install is explicit (`set_registry!` or default `iso::ALL` when `iso` is enabled).
- `iso::ALL` aligned with ISO 4217 List One national/regional currencies only (155 markers; funds omitted).
- `AnyMoney::try_sum` runs the store `SCALE_CHECK` (same as `from_raw`).
- Crate metadata: `authors`, `no-std` category (crates.io).
- Rustdoc builds cleanly with `RUSTDOCFLAGS="-D warnings"` and `--no-default-features` (feature-conditional links to `iso::ALL`).

[`CoreArithmetic`]: https://docs.rs/karats/latest/karats/trait.CoreArithmetic.html
[`SplitAllocate`]: https://docs.rs/karats/latest/karats/trait.SplitAllocate.html
[`Store`]: https://docs.rs/karats/latest/karats/trait.Store.html
[`From`]: https://doc.rust-lang.org/stable/core/convert/trait.From.html
[`TryFrom`]: https://doc.rust-lang.org/stable/core/convert/trait.TryFrom.html
[`Money`]: https://docs.rs/karats/latest/karats/struct.Money.html
[`AnyMoney`]: https://docs.rs/karats/latest/karats/struct.AnyMoney.html
[`Minor<i64>`]: https://docs.rs/karats/latest/karats/type.Minor.html
[`Minor<i128>`]: https://docs.rs/karats/latest/karats/type.Minor.html
[`Round`]: https://docs.rs/karats/latest/karats/enum.Round.html