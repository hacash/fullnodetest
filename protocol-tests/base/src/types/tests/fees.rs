use super::*;

/// WireAmount semantics: non-canonical semantic zeros are accepted ONLY
/// by the WireAmount codec (action payload fields such as
/// HacdInscPush.protocol_cost, batch 3); the tx fee field is a plain
/// `Amount` (spec 5.1) and rejects them. Canonical amounts flowing
/// through the tx fee path re-encode byte-identically.
#[test]
fn wire_amount_semantics_and_fee_wire_preservation() {
    // Accepted non-canonical semantic zeros: wire preserved verbatim.
    for case in [
        fx_wa::WIRE_AMOUNT_SEMANTIC_ZERO_UNIT_ONLY_HEX,
        fx_wa::WIRE_AMOUNT_SEMANTIC_ZERO_PADDED_MANTISSA_HEX,
    ] {
        let raw = hex_decode(case);
        let (wa, used) = field::WireAmount::decode(&raw, ()).expect(case);
        assert_eq!(used, raw.len(), "{} consumed length", case);
        assert_eq!(wa.wire(), &raw[..], "{} wire preserved", case);
        assert_eq!(wa.encode(), raw, "{} re-encode preserves bytes", case);
        assert_eq!(wa.amount(), &Amount::zero(), "{} semantic zero", case);
        assert!(!wa.is_canonical_wire(), "{} not canonical", case);
        // ... while the plain Amount decode (the tx fee path) rejects.
        assert!(
            Amount::decode(&raw, ()).is_err(),
            "{} must be rejected by the tx fee (Amount) path",
            case
        );
    }

    // Canonical zero and canonical one-HAC are plain amounts.
    let (zero, used) =
        field::WireAmount::decode(&hex_decode(fx_wa::WIRE_AMOUNT_CANONICAL_ZERO_HEX), ()).unwrap();
    assert_eq!(used, 2);
    assert!(zero.is_canonical_wire());
    let raw_one = hex_decode(fx_wa::WIRE_AMOUNT_CANONICAL_ONE_HAC_HEX);
    let (one, used) = field::WireAmount::decode(&raw_one, ()).unwrap();
    assert_eq!(used, 3);
    assert_eq!(one.amount(), &Amount::from("1:248").unwrap());

    // The rejected shapes fail in both decoders.
    for case in [
        fx_wa::WIRE_AMOUNT_REJECT_LEADING_ZERO_HEX,
        fx_wa::WIRE_AMOUNT_REJECT_MULTIBYTE_ALL_ZERO_HEX,
        fx_wa::WIRE_AMOUNT_REJECT_DIST_MIN_HEX,
    ] {
        let raw = hex_decode(case);
        assert!(field::WireAmount::decode(&raw, ()).is_err(), "{}", case);
        assert!(Amount::decode(&raw, ()).is_err(), "{}", case);
    }

    // Fee wire preservation through the tx path: build a type-2 tx with
    // the canonical fixture fee; the re-encoded fee section equals the
    // original wire bytes (offsets per the vector layout: ty 1 + ts 5 +
    // single addrlist 21 = fee at 27).
    let acc = Account::create_by_secret_key_value([11u8; 32]).unwrap();
    let main = Address::from(*acc.address());
    let (fee, used) = Amount::decode(&raw_one, ()).unwrap();
    assert_eq!(used, raw_one.len());
    let mut b =
        TxBuilder::<TestAction, TestPreludeTx>::standard_by(TX_TYPE_2, main, fee, 1_755_223_764)
            .unwrap();
    b.push_action(TestAction::Transfer(TransferToAction::new(
        main,
        Amount::mei(1),
    )))
    .unwrap();
    let wire = b.build().encode();
    assert_eq!(
        &wire[27..30],
        &raw_one[..],
        "fee bytes preserved in re-encode"
    );
}

