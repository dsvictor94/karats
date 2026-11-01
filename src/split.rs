//! Largest-remainder split and allocate. Parts sum to the original amount.
//!
//! Equal split is allocate with equal weights. Every remainder ties, so the
//! lower index receives the leftover unit: 800 split in three is
//! `[267, 267, 266]`.

use crate::error::MoneyError;
use crate::wide::U256;

pub(crate) fn split_i64(amount: i64, out: &mut [i64]) -> Result<(), MoneyError> {
    if amount == i64::MIN {
        return Err(MoneyError::Overflow);
    }
    split_equal(i128::from(amount), out.len(), |index, part| {
        out[index] = i64::try_from(part).map_err(|_| MoneyError::Overflow)?;
        Ok(())
    })
}

pub(crate) fn split_i128(amount: i128, out: &mut [i128]) -> Result<(), MoneyError> {
    if amount == i128::MIN {
        return Err(MoneyError::Overflow);
    }
    split_equal(amount, out.len(), |index, part| {
        out[index] = part;
        Ok(())
    })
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
        let part = i128::try_from(part_abs).map_err(|_| MoneyError::Overflow)?;
        write(i, if neg { -part } else { part })?;
    }
    Ok(())
}

pub(crate) fn allocate_i64(
    amount: i64,
    weights: &[u32],
    out: &mut [i64],
) -> Result<(), MoneyError> {
    if amount == i64::MIN {
        return Err(MoneyError::Overflow);
    }
    let ptr = out.as_mut_ptr();
    allocate_abs(
        i128::from(amount),
        weights,
        out.len(),
        |index, part| {
            let part = i64::try_from(part).map_err(|_| MoneyError::Overflow)?;
            // SAFETY: `index < out.len()`, and callbacks do not overlap.
            unsafe { ptr.add(index).write(part) };
            Ok(())
        },
        |index| unsafe { i128::from(ptr.add(index).read()) },
    )
}

pub(crate) fn split_i64_each(
    amount: i64,
    n: usize,
    mut write: impl FnMut(usize, i64) -> Result<(), MoneyError>,
) -> Result<(), MoneyError> {
    if amount == i64::MIN {
        return Err(MoneyError::Overflow);
    }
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
    if amount == i128::MIN {
        return Err(MoneyError::Overflow);
    }
    split_equal(amount, n, write)
}

pub(crate) fn allocate_i64_each(
    amount: i64,
    weights: &[u32],
    n: usize,
    mut write: impl FnMut(usize, i64) -> Result<(), MoneyError>,
    mut read: impl FnMut(usize) -> i64,
) -> Result<(), MoneyError> {
    if amount == i64::MIN {
        return Err(MoneyError::Overflow);
    }
    allocate_abs(
        i128::from(amount),
        weights,
        n,
        |index, part| {
            write(
                index,
                i64::try_from(part).map_err(|_| MoneyError::Overflow)?,
            )
        },
        |index| i128::from(read(index)),
    )
}

pub(crate) fn allocate_i128_each(
    amount: i128,
    weights: &[u32],
    n: usize,
    write: impl FnMut(usize, i128) -> Result<(), MoneyError>,
    read: impl FnMut(usize) -> i128,
) -> Result<(), MoneyError> {
    if amount == i128::MIN {
        return Err(MoneyError::Overflow);
    }
    allocate_abs(amount, weights, n, write, read)
}

pub(crate) fn allocate_i128(
    amount: i128,
    weights: &[u32],
    out: &mut [i128],
) -> Result<(), MoneyError> {
    if amount == i128::MIN {
        return Err(MoneyError::Overflow);
    }
    let ptr = out.as_mut_ptr();
    allocate_abs(
        amount,
        weights,
        out.len(),
        |index, part| {
            unsafe { ptr.add(index).write(part) };
            Ok(())
        },
        |index| unsafe { ptr.add(index).read() },
    )
}

fn allocate_abs(
    amount: i128,
    weights: &[u32],
    n: usize,
    mut write: impl FnMut(usize, i128) -> Result<(), MoneyError>,
    mut read: impl FnMut(usize) -> i128,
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
    for (i, w) in weights.iter().enumerate() {
        let (base, _) = share(abs, u128::from(*w), total)?;
        sum_base = sum_base.checked_add(base).ok_or(MoneyError::Overflow)?;
        let base_i = i128::try_from(base).map_err(|_| MoneyError::Overflow)?;
        write(i, base_i)?;
    }
    let mut leftover = abs - sum_base;
    while leftover > 0 {
        let mut best: Option<usize> = None;
        for (i, w) in weights.iter().enumerate() {
            let (base, rem) = share(abs, u128::from(*w), total)?;
            if rem == 0 {
                continue;
            }
            let current = u128::try_from(read(i)).map_err(|_| MoneyError::Overflow)?;
            if current > base {
                continue;
            }
            match best {
                None => best = Some(i),
                Some(b) => {
                    let (_, best_rem) = share(abs, u128::from(weights[b]), total)?;
                    if rem > best_rem {
                        best = Some(i);
                    }
                }
            }
        }
        let Some(i) = best else {
            return Err(MoneyError::Overflow);
        };
        let updated = read(i).checked_add(1).ok_or(MoneyError::Overflow)?;
        write(i, updated)?;
        leftover -= 1;
    }
    if neg {
        for i in 0..n {
            let signed = read(i).checked_neg().ok_or(MoneyError::Overflow)?;
            write(i, signed)?;
        }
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
    }
}
