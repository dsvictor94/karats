use karats::{BrandedCurrency, Minor, Money};

fn main() {
    let _ = [].into_iter().sum::<Money<BrandedCurrency<'static>, Minor<i64>>>();
}