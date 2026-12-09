use karats::{BrandedCurrency, Minor, Money};

fn main() {
    let _ = Money::<BrandedCurrency<'static>, Minor<i64>>::from_raw(1);
}