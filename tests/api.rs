//! Behavioral tests for the public API in DESIGN.md.

use std::collections::hash_map::DefaultHasher;
use std::hash::Hash;
use std::mem::{align_of, size_of};
use std::panic::{AssertUnwindSafe, catch_unwind};

use karats::{
    AnyMoney, Bhd, Currency, CurrencyGuard, Eur, Fixed, Jpy, Minor, Money, MoneyError, Round, Usd,
    define_currency,
};

define_currency!(Fine19, "FN19", 19);
define_currency!(Wide38, "WD38", 38);

fn usd(minor: i64) -> Money<Usd> {
    Money::<Usd>::from_minor(minor)
}

#[test]
fn layout_matches_the_raw_word() {
    assert_eq!(size_of::<Usd>(), 0);
    assert_eq!(size_of::<Money<Usd, Minor<i64>>>(), size_of::<i64>());
    assert_eq!(align_of::<Money<Usd, Minor<i64>>>(), align_of::<i64>());
    assert_eq!(size_of::<Money<Jpy, Minor<i64>>>(), 8);
    assert_eq!(size_of::<Money<Bhd, Minor<i64>>>(), 8);
    assert_eq!(size_of::<Money<Usd, Minor<i128>>>(), 16);
    assert_eq!(size_of::<Money<Usd, Fixed<i64, 4>>>(), 8);
    assert_eq!(
        size_of::<Money<karats::BrandedCurrency<'static>, Minor<i64>>>(),
        size_of::<i64>()
    );
    // Transparent: a money value and its minor count are the same bytes.
    let value = usd(0x1234_5678);
    let bits: i64 = unsafe { std::mem::transmute(value) };
    assert_eq!(bits, 0x1234_5678);
}

#[test]
fn define_currency_info_is_registry_pointer() {
    use core::ptr;
    for (code, info) in [
        ("usd", Usd::INFO),
        ("jpy", Jpy::INFO),
        ("FN19", Fine19::INFO),
        ("WD38", Wide38::INFO),
    ] {
        assert!(ptr::eq(Currency::find(code).unwrap(), info), "{code}");
    }
}

mod define_currency_ptr_a {
    use core::ptr;
    use karats::{Currency, StaticCurrency, define_currency};
    define_currency!(Usd, "ZAA", 2);
    pub fn same_ptr() -> bool {
        ptr::eq(Currency::find("ZAA").unwrap(), Usd::INFO)
    }
}

mod define_currency_ptr_b {
    use core::ptr;
    use karats::{Currency, StaticCurrency, define_currency};
    define_currency!(Usd, "ZAB", 2);
    pub fn same_ptr() -> bool {
        ptr::eq(Currency::find("ZAB").unwrap(), Usd::INFO)
    }
}

#[test]
fn define_currency_same_name_different_modules_registry_pointers() {
    assert!(define_currency_ptr_a::same_ptr());
    assert!(define_currency_ptr_b::same_ptr());
    assert_eq!(define_currency_ptr_a::Usd::INFO.code(), "ZAA");
    assert_eq!(define_currency_ptr_b::Usd::INFO.code(), "ZAB");
}

#[test]
fn currency_lookup_is_case_insensitive_and_reports_conflicts() {
    assert_eq!(Currency::find("usd").unwrap(), Usd::INFO);
    assert_eq!(Currency::find("USD").unwrap().code(), "USD");
    assert_eq!(Currency::find("jpy").unwrap().scale(), 0);
    assert_eq!(Currency::find("BHD").unwrap().scale(), 3);
    assert_eq!(Currency::find("NOPE"), Err(MoneyError::InvalidCurrency));
    assert_eq!(Currency::find(""), Err(MoneyError::InvalidCurrency));
    assert_eq!(Usd::INFO.scale(), 2);
    assert_eq!(usd(1_999).to_string(), "USD 19.99");
    assert_eq!(Money::<Jpy>::from_minor(500).to_string(), "JPY 500");
    assert_eq!(Money::<Bhd>::from_minor(1_234).to_string(), "BHD 1.234");
}

