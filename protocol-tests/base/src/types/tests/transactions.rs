use super::*;

// ---- golden vectors (spec 7.1 / old std_tx_golden_vectors) -----------

/// The locked type-1/2/3 vectors: typed construction, wire bytes, both
/// hash mirrors, the sign digest rule, the signed roundtrip and the
/// real ECDSA verification.
#[test]
fn std_tx_golden_vectors_typed_roundtrip_and_hashes() {
    let acc = Account::create_by("123456").expect("fixture account");
    let main = Address::from(*acc.address());
    assert_eq!(hex_encode(main.as_bytes()), fx_tx::STD_TX_MAIN_ADDRESS_HEX);
    assert_eq!(
        hex_encode(&acc.public_key().serialize_compressed()),
        fx_tx::STD_TX_PUBLIC_KEY_HEX
    );
    let fee = Amount::from("1:244").expect("fixture fee");
    let act = TransferToAction::new(main, Amount::from("1:244").expect("action amount"));

    // The hand-implemented action must be byte-identical to the locked
    // payload (kind prefix + 21-byte address + Amount) and must decode
    // back to the same typed value.
    assert_eq!(hex_encode(&act.encode()), fx_tx::STD_TX_ACTION_PAYLOAD_HEX);
    let (back, used) = TransferToAction::decode(
        &hex_decode(fx_tx::STD_TX_ACTION_PAYLOAD_HEX),
        chain_policy::ChainPolicy::from_bits(1, chain_policy::Signer::Version(0))
            .unwrap()
            .context(),
    )
    .unwrap();
    assert_eq!(used, 26);
    assert_eq!(back, act);

    for v in fx_tx::STD_TX_VECTORS {
        // Typed construction of the unsigned transaction (wire per
        // spec 5.1: ty Uint1, ts Uint5, addrlist, fee, Uint2-count
        // kind-prefixed actions, SignW2, gas_max Uint1, ano_mark F1).
        let mut b = TxBuilder::<TestAction, TestPreludeTx>::standard_by(
            v.tx_type,
            main,
            fee.clone(),
            fx_tx::STD_TX_TIMESTAMP,
        )
        .expect("standard tx build");
        if v.tx_type == TX_TYPE_3 {
            b.set_gas_max(fx_tx::STD_TX_TYPE3_GAS_MAX).expect("gas_max");
        }
        b.push_action(TestAction::Transfer(act.clone()))
            .expect("push action");
        let tx = b.build();

        // Wire == locked unsigned bytes.
        assert_eq!(
            hex_encode(&tx.encode()),
            v.unsigned_hex,
            "{} unsigned",
            v.name
        );
        // Both hash mirrors (spec 7.1).
        assert_eq!(hex_encode(tx.id().as_ref()), v.id_hex, "{} id", v.name);
        assert_eq!(
            hex_encode(tx.hash().as_ref()),
            v.hash_hex,
            "{} hash",
            v.name
        );
        // Main signer digest rule (spec 7.2 / old sign_hash_for).
        assert_eq!(
            hex_encode(sign_hash_for(&tx, &main).as_ref()),
            v.main_sign_digest_hex,
            "{} sign digest",
            v.name
        );

        // Signing through the builder reproduces the locked signed
        // bytes byte for byte (fill_sign_account digest rule included).
        let mut sb = TxBuilder::from_transaction(tx.clone());
        sb.fill_sign_account(&acc, &crate::test_policy())
            .expect("fill sign");
        let signed = sb.build();
        assert_eq!(
            hex_encode(&signed.encode()),
            v.signed_hex,
            "{} signed",
            v.name
        );

        // Decode the signed bytes: re-encode identity, and the hashes
        // computed once at TxRef construction match the mirrors
        // (spec 7.5). The attached fixture signature verifies with real
        // ECDSA over the canonical digest.
        let r = TxRef::<TestAction, TestPreludeTx>::decode(
            sys::Bytes::from_vec(hex_decode(v.signed_hex)),
            crate::test_policy().context(),
        )
        .expect("signed decode");
        assert_eq!(hex_encode(r.bytes().as_ref()), v.signed_hex);
        assert_eq!(hex_encode(r.id().as_ref()), v.id_hex);
        assert_eq!(hex_encode(r.hash().as_ref()), v.hash_hex);
        r.tx()
            .verify_signature(&crate::test_policy())
            .expect("signature verify");

        // Truncated input must not decode; trailing bytes are rejected
        // (exact consumption).
        let short = hex_decode(v.signed_hex);
        let mut cut = short.clone();
        cut.pop();
        assert!(TxRef::<TestAction, TestPreludeTx>::decode(
            sys::Bytes::from_vec(cut),
            crate::test_policy().context()
        )
        .is_err());
        let mut long = short.clone();
        long.push(0xFF);
        assert!(TxRef::<TestAction, TestPreludeTx>::decode(
            sys::Bytes::from_vec(long),
            crate::test_policy().context()
        )
        .is_err());
    }
}

#[test]
fn truncated_transaction_rejects_untrusted_action_count() {
    let bytes = hex_decode(fx_tx::STD_TX_VECTORS[1].signed_hex);
    let policy_snapshot =
        chain_policy::ChainPolicy::from_bits(1, chain_policy::Signer::Version(0)).unwrap();
    let mut reader = field::Reader::new(&bytes, policy_snapshot.context());
    let _: field::Uint1 = reader.read().unwrap();
    let _: Timestamp = reader.read().unwrap();
    let _: field::AddrOrList = reader.read().unwrap();
    let _: Amount = reader.read().unwrap();
    let mut malformed = bytes[..reader.used()].to_vec();
    malformed.extend_from_slice(&u16::MAX.to_be_bytes());
    assert!(TxRef::<TestAction, TestPreludeTx>::decode(
        sys::Bytes::from_vec(malformed),
        crate::test_policy().context()
    )
    .is_err());
}
