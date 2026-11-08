use karats::{Fraction, Money, Usd};

fn main() {
    let price = Money::<Usd>::from_minor(100);
    let rate = Fraction::new(1, 4).unwrap();
    let _ = price * rate;
}
