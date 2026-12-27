#![cfg(all(feature = "std", feature = "iso", feature = "decimal"))]

//! Exact-rational oracle for rounding and overflow.
//!
//! Every checked path is compared with one rounding of the true rational. An
//! `Overflow` is accepted only when that rounded integer does not fit.

use std::str::FromStr;

use karats::{Currency, CurrencyGuard, Fixed, Minor, Money, MoneyError, Ratio, Round, Usd};
use num_bigint::BigInt;
use num_integer::Integer;
use num_traits::{Signed, ToPrimitive, Zero};
use proptest::prelude::*;

const MODES: [Round; 10] = [
    Round::HalfEven,
    Round::HalfUp,
    Round::HalfDown,
    Round::HalfCeiling,
    Round::HalfFloor,
    Round::Up,
    Round::Down,
    Round::Ceiling,
    Round::Floor,
    Round::Unnecessary,
];

fn mode_index() -> impl Strategy<Value = Round> {
    (0..MODES.len()).prop_map(|i| MODES[i])
}

/// One rounding of `numer/den` (denominator may be negative). `None` means
/// [`Round::Unnecessary`] saw a nonzero remainder.
fn round_rational(numer: BigInt, den: BigInt, round: Round) -> Result<BigInt, MoneyError> {
    if den.is_zero() {
        return Err(MoneyError::DivisionByZero);
    }
    let neg = numer.is_negative() ^ den.is_negative();
    let numer = numer.abs();
    let den = den.abs();
    let (quot, rem) = numer.div_rem(&den);
    if rem.is_zero() {
        return Ok(if neg { -quot } else { quot });
    }
    if round == Round::Unnecessary {
        return Err(MoneyError::Inexact);
    }
    let two_rem = &rem * 2u8;
    let half = two_rem.cmp(&den);
    let odd = !(&quot % 2u8).is_zero();
    let bump = match round {
        Round::Down => false,
        Round::Up => true,
        Round::Ceiling => !neg,
        Round::Floor => neg,
        Round::HalfUp => half != std::cmp::Ordering::Less,
        Round::HalfDown => half == std::cmp::Ordering::Greater,
        Round::HalfEven => {
            half == std::cmp::Ordering::Greater || (half == std::cmp::Ordering::Equal && odd)
        }
        Round::HalfCeiling => {
            if neg {
                half == std::cmp::Ordering::Greater
            } else {
                half != std::cmp::Ordering::Less
            }
        }
        Round::HalfFloor => {
            if neg {
                half != std::cmp::Ordering::Less
            } else {
                half == std::cmp::Ordering::Greater
            }
        }
        Round::Unnecessary => false,
    };
    let mag = if bump { quot + 1 } else { quot };
    Ok(if neg { -mag } else { mag })
}

fn narrow(result: Result<BigInt, MoneyError>, wide: bool) -> Result<i128, MoneyError> {
    match result {
        Err(err) => Err(err),
        Ok(value) if wide => value.to_i128().ok_or(MoneyError::Overflow),
        Ok(value) => value.to_i64().map(i128::from).ok_or(MoneyError::Overflow),
    }
}

fn ratio_scalar(numer: i128, denom: u128) -> Ratio {
    Ratio::try_from_parts(numer, denom).expect("oracle ratio")
}

fn expect_ratio_mul(
    raw: i128,
    numer: i128,
    denom: u128,
    wide: bool,
    round: Round,
) -> Result<i128, MoneyError> {
    if numer == 0 {
        return Ok(0);
    }
    narrow(
        round_rational(
            BigInt::from(raw) * BigInt::from(numer),
            BigInt::from(denom),
            round,
        ),
        wide,
    )
}

fn expect_ratio_div(
    raw: i128,
    numer: i128,
    denom: u128,
    wide: bool,
    round: Round,
) -> Result<i128, MoneyError> {
    if numer == 0 {
        return Err(MoneyError::DivisionByZero);
    }
    if raw == 0 {
        return Ok(0);
    }
    narrow(
        round_rational(
            BigInt::from(raw) * BigInt::from(denom),
            BigInt::from(numer),
            round,
        ),
        wide,
    )
}

