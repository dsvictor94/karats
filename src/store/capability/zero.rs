use crate::store::{Fixed, Minor, Store};

/// The raw value that represents zero in this store.
pub(crate) trait ZeroRaw: Store {
    fn zero_raw() -> Self::Raw;
}

impl ZeroRaw for Minor<i64> {
    fn zero_raw() -> i64 {
        0
    }
}

impl ZeroRaw for Minor<i128> {
    fn zero_raw() -> i128 {
        0
    }
}

impl<const SCALE: u8> ZeroRaw for Fixed<i64, SCALE> {
    fn zero_raw() -> i64 {
        0
    }
}

impl<const SCALE: u8> ZeroRaw for Fixed<i128, SCALE> {
    fn zero_raw() -> i128 {
        0
    }
}

#[cfg(feature = "decimal")]
mod dec {
    use super::*;
    use crate::store::Dec;
    use rust_decimal::Decimal;

    impl ZeroRaw for Dec {
        fn zero_raw() -> Decimal {
            Decimal::ZERO
        }
    }
}