//! 256-bit helpers for multiply-then-divide. Not part of the public API.

use crate::error::MoneyError;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub(crate) struct U256 {
    hi: u128,
    lo: u128,
}

impl U256 {
    pub(crate) const ZERO: Self = Self { hi: 0, lo: 0 };

    pub(crate) const fn from_u128(lo: u128) -> Self {
        Self { hi: 0, lo }
    }

    pub(crate) const fn hi(self) -> u128 {
        self.hi
    }

    pub(crate) const fn lo(self) -> u128 {
        self.lo
    }

    pub(crate) const fn is_zero(self) -> bool {
        self.hi == 0 && self.lo == 0
    }

    #[cfg(feature = "decimal")]
    pub(crate) const fn is_odd(self) -> bool {
        self.lo & 1 == 1
    }

    const fn bit(self, i: u32) -> bool {
        if i < 128 {
            (self.lo >> i) & 1 == 1
        } else {
            (self.hi >> (i - 128)) & 1 == 1
        }
    }

    fn set_bit(&mut self, i: u32) {
        if i < 128 {
            self.lo |= 1 << i;
        } else {
            self.hi |= 1 << (i - 128);
        }
    }

    pub(crate) fn checked_add(self, rhs: Self) -> Result<Self, MoneyError> {
        let (lo, carry) = self.lo.overflowing_add(rhs.lo);
        let (hi, ov1) = self.hi.overflowing_add(rhs.hi);
        let (hi, ov2) = hi.overflowing_add(u128::from(carry));
        if ov1 || ov2 {
            Err(MoneyError::Overflow)
        } else {
            Ok(Self { hi, lo })
        }
    }

    /// `self - rhs`. `self` must be at least `rhs`.
    pub(crate) fn sub(self, rhs: Self) -> Self {
        let (lo, borrow) = self.lo.overflowing_sub(rhs.lo);
        let (hi, b2) = self.hi.overflowing_sub(rhs.hi);
        let (hi, b3) = hi.overflowing_sub(u128::from(borrow));
        debug_assert!(!b2 && !b3, "U256 subtraction underflow");
        Self { hi, lo }
    }

    pub(crate) fn checked_add_u128(self, x: u128) -> Result<Self, MoneyError> {
        self.checked_add(Self::from_u128(x))
    }

    /// `self * rhs` with `rhs` fitting in `u128`.
    ///
    /// `hi * rhs` occupies bits `[128, 384)`. The product fits in 256 bits
    /// only when that product's top 128 bits are zero and adding `lo * rhs`
    /// stays within 256 bits.
    pub(crate) fn mul_u128(self, rhs: u128) -> Result<Self, MoneyError> {
        if rhs == 0 || (self.hi == 0 && self.lo == 0) {
            return Ok(Self::ZERO);
        }
        let lo_prod = mul_u128(self.lo, rhs);
        if self.hi == 0 {
            return Ok(lo_prod);
        }
        let hi_prod = mul_u128(self.hi, rhs);
        if hi_prod.hi() != 0 {
            return Err(MoneyError::Overflow);
        }
        let hi = hi_prod
            .lo()
            .checked_add(lo_prod.hi())
            .ok_or(MoneyError::Overflow)?;
        Ok(Self {
            hi,
            lo: lo_prod.lo(),
        })
    }

    /// Left shift. Returns [`MoneyError::Overflow`] when bits fall out.
    pub(crate) fn checked_shl(self, bits: u32) -> Result<Self, MoneyError> {
        if self.is_zero() {
            return Ok(Self::ZERO);
        }
        if bits == 0 {
            return Ok(self);
        }
        if bits >= 256 {
            return Err(MoneyError::Overflow);
        }
        if bits < 128 {
            let lost = self.hi >> (128 - bits);
            if lost != 0 {
                return Err(MoneyError::Overflow);
            }
            return Ok(Self {
                hi: (self.hi << bits) | (self.lo >> (128 - bits)),
                lo: self.lo << bits,
            });
        }
        if bits == 128 {
            if self.hi != 0 {
                return Err(MoneyError::Overflow);
            }
            return Ok(Self { hi: self.lo, lo: 0 });
        }
        let extra = bits - 128;
        if self.hi != 0 {
            return Err(MoneyError::Overflow);
        }
        let lost = self.lo >> (128 - extra);
        if lost != 0 {
            return Err(MoneyError::Overflow);
        }
        Ok(Self {
            hi: self.lo << extra,
            lo: 0,
        })
    }

