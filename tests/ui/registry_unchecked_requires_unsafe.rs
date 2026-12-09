use karats::{define_currency, set_registry_unchecked};

define_currency!(UiUnchecked, "UICH", 2);

fn main() {
    set_registry_unchecked!(UiUnchecked);
}