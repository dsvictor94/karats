use karats::{define_currency, iso, set_registry};

define_currency!(DupExtra, "USD", 0);

fn main() {
    let _ = set_registry!(..iso::ALL, DupExtra);
}