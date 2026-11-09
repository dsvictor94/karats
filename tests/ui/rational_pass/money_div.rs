use karats::{Money, RatioParts, Usd};
fn main() {
    let a = Money::<Usd>::from_minor(10);
    let b = Money::<Usd>::from_minor(4);
    let rate: RatioParts = a / b;
    assert_eq!(rate, RatioParts::new(5, 2).unwrap());
}