    pub(crate) fn div_rem_u128(self, d: u128) -> Result<(Self, u128), MoneyError> {
        if d == 0 {
            return Err(MoneyError::DivisionByZero);
        }
        if self.hi == 0 {
            return Ok((Self::from_u128(self.lo / d), self.lo % d));
        }
        // Only walk bits that can be set. Remainder stays `< d`; the candidate
        // `2*r + bit` is at most `2d - 1`.
        let msb = 255u32.saturating_sub(self.hi.leading_zeros());
        let mut q = Self::ZERO;
        let mut r: u128 = 0;
        for i in (0..=msb).rev() {
            let bit = u128::from(self.bit(i));
            let (shifted, ov1) = r.overflowing_mul(2);
            let (shifted, ov2) = shifted.overflowing_add(bit);
            let overflow = ov1 || ov2;
            if overflow || shifted >= d {
                r = shifted.wrapping_sub(d);
                q.set_bit(i);
            } else {
                r = shifted;
            }
        }
        Ok((q, r))
    }

    #[cfg(feature = "decimal")]
    fn bit_len(self) -> u32 {
        if self.hi != 0 {
            256 - self.hi.leading_zeros()
        } else {
            128 - self.lo.leading_zeros()
        }
    }

    /// Shift left by one and set the low bit. `None` when the high bit was set.
    #[cfg(feature = "decimal")]
    pub(crate) fn shl1_add(self, bit: u128) -> Option<Self> {
        if self.hi >> 127 != 0 {
            return None;
        }
        Some(Self {
            hi: (self.hi << 1) | (self.lo >> 127),
            lo: (self.lo << 1) | bit,
        })
    }

    /// Truncating division. The remainder is always `< d`.
    #[cfg(feature = "decimal")]
    pub(crate) fn div_rem(self, d: Self) -> Result<(Self, Self), MoneyError> {
        if d.is_zero() {
            return Err(MoneyError::DivisionByZero);
        }
        if self < d {
            return Ok((Self::ZERO, self));
        }
        if d.hi == 0 {
            let (quot, rem) = self.div_rem_u128(d.lo)?;
            return Ok((quot, Self::from_u128(rem)));
        }
        let mut q = Self::ZERO;
        let mut r = Self::ZERO;
        for i in (0..self.bit_len()).rev() {
            // Remainder stays `< d`. Decimal scaling keeps `d` under about
            // `2^222`, so the shifted remainder still fits in 256 bits.
            r = r
                .shl1_add(u128::from(self.bit(i)))
                .ok_or(MoneyError::Overflow)?;
            if r >= d {
                r = r.sub(d);
                q.set_bit(i);
            }
        }
        Ok((q, r))
    }
}

/// Signed 256-bit integer for exact rational addition (`numer * denom` terms).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct I256 {
    neg: bool,
    mag: U256,
}

impl I256 {
    pub(crate) const ZERO: Self = Self {
        neg: false,
        mag: U256::ZERO,
    };

    pub(crate) fn from_i128_mul_u128(n: i128, d: u128) -> Self {
        if n == 0 {
            return Self::ZERO;
        }
        Self {
            neg: n < 0,
            mag: mul_u128(n.unsigned_abs(), d),
        }
    }

    pub(crate) const fn is_zero(self) -> bool {
        self.mag.is_zero()
    }

    pub(crate) fn checked_neg(self) -> Result<Self, MoneyError> {
        if self.is_zero() {
            Ok(Self::ZERO)
        } else {
            Ok(Self {
                neg: !self.neg,
                mag: self.mag,
            })
        }
    }

    pub(crate) fn checked_add(self, rhs: Self) -> Result<Self, MoneyError> {
        if self.is_zero() {
            return Ok(rhs);
        }
        if rhs.is_zero() {
            return Ok(self);
        }
        if self.neg == rhs.neg {
            Ok(Self {
                neg: self.neg,
                mag: self.mag.checked_add(rhs.mag)?,
            })
        } else {
            use core::cmp::Ordering;
            Ok(match self.mag.cmp(&rhs.mag) {
                Ordering::Less => Self {
                    neg: rhs.neg,
                    mag: rhs.mag.sub(self.mag),
                },
                Ordering::Greater => Self {
                    neg: self.neg,
                    mag: self.mag.sub(rhs.mag),
                },
                Ordering::Equal => Self::ZERO,
            })
        }
    }

