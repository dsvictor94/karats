use karats::{Fixed, Minor, Money, Usd};

fn main() {
    let minor = Money::<Usd, Minor<i64>>::from_minor(1);
    let wide = Money::<Usd, Minor<i128>>::from_minor(1);
    let _ = minor.checked_add(wide);
    let fixed = Money::<Usd, Fixed<i64, 2>>::from_fixed(1);
    let _ = minor + fixed;
}
