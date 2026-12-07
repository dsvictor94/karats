# Contributing

Thanks for helping with karats.

## Build and test

MSRV is 1.85 (edition 2024). Compile-fail UI tests compare rustc output, so use the 1.85 toolchain for those: `tests/ui.rs` copies `tests/ui/stderr-1.85` when `rustc` reports 1.85, and `tests/ui/stderr-stable` otherwise.

```bash
cargo test
cargo test --features decimal
cargo test --features serde
cargo test --all-features
cargo test --lib --no-default-features
cargo fmt --all -- --check
cargo clippy --all-targets --all-features -- -D warnings
RUSTDOCFLAGS="-D warnings" cargo doc --no-deps --all-features
RUSTDOCFLAGS="-D warnings" cargo doc --no-deps --no-default-features
```

`cargo test` runs library tests, integration tests, and documentation tests. Feature combinations:

| Command | Features in the build |
|---|---|
| `cargo test` | `std`, `iso` (the defaults) |
| `cargo test --features decimal` | defaults plus `decimal` |
| `cargo test --features serde` | defaults plus `serde` |
| `cargo test --all-features` | `std`, `iso`, `decimal`, `serde` |
| `cargo test --lib --no-default-features` | library tests with every feature off |

`std` enables `alloc`. `serde` enables `alloc`. `decimal` adds the `Dec` store. Integration tests declare `required-features`, so a build that omits `std` and `iso` compiles the library and skips those test crates. Documentation tests use `ToString` and the ISO markers, so run them with the default features (`cargo test --doc`).

## Pull requests

Open a focused change. Run the checks above before asking for review. Describe what a type or a function does. Keep a negative sentence for a real error or a panic (`MoneyError::*`, or an operator that panics when the exact result does not fit). Use these terms as they are used in the API: minor unit, scale, store, marker, static marker, registry, currency code, rounding mode, ISO 4217.

When a compile-fail diagnostic changes, update both `tests/ui/stderr-1.85` and `tests/ui/stderr-stable`.

## License

Contributions are licensed under the project's MIT license.