fn assert_same(got: Result<i128, MoneyError>, expect: Result<i128, MoneyError>) {
    match (got, expect) {
        (Ok(value), Ok(exact)) => assert_eq!(value, exact, "rounded value"),
        (Err(MoneyError::Overflow), Err(MoneyError::Overflow)) => {}
        (Err(MoneyError::Inexact), Err(MoneyError::Inexact)) => {}
        (Err(MoneyError::DivisionByZero), Err(MoneyError::DivisionByZero)) => {}
        (Err(MoneyError::Overflow), Ok(exact)) => panic!("false overflow, exact {exact}"),
        (got, expect) => panic!("got {got:?}, expect {expect:?}"),
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(80))]

    #[test]
    fn minor_i128_near_limits_divides_without_false_overflow(
        raw in prop_oneof![Just(i128::MIN), Just(i128::MAX), any::<i128>()],
        divisor in prop_oneof![Just(-2i64), Just(2), Just(-3), Just(3), Just(i64::MIN), any::<i64>().prop_filter("nonzero", |v| *v != 0)],
        round in mode_index(),
    ) {
        let money = Money::<Usd, Minor<i128>>::from_raw(raw);
        let got = money
            .checked_div(divisor, round)
            .map(|value| value.raw());
        let expect = narrow(
            round_rational(BigInt::from(raw), BigInt::from(divisor), round),
            true,
        );
        assert_same(got, expect);
    }

    #[test]
    fn rescale_matches_one_rounding(
        value in any::<i64>(),
        pair in prop::sample::select(vec![(0u8, 2u8), (2, 0), (2, 4), (4, 2), (15, 0), (0, 15), (15, 2), (2, 15)]),
        round in mode_index(),
    ) {
        let (from, to) = pair;
        let got = dispatch_rescale(from, to, i128::from(value), round);
        let pow_from = BigInt::from(10).pow(u32::from(from));
        let pow_to = BigInt::from(10).pow(u32::from(to));
        let expect = narrow(
            round_rational(BigInt::from(value) * &pow_to, pow_from, round),
            true,
        );
        assert_same(got, expect);
    }

    /// Wide numerator so `|raw| * num` can exceed `u128` while `/ den` still fits.
    #[test]
    fn minor_i64_i64_mul_div_matches_oracle(
        raw in prop_oneof![Just(i64::MIN), Just(i64::MAX), any::<i64>()],
        scalar in prop_oneof![Just(i64::MIN), Just(-1i64), Just(0), Just(1), Just(2), any::<i64>()],
        round in mode_index(),
    ) {
        let money = Money::<Usd, Minor<i64>>::from_minor(raw);
        let got_mul = money
            .checked_mul(scalar, round)
            .map(|value| i128::from(value.raw()));
        let expect_mul = narrow(
            round_rational(BigInt::from(raw) * BigInt::from(scalar), BigInt::from(1), round),
            false,
        );
        assert_same(got_mul, expect_mul);

        let got_div = money
            .checked_div(scalar, round)
            .map(|value| i128::from(value.raw()));
        let expect_div = if scalar == 0 {
            Err(MoneyError::DivisionByZero)
        } else {
            narrow(
                round_rational(BigInt::from(raw), BigInt::from(scalar), round),
                false,
            )
        };
        assert_same(got_div, expect_div);
    }

    #[test]
    fn minor_i64_ratio_mul_div_matches_oracle(
        raw in prop_oneof![Just(i64::MIN), Just(i64::MAX), any::<i64>()],
        numer in prop_oneof![Just(i128::from(i64::MIN)), Just(-1i128), Just(0), Just(1), Just(2), any::<i32>().prop_map(i128::from)],
        denom in prop_oneof![Just(1u128), Just(2), Just(3), Just(u128::MAX), (1u32..10_000).prop_map(u128::from)],
        round in mode_index(),
    ) {
        let scalar = ratio_scalar(numer, denom);
        let money = Money::<Usd, Minor<i64>>::from_minor(raw);
        let got_mul = money
            .checked_mul(scalar, round)
            .map(|value| i128::from(value.raw()));
        assert_same(
            got_mul,
            expect_ratio_mul(i128::from(raw), numer, denom, false, round),
        );

        let got_div = money
            .checked_div(scalar, round)
            .map(|value| i128::from(value.raw()));
        assert_same(
            got_div,
            expect_ratio_div(i128::from(raw), numer, denom, false, round),
        );
    }

    #[test]
    fn minor_i128_ratio_mul_div_matches_oracle(
        raw in prop_oneof![Just(i128::MIN), Just(i128::MAX), any::<i128>()],
        numer in prop_oneof![Just(i128::MIN), Just(-1), Just(0), Just(1), Just(4), any::<i64>().prop_map(i128::from)],
        denom in prop_oneof![Just(1u128), Just(3), Just(u128::MAX), (1u32..10_000).prop_map(u128::from)],
        round in mode_index(),
    ) {
        let scalar = ratio_scalar(numer, denom);
        let money = Money::<Usd, Minor<i128>>::from_raw(raw);
        let got_mul = money.checked_mul(scalar, round).map(|value| value.raw());
        assert_same(got_mul, expect_ratio_mul(raw, numer, denom, true, round));

        let got_div = money.checked_div(scalar, round).map(|value| value.raw());
        assert_same(got_div, expect_ratio_div(raw, numer, denom, true, round));
    }

    #[test]
    fn fixed_i128_ratio_mul_div_matches_oracle(
        raw in any::<i128>(),
        numer in -1_000i128..1_000,
        denom in (1u32..1_000).prop_map(u128::from),
        round in mode_index(),
    ) {
        let scalar = ratio_scalar(numer, denom);
        let money = Money::<Usd, Fixed<i128, 2>>::from_raw(raw);
        let got_mul = money.checked_mul(scalar, round).map(|value| value.raw());
        assert_same(got_mul, expect_ratio_mul(raw, numer, denom, true, round));

        let got_div = money.checked_div(scalar, round).map(|value| value.raw());
        assert_same(got_div, expect_ratio_div(raw, numer, denom, true, round));
    }

    #[test]
    fn fixed_i64_rescale_matches_one_rounding(
        value in any::<i64>(),
        pair in prop::sample::select(vec![(0u8, 2u8), (2, 0), (0, 15), (15, 0), (2, 15), (15, 2)]),
        round in mode_index(),
    ) {
        let (from, to) = pair;
        let got = dispatch_rescale_i64(from, to, value, round);
        let pow_from = BigInt::from(10).pow(u32::from(from));
        let pow_to = BigInt::from(10).pow(u32::from(to));
        let expect = narrow(
            round_rational(BigInt::from(value) * &pow_to, pow_from, round),
            false,
        );
        assert_same(got, expect);
    }

    #[test]
    fn parse_matches_one_rounding(
        neg in any::<bool>(),
        whole in 0i32..20_000,
        frac in 0u32..100_000,
        scale in 0u8..8,
        round in mode_index(),
    ) {
        let frac_digits = if frac == 0 { 0 } else { 5u32 };
        let text = if frac_digits == 0 {
            format!("{}{whole}", if neg { "-" } else { "" })
        } else {
            format!("{}{whole}.{frac:05}", if neg { "-" } else { "" })
        };
        let currency = Currency::new("ZZZ", scale);
        karats::generativity::make_guard!(g);
        let guard = CurrencyGuard::bind(g, currency);
        let display = format!("ZZZ {text}");
        let got = guard.parse(&display, round).map(|m| m.raw());
        let unscaled = BigInt::from(whole) * BigInt::from(10).pow(frac_digits) + BigInt::from(frac);
        let unscaled = if neg { -unscaled } else { unscaled };
        let expect = narrow(
            round_rational(unscaled * BigInt::from(10).pow(u32::from(scale)), BigInt::from(10).pow(frac_digits), round),
            false,
        );
        assert_same(got.map(i128::from), expect);
    }

}

fn dispatch_rescale_i64(from: u8, to: u8, value: i64, round: Round) -> Result<i128, MoneyError> {
    macro_rules! arm {
        ($from:literal, $to:literal) => {
            if from == $from && to == $to {
                let money = Money::<Usd, Fixed<i64, $from>>::from_raw(value);
                return money.rescale::<$to>(round).map(|out| i128::from(out.raw()));
            }
        };
    }
    arm!(0, 0);
    arm!(0, 2);
    arm!(0, 15);
    arm!(2, 0);
    arm!(2, 15);
    arm!(15, 0);
    arm!(15, 2);
    let _ = (from, to, value, round);
    Ok(i128::from(value))
}

