use crate::types::*;
use crate::{Decode, Encode};
use crate::{FromJSON, ToJSON};

#[test]
fn uint_json_rejects_overflow_without_panic() {
    let mut v = Uint3::default();
    assert!(v.from_json("16777216", ()).is_err());
    assert!(v.from_json("16777215", ()).is_ok());

    let mut h = Uint5::default();
    assert!(h.from_json("1099511627776", ()).is_err());
    assert!(h.from_json("1099511627775", ()).is_ok());

    let mut big = Uint10::default();
    assert!(big.from_json("1208925819614629174706176", ()).is_err());
    assert!(big.from_json("1208925819614629174706175", ()).is_ok());

    // Uint1/2/4 parse through their exact underlying types and stay fine
    let mut small = Uint1::default();
    assert!(small.from_json("255", ()).is_ok());
    assert!(small.from_json("256", ()).is_err());
}

#[test]
fn uint_json_accepts_exact_decimal_strings() {
    macro_rules! check {
        ($name:ty, $max:expr) => {{
            let mut value = <$name>::default();
            value.from_json(&format!("\"{}\"", $max), ()).unwrap();
            assert_eq!(value.uint(), $max);
        }};
    }
    check!(Uint1, Uint1::MAX);
    check!(Uint2, Uint2::MAX);
    check!(Uint3, Uint3::MAX);
    check!(Uint4, Uint4::MAX);
    check!(Uint5, Uint5::MAX);
    check!(Uint6, Uint6::MAX);
    check!(Uint7, Uint7::MAX);
    check!(Uint8, Uint8::MAX);
    check!(Uint10, Uint10::MAX);
    check!(Uint12, Uint12::MAX);
    check!(Uint16, Uint16::MAX);

    let mut fold = Fold64::default();
    fold.from_json(&format!("\"{}\"", Fold64::MAX), ()).unwrap();
    assert_eq!(fold.uint(), Fold64::MAX);

    let mut leading_zero = Uint2::default();
    leading_zero.from_json("\"00042\"", ()).unwrap();
    assert_eq!(leading_zero.uint(), 42);
}

#[test]
fn uint_json_strings_reject_non_integer_and_overflow_values() {
    let invalid = [
        "\"\"", "\" 1\"", "\"1 \"", "\"+1\"", "\"-1\"", "\"1.0\"", "\"1e2\"", "\"true\"", "001",
    ];
    for raw in invalid {
        let mut value = Uint8::default();
        assert!(value.from_json(raw, ()).is_err(), "accepted {raw}");
    }

    let mut small = Uint1::default();
    assert!(small.from_json("\"256\"", ()).is_err());
    let mut fold = Fold64::default();
    assert!(fold.from_json("\"2305843009213693952\"", ()).is_err());
}

#[test]
fn bool_json_emits_true_false_and_accepts_legacy_digits() {
    assert_eq!(Bool::new(true).to_json(), "true");
    assert_eq!(Bool::new(false).to_json(), "false");

    let mut value = Bool::new(false);
    for input in ["true", "True", "TRUE", "1"] {
        value.from_json(input, ()).unwrap();
        assert!(value.is_true(), "{input}");
    }
    for input in ["false", "False", "FALSE", "0"] {
        value.from_json(input, ()).unwrap();
        assert!(!value.is_true(), "{input}");
    }
    assert!(value.from_json("\"true\"", ()).is_err());
    assert!(value.from_json("2", ()).is_err());
    assert!(value.from_json("yes", ()).is_err());

    // Binary contract is still a single 0/1 byte.
    assert_eq!(Bool::new(true).encode(), vec![1]);
    assert_eq!(Bool::new(false).encode(), vec![0]);
    assert!(Bool::decode(&[2], ()).is_err());
}

#[test]
fn binary_json_preserves_prefix_padding_and_fixed1_numbers() {
    use crate::{JSONBinaryFormat, JSONFormater};
    use base64::prelude::*;

    let b64 = JSONFormater {
        binary: JSONBinaryFormat::Base64,
        ..Default::default()
    };
    assert_eq!(Fixed1::from([255]).to_json_fmt(&b64), "255");
    assert_eq!(Fixed::<0>::default().to_json(), r#""0x""#);
    assert_eq!(Fixed2::from([0xab, 0xcd]).to_json(), r#""0xabcd""#);
    assert_eq!(
        Fixed2::from([0xab, 0xcd]).to_json_fmt(&b64),
        r#""b64:q80=""#
    );
    for n in [0, 1, 2, 3, 31, 32, 255, 256, 4096] {
        let data: Vec<_> = (0..n).map(|i| i as u8).collect();
        let value = BytesW2::from(data.clone()).unwrap();
        assert_eq!(value.to_json(), format!(r#""0x{}""#, hex::encode(&data)));
        assert_eq!(
            value.to_json_fmt(&b64),
            format!(r#""b64:{}""#, BASE64_STANDARD.encode(&data))
        );
        let mut got = BytesW2::default();
        got.from_json(&value.to_json_fmt(&b64), ()).unwrap();
        assert_eq!(got, value);
    }
}
