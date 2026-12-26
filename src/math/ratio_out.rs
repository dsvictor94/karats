//! Convert a reduced [`Ratio`] onto native scalars with one rounding pass.

use core::cmp::Ordering;

use crate::error::MoneyError;
use crate::math::div::{div_i128_by_u128, finish_i64};
use crate::math::u256::{U256, mul_u128};
use crate::round::{self, Half, Round};

const F64_SIG_BITS: u32 = 53;
const F64_EXP_BIAS: i32 = 1023;

fn bitlen_u128(x: u128) -> u32 {
    if x == 0 { 0 } else { 128 - x.leading_zeros() }
}

fn ratio_cmp_i128(numer: i128, denom: u128, rhs: i128) -> Ordering {
    if rhs == 0 {
        return numer.cmp(&0);
    }
    if let Ok(d) = i128::try_from(denom) {
        if let Some(prod) = rhs.checked_mul(d) {
            return numer.cmp(&prod);
        }
    }
    let rhs_neg = rhs < 0;
    let prod = mul_u128(rhs.unsigned_abs(), denom);
    if prod.hi() != 0 {
        return if rhs_neg {
            Ordering::Greater
        } else {
            Ordering::Less
        };
    }
    let bound = prod.lo();
    if (numer < 0) != rhs_neg {
        return if numer < 0 {
            Ordering::Less
        } else {
            Ordering::Greater
        };
    }
    let n_mag = numer.unsigned_abs();
    let ord = n_mag.cmp(&bound);
    if numer < 0 { ord.reverse() } else { ord }
}

fn ratio_outside_i64_range(numer: i128, denom: u128) -> bool {
    ratio_cmp_i128(numer, denom, i128::from(i64::MAX)) == Ordering::Greater
        || ratio_cmp_i128(numer, denom, i128::from(i64::MIN)) == Ordering::Less
}

fn cmp_ratio_pow2(num: u128, den: u128, exp: i32) -> Ordering {
    if exp >= 0 {
        let e = exp as u32;
        if e >= 128 {
            return Ordering::Less;
        }
        match den.checked_shl(e) {
            Some(scaled) => num.cmp(&scaled),
            None => {
                let scaled = U256::from_u128(den).checked_shl(e).expect("shift");
                U256::from_u128(num).cmp(&scaled)
            }
        }
    } else {
        let e = (-exp) as u32;
        if e >= 128 {
            return Ordering::Greater;
        }
        match num.checked_shl(e) {
            Some(scaled) => scaled.cmp(&den),
            None => {
                let scaled = U256::from_u128(num).checked_shl(e).expect("shift");
                scaled.cmp(&U256::from_u128(den))
            }
        }
    }
}

fn ratio_log2_floor(num: u128, den: u128) -> i32 {
    let mut exp = i32::try_from(bitlen_u128(num)).expect("bitlen")
        - i32::try_from(bitlen_u128(den)).expect("bitlen");
    while cmp_ratio_pow2(num, den, exp) == Ordering::Less {
        exp -= 1;
    }
    exp
}

fn half_u256_rem(rem: u128, den: U256) -> Half {
    if den.hi() == 0 {
        return round::half_u128(rem, den.lo());
    }
    let two = U256::from_u128(rem).checked_shl(1).expect("rem shift");
    match two.cmp(&den) {
        Ordering::Less => Half::Less,
        Ordering::Greater => Half::Greater,
        Ordering::Equal => Half::Equal,
    }
}

fn scale_ratio_u128(num: u128, den: u128, shift: i32) -> Result<(u128, u128), MoneyError> {
    if shift >= 0 {
        let s = u32::try_from(shift).map_err(|_| MoneyError::Overflow)?;
        let scaled = U256::from_u128(num).checked_shl(s)?;
        let (q, r) = scaled.div_rem_u128(den)?;
        if q.hi() != 0 {
            return Err(MoneyError::Overflow);
        }
        return Ok((q.lo(), r));
    }
    let s = u32::try_from(-shift).map_err(|_| MoneyError::Overflow)?;
    let divisor = U256::from_u128(den).checked_shl(s)?;
    if divisor.hi() == 0 {
        let d = divisor.lo();
        return Ok((num / d, num % d));
    }
    if U256::from_u128(num) < divisor {
        return Ok((0, num));
    }
    let (q, r) = div_u128_by_u256(num, divisor)?;
    Ok((q, r))
}