    pub(crate) fn checked_sub(self, rhs: Self) -> Result<Self, MoneyError> {
        self.checked_add(rhs.checked_neg()?)
    }

    pub(crate) fn rem_u128(self, d: u128) -> Result<u128, MoneyError> {
        Ok(self.mag.div_rem_u128(d)?.1)
    }

    pub(crate) fn div_exact_u128(self, d: u128) -> Result<i128, MoneyError> {
        let (quot, rem) = self.mag.div_rem_u128(d)?;
        if rem != 0 {
            return Err(MoneyError::Overflow);
        }
        u256_mag_fit_i128(self.neg, quot)
    }
}

#[inline]
pub(crate) fn u256_mag_fit_i128(neg: bool, mag: U256) -> Result<i128, MoneyError> {
    if mag.hi != 0 {
        return Err(MoneyError::Overflow);
    }
    fit_i128_u128(neg, mag.lo)
}

pub(crate) fn mul_u128(a: u128, b: u128) -> U256 {
    const MASK: u128 = u64::MAX as u128;
    let a0 = a & MASK;
    let a1 = a >> 64;
    let b0 = b & MASK;
    let b1 = b >> 64;
    let p00 = a0 * b0;
    let p01 = a0 * b1;
    let p10 = a1 * b0;
    let p11 = a1 * b1;
    let col1 = (p00 >> 64) + (p01 & MASK) + (p10 & MASK);
    let lo = (p00 & MASK) | ((col1 & MASK) << 64);
    let col2 = (col1 >> 64) + (p01 >> 64) + (p10 >> 64) + (p11 & MASK);
    let hi = (((col2 >> 64) + (p11 >> 64)) << 64) | (col2 & MASK);
    U256 { hi, lo }
}

#[inline]
pub(crate) fn fit_i64_u64(neg: bool, mag: u64) -> Result<i64, MoneyError> {
    if mag == 0 {
        return Ok(0);
    }
    if neg {
        if mag == 1u64 << 63 {
            Ok(i64::MIN)
        } else if mag > i64::MAX as u64 {
            Err(MoneyError::Overflow)
        } else {
            Ok(-(mag as i64))
        }
    } else if mag > i64::MAX as u64 {
        Err(MoneyError::Overflow)
    } else {
        Ok(mag as i64)
    }
}

#[inline]
pub(crate) const fn fit_i128_u128(neg: bool, mag: u128) -> Result<i128, MoneyError> {
    if mag == 0 {
        return Ok(0);
    }
    if neg {
        if mag == 1u128 << 127 {
            Ok(i128::MIN)
        } else if mag > i128::MAX as u128 {
            Err(MoneyError::Overflow)
        } else {
            Ok(-(mag as i128))
        }
    } else if mag > i128::MAX as u128 {
        Err(MoneyError::Overflow)
    } else {
        Ok(mag as i128)
    }
}

/// `a * b` as `hi * 2^64 + lo` with `lo < 2^64`. Used when an `i64` magnitude
/// times a `u128` factor may exceed 128 bits but not 192.
pub(crate) fn mul_u64_u128(a: u64, b: u128) -> (u128, u64) {
    let b_lo = b as u64;
    let b_hi = (b >> 64) as u64;
    let a = u128::from(a);
    let p_lo = a * u128::from(b_lo);
    let p_hi = a * u128::from(b_hi);
    let lo = p_lo as u64;
    let hi = p_hi + (p_lo >> 64);
    (hi, lo)
}

/// Divide `hi * 2^64 + lo` by `den`. The dividend is at most 192 bits.
/// `None` means the quotient does not fit in `u128`.
pub(crate) fn div_mod_u192(hi: u128, lo: u64, den: u128) -> (Option<u128>, u128) {
    if hi == 0 {
        let n = u128::from(lo);
        return (Some(n / den), n % den);
    }
    if den <= u128::from(u64::MAX) {
        let q_hi = hi / den;
        let r_hi = hi % den;
        let low = (r_hi << 64) | u128::from(lo);
        let q_lo = low / den;
        let rem = low % den;
        if q_hi > u128::from(u64::MAX) {
            return (None, rem);
        }
        return (Some((q_hi << 64) + q_lo), rem);
    }
    let q_hi = hi / den;
    let r_hi = hi % den;
    let (q_lo, rem) = div_mod_u128_lt(r_hi, lo, den);
    (Some((q_hi << 64) | u128::from(q_lo)), rem)
}

