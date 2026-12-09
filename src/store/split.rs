//! Largest-remainder split and allocate. Parts sum to the original amount.
//!
//! Equal split is allocate with equal weights. Every remainder ties, so the
//! lower index receives the leftover unit: 800 split in three is
//! `[267, 267, 266]`.
//!
//! An `i64` amount is split with `u64` division. Allocation multiplies that
//! magnitude by a `u32` weight; the product fits in `u128`. An `i128` amount
//! times a weight can exceed `u128`, so that product uses [`crate::math::u256::U256`].

use core::marker::PhantomData;

use crate::error::MoneyError;
use crate::math::u256::U256;
use crate::math::{fit_i64_u64, fit_i128_u128};
use crate::store::SplitAllocate;

/// One leftover minor unit toward the original amount's sign (not the truncated share's).
#[inline]
fn apply_leftover_unit<S: SplitAllocate>(
    amount: S::Raw,
    base: S::Raw,
) -> Result<S::Raw, MoneyError> {
    if S::is_negative_raw(amount) {
        S::checked_sub_raw(base, S::one_raw())
    } else {
        S::checked_add_raw(base, S::one_raw())
    }
}

/// Exact-size iterator of equal split parts.
pub(crate) struct SplitParts<S: SplitAllocate> {
    base: S::Raw,
    base_plus_one: S::Raw,
    extra: usize,
    n: usize,
    index: usize,
    _marker: PhantomData<S>,
}

impl<S: SplitAllocate> SplitParts<S> {
    pub(crate) fn new(raw: S::Raw, n: usize) -> Result<Self, MoneyError> {
        if n == 0 {
            return Err(MoneyError::SplitByZero);
        }
        let den = u128::try_from(n).map_err(|_| MoneyError::Overflow)?;
        let (base, rem) = S::mul_div_rem(raw, 1, den)?;
        let extra = usize::try_from(rem).map_err(|_| MoneyError::Overflow)?;
        let base_plus_one = if extra > 0 {
            apply_leftover_unit::<S>(raw, base)?
        } else {
            base
        };
        Ok(Self {
            base,
            base_plus_one,
            extra,
            n,
            index: 0,
            _marker: PhantomData,
        })
    }
}

impl<S: SplitAllocate> Iterator for SplitParts<S> {
    type Item = S::Raw;

    fn next(&mut self) -> Option<S::Raw> {
        if self.index >= self.n {
            return None;
        }
        let i = self.index;
        self.index += 1;
        Some(if i < self.extra {
            self.base_plus_one
        } else {
            self.base
        })
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        let rem = self.n - self.index;
        (rem, Some(rem))
    }
}

impl<S: SplitAllocate> ExactSizeIterator for SplitParts<S> {}

/// Exact-size iterator of weighted allocation parts (largest remainder).
pub(crate) struct Allocation<'a, S: SplitAllocate> {
    raw: S::Raw,
    weights: &'a [u32],
    total: u128,
    leftover: usize,
    index: usize,
    _marker: PhantomData<S>,
}

impl<'a, S: SplitAllocate> Allocation<'a, S> {
    pub(crate) fn new(raw: S::Raw, weights: &'a [u32]) -> Result<Self, MoneyError> {
        let total = weight_total(weights)?;
        let mut leftover: usize = 0;
        let mut rem_acc: u128 = 0;
        for &w in weights {
            let (_, rem) = S::mul_div_rem(raw, w, total)?;
            let space = total - rem_acc;
            if rem >= space {
                leftover = leftover.checked_add(1).ok_or(MoneyError::Overflow)?;
                rem_acc = rem - space;
            } else {
                rem_acc += rem;
            }
        }
        debug_assert_eq!(rem_acc, 0);

        for i in 0..weights.len() {
            let (base, rem) = S::mul_div_rem(raw, weights[i], total)?;
            let rank = Self::rank(raw, weights, total, i, rem);
            if rem != 0 && rank < leftover {
                apply_leftover_unit::<S>(raw, base)?;
            }
        }

        Ok(Self {
            raw,
            weights,
            total,
            leftover,
            index: 0,
            _marker: PhantomData,
        })
    }

    fn rank(raw: S::Raw, weights: &[u32], total: u128, i: usize, rem: u128) -> usize {
        let mut count = 0usize;
        for (j, &w) in weights.iter().enumerate() {
            let (_, other) = S::mul_div_rem(raw, w, total).expect("weight validated");
            if other > rem || (other == rem && j < i) {
                count += 1;
            }
        }
        count
    }
}