fn div_u128_by_u256(num: u128, den: U256) -> Result<(u128, u128), MoneyError> {
    if den.is_zero() {
        return Err(MoneyError::DivisionByZero);
    }
    let mut quot = 0u128;
    let mut rem = U256::from_u128(num);
    let msb = if den.hi() != 0 {
        255 - den.hi().leading_zeros()
    } else {
        127 - den.lo().leading_zeros()
    };
    let mut bit = msb;
    loop {
        let try_rem = rem.checked_shl(1)?;
        if try_rem >= den {
            rem = try_rem.sub(den);
            quot = quot.checked_add(1u128 << bit).ok_or(MoneyError::Overflow)?;
        } else {
            rem = try_rem;
        }
        if bit == 0 {
            break;
        }
        bit -= 1;
    }
    let r = if rem.hi() == 0 {
        rem.lo()
    } else {
        return Err(MoneyError::Overflow);
    };
    Ok((quot, r))
}

fn assemble_f64(neg: bool, mut exp: i32, mut sig: u128) -> f64 {
    const TWO_53: u128 = 1u128 << F64_SIG_BITS;
    if sig >= TWO_53 {
        sig >>= 1;
        exp += 1;
    }
    let frac = sig & ((1u128 << (F64_SIG_BITS - 1)) - 1);
    let biased = (exp + F64_EXP_BIAS) as u64;
    let bits = (u64::from(neg) << 63) | (biased << 52) | frac as u64;
    f64::from_bits(bits)
}

/// One rounding of `numer / denom` onto `i128`.
pub(crate) fn i128_from_ratio(numer: i128, denom: u128, round: Round) -> Result<i128, MoneyError> {
    div_i128_by_u128(numer, denom, round)
}

/// One rounding of `numer / denom` onto `i64`.
pub(crate) fn i64_from_ratio(numer: i128, denom: u128, round: Round) -> Result<i64, MoneyError> {
    if round == Round::Unnecessary && ratio_outside_i64_range(numer, denom) {
        return Err(MoneyError::Overflow);
    }
    let neg = numer < 0;
    let mag = numer.unsigned_abs();
    finish_i64(neg, mag / denom, mag % denom, denom, round)
}

