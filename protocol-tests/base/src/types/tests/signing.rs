use super::*;

/// Type-1/2 req_sign: main first, action targets resolved against the
/// address table keeping only privkey addresses, insertion-order dedup
/// (old req_sign_for; a SCRIPTMH target cannot sign).
#[test]
fn legacy_req_sign_filters_privkey_and_dedups() {
    let acc = Account::create_by_secret_key_value([9u8; 32]).unwrap();
    let main = Address::from(*acc.address());
    let other = Account::create_by_secret_key_value([10u8; 32]).unwrap();
    let other_addr = Address::from(*other.address());
    let scriptmh = scriptmh_addr(7);

    let addrlist = AddrOrList::from_list(vec![main, scriptmh, other_addr]).expect("addrlist");
    let mut b =
        TxBuilder::<TestAction, TestPreludeTx>::standard(TX_TYPE_1, main, Amount::mei(1)).unwrap();
    b.set_addrlist(addrlist.clone()).unwrap();
    // Targets: scriptmh (dropped), other twice (deduped), main again
    // (deduped against the head), one out-of-range ptr later.
    b.push_action(TestAction::ReqSign(ReqSignAction {
        targets: vec![
            field::AddrOrPtr::Addr(scriptmh),
            field::AddrOrPtr::Addr(other_addr),
            field::AddrOrPtr::Ptr(2),
            field::AddrOrPtr::Addr(main),
        ],
        extra9: false,
    }))
    .unwrap();
    let tx = b.build();
    assert_eq!(
        tx.req_sign(&crate::test_policy()).expect("req_sign"),
        vec![main, other_addr]
    );

    // Ptr(5) is out of the 3-entry table and errors.
    let mut bad =
        TxBuilder::<TestAction, TestPreludeTx>::standard(TX_TYPE_1, main, Amount::mei(1)).unwrap();
    bad.set_addrlist(addrlist).unwrap();
    bad.push_action(TestAction::ReqSign(ReqSignAction {
        targets: vec![field::AddrOrPtr::Ptr(5)],
        extra9: false,
    }))
    .unwrap();
    assert!(bad.build().req_sign(&crate::test_policy()).is_err());
}

/// Type-1/2 signature verification: every required signer must answer
/// its canonical digest; the tx verifies only when all do.
#[test]
fn legacy_verify_requires_all_required_signers() {
    let acc_main = Account::create_by_secret_key_value([21u8; 32]).unwrap();
    let acc_b = Account::create_by_secret_key_value([22u8; 32]).unwrap();
    let main = Address::from(*acc_main.address());
    let b_addr = Address::from(*acc_b.address());

    let mut b =
        TxBuilder::<TestAction, TestPreludeTx>::standard(TX_TYPE_1, main, Amount::mei(1)).unwrap();
    b.set_addrlist(AddrOrList::from_list(vec![main, b_addr]).unwrap())
        .unwrap();
    b.push_action(TestAction::ReqSign(ReqSignAction {
        targets: vec![field::AddrOrPtr::Addr(b_addr)],
        extra9: false,
    }))
    .unwrap();
    let tx = b.build();

    // Main signature alone is not enough (b is required too).
    let mut sb = TxBuilder::from_transaction(tx.clone());
    sb.fill_sign_account(&acc_main, &crate::test_policy())
        .unwrap();
    let partial = sb.finalize(crate::test_policy().context()).unwrap();
    assert!(
        partial
            .tx()
            .verify_signature(&crate::test_policy())
            .is_err(),
        "missing b signature"
    );
    assert_eq!(
        partial.tx().req_sign(&crate::test_policy()).unwrap(),
        vec![main, b_addr]
    );

    // Adding b's signature over ITS digest (id() — non-main, type 1)
    // completes verification.
    let b_sign = Sign::create_by(&acc_b, &sign_hash_for(&tx, &b_addr));
    let mut sb = TxBuilder::from_transaction(partial.tx().clone());
    sb.push_sign_checked(b_sign.clone(), &crate::test_policy())
        .expect("b signature accepted");
    let full = sb.finalize(crate::test_policy().context()).unwrap();
    full.tx()
        .verify_signature(&crate::test_policy())
        .expect("all required signed");
    assert_eq!(full.tx().signs().len(), 2);

    // A wrong-digest signature is rejected by the checked push (b of a
    // type-1 tx must sign id()).
    let wrong = Sign::create_by(&acc_b, &tx.hash());
    let mut sb = TxBuilder::from_transaction(tx.clone());
    assert!(sb.push_sign_checked(wrong, &crate::test_policy()).is_err());
}

