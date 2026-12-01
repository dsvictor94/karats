use karats::{BrandedCurrency, StaticCurrency};

fn needs_static<C: StaticCurrency>() {}

fn main() {
    needs_static::<BrandedCurrency<'static>>();
}