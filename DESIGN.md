# Typed money: API design

A Rust money library where the currency is part of the type, the value in memory is only the amount, and the storage format is chosen per type. Arithmetic, rounding, splitting, and allocation are modeled on libraries that have already paid for these mistakes: Haskell `safe-money`, dinero.js, PHP `moneyphp`, Java Joda-Money and JSR 354, C# NodaMoney, the Rust crate `rusty_money`, and Martin Fowler's Money pattern.

This document is the public API of karats 0.1 and the layout that implements it. `Rate` is specified below and is not in the crate.

## What the type is

```rust
#[repr(transparent)]
pub struct Money<C: CurrencyKind, R: Store = Minor<i64>> {
    raw: R::Raw,
    _currency: PhantomData<fn(C) -> C>,
}
```

`C` is a zero-sized currency marker. `R` is the storage. `#[repr(transparent)]` plus a zero-sized `PhantomData` makes `Money<Usd, Minor<i64>>` the same size and ABI as `i64`. A list of a million USD prices is a list of a million integers. A static marker holds a `Currency` of code and scale as `C::INFO`. `Money` does not store it.

`PhantomData<fn(C) -> C>` is invariant in `C` and does not own a `C`. Invariance is required so a generativity brand cannot be shortened onto another brand. A covariant phantom would let two different runtime currencies unify. Static markers have no lifetime, so invariance does not change how `Usd` and `Eur` behave.

Layout the tests must lock in:

| Type | Bytes | Meaning of `raw` |
|---|---:|---|
| `Money<Usd, Minor<i64>>` | 8 | cents |
| `Money<JPY, Minor<i64>>` | 8 | yen (scale 0) |
| `Money<BHD, Minor<i64>>` | 8 | fils (scale 3) |
| `Money<Usd, Minor<i128>>` | 16 | cents, wider range |
| `Money<Usd, Fixed<i64, 4>>` | 8 | ten-thousandths of a dollar |
| `Money<Usd, Dec>` | 16 | `rust_decimal::Decimal`, optional feature |

`Money<Usd>` means `Money<Usd, Minor<i64>>` via the default parameter. That default is a convenience for prices, not a recommendation for ledgers. An `i64` of USD cents tops out near ninety-two quadrillion dollars. Ledger sums should use `Minor<i128>`.

Every store is `Copy`. `+`, `-`, and unary `-` take `self` by value and return a new value. `+=`, `-=`, and `*=` replace the binding and panic on the same conditions as the operators.

## What is borrowed from existing libraries

| Library | What it got right | What this API does instead |
|---|---|---|
| `safe-money` (Haskell) | Currency is a type-level name. `Discrete` is an integer count of a unit. `Dense` is an exact rational. The runtime value does not carry the currency. `ExchangeRate src dst` is a separate typed value. `Dense * Dense` is refused as a product of two amounts; `*` is scalar multiplication. | Currencies are zero-sized structs rather than `Symbol`s, because Rust const generics still cannot take a string. Stores are `Minor`, `Fixed`, and `Dec`. There is no exact rational store. Rounding is the Java set, which is larger and better specified for negative ties. |
| dinero.js v2 | Amount, scale, and a pluggable calculator (`number` or `bigint`). `allocate` uses largest remainder. Scale changes go through an explicit transform. | The calculator becomes the `Store` type parameter, so there is no calculator pointer beside the amount. `Minor` scale is `C::INFO.scale()`. `Fixed` scale is a const generic. |
| moneyphp | Integer minor units. `multiply` / `divide` take a rounding mode. `allocate` and `allocateTo` conserve the total. `ratioOf` is money divided by money. `mod` returns money. | Scalar multiply and divide, `allocate`, and `checked_rem` stay. Two amounts do not divide. `AnyMoney` returns `CurrencyMismatch` when code or scale differs; a static marker mismatch is a compile error. `split` does not silently change the total. |
| `rusty_money` | `from_minor`, `split`, `allocate`, checked `add` / `sub` / `mul` / `div`, a `Round` enum, display that does not mutate the stored amount. | Karat's `Currency` keeps the alphabetic code and the scale. It does not carry a numeric code or a symbol. A static marker holds `C::INFO`. `Money` does not store it. `AnyMoney` borrows it. `split` rejects a fractional minor unit instead of flooring it away first. |
| Joda-Money | `Money` has the currency's scale. `BigMoney` has a free scale. `multipliedBy(long)` is exact. `multipliedBy(BigDecimal, RoundingMode)` and `multipliedBy(double, RoundingMode)` are the lossy paths. | Those are different stores and different scalar types, not two classes and an overloaded method. |
| JSR 354 `FastMoney` | A `long` storage for the hot path, and a `BigDecimal` storage beside it. | Both exist, as `Minor<i64>` and `Dec`. `FastMoney`'s fixed scale of 5 is not copied; the ISO scale and any finer scale are explicit. |
| NodaMoney | `Allocate(ratios)` on a decimal value, operators for `+` and `-`. | Operators exist, but they panic on overflow in every build profile. They do not wrap in release the way `i64` does. |
| Fowler, *Patterns of Enterprise Application Architecture* | `allocate` hands out leftover minor units so the parts sum to the original amount. | This is the split/allocate invariant. |
| karats 0.1.0 | `Currency` is code and scale. `Money<C: StaticCurrency>` reads `C::INFO` and stores none of it. `BrandedCurrency` carries no data. `AnyMoney` borrows a `Currency`. `try_into_static` compares code and scale. | Those types stay. `CurrencyGuard` is no longer only a borrow wrapper. It stores a `generativity::Id<'id>` beside the borrowed `Currency`, so an unknown runtime currency is a distinct type inside that scope. Karat's `i32` container and wrapping `Add`/`Sub` still change here. Currency scale is capped at 15 (`MAX_CURRENCY_SCALE`). |
| `generativity` 1.2 | `make_guard!` mints a `Guard<'id>` whose lifetime is invariant and unique. `Guard` converts into `Id<'id>`. A different invocation does not unify, including with `'static`. | `karats::generativity` re-exports only `Guard` and `make_guard!`. `CurrencyGuard::bind` consumes that `Guard` and keeps the `Id`. Branded amounts carry the lifetime and none of the currency. |

## Currency

`Currency` is an alphabetic code and a scale. Those are the only fields. There is no ISO numeric code and no symbol, on `Currency`, on a static marker, on `CurrencyGuard`, on `Money`, or on `AnyMoney`. A symbol belongs in a formatting crate. The numeric code is not needed to scale, add, or brand a currency.

```rust
/// Alphabetic code and scale. Nothing else.
#[derive(Copy, Clone, Debug, Eq, PartialEq, Hash)]
pub struct Currency<'a> {
    code: &'a str,
    scale: u8,
}

impl<'a> Currency<'a> {
    pub const fn try_new(code: &'a str, scale: u8) -> Result<Self, MoneyError>;
    /// Panics with `"invalid currency code or scale"` on rejection (see [`Self::try_new`]).
    pub const fn new(code: &'a str, scale: u8) -> Self;
    pub fn code(self) -> &'a str;
    /// Decimal places. 2 for USD, 0 for JPY, 3 for BHD.
    pub fn scale(self) -> u8;

    // `scale_factor`, `major_to_minor`, `split_minor`, and `parse` are `pub(crate)`.
    // Integration code uses `Money::<C>::parse` / `parse_amount` and `Display`.
}
```

The code is borrowed. A static ISO row is `Currency<'static>`. An unknown code from input is `Currency` borrowing that input. Neither copy stores a numeric code or a symbol. `Currency` is 24 bytes (one `&str` plus a `u8`) and is `Copy`. It is not a field of `Money`.