fn dispatch_rescale(from: u8, to: u8, value: i128, round: Round) -> Result<i128, MoneyError> {
    macro_rules! arm {
        ($from:literal, $to:literal) => {
            if from == $from && to == $to {
                let money = Money::<Usd, Fixed<i128, $from>>::from_raw(value);
                return money.rescale::<$to>(round).map(|out| out.raw());
            }
        };
    }
    arm!(0, 0);
    arm!(0, 2);
    arm!(0, 4);
    arm!(2, 0);
    arm!(2, 4);
    arm!(2, 15);
    arm!(4, 2);
    arm!(15, 2);
    arm!(15, 0);
    arm!(0, 15);
    let _ = (from, to, value, round);
    Ok(value)
}

#[test]
fn regressions_for_false_overflow_and_false_ties() {
    assert_eq!(
        Money::<Usd, Minor<i64>>::from_minor(1)
            .checked_mul(i64::MIN, Round::Unnecessary)
            .unwrap()
            .raw(),
        i64::MIN
    );
    assert_eq!(
        Money::<Usd, Minor<i64>>::from_minor(-1).checked_mul(i64::MIN, Round::Down),
        Err(MoneyError::Overflow)
    );
    let tiny = Money::<Usd, Fixed<i128, 15>>::from_raw(1);
    assert_eq!(tiny.rescale::<0>(Round::Up).unwrap().raw(), 1);
    assert_eq!(tiny.rescale::<0>(Round::Down).unwrap().raw(), 0);
    assert_eq!(tiny.rescale::<0>(Round::Ceiling).unwrap().raw(), 1);
    assert_eq!(tiny.rescale::<0>(Round::Floor).unwrap().raw(), 0);
    assert_eq!(
        tiny.rescale::<0>(Round::Unnecessary).unwrap_err(),
        MoneyError::Inexact
    );

    let text = format!("USD 1.{}", "0".repeat(80));
    let parsed = Money::<Usd, Minor<i128>>::from_str(&text).unwrap();
    assert_eq!(parsed.raw(), 100);
    assert_eq!(
        Money::<Usd>::parse("USD 0.125000001", Round::HalfEven)
            .unwrap()
            .raw(),
        13
    );
    assert_eq!(
        Money::<Usd>::parse("USD 0.125", Round::HalfEven)
            .unwrap()
            .raw(),
        12
    );
    assert!(Money::<Usd>::parse("USD 0.125000001", Round::Unnecessary).is_err());

    let min = Money::<Usd, Minor<i128>>::from_raw(i128::MIN);
    let split = min.split_array::<2>().unwrap();
    assert_eq!(split[0].raw() + split[1].raw(), i128::MIN);
}

#[cfg(feature = "decimal")]
mod decimal_oracle {
    use super::*;
    use rust_decimal::Decimal;

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(60))]

        #[test]
        fn minor_i64_decimal_mul_rounds_once(
            raw in any::<i64>(),
            mantissa in -10_000i64..10_000,
            scale in 0u32..6,
            round in mode_index(),
        ) {
            let scalar = Decimal::try_from_i128_with_scale(i128::from(mantissa), scale).unwrap();
            let money = Money::<Usd, Minor<i64>>::from_minor(raw);
            let got = money
                .checked_mul(scalar, round)
                .map(|value| i128::from(value.raw()));
            let den = BigInt::from(10u32).pow(scale);
            let expect = narrow(
                round_rational(BigInt::from(raw) * BigInt::from(mantissa), den, round),
                false,
            );
            assert_same(got, expect);
        }

    }
}

#[cfg(feature = "decimal")]
mod dec_store_oracle {
    use super::*;
    use karats::Dec;
    use rust_decimal::Decimal;

    const MAX_COEFF: i128 = (1i128 << 96) - 1;

    fn coeff_limit() -> BigInt {
        (BigInt::from(1) << 96) - 1
    }

    fn fits(mag: &BigInt) -> bool {
        !mag.is_negative() && mag <= &coeff_limit()
    }

    fn signed(neg: bool, mag: &BigInt) -> Result<i128, MoneyError> {
        let value = mag.to_i128().ok_or(MoneyError::Overflow)?;
        if neg {
            value.checked_neg().ok_or(MoneyError::Overflow)
        } else {
            Ok(value)
        }
    }

    /// Exact product scale is `s_a + s_b` (clamped to 28 when the product is
    /// zero). Otherwise the largest scale ≤ 28 whose single rounding fits.
    fn expect_mul(
        a_mant: i128,
        a_scale: u32,
        b_mant: i128,
        b_scale: u32,
        round: Round,
    ) -> Result<(i128, u32), MoneyError> {
        let scale_exact = a_scale + b_scale;
        let neg = (a_mant < 0) ^ (b_mant < 0);
        let mag = BigInt::from(a_mant.unsigned_abs()) * BigInt::from(b_mant.unsigned_abs());
        if mag.is_zero() {
            return Ok((0, scale_exact.min(28)));
        }
        if scale_exact <= 28 && fits(&mag) {
            return Ok((signed(neg, &mag)?, scale_exact));
        }
        let mut drop = scale_exact.saturating_sub(28);
        loop {
            if drop > scale_exact {
                return Err(MoneyError::Overflow);
            }
            let den = BigInt::from(10).pow(drop);
            let (quot, rem) = mag.div_rem(&den);
            if !fits(&quot) {
                if drop == scale_exact {
                    return Err(MoneyError::Overflow);
                }
                drop += 1;
                continue;
            }
            let scale = scale_exact - drop;
            if rem.is_zero() {
                return Ok((signed(neg, &quot)?, scale));
            }
            let numer = if neg { -&mag } else { mag.clone() };
            let rounded = round_rational(numer, den, round)?;
            if fits(&rounded.abs()) {
                return Ok((rounded.to_i128().ok_or(MoneyError::Overflow)?, scale));
            }
            if drop == scale_exact {
                return Err(MoneyError::Overflow);
            }
            drop += 1;
        }
    }

    /// `Some(min_scale)` when `num/den` is a finite decimal with at most 28 places.
    fn terminating_scale(num: &BigInt, den: &BigInt) -> Option<u32> {
        let mut d = den / num.gcd(den);
        let mut twos = 0u32;
        while d.is_even() {
            d /= 2u8;
            twos += 1;
            if twos > 28 {
                return None;
            }
        }
        let mut fives = 0u32;
        while (&d % 5u8).is_zero() {
            d /= 5u8;
            fives += 1;
            if fives > 28 {
                return None;
            }
        }
        if d != BigInt::from(1) {
            return None;
        }
        Some(twos.max(fives))
    }

