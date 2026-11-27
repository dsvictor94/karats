#[cfg(feature = "alloc")]
extern crate alloc;

use crate::error::MoneyError;
use crate::split;
use crate::store::{Fixed, Minor, Store};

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

impl SplitAllocate for Minor<i64> {
    fn split_array_raw<const N: usize>(raw: i64) -> Result<[i64; N], MoneyError> {
        let mut out = [0; N];
        split::split_i64(raw, &mut out)?;
        Ok(out)
    }
    fn split_into_raw(raw: i64, out: &mut [i64]) -> Result<(), MoneyError> {
        split::split_i64(raw, out)
    }
    fn split_each(
        raw: i64,
        n: usize,
        write: impl FnMut(usize, i64) -> Result<(), MoneyError>,
    ) -> Result<(), MoneyError> {
        split::split_i64_each(raw, n, write)
    }
    fn allocate_into_raw(raw: i64, weights: &[u32], out: &mut [i64]) -> Result<(), MoneyError> {
        split::allocate_i64(raw, weights, out)
    }
    fn allocate_each(
        raw: i64,
        weights: &[u32],
        n: usize,
        write: impl FnMut(usize, i64) -> Result<(), MoneyError>,
    ) -> Result<(), MoneyError> {
        split::allocate_i64_each(raw, weights, n, write)
    }
    #[cfg(feature = "alloc")]
    fn split_vec_raw(raw: i64, n: usize) -> Result<alloc::vec::Vec<i64>, MoneyError> {
        let mut out = alloc::vec![0; n];
        split::split_i64(raw, &mut out)?;
        Ok(out)
    }
    #[cfg(feature = "alloc")]
    fn allocate_vec_raw(raw: i64, weights: &[u32]) -> Result<alloc::vec::Vec<i64>, MoneyError> {
        let mut out = alloc::vec![0; weights.len()];
        split::allocate_i64(raw, weights, &mut out)?;
        Ok(out)
    }
}

impl SplitAllocate for Minor<i128> {
    fn split_array_raw<const N: usize>(raw: i128) -> Result<[i128; N], MoneyError> {
        let mut out = [0; N];
        split::split_i128(raw, &mut out)?;
        Ok(out)
    }
    fn split_into_raw(raw: i128, out: &mut [i128]) -> Result<(), MoneyError> {
        split::split_i128(raw, out)
    }
    fn split_each(
        raw: i128,
        n: usize,
        write: impl FnMut(usize, i128) -> Result<(), MoneyError>,
    ) -> Result<(), MoneyError> {
        split::split_i128_each(raw, n, write)
    }
    fn allocate_into_raw(raw: i128, weights: &[u32], out: &mut [i128]) -> Result<(), MoneyError> {
        split::allocate_i128(raw, weights, out)
    }
    fn allocate_each(
        raw: i128,
        weights: &[u32],
        n: usize,
        write: impl FnMut(usize, i128) -> Result<(), MoneyError>,
    ) -> Result<(), MoneyError> {
        split::allocate_i128_each(raw, weights, n, write)
    }
    #[cfg(feature = "alloc")]
    fn split_vec_raw(raw: i128, n: usize) -> Result<alloc::vec::Vec<i128>, MoneyError> {
        let mut out = alloc::vec![0; n];
        split::split_i128(raw, &mut out)?;
        Ok(out)
    }
    #[cfg(feature = "alloc")]
    fn allocate_vec_raw(raw: i128, weights: &[u32]) -> Result<alloc::vec::Vec<i128>, MoneyError> {
        let mut out = alloc::vec![0; weights.len()];
        split::allocate_i128(raw, weights, &mut out)?;
        Ok(out)
    }
}

impl<const SCALE: u8> SplitAllocate for Fixed<i64, SCALE> {
    fn split_array_raw<const N: usize>(raw: i64) -> Result<[i64; N], MoneyError> {
        Minor::<i64>::split_array_raw(raw)
    }
    fn split_into_raw(raw: i64, out: &mut [i64]) -> Result<(), MoneyError> {
        Minor::<i64>::split_into_raw(raw, out)
    }
    fn split_each(
        raw: i64,
        n: usize,
        write: impl FnMut(usize, i64) -> Result<(), MoneyError>,
    ) -> Result<(), MoneyError> {
        Minor::<i64>::split_each(raw, n, write)
    }
    fn allocate_into_raw(raw: i64, weights: &[u32], out: &mut [i64]) -> Result<(), MoneyError> {
        Minor::<i64>::allocate_into_raw(raw, weights, out)
    }
    fn allocate_each(
        raw: i64,
        weights: &[u32],
        n: usize,
        write: impl FnMut(usize, i64) -> Result<(), MoneyError>,
    ) -> Result<(), MoneyError> {
        Minor::<i64>::allocate_each(raw, weights, n, write)
    }
    #[cfg(feature = "alloc")]
    fn split_vec_raw(raw: i64, n: usize) -> Result<alloc::vec::Vec<i64>, MoneyError> {
        Minor::<i64>::split_vec_raw(raw, n)
    }
    #[cfg(feature = "alloc")]
    fn allocate_vec_raw(raw: i64, weights: &[u32]) -> Result<alloc::vec::Vec<i64>, MoneyError> {
        Minor::<i64>::allocate_vec_raw(raw, weights)
    }
}

impl<const SCALE: u8> SplitAllocate for Fixed<i128, SCALE> {
    fn split_array_raw<const N: usize>(raw: i128) -> Result<[i128; N], MoneyError> {
        Minor::<i128>::split_array_raw(raw)
    }
    fn split_into_raw(raw: i128, out: &mut [i128]) -> Result<(), MoneyError> {
        Minor::<i128>::split_into_raw(raw, out)
    }
    fn split_each(
        raw: i128,
        n: usize,
        write: impl FnMut(usize, i128) -> Result<(), MoneyError>,
    ) -> Result<(), MoneyError> {
        Minor::<i128>::split_each(raw, n, write)
    }
    fn allocate_into_raw(raw: i128, weights: &[u32], out: &mut [i128]) -> Result<(), MoneyError> {
        Minor::<i128>::allocate_into_raw(raw, weights, out)
    }
    fn allocate_each(
        raw: i128,
        weights: &[u32],
        n: usize,
        write: impl FnMut(usize, i128) -> Result<(), MoneyError>,
    ) -> Result<(), MoneyError> {
        Minor::<i128>::allocate_each(raw, weights, n, write)
    }
    #[cfg(feature = "alloc")]
    fn split_vec_raw(raw: i128, n: usize) -> Result<alloc::vec::Vec<i128>, MoneyError> {
        Minor::<i128>::split_vec_raw(raw, n)
    }
    #[cfg(feature = "alloc")]
    fn allocate_vec_raw(raw: i128, weights: &[u32]) -> Result<alloc::vec::Vec<i128>, MoneyError> {
        Minor::<i128>::allocate_vec_raw(raw, weights)
    }
}