```rust
/// Sealed. `define_currency!` markers, manual [`StaticCurrency`] markers, and `BrandedCurrency` implement it.
pub trait CurrencyKind: sealed::Sealed {}

/// A marker that carries no runtime data. `INFO` is the description. Implement manually or with `define_currency!`.
pub trait StaticCurrency: 'static {
    const INFO: &'static Currency<'static>;
}
```

`CurrencyKind` is not `'static`. The branded marker has a lifetime. Only `StaticCurrency` is `'static`, because its description is a constant.

```rust
define_currency!(Usd, "USD", 2);
define_currency!(pub ExampleAud, "XAU2", 2);
define_currency!(Eur, "EUR", 2);
define_currency!(Jpy, "JPY", 0);
```

The first argument is the marker type. The optional `pub` visibility fragment defaults to public. The second is the alphabetic code. The third is the scale. The macro holds one `static STORAGE` inside `StaticCurrency::INFO`. Markers are not registered automatically; install them with `set_registry!` / [`set_registry`](crate::set_registry) (or `set_registry_unchecked` on targets without pointer atomics). Use [`StaticCurrency::INFO`](crate::StaticCurrency::INFO) or bring the trait into scope for `Marker::INFO`. Invalid code or scale is a compile-time panic inside the macro. The ISO module is one `define_currency!` line per row, code and scale only (155 List One national/regional currencies). Marker names follow Rust type-case rules on the code letters (`Htg` for `"HTG"`, not mixed casing like `HtG`; `Try` for `"TRY"` — only lowercase `try` is reserved). Withdrawn codes such as `ANG`, `BGN`, and `ZWL` are not in `iso::ALL`. Precious metals, basket codes, fund codes, and rows without a minor unit are excluded; applications register funds with `define_currency!` and `set_registry!`.

### Lookup

`Currency::find` turns a runtime code into the registered description, scale included. The caller does not pass the scale. The global table is whatever was installed with `set_registry` / `set_registry!`, or the default [`iso::ALL`](crate::iso::ALL) after the first lookup locks it on atomic targets.

```rust
impl Currency<'static> {
    /// Case-sensitive exact match on the registered spelling (`"USD"`, not `"usd"`).
    pub fn find(code: &str) -> Result<&'static Currency<'static>, MoneyError>;
}
```

`Currency::find` scans the installed slice (no hash table; a few hundred entries is fine). Lookup does not allocate. On targets without pointer atomics, install the table once with [`set_registry_unchecked`](crate::set_registry_unchecked) before any lookup.

| Input | Result |
|---|---|
| `"USD"` | `Usd::INFO`, scale 2 |
| `"usd"` | `InvalidCurrency` (unless a separate registration uses that spelling) |
| `"JPY"` | scale 0 |
| `""`, `"US"`, `"NOPE"` | `InvalidCurrency` |
| Duplicate codes in the installed table | Install panics (`set_registry`, `set_registry!`, `set_registry_unchecked`). |

Valid tables have unique codes; [`iso::ALL`](src/iso.rs) and `set_registry!` check at compile time, and runtime install calls [`registry::assert_table_unique`](crate::registry::assert_table_unique).

`Currency::new` builds a description when the caller already knows the code and scale. Invalid input panics (including at compile time inside [`define_currency!`](crate::define_currency)). `find` is the fallible path when only the code is known and the table supplies the scale.

```rust
let currency = *Currency::find(request.currency())?;
karats::generativity::make_guard!(g);
let guard = CurrencyGuard::bind(g, currency);
```

```rust
impl<C: CurrencyKind, R: Store> Money<C, R> {
    /// Stored value: subunit count for [`Minor`], scaled integer for [`Fixed`],
    /// [`Decimal`](rust_decimal::Decimal) for [`Dec`].
    pub fn raw(self) -> R::Raw;
}

impl<C: StaticCurrency, R: Store> Money<C, R> {
    pub fn currency(self) -> &'static Currency<'static> {
        C::INFO
    }

    /// Copy `C::INFO` beside this amount.
    pub fn to_any(self) -> AnyMoney<'static, R>;
}
```

Adding `Money<Usd, _>` to `Money<Eur, _>` does not compile. A static `Money<C, _>` has no `CurrencyMismatch`.

[`parse_amount`](crate::Money::parse_amount) accepts an optional `+` or `-`, one dot, plus a `Round`. `"+1.5"` is the same as `"1.5"`; `"+.5"` is `0.5`; `"+1."` is `"1."`. Shorthand `".5"` is zero plus the fraction (`0.5` at the scale of the fractional digits; on `Dec` that is scale 1). `"1."` is the integer with no fractional digits (zeros toward the store scale; on `Dec` the stored scale is 0). A missing fraction without a dot is zeros, so `"1"` at scale 2 is `100` for every mode. Extra fractional digits are rounded into the scale. Rejects a bare `"+"`, `"+."`, stacked signs (`"++1"`, `"+-1"`, `"-+1"`), underscores, exponent letters (`e`/`E`), grouping separators, interior or surrounding whitespace, a lone `"."`, and `"-."`. Strict serde deserialization keeps exact fractional length and does not use these shorthands. `"1.005"` at scale 2 is `100.5` minor units: `HalfUp` yields `101`, `HalfEven` yields `100`. `"-1.9"` at scale 0 with `Down` is `-1`. The same text with `Unnecessary` is `Inexact`, because a nonzero digit would be discarded. `"1.990"` at scale 2 with `Unnecessary` is `199`: a trailing zero is not a discarded digit. `parse_amount` rejects currency codes, spaces, and thousands separators in the amount. [`parse`](crate::Money::parse) is the inverse of [`Display`](core::fmt::Display): it requires `CODE amount` with a single ASCII space and a case-sensitive code match. `display_amount()` at scale 2 for `-199` minor is `"-1.99"`. Display for a static amount is the code, a space, and that text: `USD 19.99`, `USD -1.99`, `JPY 500.

### `CurrencyGuard`

An unknown currency is not a type yet. `Currency::find(code)` recovers the registered code and scale. `karats::generativity::make_guard!` then mints a lifetime that no other guard shares. `CurrencyGuard` binds those two together. Amounts minted by that guard are `Money<BrandedCurrency<'id>, _>`. The brand is the lifetime. The amount is still only the raw value.

```rust
/// Zero-sized. Invariant in `'id` because it holds `Id<'id>`.
/// No public constructor. Only `CurrencyGuard` mints one.
pub struct BrandedCurrency<'id> {
    _brand: PhantomData<Id<'id>>,
}

impl<'id> CurrencyKind for BrandedCurrency<'id> {}

pub struct CurrencyGuard<'id, 'a, R: Store = Minor<i64>> {
    id: Id<'id>,
    currency: Currency<'a>,
    _store: PhantomData<fn(R) -> R>,
}

impl<'id, 'a, R: Store> CurrencyGuard<'id, 'a, R> {
    pub fn with_store<S: Store>(&self) -> CurrencyGuard<'id, 'a, S>;
    pub fn currency(&self) -> Currency<'a>;
    pub fn from_raw(&self, raw: R::Raw) -> Money<BrandedCurrency<'id>, R>;
    pub fn try_from_static<C: StaticCurrency>(&self, money: Money<C, R>) -> Result<Money<BrandedCurrency<'id>, R>, MoneyError>;
    pub fn try_into_static<C: StaticCurrency>(&self, money: Money<BrandedCurrency<'id>, R>) -> Result<Money<C, R>, MoneyError>;
    pub fn try_adopt<'other>(&self, other: &CurrencyGuard<'other, '_, R>, money: Money<BrandedCurrency<'other>, R>) -> Result<Money<BrandedCurrency<'id>, R>, MoneyError>;
    pub fn try_brand(&self, any: &AnyMoney<'_, R>) -> Result<Money<BrandedCurrency<'id>, R>, MoneyError>;
    pub fn to_any(&self, money: Money<BrandedCurrency<'id>, R>) -> AnyMoney<'a, R>;
}

impl<'id, 'a> CurrencyGuard<'id, 'a, Minor<i64>> {
    pub fn bind(guard: karats::generativity::Guard<'id>, currency: Currency<'a>) -> Self;
}

// Per store `R`: `zero`, `parse`, `parse_amount`, `try_sum`, `sum`, and `to_*` casts.
// Display and `display_amount` format the amount. There is no `format` method.
// `ToString` needs `alloc`. Default store after `bind` is `Minor<i64>`.
// `Minor<i64>` also has `from_major`.
```

