#![cfg(feature = "rational")]

//! Source-verified edge cases for Ratio / num-rational boundaries.

use karats::{AnyMoney, Dense, Fixed, Jpy, Minor, Money, MoneyError, Round, Usd};
use num_bigint::BigInt;
use num_rational::BigRational;
use num_traits::ToPrimitive;
use proptest::prelude::*;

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
