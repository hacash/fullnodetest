use super::*;
use base::ActionDescribe as _;
use field::{Address, BytesW1, Decode, Encode, Fold64, Uint1};

fn addr(n: u8) -> Address {
    let mut bytes = [0u8; 21];
    bytes[0] = 0; // privkey version
    bytes[1] = 0xAB; // a non-zero prefix: a KNOWN private key
    bytes[20] = n;
    Address::from(bytes)
}

/// Helper: a `BytesW1` from bytes (the field type has no From<&[u8]>).
fn bytes_w1_of(bytes: &[u8]) -> BytesW1 {
    BytesW1::from(bytes.to_vec()).unwrap()
}

fn sample() -> AssetCreate {
    AssetCreate {
        metadata: AssetSmelt {
            serial: Fold64::from(1025).unwrap(),
            supply: Fold64::from(1_000).unwrap(),
            decimal: Uint1::from(2),
            issuer: addr(1),
            ticket: bytes_w1_of(b"SAT"),
            name: bytes_w1_of(b"Satoshi"),
        },
        protocol_cost: Amount::mei(1),
    }
}

/// Wire: kind prefix, then the smelt, then the fee; decode validates
/// kind and exact length. Scope/kind/tx_min per the attribute.
#[test]
fn wire_roundtrip_and_scope() {
    let act = sample();
    let bytes = Encode::encode(&act);
    assert_eq!(&bytes[..2], &[0u8, 16]);
    let (back, used) = AssetCreate::decode(&bytes, crate::test_policy().context()).unwrap();
    assert_eq!(used, bytes.len());
    assert_eq!(back, act);
    assert_eq!(AssetCreate::KIND, 16);
    assert_eq!(AssetCreate::MIN_TX_TYPE, 2);
    assert_eq!(
        <AssetCreate as base::ActionConf>::SCOPE,
        base::ActScope::TOP_UNIQUE
    );

    // Trailing bytes stay unconsumed (the exact-consume rule lives at
    // the tx/Ref layer, spec 9.1).
    let mut bad = bytes.clone();
    bad.push(0);
    let (_, used) = AssetCreate::decode(&bad, crate::test_policy().context()).unwrap();
    assert_eq!(used, bad.len() - 1);
    let mut wrong_kind = bytes;
    wrong_kind[1] = 17;
    assert!(AssetCreate::decode(&wrong_kind, crate::test_policy().context()).is_err());
}

/// JSON roundtrip; kind by number or NAME; description text.
#[test]
fn json_roundtrip_and_description() {
    let act = sample();
    let json = {
        let mut out = field::Json::new();
        base::ActionDescribe::to_json(&act, &mut out);
        out.into_string()
    };
    assert!(json.starts_with("{\"kind\":16,\"metadata\":"), "got {json}");
    assert_eq!(
        AssetCreate::from_json(&json, 0, crate::test_policy().context()).unwrap(),
        act
    );
    let named = json.replacen("\"kind\":16", "\"kind\":\"asset_create\"", 1);
    assert_eq!(
        AssetCreate::from_json(&named, 0, crate::test_policy().context()).unwrap(),
        act
    );

    let desc = act.description();
    assert!(
        desc.starts_with("Register Asset #1025 \"SAT\""),
        "got {desc}"
    );
    assert!(desc.contains("; pay 1 HAC protocol fee"), "got {desc}");
    let free = AssetCreate {
        protocol_cost: Amount::zero(),
        ..act
    };
    assert!(!free.description().contains("protocol fee"));
}

#[cfg(feature = "execute")]
mod exec_tests;
