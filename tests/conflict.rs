use std::sync::Once;

use karats::{
    AnyMoney, Currency, Minor, MoneyError, Round, Usd, define_currency, set_registry_unchecked,
};

#[path = "support/common_registry.rs"]
mod common_registry;

define_currency!(DupSameA, "DUB", 2);
define_currency!(DupSameB, "DUB", 2);
define_currency!(ConflictA, "ZZZ", 2);
define_currency!(ConflictB, "ZZZ", 3);
define_currency!(UsdLower, "usd", 2);

static INIT: Once = Once::new();

fn conflict_registry() {
    INIT.call_once(|| {
        static TABLE: &[&'static Currency<'static>] = &[
            DupSameA::INFO,
            DupSameB::INFO,
            ConflictA::INFO,
            ConflictB::INFO,
            UsdLower::INFO,
            Usd::INFO,
        ];
        // SAFETY: conflict tests run in this binary before any concurrent registry use.
        unsafe { set_registry_unchecked(TABLE) };
    });
}

#[test]
fn same_scale_duplicates_are_equal_and_disagreeing_scales_conflict() {
    conflict_registry();
    let found = Currency::find("DUB").unwrap();
    assert_eq!(found.scale(), 2);
    assert_eq!(found.code(), "DUB");
    assert_eq!(Currency::find("ZZZ"), Err(MoneyError::ConflictingCurrency));
    assert_eq!(Currency::find("zzz"), Err(MoneyError::InvalidCurrency));
    assert_eq!(Currency::find("USD").unwrap().code(), "USD");
    assert_eq!(Currency::find("usd").unwrap().code(), "usd");
    assert_eq!(
        AnyMoney::<Minor<i64>>::parse_registered("ZZZ 1.00", Round::Unnecessary),
        Err(MoneyError::ConflictingCurrency)
    );
}
