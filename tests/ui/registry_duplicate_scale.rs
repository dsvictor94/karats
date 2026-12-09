use karats::define_currency;

define_currency!(DupA, "DUPD", 2);
define_currency!(DupB, "DUPD", 4);

fn main() {
    let _ = karats::set_registry!(DupA, DupB);
}