    /// Exact quotients use `max(s_a - s_b, terminating scale)`, lowered only
    /// while they stay exact. Otherwise one rounding at the largest scale
    /// ≤ 28 that fits. A zero dividend keeps `max(s_a - s_b, 0)`.
    fn expect_quotient_dec(
        neg: bool,
        num: BigInt,
        den: BigInt,
        a_scale: u32,
        b_scale: u32,
        round: Round,
    ) -> Result<(i128, u32), MoneyError> {
        if den.is_zero() {
            return Err(MoneyError::DivisionByZero);
        }
        if num.is_zero() {
            return Ok((0, a_scale.saturating_sub(b_scale)));
        }
        let (quot, _) = num.div_rem(&den);
        if !fits(&quot) {
            return Err(MoneyError::Overflow);
        }
        if let Some(min_scale) = terminating_scale(&num, &den) {
            let mut scale = a_scale.saturating_sub(b_scale).max(min_scale);
            loop {
                let pow = BigInt::from(10).pow(scale);
                let (mag, rem) = (&num * pow).div_rem(&den);
                assert!(rem.is_zero(), "terminating scale {scale} was not exact");
                if fits(&mag) {
                    return Ok((signed(neg, &mag)?, scale));
                }
                if scale <= min_scale {
                    break;
                }
                scale -= 1;
            }
        }
        for scale in (0u32..=28).rev() {
            let numer = &num * BigInt::from(10).pow(scale);
            let (quot, rem) = numer.div_rem(&den);
            if !fits(&quot) {
                continue;
            }
            if rem.is_zero() {
                return Ok((signed(neg, &quot)?, scale));
            }
            let signed_numer = if neg { -numer.clone() } else { numer.clone() };
            let rounded = round_rational(signed_numer, den.clone(), round)?;
            if fits(&rounded.abs()) {
                return Ok((rounded.to_i128().ok_or(MoneyError::Overflow)?, scale));
            }
        }
        Err(MoneyError::Overflow)
    }

    fn expect_div(
        a_mant: i128,
        a_scale: u32,
        b_mant: i128,
        b_scale: u32,
        round: Round,
    ) -> Result<(i128, u32), MoneyError> {
        if b_mant == 0 {
            return Err(MoneyError::DivisionByZero);
        }
        if a_mant == 0 {
            return Ok((0, a_scale.saturating_sub(b_scale)));
        }
        let neg = (a_mant < 0) ^ (b_mant < 0);
        let num = BigInt::from(a_mant.unsigned_abs()) * BigInt::from(10).pow(b_scale);
        let den = BigInt::from(b_mant.unsigned_abs()) * BigInt::from(10).pow(a_scale);
        expect_quotient_dec(neg, num, den, a_scale, b_scale, round)
    }

    fn money(mant: i128, scale: u32) -> Money<Usd, Dec> {
        Money::from_raw(Decimal::try_from_i128_with_scale(mant, scale).unwrap())
    }

    fn got_mul(
        mant: i128,
        scale: u32,
        scalar: Decimal,
        round: Round,
    ) -> Result<(i128, u32), MoneyError> {
        money(mant, scale).checked_mul(scalar, round).map(|value| {
            let raw = value.raw();
            (raw.mantissa(), raw.scale())
        })
    }

    fn got_div(
        mant: i128,
        scale: u32,
        scalar: Decimal,
        round: Round,
    ) -> Result<(i128, u32), MoneyError> {
        money(mant, scale).checked_div(scalar, round).map(|value| {
            let raw = value.raw();
            (raw.mantissa(), raw.scale())
        })
    }

    fn dec(mant: i128, scale: u32) -> Decimal {
        Decimal::try_from_i128_with_scale(mant, scale).unwrap()
    }

    fn ratio_scalar(numer: i128, denom: u128) -> Ratio {
        Ratio::try_from_parts(numer, denom).expect("oracle ratio")
    }

    fn expect_mul_ratio(
        a_mant: i128,
        a_scale: u32,
        numer: i128,
        denom: u128,
        round: Round,
    ) -> Result<(i128, u32), MoneyError> {
        if numer == 0 || a_mant == 0 {
            return Ok((0, a_scale));
        }
        let neg = (a_mant < 0) ^ (numer < 0);
        let num = BigInt::from(a_mant.unsigned_abs()) * BigInt::from(numer.unsigned_abs());
        let den = BigInt::from(denom) * BigInt::from(10u32).pow(a_scale);
        expect_quotient_dec(neg, num, den, a_scale, 0, round)
    }

    fn expect_div_ratio(
        a_mant: i128,
        a_scale: u32,
        numer: i128,
        denom: u128,
        round: Round,
    ) -> Result<(i128, u32), MoneyError> {
        if numer == 0 {
            return Err(MoneyError::DivisionByZero);
        }
        if a_mant == 0 {
            return Ok((0, a_scale));
        }
        let neg = (a_mant < 0) ^ (numer < 0);
        let num = BigInt::from(a_mant.unsigned_abs()) * BigInt::from(denom);
        let den = BigInt::from(numer.unsigned_abs()) * BigInt::from(10u32).pow(a_scale);
        expect_quotient_dec(neg, num, den, a_scale, 0, round)
    }

    fn got_mul_ratio(
        mant: i128,
        scale: u32,
        numer: i128,
        denom: u128,
        round: Round,
    ) -> Result<(i128, u32), MoneyError> {
        money(mant, scale)
            .checked_mul(ratio_scalar(numer, denom), round)
            .map(|value| {
                let raw = value.raw();
                (raw.mantissa(), raw.scale())
            })
    }

    fn got_div_ratio(
        mant: i128,
        scale: u32,
        numer: i128,
        denom: u128,
        round: Round,
    ) -> Result<(i128, u32), MoneyError> {
        money(mant, scale)
            .checked_div(ratio_scalar(numer, denom), round)
            .map(|value| {
                let raw = value.raw();
                (raw.mantissa(), raw.scale())
            })
    }

    fn assert_dec(got: Result<(i128, u32), MoneyError>, expect: Result<(i128, u32), MoneyError>) {
        match (got, expect) {
            (Ok(value), Ok(exact)) => assert_eq!(value, exact),
            (Err(MoneyError::Overflow), Err(MoneyError::Overflow)) => {}
            (Err(MoneyError::Inexact), Err(MoneyError::Inexact)) => {}
            (Err(MoneyError::DivisionByZero), Err(MoneyError::DivisionByZero)) => {}
            (got, expect) => panic!("got {got:?}, expect {expect:?}"),
        }
    }

