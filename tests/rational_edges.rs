#![cfg(feature = "rational")]

//! Source-verified edge cases for Ratio / num-rational boundaries.

use karats::{AnyMoney, Dense, Fixed, Jpy, Minor, Money, MoneyError, Round, Usd};
use num_bigint::BigInt;
use num_integer::Integer;
use num_rational::BigRational;
use num_traits::{Signed, ToPrimitive, Zero};
use proptest::prelude::*;

karats::define_currency!(Scale3, "SC3", 3);

#[test]
fn construction_rejects_zero_and_overlarge_den() {
    assert_eq!(karats::ratio(1, 0), Err(MoneyError::InvalidFraction));
    assert_eq!(karats::ratio(1, 1u128 << 127), Err(MoneyError::Overflow));
    // Unreduced den larger than i128::MAX still ok if it reduces.
    let f = karats::ratio(i128::MIN, 1u128 << 127).unwrap();
    assert_eq!((*f.numer(), *f.denom()), (-1, 1));
}

#[test]
fn checked_add_follows_num_rational() {
    // Same as other stores: overflow is whatever the raw CheckedAdd reports.
    let half = Money::<Usd, Dense<i128>>::from_ratio(karats::ratio(i128::MAX, 2).unwrap());
    assert_eq!(half.checked_add(half), Err(MoneyError::Overflow));
}

#[test]
fn min_sign_normalization_and_negation() {
    let min_half = Money::<Usd, Dense<i128>>::from_ratio(karats::ratio(i128::MIN, 2).unwrap());
    let flipped = (-min_half).ratio();
    assert_eq!((*flipped.numer()), 1i128 << 126);
    assert_eq!((*flipped.denom()), 1);
    assert_eq!(*min_half.checked_sub(min_half).unwrap().ratio().numer(), 0);
}

fn assert_rem(an: i128, ad: u128, bn: i128, bd: u128, expect_n: i128, expect_d: u128) {
    let left = Money::<Usd, Dense<i128>>::from_ratio(karats::ratio(an, ad).unwrap());
    let right = Money::<Usd, Dense<i128>>::from_ratio(karats::ratio(bn, bd).unwrap());
    let expect = karats::ratio(expect_n, expect_d).unwrap();
    assert_eq!(left.checked_rem(right).unwrap().ratio(), expect);
    let any_left: AnyMoney<Dense<i128>> = left.as_any();
    let any_right = right.as_any();
    assert_eq!(
        any_left.checked_rem(&any_right).unwrap().container(),
        expect
    );
}

#[test]
fn dense_rem_uses_wide_remainder_and_dividend_sign() {
    assert_rem(i128::MAX, 1, 1, 2, 0, 1);
    assert_rem(i128::MAX, 1, 2, 3, 1, 3);
    assert_rem(5, 1, 3, 1, 2, 1);
    assert_rem(-5, 1, 3, 1, -2, 1);
    assert_rem(5, 1, -3, 1, 2, 1);
    // 7/2 % 3/2 = 1/2. The wide remainder is 2/4 before reduction.
    assert_rem(7, 2, 3, 2, 1, 2);
}

#[test]
fn scale_zero_min_magnitude_fits_dense() {
    let minor = Money::<Jpy, Minor<i128>>::from_minor(i128::MIN)
        .to_dense()
        .unwrap();
    assert_eq!(
        (*minor.ratio().numer(), *minor.ratio().denom()),
        (i128::MIN, 1)
    );

    let fixed = Money::<Jpy, Fixed<i128, 0>>::from_fixed(i128::MIN)
        .to_dense()
        .unwrap();
    assert_eq!(
        (*fixed.ratio().numer(), *fixed.ratio().denom()),
        (i128::MIN, 1)
    );
}

