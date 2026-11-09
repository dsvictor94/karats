use karats::{Money, Usd};
fn main() {
    let a = Money::<Usd>::from_minor(10);
    let b = Money::<Usd>::from_minor(4);
    let _ = a / b;
}