/// One rounding of `numer / denom` onto IEEE-754 `f64` with integer arithmetic.
pub(crate) fn f64_from_ratio(numer: i128, denom: u128, round: Round) -> Result<f64, MoneyError> {
    if numer == 0 {
        return Ok(0.0);
    }
    let neg = numer < 0;
    let num = numer.unsigned_abs();
    let exp = ratio_log2_floor(num, denom);
    let shift = i32::try_from(F64_SIG_BITS - 1).expect("const") - exp;
    let (mut sig, rem) = scale_ratio_u128(num, denom, shift)?;
    if rem != 0 {
        let bump = round::should_bump(
            sig & 1 == 1,
            neg,
            round,
            if shift >= 0 {
                round::half_u128(rem, denom)
            } else {
                let s = u32::try_from(-shift).expect("shift");
                let divisor = U256::from_u128(denom).checked_shl(s)?;
                half_u256_rem(rem, divisor)
            },
        )?;
        if bump {
            sig = sig.checked_add(1).ok_or(MoneyError::Overflow)?;
        }
    }
    Ok(assemble_f64(neg, exp, sig))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ratio::Ratio;
    use crate::round::Round;

    const ALL_ROUNDS: [Round; 10] = [
        Round::HalfEven,
        Round::HalfUp,
        Round::HalfDown,
        Round::HalfCeiling,
        Round::HalfFloor,
        Round::Up,
        Round::Down,
        Round::Ceiling,
        Round::Floor,
        Round::Unnecessary,
    ];

    fn i128_expect(numer: i128, denom: u128, round: Round) -> Result<i128, MoneyError> {
        Ratio::try_from_parts(numer, denom).unwrap().to_i128(round)
    }

    fn i64_expect(numer: i128, denom: u128, round: Round) -> Result<i64, MoneyError> {
        Ratio::try_from_parts(numer, denom).unwrap().to_i64(round)
    }

    fn f64_expect(numer: i128, denom: u128, round: Round) -> Result<f64, MoneyError> {
        Ratio::try_from_parts(numer, denom).unwrap().to_f64(round)
    }

    #[test]
    fn i128_all_round_modes_table() {
        let row = |n: i128, d: u128, exp: [i128; 9]| {
            for (mode, want) in ALL_ROUNDS[..9].iter().zip(exp) {
                assert_eq!(i128_expect(n, d, *mode).unwrap(), want, "{n}/{d} {mode:?}");
            }
            assert_eq!(
                i128_expect(n, d, Round::Unnecessary),
                Err(MoneyError::Inexact)
            );
        };
        row(3, 2, [2, 2, 1, 2, 1, 2, 1, 2, 1]);
        row(5, 2, [2, 3, 2, 3, 2, 3, 2, 3, 2]);
        row(-3, 2, [-2, -2, -1, -1, -2, -2, -1, -1, -2]);
        row(-5, 2, [-2, -3, -2, -2, -3, -3, -2, -2, -3]);
        row(11, 10, [1, 1, 1, 1, 1, 2, 1, 2, 1]);
        row(-11, 10, [-1, -1, -1, -1, -1, -2, -1, -1, -2]);
        assert_eq!(i128_expect(6, 3, Round::Unnecessary).unwrap(), 2);
        assert_eq!(i128_expect(0, u128::MAX, Round::Unnecessary).unwrap(), 0);
        assert_eq!(
            i128_expect(i128::MAX, 1, Round::Unnecessary).unwrap(),
            i128::MAX
        );
        assert_eq!(
            i128_expect(i128::MIN, 1, Round::Unnecessary).unwrap(),
            i128::MIN
        );
        assert_eq!(i128_expect(i128::MAX, u128::MAX, Round::Down).unwrap(), 0);
    }

    #[test]
    fn i64_all_round_modes_and_bounds() {
        let max_half_n = (i128::from(i64::MAX) * 2) + 1;
        let min_half_n = (i128::from(i64::MIN) * 2) - 1;
        assert_eq!(i64_expect(max_half_n, 2, Round::Down).unwrap(), i64::MAX);
        assert_eq!(
            i64_expect(max_half_n, 2, Round::Up),
            Err(MoneyError::Overflow)
        );
        assert_eq!(
            i64_expect(max_half_n, 2, Round::HalfEven),
            Err(MoneyError::Overflow)
        );
        assert_eq!(
            i64_expect(max_half_n, 2, Round::Unnecessary),
            Err(MoneyError::Overflow)
        );
        assert_eq!(i64_expect(min_half_n, 2, Round::Down).unwrap(), i64::MIN);
        assert_eq!(
            i64_expect(min_half_n, 2, Round::Up),
            Err(MoneyError::Overflow)
        );
        assert_eq!(
            i64_expect(min_half_n, 2, Round::HalfEven).unwrap(),
            i64::MIN
        );
        assert_eq!(i128_expect(5, 2, Round::Down).unwrap(), 2);
        for round in [Round::Down, Round::Up, Round::HalfEven] {
            assert_eq!(i64_expect(i128::MAX, 1, round), Err(MoneyError::Overflow));
            assert_eq!(i64_expect(i128::MIN, 1, round), Err(MoneyError::Overflow));
        }
    }

    #[test]
    fn f64_exact_and_inexact() {
        assert_eq!(f64_expect(0, 1, Round::Unnecessary).unwrap(), 0.0);
        assert!(f64_expect(0, 1, Round::Up).unwrap().is_sign_positive());
        assert_eq!(f64_expect(3, 2, Round::Unnecessary).unwrap(), 1.5);
        assert_eq!(f64_expect(-3, 2, Round::Unnecessary).unwrap(), -1.5);
        assert_eq!(
            f64_expect(1, 3, Round::Unnecessary),
            Err(MoneyError::Inexact)
        );
        assert_eq!(
            f64_expect(1, 10, Round::Unnecessary),
            Err(MoneyError::Inexact)
        );
        let two53 = 1i128 << 53;
        assert_eq!(
            f64_expect(two53, 1, Round::Unnecessary).unwrap(),
            9007199254740992.0
        );
        assert_eq!(
            f64_expect(two53 - 1, 1, Round::Unnecessary).unwrap(),
            9007199254740991.0
        );
        assert_eq!(
            f64_expect((1i128 << 53) + 1, 1, Round::Unnecessary),
            Err(MoneyError::Inexact)
        );
        assert_eq!(
            f64_expect(1, 1u128 << 127, Round::Unnecessary).unwrap(),
            f64::from_bits(0x3800_0000_0000_0000)
        );
        assert_eq!(
            f64_expect(i128::MIN, 1, Round::Unnecessary).unwrap(),
            -1.7014118346046923e38
        );
    }

    #[test]
    fn f64_carry_to_next_exponent() {
        let numer = (1i128 << 54) - 1;
        assert_eq!(
            f64_expect(numer, 2, Round::HalfUp).unwrap(),
            9007199254740992.0
        );
        assert_eq!(
            f64_expect(numer, 2, Round::Down).unwrap(),
            9007199254740991.0
        );
    }

    #[test]
    fn f64_no_double_rounding() {
        let numer = 18_014_398_509_482_017i128;
        let denom = 1_099_511_627_779u128;
        let naive = numer as f64 / denom as f64;
        let exact = f64_expect(numer, denom, Round::HalfEven).unwrap();
        assert_ne!(naive.to_bits(), exact.to_bits());
        assert_eq!(exact.to_bits(), 4670232813583179793);
    }

    #[test]
    fn f64_binary_tie_modes() {
        let tie = Ratio::try_from_parts((1i128 << 53) + 1, 1).unwrap();
        assert_eq!(tie.to_f64(Round::HalfDown).unwrap(), 9007199254740992.0);
        assert_eq!(tie.to_f64(Round::HalfUp).unwrap(), 9007199254740994.0);
        let neg_tie = Ratio::try_from_parts(-((1i128 << 53) + 1), 1).unwrap();
        assert_eq!(
            neg_tie.to_f64(Round::HalfDown).unwrap(),
            -9007199254740992.0
        );
        assert_eq!(neg_tie.to_f64(Round::HalfUp).unwrap(), -9007199254740994.0);
    }

    #[test]
    fn f64_extreme_ratios() {
        assert!(f64_expect(i128::MAX, 1, Round::Down).unwrap().is_finite());
        assert!(f64_expect(i128::MIN, 1, Round::Down).unwrap().is_finite());
        let tiny = f64_expect(1, u128::MAX, Round::Down).unwrap();
        assert!(tiny > 0.0 && tiny < 1e-38);
        assert_eq!(
            f64_expect(-1, u128::MAX, Round::Down).unwrap().to_bits(),
            (-tiny).to_bits()
        );
    }

    #[test]
    fn i64_unnecessary_overflow_before_inexact() {
        let numer = i128::from(i64::MAX) * 4 + 1;
        assert_eq!(
            i64_from_ratio(numer, 4, Round::Unnecessary),
            Err(MoneyError::Overflow)
        );
        assert_eq!(
            i64_from_ratio((i128::from(i64::MAX) * 2) + 1, 2, Round::Unnecessary),
            Err(MoneyError::Overflow)
        );
        assert_eq!(
            i64_from_ratio((i128::from(i64::MAX) * 2) + 1, 4, Round::Unnecessary),
            Err(MoneyError::Inexact)
        );
    }

    #[test]
    fn i64_boundary_half() {
        let numer = (i128::from(i64::MAX) * 2) + 1;
        assert_eq!(i64_from_ratio(numer, 2, Round::Down).unwrap(), i64::MAX);
        assert_eq!(
            i64_from_ratio(numer, 2, Round::Up),
            Err(MoneyError::Overflow)
        );
    }
}