#[test]
fn checked_mul_cross_cancels_representable_product() {
    let a = karats::ratio(i128::MAX, 5).unwrap();
    let b = karats::ratio(5, 7).unwrap();
    let got = Money::<Usd, Dense<i128>>::from_ratio(a)
        .checked_mul(b, Round::Unnecessary)
        .unwrap()
        .ratio();
    assert_eq!((*got.numer()), i128::MAX);
    assert_eq!((*got.denom()), 7);
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    #[test]
    fn add_sub_mul_div_match_bigint_oracle(
        n1 in -10_000i64..10_000,
        d1 in 1u32..5_000,
        n2 in -10_000i64..10_000,
        d2 in 1u32..5_000,
    ) {
        let a = karats::ratio(i128::from(n1), u128::from(d1)).unwrap();
        let b = karats::ratio(i128::from(n2), u128::from(d2)).unwrap();
        let left = Money::<Usd, Dense<i128>>::from_ratio(a);
        let right = Money::<Usd, Dense<i128>>::from_ratio(b);
        let exact_a = BigRational::new(BigInt::from(n1), BigInt::from(d1));
        let exact_b = BigRational::new(BigInt::from(n2), BigInt::from(d2));

        match left.checked_add(right) {
            Ok(sum) => {
                let got = BigRational::new(
                    BigInt::from(*sum.ratio().numer()),
                    BigInt::from(*sum.ratio().denom()),
                );
                prop_assert_eq!(got, &exact_a + &exact_b);
            }
            Err(MoneyError::Overflow) => {
                use num_traits::CheckedAdd;
                prop_assert!(CheckedAdd::checked_add(&a, &b).is_none());
            }
            Err(err) => prop_assert!(false, "unexpected {err:?}"),
        }

        match left.checked_mul(b, Round::Unnecessary) {
            Ok(prod) => {
                let got = BigRational::new(
                    BigInt::from(*prod.ratio().numer()),
                    BigInt::from(*prod.ratio().denom()),
                );
                prop_assert_eq!(got, &exact_a * &exact_b);
            }
            Err(MoneyError::Overflow) => {
                let exact = &exact_a * &exact_b;
                prop_assert!(
                    exact.numer().to_i128().is_none()
                        || exact.denom().to_i128().is_none()
                        || *exact.denom() > BigInt::from(i128::MAX)
                );
            }
            Err(err) => prop_assert!(false, "unexpected {err:?}"),
        }

        if n2 != 0 {
            match left.checked_div(b, Round::Unnecessary) {
                Ok(q) => {
                    let got = BigRational::new(
                        BigInt::from(*q.ratio().numer()),
                        BigInt::from(*q.ratio().denom()),
                    );
                    prop_assert_eq!(got, &exact_a / &exact_b);
                }
                Err(MoneyError::Overflow) => {
                    let exact = &exact_a / &exact_b;
                    prop_assert!(
                        exact.numer().to_i128().is_none()
                            || exact.denom().to_i128().is_none()
                            || *exact.denom() > BigInt::from(i128::MAX)
                    );
                }
                Err(err) => prop_assert!(false, "unexpected {err:?}"),
            }
        } else {
            prop_assert_eq!(
                left.checked_div(b, Round::Unnecessary),
                Err(MoneyError::DivisionByZero)
            );
        }
    }
}

fn assert_ratio(numer: i128, denom: i128, minor: i128, scale: u32) {
    let got = BigRational::new(BigInt::from(numer), BigInt::from(denom));
    let expect = BigRational::new(BigInt::from(minor), BigInt::from(10).pow(scale));
    assert_eq!(got, expect, "{minor} at scale {scale} -> {numer}/{denom}");
}

fn round_i128(numer: BigInt, den: BigInt, round: Round) -> Result<i128, MoneyError> {
    let neg = numer.is_negative() ^ den.is_negative();
    let numer = numer.abs();
    let den = den.abs();
    let (quot, rem) = numer.div_rem(&den);
    let mag = if rem.is_zero() {
        quot
    } else if round == Round::Unnecessary {
        return Err(MoneyError::Inexact);
    } else {
        let half = (&rem * 2u8).cmp(&den);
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
        if bump { quot + 1 } else { quot }
    };
    let value = if neg { -mag } else { mag };
    value.to_i128().ok_or(MoneyError::Overflow)
}

fn assert_rounded(got: Result<i128, MoneyError>, expect: Result<i128, MoneyError>, ctx: &str) {
    match (got, expect) {
        (Ok(value), Ok(exact)) => assert_eq!(value, exact, "{ctx}"),
        (Err(MoneyError::Overflow), Err(MoneyError::Overflow)) => {}
        (Err(MoneyError::Inexact), Err(MoneyError::Inexact)) => {}
        (got, expect) => panic!("{ctx}: got {got:?}, expect {expect:?}"),
    }
}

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

