# karats

Rust library for representing and working with money (amounts and currencies).

`Money<C, M>` is an amount in currency `C` stored under mode `M`. `Rounded<i32>` stores whole minor units and supports addition and subtraction. `AnyMoney` carries the same kind of amount with the currency chosen at runtime. `define_currency!` declares a compile-time currency and registers it for lookup by code.

## Where to extend

- `src/mode` — one file per storage or rounding strategy, including that mode's arithmetic. The currency parameter is any `CurrencyKind`, so the mode works for static and branded amounts.
- `src/currency.rs` — `Currency` and the behavior that needs its code or scale, plus static markers, `define_currency!`, and the registry.
- `src/guard.rs` — `CurrencyGuard` and the branded wrappers around `Currency` behavior.
- `src/money.rs` — `Money`, `AnyMoney`, and the static wrappers around `Currency` behavior.

```bash
cargo test
```
