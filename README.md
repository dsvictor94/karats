# karats

Rust library for representing and working with money (amounts and currencies).

`Money<C, M>` is an amount in currency `C` stored under mode `M`. `Rounded<i32>` stores whole minor units and supports addition and subtraction. `AnyMoney` carries the same kind of amount with the currency chosen at runtime. `define_currency!` declares a compile-time currency and registers it for lookup by code.

## Where to extend

- `src/mode` — a storage or rounding strategy. Implement `Mode`, and put that mode's constructors beside it.
- `src/ops` — a math operation, one file per operation, implemented for each mode that supports it.
- `src/currency` — currency metadata, static markers, and the code registry.
- `src/brand.rs` — bind one runtime `Currency` to typed `Money`.
- `src/money.rs` — the amount types (`Money`, `AnyMoney`).

```bash
cargo test
```