/// `hi < den`, `den > u64::MAX`, so the quotient fits in `u64`.
fn div_mod_u128_lt(hi: u128, lo: u64, den: u128) -> (u64, u128) {
    let mut low = 0u64;
    let mut high = u64::MAX;
    while low < high {
        let mid = low + (u128::from(high) - u128::from(low)).div_ceil(2) as u64;
        let (ph, pl) = mul_u64_u128(mid, den);
        if ph < hi || (ph == hi && pl <= lo) {
            low = mid;
        } else {
            high = mid - 1;
        }
    }
    let (ph, pl) = mul_u64_u128(low, den);
    let (rh, rl) = if lo >= pl {
        (hi - ph, lo - pl)
    } else {
        (hi - ph - 1, lo.wrapping_sub(pl))
    };
    let rem = (rh << 64) | u128::from(rl);
    (low, rem)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mul_powers_of_two() {
        let p = mul_u128(1 << 64, 1 << 64);
        assert_eq!(p, U256 { hi: 1, lo: 0 });
        let p = mul_u128(1 << 127, 2);
        assert_eq!(p, U256 { hi: 1, lo: 0 });
    }

    #[test]
    fn mul_small() {
        assert_eq!(mul_u128(6, 7), U256::from_u128(42));
        assert_eq!(mul_u128(u128::MAX, 1), U256::from_u128(u128::MAX));
    }

    #[test]
    fn div_small() {
        let (q, r) = U256::from_u128(100).div_rem_u128(7).unwrap();
        assert_eq!(q, U256::from_u128(14));
        assert_eq!(r, 2);
    }

    #[test]
    fn add_sub_u256() {
        let a = U256 {
            hi: 1,
            lo: u128::MAX,
        };
        let b = U256::from_u128(1);
        assert_eq!(a.checked_add(b).unwrap(), U256 { hi: 2, lo: 0 });
        assert_eq!(
            a.sub(b),
            U256 {
                hi: 1,
                lo: u128::MAX - 1
            }
        );
    }

    #[test]
    fn i256_add_sub() {
        let a = I256::from_i128_mul_u128(i128::MAX, 3);
        let b = I256::from_i128_mul_u128(-i128::MAX, 3);
        assert!(a.checked_add(b).unwrap().is_zero());
        let t1 = I256::from_i128_mul_u128(1, 1u128 << 127);
        let t2 = I256::from_i128_mul_u128(1, 1);
        assert!(!t1.checked_add(t2).unwrap().is_zero());
    }

    fn dividend_u192(hi: u128, lo: u64) -> U256 {
        U256 {
            hi: hi >> 64,
            lo: (hi << 64) | u128::from(lo),
        }
    }

    fn assert_div_mod_u192(hi: u128, lo: u64, den: u128) {
        let (q, rem) = div_mod_u192(hi, lo, den);
        assert!(rem < den);
        let n = dividend_u192(hi, lo);
        let (q_full, rem_full) = n.div_rem_u128(den).unwrap();
        assert_eq!(rem_full, rem);
        match q {
            Some(quot) => {
                assert_eq!(q_full, U256::from_u128(quot));
            }
            None => assert_ne!(q_full.hi(), 0),
        }
    }

    #[test]
    fn div_mod_u192_wide_denominator() {
        assert_div_mod_u192(1u128 << 64, 0, (1u128 << 64) + 1);
        assert_div_mod_u192(u128::MAX, u64::MAX, 1u128 << 64);
        assert_div_mod_u192(u128::MAX, u64::MAX, u128::MAX);
    }

    #[test]
    fn div_mod_u192_narrow_denominator_boundary() {
        let hi_max = u64::MAX as u128;
        assert_div_mod_u192(hi_max, u64::MAX, 1);
        let (q, _) = div_mod_u192(hi_max, u64::MAX, 1);
        assert_eq!(q, Some(u128::MAX));

        let hi_overflow = (u64::MAX as u128) + 1;
        assert_div_mod_u192(hi_overflow, 0, 1);
        let (q, _) = div_mod_u192(hi_overflow, 0, 1);
        assert_eq!(q, None);
    }

    fn assert_div_rem_roundtrip(dividend: U256, divisor: u128) {
        let (quot, rem) = dividend.div_rem_u128(divisor).unwrap();
        assert!(rem < divisor);
        let reconstructed = quot
            .mul_u128(divisor)
            .unwrap()
            .checked_add(U256::from_u128(rem))
            .unwrap();
        assert_eq!(reconstructed, dividend);
    }

    #[test]
    fn div_roundtrip() {
        let a = mul_u128(u64::MAX as u128, u64::MAX as u128);
        let (q, r) = a.div_rem_u128(u64::MAX as u128).unwrap();
        assert_eq!(q, U256::from_u128(u64::MAX as u128));
        assert_eq!(r, 0);
        let (q, r) = U256 { hi: 1, lo: 0 }.div_rem_u128(2).unwrap();
        assert_eq!(q, U256::from_u128(1 << 127));
        assert_eq!(r, 0);
    }

    #[test]
    fn div_rem_u128_wide_divisor() {
        let wide = u128::MAX;
        let over_2_127 = (1u128 << 127) + 12_345;

        let full_bits = U256 {
            hi: u128::MAX,
            lo: u128::MAX,
        };
        assert_div_rem_roundtrip(full_bits, wide);
        assert_div_rem_roundtrip(full_bits, over_2_127);

        let almost_full = U256 {
            hi: u128::MAX - 1,
            lo: 0,
        };
        assert_div_rem_roundtrip(almost_full, wide);
        assert_div_rem_roundtrip(almost_full, over_2_127);

        let wide_product = mul_u128(u128::MAX, u128::MAX);
        assert_div_rem_roundtrip(wide_product, wide);

        let (q, r) = wide_product.div_rem_u128(over_2_127).unwrap();
        assert!(r < over_2_127);
        assert_eq!(
            q.mul_u128(over_2_127)
                .unwrap()
                .checked_add(U256::from_u128(r))
                .unwrap(),
            wide_product
        );
    }

    #[test]
    fn checked_shl_bits() {
        let one = U256::from_u128(1);
        assert_eq!(one.checked_shl(0).unwrap(), one);
        assert_eq!(one.checked_shl(1).unwrap(), U256::from_u128(2));

        let wide = U256 { hi: 1, lo: 0 };
        assert_eq!(
            wide.checked_shl(64).unwrap(),
            U256 {
                hi: 1u128 << 64,
                lo: 0,
            }
        );
        assert_eq!(
            U256::from_u128(1u128 << 127).checked_shl(127).unwrap(),
            U256 {
                hi: 1u128 << 126,
                lo: 0,
            }
        );

        let lo_only = U256::from_u128(0xdead_beef_u128);
        assert_eq!(
            lo_only.checked_shl(128).unwrap(),
            U256 {
                hi: 0xdead_beef,
                lo: 0,
            }
        );
        assert_eq!(
            lo_only.checked_shl(129).unwrap(),
            U256 {
                hi: 0xdead_beef_u128 << 1,
                lo: 0,
            }
        );
        assert_eq!(
            U256::from_u128(1).checked_shl(180).unwrap(),
            U256 {
                hi: 1u128 << 52,
                lo: 0,
            }
        );
        assert_eq!(
            U256::from_u128(1).checked_shl(255).unwrap(),
            U256 {
                hi: 1u128 << 127,
                lo: 0,
            }
        );

        assert!(wide.checked_shl(128).is_err());
        assert!(lo_only.checked_shl(0xdead).is_err());
        assert!(one.checked_shl(256).is_err());
        assert!(U256::from_u128(3).checked_shl(255).is_err());
        assert_eq!(U256::ZERO.checked_shl(256).unwrap(), U256::ZERO);
    }

    #[cfg(feature = "decimal")]
    #[test]
    fn div_rem_wide_divisor() {
        let n = mul_u128(10u128.pow(30), 10u128.pow(20));
        let d = mul_u128(10u128.pow(30), 10u128.pow(10));
        let (q, r) = n.div_rem(d).unwrap();
        assert_eq!(q, U256::from_u128(10u128.pow(10)));
        assert!(r.is_zero());

        let n7 = n.checked_add_u128(7).unwrap();
        let (q, r) = n7.div_rem(d).unwrap();
        assert_eq!(q, U256::from_u128(10u128.pow(10)));
        assert_eq!(r, U256::from_u128(7));

        let (q, r) = n.div_rem(U256::from_u128(3)).unwrap();
        assert!(r.hi() == 0 && r.lo() < 3);
        assert_eq!(q.mul_u128(3).unwrap().checked_add_u128(r.lo()).unwrap(), n);
    }
}