#[test]
fn cents_and_high_scale_keep_unpaired_twos_and_fives() {
    let two = Money::<Usd, Minor<i64>>::from_minor(2).to_dense().unwrap();
    assert_eq!(two.ratio().into_raw(), (1, 50));
    let four = Money::<Usd, Minor<i64>>::from_minor(4).to_dense().unwrap();
    assert_eq!(four.ratio().into_raw(), (1, 25));
    assert_eq!(four.to_minor_i64(Round::Unnecessary).unwrap().minor(), 4);
    let five = Money::<Usd, Minor<i128>>::from_minor(5).to_dense().unwrap();
    assert_eq!(five.ratio().into_raw(), (1, 20));

    let wide = Money::<Usd, Fixed<i128, 40>>::from_fixed(1i128 << 10);
    let (n, d) = wide.to_dense().unwrap().ratio().into_raw();
    assert_ratio(n, d, 1i128 << 10, 40);
    let pow = Money::<Usd, Fixed<i128, 40>>::from_fixed(1i128 << 40);
    let (n, d) = pow.to_dense().unwrap().ratio().into_raw();
    assert_ratio(n, d, 1i128 << 40, 40);
}

#[test]
fn dense_projection_keeps_unpaired_twos_and_fives() {
    let half = Money::<Usd, Dense<i128>>::from_ratio(karats::ratio(1, 2).unwrap());
    assert_eq!(half.to_minor_i64(Round::Unnecessary).unwrap().minor(), 50);
    let quarter = Money::<Usd, Dense<i128>>::from_ratio(karats::ratio(1, 4).unwrap());
    assert_eq!(
        quarter.to_minor_i64(Round::Unnecessary).unwrap().minor(),
        25
    );
    let neg = Money::<Usd, Dense<i128>>::from_ratio(karats::ratio(-1, 2).unwrap());
    assert_eq!(neg.to_minor_i64(Round::HalfEven).unwrap().minor(), -50);
    assert_eq!(neg.to_minor_i64(Round::HalfUp).unwrap().minor(), -50);
    assert_eq!(neg.to_minor_i128(Round::Down).unwrap().minor(), -50);
    assert_eq!(
        Money::<Jpy, Dense<i128>>::from_ratio(karats::ratio(1, 2).unwrap())
            .to_minor_i64(Round::HalfEven)
            .unwrap()
            .minor(),
        0
    );
    assert_eq!(
        Money::<Jpy, Dense<i128>>::from_ratio(karats::ratio(1, 2).unwrap())
            .to_minor_i64(Round::HalfUp)
            .unwrap()
            .minor(),
        1
    );
}

#[test]
fn dense_div_by_i128_min_cancels_before_fit() {
    let amount = Money::<Usd, Dense<i128>>::from_ratio(karats::ratio(1 << 126, 1).unwrap());
    let by_min = amount
        .checked_div(karats::ratio(i128::MIN, 1).unwrap(), Round::Unnecessary)
        .unwrap();
    assert_eq!(by_min.ratio().into_raw(), (-1i128, 2));
    assert_eq!(
        amount.checked_ratio(Money::<Usd, Dense<i128>>::from_ratio(
            karats::ratio(i128::MIN, 1).unwrap()
        )),
        Ok(by_min.ratio())
    );

    let smaller = Money::<Usd, Dense<i128>>::from_ratio(karats::ratio(1 << 100, 1).unwrap());
    let got = smaller
        .checked_div(karats::ratio(i128::MIN, 3).unwrap(), Round::Unnecessary)
        .unwrap();
    assert_eq!(got.ratio().into_raw(), (-3i128, 1i128 << 27));

    let half = Money::<Usd, Dense<i128>>::from_ratio(karats::ratio(1, 2).unwrap());
    let doubled_min = half
        .checked_mul(karats::ratio(i128::MIN, 1).unwrap(), Round::Unnecessary)
        .unwrap();
    assert_eq!(doubled_min.ratio().into_raw(), (-(1i128 << 126), 1));

    assert_eq!(
        Money::<Usd, Dense<i128>>::from_ratio(karats::ratio(1, 1).unwrap())
            .checked_div(karats::ratio(i128::MIN, 1).unwrap(), Round::Down),
        Err(MoneyError::Overflow)
    );

    // (2^120 + 1) / 2^10 projected to scale 4. Compensating `5^4` does not fit
    // next to the numerator in `u128`, and the rounded result does.
    let numer = (1i128 << 120) + 1;
    let den = 1u128 << 10;
    let money = Money::<Usd, Dense<i128>>::from_ratio(karats::ratio(numer, den).unwrap());
    let expect = round_i128(
        BigInt::from(numer) * BigInt::from(10).pow(4),
        BigInt::from(den),
        Round::Down,
    );
    assert_rounded(
        money
            .to_fixed_i128::<4>(Round::Down)
            .map(|value| value.fixed()),
        expect,
        "wide numerator fallback",
    );
    assert_eq!(
        money.to_fixed_i128::<4>(Round::Unnecessary),
        Err(MoneyError::Inexact)
    );
}