`make_guard!` is the only safe way to obtain a `Guard`. Its `'id` is invariant, unique among trusted brands, and does not unify with `'static` or with the next `make_guard!`. `Id` is a zero-sized phantom. `CurrencyGuard` stores that `Id` and a copy of `Currency<'a>`. A branded `Money` stores neither. `size_of::<Money<BrandedCurrency<'id>, Minor<i64>>>()` is 8.

`from_raw`, `zero`, and `from_major` (on the default `Minor<i64>` guard) mint branded amounts. They are not on `BrandedCurrency` as `StaticCurrency`, and `BrandedCurrency` has no public constructor, so `Money::<BrandedCurrency<'static>>::from_minor(...)` is not a value anyone can build. `Money::try_sum` and `Iterator::sum` remain only for `Money<C: StaticCurrency, R>`. On a brand, each store's `CurrencyGuard<'_, '_, R>` exposes `try_sum` and `sum` that fold with `checked_add`; an empty iterator is that guard's `zero`. A forged `'static` brand would otherwise add with no currency behind it.

Each store has its own guard impl: `parse` and `to_*` mirror static `Money`, using the guard's `Currency` for scale where `C::INFO` would sit on a marker. Branded `Fixed` scale changes use `money.rescale::<TO>(round)` on the value (`C: CurrencyKind`), not a guard method. Switch stores with `with_store`.

Arithmetic on `Money<BrandedCurrency<'id>, R>` does not consult the guard. Two amounts of the same `'id` were minted or adopted by the same brand, so they share a code and a scale. `+` is a compile error across two brands. The check that two runtime currencies are the same currency happens once, in `try_adopt`, `try_brand`, `try_from_static`, or `try_into_static`, and compares code and scale. A mismatch is `CurrencyMismatch`. After `Ok`, the compiler carries the proof.

Opening the same code twice still produces two brands. Generativity does not intern currencies. `try_adopt` is how those two scopes meet.

```rust
let currency = *Currency::find(request.currency())?;

karats::generativity::make_guard!(g);
let guard = CurrencyGuard::bind(g, currency);
let price = guard.parse("USD 19.99", Round::Unnecessary)?;
let fee = guard.from_raw(50i64);
let total = price.checked_add(fee)?; // same 'id, no runtime currency check
assert_eq!(guard.to_any(total).display_amount().to_string(), "20.49");

karats::generativity::make_guard!(other);
let eur = CurrencyGuard::bind(other, *Currency::find("EUR")?);
let foreign = eur.from_raw(1i64);
// total + foreign does not compile
assert!(matches!(
    guard.try_adopt(&eur, foreign),
    Err(MoneyError::CurrencyMismatch)
));
```

The brand dies with the scope that called `make_guard!`. A function cannot return `Money<BrandedCurrency<'id>>` unless its caller owns that `'id`. What leaves the scope is the raw minor count, a static `Money<Usd, _>` via `try_into_static`, or an `AnyMoney` via `to_any`.

`parse` and `format` on a branded amount go through the guard for that store, because `BrandedCurrency` has no `INFO`. A static `Money<Usd, _>` does not need a guard. Its marker holds the `Currency`. A branded amount is not a serde type: the brand is a lifetime, and the code lives on the guard. Persist it by `try_into_static` or `to_any` first.

### `AnyMoney`

The unbranded value. It carries one `Currency` (code and scale) beside the amount, for a row that has left a guard or has not entered one. It still does not carry a numeric code or a symbol.

```rust
#[derive(Clone, Copy, Debug)]
pub struct AnyMoney<'a, R: Store = Minor<i64>> {
    currency: Currency<'a>,
    raw: R::Raw,
}

// One `impl` per store (`Minor<i64>`, `Minor<i128>`, `Fixed<_, SCALE>`, `Dec`), not a generic `R: Store`.
impl<'a> AnyMoney<'a, Minor<i64>> {
    pub fn zero(currency: Currency<'a>) -> Self;
    // … `from_minor`, `from_major`, `parse`, `format` (feature alloc), checked arithmetic,
    // sign/abs helpers, `Neg`, `Mul<Scl>` / `MulAssign<Scl>` when `ExactScaleBy<Scl>`, `PartialOrd` (on the struct) …
    pub fn try_into_static<C: StaticCurrency>(self) -> Result<Money<C, Minor<i64>>, MoneyError>;
    #[cfg(feature = "alloc")]
    pub fn split_vec(self, n: usize) -> Result<Vec<Self>, MoneyError>;
    #[cfg(feature = "alloc")]
    pub fn allocate_vec(self, weights: &[u32]) -> Result<Vec<Self>, MoneyError>;
}
// Same surface on `Minor<i128>` and `Fixed<_, SCALE>`; `Fixed` adds `rescale::<TO>`.
// `Dec` has `zero`, scalar `Mul` (`i64` and `Decimal`), no `split_vec` / `allocate_vec`.
```

`Eq` compares code, scale, and the raw value. `PartialOrd` compares the raw amount when currencies match and returns `None` on a mismatch (there is no `Ord`). `Hash` covers the currency (code and scale) and the raw amount. Every operation that takes a second `AnyMoney` compares code and scale and returns `CurrencyMismatch` when they differ. That is `checked_add`, `checked_sub`, `checked_rem`, and `try_sum`. Scalar multiply and divide, negation, split, and allocate have only one currency, so they copy it onto the result. `to_minor_*` reads that currency's scale. `AnyMoney` does not implement `allocate_vec` on `Dec` (variable decimal scale).

There is no `+` on `AnyMoney`. A currency mismatch must stay a `Result`. The same store is still a type error: `AnyMoney<Minor<i64>>` does not add to `AnyMoney<Minor<i128>>`. Scalar `*` and `*=` mirror `Money` per store, right-hand only (`amount * scalar`, not `scalar * amount`), with `S: ExactScaleBy<Scl>` (`i64` where exact; `Decimal` on `Dec` under the `decimal` feature). Exact-or-panic via `Round::Unnecessary`; scalar `*` never compares currencies.

`AnyMoney` is the mixed and stored form. `CurrencyGuard` is the form in which an unknown currency behaves like `Usd`: addition is a type check. Branding an `AnyMoney` is `try_brand`. Leaving the brand is `to_any`.

```rust
let usd = Money::<Usd>::from_minor(1_999);
assert_eq!(usd.raw(), 1_999);
assert_eq!(usd.to_string(), "USD 19.99");

let row = usd.to_any();
assert_eq!(row.currency().code(), "USD");
assert_eq!(row.currency().scale(), 2);
let doubled = row * 2i64;
let typed = row.try_into_static::<Usd>()?;

let eur = Money::<Eur>::from_minor(1).to_any();
assert!(matches!(row.checked_add(eur), Err(MoneyError::CurrencyMismatch)));
```

