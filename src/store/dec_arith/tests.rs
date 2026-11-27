use crate::error::MoneyError;
use crate::round::Round;
use crate::store::dec_arith::parse_decimal_text;

mod dec_scalar_tests {
    use super::*;
    use crate::currency::CurrencyKind;
    use crate::money::Money;
    use crate::store::Dec;
    use rust_decimal::Decimal;

    #[derive(Copy, Clone)]
    struct Marker;
    impl crate::currency::sealed::Sealed for Marker {}

    impl CurrencyKind for Marker {}

    const MODES: [Round; 10] = [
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

    fn dec(mant: i128, scale: u32) -> Decimal {
        Decimal::try_from_i128_with_scale(mant, scale).unwrap()
    }

    fn amount(mant: i128, scale: u32) -> Money<Marker, Dec> {
        Money::new_raw(dec(mant, scale))
    }

    fn coeff(value: Decimal) -> (i128, u32) {
        (value.mantissa(), value.scale())
    }

    fn mul_dec(
        mant: i128,
        scale: u32,
        scalar: Decimal,
        round: Round,
    ) -> Result<(i128, u32), MoneyError> {
        amount(mant, scale)
            .checked_mul(scalar, round)
            .map(|money| coeff(money.raw()))
    }

    fn div_dec(
        mant: i128,
        scale: u32,
        scalar: Decimal,
        round: Round,
    ) -> Result<(i128, u32), MoneyError> {
        amount(mant, scale)
            .checked_div(scalar, round)
            .map(|money| coeff(money.raw()))
    }

    fn mul_i64(
        mant: i128,
        scale: u32,
        scalar: i64,
        round: Round,
    ) -> Result<(i128, u32), MoneyError> {
        amount(mant, scale)
            .checked_mul(scalar, round)
            .map(|money| coeff(money.raw()))
    }

    fn div_i64(
        mant: i128,
        scale: u32,
        scalar: i64,
        round: Round,
    ) -> Result<(i128, u32), MoneyError> {
        amount(mant, scale)
            .checked_div(scalar, round)
            .map(|money| coeff(money.raw()))
    }

    /// Positive tie / above-half / below-half at a zero truncated coefficient.
    /// Negative results are the same magnitude with the sign flipped, except
    /// the directed modes, which are listed separately.
    fn ulp(round: Round, neg: bool, kind: &str) -> Result<i128, MoneyError> {
        let mag = match (kind, round) {
            (_, Round::Unnecessary) => return Err(MoneyError::Inexact),
            // Exactly half. Truncated coefficient 0 is even.
            ("tie", Round::HalfEven | Round::HalfDown | Round::Down) => 0,
            ("tie", Round::HalfUp | Round::Up) => 1,
            ("tie", Round::HalfCeiling | Round::Ceiling) => i128::from(u8::from(!neg)),
            ("tie", Round::HalfFloor | Round::Floor) => i128::from(u8::from(neg)),
            // Strictly above half. Every nearest mode steps away from zero.
            ("above", Round::Down) => 0,
            ("above", Round::Floor) => i128::from(u8::from(neg)),
            ("above", Round::Ceiling) => i128::from(u8::from(!neg)),
            ("above", _) => 1,
            // Strictly below half. Only the directed modes move.
            ("below", Round::Up) => 1,
            ("below", Round::Ceiling) => i128::from(u8::from(!neg)),
            ("below", Round::Floor) => i128::from(u8::from(neg)),
            ("below", _) => 0,
            _ => unreachable!("{kind}"),
        };
        Ok(if neg { -mag } else { mag })
    }

    #[test]
    fn mul_grows_scale_when_the_product_is_exact() {
        // 1.25 * 1.5 = 1.875 at scale 3. An i64 factor keeps the left scale.
        assert_eq!(
            mul_dec(125, 2, dec(15, 1), Round::Unnecessary).unwrap(),
            (1875, 3)
        );
        assert_eq!(mul_i64(125, 2, 3, Round::Down).unwrap(), (375, 2));
        assert_eq!(
            mul_dec(125, 2, dec(3, 0), Round::HalfEven).unwrap(),
            (375, 2)
        );
        // 1.875 * 1.1 = 2.0625 at scale 4. Scale accumulates along the chain.
        assert_eq!(
            mul_dec(1875, 3, dec(11, 1), Round::Unnecessary).unwrap(),
            (20625, 4)
        );
        // Trailing zeros stay. 1.50 * 2.00 = 3.0000, not 3.
        assert_eq!(
            mul_dec(150, 2, dec(200, 2), Round::Unnecessary).unwrap(),
            (30_000, 4)
        );
    }

    #[test]
    fn mul_zero_keeps_the_sum_of_scales() {
        // 1.25 * 0 = 0.00. The i64 factor has scale 0.
        let zero = mul_i64(125, 2, 0, Round::HalfUp).unwrap();
        assert_eq!(zero, (0, 2));
        assert!(!dec(zero.0, zero.1).is_sign_negative());
        // 1.25 * 0.000 = 0.00000. -1.25 * 0.000 is the same +0.
        assert_eq!(mul_dec(125, 2, dec(0, 3), Round::Down).unwrap(), (0, 5));
        assert_eq!(mul_dec(-125, 2, dec(0, 3), Round::Up).unwrap(), (0, 5));
        // 0.00 * 0.000 = 0.00000, including a zero dividend.
        assert_eq!(
            mul_dec(0, 2, dec(0, 3), Round::Unnecessary).unwrap(),
            (0, 5)
        );
        // Scale 28 * scale 28 cannot store scale 56. Zero stays exact at 28.
        assert_eq!(mul_dec(0, 28, dec(0, 28), Round::Floor).unwrap(), (0, 28));
    }

    #[test]
    fn mul_past_28_dp_rounds_once_for_every_mode() {
        // 15e-28 * 0.1 = 15e-29 = 1.5 ulp at scale 28. Tie, truncated coeff 1 (odd).
        for neg in [false, true] {
            let mant = if neg { -15 } else { 15 };
            for round in MODES {
                let got = mul_dec(mant, 28, dec(1, 1), round);
                let expect = match round {
                    Round::Unnecessary => Err(MoneyError::Inexact),
                    Round::HalfEven => Ok((if neg { -2 } else { 2 }, 28)),
                    other => ulp(other, neg, "tie").map(|mag| {
                        // ulp() assumes a zero truncated coefficient. This tie
                        // sits on 1, so rebuild from that base.
                        let base = if neg { -1 } else { 1 };
                        let step = if mag == 0 {
                            0
                        } else if neg {
                            -1
                        } else {
                            1
                        };
                        (base + step, 28)
                    }),
                };
                assert_eq!(got, expect, "{round:?} neg={neg}");
            }
        }
        // 25e-29 = 2.5 ulp. Tie on an even coefficient: HalfEven stays put.
        assert_eq!(
            mul_dec(25, 28, dec(1, 1), Round::HalfEven).unwrap(),
            (2, 28)
        );
        assert_eq!(mul_dec(25, 28, dec(1, 1), Round::HalfUp).unwrap(), (3, 28));
        assert_eq!(
            mul_dec(-25, 28, dec(1, 1), Round::HalfEven).unwrap(),
            (-2, 28)
        );
        assert_eq!(
            mul_dec(-25, 28, dec(1, 1), Round::HalfFloor).unwrap(),
            (-3, 28)
        );

        // 6e-29 is above half; 4e-29 is below half. Both are a single rounding
        // of the exact product at scale 28.
        for (mant, kind) in [(6, "above"), (4, "below")] {
            for neg in [false, true] {
                let signed = if neg { -mant } else { mant };
                for round in MODES {
                    let got = mul_dec(signed, 28, dec(1, 1), round);
                    let expect = ulp(round, neg, kind).map(|mag| (mag, 28));
                    assert_eq!(got, expect, "{kind} {round:?} neg={neg}");
                }
            }
        }
    }

    #[test]
    fn mul_does_not_double_round_when_two_digits_are_dropped() {
        // 145e-30 = 1.45 ulp at scale 28. One rounding sees "45", which is
        // below half, so HalfUp stays at 1. Rounding to 29 dp first (14.5 → 15)
        // and then to 28 dp would tie and step to 2.
        for neg in [false, true] {
            let mant = if neg { -145 } else { 145 };
            for round in MODES {
                // Truncated coefficient is 1. Below half, so nearest modes stay there.
                // A second rounding through 29 dp would turn HalfUp into 2.
                let got = mul_dec(mant, 28, dec(1, 2), round);
                let expect = ulp(round, neg, "below").map(|step| {
                    let base = if neg { -1 } else { 1 };
                    let delta = if step == 0 {
                        0
                    } else if neg {
                        -1
                    } else {
                        1
                    };
                    (base + delta, 28)
                });
                assert_eq!(got, expect, "{round:?} neg={neg}");
            }
            // Same rational via division: 145e-28 / 100.
            for round in MODES {
                let got = div_i64(mant, 28, 100, round);
                let expect = ulp(round, neg, "below").map(|step| {
                    let base = if neg { -1 } else { 1 };
                    let delta = if step == 0 {
                        0
                    } else if neg {
                        -1
                    } else {
                        1
                    };
                    (base + delta, 28)
                });
                assert_eq!(got, expect, "div {round:?} neg={neg}");
            }
        }
    }

    #[test]
    fn mul_shrinks_scale_when_the_coefficient_exceeds_96_bits() {
        let max = (1i128 << 96) - 1;
        // Exact product, but only after a trailing zero is removed.
        assert_eq!(mul_i64(max, 1, 10, Round::Unnecessary).unwrap(), (max, 0));
        assert_eq!(mul_i64(max, 2, 100, Round::HalfEven).unwrap(), (max, 0));
        // No scale left to give away.
        for round in MODES {
            assert_eq!(
                mul_i64(max, 0, 2, round),
                Err(MoneyError::Overflow),
                "{round:?}"
            );
            assert_eq!(
                mul_dec(max, 0, dec(2, 0), round),
                Err(MoneyError::Overflow),
                "{round:?}"
            );
        }
        // 3 * MAX at scale 1. Scale 1 does not fit; scale 0 is an even tie
        // (remainder 5). The rounded coefficient still fits in 96 bits.
        let prod = (max as u128) * 3;
        let quot = (prod / 10) as i128;
        assert_eq!(prod % 10, 5);
        assert_eq!(quot % 2, 0);
        for neg in [false, true] {
            let mant = if neg { -max } else { max };
            for round in MODES {
                let got = mul_i64(mant, 1, 3, round);
                let stay = if neg { -quot } else { quot };
                let expect = match round {
                    Round::Unnecessary => Err(MoneyError::Inexact),
                    // Even tie: HalfEven does not step.
                    Round::HalfEven | Round::HalfDown | Round::Down => Ok((stay, 0)),
                    Round::Floor | Round::HalfFloor if !neg => Ok((stay, 0)),
                    Round::Ceiling | Round::HalfCeiling if neg => Ok((stay, 0)),
                    _ => {
                        let bumped = quot + 1;
                        Ok((if neg { -bumped } else { bumped }, 0))
                    }
                };
                assert_eq!(got, expect, "{round:?} neg={neg}");
            }
        }
        // Square of the max coefficient at scale 20. The exact scale is 40.
        // The integer part fits only after the scale drops below 28, and the
        // coefficient is odd, so a nonzero digit is dropped.
        assert_eq!(
            mul_dec(max, 20, dec(max, 20), Round::Unnecessary),
            Err(MoneyError::Inexact)
        );
        let down = mul_dec(max, 20, dec(max, 20), Round::Down).unwrap();
        assert!(down.1 <= 28);
        assert!(down.0.unsigned_abs() < (1u128 << 96));
        assert_eq!(
            mul_dec(max, 0, dec(max, 0), Round::Unnecessary),
            Err(MoneyError::Overflow)
        );
    }

    #[test]
    fn mul_bump_that_overflows_96_bits_rounds_again_from_the_exact_product() {
        // P = MAX*10 + 5 at scale 2.
        // Scale 2 does not fit. Scale 1 is exactly MAX with remainder 5 (tie,
        // odd). Modes that step away from zero cannot store MAX+1, so they
        // drop one more digit and round P/100 once. That remainder is 55,
        // which is above half — not the failed bump carried forward.
        let max = (1u128 << 96) - 1;
        let prod = max * 10 + 5;
        assert_eq!(prod / 10, max);
        assert_eq!(prod % 10, 5);
        let quot = (prod / 100) as i128;
        assert_eq!(prod % 100, 55);
        let rest = 13_842_607_235_828_485_645_766_393i128;
        assert_eq!(rest.unsigned_abs() * 57_235u128, prod);

        for neg in [false, true] {
            // Negate only the coefficient so the product's sign is `neg`.
            let mant = if neg { -rest } else { rest };
            let scalar = 57_235i64;
            for round in MODES {
                let got = mul_i64(mant, 2, scalar, round);
                let expect = match (round, neg) {
                    (Round::Unnecessary, _) => Err(MoneyError::Inexact),
                    // Tie at scale 1, no step: the truncated coefficient fits.
                    (Round::HalfDown | Round::Down, _) => {
                        let stay = if neg { -(max as i128) } else { max as i128 };
                        Ok((stay, 1))
                    }
                    (Round::HalfFloor | Round::Floor, false) => Ok((max as i128, 1)),
                    (Round::HalfCeiling | Round::Ceiling, true) => Ok((-(max as i128), 1)),
                    // Stepped at scale 1, so round the exact product at scale 0.
                    // Remainder 55/100 is above half, and every one of these
                    // modes steps away from zero there.
                    _ => {
                        let bumped = quot + 1;
                        Ok((if neg { -bumped } else { bumped }, 0))
                    }
                };
                assert_eq!(got, expect, "{round:?} neg={neg} i64");
                let dec_scalar = dec(57_235, 0);
                assert_eq!(
                    mul_dec(mant, 2, dec_scalar, round),
                    expect,
                    "{round:?} neg={neg} decimal"
                );
            }
        }
    }

    #[test]
    fn fast_paths_keep_magnitude_sign_and_scale() {
        // 2^40 * 2^40 = 2^80. Both inputs fit in 64 bits; the product needs the high limb.
        let two40 = 1i128 << 40;
        assert_eq!(
            mul_dec(two40, 0, dec(two40, 0), Round::HalfEven).unwrap(),
            (1i128 << 80, 0)
        );
        assert_eq!(
            mul_dec(-two40, 1, dec(two40, 2), Round::Unnecessary).unwrap(),
            (-(1i128 << 80), 3)
        );
        // 2^50 * 2^50 = 2^100, which does not fit in 96 bits at scale 0.
        let two50 = 1i128 << 50;
        assert_eq!(
            mul_dec(two50, 0, dec(two50, 0), Round::Down),
            Err(MoneyError::Overflow)
        );
        // Exact limb division: 2.50 / 0.5 = 5.0, and 0.25 / 0.5 = 0.5.
        assert_eq!(
            div_dec(250, 2, dec(5, 1), Round::Unnecessary).unwrap(),
            (50, 1)
        );
        assert_eq!(div_dec(25, 2, dec(5, 1), Round::HalfEven).unwrap(), (5, 1));
        // Signs on the limb path.
        assert_eq!(
            mul_dec(-125, 2, dec(15, 1), Round::Unnecessary).unwrap(),
            (-1875, 3)
        );
        assert_eq!(
            div_dec(-250, 2, dec(5, 1), Round::Unnecessary).unwrap(),
            (-50, 1)
        );
        assert_eq!(
            div_dec(-250, 2, dec(-5, 1), Round::Unnecessary).unwrap(),
            (50, 1)
        );
        // 1.00 * i64::MIN stays exact at scale 2. 4.00 / 2 stays 2.00.
        assert_eq!(
            mul_i64(100, 2, i64::MIN, Round::Unnecessary).unwrap(),
            (-100 * (1i128 << 63), 2)
        );
        assert_eq!(div_i64(400, 2, 2, Round::HalfEven).unwrap(), (200, 2));
        assert_eq!(div_i64(-400, 2, -2, Round::Up).unwrap(), (200, 2));
    }

    #[test]
    fn div_exact_scale_starts_at_sa_minus_sb() {
        // 10.00 / 4 starts at scale 2, which is enough for 2.5, so the zero stays.
        assert_eq!(div_i64(1000, 2, 4, Round::Unnecessary).unwrap(), (250, 2));
        assert_eq!(
            div_dec(1000, 2, dec(4, 0), Round::HalfEven).unwrap(),
            (250, 2)
        );
        // 10.00 / 4.0 starts at scale 2 - 1 = 1: 2.5.
        assert_eq!(div_dec(1000, 2, dec(40, 1), Round::Up).unwrap(), (25, 1));
        // 1.50 / 0.50 starts at scale 0: 3.
        assert_eq!(
            div_dec(150, 2, dec(50, 2), Round::Unnecessary).unwrap(),
            (3, 0)
        );
        // 10 / 4 starts at scale 0 and grows by the one place 2.5 needs.
        assert_eq!(div_i64(10, 0, 4, Round::Down).unwrap(), (25, 1));
        // 1 / 8 and 1.0 / 8 both need scale 3. The dividend's scale 1 is not enough.
        assert_eq!(div_i64(1, 0, 8, Round::Unnecessary).unwrap(), (125, 3));
        assert_eq!(div_i64(10, 1, 8, Round::HalfUp).unwrap(), (125, 3));
        // 10.00 / 2 = 5.00. Exact at scale 0, and the starting scale is 2.
        assert_eq!(div_i64(1000, 2, 2, Round::Floor).unwrap(), (500, 2));
        // 1.000 / 1 starts at scale 3: 1.000. 5 / 1.000 starts below 0, so scale 0.
        assert_eq!(
            div_dec(1000, 3, dec(1, 0), Round::Unnecessary).unwrap(),
            (1000, 3)
        );
        assert_eq!(
            div_dec(5, 0, dec(1000, 3), Round::Unnecessary).unwrap(),
            (5, 0)
        );
        // 1 / 0.01 starts at scale -2 and lands on the integer 100.
        assert_eq!(div_dec(1, 0, dec(1, 2), Round::HalfEven).unwrap(), (100, 0));
        // Signs follow the quotient. Scales do not.
        assert_eq!(div_i64(-1000, 2, 4, Round::Unnecessary).unwrap(), (-250, 2));
        assert_eq!(div_i64(1000, 2, -4, Round::HalfEven).unwrap(), (-250, 2));
        assert_eq!(div_dec(-1000, 2, dec(-4, 0), Round::Up).unwrap(), (250, 2));
    }

    #[test]
    fn div_zero_uses_sa_minus_sb_and_zero_divisor_is_rejected() {
        assert_eq!(div_i64(0, 2, 4, Round::Up).unwrap(), (0, 2));
        // 0.00 / 1.500 starts at scale 2 - 3, which is below 0.
        assert_eq!(div_dec(0, 2, dec(1500, 3), Round::Down).unwrap(), (0, 0));
        assert_eq!(div_dec(0, 4, dec(10, 1), Round::HalfEven).unwrap(), (0, 3));
        assert_eq!(div_i64(0, 0, i64::MIN, Round::HalfEven).unwrap(), (0, 0));
        for round in MODES {
            assert_eq!(div_i64(0, 2, 0, round), Err(MoneyError::DivisionByZero));
            assert_eq!(div_i64(1000, 2, 0, round), Err(MoneyError::DivisionByZero));
            assert_eq!(
                div_dec(0, 4, dec(0, 3), round),
                Err(MoneyError::DivisionByZero)
            );
            assert_eq!(
                div_dec(15, 2, dec(0, 0), round),
                Err(MoneyError::DivisionByZero)
            );
        }
    }

    #[test]
    fn div_nonterminating_rounds_once_at_28_dp() {
        let ten28 = 10u128.pow(28);
        let ones = ((ten28 - 1) / 3) as i128;
        let twos = (2 * (ten28 - 1) / 3) as i128;
        assert_eq!(ones * 3 + 1, ten28 as i128);
        // 1/3 = 0.333...3|3...  Next digit 3 is below half.
        for neg in [false, true] {
            let mant = if neg { -1 } else { 1 };
            for round in MODES {
                let got = div_i64(mant, 0, 3, round);
                let expect = ulp(round, neg, "below").map(|step| {
                    let base = if neg { -ones } else { ones };
                    let delta = if step == 0 {
                        0
                    } else if neg {
                        -1
                    } else {
                        1
                    };
                    (base + delta, 28)
                });
                assert_eq!(got, expect, "1/3 {round:?} neg={neg}");
                // 1.00 / 3 is the same digits. The dividend scale is not a target.
                assert_eq!(div_i64(mant * 100, 2, 3, round), expect, "1.00/3 {round:?}");
            }
        }
        // 2/3 = 0.666...6|6...  Next digit 6 is above half.
        for neg in [false, true] {
            let mant = if neg { -2 } else { 2 };
            for round in MODES {
                let got = div_i64(mant, 0, 3, round);
                let expect = ulp(round, neg, "above").map(|step| {
                    let base = if neg { -twos } else { twos };
                    let delta = if step == 0 {
                        0
                    } else if neg {
                        -1
                    } else {
                        1
                    };
                    (base + delta, 28)
                });
                assert_eq!(got, expect, "2/3 {round:?} neg={neg}");
            }
        }
        // 1 / 2e28 = 5e-29, a tie at scale 28 on coefficient 0.
        let two_e28 = 2 * 10i128.pow(28);
        for neg in [false, true] {
            for round in MODES {
                let got = div_dec(if neg { -1 } else { 1 }, 0, dec(two_e28, 0), round);
                let expect = ulp(round, neg, "tie").map(|mag| (mag, 28));
                assert_eq!(got, expect, "tie {round:?} neg={neg}");
            }
        }
    }

    #[test]
    fn div_overflows_when_the_integer_part_does_not_fit() {
        let max = (1i128 << 96) - 1;
        for round in MODES {
            // MAX / 0.5 = 2*MAX, which is not a 96-bit integer.
            assert_eq!(div_dec(max, 0, dec(5, 1), round), Err(MoneyError::Overflow));
            assert_eq!(
                div_dec(-max, 0, dec(1, 1), round),
                Err(MoneyError::Overflow)
            );
            assert_eq!(div_i64(max, 0, 0, round), Err(MoneyError::DivisionByZero));
        }
        // Exact, but the preferred scale's coefficient is MAX*10. Scale falls
        // to 27, where the quotient is exactly MAX. Unnecessary succeeds.
        assert_eq!(
            div_dec(max, 28, dec(1, 1), Round::Unnecessary).unwrap(),
            (max, 27)
        );
        assert_eq!(
            div_dec(-max, 28, dec(-1, 1), Round::HalfEven).unwrap(),
            (max, 27)
        );
        // Edges that still fit: the full 96-bit coefficient, and 10^28.
        assert_eq!(div_i64(max, 28, 1, Round::Up).unwrap(), (max, 28));
        assert_eq!(
            div_i64(-(10i128.pow(28)), 0, 1, Round::Down).unwrap(),
            (-10i128.pow(28), 0)
        );
        let wide = div_i64(max, 0, i64::MIN, Round::Down).unwrap();
        assert!(wide.0 < 0);
        assert!(wide.1 <= 28);
        assert!(wide.0.unsigned_abs() < (1u128 << 96));
        let tiny = div_dec(1, 0, dec(i128::from(i64::MIN), 0), Round::HalfEven).unwrap();
        assert_eq!(tiny.1, 28);
        assert!(tiny.0 < 0);
    }

    #[test]
    fn unnecessary_succeeds_only_when_nothing_is_dropped() {
        assert_eq!(
            mul_dec(125, 2, dec(15, 1), Round::Unnecessary).unwrap(),
            (1875, 3)
        );
        assert_eq!(div_i64(1000, 2, 4, Round::Unnecessary).unwrap(), (250, 2));
        assert_eq!(
            mul_dec(1, 28, dec(1, 1), Round::Unnecessary),
            Err(MoneyError::Inexact)
        );
        assert_eq!(
            div_i64(1, 0, 3, Round::Unnecessary),
            Err(MoneyError::Inexact)
        );
        // Exact after a scale reduction: no nonzero digit is dropped.
        let max = (1i128 << 96) - 1;
        assert_eq!(
            mul_i64(max, 4, 1_000, Round::Unnecessary).unwrap(),
            (max, 1)
        );
        assert_eq!(
            mul_dec(max, 4, dec(1_000, 0), Round::Unnecessary).unwrap(),
            (max, 1)
        );
    }

    #[test]
    fn parse_many_fraction_digits_rounds_once() {
        use crate::store::dec_arith::parse_decimal_text;

        let dotted_ones = |n: usize| {
            let mut s = alloc::string::String::from("0.");
            for _ in 0..n {
                s.push('1');
            }
            s
        };
        let frac39 = dotted_ones(39);
        let frac40 = dotted_ones(40);
        let frac100 = dotted_ones(100);
        for round in MODES {
            if round == Round::Unnecessary {
                assert_eq!(parse_decimal_text(&frac39, round), Err(MoneyError::Inexact));
                assert_eq!(parse_decimal_text(&frac40, round), Err(MoneyError::Inexact));
            } else {
                let _ = parse_decimal_text(&frac39, round)
                    .unwrap_or_else(|_| panic!("frac39 {:?}", round));
                let _ = parse_decimal_text(&frac40, round)
                    .unwrap_or_else(|_| panic!("frac40 {:?}", round));
            }
            let _ = parse_decimal_text(&frac100, round);
        }
        if let Ok(parsed) = parse_decimal_text(&frac100, Round::HalfUp) {
            assert!(parsed.mantissa() > 0);
        }
        assert_eq!(
            parse_decimal_text("999999999999999999999999999999999999999999999", Round::Down),
            Err(MoneyError::Overflow)
        );
    }
}
