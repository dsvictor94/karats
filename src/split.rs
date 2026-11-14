//! Largest-remainder split and allocate. Parts sum to the original amount.
//!
//! Equal split is allocate with equal weights. Every remainder ties, so the
//! lower index receives the leftover unit: 800 split in three is
//! `[267, 267, 266]`.
//!
//! An `i64` amount is split with `u64` division. Allocation multiplies that
//! magnitude by a `u32` weight; the product fits in `u128`. An `i128` amount
//! times a weight can exceed `u128`, so that product uses [`crate::wide::U256`].

use crate::error::MoneyError;
use crate::wide::U256;
use crate::wide::{fit_i64_u64, fit_i128_u128};

pub(crate) fn split_i64(amount: i64, out: &mut [i64]) -> Result<(), MoneyError> {
    split_i64_each(amount, out.len(), |index, part| {
        out[index] = part;
        Ok(())
    })
}

pub(crate) fn split_i128(amount: i128, out: &mut [i128]) -> Result<(), MoneyError> {
    split_i128_each(amount, out.len(), |index, part| {
        out[index] = part;
        Ok(())
    })
}

pub(crate) fn split_i64_each(
    amount: i64,
    n: usize,
    mut write: impl FnMut(usize, i64) -> Result<(), MoneyError>,
) -> Result<(), MoneyError> {
    if n == 0 {
        return Err(MoneyError::SplitByZero);
    }
    let neg = amount < 0;
    let abs = amount.unsigned_abs();
    let n_u = u64::try_from(n).map_err(|_| MoneyError::Overflow)?;
    let base = abs / n_u;
    let extra = usize::try_from(abs % n_u).map_err(|_| MoneyError::Overflow)?;
    for i in 0..n {
        let part = if i < extra { base + 1 } else { base };
        write(i, fit_i64_u64(neg, part)?)?;
    }
    Ok(())
}

pub(crate) fn split_i128_each(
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
        let part = if i < extra {
            base.checked_add(1).ok_or(MoneyError::Overflow)?
        } else {
            base
        };
        write(i, fit_i128_u128(neg, part)?)?;
    }
    Ok(())
}

pub(crate) fn allocate_i64(
    amount: i64,
    weights: &[u32],
    out: &mut [i64],
) -> Result<(), MoneyError> {
    allocate_i64_each(amount, weights, out.len(), |index, part| {
        out[index] = part;
        Ok(())
    })
}

pub(crate) fn allocate_i64_each(
    amount: i64,
    weights: &[u32],
    n: usize,
    mut write: impl FnMut(usize, i64) -> Result<(), MoneyError>,
) -> Result<(), MoneyError> {
    let total = weight_total(weights, n)?;
    let neg = amount < 0;
    let abs = amount.unsigned_abs();
    let mut sum_base: u128 = 0;
    for w in weights {
        let (base, _) = share_u64(abs, *w, total);
        sum_base = sum_base.checked_add(base).ok_or(MoneyError::Overflow)?;
    }
    let leftover = u128::from(abs) - sum_base;
    for i in 0..n {
        let (base, rem) = share_u64(abs, weights[i], total);
        let mut better = 0u128;
        if rem != 0 {
            for (j, w) in weights.iter().enumerate() {
                let (_, other) = share_u64(abs, *w, total);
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
        let mag = u64::try_from(mag).map_err(|_| MoneyError::Overflow)?;
        write(i, fit_i64_u64(neg, mag)?)?;
    }
    Ok(())
}

pub(crate) fn allocate_i128(
    amount: i128,
    weights: &[u32],
    out: &mut [i128],
) -> Result<(), MoneyError> {
    allocate_i128_each(amount, weights, out.len(), |index, part| {
        out[index] = part;
        Ok(())
    })
}

pub(crate) fn allocate_i128_each(
    amount: i128,
    weights: &[u32],
    n: usize,
    mut write: impl FnMut(usize, i128) -> Result<(), MoneyError>,
) -> Result<(), MoneyError> {
    let total = weight_total(weights, n)?;
    let neg = amount < 0;
    let abs = amount.unsigned_abs();
    let mut sum_base: u128 = 0;
    for w in weights {
        let (base, _) = share_u128(abs, *w, total)?;
        sum_base = sum_base.checked_add(base).ok_or(MoneyError::Overflow)?;
    }
    let leftover = abs - sum_base;
    for i in 0..n {
        let (base, rem) = share_u128(abs, weights[i], total)?;
        let mut better = 0u128;
        if rem != 0 {
            for (j, w) in weights.iter().enumerate() {
                let (_, other) = share_u128(abs, *w, total)?;
                if other > rem || (other == rem && j < i) {
                    better += 1;
                }
            }
        }
        let mag = if rem != 0 && better < leftover {
            base.checked_add(1).ok_or(MoneyError::Overflow)?
        } else {
            base
        };
        write(i, fit_i128_u128(neg, mag)?)?;
    }
    Ok(())
}

fn weight_total(weights: &[u32], n: usize) -> Result<u128, MoneyError> {
    assert_eq!(
        weights.len(),
        n,
        "allocate output length must match weight slice length"
    );
    if weights.is_empty() {
        return Err(MoneyError::EmptyAllocation);
    }
    let mut total: u128 = 0;
    for w in weights {
        total = total
            .checked_add(u128::from(*w))
            .ok_or(MoneyError::Overflow)?;
    }
    if total == 0 {
        Err(MoneyError::ZeroWeightSum)
    } else {
        Ok(total)
    }
}

/// `(amount * weight) / total`. An `i64` magnitude times a `u32` fits in `u128`.
fn share_u64(amount: u64, weight: u32, total: u128) -> (u128, u128) {
    let prod = u128::from(amount) * u128::from(weight);
    (prod / total, prod % total)
}

/// `(amount * weight) / total` when `amount` is a full `u128`.
fn share_u128(amount: u128, weight: u32, total: u128) -> Result<(u128, u128), MoneyError> {
    let prod = U256::from_u128(amount).mul_u128(u128::from(weight))?;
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