    #[test]
    fn edges_match_exact_rational() {
        let max = MAX_COEFF;
        let samples = [
            (0, 2, 0, 3),
            (125, 2, 15, 1),
            (-125, 2, 15, 1),
            (125, 2, 0, 3),
            (0, 28, 0, 28),
            (150, 2, 200, 2),
            (max, 0, 2, 0),
            (max, 1, 10, 0),
            (max, 1, 3, 0),
            (-max, 1, 3, 0),
            (max, 10, max, 10),
            (1, 28, 1, 1),
            (145, 28, 1, 2),
            (-145, 28, 1, 2),
            (15, 28, 1, 1),
            (1000, 2, 4, 0),
            (10, 0, 4, 0),
            (1, 0, 8, 0),
            (10, 1, 8, 0),
            (1000, 2, 2, 0),
            (1, 0, 3, 0),
            (2, 0, 3, 0),
            (-2, 0, 3, 0),
            (1, 0, 2 * 10i128.pow(28), 0),
            (-1, 0, 2 * 10i128.pow(28), 0),
            (0, 4, 5, 1),
            (0, 2, 0, 0),
            (max, 0, 5, 1),
            (max, 28, 1, 1),
            (-max, 28, 1, 1),
            (10i128.pow(28), 0, 1, 0),
            (max, 0, i128::from(i64::MIN), 0),
            (1, 0, i128::from(i64::MIN), 0),
            (100, 2, i128::from(i64::MIN), 0),
            // Fast limb product whose result needs the high 32 bits.
            (1i128 << 40, 0, 1i128 << 40, 0),
            (1i128 << 40, 1, -(1i128 << 40), 2),
            (1i128 << 50, 0, 1i128 << 50, 0),
            // Exact limb division, including a divisor scale and both signs.
            (250, 2, 5, 1),
            (-250, 2, 5, 1),
            (-250, 2, -5, 1),
            (25, 2, 5, 1),
            (1000, 3, 8, 0),
            (16, 0, 10, 1),
            (1, 0, 6, 0),
            (-1, 2, 6, 1),
            (10, 1, 4, 1),
        ];
        for (a_mant, a_scale, b_mant, b_scale) in samples {
            for round in MODES {
                let scalar = dec(b_mant, b_scale);
                assert_dec(
                    got_mul(a_mant, a_scale, scalar, round),
                    expect_mul(a_mant, a_scale, b_mant, b_scale, round),
                );
                assert_dec(
                    got_div(a_mant, a_scale, scalar, round),
                    expect_div(a_mant, a_scale, b_mant, b_scale, round),
                );
                if b_scale == 0 && i64::try_from(b_mant).is_ok() {
                    let scalar = b_mant as i64;
                    let by_i64 = money(a_mant, a_scale)
                        .checked_mul(scalar, round)
                        .map(|value| {
                            let raw = value.raw();
                            (raw.mantissa(), raw.scale())
                        });
                    assert_dec(by_i64, expect_mul(a_mant, a_scale, b_mant, 0, round));
                    let by_i64 = money(a_mant, a_scale)
                        .checked_div(scalar, round)
                        .map(|value| {
                            let raw = value.raw();
                            (raw.mantissa(), raw.scale())
                        });
                    assert_dec(by_i64, expect_div(a_mant, a_scale, b_mant, 0, round));
                }
                if b_mant > 0 {
                    assert_dec(
                        got_mul_ratio(a_mant, a_scale, b_mant, 1, round),
                        expect_mul_ratio(a_mant, a_scale, b_mant, 1, round),
                    );
                    assert_dec(
                        got_div_ratio(a_mant, a_scale, b_mant, 1, round),
                        expect_div_ratio(a_mant, a_scale, b_mant, 1, round),
                    );
                }
            }
        }

        for round in MODES {
            assert_dec(
                got_div_ratio(100, 2, 0, 1, round),
                Err(MoneyError::DivisionByZero),
            );
            assert_dec(got_mul_ratio(100, 2, 0, 2, round), Ok((0, 2)));
        }
    }

    fn coeff96() -> impl Strategy<Value = i128> {
        prop_oneof![
            Just(0i128),
            Just(1),
            Just(-1),
            Just(MAX_COEFF),
            Just(-MAX_COEFF),
            Just(10i128.pow(28)),
            Just(-(10i128.pow(28))),
            (0u128..=((1u128 << 96) - 1)).prop_map(|mag| mag as i128),
            (0u128..=((1u128 << 96) - 1)).prop_map(|mag| -(mag as i128)),
        ]
    }

    fn ratio_numer() -> impl Strategy<Value = i128> {
        prop_oneof![
            Just(0),
            Just(1),
            Just(-1),
            Just(i128::MIN),
            Just(i128::MAX),
            any::<i32>().prop_map(i128::from),
            coeff96(),
        ]
    }

