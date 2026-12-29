use super::*;
use base::ActionDescribe as _;
use field::{Amount, Decode, Encode};

fn addr(n: u8) -> Address {
    let mut bytes = [0u8; 21];
    bytes[0] = 0;
    bytes[20] = n;
    Address::from(bytes)
}

fn open(id_byte: u8) -> ChannelOpen {
    ChannelOpen::new(
        ChannelId::from([id_byte; 16]),
        AddrHac {
            address: addr(1),
            amount: Amount::mei(500),
        },
        AddrHac {
            address: addr(2),
            amount: Amount::zero(),
        },
    )
}

/// Wire: u16 BE kind prefix, then id, then the two address‖amount
/// bills; decode validates the kind and consumes exactly the buffer.
#[test]
fn open_wire_is_kind_then_id_then_two_bills() {
    let act = open(1);
    let bytes = Encode::encode(&act);
    assert_eq!(act.size(), bytes.len());
    assert_eq!(&bytes[..2], &[0u8, 2], "u16 BE kind prefix");
    assert_eq!(&bytes[2..18], &[1u8; 16]);
    assert_eq!(&bytes[18..39], addr(1).as_bytes());
    assert_eq!(
        &bytes[39..],
        &[
            Amount::mei(500).encode().as_slice(),
            addr(2).as_bytes(),
            Amount::zero().encode().as_slice()
        ]
        .concat()
    );
    let (back, used) = ChannelOpen::decode(&bytes, crate::test_policy().context()).unwrap();
    assert_eq!(used, bytes.len());
    assert_eq!(back, act);
    assert_eq!(ChannelOpen::KIND, 2);
    assert_eq!(ChannelOpen::MIN_TX_TYPE, 2);
    assert_eq!(<ChannelOpen as base::ActionWire>::NAME, "channel_open");
    assert_eq!(
        <ChannelOpen as base::ActionConf>::SCOPE,
        base::ActScope::TOP
    );

    let close = ChannelClose::new(ChannelId::from([3u8; 16]));
    let cb = Encode::encode(&close);
    assert_eq!(&cb[..2], &[0u8, 3]);
    assert_eq!(&cb[2..], &[3u8; 16]);
    let (close_back, used) = ChannelClose::decode(&cb, crate::test_policy().context()).unwrap();
    assert_eq!(used, cb.len());
    assert_eq!(close_back, close);
    assert_eq!(ChannelClose::MIN_TX_TYPE, 2);
}

/// Wrong kind rejected by decode; trailing bytes are reported as
/// UNCONSUMED (the action codec returns the consumed length; exact
/// consumption is the tx/Ref layer's rule, spec 9.1).
#[test]
fn decode_validates_kind_and_length() {
    let mut bytes = Encode::encode(&open(2));
    bytes[1] = 9;
    assert!(ChannelOpen::decode(&bytes, crate::test_policy().context()).is_err());

    let mut extra = Encode::encode(&open(2));
    extra.push(0);
    let (_, used) = ChannelOpen::decode(&extra, crate::test_policy().context()).unwrap();
    assert_eq!(used, extra.len() - 1, "the extra byte stays unconsumed");

    let mut cb = Encode::encode(&ChannelClose::new(ChannelId::from([4u8; 16])));
    cb.push(7);
    let (_, used) = ChannelClose::decode(&cb, crate::test_policy().context()).unwrap();
    assert_eq!(used, cb.len() - 1);
}

/// req_sign: both bill addresses, in field order.
#[test]
fn open_req_sign_is_both_bills() {
    let act = open(5);
    let signers = <ChannelOpen as base::ActionConf>::req_sign(&act, &[]).unwrap();
    assert_eq!(signers, vec![addr(1), addr(2)]);
    // ChannelClose declares no EXTRA signers: its stored bills sign,
    // and the executor checks them from the record at execute time.
    assert!(<ChannelClose as base::ActionConf>::req_sign(
        &ChannelClose::new(ChannelId::from([6u8; 16])),
        &[]
    )
    .unwrap()
    .is_empty());
}

/// JSON: kind as a number or the quoted NAME, roundtrip both ways.
#[test]
fn json_roundtrip_accepts_number_and_name_kind() {
    let act = open(7);
    let json = {
        let mut out = field::Json::new();
        base::ActionDescribe::to_json(&act, &mut out);
        out.into_string()
    };
    assert!(
        json.starts_with("{\"kind\":2,\"channel_id\":"),
        "got {json}"
    );
    let back = ChannelOpen::from_json(&json, 0, crate::test_policy().context()).unwrap();
    assert_eq!(back, act);

    let named = json.replacen("\"kind\":2", "\"kind\":\"channel_open\"", 1);
    assert_eq!(
        ChannelOpen::from_json(&named, 0, crate::test_policy().context()).unwrap(),
        act
    );

    let close = ChannelClose::new(ChannelId::from([8u8; 16]));
    let cjson = {
        let mut out = field::Json::new();
        base::ActionDescribe::to_json(&close, &mut out);
        out.into_string()
    };
    assert_eq!(
        ChannelClose::from_json(&cjson, 0, crate::test_policy().context()).unwrap(),
        close
    );
    // kind mismatch is an error.
    let wrong = cjson.replacen("\"kind\":3", "\"kind\":2", 1);
    assert!(ChannelClose::from_json(&wrong, 0, crate::test_policy().context()).is_err());
    // Missing field is an error (strict), unknown fields are skipped.
    let no_id = "{\"kind\":3}";
    assert!(ChannelClose::from_json(&no_id, 0, crate::test_policy().context()).is_err());
    let extra_field = format!(
        "{{\"bogus\":1,\"channel_id\":\"0x{}\",\"kind\":3}}",
        "08".repeat(16)
    );
    assert_eq!(
        ChannelClose::from_json(&extra_field, 0, crate::test_policy().context()).unwrap(),
        close
    );
}

#[cfg(feature = "execute")]
mod exec_tests;
