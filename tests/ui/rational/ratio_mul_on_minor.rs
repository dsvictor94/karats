use karats::{RatioParts, Money, Usd};

fn main() {
    let price = Money::<Usd>::from_minor(100);
    let rate = RatioParts::new(1, 4).unwrap();
    let _ = price * rate;
}