## Stores

```rust
pub trait Store: Copy + sealed::Sealed {
    type Raw: Copy;
}
```

Users do not implement `Store`. The three implementations are the supported representations.

### `Minor<I>`

Integer count of minor units, `10^(-C::INFO.scale())` of one major unit. This is dinero's `amount`, moneyphp's integer, and `safe-money`'s `Discrete`.

`I` is `i64` or `i128` in v1. The scale is not stored. It is read from `C::INFO` when formatting, parsing, or converting to another store.

### `Fixed<I, const SCALE: u8>`

Integer with an explicit scale, in powers of ten of the major unit. `Money<Usd, Fixed<i64, 4>>` can represent a tenth of a cent. `Money<Usd, Fixed<i64, 0>>` is whole dollars. Use this for fuel prices, FX intermediates, and tax bases that are finer than the cash unit.

`Minor<I>` and `Fixed<I, SCALE>` are different types even when `SCALE` equals `C::INFO.scale()`. Conversion is explicit. Adding them does not compile. This is Joda's `Money` versus `BigMoney` distinction, pushed into the type so a scale change cannot happen inside `+`.

`SCALE` is `0..=[`MAX_CURRENCY_SCALE`](crate::MAX_CURRENCY_SCALE)` (15), the same cap as [`Currency::new`](crate::Currency::new) and [`define_currency!`](crate::define_currency). Values above 15 fail the compile-time check on `Fixed`.

An exact rational store is not part of this crate. Rates that are not integers use a `rust_decimal::Decimal` scalar on `Minor`, `Fixed`, or `Dec`, and round once onto that store. `Dec`'s lattice is every 96-bit coefficient at a scale up to 28, so a product can land on a finer scale than either operand.

### `Dec`

`rust_decimal::Decimal` behind the `decimal` feature. Sixteen bytes. Scale lives inside the decimal, which is storage, not currency. This is the Joda `BigMoney` / JSR 354 `Money` path for callers who already speak `rust_decimal`.

`Eq` and `Hash` for `Dec` follow `rust_decimal::Decimal`: `1.0` and `1.00` compare and hash equal, and the stored scale is left alone so serde can keep trailing zeros. `from_raw` stores the value it is given. `Minor` and `Fixed` have no hidden scale.

Scalar multiplication and division on `Dec` are exact while the result fits in a `Decimal`: at most 28 fractional digits and a 96-bit coefficient. Past that limit they round once, from the exact rational, with the caller's `Round`. `Round::Unnecessary` is `Inexact` when that rounding would drop a nonzero digit. Scale 0 still not fitting in 96 bits is `Overflow`. Division by zero is `DivisionByZero`. `rust_decimal`'s `checked_mul` / `checked_div` are not used for these paths. Past 28 digits or 96 bits they round half-even on their own, which would ignore the caller and can round twice.

The exact product has scale `s_a + s_b` (`s_b = 0` for an `i64`) and coefficient `m_a * m_b`, trailing zeros included. `1.25 * 1.5 = 1.875`. A later factor keeps growing that scale (`1.875 * 1.1 = 2.0625`). A zero product keeps `s_a + s_b` when that is at most 28, and scale 28 when the sum is larger, because zero is exact at every scale. If the exact scale is above 28 or the coefficient does not fit in 96 bits, the scale shrinks to the largest scale at most 28 whose coefficient, after that one rounding, fits.

Division has no target scale. It starts at `s_a - s_b`, the mirror of a product's `s_a + s_b` (`s_b = 0` for an `i64`). A negative start is an integer shift, so the stored scale is 0 until the fraction needs places. `min_scale` is the smallest scale at which the reduced quotient is a finite decimal (the larger of the exponents of 2 and 5 in the reduced denominator). An exact quotient uses `max(s_a - s_b, min_scale, 0)` and is not padded to 28. A zero dividend is exact at every scale, so it keeps that same start: `0.00 / 4 = 0.00`, and `0.00 / 1.500 = 0`.

| Quotient | Start | Result |
|---|---:|---|
| `10.00 / 4` | 2 | `2.50` |
| `10.00 / 4.0` | 1 | `2.5` |
| `1.50 / 0.50` | 0 | `3` |
| `10 / 4` | 0 | `2.5` |
| `1 / 8` | 0 | `0.125` |
| `1.0 / 8` | 1 | `0.125` |
| `10.00 / 2` | 2 | `5.00` |
| `1 / 0.01` | −2 | `100` |

If that coefficient does not fit in 96 bits, the scale is lowered only while the quotient stays exact, to the largest scale that fits. If the quotient does not terminate by 28 digits, or the exact coefficient never fits, the result is one rounding of the exact quotient at the largest scale at most 28 that fits. `1 / 3` and `2 / 3` are that rounding at 28 decimal places.

`Display` and serde write the scale the arithmetic stored. `1.25 * 1.5` displays as `USD 1.875` and serializes as `"1.875"`. `Eq` and `Hash` still ignore that scale, so `2.50` and `2.5` compare and hash equal.

`Round::HalfEven` uses the same tie test as `rust_decimal`: twice the remainder against the divisor, and a tie keeps the even digit. The rounded number matches. The scale above is the one `Dec` stores. `rust_decimal` agrees on an exact quotient whose scale is already `s_a - s_b` (`10.00 / 4.0` is `2.5` in both). When it has to generate more digits it does so in chunks of nine and can leave one trailing zero (`1 / 2` is `0.5` here and `0.50` there). A zero factor there is scale 0; a zero product here keeps `s_a + s_b`. `Eq` treats those as the same amount.

### Casting

There is no generic `cast`. Each store exposes `to_*` methods only when the target store differs (for example `Minor<i64>` → `Minor<i128>`, `Dec` → `Minor<i64>`). Same-store identity casts are not provided: use the value as-is. Widening the scale is exact or it returns `Overflow`. Narrowing uses `round`. `Round::Unnecessary` returns `Inexact` when any digit would be discarded. A branded amount has no `INFO`, so a cast that needs the currency scale is a method on `CurrencyGuard`.

`to_dec` on `Minor`, `Fixed`, and `Dec` takes a [`Round`](crate::Round): the integer coefficient is scaled into `Dec` with that mode, or the call returns `Overflow` / `Inexact` when the value does not fit.

```rust
fn to_minor_i64(self, round: Round) -> Result<Money<C, Minor<i64>>, MoneyError>;
fn to_minor_i128(self, round: Round) -> Result<Money<C, Minor<i128>>, MoneyError>;
fn to_fixed_i128<const SCALE: u8>(self, round: Round) -> Result<Money<C, Fixed<i128, SCALE>>, MoneyError>;
```

`to_minor_i128` from `Minor<i64>` and `to_minor_i64` from `Minor<i128>` widen or narrow without a `Round`. `Fixed<i64, SRC>` has no `to_fixed_i64`; change scale with `rescale`.

`rescale` on `Fixed` changes the fixed scale at the same integer width (`C: CurrencyKind`):

```rust
fn rescale<const TO: u8>(self, round: Round) -> Result<Money<C, Fixed<I, TO>>, MoneyError>;
```

All other store changes (`to_minor_*`, cross-width `to_fixed_*`, `to_dec`) are on `Money<C: StaticCurrency, _>` and on matching `CurrencyGuard` methods for brands.

## Rounding

