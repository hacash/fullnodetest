use super::*;
use base::ActionDescribe as _;
use field::{Decode, DiamondName, Encode};

fn name(s: &str) -> DiamondName {
    DiamondName::from_readable(s).unwrap()
}

fn two_names() -> DiamondNameListMax200 {
    DiamondNameListMax200::from(vec![name("WTYUIA"), name("HYXYHY")]).unwrap()
}

fn content(bytes: &[u8]) -> BytesW1 {
    BytesW1::from(bytes.to_vec()).unwrap()
}

fn push(protocol_cost: WireAmount) -> HacdInscPush {
    HacdInscPush {
        diamonds: two_names(),
        protocol_cost,
        engraved_type: Uint1::from(1),
        engraved_content: content(b"hello"),
    }
}

/// Wire roundtrips for all five actions; the kind prefix is u16 BE;
/// decode validates kind and consumed length.
#[test]
fn all_five_wire_roundtrips() {
    let push = push(WireAmount::from_amount(Amount::mei(3)));
    let bytes = Encode::encode(&push);
    assert_eq!(&bytes[..2], &32u16.to_be_bytes());
    let (back, used) = HacdInscPush::decode(&bytes, crate::test_policy().context()).unwrap();
    assert_eq!(used, bytes.len());
    assert_eq!(back, push);

    let clean = HacdInscClean {
        diamonds: two_names(),
        protocol_cost: Amount::mei(2),
    };
    let bytes = Encode::encode(&clean);
    assert_eq!(&bytes[..2], &33u16.to_be_bytes());
    let (back, used) = HacdInscClean::decode(&bytes, crate::test_policy().context()).unwrap();
    assert_eq!(used, bytes.len());
    assert_eq!(back, clean);

    let edit = HacdInscEdit {
        diamond: name("WTYUIA"),
        index: Uint1::from(0),
        protocol_cost: Amount::mei(1),
        engraved_type: Uint1::from(101),
        engraved_content: content(&[0xff, 0xfe]),
    };
    let bytes = Encode::encode(&edit);
    assert_eq!(&bytes[..2], &34u16.to_be_bytes());
    let (back, used) = HacdInscEdit::decode(&bytes, crate::test_policy().context()).unwrap();
    assert_eq!(used, bytes.len());
    assert_eq!(back, edit);

    let mv = HacdInscMove {
        from_diamond: name("WTYUIA"),
        to_diamond: name("HYXYHY"),
        index: Uint1::from(1),
        protocol_cost: Amount::mei(1),
    };
    let bytes = Encode::encode(&mv);
    assert_eq!(&bytes[..2], &35u16.to_be_bytes());
    let (back, used) = HacdInscMove::decode(&bytes, crate::test_policy().context()).unwrap();
    assert_eq!(used, bytes.len());
    assert_eq!(back, mv);

    let drop = HacdInscDrop {
        diamond: name("WTYUIA"),
        index: Uint1::from(2),
        protocol_cost: Amount::mei(1),
    };
    let bytes = Encode::encode(&drop);
    assert_eq!(&bytes[..2], &36u16.to_be_bytes());
    let (back, used) = HacdInscDrop::decode(&bytes, crate::test_policy().context()).unwrap();
    assert_eq!(used, bytes.len());
    assert_eq!(back, drop);

    // Wrong kind rejected; trailing bytes stay unconsumed (spec 9.1).
    let mut wrong = Encode::encode(&drop);
    wrong[1] = 37;
    assert!(HacdInscDrop::decode(&wrong, crate::test_policy().context()).is_err());
    let mut extra = Encode::encode(&clean);
    extra.push(0);
    let (_, used) = HacdInscClean::decode(&extra, crate::test_policy().context()).unwrap();
    assert_eq!(used, extra.len() - 1);
}

/// Scopes, tx_min and the extra9 flag on all five kinds.
#[test]
fn scopes_tx_min_and_extra9() {
    use base::{ActScope, ActionConf};
    assert_eq!(<HacdInscPush as ActionConf>::SCOPE, ActScope::TOP);
    assert_eq!(<HacdInscClean as ActionConf>::SCOPE, ActScope::TOP);
    assert_eq!(<HacdInscEdit as ActionConf>::SCOPE, ActScope::CALL);
    assert_eq!(<HacdInscMove as ActionConf>::SCOPE, ActScope::AST);
    assert_eq!(<HacdInscDrop as ActionConf>::SCOPE, ActScope::TOP);
    for tx_min in [
        HacdInscPush::MIN_TX_TYPE,
        HacdInscClean::MIN_TX_TYPE,
        HacdInscEdit::MIN_TX_TYPE,
        HacdInscMove::MIN_TX_TYPE,
        HacdInscDrop::MIN_TX_TYPE,
    ] {
        assert_eq!(tx_min, 2);
    }
    assert!(push(WireAmount::default()).extra9());
    assert!(HacdInscClean::default().extra9());
    assert!(HacdInscEdit::default().extra9());
    assert!(HacdInscMove::default().extra9());
    assert!(HacdInscDrop::default().extra9());
}

