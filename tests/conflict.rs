use karats::{Currency, MoneyError, define_currency};

define_currency!(DupSameA, "DUB", 2);
define_currency!(DupSameB, "DUB", 2);
define_currency!(ConflictA, "ZZZ", 2);
define_currency!(ConflictB, "ZZZ", 3);
define_currency!(UsdLower, "usd", 2);

#[test]
fn same_scale_duplicates_are_equal_and_disagreeing_scales_conflict() {
    let found = Currency::find("dub").unwrap();
    assert_eq!(found.scale(), 2);
    assert_eq!(found.code(), "DUB");
    assert_eq!(Currency::find("ZZZ"), Err(MoneyError::ConflictingCurrency));
    assert_eq!(Currency::find("zzz"), Err(MoneyError::ConflictingCurrency));
    assert_eq!(Currency::find("USD"), Err(MoneyError::ConflictingCurrency));
    assert_eq!(Currency::find("usd"), Err(MoneyError::ConflictingCurrency));
}