Rounding is an argument of the operation that needs it. It is not stored in the value, and it is not a type parameter. A type parameter would infect every signature; a stored mode would cost memory and make `+` depend on policy.

Names follow `java.math.RoundingMode`. Two extra tie modes come from moneyphp, because on negative amounts "away from zero" and "toward +∞" disagree. `HalfOdd` is omitted.

The contract, as a move from the exact value to an integer. Ties are the `.5` rows. Non-ties are the last two rows.

| Value | HalfEven | HalfUp | HalfDown | HalfCeiling | HalfFloor | Up | Down | Ceiling | Floor |
|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 1.5 | 2 | 2 | 1 | 2 | 1 | 2 | 1 | 2 | 1 |
| 2.5 | 2 | 3 | 2 | 3 | 2 | 3 | 2 | 3 | 2 |
| -1.5 | -2 | -2 | -1 | -1 | -2 | -2 | -1 | -1 | -2 |
| -2.5 | -2 | -3 | -2 | -2 | -3 | -3 | -2 | -2 | -3 |
| 1.1 | 1 | 1 | 1 | 1 | 1 | 2 | 1 | 2 | 1 |
| -1.1 | -1 | -1 | -1 | -1 | -1 | -2 | -1 | -1 | -2 |

- `HalfEven`: nearest, ties to even. Default suggestion for financial display. IEEE 754 roundTiesToEven.
- `HalfUp`: nearest, ties away from zero. Java `HALF_UP`. Commercial "schoolbook" rounding.
- `HalfDown`: nearest, ties toward zero. Java `HALF_DOWN`.
- `HalfCeiling`: nearest, ties toward +∞. moneyphp `ROUND_HALF_POSITIVE_INFINITY`.
- `HalfFloor`: nearest, ties toward −∞. moneyphp `ROUND_HALF_NEGATIVE_INFINITY`.
- `Up`: away from zero if any discarded digit is nonzero. Java `UP`.
- `Down`: toward zero. Java `DOWN`, `safe-money` `Truncate`.
- `Ceiling`: toward +∞. Java `CEILING`, `safe-money` `Ceiling`.
- `Floor`: toward −∞. Java `FLOOR`, `safe-money` `Floor`.
- `Unnecessary`: `Ok` only when the discarded part is zero. Otherwise `Inexact`. Java `UNNECESSARY`.

`Display` formats at the store's scale and does not round and does not mutate. This avoids the `rusty_money` footgun where display quietly half-even-rounds to `C::INFO.scale()` while the stored value still has more digits. Callers who want that display can round first.

Integer implementation rule, so the modes do not drift: fold the scalar's sign into the numerator, reject a zero denominator, then compare `2 * |remainder|` with the divisor to detect ties. No `f64` in the decision.

## Scalars

One sealed store capability, parameterized by scalar type. Callers do not implement it in v1.

```rust
pub trait ScaleBy<Scl: Copy>: Store + sealed::Sealed {
    fn checked_mul_raw(raw: Self::Raw, scalar: Scl, round: Round) -> Result<Self::Raw, MoneyError>;
    fn checked_div_raw(raw: Self::Raw, scalar: Scl, round: Round) -> Result<Self::Raw, MoneyError>;
}
```

`ScaleBy` is only a static-dispatch bound so `checked_mul` / `checked_div` keep one name per store while each store implements scaling on its own raw type. There is no `Factor` enum, tagged union, or scalar-to-intermediate conversion layer: an `i64` multiplies as an integer, and a `Decimal` reads its mantissa and scale.

```rust
pub trait ExactScaleBy<Scl: Copy>: ScaleBy<Scl> {}
```

`ExactScaleBy` is a marker: the store/scalar pair multiplies exactly without a [`Round`]. It enables `money * scalar` and `money *= scalar` on [`Money`]. Integer stores implement `ExactScaleBy<i64>` only; `Dec` also implements `ExactScaleBy<Decimal>`. `Decimal` on `Minor` / `Fixed` implements `ScaleBy` but not `ExactScaleBy`, so those products require `checked_mul` with an explicit mode.

```rust
impl<C: CurrencyKind, S: Store> Money<C, S> {
    pub fn checked_mul<Scl: Copy>(self, scalar: Scl, round: Round) -> Result<Self, MoneyError>
    where S: ScaleBy<Scl>;
    pub fn checked_div<Scl: Copy>(self, scalar: Scl, round: Round) -> Result<Self, MoneyError>
    where S: ScaleBy<Scl>;
}
```

`Mul` is exact-or-panic and right-hand only (`price * 3`): `S: ExactScaleBy<Scl>`. Use it for integer quantities and exact `Dec` products. `checked_mul` with an explicit mode is the right call for tax, FX, and `Decimal` on integer stores.

| Scalar | Multiply | Divide | Notes |
|---|---|---|---|
| `i64` | Exact on `Minor` and `Fixed`, or `Overflow`. On `Dec`, exact at the same scale while the coefficient fits in 96 bits; otherwise one rounding (see `Dec`) | Always takes `Round` | `price * 3` via `Mul` (`ExactScaleBy<i64>`). Other integer widths are not scalars. |
| `rust_decimal::Decimal` | Takes `Round` on `Minor` / `Fixed` / `Dec` | Takes `Round` | Feature `decimal`. `Dec` is a store marker, not a scalar. On `Dec` the product scale is the sum of the scales while that result fits. |

`f64` is not a supported scalar. There is no approximate float scalar.

`Percent` is not a type, and neither is a basis-point newtype. Under the `decimal` feature, `Decimal::new(875, 4)` is 8.75%. The same rate as an allocation is the weight pair `[875, 9125]`. A percent literal cannot say whether `8` means 8% or 8.5%.

`std::ops::Mul` is the exact product on the right (`money * scalar`). It does not take a `Round` and it does not round. On `Minor`, `Fixed`, and `Dec` that is `i64` when `ExactScaleBy<i64>` holds; on `Dec` it is also `rust_decimal::Decimal` via `ExactScaleBy<Decimal>`. There is no `Mul<Money<_>> for i64` or `for Decimal`. The operator panics when the exact product does not fit: on `Dec`, when the coefficient does not fit in 96 bits, or the scale does not fit in 28 without dropping a nonzero digit. A product that fits after dropping trailing zeros does not panic (`(2^96 - 1) * 10` at scale 1 is that coefficient at scale 0). A `Decimal` scalar on `Minor` or `Fixed` has no `Mul`: that product can leave the fixed lattice, and the operator must not invent a rounding mode. Call `checked_mul` with an explicit `Round`. There is no `Div` impl for scalars. `price / 2` would have to invent a rounding mode. The call is `price.checked_div(2, Round::HalfEven)` or, when a remainder is forbidden, `price.checked_div(2, Round::Unnecessary)`.

`Round` on an `i64` multiply of `Minor` or `Fixed` is accepted and has nothing to do when the product fits. `Round::Unnecessary` still succeeds. Overflow is still `Overflow`. On `Dec` the same multiply can reduce the scale and round once; see above. `checked_mul` / `checked_div` with an explicit `Round` cover every approved scalar and store pair.

Scalar mul/div is specialized per store/scalar pair. Integer×`i64` uses native `checked_mul` / `checked_div` plus remainder for rounding. `Decimal` on `Minor` and `Fixed` uses mantissa and `10^scale`, then one `finish_*` call onto that store's coefficient. `Dec` multiplies and divides in wide integers and rounds once from the exact rational; it does not call `rust_decimal`'s `checked_mul` / `checked_div`. `Dec` add/sub/rem still call `rust_decimal`'s by-value `checked_add` / `checked_sub` / `checked_rem`. `round` holds only the [`Round`] policy and `half_u128` / `should_bump`; finish and wide integer helpers live in `math`. No bigint crate in the library build. Dev tests may use `num-bigint` as a rounding oracle.

