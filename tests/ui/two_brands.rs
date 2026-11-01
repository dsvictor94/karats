use karats::generativity::make_guard;
use karats::{Currency, CurrencyGuard};

fn check() {
    let usd = Currency::new("USD", 2).unwrap();
    make_guard!(left);
    let a = CurrencyGuard::bind(left, usd);
    let x = a.from_minor(1i64);
    make_guard!(right);
    let b = CurrencyGuard::bind(right, usd);
    let y = b.from_minor(1i64);
    let _sum = x + y;
}

fn main() {
    check();
}
