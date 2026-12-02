# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added

- Runtime currency registry: `set_registry`, `set_registry!`, `set_registry_unchecked`, `set_registry_unchecked!`, and `assert_table_unique`.
- Registry locks on the first lookup; `Currency::try_new` for fallible construction.
- API guidelines polish: `Currency` ordering, `AmountDisplay` `Debug`, static `Money::default`, `CurrencyGuard` `Hash`, docs and doctest updates, ISO `ALL`/`TRY` registry entries.
- ISO default registry (165 markers): `XCG`, `ZWG`, `VED`, `KPW`, `XAD`, and funds `BOV`, `CHE`, `CHW`, `CLF`, `COU`, `MXV`, `USN`, `UYI`, `UYW`.

### Removed

- `linkme`-based global registry (`registry` feature and `CURRENCY_REGISTRY`).
- Withdrawn ISO List One codes from the default registry: `ANG`, `BGN`, `ZWL`.

### Changed

- Default registry install is explicit (`set_registry!` or default `iso::ALL` when `iso` is enabled).
- `iso::ALL` aligned with ISO 4217 List One entries that define a minor unit (SIX List One 2026-09-17 rule, same as bojanz/currency 1.5.1).