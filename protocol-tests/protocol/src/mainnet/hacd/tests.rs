use super::*;
use crate::mainnet::consts::HACD_BURN_AFTER;
use base::ActionDescribe as _;
use field::{Decode, Encode};

fn addr(n: u8) -> Address {
    let mut bytes = [0u8; 21];
    bytes[0] = 1;
    bytes[20] = n;
    Address::from(bytes)
}

fn sample(number: u32, message: Hash) -> HacdMint {
    let mut mint = HacdMint::with(
        DiamondName::from_readable("WTYUIA").unwrap(),
        DiamondNumber::from(number),
    );
    mint.d.prev_hash = Hash::from([1u8; 32]);
    mint.d.nonce = Fixed8::from([2u8; 8]);
    mint.d.address = addr(3);
    mint.d.custom_message = message;
    mint
}

/// The custom-message gate: numbers at/below the boundary omit the
/// hash on the wire and decode as zero; numbers above carry it and
/// re-encode byte-identically. Boundary exercised at the exact const.
#[test]
fn hacd_mint_wire_roundtrip_gates_custom_message() {
    let below = sample(HACD_CUSTOM_MESSAGE_AFTER, Hash::from([9u8; 32]));
    assert_eq!(Encode::size(&below), below.encode().len());
    let wire = below.encode();
    assert_eq!(&wire[..2], &[0u8, 4], "u16 BE kind prefix");
    let (decoded, used) = HacdMint::decode(&wire, crate::test_policy().context()).unwrap();
    assert_eq!(used, wire.len());
    assert_eq!(
        decoded.d.custom_message,
        Hash::default(),
        "below gate: zero message"
    );
    assert_eq!(decoded.encode(), wire, "re-encode drops the omitted field");

    let above = sample(HACD_CUSTOM_MESSAGE_AFTER + 1, Hash::from([9u8; 32]));
    assert_eq!(Encode::size(&above), above.encode().len());
    let wire = above.encode();
    let (decoded, used) = HacdMint::decode(&wire, crate::test_policy().context()).unwrap();
    assert_eq!(used, wire.len());
    assert_eq!(decoded.encode(), wire);
    assert_eq!(decoded.d.custom_message, Hash::from([9u8; 32]));

    // A SET message below the gate is dropped by the wire image —
    // consistent with the old encoder (the field is simply absent).
    let dropped = sample(1, Hash::from([5u8; 32]));
    assert!(!dropped.encode().windows(32).any(|w| w == [5u8; 32]));
}

/// Wrong kind rejected; trailing bytes stay unconsumed (spec 9.1 puts
/// the exact-consume rule at the tx/Ref layer).
#[test]
fn hacd_mint_decode_validates() {
    let mut wire = sample(HACD_CUSTOM_MESSAGE_AFTER + 1, Hash::from([9u8; 32])).encode();
    wire[1] = 1;
    assert!(HacdMint::decode(&wire, crate::test_policy().context()).is_err());

    let mut extra = sample(1, Hash::default()).encode();
    extra.push(0);
    let (_, used) = HacdMint::decode(&extra, crate::test_policy().context()).unwrap();
    assert_eq!(used, extra.len() - 1);
}

/// extra9 gate: at/below `HACD_BURN_AFTER` no, above yes.
#[test]
fn hacd_mint_extra9_gate() {
    let extra9 = |m: &HacdMint| <HacdMint as base::ActionConf>::extra9(m);
    assert!(!extra9(&sample(HACD_BURN_AFTER, Hash::default())));
    assert!(!extra9(&sample(
        HACD_BURN_AFTER.saturating_sub(1),
        Hash::default()
    )));
    assert!(extra9(&sample(HACD_BURN_AFTER + 1, Hash::default())));
}

/// JSON: `{"kind":4,"mint":{...}}`; kind by number or NAME; the nested
/// data object carries `custom_message` only above the gate; the
/// from_json(to_json(x)) roundtrip restores the same value.
#[test]
fn hacd_mint_json_roundtrip() {
    // Below the gate the message is NOT part of the value image, so
    // roundtrip below uses a zero message (a set message would be
    // dropped exactly like the wire drops it).
    for (number, message) in [
        (HACD_CUSTOM_MESSAGE_AFTER, Hash::default()),
        (HACD_CUSTOM_MESSAGE_AFTER + 1, Hash::from([7u8; 32])),
    ] {
        let act = sample(number, message);
        let json = {
            let mut out = field::Json::new();
            base::ActionDescribe::to_json(&act, &mut out);
            out.into_string()
        };
        let back = HacdMint::from_json(&json, 0, crate::test_policy().context()).unwrap();
        assert_eq!(back, act, "number {number}");
        let named = json.replacen("\"kind\":4", "\"kind\":\"hacd_mint\"", 1);
        assert_eq!(
            HacdMint::from_json(&named, 0, crate::test_policy().context()).unwrap(),
            act
        );
        if custom_message_present(DiamondNumber::from(number)) {
            assert!(json.contains("custom_message"), "above gate JSON: {json}");
        } else {
            assert!(!json.contains("custom_message"), "below gate JSON: {json}");
        }
    }
}

/// Description mentions the diamond and (above the gate) the message.
#[test]
fn hacd_mint_description() {
    let below = sample(HACD_CUSTOM_MESSAGE_AFTER, Hash::from([9u8; 32]));
    let d = below.description();
    assert!(d.starts_with("Mint HACD WTYUIA number"), "got {d}");
    assert!(!d.contains("custom message hash"));
    let above = sample(HACD_CUSTOM_MESSAGE_AFTER + 1, Hash::from([9u8; 32]));
    assert!(above.description().contains("with custom message hash"));
}