    fn ratio_denom() -> impl Strategy<Value = u128> {
        prop_oneof![
            Just(1u128),
            Just(2),
            Just(3),
            Just(u128::MAX),
            (1u32..10_000).prop_map(u128::from),
        ]
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(40))]

        #[test]
        fn dec_decimal_mul_div_matches_one_rounding(
            a_mant in coeff96(),
            b_mant in coeff96(),
            a_scale in 0u32..=28,
            b_scale in 0u32..=28,
            round in mode_index(),
        ) {
            let scalar = dec(b_mant, b_scale);
            assert_dec(
                got_mul(a_mant, a_scale, scalar, round),
                expect_mul(a_mant, a_scale, b_mant, b_scale, round),
            );
            assert_dec(
                got_div(a_mant, a_scale, scalar, round),
                expect_div(a_mant, a_scale, b_mant, b_scale, round),
            );
        }

        #[test]
        fn dec_i64_mul_div_matches_one_rounding(
            mant in coeff96(),
            scale in 0u32..=28,
            scalar in prop_oneof![
                Just(0i64),
                Just(1),
                Just(-1),
                Just(2),
                Just(-3),
                Just(10),
                Just(i64::MIN),
                Just(i64::MAX),
                any::<i64>(),
            ],
            round in mode_index(),
        ) {
            let by_mul = money(mant, scale).checked_mul(scalar, round).map(|value| {
                let raw = value.raw();
                (raw.mantissa(), raw.scale())
            });
            assert_dec(by_mul, expect_mul(mant, scale, i128::from(scalar), 0, round));
            let by_div = money(mant, scale).checked_div(scalar, round).map(|value| {
                let raw = value.raw();
                (raw.mantissa(), raw.scale())
            });
            assert_dec(by_div, expect_div(mant, scale, i128::from(scalar), 0, round));
        }

        #[test]
        fn dec_ratio_mul_div_matches_one_rounding(
            a_mant in coeff96(),
            numer in ratio_numer(),
            a_scale in 0u32..=28,
            denom in ratio_denom(),
            round in mode_index(),
        ) {
            prop_assume!(Ratio::try_from_parts(numer, denom).is_ok());
            assert_dec(
                got_mul_ratio(a_mant, a_scale, numer, denom, round),
                expect_mul_ratio(a_mant, a_scale, numer, denom, round),
            );
            assert_dec(
                got_div_ratio(a_mant, a_scale, numer, denom, round),
                expect_div_ratio(a_mant, a_scale, numer, denom, round),
            );
        }
    }

    fn expect_ratio(numer: i128, denom: u128, round: Round) -> Result<(i128, u32), MoneyError> {
        if denom == 0 {
            return Err(MoneyError::DivisionByZero);
        }
        if numer == 0 {
            return Ok((0, 0));
        }
        let neg = numer < 0;
        let num = BigInt::from(numer.unsigned_abs());
        let den = BigInt::from(denom);
        let (quot, _) = num.div_rem(&den);
        if !fits(&quot) {
            return Err(MoneyError::Overflow);
        }
        if let Some(min_scale) = terminating_scale(&num, &den) {
            let mut scale = min_scale;
            loop {
                let pow = BigInt::from(10).pow(scale);
                let (mag, rem) = (&num * &pow).div_rem(&den);
                assert!(rem.is_zero(), "terminating scale {scale} was not exact");
                if fits(&mag) {
                    return Ok((signed(neg, &mag)?, scale));
                }
                if scale <= min_scale {
                    break;
                }
                scale -= 1;
            }
        }
        for scale in (0u32..=28).rev() {
            let numer_scaled = &num * BigInt::from(10).pow(scale);
            let (quot, rem) = numer_scaled.div_rem(&den);
            if !fits(&quot) {
                continue;
            }
            if rem.is_zero() {
                return Ok((signed(neg, &quot)?, scale));
            }
            let signed_numer = if neg {
                -numer_scaled.clone()
            } else {
                numer_scaled.clone()
            };
            let rounded = round_rational(signed_numer, den.clone(), round)?;
            if fits(&rounded.abs()) {
                return Ok((rounded.to_i128().ok_or(MoneyError::Overflow)?, scale));
            }
        }
        Err(MoneyError::Overflow)
    }

    fn got_ratio(numer: i128, denom: u128, round: Round) -> Result<(i128, u32), MoneyError> {
        Ratio::try_from_parts(numer, denom)
            .unwrap()
            .to_decimal(round)
            .map(|value| (value.mantissa(), value.scale()))
    }

    #[test]
    fn ratio_to_decimal_edges_match_exact_rational() {
        let max = MAX_COEFF;
        let samples: &[(i128, u128)] = &[
            (1, 2),
            (3, 4),
            (-3, 4),
            (1, 3),
            (-1, 3),
            (2, 3),
            (-2, 3),
            (1, 1),
            (-1, 1),
            (0, 1),
            (1, 8),
            (max, 1),
            (i128::MIN, 1),
            ((1i128 << 96) - 1, 2),
            ((1i128 << 97) - 1, 2),
            ((1i128 << 97) + 1, 2),
            ((1i128 << 96) + 1, 1),
            (1, 10u128.pow(28)),
            (1, u128::MAX),
            (i128::MAX, 2),
            (i128::MAX, 3),
            (max, max as u128),
            (-max, max as u128),
        ];
        for &(numer, denom) in samples {
            for round in MODES {
                assert_dec(
                    got_ratio(numer, denom, round),
                    expect_ratio(numer, denom, round),
                );
            }
        }
        for round in MODES {
            assert_eq!(
                got_ratio(1, 3, round),
                expect_ratio(1, 3, round),
                "{round:?}"
            );
            assert_eq!(
                got_ratio(-1, 3, round),
                expect_ratio(-1, 3, round),
                "{round:?}"
            );
        }
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(48))]

        #[test]
        fn ratio_to_decimal_matches_one_rounding(
            numer in prop_oneof![
                any::<i128>(),
                Just(0),
                Just(1),
                Just(-1),
                Just(i128::MAX),
                Just(i128::MIN),
                Just(MAX_COEFF),
                Just(-MAX_COEFF),
            ],
            denom in prop_oneof![
                1u128..1_000_000,
                Just(3u128),
                Just(10u128.pow(28)),
                Just(MAX_COEFF as u128),
                Just(u128::MAX),
                Just(1u128 << 127),
            ],
            round in mode_index(),
        ) {
            assert_dec(got_ratio(numer, denom, round), expect_ratio(numer, denom, round));
        }
    }
}

mod ratio_scalar_oracle {
    use super::*;
    use num_traits::{ToPrimitive, Zero};

    const F64_MIN_POS_NORMAL_BITS: u64 = 0x0010_0000_0000_0000;
    const F64_MAX_FINITE_BITS: u64 = 0x7fef_ffff_ffff_ffff;

    #[derive(Copy, Clone, Eq, PartialEq)]
    enum Half {
        Less,
        Equal,
        Greater,
    }

    /// Positive normal (or `+0.0`) `f64` bits as an exact reduced `(numer, denom)` pair.
    fn f64_positive_rational(bits: u64) -> (BigInt, BigInt) {
        if bits == 0 {
            return (BigInt::zero(), BigInt::from(1u8));
        }
        let frac = bits & ((1u64 << 52) - 1);
        let biased_exp = ((bits >> 52) & 0x7ff) as i32;
        debug_assert!(biased_exp > 0 && biased_exp < 2047);
        let exp = biased_exp - 1023 - 52;
        let mant = (BigInt::from(1u8) << 52) | BigInt::from(frac);
        if exp >= 0 {
            (mant << exp as u32, BigInt::from(1u8))
        } else {
            (mant, BigInt::from(1u8) << (-exp) as u32)
        }
    }

    fn cmp_positive_rational_to_f64(num: &BigInt, den: &BigInt, bits: u64) -> std::cmp::Ordering {
        let (rn, rd) = f64_positive_rational(bits);
        (num * &rd).cmp(&(den * &rn))
    }

    fn rational_eq_f64_bits(num: &BigInt, den: &BigInt, bits: u64) -> bool {
        cmp_positive_rational_to_f64(num, den, bits) == std::cmp::Ordering::Equal
    }