## Money with money

Same marker, same store. Different stores are a compile error until the caller casts. The bound is `CurrencyKind`, so a branded amount adds, subtracts, and divides by a scalar the same way `Money<Usd, _>` does. `from_major`, `try_sum`, and all `to_*` on static `Money` require `StaticCurrency` as the API rule (currency scale comes from `C::INFO` where the conversion needs it; widen/narrow between minor widths and same-width `Fixed::rescale` only need store scales). Branded casts use `CurrencyGuard::to_*` per store. `Fixed::rescale` is `CurrencyKind` on the value itself.

```rust
impl<C: CurrencyKind, R: Store> Money<C, R> {
    pub fn checked_add(self, rhs: Self) -> Result<Self, MoneyError>;
    pub fn checked_sub(self, rhs: Self) -> Result<Self, MoneyError>;
    pub fn checked_neg(self) -> Result<Self, MoneyError>;

    /// Remainder of `self / rhs` in this store. Same sign convention as Rust `%`
    /// (sign follows `self`). `rhs == 0` is `DivisionByZero`.
    pub fn checked_rem(self, rhs: Self) -> Result<Self, MoneyError>;
}

impl<C: StaticCurrency, R: Store> Money<C, R> {
    pub fn try_sum(iter: impl IntoIterator<Item = Self>) -> Result<Self, MoneyError>;
}

impl<C: StaticCurrency, R: Store> Sum for Money<C, R> {
    fn sum<I: Iterator<Item = Self>>(iter: I) -> Self; // panics like `+`
}
```

Operators panic on overflow in every profile, including release. There is no operator for division. `checked_div` and `checked_rem` return `DivisionByZero`.

| Expression | Output | When it panics |
|---|---|---|
| `a + b`, `a - b`, `-a`, and `+=` / `-=` | `Money<C, R>` | Overflow, including `-i64::MIN` |
| `a * n` for an `i64` scalar, and `*=` | `Money<C, R>` | Overflow. On `Dec`, also when the exact product's scale does not fit without dropping a nonzero digit |
| `a * d` for a `Decimal` on `Dec`, and `*=` | `Money<C, Dec>` | The exact product's coefficient or scale does not fit |

There is no `n * a` and no `d * a`. Multiplication is right-hand only.

`a * b` and `a / b` for two monies do not compile. The product of two amounts of currency `C` is not an amount of `C`. `safe-money` documents the same refusal and implements `*` only as scalar multiplication. Quantity is a scalar (`price * 3`). The remainder of one amount divided by another is `checked_rem`, moneyphp's `mod`.

`+` and `-` panic rather than wrap. `i64` wraps in release builds. Money must not. Callers who can recover use `checked_add`. Saturating and wrapping arithmetic are not in v1.

`Eq`, `Ord`, `Hash`, `is_zero`, `is_positive`, `is_negative`, `signum`, and `checked_abs` are defined within one `Money<C, R>`. `Ord` compares the stored amounts. `Dec` compares numerically, following `rust_decimal`.

```rust
let price = Money::<Usd>::from_minor(1_999); // USD 19.99
let line = price * 3;                           // USD 59.97, or panic on overflow
let total = line.checked_add(price)?;
```

`from_minor`, `from_raw`, and `raw` are inherent methods on every store, as are `zero`, `checked_add`, `checked_sub`, and `checked_neg` for `Minor<i64>` and `Minor<i128>`. `Minor<i64>::from_major` is `Currency::major_to_minor`. `Minor<i128>::from_major` multiplies in `i128`, so a product that does not fit in `i64` still succeeds when it fits in `i128`.

```rust
impl<C: StaticCurrency> Money<C, Minor<i64>> {
    pub fn zero() -> Self;
    pub fn from_minor(minor: i64) -> Self;
    pub fn from_raw(raw: i64) -> Self;
    pub fn raw(self) -> i64;
    pub fn from_major(major: i64) -> Self;
    pub fn checked_add(self, rhs: Self) -> Result<Self, MoneyError>;
}
```

`from_major(1)` for `Usd` is `100` minor units. It panics when the scaled major does not fit the store: `Minor<i64>` refuses `from_major(i64::MAX)` for USD, and `Minor<i128>` accepts it when the product fits in `i128`. Currency scale is `0..=15` ([`MAX_CURRENCY_SCALE`](crate::MAX_CURRENCY_SCALE)); `define_currency!` with scale `16` fails at compile time.

## Split and allocate

Both conserve the original amount. Parts sum to `self` exactly. This is Fowler's rule, moneyphp's rule, and dinero's rule.

`rusty_money` floors to a minor unit before splitting, so the parts can sum to less than the original. This API does not. `split` and `allocate` on `Minor` and `Fixed` require the value to already lie on that store's lattice, which it always does. On `Dec` they are not offered. The caller rounds to a lattice first, with a mode they chose, then splits. The conserved total is the value they split, which is the rounded one, and that fact is visible in the types:

```rust
let cash = Money::<Usd, Minor<i128>>::from_minor(800);
let parts = cash.split_array::<3>()?;
```

Equal split is the closed form of largest remainder with equal weights (one base share per part, leftover units to the lowest indices).

Largest remainder, computed in integers:

1. Reject `n == 0` (`SplitByZero`), an empty weight list (`EmptyAllocation`), or a weight sum of 0 (`ZeroWeightSum`). If `allocate_into`'s `weights` slice length does not match `out`, panic.
2. Take the absolute amount with `unsigned_abs()`, then restore sign with `fit_i64_u64` / `fit_i128_u128` so `i64::MIN` and `i128::MIN` split and allocate without negating `MIN`.
3. For each weight `w_i` and total `W`, the base share is `(amount * w_i) / W` and the lost remainder is `(amount * w_i) % W`, using a wide multiply (`i128` for `i64` amounts; checked 256-bit for `i128` amounts).
4. Hand one unit of the original sign to the shares with the largest lost remainder, until the leftover units are gone. Ties break toward the lower index.
5. A zero weight has remainder 0. It receives 0 and never receives a leftover unit. The sum of remainders is `leftover * W`, and each remainder is `< W`, so there are always enough positive remainders to place every leftover unit.

moneyphp's own example is the spec, not an anecdote. Five cents allocated by `[70, 30]` is `[4, 1]`. Allocated by `[30, 70]` it is `[2, 3]`. Both fractions are `0.5`, so the earlier index wins the leftover cent. Eight hundred cents split in three is `[267, 267, 266]`.

Negative amounts use the same path on the absolute value and then restore the sign. Splitting `-5` cents in two yields `[-3, -2]`, not a floor-divide result. The parts sum to `-5`, and no part flips sign.

```rust
impl<C: CurrencyKind, I> Money<C, Minor<I>> {
    pub fn split_array<const N: usize>(self) -> Result<[Self; N], MoneyError>;
    pub fn split_into(self, out: &mut [Self]) -> Result<(), MoneyError>;
    pub fn allocate_into(self, weights: &[u32], out: &mut [Self]) -> Result<(), MoneyError>;

    #[cfg(feature = "alloc")]
    pub fn split_vec(self, n: usize) -> Result<Vec<Self>, MoneyError>;
    #[cfg(feature = "alloc")]
    pub fn allocate_vec(self, weights: &[u32]) -> Result<Vec<Self>, MoneyError>;
}
```

