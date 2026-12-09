#![cfg(all(feature = "std", feature = "iso"))]

//! Behavioral tests for the public API.

use std::collections::hash_map::DefaultHasher;
use std::hash::Hash;
use std::mem::{align_of, size_of};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Once;

use karats::{
    AnyMoney, Bhd, Currency, CurrencyGuard, Eur, Fixed, Jpy, Minor, Money, MoneyError, Round,
    StaticCurrency, Usd, define_currency,
};

define_currency!(Fine15, "FN15", 15);
define_currency!(SerdeScale2, "SERDE", 2);
define_currency!(SerdeScale4, "SERDE", 4);
define_currency!(ZaaMarker, "ZAA", 2);
define_currency!(ZabMarker, "ZAB", 2);

static API_REGISTRY_ONCE: Once = Once::new();

fn ensure_api_registry() {
    API_REGISTRY_ONCE.call_once(|| {
        karats::set_registry!(..karats::iso::ALL, Fine15, ZaaMarker, ZabMarker);
    });
}

fn usd(minor: i64) -> Money<Usd> {
    Money::<Usd>::from_minor(minor)
}

#[test]
fn layout_matches_the_raw_word() {
    ensure_api_registry();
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
    ensure_api_registry();
    use core::ptr;
    for (code, info) in [
        ("USD", Usd::INFO),
        ("JPY", Jpy::INFO),
        ("FN15", Fine15::INFO),
    ] {
        assert!(ptr::eq(Currency::find(code).unwrap(), info), "{code}");
    }
}

#[test]
fn define_currency_same_name_different_modules_registry_pointers() {
    ensure_api_registry();
    use core::ptr;
    assert!(ptr::eq(Currency::find("ZAA").unwrap(), ZaaMarker::INFO));
    assert!(ptr::eq(Currency::find("ZAB").unwrap(), ZabMarker::INFO));
    assert_eq!(ZaaMarker::INFO.code(), "ZAA");
    assert_eq!(ZabMarker::INFO.code(), "ZAB");
}

#[test]
fn currency_lookup_is_case_sensitive() {
    ensure_api_registry();
    assert_eq!(Currency::find("USD").unwrap(), Usd::INFO);
    assert_eq!(Currency::find("usd"), Err(MoneyError::InvalidCurrency));
    assert_eq!(Currency::find("JPY").unwrap().scale(), 0);
    assert_eq!(Currency::find("jpy"), Err(MoneyError::InvalidCurrency));
    assert_eq!(Currency::find("BHD").unwrap().scale(), 3);
    assert_eq!(Currency::find("NOPE"), Err(MoneyError::InvalidCurrency));
    assert_eq!(Currency::find(""), Err(MoneyError::InvalidCurrency));
    assert_eq!(Currency::find("BHD").unwrap().scale(), 3);
    assert_eq!(Currency::find("VUV").unwrap().scale(), 0);
    assert_eq!(Currency::find("CLF"), Err(MoneyError::InvalidCurrency));
    assert_eq!(Currency::find("ANG"), Err(MoneyError::InvalidCurrency));
    assert_eq!(Currency::find("BGN"), Err(MoneyError::InvalidCurrency));
    assert_eq!(Currency::find("ZWL"), Err(MoneyError::InvalidCurrency));
    assert_eq!(Usd::INFO.scale(), 2);
    assert!(core::ptr::eq(usd(1).currency(), Usd::INFO));
    assert_eq!(usd(1_999).to_string(), "USD 19.99");
    assert_eq!(Money::<Jpy>::from_minor(500).to_string(), "JPY 500");
    assert_eq!(Money::<Bhd>::from_minor(1_234).to_string(), "BHD 1.234");
}

#[test]
fn parse_uses_one_function_and_a_round() {
    ensure_api_registry();
    assert_eq!(
        Money::<Usd>::parse("USD 1", Round::Down).unwrap().raw(),
        100
    );
    assert_eq!(
        Money::<Usd>::parse("USD 1.005", Round::HalfUp)
            .unwrap()
            .raw(),
        101
    );
    assert_eq!(
        Money::<Usd>::parse("USD 1.005", Round::HalfEven)
            .unwrap()
            .raw(),
        100
    );
    assert_eq!(
        Money::<Usd>::parse("USD 1.990", Round::Unnecessary)
            .unwrap()
            .raw(),
        199
    );
    assert_eq!(
        Money::<Jpy>::parse("JPY -1.9", Round::Down).unwrap().raw(),
        -1
    );
    assert_eq!(
        Money::<Jpy>::parse("JPY -1.9", Round::Unnecessary),
        Err(MoneyError::Inexact)
    );
    assert_eq!(
        Money::<Usd>::parse("19.99", Round::Unnecessary),
        Err(MoneyError::InvalidAmount)
    );
    assert_eq!(
        Money::<Usd>::parse("EUR 19.99", Round::Unnecessary),
        Err(MoneyError::CurrencyMismatch)
    );
    assert_eq!(
        Money::<Usd>::parse("usd 19.99", Round::Unnecessary),
        Err(MoneyError::CurrencyMismatch)
    );
    let row = usd(1_999);
    assert_eq!(
        Money::<Usd>::parse(&row.to_string(), Round::Unnecessary)
            .unwrap()
            .raw(),
        row.raw()
    );
    assert_eq!(
        "19.99".parse::<Money<Usd>>(),
        Err(MoneyError::InvalidAmount)
    );
    assert_eq!("USD 19.99".parse::<Money<Usd>>().unwrap().raw(), 1_999);
    assert_eq!(
        "USD  19.99".parse::<Money<Usd>>(),
        Err(MoneyError::InvalidAmount)
    );
    assert_eq!(
        "ZZZ 1.00".parse::<AnyMoney<Minor<i64>>>(),
        Err(MoneyError::InvalidCurrency)
    );
    assert_eq!(
        "usd 1.00".parse::<AnyMoney<Minor<i64>>>(),
        Err(MoneyError::InvalidCurrency)
    );
    assert_eq!(
        "EUR 1.00".parse::<Money<Usd>>(),
        Err(MoneyError::CurrencyMismatch)
    );
    assert_eq!(
        "USD not-a-number".parse::<Money<Usd>>(),
        Err(MoneyError::InvalidAmount)
    );
}

