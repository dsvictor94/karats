#![cfg(all(feature = "std", feature = "iso"))]

//! `set_registry!` / `set_registry_unchecked!` syntax compiles (no install).

use karats::{define_currency, iso};

define_currency!(TrailCoin, "TRIL", 2);
define_currency!(SoloCoin, "SOLO", 2);

#[test]
fn registry_table_macro_compiles() {
    fn check() {
        let _empty = karats::__registry_table!();
        let _trail = karats::__registry_table!(TrailCoin,);
        let _slice = karats::__registry_table!(..iso::ALL,);
        let _both = karats::__registry_table!(..iso::ALL, SoloCoin,);
        assert_eq!(_empty.len(), 0);
        assert_eq!(_trail.len(), 1);
        assert!(_slice.len() > 1);
        assert_eq!(_both.len(), _slice.len() + 1);
    }
    check();
}
