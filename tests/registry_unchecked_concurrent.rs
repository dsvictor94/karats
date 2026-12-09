#![cfg(all(feature = "std", feature = "iso"))]

//! Concurrent `set_registry_unchecked` vs `find` (run under Miri in CI).

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::{Arc, Barrier};
use std::thread;

use karats::{Currency, StaticCurrency, define_currency, set_registry_unchecked};

define_currency!(UncConc, "UCON", 2);

#[test]
fn unchecked_concurrent_set_and_find() {
    static TABLE: &[&karats::Currency<'static>] = &[UncConc::INFO];
    let barrier = Arc::new(Barrier::new(4));
    let set_panic = Arc::new(std::sync::Mutex::new(false));

    let setter = {
        let b = Arc::clone(&barrier);
        let panicked = Arc::clone(&set_panic);
        thread::spawn(move || {
            b.wait();
            let result = catch_unwind(AssertUnwindSafe(|| unsafe {
                set_registry_unchecked(TABLE);
            }));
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
                let custom = Currency::find("UCON").is_ok();
                let usd = Currency::find("USD").is_ok();
                assert_eq!(
                    usd, !custom,
                    "lookup must be all-default (USD only) or all-installed (UCON only)"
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
        assert!(Currency::find("UCON").is_err());
    } else {
        assert!(Currency::find("UCON").is_ok());
        assert!(Currency::find("USD").is_err());
    }
}