#[test]
fn parse_uses_one_function_and_a_round() {
    let currency = *Usd::INFO;
    assert_eq!(currency.parse("1", Round::Down).unwrap(), 100);
    assert_eq!(currency.parse("1.005", Round::HalfUp).unwrap(), 101);
    assert_eq!(currency.parse("1.005", Round::HalfEven).unwrap(), 100);
    assert_eq!(currency.parse("1.990", Round::Unnecessary).unwrap(), 199);
    let jpy = *Jpy::INFO;
    assert_eq!(jpy.parse("-1.9", Round::Down).unwrap(), -1);
    assert_eq!(
        jpy.parse("-1.9", Round::Unnecessary),
        Err(MoneyError::Inexact)
    );
    assert!("19.99".parse::<Money<Usd>>().unwrap().minor() == 1_999);
    assert_eq!("USD 19.99".parse::<Money<Usd>>().unwrap().minor(), 1_999);
}

#[test]
fn checked_ops_overflow_and_operators_panic() {
    assert_eq!(usd(i64::MAX).checked_add(usd(1)), Err(MoneyError::Overflow));
    assert_eq!(usd(i64::MIN).checked_neg(), Err(MoneyError::Overflow));
    assert!(catch_unwind(AssertUnwindSafe(|| usd(i64::MAX) + usd(1))).is_err());
    assert!(
        catch_unwind(AssertUnwindSafe(|| usd(i64::MIN).abs().unwrap())).is_ok()
            || usd(i64::MIN).abs() == Err(MoneyError::Overflow)
    );
    let price = usd(1_999);
    let line = price * 3i64;
    assert_eq!(line.minor(), 5_997);
    assert_eq!(usd(5).checked_rem(usd(2)).unwrap().minor(), 1);
    assert_eq!(usd(-5).checked_rem(usd(2)).unwrap().minor(), -1);
    assert_eq!(
        usd(1).checked_div(0i64, Round::Down),
        Err(MoneyError::DivisionByZero)
    );
}

#[test]
fn casts_widen_exactly_and_narrow_with_round() {
    let fine = Money::<Usd, Fixed<i64, 4>>::from_fixed(19_9900);
    let minor = fine.to_minor_i64(Round::Unnecessary).unwrap();
    assert_eq!(minor.minor(), 1_999);
    let back = minor.to_fixed_i64::<4>(Round::Unnecessary).unwrap();
    assert_eq!(back.fixed(), 19_9900);
    let half = Money::<Usd, Fixed<i64, 3>>::from_fixed(1_005);
    let cents = half.to_minor_i64(Round::HalfEven).unwrap();
    assert_eq!(cents.minor(), 100);
    let up = half.to_minor_i64(Round::HalfUp).unwrap();
    assert_eq!(up.minor(), 101);
}

#[test]
fn split_and_allocate_conserve_the_total() {
    let mut parts = [usd(0), usd(0)];
    usd(5).allocate_into(&[70, 30], &mut parts).unwrap();
    assert_eq!(parts.map(|p| p.minor()), [4, 1]);
    usd(5).allocate_into(&[30, 70], &mut parts).unwrap();
    assert_eq!(parts.map(|p| p.minor()), [2, 3]);
    usd(-5).allocate_into(&[1, 1], &mut parts).unwrap();
    assert_eq!(parts.map(|p| p.minor()), [-3, -2]);
    assert_eq!(parts.iter().map(|p| p.minor()).sum::<i64>(), -5);

    let three = usd(800).split_array::<3>().unwrap();
    assert_eq!(three.map(|p| p.minor()), [267, 267, 266]);
    let mut zero_weight = [usd(0), usd(0)];
    usd(5).allocate_into(&[0, 1], &mut zero_weight).unwrap();
    assert_eq!(zero_weight.map(|p| p.minor()), [0, 5]);
    assert_eq!(
        usd(1).split_array::<0>().unwrap_err(),
        MoneyError::SplitByZero
    );
    assert_eq!(
        usd(1).allocate_into(&[0, 0], &mut parts),
        Err(MoneyError::ZeroWeightSum)
    );
    assert!(usd(i64::MIN).checked_add(usd(0)).is_ok());
    let halves = usd(i64::MIN).split_array::<2>().unwrap();
    assert_eq!(halves[0].minor() + halves[1].minor(), i64::MIN);
    assert_eq!(halves[0].minor(), halves[1].minor());
}