impl<S: SplitAllocate> Allocation<'_, S> {
    fn rank_at(&self, i: usize, rem: u128) -> usize {
        Self::rank(self.raw, self.weights, self.total, i, rem)
    }
}

impl<S: SplitAllocate> Iterator for Allocation<'_, S> {
    type Item = S::Raw;

    fn next(&mut self) -> Option<S::Raw> {
        if self.index >= self.weights.len() {
            return None;
        }
        let i = self.index;
        self.index += 1;
        let (base, rem) =
            S::mul_div_rem(self.raw, self.weights[i], self.total).expect("validated in new");
        Some(if rem != 0 && self.rank_at(i, rem) < self.leftover {
            apply_leftover_unit::<S>(self.raw, base).expect("validated in new")
        } else {
            base
        })
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        let rem = self.weights.len() - self.index;
        (rem, Some(rem))
    }
}

impl<S: SplitAllocate> ExactSizeIterator for Allocation<'_, S> {}

#[inline]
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

/// `(raw * num) / den` truncated toward zero; remainder `(|raw| * num) % den`.
#[inline]
pub(super) fn mul_div_rem_i64(raw: i64, num: u32, den: u128) -> Result<(i64, u128), MoneyError> {
    let neg = raw < 0;
    let abs = raw.unsigned_abs();
    let prod = u128::from(abs) * u128::from(num);
    let base_mag = prod / den;
    let rem = prod % den;
    let base_mag_u64 = u64::try_from(base_mag).map_err(|_| MoneyError::Overflow)?;
    let base = fit_i64_u64(neg, base_mag_u64)?;
    Ok((base, rem))
}

/// `(raw * num) / den` truncated toward zero; remainder `(|raw| * num) % den`.
#[inline]
pub(super) fn mul_div_rem_i128(raw: i128, num: u32, den: u128) -> Result<(i128, u128), MoneyError> {
    let neg = raw < 0;
    let abs = raw.unsigned_abs();
    if num == 1 {
        let base_mag = abs / den;
        let rem = abs % den;
        let base = fit_i128_u128(neg, base_mag)?;
        return Ok((base, rem));
    }
    mul_div_rem_i128_weighted(neg, abs, num, den)
}

fn mul_div_rem_i128_weighted(
    neg: bool,
    abs: u128,
    num: u32,
    den: u128,
) -> Result<(i128, u128), MoneyError> {
    let prod = U256::from_u128(abs).mul_u128(u128::from(num))?;
    let (quot, rem) = prod.div_rem_u128(den)?;
    if quot.hi() != 0 {
        return Err(MoneyError::Overflow);
    }
    let base = fit_i128_u128(neg, quot.lo())?;
    Ok((base, rem))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::Minor;

    type SplitParts64 = SplitParts<Minor<i64>>;
    type SplitParts128 = SplitParts<Minor<i128>>;
    type Allocation64<'a> = Allocation<'a, Minor<i64>>;
    type Allocation128<'a> = Allocation<'a, Minor<i128>>;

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
    fn negative_split_and_allocate_use_amount_sign() {
        let mut two = [0i64; 2];
        drain_i64(SplitParts64::new(-1, 2).unwrap(), &mut two);
        assert_eq!(two, [-1, 0]);
        assert_eq!(two.iter().sum::<i64>(), -1);

        let mut three = [0i64; 3];
        drain_i64(SplitParts64::new(-2, 3).unwrap(), &mut three);
        assert_eq!(three, [-1, -1, 0]);
        assert_eq!(three.iter().sum::<i64>(), -2);

        let mut alloc = [0i64; 2];
        drain_i64(Allocation64::new(-1, &[1, 1]).unwrap(), &mut alloc);
        assert_eq!(alloc, [-1, 0]);
        assert_eq!(alloc.iter().sum::<i64>(), -1);
    }

    #[test]
    fn split_parts_sum_and_sign_small_amounts() {
        for amount in -5i64..=5 {
            for n in 1usize..=5 {
                let mut parts = [0i64; 5];
                drain_i64(SplitParts64::new(amount, n).unwrap(), &mut parts[..n]);
                assert_eq!(parts[..n].iter().sum::<i64>(), amount);
                match amount.cmp(&0) {
                    core::cmp::Ordering::Less => {
                        assert!(parts[..n].iter().all(|p| *p <= 0));
                    }
                    core::cmp::Ordering::Greater => {
                        assert!(parts[..n].iter().all(|p| *p >= 0));
                    }
                    core::cmp::Ordering::Equal => {
                        assert!(parts[..n].iter().all(|p| *p == 0));
                    }
                }
            }
        }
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
