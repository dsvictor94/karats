use karats::{Currency, MoneyError, define_currency};

define_currency!(OnceCoin, "ONCE", 2);

#[test]
fn set_once_errors_on_second_call() {
    karats::set_registry!(OnceCoin).expect("first set_registry");
    assert_eq!(
        karats::set_registry!(OnceCoin),
        Err(MoneyError::RegistryAlreadySet)
    );
    assert_eq!(Currency::find("ONCE").unwrap().code(), "ONCE");
}