/// HacdInscPush.protocol_cost keeps a NON-CANONICAL semantic zero on
/// re-encode (fixtures-locked bytes): decode accepts the raw image,
/// reports it non-canonical, and re-encoding reproduces the original
/// bytes — the historical-hash preservation property (spec §3).
#[test]
fn push_preserves_non_canonical_wire_amount() {
    for hex_case in [
        fixtures::wire_amount::WIRE_AMOUNT_SEMANTIC_ZERO_UNIT_ONLY_HEX,
        fixtures::wire_amount::WIRE_AMOUNT_SEMANTIC_ZERO_PADDED_MANTISSA_HEX,
        "000100",
        "00ff00",
        fixtures::wire_amount::WIRE_AMOUNT_CANONICAL_ONE_HAC_HEX,
    ] {
        let raw = fixtures::hex_decode(hex_case);
        let declared = fixtures::wire_amount::amount_wire_declared_len(hex_case).unwrap();
        // Build the push image piecewise: kind, diamonds, the RAW fee
        // image, then the engraved pair.
        let mut bytes = Vec::new();
        bytes.extend_from_slice(&32u16.to_be_bytes());
        Encode::encode_to(&two_names(), &mut bytes);
        bytes.extend_from_slice(&raw);
        Encode::encode_to(&Uint1::from(1), &mut bytes);
        Encode::encode_to(&content(b"hello"), &mut bytes);

        let (decoded, used) = HacdInscPush::decode(&bytes, crate::test_policy().context()).unwrap();
        assert_eq!(used, bytes.len());
        assert_eq!(
            decoded.protocol_cost.wire(),
            &raw[..declared],
            "case {hex_case}"
        );
        if hex_case == fixtures::wire_amount::WIRE_AMOUNT_CANONICAL_ONE_HAC_HEX {
            assert!(decoded.protocol_cost.is_canonical_wire());
        } else {
            assert!(
                !decoded.protocol_cost.is_canonical_wire(),
                "semantic zero case {hex_case} must be flagged non-canonical"
            );
            assert!(decoded.protocol_cost.is_zero(), "still semantically zero");
        }
        assert_eq!(decoded.encode(), bytes, "re-encode preserves the raw wire");
    }
}

#[test]
fn push_rejects_invalid_and_truncated_protocol_costs() {
    use fixtures::wire_amount::*;

    let mut prefix = 32u16.to_be_bytes().to_vec();
    two_names().encode_to(&mut prefix);
    for hex in ["00", "0001", "00ff"] {
        let mut bytes = prefix.clone();
        bytes.extend(fixtures::hex_decode(hex));
        assert!(
            HacdInscPush::decode(&bytes, crate::test_policy().context()).is_err(),
            "fee {hex}"
        );
        assert!(
            CanonicalHacdInscPush::decode(&bytes, crate::test_policy().context()).is_err(),
            "fee {hex}"
        );
    }
    for hex in [
        WIRE_AMOUNT_REJECT_LEADING_ZERO_HEX,
        WIRE_AMOUNT_REJECT_MULTIBYTE_ALL_ZERO_HEX,
        WIRE_AMOUNT_REJECT_DIST_MIN_HEX,
    ] {
        let mut bytes = prefix.clone();
        bytes.extend(fixtures::hex_decode(hex));
        Uint1::from(1).encode_to(&mut bytes);
        content(b"hello").encode_to(&mut bytes);
        assert!(
            HacdInscPush::decode(&bytes, crate::test_policy().context()).is_err(),
            "fee {hex}"
        );
        assert!(
            CanonicalHacdInscPush::decode(&bytes, crate::test_policy().context()).is_err(),
            "fee {hex}"
        );
    }
}

/// The push semantic-zero wire also round-trips through the JSON
/// layer at the Amount level (JSON carries the semantic value, wire
/// carries the raw image).
#[test]
fn push_json_roundtrip_and_description() {
    let push = push(WireAmount::from_amount(Amount::mei(3)));
    let json = {
        let mut out = field::Json::new();
        base::ActionDescribe::to_json(&push, &mut out);
        out.into_string()
    };
    assert!(json.starts_with("{\"kind\":32,\"diamonds\":"), "got {json}");
    assert_eq!(
        HacdInscPush::from_json(&json, 0, crate::test_policy().context()).unwrap(),
        push
    );
    let named = json.replacen("\"kind\":32", "\"kind\":\"hacd_insc_push\"", 1);
    assert_eq!(
        HacdInscPush::from_json(&named, 0, crate::test_policy().context()).unwrap(),
        push
    );

    let desc = push.description();
    assert!(
        desc.starts_with("Append inscription type 1 \"hello\" to 2 HACD"),
        "got {desc}"
    );
    assert!(desc.contains("; pay 3 HAC protocol fee"), "got {desc}");
    let free = HacdInscClean {
        diamonds: two_names(),
        protocol_cost: Amount::zero(),
    };
    assert!(
        free.description().ends_with("(WTYUIA,HYXYHY)"),
        "got {}",
        free.description()
    );
}

/// The check helpers: cost size cap, content rules, index bound.
#[test]
fn check_helpers() {
    assert!(check_protocol_cost(&Amount::mei(1)).is_ok());
    assert!(check_protocol_cost(&Amount::zero()).is_ok());
    // A mantissa that cannot normalize into a short image (unit
    // cannot rise: mantissa not divisible by 10) needs 3 mantissa
    // bytes => 5-byte encoding > the 4-byte cap.
    assert!(
        check_protocol_cost(&Amount::coin_u128(1_000_003, 232)).is_err(),
        "4+ byte mantissa rejected"
    );
    assert!(
        check_inscription_content(1, &content(b"")).is_err(),
        "empty content"
    );
    assert!(
        check_inscription_content(1, &content(&[0u8; 65])).is_err(),
        "over cap"
    );
    assert!(check_inscription_content(1, &content(b"ok")).is_ok());
    assert!(
        check_inscription_content(1, &content(&[0xff])).is_err(),
        "readable types only"
    );
    assert!(
        check_inscription_content(101, &content(&[0xff])).is_ok(),
        "non-readable type free"
    );
    assert!(check_inscription_index_max(199).is_ok());
    assert!(check_inscription_index_max(200).is_err());
}
