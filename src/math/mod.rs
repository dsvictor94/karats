pub(crate) mod div;
pub(crate) mod pow10;
pub(crate) mod rescale;
pub(crate) mod u256;

#[cfg(feature = "decimal")]
pub(crate) mod dec;
#[cfg(feature = "decimal")]
pub(crate) mod mantissa;

pub(crate) use u256::{fit_i64_u64, fit_i128_u128};

#[cfg(feature = "decimal")]
pub(crate) fn gcd_u128(mut a: u128, mut b: u128) -> u128 {
    while b != 0 {
        let r = a % b;
        a = b;
        b = r;
    }
    a
}