    fn largest_f64_le_rational(num: &BigInt, den: &BigInt) -> u64 {
        if cmp_positive_rational_to_f64(num, den, F64_MIN_POS_NORMAL_BITS)
            == std::cmp::Ordering::Less
        {
            return 0;
        }
        let mut low = F64_MIN_POS_NORMAL_BITS;
        let mut high = F64_MAX_FINITE_BITS;
        while low < high {
            let mid = low + (high - low).div_ceil(2);
            if cmp_positive_rational_to_f64(num, den, mid) != std::cmp::Ordering::Less {
                low = mid;
            } else {
                high = mid - 1;
            }
        }
        low
    }

    fn rational_cmp_midpoint(num: &BigInt, den: &BigInt, lo_bits: u64, hi_bits: u64) -> Half {
        let (ln, ld) = f64_positive_rational(lo_bits);
        let (hn, hd) = f64_positive_rational(hi_bits);
        let left = num * BigInt::from(2) * &ld * &hd;
        let right = den * (&ln * &hd + &hn * &ld);
        match left.cmp(&right) {
            std::cmp::Ordering::Less => Half::Less,
            std::cmp::Ordering::Greater => Half::Greater,
            std::cmp::Ordering::Equal => Half::Equal,
        }
    }

    fn should_bump_f64(
        quot_odd: bool,
        neg: bool,
        round: Round,
        half: Half,
    ) -> Result<bool, MoneyError> {
        let bump = match round {
            Round::Unnecessary => return Err(MoneyError::Inexact),
            Round::Down => false,
            Round::Up => true,
            Round::Ceiling => !neg,
            Round::Floor => neg,
            Round::HalfUp => matches!(half, Half::Equal | Half::Greater),
            Round::HalfDown => matches!(half, Half::Greater),
            Round::HalfEven => match half {
                Half::Less => false,
                Half::Greater => true,
                Half::Equal => quot_odd,
            },
            Round::HalfCeiling => {
                if neg {
                    matches!(half, Half::Greater)
                } else {
                    matches!(half, Half::Equal | Half::Greater)
                }
            }
            Round::HalfFloor => {
                if neg {
                    matches!(half, Half::Equal | Half::Greater)
                } else {
                    matches!(half, Half::Greater)
                }
            }
        };
        Ok(bump)
    }

    fn round_positive_between(
        lo_bits: u64,
        hi_bits: u64,
        neg: bool,
        round: Round,
        num: &BigInt,
        den: &BigInt,
    ) -> Result<f64, MoneyError> {
        let lo = f64::from_bits(lo_bits);
        let hi = f64::from_bits(hi_bits);
        let half = rational_cmp_midpoint(num, den, lo_bits, hi_bits);
        let pick_hi = should_bump_f64(lo_bits & 1 != 0, neg, round, half)?;
        let mag = if pick_hi { hi } else { lo };
        Ok(if neg { -mag } else { mag })
    }

    fn expect_to_f64(numer: i128, denom: u128, round: Round) -> Result<f64, MoneyError> {
        if numer == 0 {
            return Ok(0.0);
        }
        if denom == 0 {
            return Err(MoneyError::DivisionByZero);
        }
        let neg = numer < 0;
        let num = BigInt::from(numer.unsigned_abs());
        let den = BigInt::from(denom);

        let lo_bits = largest_f64_le_rational(&num, &den);
        if rational_eq_f64_bits(&num, &den, lo_bits) {
            let lo = f64::from_bits(lo_bits);
            return Ok(if neg { -lo } else { lo });
        }

        let hi_bits = if lo_bits == 0 {
            F64_MIN_POS_NORMAL_BITS
        } else if lo_bits == F64_MAX_FINITE_BITS {
            f64::MAX.to_bits() + 1
        } else {
            lo_bits + 1
        };

        if round == Round::Unnecessary {
            return Err(MoneyError::Inexact);
        }
        round_positive_between(lo_bits, hi_bits, neg, round, &num, &den)
    }

    fn cmp_rational_i128(numer: i128, denom: u128, bound: i128) -> std::cmp::Ordering {
        let n = BigInt::from(numer);
        let d = BigInt::from(denom);
        let b = BigInt::from(bound);
        n.cmp(&(b * d))
    }

    fn outside_i64_range(numer: i128, denom: u128) -> bool {
        cmp_rational_i128(numer, denom, i128::from(i64::MAX)) == std::cmp::Ordering::Greater
            || cmp_rational_i128(numer, denom, i128::from(i64::MIN)) == std::cmp::Ordering::Less
    }

    fn expect_to_i128(numer: i128, denom: u128, round: Round) -> Result<i128, MoneyError> {
        if denom == 0 {
            return Err(MoneyError::DivisionByZero);
        }
        let value = round_rational(BigInt::from(numer), BigInt::from(denom), round)?;
        value.to_i128().ok_or(MoneyError::Overflow)
    }

    fn expect_to_i64(numer: i128, denom: u128, round: Round) -> Result<i64, MoneyError> {
        if denom == 0 {
            return Err(MoneyError::DivisionByZero);
        }
        if round == Round::Unnecessary && outside_i64_range(numer, denom) {
            return Err(MoneyError::Overflow);
        }
        round_rational(BigInt::from(numer), BigInt::from(denom), round)?
            .to_i64()
            .ok_or(MoneyError::Overflow)
    }

    fn assert_i128(got: Result<i128, MoneyError>, expect: Result<i128, MoneyError>) {
        match (got, expect) {
            (Ok(a), Ok(b)) => assert_eq!(a, b),
            (Err(MoneyError::Overflow), Err(MoneyError::Overflow)) => {}
            (Err(MoneyError::Inexact), Err(MoneyError::Inexact)) => {}
            (Err(MoneyError::DivisionByZero), Err(MoneyError::DivisionByZero)) => {}
            (got, expect) => panic!("i128: got {got:?}, expect {expect:?}"),
        }
    }

    fn assert_i64(got: Result<i64, MoneyError>, expect: Result<i64, MoneyError>) {
        match (got, expect) {
            (Ok(a), Ok(b)) => assert_eq!(a, b),
            (Err(MoneyError::Overflow), Err(MoneyError::Overflow)) => {}
            (Err(MoneyError::Inexact), Err(MoneyError::Inexact)) => {}
            (Err(MoneyError::DivisionByZero), Err(MoneyError::DivisionByZero)) => {}
            (got, expect) => panic!("i64: got {got:?}, expect {expect:?}"),
        }
    }

