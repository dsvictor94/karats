use karats::{AnyMoney, Minor, Usd};

fn main() {
    let price = AnyMoney::<Minor<i64>>::from_minor(*Usd::INFO, 10);
    let _ = 3 * price;
}