#[test]
fn checked_ops_overflow_and_operators_panic() {
    ensure_api_registry();
    assert_eq!(usd(i64::MAX).checked_add(usd(1)), Err(MoneyError::Overflow));
    assert_eq!(usd(i64::MIN).checked_neg(), Err(MoneyError::Overflow));
    assert!(catch_unwind(AssertUnwindSafe(|| usd(i64::MAX) + usd(1))).is_err());
    assert!(
        catch_unwind(AssertUnwindSafe(|| usd(i64::MIN).checked_abs().unwrap())).is_ok()
            || usd(i64::MIN).checked_abs() == Err(MoneyError::Overflow)
    );
    let price = usd(1_999);
    let line = price * 3i64;
    assert_eq!(line.raw(), 5_997);
    assert_eq!(usd(5).checked_rem(usd(2)).unwrap().raw(), 1);
    assert_eq!(usd(-5).checked_rem(usd(2)).unwrap().raw(), -1);
    assert_eq!(
        usd(1).checked_div(0i64, Round::Down),
        Err(MoneyError::DivisionByZero)
    );
}

#[test]
fn casts_widen_exactly_and_narrow_with_round() {
    ensure_api_registry();
    let fine = Money::<Usd, Fixed<i64, 4>>::from_raw(19_9900);
    let minor = fine.to_minor_i64(Round::Unnecessary).unwrap();
    assert_eq!(minor.raw(), 1_999);
    let back = minor.to_fixed_i64::<4>(Round::Unnecessary).unwrap();
    assert_eq!(back.raw(), 19_9900);
    let half = Money::<Usd, Fixed<i64, 3>>::from_raw(1_005);
    let cents = half.to_minor_i64(Round::HalfEven).unwrap();
    assert_eq!(cents.raw(), 100);
    let up = half.to_minor_i64(Round::HalfUp).unwrap();
    assert_eq!(up.raw(), 101);
}

#[test]
fn split_and_allocate_conserve_the_total() {
    ensure_api_registry();
    let mut parts = [usd(0), usd(0)];
    usd(5).allocate_into(&[70, 30], &mut parts).unwrap();
    assert_eq!(parts.map(|p| p.raw()), [4, 1]);
    usd(5).allocate_into(&[30, 70], &mut parts).unwrap();
    assert_eq!(parts.map(|p| p.raw()), [2, 3]);
    usd(-5).allocate_into(&[1, 1], &mut parts).unwrap();
    assert_eq!(parts.map(|p| p.raw()), [-3, -2]);
    assert_eq!(parts.iter().map(|p| p.raw()).sum::<i64>(), -5);

    let minus_one = usd(-1).split_array::<2>().unwrap();
    assert_eq!(minus_one.map(|p| p.raw()), [-1, 0]);
    usd(-1).allocate_into(&[1, 1], &mut parts).unwrap();
    assert_eq!(parts.map(|p| p.raw()), [-1, 0]);

    let three = usd(800).split_array::<3>().unwrap();
    assert_eq!(three.map(|p| p.raw()), [267, 267, 266]);
    let mut zero_weight = [usd(0), usd(0)];
    usd(5).allocate_into(&[0, 1], &mut zero_weight).unwrap();
    assert_eq!(zero_weight.map(|p| p.raw()), [0, 5]);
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
    assert_eq!(halves[0].raw() + halves[1].raw(), i64::MIN);
    assert_eq!(halves[0].raw(), halves[1].raw());
}

