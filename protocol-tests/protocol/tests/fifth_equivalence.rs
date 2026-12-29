//! Execution and codec compatibility for repeated validation of transfer inputs.
use base::ActionDescribe;
use field::{Decode, DiamondName, DiamondNameListMax200 as Batch, Encode, FromJSON};
use protocol::{TransferHacdFrom, TransferHacdFromTo, TransferHacdTo};

#[cfg(feature = "execute")]
#[path = "fifth/dispatch.rs"]
mod dispatch;
#[path = "fifth/transfers.rs"]
mod transfers;

fn name(mut i: usize) -> DiamondName {
    let mut bytes = [0; 6];
    for b in &mut bytes {
        *b = b"WTYUIAHXVMEKBSZN"[i % 16];
        i /= 16;
    }
    DiamondName::from(bytes)
}

// The old action validator called check() once more after field decoding.
fn list_codec<A: ActionDescribe>(prefix: &[u8], kind: u16) {
    let mut cases = vec![vec![], vec![0], vec![2], vec![1, 0, 1]];
    for count in [1, 2, 3, 200, 201, 255] {
        let mut bytes = vec![count];
        for i in 0..count {
            name(i as usize).encode_to(&mut bytes);
        }
        cases.push(bytes.clone());
        if count > 1 {
            bytes[7..13].copy_from_slice(name(0).as_ref());
            cases.push(bytes.clone());
        }
        bytes[1] = 0xff;
        cases.push(bytes);
    }
    for bytes in cases {
        let mut raw = prefix.to_vec();
        raw.extend_from_slice(&bytes);
        raw.push(0xFF);
        // A truncated list can consume the sentinel, so compare that case too.
        for input in [&raw[..raw.len() - 1], raw.as_slice()] {
            let expected = Batch::decode(&input[prefix.len()..], ()).and_then(|(v, n)| {
                v.check()?;
                Ok(([prefix, &v.encode()].concat(), prefix.len() + n))
            });
            let actual = A::decode(
                input,
                chain_policy::ChainPolicy::from_bits(
                    fixtures::ADDRESS_VERSIONS,
                    chain_policy::Signer::ReservedLow32(0),
                )
                .unwrap()
                .context(),
            )
            .map(|(v, n)| (v.encode(), n));
            assert_eq!(actual, expected, "kind {kind} input {input:?}");
        }
    }
    for json in [
        r#""WTYUIA""#,
        r#"["WTYUIA","WTYUIH"]"#,
        r#"[]"#,
        r#""WTYUIA,WTYUIA""#,
        r#"["WTYUIA","WTYUIA"]"#,
        r#"["xxxxxx"]"#,
        r#"["WTYUIA",0]"#,
    ] {
        let text = format!(r#"{{"kind":{kind},"from":0,"to":0,"diamonds":{json}}}"#);
        let mut names = Batch::default();
        let expected = names.from_json(json, ()).and_then(|_| {
            names.check()?;
            Ok([prefix, &names.encode()].concat())
        });
        assert_eq!(
            A::from_json(
                &text,
                0,
                chain_policy::ChainPolicy::from_bits(
                    fixtures::ADDRESS_VERSIONS,
                    chain_policy::Signer::ReservedLow32(0)
                )
                .unwrap()
                .context()
            )
            .map(|a| a.encode()),
            expected,
            "{text}"
        );
    }
}

#[test]
fn diamond_action_wire_and_json_keep_list_validation() {
    list_codec::<TransferHacdFromTo>(&[0, 6, 20, 20], 6);
    list_codec::<TransferHacdTo>(&[0, 7, 20], 7);
    list_codec::<TransferHacdFrom>(&[0, 8, 20], 8);
}
