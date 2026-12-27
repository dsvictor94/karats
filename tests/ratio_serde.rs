#![cfg(all(feature = "std", feature = "serde"))]

use core::str::FromStr;

use karats::{MoneyError, Ratio};

#[test]
fn ratio_serde_round_trip() {
    let cases = [
        Ratio::ZERO,
        Ratio::ONE,
        Ratio::try_from_parts(-3, 2).unwrap(),
        Ratio::try_from_parts(i128::MIN, 1).unwrap(),
        Ratio::try_from_parts(i128::MAX, 1).unwrap(),
        Ratio::try_new(1, i128::MIN).unwrap(),
    ];
    for ratio in cases {
        let json = serde_json::to_string(&ratio).unwrap();
        let back: Ratio = serde_json::from_str(&json).unwrap();
        assert_eq!(back, ratio, "json was {json}");
    }
}

#[test]
fn ratio_serialize_is_display() {
    assert_eq!(serde_json::to_string(&Ratio::ZERO).unwrap(), "\"0/1\"");
    assert_eq!(
        serde_json::to_string(&Ratio::try_from_parts(-3, 2).unwrap()).unwrap(),
        "\"-3/2\""
    );
    let min_over_min = Ratio::try_new(1, i128::MIN).unwrap();
    assert_eq!(
        serde_json::to_string(&min_over_min).unwrap(),
        "\"-1/170141183460469231731687303715884105728\""
    );
}

#[test]
fn ratio_deserialize_rejects_non_canonical() {
    let cases: &[(&str, &str)] = &[
        ("3", "ratio is invalid at line 1 column 3"),
        ("6/4", "ratio is invalid at line 1 column 5"),
        ("0/2", "ratio is invalid at line 1 column 5"),
        ("-0/1", "ratio is invalid at line 1 column 6"),
        ("+1/2", "ratio is invalid at line 1 column 6"),
        ("3/-2", "ratio is invalid at line 1 column 6"),
        ("01/2", "ratio is invalid at line 1 column 6"),
        ("1/02", "ratio is invalid at line 1 column 6"),
        ("1.5", "ratio is invalid at line 1 column 5"),
        (" 1/2", "ratio is invalid at line 1 column 6"),
        ("1/2 ", "ratio is invalid at line 1 column 6"),
        ("", "ratio is invalid at line 1 column 2"),
    ];
    for (text, want) in cases {
        let quoted = serde_json::to_string(text).unwrap();
        let err = serde_json::from_str::<Ratio>(&quoted).unwrap_err();
        assert_eq!(err.to_string(), *want, "input {text:?}");
    }
    // from_str accepts some of these; serde must not.
    assert!(Ratio::from_str("3").is_ok());
    assert!(Ratio::from_str("6/4").is_ok());
}

#[test]
fn ratio_deserialize_rejects_non_string_json() {
    assert!(serde_json::from_str::<Ratio>("1").is_err());
    assert!(serde_json::from_str::<Ratio>("1.5").is_err());
    assert!(serde_json::from_str::<Ratio>("{}").is_err());
    assert!(serde_json::from_str::<Ratio>("[]").is_err());
    assert!(serde_json::from_str::<Ratio>("null").is_err());
}

#[test]
fn ratio_deserialize_operand_overflow() {
    let err =
        serde_json::from_str::<Ratio>("\"340282366920938463463374607431768211456/1\"").unwrap_err();
    assert_eq!(
        err.to_string(),
        "money value overflowed at line 1 column 43"
    );
}

#[test]
fn ratio_deserialize_division_by_zero() {
    let err = serde_json::from_str::<Ratio>("\"1/0\"").unwrap_err();
    assert_eq!(err.to_string(), "division by zero at line 1 column 5");
    assert_eq!(Ratio::from_str("1/0"), Err(MoneyError::DivisionByZero));
}