The same methods exist for `Fixed<I, SCALE>`. Weights are `u32`. A percentage is a weight (`[875, 9125]` for 8.75% and the rest), not an `f64`. `split_into` and `allocate_into` do not allocate, so they work in `no_std`. `allocate_into` requires `weights.len() == out.len()`; a mismatch is a programmer error and panics.

## Errors

```rust
#[non_exhaustive]
pub enum MoneyError {
    Overflow,
    DivisionByZero,
    Inexact,
    /// Malformed amount text or serde `amount`.
    InvalidAmount,
    SplitByZero,
    /// `allocate` was given no weights (not a length mismatch with `out`).
    EmptyAllocation,
    ZeroWeightSum,
    /// Code is not registered or empty, or [`Currency::try_new`] rejected the code or scale.
    InvalidCurrency,
    /// Code or scale differs. Produced by `AnyMoney`'s two-amount checked ops and `try_sum`,
    /// by `try_into_static` on `AnyMoney`, and by `CurrencyGuard::try_adopt`, `try_brand`, `try_from_static`, `try_into_static`.
    /// Two static markers, or two different brands, never get this far: those sums do not compile.
    CurrencyMismatch,
}
```

A static `Money<C, _>` and a `Money<BrandedCurrency<'id>, _>` have no currency-mismatch path on `+`. Those mismatches are type errors. `CurrencyMismatch` is the single runtime comparison of code and scale, on `AnyMoney` and at the guard's adopt/brand boundary. `Inexact` is `Round::Unnecessary` when a digit would be discarded, including `parse`. `InvalidAmount` is malformed amount input (including strict serde `amount` text). `InvalidCurrency` is `Currency::find` missing a code (or an empty lookup string), [`Currency::try_new`] rejecting code or scale, and `AnyMoney` serde when the `currency` field is unknown. `EmptyAllocation` is only an empty weight list, not `weights.len() != out.len()`.

`MoneyError` is `Copy`. It does not allocate, and it does not format a currency name into itself. The call site can read `C::INFO` when it wants the code.

## Format, parse, serde

Phase 4, after the arithmetic is settled.

`Display` for a static amount is karat's form: the code, a space, and `display_amount()`. Examples: `USD 19.99`, `USD -1.99`, `JPY 500`, `BHD 1.234`. No thousands separator, no symbol, and no locale. Symbols stay in a separate formatting crate, which is where karats already puts them.

`Currency::parse` (crate-internal) is amount-only text. `Money::parse`, `AnyMoney::parse`, and `CurrencyGuard::parse` take display text `CODE amount` with a single ASCII space, a case-sensitive code match to the expected currency, and a `Round`. A missing tag, bad spacing, or malformed amount is [`MoneyError::InvalidAmount`]; a present code that does not match the expected currency is [`MoneyError::CurrencyMismatch`]. `FromStr` on `Money` calls `parse` with [`Round::Unnecessary`] only (same shape as `Display`, no bare amounts). `AnyMoney::from_str` is `parse_registered` with [`Round::Unnecessary`]: tagged text like `parse`, but the currency comes from [`Currency::find`] (unknown → `InvalidCurrency`). `AnyMoney::parse(currency, …)` still requires the caller to supply the currency and checks the tag against it. A nonzero digit past the scale with `Unnecessary` is still `Inexact`.

| Situation | `Money::parse` / `FromStr` | `AnyMoney::parse` | `AnyMoney::FromStr` |
|---|---|---|---|
| No `CODE ` prefix / bare amount | `InvalidAmount` | `InvalidAmount` | `InvalidAmount` |
| Extra space / no amount / amount contains space | `InvalidAmount` | `InvalidAmount` | `InvalidAmount` |
| Malformed number | `InvalidAmount` | `InvalidAmount` | `InvalidAmount` |
| Known code, wrong currency (static) | `CurrencyMismatch` | `CurrencyMismatch` when `currency` matches code | — |
| Code tag not in registry (exact) | — | — | `InvalidCurrency` |
| Wrong-case code tag | `CurrencyMismatch` | `CurrencyMismatch` | `InvalidCurrency` |

Serde, behind the `serde` feature, writes a currency code and the amount at the store's scale. The amount is a string so trailing zeros survive. No rounding happens on this path. The fractional length is the scale.

```json
{ "currency": "USD", "amount": "123.50" }
```

| Value | Store scale | `amount` |
|---|---:|---|
| `Money<Usd, Minor<i64>>` of 12350 | 2, from `Usd` | `"123.50"` |
| `Money<Jpy, Minor<i64>>` of 123 | 0 | `"123"` |
| `Money<Usd, Fixed<i64, 4>>` of 1234567 | 4 | `"123.4567"` |
| `Money<Usd, Dec>` stored as `123.50` | 2, inside the decimal | `"123.50"` |
| `Money<Usd, Dec>` stored as `123.5000` | 4, inside the decimal | `"123.5000"` |

`Minor` uses `C::INFO.scale()`. `Fixed<I, SCALE>` uses `SCALE`, which may be finer than the currency. `Dec` writes however many fractional digits the decimal currently stores. Scale 0 has no decimal point. A negative amount keeps the minus. Zero is written without one: `"0.00"` for scale 2.

Deserialization accepts that string only when the fractional length is exactly the destination scale. `"123.5"` and `"123.500"` do not decode into a scale-2 store. That is `InvalidAmount`. Digits are not rounded to make them fit. `Dec` keeps the string's scale only while it fits in `rust_decimal`'s limits (scale ≤ 28, 96-bit coefficient); beyond that, exact trailing zeros may be dropped and a nonzero digit is `Inexact` (no rounding).

`Deserialize` for typed `Money<C, _>` compares the `currency` string to `C::INFO.code()` (exact, case-sensitive). It does not call `Currency::find`. The strict `amount` scale comes from `C::INFO.scale()` on `Minor` and from the `Fixed` const `SCALE` on `Fixed`; mismatching code is `CurrencyMismatch`.

`Deserialize` for `AnyMoney<'a, R>` keeps the lifetime parameter: JSON resolves the currency with `find`, then builds `AnyMoney::from_raw(*found, raw)` so the amount borrows the registered `Currency<'static>` through `'a` (for example `AnyMoney<'static, _>` when `'a` is `'static`). Into `AnyMoney<Minor<_>>` the found currency supplies both the code and the required scale. Into `AnyMoney<Fixed<_, SCALE>>` the code still comes from `find`, and the string's scale must be `SCALE`. An unknown code is `InvalidCurrency`.

`Money<BrandedCurrency<'id>, _>` does not implement `Serialize` or `Deserialize`. A brand cannot be rebuilt from a code. Call `to_any` or `try_into_static` before encoding.

## Exchange, later

Not in the first implementation. The types are fixed now so FX does not require a second money type.

```rust
pub struct Rate<From: StaticCurrency, To: StaticCurrency> {
    num: u128,
    den: u128,
}

impl<A: StaticCurrency, B: StaticCurrency> Rate<A, B> {
    pub fn convert<I>(
        self,
        amount: Money<A, Minor<I>>,
        round: Round,
    ) -> Result<Money<B, Minor<I>>, MoneyError>;

    pub fn inverse(self) -> Rate<B, A>;
}
```

A rate is the only runtime data. `From` and `To` are zero-sized. `inverse` swaps the fraction and the type parameters. Composition can wait.

## Crate shape

Working name: `typed_money`. The name is not part of the API contract.

