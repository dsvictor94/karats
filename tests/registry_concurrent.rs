#![cfg(all(feature = "std", feature = "iso"))]

//! Concurrent set vs find: coherent default or installed table, never a mix.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::{Arc, Barrier};
use std::thread;

use karats::{Currency, StaticCurrency, define_currency, set_registry};

define_currency!(ConCoin, "CONC", 2);

#[test]
fn concurrent_set_and_find() {
    static TABLE: &[&karats::Currency<'static>] = &[ConCoin::INFO];
    let barrier = Arc::new(Barrier::new(4));
    let set_panic = Arc::new(std::sync::Mutex::new(false));

    let setter = {
        let b = Arc::clone(&barrier);
        let panicked = Arc::clone(&set_panic);
        thread::spawn(move || {
            b.wait();
            let result = catch_unwind(AssertUnwindSafe(|| set_registry(TABLE)));
            if result.is_err() {
                *panicked.lock().unwrap() = true;
            }
        })
    };

    let mut finders = Vec::new();
    for _ in 0..3 {
        let b = Arc::clone(&barrier);
        finders.push(thread::spawn(move || {
            b.wait();
            for _ in 0..64 {
                let conc = Currency::find("CONC").is_ok();
                let usd = Currency::find("USD").is_ok();
                assert_eq!(
                    usd, !conc,
                    "lookup must be all-default (USD only) or all-installed (CONC only)"
                );
            }
        }));
    }

    setter.join().unwrap();
    for h in finders {
        h.join().unwrap();
    }

    let set_failed = *set_panic.lock().unwrap();
    if set_failed {
        assert!(Currency::find("USD").is_ok());
        assert!(Currency::find("CONC").is_err());
    } else {
        assert!(Currency::find("CONC").is_ok());
        assert!(Currency::find("USD").is_err());
    }
}
