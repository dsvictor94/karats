//! [`Money::checked_ratio`] and [`AnyMoney::checked_ratio`] on every store.

#![cfg(feature = "std")]

use karats::{
    AnyMoney, CoreArithmetic, Currency, Fixed, Minor, Money, MoneyError, Ratio, Round, ScaleBy,
    StaticCurrency, Store, define_currency,
};

define_currency!(CrUsd, "CRUSD", 2);
define_currency!(CrJpy, "CRJPY", 0);

const I128_MIN_U: u128 = 1u128 << 127;

fn assert_round_trip<S: Store + CoreArithmetic + ScaleBy<Ratio>>(
    total: Money<CrUsd, S>,
    part: Money<CrUsd, S>,
) where
    S::Raw: Copy + PartialEq + core::fmt::Debug,
{
    let share = part.checked_ratio(total).expect("checked_ratio");
    assert_eq!(
        total.checked_mul(share, Round::Unnecessary).unwrap().raw(),
        part.raw()
    );
}

#[test]
fn minor_i64_money() {
    let total = Money::<CrUsd>::from_minor(100);
    let part = Money::<CrUsd>::from_minor(25);
    assert_eq!(
        part.checked_ratio(total),
        Ok(Ratio::try_from_parts(1, 4).unwrap())
    );
    assert_eq!(Money::<CrUsd>::zero().checked_ratio(total), Ok(Ratio::ZERO));
    assert_eq!(
        part.checked_ratio(Money::<CrUsd>::zero()),
        Err(MoneyError::DivisionByZero)
    );
    assert_round_trip(total, part);
}

#[test]
fn minor_i128_money() {
    let total = Money::<CrUsd, Minor<i128>>::from_minor(100);
    let part = Money::<CrUsd, Minor<i128>>::from_minor(40);
    assert_eq!(
        part.checked_ratio(total),
        Ok(Ratio::try_from_parts(2, 5).unwrap())
    );
    assert_eq!(
        Money::<CrUsd, Minor<i128>>::from_raw(i128::MIN)
            .checked_ratio(Money::<CrUsd, Minor<i128>>::from_raw(i128::MIN)),
        Ok(Ratio::ONE)
    );
    assert_eq!(
        Money::<CrUsd, Minor<i128>>::from_raw(i128::MIN)
            .checked_ratio(Money::<CrUsd, Minor<i128>>::from_raw(-1)),
        Err(MoneyError::Overflow)
    );
    assert_eq!(
        Money::<CrUsd, Minor<i128>>::from_raw(1)
            .checked_ratio(Money::<CrUsd, Minor<i128>>::from_raw(i128::MIN)),
        Ok(Ratio::try_from_parts(-1, I128_MIN_U).unwrap())
    );
    assert_round_trip(total, part);
}

#[test]
fn fixed_money_currency_scale_differs_from_store_scale() {
    // CRUSD is scale 2; Fixed<_, 4> stores four decimal digits per unit.
    let total = Money::<CrUsd, Fixed<i64, 4>>::from_raw(10_000);
    let part = Money::<CrUsd, Fixed<i64, 4>>::from_raw(2_500);
    assert_eq!(
        part.checked_ratio(total),
        Ok(Ratio::try_from_parts(1, 4).unwrap())
    );
    assert_round_trip(total, part);
}

#[test]
fn fixed_i128_money() {
    let total = Money::<CrUsd, Fixed<i128, 2>>::from_raw(200);
    let part = Money::<CrUsd, Fixed<i128, 2>>::from_raw(50);
    assert_eq!(
        part.checked_ratio(total),
        Ok(Ratio::try_from_parts(1, 4).unwrap())
    );
    assert_round_trip(total, part);
}

#[test]
fn any_money_currency_mismatch_before_division_by_zero() {
    let usd = *CrUsd::INFO;
    let eur = Currency::new("EUR", 2);
    let mills = Currency::new("CRUSD", 3);
    let ten = AnyMoney::<Minor<i64>>::from_minor(usd, 10);
    let zero_eur = AnyMoney::<Minor<i64>>::from_minor(eur, 0);
    let zero_mills = AnyMoney::<Minor<i64>>::from_minor(mills, 0);
    assert_eq!(
        ten.checked_ratio(zero_eur),
        Err(MoneyError::CurrencyMismatch)
    );
    assert_eq!(
        ten.checked_ratio(zero_mills),
        Err(MoneyError::CurrencyMismatch)
    );
    assert_eq!(
        ten.checked_ratio(AnyMoney::<Minor<i64>>::from_minor(usd, 0)),
        Err(MoneyError::DivisionByZero)
    );
}

