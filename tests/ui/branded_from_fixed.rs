use karats::{BrandedCurrency, Fixed, Money};

fn main() {
    let _ = Money::<BrandedCurrency<'static>, Fixed<i64, 2>>::from_fixed(1);
}