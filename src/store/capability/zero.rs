use crate::store::Store;

/// The raw value that represents zero in this store.
pub(crate) trait ZeroRaw: Store {
    fn zero_raw() -> Self::Raw;
}