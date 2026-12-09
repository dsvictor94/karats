#![cfg(all(feature = "std", feature = "iso"))]

use karats::{Money, Usd};
use proptest::prelude::*;

proptest! {
    #[test]
    fn split_sums_and_differs_by_at_most_one(
        amount in -1_000_000i64..1_000_000,
        n in 1usize..12,
    ) {
        let money = Money::<Usd>::from_minor(amount);
        let parts = money.split_vec(n).unwrap();
        let sum: i64 = parts.iter().map(|part| part.raw()).sum();
        prop_assert_eq!(sum, amount);
        let min = parts.iter().map(|part| part.raw()).min().unwrap();
        let max = parts.iter().map(|part| part.raw()).max().unwrap();
        prop_assert!(max - min <= 1);
        if amount < 0 {
            prop_assert!(parts.iter().all(|part| part.raw() <= 0));
        }
    }

    #[test]
    fn add_then_sub_is_identity(left in -1_000_000i64..1_000_000, right in -1_000_000i64..1_000_000) {
        let a = Money::<Usd>::from_minor(left);
        let b = Money::<Usd>::from_minor(right);
        let sum = a.checked_add(b).unwrap();
        prop_assert_eq!(sum.checked_sub(b).unwrap(), a);
        prop_assert_eq!(b.checked_add(a).unwrap(), sum);
    }
}

#[test]
fn i64_min_split_fits() {
    let parts = Money::<Usd>::from_minor(i64::MIN).split_vec(2).unwrap();
    assert_eq!(
        parts[0].raw() as i128 + parts[1].raw() as i128,
        i64::MIN as i128
    );
}