/// Duplicate public key in SignW2: the later signature replaces the
/// earlier one (spec 7.2).
#[test]
fn duplicate_pubkey_later_replaces_earlier() {
    let acc_main = Account::create_by_secret_key_value([31u8; 32]).unwrap();
    let acc_b = Account::create_by_secret_key_value([32u8; 32]).unwrap();
    let main = Address::from(*acc_main.address());
    let b_addr = Address::from(*acc_b.address());

    let mut b =
        TxBuilder::<TestAction, TestPreludeTx>::standard(TX_TYPE_1, main, Amount::mei(1)).unwrap();
    b.set_addrlist(AddrOrList::from_list(vec![main, b_addr]).unwrap())
        .unwrap();
    b.push_action(TestAction::ReqSign(ReqSignAction {
        targets: vec![field::AddrOrPtr::Addr(b_addr)],
        extra9: false,
    }))
    .unwrap();
    let tx = b.build();

    let mut sb = TxBuilder::from_transaction(tx.clone());
    sb.fill_sign_account(&acc_main, &crate::test_policy())
        .unwrap();
    // First a WRONG b signature, then the right one replaces it in
    // place (same pubkey slot, list length stays 2).
    sb.push_sign(Sign::create_by(&acc_b, &tx.hash()), &crate::test_policy())
        .unwrap();
    let mid = sb.build();
    assert_eq!(mid.signs().len(), 2, "replacement, not append");
    let mut sb = TxBuilder::from_transaction(mid);
    sb.push_sign(
        Sign::create_by(&acc_b, &sign_hash_for(&tx, &b_addr)),
        &crate::test_policy(),
    )
    .unwrap();
    let signed = sb.finalize(crate::test_policy().context()).unwrap();
    assert_eq!(signed.tx().signs().len(), 2);
    signed
        .tx()
        .verify_signature(&crate::test_policy())
        .expect("replaced signature verifies");
}