```
src/
  lib.rs            re-exports
  currency.rs       Currency, CurrencyKind, StaticCurrency, define_currency!
  guard.rs          CurrencyGuard, BrandedCurrency
  money.rs          Money
  any_money.rs      AnyMoney
  amount_display.rs amount text without the currency code
  iso.rs            generated ISO 4217 zero-sized currencies
  error.rs
  round.rs          Round, half_u128, should_bump
  text.rs           parse and display amount strings
  serde_impl.rs     feature = "serde"
  store/
    mod.rs          Store, ScaleBy, ExactScaleBy
    minor.rs
    fixed.rs
    dec.rs          feature = "decimal"
    split.rs        largest-remainder split and allocate
  math/
    mod.rs          fit_i64_u64, fit_i128_u128, gcd_u128 (decimal)
    pow10.rs
    u256.rs
    div.rs          finish_* (decimal), div_i64_i64, div_i128_i64
    rescale.rs
    dec.rs          feature = "decimal"; Dec × scalar raw arithmetic
    mantissa.rs     feature = "decimal"; integer stores × Decimal
```

`Rate` is not implemented. There is no `rate.rs`.

Edition 2024. MSRV 1.85. No unstable features, in particular no `generic_const_exprs`. The default dependency is `generativity` 1.2 (`no_std`, no allocation). `karats::generativity` re-exports only `Guard` and the `make_guard!` macro (`Id`, `Guard::new`, and the rest of the crate stay private). The runtime registry is a single installed slice in `registry.rs`; `Currency::find` scans it. For `wasm32-unknown-unknown`, default features work and `set_registry!` is available (pointer atomics). On targets without atomics (for example `thumbv6m-none-eabi`), use `set_registry_unchecked` before any lookup.

```
[features]
default = ["std", "iso"]
std = ["alloc", "serde?/std", "rust_decimal?/std"]
alloc = ["serde?/alloc"]
iso = []
decimal = ["dep:rust_decimal"]
serde = ["dep:serde", "alloc"]
```

Core is `no_std`. `alloc` turns on `Vec` split/allocate. `iso` is only a list of zero-sized impls; monomorphization still happens per currency the caller names.

## Build order

Each phase is independently testable and does not add a type that a later phase would have to break.

**0. Layout and minor units.** `Currency` (code and scale only), `StaticCurrency`, `BrandedCurrency`, `CurrencyGuard::bind` on `karats::generativity::make_guard!`, `Money`, `AnyMoney`, `define_currency!(Usd, "USD", 2)`, `Minor<i64>`, `Minor<i128>`. `from_minor` and `zero` for static markers. The same constructors for a brand exist only on the guard. `Money::raw()` exposes the store value (`i64`, `i128`, or `Decimal`); `Currency::scale()` is the decimal places. `scale` is not named `minor_units` anywhere in the public API. `try_into_static`, `try_adopt`, `try_brand`. `AnyMoney::checked_neg`, `checked_add`, and `checked_sub`. Compile-fail tests: `Usd` plus `Eur`, two different brands added, `Minor<i64>` plus `Minor<i128>`, `BrandedCurrency` constructed outside the guard. Const assertions: `size_of::<Usd>() == 0`, `size_of::<Money<Usd, Minor<i64>>>()` and `size_of::<Money<BrandedCurrency, Minor<i64>>>()` equal `size_of::<i64>()`, `Money` is `transparent`. `Usd::INFO.scale() == 2`. `Currency::find("USD")` is that same entry. `Currency::find("usd")` and `Currency::find("NOPE")` are `InvalidCurrency`. `AnyMoney` add of USD and EUR, and `try_adopt` across those codes, return `CurrencyMismatch`. Overflow at `i64::MAX`. The default container is `i64`. `i32` cents stop near $21,474,836.47.

**1. Rounding and `i64` scalars.** The ten modes, tested against the table above for several scales and both signs. `ScaleBy<i64>` and `ExactScaleBy<i64>`. `checked_div`, `checked_mul`, strict `Mul` on the right (`price * 3`). The same scalar ops on `AnyMoney`. `Fixed<I, SCALE>`, `rescale`, `cast`. `Round::Unnecessary`. `parse(text, round)`.

**2. Not in this crate.** An exact rational store and a ratio scalar were removed. There is no `Dense`, no `ratio()`, and no money÷money `checked_ratio`. `checked_rem` stays on the integer and decimal stores.

**3. Split and allocate.** One largest-remainder function. `split_array`, `split_into`, `allocate_into`, including on `AnyMoney`, which copies its `Currency` onto every part. `Vec` variants behind `alloc`. Properties: parts sum to the input; equal split differs by at most one minor unit; a zero weight stays zero; the five-cent `[70, 30]` case; negative amounts keep their sign; `n == 0` errors.

**4. ISO, text, serde.** Checked-in ISO 4217 table as `define_currency!(Usd, "USD", 2)` lines, code and scale only (`Htg` for HTG, not `HtG`), each one visible to `Currency::find`. `parse` with a `Round`, `Display`, and `display_amount()`. Serde writes `{ "currency", "amount" }` with the amount string padded to the store scale. `BrandedCurrency` does not implement it. `AnyMoney<'a, R>` of `Minor`, `Fixed`, and `Dec` implements serde with that lifetime.

**5. Optional decimal store and scalar.** `Dec` as a store. `rust_decimal::Decimal` as a scalar under the same feature. `Mul` for `i64` and for `Decimal` on `Dec` panics unless the product is exact. A `Decimal` scalar on `Minor` / `Fixed` rounds onto that lattice through `checked_mul`. On `Dec`, mul and div are exact up to 28 decimal places and one rounding with the caller's mode after that.

**6. Rates.** `Rate<A, B>::convert` for `Minor`, using the same per-scalar multiply-then-round as `ScaleBy` (there is no shared `mul_div_round`).

## Testing

- The rounding table is exhaustive for the six values above, at scales 0, 2, and 3, for every mode. A second oracle is `BigDecimal` or Python `decimal` with the matching `ROUND_*` constant, used from a dev-only test, not as a dependency of the library.
- `checked_add` commutes when both sides succeed.
- `checked_sub` then `checked_add` is the identity when neither overflows.
- `*` with an integer scalar then `checked_div` with `Round::Unnecessary` is the identity when the amount is divisible.
- Split and allocate sum to the input, including negatives and a zero weight.
- `size_of` and `align_of` match `Raw` for every store.
- Compile-fail: cross-currency add, add across two `make_guard!` brands, cross-store add, `money * money`, `money / money`, scalar `Div`, a branded `from_minor`, `from_major`, or `from_raw` that does not go through the guard, `define_currency!` with scale 16, `Serialize` on `BrandedCurrency`.
- Division by zero, empty allocate, `i64::MIN` absolute value, BHD scale 3, JPY scale 0.

`proptest` is a dev-dependency. It is not required to understand the library.

## Non-goals

- Locale and ICU formatting.
- A currency word inside `Money`.
- Storing a rounding mode, or making the mode a type parameter.
- `f64` as a normal scalar.
- `money * money` producing `Money`.
- Silent floor inside `split`.
- Saturating or wrapping arithmetic.
- Operator `Div` by a scalar.
- FX in the first implementation. `AnyMoney` is the mixed-currency value; conversion between currencies comes later, with `Rate`.
- An ISO numeric code or a currency symbol on `Currency`, `CurrencyGuard`, `Money`, or `AnyMoney`. Symbols stay in a formatting crate.
- Serde on `Money<BrandedCurrency<'id>, _>`. The brand is a lifetime.
- Interning generativity brands. The same code opened with two `make_guard!` calls is two types until `try_adopt`.
- A bigint dependency on the default build.