#[test]
fn guard_brands_do_not_unify_and_adoption_checks_code_and_scale() {
    ensure_api_registry();
    let currency = *Currency::find("USD").unwrap();
    karats::generativity::make_guard!(g);
    let guard = CurrencyGuard::bind(g, currency);
    let price = guard.parse("USD 19.99", Round::Unnecessary).unwrap();
    let fee = guard.from_raw(50i64);
    let total = price.checked_add(fee).unwrap();
    assert_eq!(guard.to_any(total).display_amount().to_string(), "20.49");

    karats::generativity::make_guard!(other);
    let eur = CurrencyGuard::bind(other, *Eur::INFO);
    let foreign = eur.from_raw(1i64);
    assert_eq!(
        guard.try_adopt(&eur, foreign),
        Err(MoneyError::CurrencyMismatch)
    );

    let typed = guard.try_from_static(usd(199)).unwrap();
    let back = guard.try_into_static::<Usd>(typed).unwrap();
    assert_eq!(back.raw(), 199);
    let any = guard.to_any(guard.from_raw(7i64));
    assert_eq!(any.currency().code(), "USD");
    let rebound = any.try_into_static::<Usd>().unwrap();
    assert_eq!(rebound.raw(), 7);

    assert_eq!(guard.try_sum([]).unwrap().raw(), 0);
    assert_eq!(guard.sum([]).raw(), 0);
    let items = [guard.from_raw(10i64), guard.from_raw(20i64)];
    assert_eq!(guard.try_sum(items).unwrap().raw(), 30);
    assert_eq!(guard.sum(items).raw(), 30);

    let quote = guard
        .with_store::<Fixed<i64, 4>>()
        .parse("USD 19.9900", Round::Unnecessary)
        .unwrap();
    let back = guard
        .with_store::<Fixed<i64, 4>>()
        .to_minor_i64(quote, Round::HalfEven)
        .unwrap();
    assert_eq!(back.raw(), 1_999);
}

#[test]
fn amount_text_shorthand_across_flavors() {
    ensure_api_registry();
    assert_eq!(
        Money::<Usd>::parse("USD .50", Round::Unnecessary)
            .unwrap()
            .raw(),
        50
    );
    assert_eq!(
        Money::<Usd>::parse("USD 1.", Round::Unnecessary)
            .unwrap()
            .raw(),
        100
    );
    assert_eq!(
        Money::<Usd>::parse("USD +1.50", Round::Unnecessary)
            .unwrap()
            .raw(),
        150
    );
    assert_eq!(
        Money::<Usd>::parse_amount("+.50", Round::Unnecessary)
            .unwrap()
            .raw(),
        50
    );
    let currency = *Currency::find("USD").unwrap();
    assert_eq!(
        AnyMoney::<Minor<i64>>::parse(currency, "USD -.50", Round::Unnecessary)
            .unwrap()
            .raw(),
        -50
    );
    karats::generativity::make_guard!(g);
    let guard = CurrencyGuard::bind(g, currency);
    assert_eq!(
        guard.parse_amount("-1.", Round::Unnecessary).unwrap().raw(),
        -100
    );
}

