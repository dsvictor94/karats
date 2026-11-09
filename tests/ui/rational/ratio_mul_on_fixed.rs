use karats::{Fixed, Money, Usd};

fn main() {
    let price = Money::<Usd, Fixed<i64, 4>>::from_fixed(10_000);
    let rate = karats::ratio(1, 4).unwrap();
    let _ = price * rate;
}