#[test]
fn zero_divided_by_min_numerator_is_zero() {
    // Denominators differ, so this used to reach `gcd(0, i128::MIN)` and
    // panic in debug. `i128::MIN / 1` shares the denominator with zero and
    // does not take that path.
    let zero = Money::<Usd, Dense<i128>>::from_ratio(karats::ratio(0, 1).unwrap());
    let min_odd = Money::<Usd, Dense<i128>>::from_ratio(karats::ratio(i128::MIN, 3).unwrap());
    let ratio = zero.checked_ratio(min_odd).unwrap();
    assert_eq!(ratio.into_raw(), (0, 1));
    assert_eq!((zero / min_odd).into_raw(), (0, 1));

    let any_zero = zero.as_any();
    let any_min = min_odd.as_any();
    assert_eq!(any_zero.checked_ratio(&any_min).unwrap().into_raw(), (0, 1));

    assert_eq!(zero.checked_ratio(zero), Err(MoneyError::DivisionByZero));
    let one = Money::<Usd, Dense<i128>>::from_ratio(karats::ratio(4, 2).unwrap());
    assert_eq!(zero.checked_ratio(one).unwrap().into_raw(), (0, 1));
}

#[test]
fn to_dense_and_to_minor_match_big_rational() {
    for minor in -64..=64i64 {
        let usd = Money::<Usd, Minor<i64>>::from_minor(minor)
            .to_dense()
            .unwrap();
        let (n, d) = usd.ratio().into_raw();
        assert_ratio(n, d, i128::from(minor), 2);
        assert_eq!(usd.to_minor_i64(Round::Unnecessary).unwrap().minor(), minor);

        let jpy = Money::<Jpy, Minor<i128>>::from_minor(i128::from(minor))
            .to_dense()
            .unwrap();
        let (n, d) = jpy.ratio().into_raw();
        assert_ratio(n, d, i128::from(minor), 0);

        let scale3 = Money::<Scale3, Minor<i64>>::from_minor(minor)
            .to_dense()
            .unwrap();
        let (n, d) = scale3.ratio().into_raw();
        assert_ratio(n, d, i128::from(minor), 3);

        let fixed = Money::<Usd, Fixed<i128, 4>>::from_fixed(i128::from(minor))
            .to_dense()
            .unwrap();
        let (n, d) = fixed.ratio().into_raw();
        assert_ratio(n, d, i128::from(minor), 4);
        assert_eq!(
            fixed
                .to_fixed_i128::<4>(Round::Unnecessary)
                .unwrap()
                .fixed(),
            i128::from(minor)
        );
    }

    let min_usd = Money::<Usd, Minor<i128>>::from_minor(i128::MIN)
        .to_dense()
        .unwrap();
    let (n, d) = min_usd.ratio().into_raw();
    assert_ratio(n, d, i128::MIN, 2);

    for n in -32..=32i128 {
        for d in 1..=32i128 {
            let ratio = karats::ratio(n, d as u128).unwrap();
            let usd = Money::<Usd, Dense<i128>>::from_ratio(ratio);
            let jpy = Money::<Jpy, Dense<i128>>::from_ratio(ratio);
            let fixed = Money::<Usd, Dense<i128>>::from_ratio(ratio);
            for round in MODES {
                assert_rounded(
                    usd.to_minor_i64(round)
                        .map(|value| i128::from(value.minor())),
                    round_i128(BigInt::from(n) * BigInt::from(100), BigInt::from(d), round),
                    &format!("usd {n}/{d} {round:?}"),
                );
                assert_rounded(
                    usd.to_minor_i128(round).map(|value| value.minor()),
                    round_i128(BigInt::from(n) * BigInt::from(100), BigInt::from(d), round),
                    &format!("usd128 {n}/{d} {round:?}"),
                );
                assert_rounded(
                    jpy.to_minor_i64(round)
                        .map(|value| i128::from(value.minor())),
                    round_i128(BigInt::from(n), BigInt::from(d), round),
                    &format!("jpy {n}/{d} {round:?}"),
                );
                if (-16..=16).contains(&n) && (1..=16).contains(&d) {
                    assert_rounded(
                        fixed.to_fixed_i128::<4>(round).map(|value| value.fixed()),
                        round_i128(
                            BigInt::from(n) * BigInt::from(10_000),
                            BigInt::from(d),
                            round,
                        ),
                        &format!("fixed4 {n}/{d} {round:?}"),
                    );
                }
            }
        }
    }
}
