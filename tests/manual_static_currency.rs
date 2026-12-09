#![cfg(feature = "std")]

//! Manual [`StaticCurrency`] works with [`Money`] without `define_currency!`.

use karats::{Currency, Minor, Money, StaticCurrency};

struct HandMade;

impl StaticCurrency for HandMade {
    const INFO: &'static Currency<'static> = {
        static STORAGE: Currency<'static> = Currency::new("HND", 2);
        &STORAGE
    };
}

#[test]
fn manual_static_currency_money() {
    let price = Money::<HandMade, Minor<i64>>::from_minor(1_999);
    assert_eq!(price.raw(), 1_999);
    let sum = price + Money::<HandMade>::from_minor(1);
    assert_eq!(sum.raw(), 2_000);
    assert_eq!(HandMade::INFO.scale(), 2);
}
