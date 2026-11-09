use karats::{Money, Usd};

fn main() {
    let price = Money::<Usd>::from_minor(100);
    let _ = price / 2;
}