/// Type-3 deterministic signer set: intrinsic skips the 0x0414 kind,
/// extras join through extra_signers, overlap is an error, and the
/// exact-match verification holds with real signatures (digests per
/// the type-3 rule; main signs hash()). Duplicate signers are
/// rejected by patching the wire and re-decoding (fields are private;
/// decode applies no signature rules, verification does).
#[test]
fn type3_deterministic_set_exact_verification() {
    let acc_main = Account::create_by_secret_key_value([1u8; 32]).unwrap();
    let acc_b = Account::create_by_secret_key_value([2u8; 32]).unwrap();
    let acc_c = Account::create_by_secret_key_value([3u8; 32]).unwrap();
    let main = Address::from(*acc_main.address());
    let b_addr = Address::from(*acc_b.address());
    let c_addr = Address::from(*acc_c.address());

    let build = || -> Transaction<TestAction, TestPreludeTx> {
        let mut b =
            TxBuilder::<TestAction, TestPreludeTx>::standard(TX_TYPE_3, main, Amount::mei(1))
                .unwrap();
        b.set_addrlist(AddrOrList::from_list(vec![main, b_addr, c_addr]).unwrap())
            .unwrap();
        // Intrinsic: b via a 0x0901 action target.
        b.push_action(TestAction::ReqSign(ReqSignAction {
            targets: vec![field::AddrOrPtr::Addr(b_addr)],
            extra9: false,
        }))
        .unwrap();
        // Extras: c via the RequiredSigners guard (0x0414).
        b.push_action(TestAction::Signers(RequiredSignersAction {
            signers: vec![c_addr],
        }))
        .unwrap();
        b.build()
    };
    let tx = build();

    // Intrinsic skips the 0x0414 kind: [main, b] only.
    let std = match &tx {
        Transaction::Standard(s) => s.clone(),
        Transaction::Prelude(_) => unreachable!(),
    };
    assert_eq!(
        std.intrinsic_req_sign(&crate::test_policy()).unwrap(),
        vec![main, b_addr]
    );
    // Full D (sorted): [b, c, main].
    let d = std
        .deterministic_signers_vec(&crate::test_policy())
        .unwrap();
    let mut want = vec![main, b_addr, c_addr];
    sort_addresses(&mut want);
    assert_eq!(d, want);

    // Overlap: RequiredSigners declaring an intrinsic signer errors.
    let mut overlap =
        TxBuilder::<TestAction, TestPreludeTx>::standard(TX_TYPE_3, main, Amount::mei(1)).unwrap();
    overlap
        .push_action(TestAction::ReqSign(ReqSignAction {
            targets: vec![field::AddrOrPtr::Addr(b_addr)],
            extra9: false,
        }))
        .unwrap();
    overlap
        .push_action(TestAction::Signers(RequiredSignersAction {
            signers: vec![b_addr],
        }))
        .unwrap();
    let overlap_tx = overlap.build();
    match &overlap_tx {
        Transaction::Standard(s) => {
            assert!(s.deterministic_signers(&crate::test_policy()).is_err())
        }
        Transaction::Prelude(_) => unreachable!(),
    }

    // Sign all three with the type-3 digest rule: exact verify passes.
    let signs = vec![
        Sign::create_by(&acc_main, &sign_hash_for(&tx, &main)),
        Sign::create_by(&acc_b, &sign_hash_for(&tx, &b_addr)),
        Sign::create_by(&acc_c, &sign_hash_for(&tx, &c_addr)),
    ];
    let mut sb = TxBuilder::from_transaction(tx.clone());
    for s in signs {
        sb.push_sign(s, &crate::test_policy()).unwrap();
    }
    let r = sb.finalize(crate::test_policy().context()).unwrap();
    r.tx()
        .verify_signature(&crate::test_policy())
        .expect("exact match verifies");

    // Signer cap: D of 3 exceeds a cap of 2, passes at 3.
    assert!(std.validate_signer_limit(2, &crate::test_policy()).is_err());
    std.validate_signer_limit(3, &crate::test_policy())
        .expect("cap ok");

    // Missing signer: sign-list length != |D|.
    let mut sb = TxBuilder::from_transaction(tx.clone());
    sb.push_sign(
        Sign::create_by(&acc_main, &sign_hash_for(&tx, &main)),
        &crate::test_policy(),
    )
    .unwrap();
    sb.push_sign(
        Sign::create_by(&acc_b, &sign_hash_for(&tx, &b_addr)),
        &crate::test_policy(),
    )
    .unwrap();
    let short = sb.finalize(crate::test_policy().context()).unwrap();
    assert!(
        short.tx().verify_signature(&crate::test_policy()).is_err(),
        "2 signs vs D of 3"
    );

    // Wrong main digest: main of a type-3 tx must sign hash().
    let mut sb = TxBuilder::from_transaction(tx.clone());
    sb.push_sign(Sign::create_by(&acc_main, &tx.id()), &crate::test_policy())
        .unwrap();
    sb.push_sign(
        Sign::create_by(&acc_b, &sign_hash_for(&tx, &b_addr)),
        &crate::test_policy(),
    )
    .unwrap();
    sb.push_sign(
        Sign::create_by(&acc_c, &sign_hash_for(&tx, &c_addr)),
        &crate::test_policy(),
    )
    .unwrap();
    let wrong_digest = sb.finalize(crate::test_policy().context()).unwrap();
    assert!(wrong_digest
        .tx()
        .verify_signature(&crate::test_policy())
        .is_err());

    // Duplicate signer: patch the third sign item's pubkey (33 bytes)
    // with the second's on the wire, decode, then verification must
    // reject the duplicate.
    let mut wire = r.bytes().into_vec();
    let signs_start = wire.len() - 2 - 3 * 97 - 2; // signs, gas_max, ano_mark
    assert_eq!(
        &wire[signs_start..signs_start + 2],
        &[0u8, 3],
        "sign count prefix"
    );
    let item = |i: usize| signs_start + 2 + 97 * i;
    assert_eq!(
        &wire[item(0)..item(0) + 33],
        acc_main.public_key().serialize_compressed().as_slice(),
        "item 0 is the main pubkey"
    );
    let (src, dst) = (item(1), item(2));
    let pubkey: [u8; 33] = wire[src..src + 33].try_into().expect("pubkey");
    wire[dst..dst + 33].copy_from_slice(&pubkey);
    let dup = TxRef::<TestAction, TestPreludeTx>::decode(
        sys::Bytes::from_vec(wire),
        crate::test_policy().context(),
    )
    .expect("decode accepts the raw bytes");
    let err = dup
        .tx()
        .verify_signature(&crate::test_policy())
        .expect_err("duplicate signer");
    assert!(err.msg.contains("duplicate"), "got {}", err.msg);
}