    fn assert_f64(got: Result<f64, MoneyError>, expect: Result<f64, MoneyError>) {
        match (got, expect) {
            (Ok(a), Ok(b)) => assert_eq!(a.to_bits(), b.to_bits(), "a={a} b={b}"),
            (Err(MoneyError::Overflow), Err(MoneyError::Overflow)) => {}
            (Err(MoneyError::Inexact), Err(MoneyError::Inexact)) => {}
            (Err(MoneyError::DivisionByZero), Err(MoneyError::DivisionByZero)) => {}
            (got, expect) => panic!("f64: got {got:?}, expect {expect:?}"),
        }
    }

    fn try_ratio(numer: i128, denom: u128) -> Option<Ratio> {
        Ratio::try_from_parts(numer, denom).ok()
    }

    fn got_to_i128(numer: i128, denom: u128, round: Round) -> Result<i128, MoneyError> {
        try_ratio(numer, denom).unwrap().to_i128(round)
    }

    fn got_to_i64(numer: i128, denom: u128, round: Round) -> Result<i64, MoneyError> {
        try_ratio(numer, denom).unwrap().to_i64(round)
    }

    fn got_to_f64(numer: i128, denom: u128, round: Round) -> Result<f64, MoneyError> {
        try_ratio(numer, denom).unwrap().to_f64(round)
    }

    #[test]
    fn ratio_to_i128_edges_match_exact_rational() {
        let samples: &[(i128, u128)] = &[
            (0, 1),
            (1, 1),
            (-1, 1),
            (1, 2),
            (3, 2),
            (5, 2),
            (-3, 2),
            (-5, 2),
            (11, 10),
            (-11, 10),
            (1, 3),
            (-1, 3),
            (i128::MAX, 1),
            (i128::MIN, 1),
            (i128::MAX, 2),
            (i128::MIN, 2),
            (i128::MAX, u128::MAX),
            (i128::MIN, u128::MAX),
            (((i64::MAX as i128) * 2) + 1, 2),
            (((i64::MIN as i128) * 2) - 1, 2),
        ];
        for &(numer, denom) in samples {
            if try_ratio(numer, denom).is_none() {
                continue;
            }
            for round in MODES {
                assert_i128(
                    got_to_i128(numer, denom, round),
                    expect_to_i128(numer, denom, round),
                );
            }
        }
    }

    #[test]
    fn ratio_to_i64_edges_match_exact_rational() {
        let max_half = (i128::from(i64::MAX) * 2) + 1;
        let min_half = (i128::from(i64::MIN) * 2) - 1;
        let samples: &[(i128, u128)] = &[
            (0, 1),
            (1, 2),
            (5, 2),
            (-5, 2),
            (i64::MAX as i128, 1),
            (i64::MIN as i128, 1),
            (max_half, 2),
            (min_half, 2),
            (i128::MAX, 1),
            (i128::MIN, 1),
            (i128::MAX, 2),
            (i128::MIN, 3),
        ];
        for &(numer, denom) in samples {
            if try_ratio(numer, denom).is_none() {
                continue;
            }
            for round in MODES {
                assert_i64(
                    got_to_i64(numer, denom, round),
                    expect_to_i64(numer, denom, round),
                );
            }
        }
    }

    #[test]
    fn ratio_to_f64_edges_match_exact_rational() {
        let two_53 = 1i128 << 53;
        let two_76 = 1u128 << 76;
        let wide_numer = 18_014_398_509_482_017i128;
        let wide_denom = 1_099_511_627_779u128;
        let samples: &[(i128, u128)] = &[
            (0, 1),
            (1, 1),
            (-1, 1),
            (3, 2),
            (-3, 2),
            (1, 3),
            (-1, 3),
            (1, 10),
            (1, 8),
            (two_53, 1),
            (two_53 - 1, 1),
            (two_53 + 1, 1),
            ((1i128 << 54) - 1, 2),
            (1, 1u128 << 127),
            (2, u128::MAX),
            (i128::MIN, u128::MAX),
            (i128::MAX, u128::MAX),
            (i128::MIN, (1u128 << 127) + 1),
            (1, two_76),
            (3, two_76 << 1),
            (3, 1u128 << 127),
            (3, u128::MAX),
            (wide_numer, wide_denom),
            (
                -165177139985673062386549305202196385415,
                331956310634104282517628283634723785009,
            ),
            (i128::MIN, 1),
        ];
        for &(numer, denom) in samples {
            if try_ratio(numer, denom).is_none() {
                continue;
            }
            for round in MODES {
                assert_f64(
                    got_to_f64(numer, denom, round),
                    expect_to_f64(numer, denom, round),
                );
            }
        }
    }

    fn oracle_denom() -> impl Strategy<Value = u128> {
        prop_oneof![
            Just(1u128),
            Just(2),
            Just(3),
            Just(10),
            Just(1u128 << 127),
            Just(u128::MAX),
            (1u32..10_000).prop_map(u128::from),
        ]
    }

    fn oracle_numer() -> impl Strategy<Value = i128> {
        prop_oneof![
            Just(0),
            Just(1),
            Just(-1),
            Just(i128::MIN),
            Just(i128::MAX),
            Just(i64::MAX as i128),
            Just(i64::MIN as i128),
            any::<i32>().prop_map(i128::from),
            (0u128..(1u128 << 54)).prop_map(|mag| mag as i128),
            (0u128..(1u128 << 54)).prop_map(|mag| -(mag as i128)),
        ]
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(48))]

        #[test]
        fn ratio_to_i128_matches_one_rounding(
            numer in oracle_numer(),
            denom in oracle_denom(),
            round in mode_index(),
        ) {
            prop_assume!(try_ratio(numer, denom).is_some());
            assert_i128(
                got_to_i128(numer, denom, round),
                expect_to_i128(numer, denom, round),
            );
        }

        #[test]
        fn ratio_to_i64_matches_one_rounding(
            numer in oracle_numer(),
            denom in oracle_denom(),
            round in mode_index(),
        ) {
            prop_assume!(try_ratio(numer, denom).is_some());
            assert_i64(got_to_i64(numer, denom, round), expect_to_i64(numer, denom, round));
        }

        #[test]
        fn ratio_to_f64_matches_one_rounding(
            numer in oracle_numer(),
            denom in oracle_denom(),
            round in mode_index(),
        ) {
            prop_assume!(try_ratio(numer, denom).is_some());
            assert_f64(got_to_f64(numer, denom, round), expect_to_f64(numer, denom, round));
        }
    }
}
