#![cfg(feature = "rational")]

//! Source-verified edge cases for RatioParts / num-rational boundaries.

use karats::{Money, MoneyError, Ratio, RatioParts, Round, Usd};
use num_bigint::BigInt;
use num_rational::BigRational;
use num_traits::ToPrimitive;
use proptest::prelude::*;

#[test]
fn construction_rejects_zero_and_overlarge_den() {
    assert_eq!(RatioParts::new(1, 0), Err(MoneyError::InvalidFraction));
    assert_eq!(RatioParts::new(1, 1u128 << 127), Err(MoneyError::Overflow));
    // Unreduced den larger than i128::MAX still ok if it reduces.
    let f = RatioParts::new(i128::MIN, 1u128 << 127).unwrap();
    assert_eq!((f.numerator(), f.denominator()), (-1, 1));
}

#[test]
fn checked_add_false_overflow_avoided_by_wide_path() {
    // num-rational CheckedAdd returns None for MAX/2 + MAX/2; our store must not.
    let half = Money::<Usd, Ratio<i128>>::from_ratio(i128::MAX, 2).unwrap();
    let sum = half.checked_add(half).unwrap();
    assert_eq!(sum.parts().numerator(), i128::MAX);
    assert_eq!(sum.parts().denominator(), 1);
}

#[test]
fn min_sign_normalization_and_negation() {
    let min_half = Money::<Usd, Ratio<i128>>::from_ratio(i128::MIN, 2).unwrap();
    let flipped = (-min_half).parts();
    assert_eq!(flipped.numerator(), 1i128 << 126);
    assert_eq!(flipped.denominator(), 1);
    assert_eq!(
        min_half.checked_sub(min_half).unwrap().parts().numerator(),
        0
    );
}

#[test]
fn checked_mul_cross_cancels_representable_product() {
    let a = RatioParts::new(i128::MAX, 5).unwrap();
    let b = RatioParts::new(5, 7).unwrap();
    let got = Money::<Usd, Ratio<i128>>::from_ratio(a.numerator(), a.denominator())
        .unwrap()
        .checked_mul(b, Round::Unnecessary)
        .unwrap()
        .parts();
    assert_eq!(got.numerator(), i128::MAX);
    assert_eq!(got.denominator(), 7);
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
        let a = RatioParts::new(i128::from(n1), u128::from(d1)).unwrap();
        let b = RatioParts::new(i128::from(n2), u128::from(d2)).unwrap();
        let left = Money::<Usd, Ratio<i128>>::from_ratio(a.numerator(), a.denominator()).unwrap();
        let right = Money::<Usd, Ratio<i128>>::from_ratio(b.numerator(), b.denominator()).unwrap();
        let exact_a = BigRational::new(BigInt::from(n1), BigInt::from(d1));
        let exact_b = BigRational::new(BigInt::from(n2), BigInt::from(d2));

        match left.checked_add(right) {
            Ok(sum) => {
                let got = BigRational::new(
                    BigInt::from(sum.parts().numerator()),
                    BigInt::from(sum.parts().denominator()),
                );
                prop_assert_eq!(got, &exact_a + &exact_b);
            }
            Err(MoneyError::Overflow) => {
                let exact = &exact_a + &exact_b;
                prop_assert!(
                    exact.numer().to_i128().is_none()
                        || exact.denom().to_i128().is_none()
                        || *exact.denom() > BigInt::from(i128::MAX)
                );
            }
            Err(err) => prop_assert!(false, "unexpected {err:?}"),
        }

        match left.checked_mul(b, Round::Unnecessary) {
            Ok(prod) => {
                let got = BigRational::new(
                    BigInt::from(prod.parts().numerator()),
                    BigInt::from(prod.parts().denominator()),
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
                        BigInt::from(q.parts().numerator()),
                        BigInt::from(q.parts().denominator()),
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
