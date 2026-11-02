use karats::{Money, Eur, Usd};

fn main() {
    let usd = Money::<Usd>::from_minor(1);
    let eur = Money::<Eur>::from_minor(1);
    let _ = usd + eur;
}
