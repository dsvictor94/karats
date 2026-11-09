use karats::{Money, Ratio, Usd};
fn main() {
    let a = Money::<Usd>::from_minor(10);
    let b = Money::<Usd>::from_minor(4);
    let rate: Ratio<i128> = a / b;
    assert_eq!(rate, karats::ratio(5, 2).unwrap());
}
