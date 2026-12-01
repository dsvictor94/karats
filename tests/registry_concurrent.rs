use std::sync::{Arc, Barrier};
use std::thread;

use karats::{Currency, MoneyError, define_currency, set_registry};

define_currency!(ConCoin, "CONC", 2);

#[test]
fn concurrent_set_and_find() {
    static TABLE: &[&karats::Currency<'static>] = &[ConCoin::INFO];
    let barrier = Arc::new(Barrier::new(3));
    let h1 = thread::spawn({
        let b = Arc::clone(&barrier);
        move || {
            b.wait();
            set_registry(TABLE)
        }
    });
    let h2 = thread::spawn({
        let b = Arc::clone(&barrier);
        move || {
            b.wait();
            set_registry(TABLE)
        }
    });
    let finder = thread::spawn({
        let b = Arc::clone(&barrier);
        move || {
            b.wait();
            let _ = Currency::find("USD");
        }
    });
    let r1 = h1.join().unwrap();
    let r2 = h2.join().unwrap();
    finder.join().unwrap();
    assert!(matches!(
        (r1, r2),
        (Ok(()), Err(MoneyError::RegistryAlreadySet))
            | (Err(MoneyError::RegistryAlreadySet), Ok(()))
    ));
}
