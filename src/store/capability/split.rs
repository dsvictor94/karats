#[cfg(feature = "alloc")]
extern crate alloc;

use crate::error::MoneyError;
use crate::store::Store;

/// Equal split and weighted allocate on integer stores (`Dec` omits this capability).
pub(crate) trait SplitAllocate: Store {
    fn split_array_raw<const N: usize>(raw: Self::Raw) -> Result<[Self::Raw; N], MoneyError>;
    fn split_into_raw(raw: Self::Raw, out: &mut [Self::Raw]) -> Result<(), MoneyError>;
    fn split_each(
        raw: Self::Raw,
        n: usize,
        write: impl FnMut(usize, Self::Raw) -> Result<(), MoneyError>,
    ) -> Result<(), MoneyError>;
    fn allocate_into_raw(
        raw: Self::Raw,
        weights: &[u32],
        out: &mut [Self::Raw],
    ) -> Result<(), MoneyError>;
    fn allocate_each(
        raw: Self::Raw,
        weights: &[u32],
        n: usize,
        write: impl FnMut(usize, Self::Raw) -> Result<(), MoneyError>,
    ) -> Result<(), MoneyError>;
    #[cfg(feature = "alloc")]
    fn split_vec_raw(raw: Self::Raw, n: usize) -> Result<alloc::vec::Vec<Self::Raw>, MoneyError>;
    #[cfg(feature = "alloc")]
    fn allocate_vec_raw(
        raw: Self::Raw,
        weights: &[u32],
    ) -> Result<alloc::vec::Vec<Self::Raw>, MoneyError>;
}