//! Powers of ten that fit in a machine integer.
//!
//! `10^19` fits in `u64` but not `i64`. `10^38` fits in both `u128` and `i128`.
//! `10^39` fits in neither.

pub(crate) const POW10_U128: [u128; 39] = {
    let mut table = [0u128; 39];
    table[0] = 1;
    let mut i = 1;
    while i < table.len() {
        table[i] = table[i - 1] * 10;
        i += 1;
    }
    table
};

pub(crate) const fn pow10_u64(exp: u32) -> Option<u64> {
    if exp > 19 {
        return None;
    }
    let mut acc: u64 = 1;
    let mut i = 0;
    while i < exp {
        acc *= 10;
        i += 1;
    }
    Some(acc)
}

pub(crate) const fn pow10_i64(exp: u32) -> Option<i64> {
    if exp > 18 {
        return None;
    }
    match pow10_u64(exp) {
        Some(value) => Some(value as i64),
        None => None,
    }
}

pub(crate) const fn pow10_u128(exp: u32) -> Option<u128> {
    if exp > 38 {
        return None;
    }
    Some(POW10_U128[exp as usize])
}

pub(crate) const fn pow10_i128(exp: u32) -> Option<i128> {
    match pow10_u128(exp) {
        Some(value) => Some(value as i128),
        None => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bounds() {
        assert_eq!(pow10_u64(0), Some(1));
        assert_eq!(pow10_u64(18), Some(1_000_000_000_000_000_000));
        assert_eq!(pow10_u64(19), Some(10_000_000_000_000_000_000));
        assert_eq!(pow10_u64(20), None);
        assert_eq!(pow10_i64(18), Some(1_000_000_000_000_000_000));
        assert_eq!(pow10_i64(19), None);
        assert_eq!(pow10_u128(38).unwrap(), 10u128.pow(38));
        assert!(pow10_u128(39).is_none());
        assert!(pow10_i128(38).is_some());
        assert!(pow10_i128(39).is_none());
    }
}
