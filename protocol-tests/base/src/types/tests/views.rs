use super::*;

/// View traits through the erased handles: TxRef/TxPkg expose the same
/// hashes/purity/bytes via `TxPkgView`; BlockRef/BlockPkg/Block expose
/// header + merkle-ordered tx identities via `BlockView`, and the pkg
/// layer adds hash + bytes.
#[test]
fn view_traits_are_consistent_over_refs_and_pkgs() {
    let acc = Account::create_by_secret_key_value([41u8; 32]).unwrap();
    let main = Address::from(*acc.address());
    let mut b =
        TxBuilder::<TestAction, TestPreludeTx>::standard(TX_TYPE_2, main, Amount::mei(2)).unwrap();
    b.push_action(TestAction::Transfer(TransferToAction::new(
        main,
        Amount::mei(1),
    )))
    .unwrap();
    b.fill_sign_account(&acc, &crate::test_policy()).unwrap();
    let txref = b.finalize(crate::test_policy().context()).unwrap();

    let view: &dyn TxPkgView = &txref;
    assert_eq!(view.id(), txref.id());
    assert_eq!(view.hash(), txref.hash());
    assert_eq!(view.fee_purity(), txref.fee_purity());
    assert_eq!(view.bytes(), txref.bytes());
    // Identity hash and merkle hash differ (fee in the second mirror).
    assert_ne!(view.id(), view.hash());

    let header = BlockHeader {
        height: 3,
        ..BlockHeader::default()
    };
    let mut bb = BlockBuilder::new(header);
    bb.push_transaction(txref.clone()).unwrap();
    bb.update_mrklroot();
    let bref = bb
        .finalize(sys_block_hasher, crate::test_policy().context())
        .unwrap();

    let body: &dyn BlockView = &bref;
    assert_eq!(body.header(), &bref.block().header);
    assert_eq!(body.tx_hashes(), vec![txref.hash()]);
    let pkg: &dyn BlockPkgView = &bref;
    assert_eq!(pkg.hash(), bref.hash());
    assert_eq!(pkg.bytes(), bref.bytes());
    // Merkle root over the view's identity list == header root.
    assert_eq!(
        calculate_mrklroot(&pkg.tx_hashes()),
        bref.block().header.mrkl_root
    );

    // Erased Arc handles (state chunk / consensus consumption shape).
    let erased: Arc<dyn BlockPkgView> = bref.as_view();
    assert_eq!(erased.hash(), bref.hash());
    assert_eq!(erased.header().height, 3);
}

/// TxProtocol read surface over the enum: the prelude arm forwards
/// (reward/message/forbidden mempool), the standard arm reports its
/// raw wire bytes for gas_max/ano_mark on EVERY type (facts.rs
/// convention) and the extra9 union lands in required_flags.
#[test]
fn tx_protocol_read_surface_over_enum_arms() {
    let prelude = Transaction::Prelude::<TestAction, _>(TestPreludeTx::genesis_fixture());
    assert_eq!(TxProtocol::ty(&prelude), TX_TYPE_PRELUDE);
    assert!(prelude.is_block_prelude());
    assert_eq!(prelude.mempool_policy(), MempoolPolicy::Forbidden);
    assert_eq!(
        prelude.block_reward().map(Amount::encode),
        Some(Amount::mei(1).encode())
    );
    assert_eq!(prelude.fee_got(), Amount::zero());
    assert_eq!(prelude.gas_max_byte(), None);
    assert_eq!(prelude.ano_mark_byte(), None);
    assert_eq!(prelude.actions().len(), 0);
    assert_eq!(prelude.id(), prelude.hash());

    let acc = Account::create_by_secret_key_value([51u8; 32]).unwrap();
    let main = Address::from(*acc.address());
    let mut b =
        TxBuilder::<TestAction, TestPreludeTx>::standard(TX_TYPE_2, main, Amount::mei(1)).unwrap();
    b.push_action(TestAction::ReqSign(ReqSignAction {
        targets: Vec::new(),
        extra9: false,
    }))
    .unwrap();
    let tx = b.build();
    assert_eq!(tx.gas_max_byte(), Some(0), "raw wire byte on every type");
    assert_eq!(tx.ano_mark_byte(), Some(0));
    assert!(!tx.is_block_prelude());
    assert_eq!(tx.mempool_policy(), MempoolPolicy::Allowed);
    assert_eq!(tx.author(), Some(main));
    assert_eq!(tx.fee_receiver(), Some(main));
    assert!(tx.block_reward().is_none());
    assert!(tx.block_message().is_none());
    assert_eq!(tx.addrs(), vec![main]);
    assert_eq!(tx.addrlist().map(|l| l.to_list()), Some(vec![main]));
    assert_eq!(tx.required_flags(), 0);
    assert_eq!(tx.timestamp().value(), 0);

    // Transaction enum forwarding over the standard arm.
    let tx_std = match &tx {
        Transaction::Standard(s) => s.clone(),
        Transaction::Prelude(_) => unreachable!(),
    };
    let wrapped = Transaction::<TestAction, TestPreludeTx>::Standard(tx_std);
    assert_eq!(TxProtocol::ty(&wrapped), TX_TYPE_2);
    assert_eq!(wrapped.id(), tx.id());
    assert_eq!(wrapped.hash(), tx.hash());
}
