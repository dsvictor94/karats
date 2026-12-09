#[cfg(feature = "iso")]
fn main() {
    let _ = karats::set_registry!(karats::Usd, karats::Usd);
}

#[cfg(not(feature = "iso"))]
fn main() {}