#[test]
fn guard_brands_do_not_unify_and_adoption_checks_code_and_scale() {
    let currency = *Currency::find("usd").unwrap();
    karats::generativity::make_guard!(g);
    let guard = CurrencyGuard::bind(g, currency);
    let price = guard.parse("19.99", Round::Unnecessary).unwrap();
    let fee = guard.from_raw(50i64);
    let total = price.checked_add(fee).unwrap();
    assert_eq!(guard.format(&total), "20.49");

    karats::generativity::make_guard!(other);
    let eur = CurrencyGuard::bind(other, *Eur::INFO);
    let foreign = eur.from_raw(1i64);
    assert_eq!(
        guard.try_adopt(&eur, foreign),
        Err(MoneyError::CurrencyMismatch)
    );

    let typed = guard.try_from_static(usd(199)).unwrap();
    let back = guard.try_into_static::<Usd>(typed).unwrap();
    assert_eq!(back.minor(), 199);
    let any = guard.to_any(guard.from_raw(7i64));
    assert_eq!(any.currency().code(), "USD");
    let rebound = any.try_bind::<Usd>().unwrap();
    assert_eq!(rebound.minor(), 7);

    assert_eq!(guard.try_sum([]).unwrap().raw(), 0);
    assert_eq!(guard.sum([]).raw(), 0);
    let items = [guard.from_raw(10i64), guard.from_raw(20i64)];
    assert_eq!(guard.try_sum(items).unwrap().raw(), 30);
    assert_eq!(guard.sum(items).raw(), 30);

    let quote = guard
        .with_store::<Fixed<i64, 4>>()
        .parse("19.9900", Round::Unnecessary)
        .unwrap();
    let back = guard
        .with_store::<Fixed<i64, 4>>()
        .to_minor_i64(quote, Round::HalfEven)
        .unwrap();
    assert_eq!(back.minor(), 1_999);
}

#[test]
fn guard_per_store_api_is_symmetric() {
    let currency = *Currency::find("usd").unwrap();
    karats::generativity::make_guard!(g);
    let guard = CurrencyGuard::bind(g, currency);

    let minor_i128 = guard.with_store::<Minor<i128>>();
    let wide = minor_i128.from_major(1).unwrap();
    assert_eq!(wide.raw(), 100);
    assert_eq!(
        minor_i128.parse("19.99", Round::Unnecessary).unwrap().raw(),
        1_999
    );
    assert_eq!(minor_i128.try_sum([]).unwrap().raw(), 0i128);
    assert_eq!(
        minor_i128
            .to_minor_i64(
                minor_i128.parse("1.00", Round::Unnecessary).unwrap(),
                Round::Unnecessary
            )
            .unwrap()
            .raw(),
        100
    );

    let fixed = guard.with_store::<Fixed<i64, 4>>();
    let via_major = fixed.from_major(1).unwrap();
    assert_eq!(via_major.raw(), 10_000);
    assert_eq!(
        fixed.parse("19.9900", Round::Unnecessary).unwrap().raw(),
        19_9900
    );
    assert_eq!(fixed.sum([]).raw(), 0);
    assert_eq!(
        fixed
            .to_minor_i64(
                fixed.parse("1.0000", Round::Unnecessary).unwrap(),
                Round::Unnecessary
            )
            .unwrap()
            .raw(),
        100
    );

    let fixed_wide = guard.with_store::<Fixed<i128, 4>>();
    assert_eq!(fixed_wide.from_major(1).unwrap().raw(), 10_000i128);
    assert_eq!(
        fixed_wide
            .to_fixed_i64::<4>(
                fixed_wide.parse("1.0000", Round::Unnecessary).unwrap(),
                Round::Unnecessary
            )
            .unwrap()
            .raw(),
        10_000
    );

    #[cfg(feature = "decimal")]
    {
        use karats::Dec;
        let dec = guard.with_store::<Dec>();
        let major_dec = dec.from_major(2).unwrap();
        assert_eq!(major_dec.decimal().mantissa(), 200);
        let parsed = dec.parse("19.99", Round::Unnecessary).unwrap();
        assert_eq!(parsed.decimal().mantissa(), 1_999);
        assert_eq!(
            dec.to_minor_i64(parsed, Round::Unnecessary).unwrap().raw(),
            1_999
        );
    }
}

