use karats::{Money, Usd};

fn main() {
    let price = Money::<Usd>::from_minor(10);
    let _ = price * 3i32;
}