#[test]
fn any_money_minor_i64() {
    let c = *CrUsd::INFO;
    let total = AnyMoney::<Minor<i64>>::from_minor(c, 100);
    let part = AnyMoney::<Minor<i64>>::from_minor(c, 30);
    assert_eq!(
        part.checked_ratio(total),
        Ok(Ratio::try_from_parts(3, 10).unwrap())
    );
    let share = part.checked_ratio(total).unwrap();
    assert_eq!(
        total.checked_mul(share, Round::Unnecessary).unwrap().raw(),
        part.raw()
    );
}

#[test]
fn any_money_fixed() {
    let c = *CrUsd::INFO;
    let total = AnyMoney::<Fixed<i64, 4>>::from_raw(c, 800);
    let part = AnyMoney::<Fixed<i64, 4>>::from_raw(c, 200);
    assert_eq!(
        part.checked_ratio(total),
        Ok(Ratio::try_from_parts(1, 4).unwrap())
    );
}

#[cfg(feature = "decimal")]
mod decimal {
    use super::*;
    use karats::Dec;
    use rust_decimal::Decimal;

    fn dec(mant: i128, scale: u32) -> Decimal {
        Decimal::try_from_i128_with_scale(mant, scale).unwrap()
    }

    fn ratio_pow10_28() -> Ratio {
        let unit = Ratio::try_from(dec(1, 28)).unwrap();
        Ratio::try_from_parts(i128::try_from(unit.denom()).unwrap(), 1).unwrap()
    }

    #[test]
    fn money_dec_differing_scales() {
        let total = Money::<CrUsd, Dec>::from_raw(dec(100, 2));
        let part = Money::<CrUsd, Dec>::from_raw(dec(25, 2));
        assert_eq!(
            part.checked_ratio(total),
            Ok(Ratio::try_from_parts(1, 4).unwrap())
        );

        assert_eq!(
            Money::<CrUsd, Dec>::from_raw(dec(100, 2))
                .checked_ratio(Money::<CrUsd, Dec>::from_raw(dec(25, 1))),
            Ok(Ratio::try_from_parts(2, 5).unwrap())
        );

        assert_eq!(
            Money::<CrUsd, Dec>::from_raw(dec(1, 0))
                .checked_ratio(Money::<CrUsd, Dec>::from_raw(dec(1, 28))),
            Ok(ratio_pow10_28())
        );

        assert_eq!(
            Money::<CrUsd, Dec>::from_raw(dec(1, 28))
                .checked_ratio(Money::<CrUsd, Dec>::from_raw(dec(1, 0))),
            Ok(Ratio::try_from(dec(1, 28)).unwrap())
        );

        let lhs = dec(3_000_000_000_000_000_000_000_000_000, 0);
        let rhs = dec(3_000_000_000_000_000_000_000_000_000, 28);
        assert_eq!(
            Money::<CrUsd, Dec>::from_raw(lhs).checked_ratio(Money::<CrUsd, Dec>::from_raw(rhs)),
            Ok(ratio_pow10_28())
        );

        assert_eq!(
            Money::<CrUsd, Dec>::from_raw(Decimal::MAX)
                .checked_ratio(Money::<CrUsd, Dec>::from_raw(dec(1, 28))),
            Err(MoneyError::Overflow)
        );

        assert_round_trip(
            Money::<CrUsd, Dec>::from_raw(dec(100, 2)),
            Money::<CrUsd, Dec>::from_raw(dec(40, 2)),
        );
    }

    #[test]
    fn any_money_dec() {
        let c = *CrUsd::INFO;
        let total = AnyMoney::<Dec>::from_raw(c, dec(10, 1));
        let part = AnyMoney::<Dec>::from_raw(c, dec(4, 1));
        assert_eq!(
            part.checked_ratio(total),
            Ok(Ratio::try_from_parts(2, 5).unwrap())
        );
    }
}