#[test]
fn anymoney_from_str_matches_display() {
    let row = usd(1_999).as_any();
    let parsed: AnyMoney<Minor<i64>> = row.to_string().parse().unwrap();
    assert_eq!(parsed.raw(), row.raw());
}

#[test]
fn anymoney_checked_arithmetic_checks_currency() {
    let row = usd(1_999).as_any();
    assert_eq!(row.checked_mul_exact(2i64).unwrap().raw(), 3_998);
    let eur = Money::<Eur>::from_minor(1).as_any();
    assert_eq!(row.checked_add(&eur), Err(MoneyError::CurrencyMismatch));
    let sum = AnyMoney::<Minor<i64>>::checked_sum(*Usd::INFO, [row, usd(1).as_any()]).unwrap();
    assert_eq!(sum.raw(), 2_000);
    let zero = AnyMoney::<Minor<i64>>::checked_sum(*Usd::INFO, []).unwrap();
    assert_eq!(zero.raw(), 0);
    let mut parts = [row, row];
    row.allocate_into(&[70, 30], &mut parts).unwrap();
    assert_eq!(parts[0].raw() + parts[1].raw(), 1_999);
    assert_eq!(parts[0].currency(), *Usd::INFO);

    let mut hasher = DefaultHasher::new();
    row.hash(&mut hasher);
}

