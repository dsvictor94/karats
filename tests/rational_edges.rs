#![cfg(feature = "rational")]

//! Source-verified edge cases for Ratio / num-rational boundaries.

use karats::{Dense, Money, MoneyError, Round, Usd};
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
fn checked_add_false_overflow_avoided_by_wide_path() {
    // num-rational CheckedAdd returns None for MAX/2 + MAX/2; our store must not.
    let half = Money::<Usd, Dense<i128>>::from_ratio(i128::MAX, 2).unwrap();
    let sum = half.checked_add(half).unwrap();
    assert_eq!((*sum.parts().numer()), i128::MAX);
    assert_eq!((*sum.parts().denom()), 1);
}

#[test]
fn min_sign_normalization_and_negation() {
    let min_half = Money::<Usd, Dense<i128>>::from_ratio(i128::MIN, 2).unwrap();
    let flipped = (-min_half).parts();
    assert_eq!((*flipped.numer()), 1i128 << 126);
    assert_eq!((*flipped.denom()), 1);
    assert_eq!(*min_half.checked_sub(min_half).unwrap().parts().numer(), 0);
}

#[test]
fn checked_mul_cross_cancels_representable_product() {
    let a = karats::ratio(i128::MAX, 5).unwrap();
    let b = karats::ratio(5, 7).unwrap();
    let got = Money::<Usd, Dense<i128>>::from_ratio(*a.numer(), *a.denom() as u128)
        .unwrap()
        .checked_mul(b, Round::Unnecessary)
        .unwrap()
        .parts();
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
        let left = Money::<Usd, Dense<i128>>::from_ratio(*a.numer(), *a.denom() as u128).unwrap();
        let right = Money::<Usd, Dense<i128>>::from_ratio(*b.numer(), *b.denom() as u128).unwrap();
        let exact_a = BigRational::new(BigInt::from(n1), BigInt::from(d1));
        let exact_b = BigRational::new(BigInt::from(n2), BigInt::from(d2));

        match left.checked_add(right) {
            Ok(sum) => {
                let got = BigRational::new(
                    BigInt::from(*sum.parts().numer()),
                    BigInt::from(*sum.parts().denom()),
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
                    BigInt::from(*prod.parts().numer()),
                    BigInt::from(*prod.parts().denom()),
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
                        BigInt::from(*q.parts().numer()),
                        BigInt::from(*q.parts().denom()),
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