/// Fee purity pricing (old test port): the u232 mempool view saturates
/// to `u64::MAX`, the consensus checked view errors past it, and the
/// nested-floor relation between the 232 and 238 views holds.
#[test]
fn fee_purity_u232_saturating_checked_and_238_relation() {
    let acc = Account::create_by_secret_key_value([3u8; 32]).unwrap();
    let main = Address::from(*acc.address());

    // Saturation: fee ~ u128::MAX/2 over a small billing size.
    let huge = Amount::coin_u128(u128::MAX / 2, UNIT_SHUO);
    let tx = StandardTx::<TestAction>::new(TX_TYPE_2, main, huge).unwrap();
    assert_eq!(tx.fee_purity(&crate::test_policy()), u64::MAX);
    assert_eq!(tx.fee_purity_in(UNIT_SHUO, &crate::test_policy()), u64::MAX);
    assert!(
        tx.fee_purity_checked(&crate::test_policy()).is_err(),
        "protocol-fee path must reject purity above u64::MAX"
    );

    // Moderate fee: exact u232 quotient plus the 238 nested-floor rule.
    let fee = Amount::coin_u128(123_456_789_000_555, UNIT_SHUO);
    let tx = StandardTx::<TestAction>::new(TX_TYPE_2, main, fee).unwrap();
    let size = tx
        .billing_size(&crate::test_policy())
        .expect("billing size") as u128;
    let p232 = tx.fee_purity_in(UNIT_SHUO, &crate::test_policy());
    assert_eq!(p232, (123_456_789_000_555 / size) as u64);
    assert!(p232 < u64::MAX);
    assert_eq!(
        tx.fee_purity_checked(&crate::test_policy())
            .expect("checked"),
        p232
    );
    let p238 = tx.fee_purity_in(field::UNIT_238, &crate::test_policy());
    assert!(
        (p238 as u128) * 1_000_000 <= p232 as u128
            && (p232 as u128) < (p238 as u128 + 1) * 1_000_000,
        "p232={p232} p238={p238}"
    );

    // A decimal "1:244"-style fee through the checked path (fee_got ==
    // fee without extra9 actions; empty-action billing size).
    let fee244 = Amount::from("1:244").unwrap();
    let tx = StandardTx::<TestAction>::new(TX_TYPE_2, main, fee244).unwrap();
    let expected = tx.fee_got().to_unit_u128(UNIT_SHUO).unwrap()
        / tx.billing_size(&crate::test_policy()).unwrap() as u128;
    assert_eq!(
        tx.fee_purity_checked(&crate::test_policy()).unwrap() as u128,
        expected
    );

    // Type-3 purity divides by the canonical (SignW2-normalized) size:
    // empty sign list (2 bytes) becomes prefix + one 97-byte item.
    let mut t3 = TxBuilder::<TestAction, TestPreludeTx>::standard(
        TX_TYPE_3,
        main,
        Amount::from("1:244").unwrap(),
    )
    .unwrap();
    t3.push_action(TestAction::Transfer(TransferToAction::new(
        main,
        Amount::mei(1),
    )))
    .unwrap();
    let tx3 = t3.build();
    let canonical = tx3.billing_size(&crate::test_policy()).unwrap();
    assert_eq!(canonical, Encode::size(&tx3) - 2 + 2 + 97);
    let expected = tx3.fee_got().to_unit_u128(UNIT_SHUO).unwrap() / canonical as u128;
    assert_eq!(
        tx3.fee_purity_checked(&crate::test_policy()).unwrap() as u128,
        expected
    );
    assert_eq!(
        tx3.fee_purity(&crate::test_policy()),
        expected.min(u64::MAX as u128) as u64
    );
}

/// Legacy extra9 fee_got discount: non-type-3 with an extra9 action
/// lowers the miner fee by one unit (only when the unit allows); type 3
/// never discounts.
#[test]
fn extra9_fee_got_discount_rule() {
    let main = Address::from([0u8; 21]);
    let fee = Amount::from("1:244").unwrap();

    // unit 244 > 1: discount applies for a non-type-3 tx.
    let mut t2 =
        TxBuilder::<TestAction, TestPreludeTx>::standard(TX_TYPE_2, main, fee.clone()).unwrap();
    t2.push_action(TestAction::ReqSign(ReqSignAction {
        targets: Vec::new(),
        extra9: true,
    }))
    .unwrap();
    let tx = t2.build();
    assert_eq!(tx.fee_got(), fee.unit_sub(1).unwrap());
    assert_ne!(tx.fee_got(), *tx.fee());

    // Type 3: no discount, even with extra9 actions.
    let mut t3 =
        TxBuilder::<TestAction, TestPreludeTx>::standard(TX_TYPE_3, main, fee.clone()).unwrap();
    t3.push_action(TestAction::ReqSign(ReqSignAction {
        targets: Vec::new(),
        extra9: true,
    }))
    .unwrap();
    let built3 = t3.build();
    assert_eq!(built3.fee_got(), *built3.fee());

    // No extra9 action: fee_got == fee.
    let mut plain =
        TxBuilder::<TestAction, TestPreludeTx>::standard(TX_TYPE_2, main, fee.clone()).unwrap();
    plain
        .push_action(TestAction::ReqSign(ReqSignAction {
            targets: Vec::new(),
            extra9: false,
        }))
        .unwrap();
    let built_plain = plain.build();
    assert_eq!(built_plain.fee_got(), *built_plain.fee());

    // Unit <= 1: no discount (old guard `fee.unit() > 1`).
    let mut low =
        TxBuilder::<TestAction, TestPreludeTx>::standard(TX_TYPE_2, main, Amount::coin(5, 1))
            .unwrap();
    low.push_action(TestAction::ReqSign(ReqSignAction {
        targets: Vec::new(),
        extra9: true,
    }))
    .unwrap();
    let built_low = low.build();
    assert_eq!(built_low.fee_got(), *built_low.fee());
}
