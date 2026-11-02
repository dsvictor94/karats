//! Largest-remainder split and allocate. Parts sum to the original amount.
//!
//! Equal split is allocate with equal weights. Every remainder ties, so the
//! lower index receives the leftover unit: 800 split in three is
//! `[267, 267, 266]`.

use crate::error::MoneyError;
use crate::wide::U256;

pub(crate) fn split_i64(amount: i64, out: &mut [i64]) -> Result<(), MoneyError> {
    split_equal(i128::from(amount), out.len(), |index, part| {
        out[index] = i64::try_from(part).map_err(|_| MoneyError::Overflow)?;
        Ok(())
    })
}

pub(crate) fn split_i128(amount: i128, out: &mut [i128]) -> Result<(), MoneyError> {
    split_equal(amount, out.len(), |index, part| {
        out[index] = part;
        Ok(())
    })
}

fn signed_part(mag: u128, neg: bool) -> Result<i128, MoneyError> {
    if !neg {
        i128::try_from(mag).map_err(|_| MoneyError::Overflow)
    } else if mag == 1u128 << 127 {
        Ok(i128::MIN)
    } else if mag > i128::MAX as u128 {
        Err(MoneyError::Overflow)
    } else {
        Ok(-(mag as i128))
    }
}

fn split_equal(
    amount: i128,
    n: usize,
    mut write: impl FnMut(usize, i128) -> Result<(), MoneyError>,
) -> Result<(), MoneyError> {
    if n == 0 {
        return Err(MoneyError::SplitByZero);
    }
    let neg = amount < 0;
    let abs = amount.unsigned_abs();
    let n_u = u128::try_from(n).map_err(|_| MoneyError::Overflow)?;
    let base = abs / n_u;
    let extra = usize::try_from(abs % n_u).map_err(|_| MoneyError::Overflow)?;
    for i in 0..n {
        let part_abs = if i < extra { base + 1 } else { base };
        write(i, signed_part(part_abs, neg)?)?;
    }
    Ok(())
}

pub(crate) fn allocate_i64(
    amount: i64,
    weights: &[u32],
    out: &mut [i64],
) -> Result<(), MoneyError> {
    allocate_abs(i128::from(amount), weights, out.len(), |index, part| {
        out[index] = i64::try_from(part).map_err(|_| MoneyError::Overflow)?;
        Ok(())
    })
}

pub(crate) fn split_i64_each(
    amount: i64,
    n: usize,
    mut write: impl FnMut(usize, i64) -> Result<(), MoneyError>,
) -> Result<(), MoneyError> {
    split_equal(i128::from(amount), n, move |index, part| {
        write(
            index,
            i64::try_from(part).map_err(|_| MoneyError::Overflow)?,
        )
    })
}

pub(crate) fn split_i128_each(
    amount: i128,
    n: usize,
    write: impl FnMut(usize, i128) -> Result<(), MoneyError>,
) -> Result<(), MoneyError> {
    split_equal(amount, n, write)
}

pub(crate) fn allocate_i64_each(
    amount: i64,
    weights: &[u32],
    n: usize,
    mut write: impl FnMut(usize, i64) -> Result<(), MoneyError>,
) -> Result<(), MoneyError> {
    allocate_abs(i128::from(amount), weights, n, |index, part| {
        write(
            index,
            i64::try_from(part).map_err(|_| MoneyError::Overflow)?,
        )
    })
}

pub(crate) fn allocate_i128_each(
    amount: i128,
    weights: &[u32],
    n: usize,
    write: impl FnMut(usize, i128) -> Result<(), MoneyError>,
) -> Result<(), MoneyError> {
    allocate_abs(amount, weights, n, write)
}

pub(crate) fn allocate_i128(
    amount: i128,
    weights: &[u32],
    out: &mut [i128],
) -> Result<(), MoneyError> {
    allocate_abs(amount, weights, out.len(), |index, part| {
        out[index] = part;
        Ok(())
    })
}

fn allocate_abs(
    amount: i128,
    weights: &[u32],
    n: usize,
    mut write: impl FnMut(usize, i128) -> Result<(), MoneyError>,
) -> Result<(), MoneyError> {
    if weights.len() != n || weights.is_empty() {
        return Err(MoneyError::EmptyAllocation);
    }
    let mut total: u128 = 0;
    for w in weights {
        total = total
            .checked_add(u128::from(*w))
            .ok_or(MoneyError::Overflow)?;
    }
    if total == 0 {
        return Err(MoneyError::ZeroWeightSum);
    }
    let neg = amount < 0;
    let abs = amount.unsigned_abs();
    let mut sum_base: u128 = 0;
    for w in weights {
        let (base, _) = share(abs, u128::from(*w), total)?;
        sum_base = sum_base.checked_add(base).ok_or(MoneyError::Overflow)?;
    }
    let leftover = abs - sum_base;
    for i in 0..n {
        let (base, rem) = share(abs, u128::from(weights[i]), total)?;
        let mut better = 0u128;
        if rem != 0 {
            for (j, w) in weights.iter().enumerate() {
                let (_, other) = share(abs, u128::from(*w), total)?;
                if other > rem || (other == rem && j < i) {
                    better += 1;
                }
            }
        }
        let mag = if rem != 0 && better < leftover {
            base + 1
        } else {
            base
        };
        write(i, signed_part(mag, neg)?)?;
    }
    Ok(())
}

fn share(amount: u128, weight: u128, total: u128) -> Result<(u128, u128), MoneyError> {
    let prod = U256::from_u128(amount).mul_u128(weight)?;
    let (quot, rem) = prod.div_rem_u128(total)?;
    if quot.hi != 0 {
        return Err(MoneyError::Overflow);
    }
    Ok((quot.lo, rem))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn moneyphp_examples_and_signs() {
        let mut out = [0i64; 2];
        allocate_i64(5, &[70, 30], &mut out).unwrap();
        assert_eq!(out, [4, 1]);
        allocate_i64(5, &[30, 70], &mut out).unwrap();
        assert_eq!(out, [2, 3]);
        allocate_i64(-5, &[1, 1], &mut out).unwrap();
        assert_eq!(out, [-3, -2]);

        let mut three = [0i64; 3];
        split_i64(800, &mut three).unwrap();
        assert_eq!(three, [267, 267, 266]);
        assert_eq!(three.iter().sum::<i64>(), 800);

        let mut zero_w = [0i64; 2];
        allocate_i64(5, &[0, 1], &mut zero_w).unwrap();
        assert_eq!(zero_w, [0, 5]);
        assert_eq!(split_i64(1, &mut []), Err(MoneyError::SplitByZero));
        assert_eq!(
            allocate_i64(1, &[0, 0], &mut out),
            Err(MoneyError::ZeroWeightSum)
        );

        let mut min_parts = [0i64; 2];
        split_i64(i64::MIN, &mut min_parts).unwrap();
        assert_eq!(
            min_parts[0] as i128 + min_parts[1] as i128,
            i64::MIN as i128
        );
        let mut only = [0i128; 1];
        allocate_i128(i128::MIN, &[1], &mut only).unwrap();
        assert_eq!(only[0], i128::MIN);
    }
}
