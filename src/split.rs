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

pub(crate) struct SplitParts64 {
    neg: bool,
    base: u64,
    extra: usize,
    n: usize,
    index: usize,
}

impl SplitParts64 {
    pub(crate) fn new(amount: i64, n: usize) -> Result<Self, MoneyError> {
        if n == 0 {
            return Err(MoneyError::SplitByZero);
        }
        let neg = amount < 0;
        let abs = amount.unsigned_abs();
        let n_u = u64::try_from(n).map_err(|_| MoneyError::Overflow)?;
        let base = abs / n_u;
        let rem = abs % n_u;
        let extra = usize::try_from(rem).map_err(|_| MoneyError::Overflow)?;
        for i in 0..n {
            let mag = if i < extra {
                base.checked_add(1).ok_or(MoneyError::Overflow)?
            } else {
                base
            };
            fit_i64_u64(neg, mag)?;
        }
        Ok(Self {
            neg,
            base,
            extra,
            n,
            index: 0,
        })
    }

    // `next` relies on the magnitude-fit invariant established in `new` (`fit_i64_u64`).
    fn part_i64(neg: bool, mag: u64) -> i64 {
        if mag == 0 {
            0
        } else if neg {
            if mag == 1u64 << 63 {
                i64::MIN
            } else {
                -(mag as i64)
            }
        } else {
            mag as i64
        }
    }
}

impl Iterator for SplitParts64 {
    type Item = i64;

    fn next(&mut self) -> Option<i64> {
        if self.index >= self.n {
            return None;
        }
        let i = self.index;
        self.index += 1;
        let mag = if i < self.extra {
            self.base + 1
        } else {
            self.base
        };
        Some(Self::part_i64(self.neg, mag))
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        let rem = self.n - self.index;
        (rem, Some(rem))
    }
}

impl ExactSizeIterator for SplitParts64 {}

pub(crate) struct SplitParts128 {
    neg: bool,
    base: u128,
    extra: usize,
    n: usize,
    index: usize,
}

impl SplitParts128 {
    pub(crate) fn new(amount: i128, n: usize) -> Result<Self, MoneyError> {
        if n == 0 {
            return Err(MoneyError::SplitByZero);
        }
        let neg = amount < 0;
        let abs = amount.unsigned_abs();
        let n_u = u128::try_from(n).map_err(|_| MoneyError::Overflow)?;
        let base = abs / n_u;
        let rem = abs % n_u;
        let extra = usize::try_from(rem).map_err(|_| MoneyError::Overflow)?;
        for i in 0..n {
            let mag = if i < extra {
                base.checked_add(1).ok_or(MoneyError::Overflow)?
            } else {
                base
            };
            fit_i128_u128(neg, mag)?;
        }
        Ok(Self {
            neg,
            base,
            extra,
            n,
            index: 0,
        })
    }

    // `next` relies on the magnitude-fit invariant established in `new` (`fit_i128_u128`).
    fn part_i128(neg: bool, mag: u128) -> i128 {
        if mag == 0 {
            0
        } else if neg {
            if mag == 1u128 << 127 {
                i128::MIN
            } else {
                -(mag as i128)
            }
        } else {
            mag as i128
        }
    }
}

impl Iterator for SplitParts128 {
    type Item = i128;

    fn next(&mut self) -> Option<i128> {
        if self.index >= self.n {
            return None;
        }
        let i = self.index;
        self.index += 1;
        let mag = if i < self.extra {
            self.base + 1
        } else {
            self.base
        };
        Some(Self::part_i128(self.neg, mag))
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        let rem = self.n - self.index;
        (rem, Some(rem))
    }
}

impl ExactSizeIterator for SplitParts128 {}

pub(crate) struct Allocation64<'a> {
    neg: bool,
    abs: u64,
    weights: &'a [u32],
    total: u128,
    leftover: u128,
    index: usize,
}

impl<'a> Allocation64<'a> {
    fn part_at_index(
        neg: bool,
        abs: u64,
        weights: &[u32],
        total: u128,
        leftover: u128,
        i: usize,
    ) -> i64 {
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
        let mag_u = if rem != 0 && better < leftover {
            base + 1
        } else {
            base
        };
        let mag = u64::try_from(mag_u).expect("magnitude-fit invariant");
        // magnitude-fit invariant: `fit_i64_u64` succeeded for this index in `new`.
        SplitParts64::part_i64(neg, mag)
    }

    pub(crate) fn new(amount: i64, weights: &'a [u32]) -> Result<Self, MoneyError> {
        let total = weight_total(weights)?;
        let neg = amount < 0;
        let abs = amount.unsigned_abs();
        let mut sum_base: u128 = 0;
        for w in weights {
            let (base, _) = share_u64(abs, *w, total);
            sum_base = sum_base.checked_add(base).ok_or(MoneyError::Overflow)?;
        }
        let leftover = u128::from(abs) - sum_base;
        let n = weights.len();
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
            let mag_u = if rem != 0 && better < leftover {
                base + 1
            } else {
                base
            };
            let mag = u64::try_from(mag_u).map_err(|_| MoneyError::Overflow)?;
            fit_i64_u64(neg, mag)?;
        }
        Ok(Self {
            neg,
            abs,
            weights,
            total,
            leftover,
            index: 0,
        })
    }
}

impl<'a> Iterator for Allocation64<'a> {
    type Item = i64;

    fn next(&mut self) -> Option<i64> {
        if self.index >= self.weights.len() {
            return None;
        }
        let i = self.index;
        self.index += 1;
        Some(Self::part_at_index(
            self.neg,
            self.abs,
            self.weights,
            self.total,
            self.leftover,
            i,
        ))
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        let rem = self.weights.len() - self.index;
        (rem, Some(rem))
    }
}