#[test]
fn guard_per_store_api_is_symmetric() {
    ensure_api_registry();
    let currency = *Currency::find("USD").unwrap();
    karats::generativity::make_guard!(g);
    let guard = CurrencyGuard::bind(g, currency);

    let minor_i128 = guard.with_store::<Minor<i128>>();
    let wide = minor_i128.from_major(1);
    assert_eq!(wide.raw(), 100);
    assert_eq!(
        minor_i128
            .parse("USD 19.99", Round::Unnecessary)
            .unwrap()
            .raw(),
        1_999
    );
    assert_eq!(minor_i128.try_sum([]).unwrap().raw(), 0i128);
    assert_eq!(
        minor_i128
            .to_minor_i64(minor_i128.parse("USD 1.00", Round::Unnecessary).unwrap())
            .unwrap()
            .raw(),
        100
    );

    let fixed = guard.with_store::<Fixed<i64, 4>>();
    let via_major = fixed.from_major(1);
    assert_eq!(via_major.raw(), 10_000);
    assert_eq!(
        fixed
            .parse("USD 19.9900", Round::Unnecessary)
            .unwrap()
            .raw(),
        19_9900
    );
    assert_eq!(fixed.sum([]).raw(), 0);
    assert_eq!(
        fixed
            .to_minor_i64(
                fixed.parse("USD 1.0000", Round::Unnecessary).unwrap(),
                Round::Unnecessary
            )
            .unwrap()
            .raw(),
        100
    );

    let fixed_wide = guard.with_store::<Fixed<i128, 4>>();
    assert_eq!(fixed_wide.from_major(1).raw(), 10_000i128);
    assert_eq!(
        fixed_wide
            .to_fixed_i64::<4>(
                fixed_wide.parse("USD 1.0000", Round::Unnecessary).unwrap(),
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
        let major_dec = dec.from_major(2);
        assert_eq!(major_dec.raw().mantissa(), 2);
        let parsed = dec.parse("USD 19.99", Round::Unnecessary).unwrap();
        assert_eq!(parsed.raw().mantissa(), 1_999);
        assert_eq!(
            dec.to_minor_i64(parsed, Round::Unnecessary).unwrap().raw(),
            1_999
        );
    }
}

#[test]
fn anymoney_from_str_matches_display() {
    ensure_api_registry();
    let row = usd(1_999).to_any();
    let parsed: AnyMoney<Minor<i64>> = row.to_string().parse().unwrap();
    assert_eq!(parsed.raw(), row.raw());
}

#[test]
fn anymoney_parse_registered() {
    ensure_api_registry();
    let row = usd(1_999).to_any();
    let text = row.to_string();
    assert_eq!(
        AnyMoney::<Minor<i64>>::parse_registered(&text, Round::Unnecessary)
            .unwrap()
            .raw(),
        row.raw()
    );
    assert_eq!(
        AnyMoney::<Minor<i64>>::parse_registered("19.99", Round::Unnecessary),
        Err(MoneyError::InvalidAmount)
    );
    assert_eq!(
        AnyMoney::<Minor<i64>>::parse_registered("NOPE 1.00", Round::Unnecessary),
        Err(MoneyError::InvalidCurrency)
    );
    assert_eq!(
        AnyMoney::<Minor<i64>>::parse_registered("usd 1.00", Round::Unnecessary),
        Err(MoneyError::InvalidCurrency)
    );
    assert_eq!(
        AnyMoney::<Minor<i64>>::parse_registered("USD 1.005", Round::HalfUp)
            .unwrap()
            .raw(),
        101
    );
    assert_eq!(
        AnyMoney::<Minor<i64>>::parse_registered("USD 1.005", Round::Unnecessary),
        Err(MoneyError::Inexact)
    );
    assert_eq!(
        AnyMoney::<Minor<i128>>::parse_registered("USD 1.00", Round::Unnecessary)
            .unwrap()
            .raw(),
        100
    );
    assert_eq!(
        AnyMoney::<Fixed<i64, 4>>::parse_registered("USD 19.9900", Round::Unnecessary)
            .unwrap()
            .raw(),
        199_900
    );
    assert_eq!(
        AnyMoney::<Fixed<i128, 2>>::parse_registered("JPY 500", Round::Unnecessary)
            .unwrap()
            .raw(),
        50_000
    );
}

#[cfg(feature = "decimal")]
#[test]
fn anymoney_parse_registered_dec() {
    ensure_api_registry();
    use karats::Dec;
    assert_eq!(
        AnyMoney::<Dec>::parse_registered("USD 19.99", Round::Unnecessary)
            .unwrap()
            .raw()
            .mantissa(),
        1_999
    );
}

#[test]
fn anymoney_checked_arithmetic_checks_currency() {
    ensure_api_registry();
    let row = usd(1_999).to_any();
    assert_eq!(
        row.checked_mul(2i64, Round::Unnecessary).unwrap().raw(),
        3_998
    );
    let eur = Money::<Eur>::from_minor(1).to_any();
    assert_eq!(row.checked_add(eur), Err(MoneyError::CurrencyMismatch));
    let sum = AnyMoney::<Minor<i64>>::try_sum(*Usd::INFO, [row, usd(1).to_any()]).unwrap();
    assert_eq!(sum.raw(), 2_000);
    let zero = AnyMoney::<Minor<i64>>::try_sum(*Usd::INFO, []).unwrap();
    assert_eq!(zero.raw(), 0);
    let mut parts = [row, row];
    row.allocate_into(&[70, 30], &mut parts).unwrap();
    assert_eq!(parts[0].raw() + parts[1].raw(), 1_999);
    assert_eq!(parts[0].currency(), *Usd::INFO);

    let mut hasher = DefaultHasher::new();
    row.hash(&mut hasher);
}

#[test]
fn anymoney_sign_split_and_rescale() {
    ensure_api_registry();
    let currency = *Usd::INFO;
    let row = usd(100).to_any();
    let zero = AnyMoney::<Minor<i64>>::zero(currency);
    assert!(zero.is_zero());
    assert!(row.is_positive());
    assert_eq!(row.signum(), 1);
    assert_eq!((-row).raw(), -100);
    assert_eq!((row * 2i64).raw(), 200);
    assert!(row.partial_cmp(&zero) == Some(core::cmp::Ordering::Greater));
    let eur = Money::<Eur>::from_minor(50).to_any();
    assert_eq!(row.partial_cmp(&eur), None);

    let fixed = AnyMoney::<Fixed<i64, 2>>::from_minor(currency, 100);
    let tighter = fixed.rescale::<4>(Round::Unnecessary).unwrap();
    assert_eq!(tighter.raw(), 10_000);
    assert_eq!(tighter.currency(), currency);

    #[cfg(feature = "alloc")]
    {
        let parts = row.split_vec(2).unwrap();
        assert_eq!(parts.iter().map(|part| part.raw()).sum::<i64>(), 100);
        let alloc = row.allocate_vec(&[70, 30]).unwrap();
        assert_eq!(alloc[0].raw() + alloc[1].raw(), 100);
    }
}

#[test]
fn anymoney_store_parity() {
    ensure_api_registry();
    use core::cmp::Ordering;

    let currency = *Usd::INFO;
    let same = usd(42).to_any();
    let again = usd(42).to_any();
    assert_eq!(same.partial_cmp(&again), Some(Ordering::Equal));

    let min_row = AnyMoney::<Minor<i64>>::from_raw(currency, i64::MIN);
    assert_eq!(min_row.checked_abs(), Err(MoneyError::Overflow));

    let wide_pos = AnyMoney::<Minor<i128>>::from_raw(currency, 1_000i128);
    let wide_neg = AnyMoney::<Minor<i128>>::from_raw(currency, -250i128);
    assert!(wide_pos.is_positive());
    assert!(wide_neg.is_negative());
    assert_eq!(wide_pos.checked_add(wide_neg).unwrap().raw(), 750i128);
    let wide_zero = AnyMoney::<Minor<i128>>::zero(currency);
    assert!(wide_zero.is_zero());

    let fixed_wide = AnyMoney::<Fixed<i128, 2>>::from_minor(currency, 199);
    assert!(fixed_wide.is_positive());
    assert_eq!((-fixed_wide).raw(), -199i128);
    let mut via_assign = fixed_wide;
    via_assign *= 2i64;
    assert_eq!(via_assign.raw(), 398i128);

    let finer = AnyMoney::<Fixed<i64, 4>>::from_raw(currency, 12_345);
    assert_eq!(
        finer.rescale::<2>(Round::Unnecessary),
        Err(MoneyError::Inexact)
    );

    let mut minor_scaled = usd(50).to_any();
    minor_scaled *= 2i64;
    assert_eq!(minor_scaled.raw(), 100);

    assert!(catch_unwind(AssertUnwindSafe(|| usd(i64::MAX).to_any() * 2i64)).is_err());

    #[cfg(feature = "decimal")]
    {
        use karats::Dec;
        use rust_decimal::Decimal;

        let dec_currency = currency;
        let dec_zero = AnyMoney::<Dec>::zero(dec_currency);
        assert!(dec_zero.is_zero());
        let dec_row = Money::<Usd, Dec>::from_minor(1_999).to_any();
        assert!(dec_row.is_positive());
        assert!(!dec_row.is_negative());
        assert_eq!(dec_row.checked_abs().unwrap().raw(), dec_row.raw());
        assert_eq!((-dec_row).raw(), -dec_row.raw());

        let two = Decimal::new(2, 0);
        assert_eq!((dec_row * two).raw().mantissa(), 3_998);

        let mut dec_scaled = dec_row;
        dec_scaled *= 2i64;
        assert_eq!(dec_scaled.raw().mantissa(), 3_998);

        let mut dec_mul = dec_row;
        dec_mul *= two;
        assert_eq!(dec_mul.raw().mantissa(), 3_998);

        assert!(
            catch_unwind(AssertUnwindSafe(|| {
                let tiny = AnyMoney::<Dec>::from_raw(dec_currency, Decimal::new(1, 28));
                let _ = tiny * Decimal::new(1, 1);
            }))
            .is_err()
        );
    }
}

#[cfg(feature = "serde")]
#[test]
fn serde_preserves_scale_and_does_not_round() {
    ensure_api_registry();
    let money = usd(12_350);
    let json = serde_json::to_string(&money).unwrap();
    assert_eq!(json, r#"{"currency":"USD","amount":"123.50"}"#);
    let back: Money<Usd> = serde_json::from_str(&json).unwrap();
    assert_eq!(back, money);
    let short = serde_json::from_str::<Money<Usd>>(r#"{"currency":"USD","amount":"123.5"}"#);
    assert!(short.is_err());
    assert!(
        short.unwrap_err().to_string().contains("invalid"),
        "serde precision mismatch should report invalid amount"
    );
    let padded = serde_json::from_str::<Money<Usd>>(r#"{"currency":"USD","amount":"123.500"}"#);
    assert!(padded.is_err());
    assert!(
        padded.unwrap_err().to_string().contains("invalid"),
        "serde padded mismatch should report invalid amount"
    );
    let bogus = serde_json::from_str::<Money<Usd>>(r#"{"currency":"USD","amount":"foo"}"#);
    assert!(bogus.is_err());
    assert!(
        !bogus.unwrap_err().to_string().contains("not exact"),
        "malformed serde amount should not report inexact"
    );
    let wrong = serde_json::from_str::<Money<Usd>>(r#"{"currency":"eur","amount":"1.00"}"#);
    assert!(wrong.is_err());
    assert!(
        wrong.unwrap_err().to_string().contains("match"),
        "wrong serde currency code should report mismatch"
    );
    let other = serde_json::from_str::<Money<Usd>>(r#"{"currency":"EUR","amount":"1.00"}"#);
    assert!(other.is_err());
    assert!(
        other.unwrap_err().to_string().contains("match"),
        "foreign serde currency should report mismatch"
    );
    let json = r#"{"currency":"SERDE","amount":"1.00"}"#;
    let two: Money<SerdeScale2> = serde_json::from_str(json).unwrap();
    assert_eq!(two.raw(), 100);
    let four: Money<SerdeScale4> =
        serde_json::from_str(r#"{"currency":"SERDE","amount":"1.0000"}"#).unwrap();
    assert_eq!(four.raw(), 10_000);
    let yen = Money::<Jpy>::from_minor(123);
    assert_eq!(
        serde_json::to_string(&yen).unwrap(),
        r#"{"currency":"JPY","amount":"123"}"#
    );
    let fixed = Money::<Usd, Fixed<i64, 4>>::from_raw(1_234_567);
    assert_eq!(
        serde_json::to_string(&fixed).unwrap(),
        r#"{"currency":"USD","amount":"123.4567"}"#
    );
    let any = money.to_any();
    let text = serde_json::to_string(&any).unwrap();
    let parsed: AnyMoney<Minor<i64>> = serde_json::from_str(&text).unwrap();
    assert_eq!(parsed, any);
    let direct: AnyMoney<'static, Minor<i64>> =
        serde_json::from_str::<AnyMoney<'static, Minor<i64>>>(&text).unwrap();
    assert_eq!(direct, any);

    let round = Round::HalfEven;
    assert_eq!(serde_json::to_string(&round).unwrap(), "\"HalfEven\"");
    assert_eq!(
        serde_json::from_str::<Round>("\"HalfUp\"").unwrap(),
        Round::HalfUp
    );
}

#[cfg(feature = "decimal")]
#[test]
fn decimal_keeps_its_own_scale() {
    ensure_api_registry();
    use karats::Dec;
    use rust_decimal::Decimal;
    let dec = Money::<Usd, Dec>::from_raw(Decimal::try_from_i128_with_scale(12350, 2).unwrap());
    assert_eq!(dec.to_string(), "USD 123.50");
    assert_eq!(dec.checked_add(dec).unwrap().raw().mantissa(), 24700);
    #[cfg(feature = "serde")]
    {
        let json = serde_json::to_string(&dec).unwrap();
        assert_eq!(json, r#"{"currency":"USD","amount":"123.50"}"#);
        let wider =
            Money::<Usd, Dec>::from_raw(Decimal::try_from_i128_with_scale(1235000, 4).unwrap());
        assert_eq!(
            serde_json::to_string(&wider).unwrap(),
            r#"{"currency":"USD","amount":"123.5000"}"#
        );
    }
}

#[test]
fn unsuffixed_money_times_three_infers_i64() {
    ensure_api_registry();
    let price = usd(1_999);
    let line = price * 3;
    assert_eq!(line.raw(), 5_997);
    let mut scaled = price;
    scaled *= 3;
    assert_eq!(scaled.raw(), 5_997);
}

#[cfg(feature = "decimal")]
#[test]
fn decimal_scalar_on_minor_fixed_and_dec() {
    ensure_api_registry();
    use karats::Dec;
    use rust_decimal::Decimal;

    let two = Decimal::new(2, 0);
    let half = Decimal::new(5, 1); // 0.5

    let minor = usd(200);
    assert_eq!(
        minor.checked_mul(two, Round::Unnecessary).unwrap().raw(),
        400
    );
    assert_eq!(
        minor.checked_mul(half, Round::Unnecessary).unwrap().raw(),
        100
    );
    assert_eq!(
        minor
            .to_any()
            .checked_mul(half, Round::Unnecessary)
            .unwrap()
            .raw(),
        100
    );

    let fixed = Money::<Usd, Fixed<i64, 4>>::from_raw(10_000);
    assert_eq!(
        fixed.checked_mul(half, Round::Unnecessary).unwrap().raw(),
        5_000
    );

    let dec = Money::<Usd, Dec>::from_raw(Decimal::new(200, 0));
    assert_eq!(
        dec.checked_mul(two, Round::Unnecessary)
            .unwrap()
            .raw()
            .mantissa(),
        400
    );
    // 200 * 0.5 is exact at scale 1 (coefficient 1000), not rounded back to scale 0.
    let halved = dec.checked_mul(half, Round::Unnecessary).unwrap().raw();
    assert_eq!(halved.mantissa(), 1_000);
    assert_eq!(halved.scale(), 1);
    assert_eq!((dec * 3i64).raw().mantissa(), 600);
    assert_eq!((dec * 3i64).raw().scale(), 0);
    let any_dec = dec.to_any().checked_mul(two, Round::Unnecessary).unwrap();
    assert_eq!(any_dec.raw().mantissa(), 400);

    let exact = dec * half;
    assert_eq!(exact.raw().mantissa(), 1_000);
    assert_eq!(exact.raw().scale(), 1);
    let max = Decimal::MAX;
    assert!(catch_unwind(AssertUnwindSafe(|| dec * max)).is_err());
    let tiny = Money::<Usd, Dec>::from_raw(Decimal::new(1, 28));
    assert!(catch_unwind(AssertUnwindSafe(|| tiny * Decimal::new(1, 1))).is_err());
    let zero = Money::<Usd, Dec>::from_raw(Decimal::new(0, 4));
    assert_eq!(
        zero.to_any()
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
    ensure_api_registry();
    use karats::Dec;

    let exact_28 = format!("USD 1.{}", "0".repeat(28));
    let fits = Money::<Usd, Dec>::parse(&exact_28, Round::Unnecessary).unwrap();
    assert_eq!(fits.raw().scale(), 28);

    let over_28 = format!("USD 1.{}", "0".repeat(28) + "5");
    assert_eq!(
        Money::<Usd, Dec>::parse(&over_28, Round::Unnecessary),
        Err(MoneyError::Inexact)
    );
    let down = Money::<Usd, Dec>::parse(&over_28, Round::Down).unwrap();
    assert_eq!(down.raw().scale(), 28);
    assert_eq!(down.raw().mantissa(), fits.raw().mantissa());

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
        let _ = Money::<Usd, Dec>::parse(&over_28, round).unwrap();
        let _ = Money::<Usd, Dec>::parse(&over_28, round).unwrap();
    }

    assert_eq!(
        Money::<Usd, Dec>::parse("USD 79228162514264337593543950336", Round::Down),
        Err(MoneyError::Overflow)
    );

    let static_fit = Money::<Usd>::from_minor(1)
        .to_dec(Round::Unnecessary)
        .unwrap();
    assert_eq!(static_fit.raw().mantissa(), 1);

    let rounded = Money::<Usd, Dec>::parse(&over_28, Round::HalfEven).unwrap();
    assert_eq!(rounded.raw().scale(), 28);

    karats::generativity::make_guard!(g);
    let guard = CurrencyGuard::bind(g, *Usd::INFO).with_store::<Dec>();
    assert_eq!(
        guard.parse(&over_28, Round::Unnecessary),
        Err(MoneyError::Inexact)
    );
    let branded = guard.parse(&exact_28, Round::Unnecessary).unwrap();
    assert_eq!(
        branded.raw(),
        guard.parse(&exact_28, Round::Unnecessary).unwrap().raw()
    );
    let _spilled = guard.parse(&over_28, Round::HalfEven).unwrap();
}

#[cfg(feature = "decimal")]
#[test]
fn dec_scale_grows_and_equality_ignores_it() {
    ensure_api_registry();
    use karats::Dec;
    use rust_decimal::Decimal;
    use std::hash::{Hash, Hasher};

    let price = Money::<Usd, Dec>::from_raw(Decimal::new(125, 2));
    let product = price
        .checked_mul(Decimal::new(15, 1), Round::Unnecessary)
        .unwrap();
    assert_eq!(product.raw().mantissa(), 1875);
    assert_eq!(product.raw().scale(), 3);
    assert_eq!(product.to_string(), "USD 1.875");
    let chained = product
        .checked_mul(Decimal::new(11, 1), Round::Unnecessary)
        .unwrap();
    assert_eq!(chained.to_string(), "USD 2.0625");
    assert_eq!(chained.raw().scale(), 4);

    let ten = Money::<Usd, Dec>::from_raw(Decimal::new(1000, 2));
    let quot = ten.checked_div(4i64, Round::Unnecessary).unwrap();
    assert_eq!(quot.to_string(), "USD 2.50");
    assert_eq!(quot.raw().scale(), 2);
    let shorter = Money::<Usd, Dec>::from_raw(Decimal::new(25, 1));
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
        assert_eq!(parsed.raw().scale(), 3);
        assert_eq!(parsed, product);
    }
}

#[test]
fn parse_keeps_sign_when_truncated_magnitude_is_zero() {
    ensure_api_registry();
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
        assert_eq!(
            Money::<Jpy>::parse("JPY -0.5", round).map(|m| m.raw()),
            neg,
            "jpy -0.5 {round:?}"
        );
        assert_eq!(
            Money::<Jpy>::parse("JPY 0.5", round).map(|m| m.raw()),
            pos,
            "jpy 0.5 {round:?}"
        );
        assert_eq!(
            jpy_guard.parse("JPY -0.5", round).map(|money| money.raw()),
            neg,
            "guard jpy -0.5 {round:?}"
        );
        assert_eq!(
            jpy_guard.parse("JPY 0.5", round).map(|money| money.raw()),
            pos,
            "guard jpy 0.5 {round:?}"
        );
        assert_eq!(
            Money::<Usd>::parse("USD -0.005", round).map(|m| m.raw()),
            neg,
            "usd -0.005 {round:?}"
        );
        assert_eq!(
            Money::<Usd>::parse("USD 0.005", round).map(|m| m.raw()),
            pos,
            "usd 0.005 {round:?}"
        );
        assert_eq!(
            usd_guard
                .parse("USD -0.005", round)
                .map(|money| money.raw()),
            neg,
            "guard usd -0.005 {round:?}"
        );
        assert_eq!(
            usd_guard.parse("USD 0.005", round).map(|money| money.raw()),
            pos,
            "guard usd 0.005 {round:?}"
        );
    }
    for (round, neg, pos) in below {
        assert_eq!(
            Money::<Usd>::parse("USD -0.004", round).map(|m| m.raw()),
            neg,
            "usd -0.004 {round:?}"
        );
        assert_eq!(
            Money::<Usd>::parse("USD 0.004", round).map(|m| m.raw()),
            pos,
            "usd 0.004 {round:?}"
        );
        assert_eq!(
            usd_guard
                .parse("USD -0.004", round)
                .map(|money| money.raw()),
            neg,
            "guard usd -0.004 {round:?}"
        );
        assert_eq!(
            usd_guard.parse("USD 0.004", round).map(|money| money.raw()),
            pos,
            "guard usd 0.004 {round:?}"
        );
    }
}

#[test]
fn minor_i128_from_major_scales_in_i128() {
    ensure_api_registry();
    assert_eq!(Money::<Usd>::from_major(19).raw(), 1_900);
    assert_eq!(Money::<Usd, Minor<i128>>::from_major(19).raw(), 1_900);
    assert_eq!(
        Money::<Usd, Minor<i128>>::from_major(i64::MAX).raw(),
        i128::from(i64::MAX) * 100
    );
    assert!(catch_unwind(AssertUnwindSafe(|| Money::<Usd>::from_major(i64::MAX))).is_err());
    assert_eq!(Money::<Usd, Minor<i128>>::from_major(0).raw(), 0);

    assert_eq!(Currency::try_new("X", 16), Err(MoneyError::InvalidCurrency));

    let mut pow15: i128 = 1;
    for _ in 0..15 {
        pow15 *= 10;
    }
    assert_eq!(Money::<Fine15, Minor<i128>>::from_major(1).raw(), pow15);
    assert!(catch_unwind(AssertUnwindSafe(|| Money::<Fine15>::from_major(10_000))).is_err());

    #[cfg(feature = "decimal")]
    {
        use karats::Dec;
        assert_eq!(Money::<Fine15, Dec>::from_major(1).raw().mantissa(), 1);
    }
    assert_eq!(Money::<Fine15, Fixed<i128, 15>>::from_major(1).raw(), pow15);
}

#[cfg(feature = "decimal")]
#[test]
fn parse_dec_many_fractional_digits() {
    ensure_api_registry();
    use karats::Dec;

    let frac39 = format!("USD 0.{}", "1".repeat(39));
    let frac40 = format!("USD 0.{}", "1".repeat(40));
    let frac100 = format!("USD 0.{}", "1".repeat(100));
    for round in [
        Round::HalfEven,
        Round::HalfUp,
        Round::HalfDown,
        Round::Up,
        Round::Down,
        Round::Unnecessary,
    ] {
        let _ = Money::<Usd, Dec>::parse(&frac39, round);
        let _ = Money::<Usd, Dec>::parse(&frac40, round);
        let _ = Money::<Usd, Dec>::parse(&frac100, round);
        let _ = Money::<Usd, Dec>::parse(&frac40, round);
    }
    assert_eq!(
        Money::<Usd, Dec>::parse(&frac40, Round::Unnecessary),
        Err(MoneyError::Inexact)
    );
}

#[test]
fn fixed_i128_parse_roundtrip() {
    ensure_api_registry();
    for (value, scale_text) in [
        (0i128, "0.0000"),
        (1, "0.0001"),
        (-1, "-0.0001"),
        (12_345, "1.2345"),
        (-12_345, "-1.2345"),
        (10, "0.0010"),
    ] {
        let money = Money::<Jpy, Fixed<i128, 4>>::from_raw(value);
        let shown = money.to_string();
        assert_eq!(shown.split_once(' ').unwrap().1, scale_text, "{shown}");
        let back = shown.parse::<Money<Jpy, Fixed<i128, 4>>>().unwrap();
        assert_eq!(back.raw(), value);
    }
    assert_eq!(
        "JPY 1.23456".parse::<Money<Jpy, Fixed<i128, 4>>>(),
        Err(MoneyError::Inexact)
    );
    assert_eq!(
        "1.23456".parse::<Money<Jpy, Fixed<i128, 4>>>(),
        Err(MoneyError::InvalidAmount)
    );

    let min = Money::<Jpy, Fixed<i128, 0>>::from_raw(i128::MIN);
    let shown = min.to_string();
    assert_eq!(
        shown.parse::<Money<Jpy, Fixed<i128, 0>>>().unwrap().raw(),
        i128::MIN
    );
    let max = Money::<Usd, Fixed<i128, 2>>::from_raw(i128::MAX);
    let shown = max.to_string();
    assert_eq!(
        shown.parse::<Money<Usd, Fixed<i128, 2>>>().unwrap().raw(),
        i128::MAX
    );
    let min_scaled = Money::<Usd, Fixed<i128, 2>>::from_raw(i128::MIN);
    let shown = min_scaled.to_string();
    assert_eq!(
        shown.parse::<Money<Usd, Fixed<i128, 2>>>().unwrap().raw(),
        i128::MIN
    );
}
