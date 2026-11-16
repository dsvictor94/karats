use karats::{AnyMoney, Currency, Minor, MoneyError, Round, define_currency};

define_currency!(DupSameA, "DUB", 2);
define_currency!(DupSameB, "DUB", 2);
define_currency!(ConflictA, "ZZZ", 2);
define_currency!(ConflictB, "ZZZ", 3);
define_currency!(UsdLower, "usd", 2);

#[test]
fn same_scale_duplicates_are_equal_and_disagreeing_scales_conflict() {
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