#[cfg(feature = "serde")]
#[test]
fn serde_preserves_scale_and_does_not_round() {
    let money = usd(12_350);
    let json = serde_json::to_string(&money).unwrap();
    assert_eq!(json, r#"{"currency":"USD","amount":"123.50"}"#);
    let back: Money<Usd> = serde_json::from_str(&json).unwrap();
    assert_eq!(back, money);
    assert!(serde_json::from_str::<Money<Usd>>(r#"{"currency":"USD","amount":"123.5"}"#).is_err());
    assert!(
        serde_json::from_str::<Money<Usd>>(r#"{"currency":"USD","amount":"123.500"}"#).is_err()
    );
    assert!(serde_json::from_str::<Money<Usd>>(r#"{"currency":"eur","amount":"1.00"}"#).is_err());
    let yen = Money::<Jpy>::from_minor(123);
    assert_eq!(
        serde_json::to_string(&yen).unwrap(),
        r#"{"currency":"JPY","amount":"123"}"#
    );
    let fixed = Money::<Usd, Fixed<i64, 4>>::from_fixed(1_234_567);
    assert_eq!(
        serde_json::to_string(&fixed).unwrap(),
        r#"{"currency":"USD","amount":"123.4567"}"#
    );
    let any = money.as_any();
    let text = serde_json::to_string(&any).unwrap();
    let parsed: AnyMoney<Minor<i64>> = serde_json::from_str(&text).unwrap();
    assert_eq!(parsed, any);
    let direct: AnyMoney<'static, Minor<i64>> =
        serde_json::from_str::<AnyMoney<'static, Minor<i64>>>(&text).unwrap();
    assert_eq!(direct, any);
}

#[cfg(feature = "decimal")]
#[test]
fn decimal_keeps_its_own_scale() {
    use karats::Dec;
    use rust_decimal::Decimal;
    let dec = Money::<Usd, Dec>::from_decimal(Decimal::try_from_i128_with_scale(12350, 2).unwrap());
    assert_eq!(dec.to_string(), "USD 123.50");
    assert_eq!(dec.checked_add(dec).unwrap().decimal().mantissa(), 24700);
    #[cfg(feature = "serde")]
    {
        let json = serde_json::to_string(&dec).unwrap();
        assert_eq!(json, r#"{"currency":"USD","amount":"123.50"}"#);
        let wider =
            Money::<Usd, Dec>::from_decimal(Decimal::try_from_i128_with_scale(1235000, 4).unwrap());
        assert_eq!(
            serde_json::to_string(&wider).unwrap(),
            r#"{"currency":"USD","amount":"123.5000"}"#
        );
    }
}

#[test]
fn unsuffixed_money_times_three_infers_i64() {
    let price = usd(1_999);
    let line = price * 3;
    assert_eq!(line.minor(), 5_997);
    let from_left = 3 * price;
    assert_eq!(from_left.minor(), 5_997);
}

#[cfg(feature = "decimal")]
#[test]
fn decimal_scalar_on_minor_fixed_and_dec() {
    use karats::Dec;
    use rust_decimal::Decimal;

    let two = Decimal::new(2, 0);
    let half = Decimal::new(5, 1); // 0.5

    let minor = usd(200);
    assert_eq!(
        minor.checked_mul(two, Round::Unnecessary).unwrap().minor(),
        400
    );
    assert_eq!(
        minor.checked_mul(half, Round::Unnecessary).unwrap().minor(),
        100
    );
    assert_eq!(
        minor
            .as_any()
            .checked_mul(half, Round::Unnecessary)
            .unwrap()
            .raw(),
        100
    );

    let fixed = Money::<Usd, Fixed<i64, 4>>::from_fixed(10_000);
    assert_eq!(
        fixed.checked_mul(half, Round::Unnecessary).unwrap().fixed(),
        5_000
    );

    let dec = Money::<Usd, Dec>::from_decimal(Decimal::new(200, 0));
    assert_eq!(
        dec.checked_mul(two, Round::Unnecessary)
            .unwrap()
            .decimal()
            .mantissa(),
        400
    );
    // 200 * 0.5 is exact at scale 1 (coefficient 1000), not rounded back to scale 0.
    let halved = dec.checked_mul(half, Round::Unnecessary).unwrap().decimal();
    assert_eq!(halved.mantissa(), 1_000);
    assert_eq!(halved.scale(), 1);
    assert_eq!((dec * 3i64).decimal().mantissa(), 600);
    assert_eq!((dec * 3i64).decimal().scale(), 0);
    assert_eq!((3i64 * dec).decimal().mantissa(), 600);
    let any_dec = dec.as_any().checked_mul(two, Round::Unnecessary).unwrap();
    assert_eq!(any_dec.raw().mantissa(), 400);

    let exact = dec * half;
    assert_eq!(exact.decimal().mantissa(), 1_000);
    assert_eq!(exact.decimal().scale(), 1);
    let from_left = half * dec;
    assert_eq!(from_left.decimal().scale(), 1);
    assert_eq!(from_left.decimal().mantissa(), 1_000);
    let max = Decimal::MAX;
    assert!(catch_unwind(AssertUnwindSafe(|| dec * max)).is_err());
    let tiny = Money::<Usd, Dec>::from_decimal(Decimal::new(1, 28));
    assert!(catch_unwind(AssertUnwindSafe(|| tiny * Decimal::new(1, 1))).is_err());
    let zero = Money::<Usd, Dec>::from_decimal(Decimal::new(0, 4));
    assert_eq!(
        zero.as_any()
            .checked_div(Decimal::new(2, 0), Round::Unnecessary)
            .unwrap()
            .raw()
            .scale(),
        4
    );
}

#[cfg(feature = "decimal")]
#[test]
fn dec_parse_and_to_dec_round_once_at_28dp_boundary() {
    use karats::Dec;

    let usd = *Currency::find("usd").unwrap();
    let exact_28 = format!("1.{}", "0".repeat(28));
    let fits = usd.parse_dec(&exact_28, Round::Unnecessary).unwrap();
    assert_eq!(fits.scale(), 28);

    let over_28 = format!("1.{}", "0".repeat(28) + "5");
    assert_eq!(
        usd.parse_dec(&over_28, Round::Unnecessary),
        Err(MoneyError::Inexact)
    );
    assert_eq!(usd.parse_dec(&over_28, Round::Down).unwrap().scale(), 28);
    assert_eq!(
        usd.parse_dec(&over_28, Round::Down).unwrap().mantissa(),
        fits.mantissa()
    );

    for round in [
        Round::HalfEven,
        Round::HalfUp,
        Round::HalfDown,
        Round::HalfCeiling,
        Round::HalfFloor,
        Round::Up,
        Round::Down,
        Round::Ceiling,
        Round::Floor,
    ] {
        let _ = usd.parse_dec(&over_28, round).unwrap();
        let _ = Money::<Usd>::parse(&over_28, round).unwrap();
    }

    assert_eq!(
        usd.parse_dec("79228162514264337593543950336", Round::Down),
        Err(MoneyError::Overflow)
    );

    let static_fit = Money::<Usd>::from_minor(1)
        .to_dec(Round::Unnecessary)
        .unwrap();
    assert_eq!(static_fit.decimal().mantissa(), 1);

    let rounded = Money::<Usd, Dec>::parse(&over_28, Round::HalfEven).unwrap();
    assert_eq!(rounded.decimal().scale(), 28);

    karats::generativity::make_guard!(g);
    let guard = CurrencyGuard::bind(g, usd).with_store::<Dec>();
    assert_eq!(
        guard.parse(&over_28, Round::Unnecessary),
        Err(MoneyError::Inexact)
    );
    let branded = guard.parse(&exact_28, Round::Unnecessary).unwrap();
    assert_eq!(
        branded.decimal(),
        guard
            .parse(&exact_28, Round::Unnecessary)
            .unwrap()
            .decimal()
    );
    let _spilled = guard.parse(&over_28, Round::HalfEven).unwrap();
}

#[cfg(feature = "decimal")]
#[test]
fn dec_scale_grows_and_equality_ignores_it() {
    use karats::Dec;
    use rust_decimal::Decimal;
    use std::hash::{Hash, Hasher};

    let price = Money::<Usd, Dec>::from_decimal(Decimal::new(125, 2));
    let product = price
        .checked_mul(Decimal::new(15, 1), Round::Unnecessary)
        .unwrap();
    assert_eq!(product.decimal().mantissa(), 1875);
    assert_eq!(product.decimal().scale(), 3);
    assert_eq!(product.to_string(), "USD 1.875");
    let chained = product
        .checked_mul(Decimal::new(11, 1), Round::Unnecessary)
        .unwrap();
    assert_eq!(chained.to_string(), "USD 2.0625");
    assert_eq!(chained.decimal().scale(), 4);

    let ten = Money::<Usd, Dec>::from_decimal(Decimal::new(1000, 2));
    let quot = ten.checked_div(4i64, Round::Unnecessary).unwrap();
    assert_eq!(quot.to_string(), "USD 2.50");
    assert_eq!(quot.decimal().scale(), 2);
    let shorter = Money::<Usd, Dec>::from_decimal(Decimal::new(25, 1));
    assert_eq!(quot, shorter);
    let mut left = DefaultHasher::new();
    let mut right = DefaultHasher::new();
    quot.hash(&mut left);
    shorter.hash(&mut right);
    assert_eq!(left.finish(), right.finish());

    #[cfg(feature = "serde")]
    {
        assert_eq!(
            serde_json::to_string(&product).unwrap(),
            r#"{"currency":"USD","amount":"1.875"}"#
        );
        assert_eq!(
            serde_json::to_string(&quot).unwrap(),
            r#"{"currency":"USD","amount":"2.50"}"#
        );
        let parsed: Money<Usd, Dec> =
            serde_json::from_str(r#"{"currency":"USD","amount":"1.875"}"#).unwrap();
        assert_eq!(parsed.decimal().scale(), 3);
        assert_eq!(parsed, product);
    }
}

#[test]
fn parse_keeps_sign_when_truncated_magnitude_is_zero() {
    let jpy = *Jpy::INFO;
    let usd = *Usd::INFO;
    karats::generativity::make_guard!(gj);
    karats::generativity::make_guard!(gu);
    let jpy_guard = CurrencyGuard::bind(gj, jpy);
    let usd_guard = CurrencyGuard::bind(gu, usd);

    // (mode, negative half, positive half). Half is JPY "-0.5" / USD "-0.005".
    let half = [
        (Round::HalfEven, Ok(0), Ok(0)),
        (Round::HalfUp, Ok(-1), Ok(1)),
        (Round::HalfDown, Ok(0), Ok(0)),
        (Round::HalfCeiling, Ok(0), Ok(1)),
        (Round::HalfFloor, Ok(-1), Ok(0)),
        (Round::Up, Ok(-1), Ok(1)),
        (Round::Down, Ok(0), Ok(0)),
        (Round::Ceiling, Ok(0), Ok(1)),
        (Round::Floor, Ok(-1), Ok(0)),
        (
            Round::Unnecessary,
            Err(MoneyError::Inexact),
            Err(MoneyError::Inexact),
        ),
    ];
    // Below half: USD "-0.004" / "0.004". Nearest modes stay at zero.
    let below = [
        (Round::HalfEven, Ok(0), Ok(0)),
        (Round::HalfUp, Ok(0), Ok(0)),
        (Round::HalfDown, Ok(0), Ok(0)),
        (Round::HalfCeiling, Ok(0), Ok(0)),
        (Round::HalfFloor, Ok(0), Ok(0)),
        (Round::Up, Ok(-1), Ok(1)),
        (Round::Down, Ok(0), Ok(0)),
        (Round::Ceiling, Ok(0), Ok(1)),
        (Round::Floor, Ok(-1), Ok(0)),
        (
            Round::Unnecessary,
            Err(MoneyError::Inexact),
            Err(MoneyError::Inexact),
        ),
    ];

    for (round, neg, pos) in half {
        assert_eq!(jpy.parse("-0.5", round), neg, "jpy -0.5 {round:?}");
        assert_eq!(jpy.parse("0.5", round), pos, "jpy 0.5 {round:?}");
        assert_eq!(
            jpy_guard.parse("-0.5", round).map(|money| money.minor()),
            neg,
            "guard jpy -0.5 {round:?}"
        );
        assert_eq!(
            jpy_guard.parse("0.5", round).map(|money| money.minor()),
            pos,
            "guard jpy 0.5 {round:?}"
        );
        assert_eq!(usd.parse("-0.005", round), neg, "usd -0.005 {round:?}");
        assert_eq!(usd.parse("0.005", round), pos, "usd 0.005 {round:?}");
        assert_eq!(
            usd_guard.parse("-0.005", round).map(|money| money.minor()),
            neg,
            "guard usd -0.005 {round:?}"
        );
        assert_eq!(
            usd_guard.parse("0.005", round).map(|money| money.minor()),
            pos,
            "guard usd 0.005 {round:?}"
        );
    }
    for (round, neg, pos) in below {
        assert_eq!(usd.parse("-0.004", round), neg, "usd -0.004 {round:?}");
        assert_eq!(usd.parse("0.004", round), pos, "usd 0.004 {round:?}");
        assert_eq!(
            usd_guard.parse("-0.004", round).map(|money| money.minor()),
            neg,
            "guard usd -0.004 {round:?}"
        );
        assert_eq!(
            usd_guard.parse("0.004", round).map(|money| money.minor()),
            pos,
            "guard usd 0.004 {round:?}"
        );
    }
}

#[test]
fn minor_i128_from_major_scales_in_i128() {
    assert_eq!(Money::<Usd>::from_major(19).unwrap().minor(), 1_900);
    assert_eq!(
        Money::<Usd, Minor<i128>>::from_major(19).unwrap().minor(),
        1_900
    );
    assert_eq!(
        Money::<Usd, Minor<i128>>::from_major(i64::MAX)
            .unwrap()
            .minor(),
        i128::from(i64::MAX) * 100
    );
    assert!(Money::<Usd>::from_major(i64::MAX).is_err());
    assert_eq!(Money::<Usd, Minor<i128>>::from_major(0).unwrap().minor(), 0);

    let mut pow19: i128 = 1;
    for _ in 0..19 {
        pow19 *= 10;
    }
    assert_eq!(
        Money::<Fine19, Minor<i128>>::from_major(1).unwrap().minor(),
        pow19
    );
    assert!(Money::<Fine19>::from_major(1).is_err());

    let mut pow38: i128 = 1;
    for _ in 0..38 {
        pow38 *= 10;
    }
    assert_eq!(
        Money::<Wide38, Minor<i128>>::from_major(1).unwrap().minor(),
        pow38
    );
    assert_eq!(
        Money::<Wide38, Minor<i128>>::from_major(0).unwrap().minor(),
        0
    );
    assert_eq!(
        Money::<Wide38, Minor<i128>>::from_major(2),
        Err(MoneyError::Overflow)
    );
    assert_eq!(
        Money::<Wide38, Minor<i128>>::from_major(i64::MAX),
        Err(MoneyError::Overflow)
    );

    #[cfg(feature = "decimal")]
    {
        use karats::Dec;
        assert_eq!(
            Money::<Fine19, Dec>::from_major(1)
                .unwrap()
                .decimal()
                .mantissa(),
            pow19
        );
        assert_eq!(
            Money::<Wide38, Dec>::from_major(0)
                .unwrap()
                .decimal()
                .mantissa(),
            0
        );
        assert!(Money::<Wide38, Dec>::from_major(2).is_err());
    }
    assert_eq!(
        Money::<Fine19, Fixed<i128, 19>>::from_major(1)
            .unwrap()
            .fixed(),
        pow19
    );
    assert_eq!(
        Money::<Wide38, Fixed<i128, 38>>::from_major(0)
            .unwrap()
            .fixed(),
        0
    );
    assert!(Money::<Wide38, Fixed<i128, 38>>::from_major(2).is_err());
}

#[cfg(feature = "decimal")]
#[test]
fn parse_dec_many_fractional_digits() {
    use karats::Dec;

    let usd = *Currency::find("usd").unwrap();
    let frac39 = format!("0.{}", "1".repeat(39));
    let frac40 = format!("0.{}", "1".repeat(40));
    let frac100 = format!("0.{}", "1".repeat(100));
    for round in [
        Round::HalfEven,
        Round::HalfUp,
        Round::HalfDown,
        Round::Up,
        Round::Down,
        Round::Unnecessary,
    ] {
        let _ = usd.parse_dec(&frac39, round);
        let _ = usd.parse_dec(&frac40, round);
        let _ = usd.parse_dec(&frac100, round);
        let _ = Money::<Usd, Dec>::parse(&frac40, round);
    }
    assert_eq!(
        usd.parse_dec(&frac40, Round::Unnecessary),
        Err(MoneyError::Inexact)
    );
}

#[test]
fn fixed_i128_parse_roundtrip() {
    for (value, scale_text) in [
        (0i128, "0.0000"),
        (1, "0.0001"),
        (-1, "-0.0001"),
        (12_345, "1.2345"),
        (-12_345, "-1.2345"),
        (10, "0.0010"),
    ] {
        let money = Money::<Jpy, Fixed<i128, 4>>::from_fixed(value);
        let shown = money.to_string();
        let amount = shown.split_once(' ').unwrap().1;
        assert_eq!(amount, scale_text, "{shown}");
        let back = amount.parse::<Money<Jpy, Fixed<i128, 4>>>().unwrap();
        assert_eq!(back.fixed(), value);
    }
    assert_eq!(
        "1.23456".parse::<Money<Jpy, Fixed<i128, 4>>>(),
        Err(MoneyError::Inexact)
    );

    let min = Money::<Jpy, Fixed<i128, 0>>::from_fixed(i128::MIN);
    let shown = min.to_string();
    let amount = shown.split_once(' ').unwrap().1;
    assert_eq!(
        amount
            .parse::<Money<Jpy, Fixed<i128, 0>>>()
            .unwrap()
            .fixed(),
        i128::MIN
    );
    let max = Money::<Usd, Fixed<i128, 2>>::from_fixed(i128::MAX);
    let shown = max.to_string();
    let amount = shown.split_once(' ').unwrap().1;
    assert_eq!(
        amount
            .parse::<Money<Usd, Fixed<i128, 2>>>()
            .unwrap()
            .fixed(),
        i128::MAX
    );
    let min_scaled = Money::<Usd, Fixed<i128, 2>>::from_fixed(i128::MIN);
    let shown = min_scaled.to_string();
    let amount = shown.split_once(' ').unwrap().1;
    assert_eq!(
        amount
            .parse::<Money<Usd, Fixed<i128, 2>>>()
            .unwrap()
            .fixed(),
        i128::MIN
    );
}
