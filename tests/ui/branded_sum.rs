use karats::{BrandedCurrency, Minor, Money};

fn assert_sum<T: core::iter::Sum>() {}

fn main() {
    assert_sum::<Money<BrandedCurrency<'static>, Minor<i64>>>();
}