impl ExactSizeIterator for Allocation64<'_> {}

pub(crate) struct Allocation128<'a> {
    neg: bool,
    abs: u128,
    weights: &'a [u32],
    total: u128,
    leftover: u128,
    index: usize,
}

impl<'a> Allocation128<'a> {
    fn part_at_index(
        neg: bool,
        abs: u128,
        weights: &[u32],
        total: u128,
        leftover: u128,
        i: usize,
    ) -> i128 {
        let (base, rem) = share_u128(abs, weights[i], total)
            .unwrap_or_else(|_| unreachable!("magnitude-fit invariant"));
        let mut better = 0u128;
        if rem != 0 {
            for (j, w) in weights.iter().enumerate() {
                let (_, other) = share_u128(abs, *w, total)
                    .unwrap_or_else(|_| unreachable!("magnitude-fit invariant"));
                if other > rem || (other == rem && j < i) {
                    better += 1;
                }
            }
        }
        let mag = if rem != 0 && better < leftover {
            base.checked_add(1)
                .unwrap_or_else(|| unreachable!("magnitude-fit invariant"))
        } else {
            base
        };
        SplitParts128::part_i128(neg, mag)
    }

    pub(crate) fn new(amount: i128, weights: &'a [u32]) -> Result<Self, MoneyError> {
        let total = weight_total(weights)?;
        let neg = amount < 0;
        let abs = amount.unsigned_abs();
        let mut sum_base: u128 = 0;
        for w in weights {
            let (base, _) = share_u128(abs, *w, total)?;
            sum_base = sum_base.checked_add(base).ok_or(MoneyError::Overflow)?;
        }
        let leftover = abs - sum_base;
        for i in 0..weights.len() {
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
            fit_i128_u128(neg, mag)?;
        }
        Ok(Self {
            neg,
            abs,
            weights,
            total,
            leftover,
            index: 0,
        })
    }
}

impl<'a> Iterator for Allocation128<'a> {
    type Item = i128;

    fn next(&mut self) -> Option<i128> {
        if self.index >= self.weights.len() {
            return None;
        }
        let i = self.index;
        self.index += 1;
        Some(Self::part_at_index(
            self.neg,
            self.abs,
            self.weights,
            self.total,
            self.leftover,
            i,
        ))
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        let rem = self.weights.len() - self.index;
        (rem, Some(rem))
    }
}

impl ExactSizeIterator for Allocation128<'_> {}

fn weight_total(weights: &[u32]) -> Result<u128, MoneyError> {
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

    fn drain_i64(mut it: impl Iterator<Item = i64>, out: &mut [i64]) {
        for slot in out.iter_mut() {
            *slot = it.next().expect("exact size iterator");
        }
        assert!(it.next().is_none());
    }

    fn drain_i128(mut it: impl Iterator<Item = i128>, out: &mut [i128]) {
        for slot in out.iter_mut() {
            *slot = it.next().expect("exact size iterator");
        }
        assert!(it.next().is_none());
    }

    #[test]
    fn moneyphp_examples_and_signs() {
        let mut out = [0i64; 2];
        drain_i64(Allocation64::new(5, &[70, 30]).unwrap(), &mut out);
        assert_eq!(out, [4, 1]);
        drain_i64(Allocation64::new(5, &[30, 70]).unwrap(), &mut out);
        assert_eq!(out, [2, 3]);
        drain_i64(Allocation64::new(-5, &[1, 1]).unwrap(), &mut out);
        assert_eq!(out, [-3, -2]);

        let mut three = [0i64; 3];
        drain_i64(SplitParts64::new(800, 3).unwrap(), &mut three);
        assert_eq!(three, [267, 267, 266]);
        assert_eq!(three.iter().sum::<i64>(), 800);

        let mut zero_w = [0i64; 2];
        drain_i64(Allocation64::new(5, &[0, 1]).unwrap(), &mut zero_w);
        assert_eq!(zero_w, [0, 5]);
        assert!(matches!(
            SplitParts64::new(1, 0),
            Err(MoneyError::SplitByZero)
        ));
        assert!(matches!(
            Allocation64::new(1, &[0, 0]),
            Err(MoneyError::ZeroWeightSum)
        ));

        let mut min_parts = [0i64; 2];
        drain_i64(SplitParts64::new(i64::MIN, 2).unwrap(), &mut min_parts);
        assert_eq!(
            min_parts[0] as i128 + min_parts[1] as i128,
            i64::MIN as i128
        );
        let mut only = [0i128; 1];
        drain_i128(Allocation128::new(i128::MIN, &[1]).unwrap(), &mut only);
        assert_eq!(only[0], i128::MIN);
    }

    #[test]
    fn equal_split_matches_unit_weights() {
        for &(amount, n) in &[(800i64, 3), (5i64, 2), (-5i64, 2), (i64::MIN, 2)] {
            let mut split = [0i64; 3];
            let mut alloc = [0i64; 3];
            drain_i64(SplitParts64::new(amount, n).unwrap(), &mut split[..n]);
            drain_i64(
                Allocation64::new(amount, &[1; 3][..n]).unwrap(),
                &mut alloc[..n],
            );
            assert_eq!(&split[..n], &alloc[..n], "amount={amount} n={n}");
        }
        let mut split = [0i128; 2];
        let mut alloc = [0i128; 2];
        drain_i128(SplitParts128::new(i128::MIN, 2).unwrap(), &mut split);
        drain_i128(Allocation128::new(i128::MIN, &[1, 1]).unwrap(), &mut alloc);
        assert_eq!(split, alloc);
    }
}