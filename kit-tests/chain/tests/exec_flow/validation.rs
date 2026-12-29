use crate::*;

// --- 2. block layout enforcement ------------------------------------------

#[test]
fn prelude_position_is_enforced() {
    let (eng, storage, genesis_view) = setup(LeafEngineConfig::new());
    let parent = storage.durable_snapshot();

    let t1 = transfer_tx(&leaf_account(1), &bob(), 1, 1, 10).unwrap();
    let prelude_ref: TxRef<leaf::Action, protocol::prelude::DefaultPreludeTx> =
        TxRef::from_transaction(
            Transaction::Prelude(prelude(miner(), 10)),
            chain_policy::ChainPolicy::from_bits(1, chain_policy::Signer::Version(0))
                .unwrap()
                .context(),
        )
        .unwrap();
    // Standard tx first, prelude second: layout error.
    let swapped = build_block_raw(genesis_view.hash(), 1, 10, vec![t1, prelude_ref]);
    let Err(e) = eng.execute_block(parent, &swapped, &eng.cap_strict()) else {
        panic!("misplaced prelude must fail the block");
    };
    assert!(
        e.msg.contains("first transaction must be a prelude"),
        "got {}",
        e.msg
    );
}

#[test]
fn prelude_cannot_reappear_later_in_the_block() {
    let (eng, storage, genesis_view) = setup(LeafEngineConfig::new());
    let parent = storage.durable_snapshot();

    let t1 = transfer_tx(&leaf_account(1), &bob(), 1, 1, 10).unwrap();
    let prelude_ref: TxRef<leaf::Action, protocol::prelude::DefaultPreludeTx> =
        TxRef::from_transaction(
            Transaction::Prelude(prelude(miner(), 10)),
            chain_policy::ChainPolicy::from_bits(1, chain_policy::Signer::Version(0))
                .unwrap()
                .context(),
        )
        .unwrap();
    let prelude_ref2: TxRef<leaf::Action, protocol::prelude::DefaultPreludeTx> =
        TxRef::from_transaction(
            Transaction::Prelude(prelude(miner(), 10)),
            chain_policy::ChainPolicy::from_bits(1, chain_policy::Signer::Version(0))
                .unwrap()
                .context(),
        )
        .unwrap();
    let twice = build_block_raw(
        genesis_view.hash(),
        1,
        10,
        vec![prelude_ref, t1, prelude_ref2],
    );
    let Err(e) = eng.execute_block(parent, &twice, &eng.cap_strict()) else {
        panic!("repeated prelude must fail the block");
    };
    assert!(
        e.msg.contains("prelude transaction cannot appear at index"),
        "got {}",
        e.msg
    );
}

// --- 3. validation entries -------------------------------------------------

#[test]
fn validate_parent_rejects_bad_links_and_timestamps() {
    let rules = TestRules::new();
    let (eng, _storage, genesis_view) = setup(LeafEngineConfig::new());
    let chain = leaf::configured_chain(&eng, Arc::clone(&rules), TestHooks::new());
    let history = TestHistory {
        genesis: Arc::clone(&genesis_view),
    };

    let ok = build_block(genesis_view.hash(), 1, 10, prelude(miner(), 10), vec![]);
    chain
        .validate_parent(&ok, genesis_view.as_ref(), &history, VALIDATION_TIME)
        .expect("a correct block validates against its parent");

    // prev_hash mismatch.
    let wrong_prev = build_block(Hash::from([9u8; 32]), 1, 10, prelude(miner(), 10), vec![]);
    let e = chain
        .validate_parent(
            &wrong_prev,
            genesis_view.as_ref(),
            &history,
            VALIDATION_TIME,
        )
        .unwrap_err();
    assert!(e.msg.contains("does not match parent"), "got {}", e.msg);

    // Height gap.
    let wrong_height = build_block(genesis_view.hash(), 2, 10, prelude(miner(), 10), vec![]);
    let e = chain
        .validate_parent(
            &wrong_height,
            genesis_view.as_ref(),
            &history,
            VALIDATION_TIME,
        )
        .unwrap_err();
    assert!(
        e.msg.contains("does not extend parent height"),
        "got {}",
        e.msg
    );

    // Same-second block (must be strictly later than the parent; the
    // genesis sits at timestamp 0).
    let same_ts = build_block(genesis_view.hash(), 1, 0, prelude(miner(), 0), vec![]);
    let e = chain
        .validate_parent(&same_ts, genesis_view.as_ref(), &history, VALIDATION_TIME)
        .unwrap_err();
    assert!(
        e.msg.contains("later than parent timestamp"),
        "got {}",
        e.msg
    );

    // An independent rollup can accept several blocks per L1 timestamp.
    let fast_rules = TestRules {
        allow_same_second: true,
        ..Default::default()
    };
    let fast = leaf::configured_chain(&eng, Arc::new(fast_rules), TestHooks::new());
    fast.validate_parent(&same_ts, genesis_view.as_ref(), &history, VALIDATION_TIME)
        .expect("the chosen validator permits a same-second child");

    // Future block (validation_time is the injected now).
    let future = build_block(
        genesis_view.hash(),
        1,
        VALIDATION_TIME + 5,
        prelude(miner(), 10),
        vec![],
    );
    let e = chain
        .validate_parent(&future, genesis_view.as_ref(), &history, VALIDATION_TIME)
        .unwrap_err();
    assert!(e.msg.contains("in the future"), "got {}", e.msg);
}

#[test]
fn validate_parent_rejects_merkle_and_tx_size_violations() {
    let rules = TestRules::new();
    let (eng, _storage, genesis_view) = setup(LeafEngineConfig::new());
    let chain = leaf::configured_chain(&eng, Arc::clone(&rules), TestHooks::new());
    let history = TestHistory {
        genesis: Arc::clone(&genesis_view),
    };

    // A guards tx carrying a 17 KiB blob payload (max_tx_size 16 KiB).
    let big = {
        let mut b =
            base::types::TxBuilder::<leaf::Action, protocol::prelude::DefaultPreludeTx>::standard(
                base::types::TX_TYPE_2,
                alice(),
                Amount::zhu(1),
            )
            .unwrap();
        b.push_action(leaf::Action::Blob(protocol::guard::Blob {
            data: field::BytesW2::from(vec![0u8; 17 * 1024]).unwrap(),
        }))
        .unwrap();
        b.set_timestamp(10).unwrap();
        b.fill_sign_account(
            &leaf_account(1),
            &chain_policy::ChainPolicy::from_bits(1, chain_policy::Signer::Version(0)).unwrap(),
        )
        .unwrap();
        TxRef::from_transaction(
            b.build(),
            chain_policy::ChainPolicy::from_bits(1, chain_policy::Signer::Version(0))
                .unwrap()
                .context(),
        )
        .unwrap()
    };

    let err = eng.precheck_tx(&big, 1).unwrap_err();
    assert!(err.msg.contains("exceeds max"), "{err}");

    // Oversized tx (the merkle root is correct; the size rule fires).
    let oversized = build_block(genesis_view.hash(), 1, 10, prelude(miner(), 10), vec![big]);
    let e = chain
        .validate_parent(&oversized, genesis_view.as_ref(), &history, VALIDATION_TIME)
        .unwrap_err();
    assert!(e.msg.contains("exceeds max"), "got {}", e.msg);

    // Tampered merkle root over an otherwise-valid block.
    let valid = build_block(genesis_view.hash(), 1, 10, prelude(miner(), 10), vec![]);
    let mut tampered = valid.block().clone();
    tampered.header.mrkl_root = Hash::from([7u8; 32]);
    let tampered_ref = base::types::BlockRef::from_block(
        tampered,
        leaf_hasher(),
        chain_policy::ChainPolicy::from_bits(1, chain_policy::Signer::Version(0))
            .unwrap()
            .context(),
    )
    .unwrap();
    let e = chain
        .validate_parent(
            &tampered_ref,
            genesis_view.as_ref(),
            &history,
            VALIDATION_TIME,
        )
        .unwrap_err();
    assert!(
        e.msg.contains("merkle root does not match"),
        "got {}",
        e.msg
    );
}

#[test]
fn validate_stateless_rejects_overcount_and_calls_rules_once() {
    let rules = TestRules::new();
    let (eng, _storage, genesis_view) = setup(LeafEngineConfig::new());
    let chain = leaf::configured_chain(&eng, Arc::clone(&rules), TestHooks::new());

    // max_block_txs = 8 (incl. prelude): a 9-tx block is rejected early.
    let mut txs = Vec::new();
    for n in 0..8u64 {
        txs.push(transfer_tx(&leaf_account(1), &bob(), 1, 1, 10 + n).unwrap());
    }
    let block = build_block(genesis_view.hash(), 1, 10, prelude(miner(), 10), txs);
    let e = chain.validate_stateless(&block).unwrap_err();
    assert!(e.msg.contains("tx count"), "got {}", e.msg);
    // The intrinsic check fires BEFORE the injected rules see the block.
    assert_eq!(
        rules.calls().0,
        0,
        "stateless rules not called on intrinsic failure"
    );

    // A small block reaches the rules exactly once.
    let ok = build_block(genesis_view.hash(), 1, 10, prelude(miner(), 10), vec![]);
    chain.validate_stateless(&ok).expect("small block passes");
    assert_eq!(rules.calls().0, 1);
}

#[test]
fn archive_runs_deterministic_validation_and_full_preparation_without_admission() {
    let rules = TestRules::new();
    let hooks = TestHooks::new();
    let (engine, storage, genesis) = setup(LeafEngineConfig::new());
    let mut chain = leaf::configured_chain(&engine, rules.clone(), hooks.clone());
    let history = TestHistory {
        genesis: genesis.clone(),
    };
    let score = ForkChoiceKey::from_height(0);
    let branch = || Branch {
        parent: genesis.as_ref(),
        snapshot: storage.durable_snapshot(),
        history: &history,
        score: &score,
    };

    let valid = build_block(genesis.hash(), 1, 10, prelude(miner(), 10), vec![]);
    let candidate = chain
        .evaluate_historical_block(&valid, branch(), VALIDATION_TIME, HistoricalMode::Archive)
        .unwrap();
    assert_eq!(candidate.outcome.snapshot.bind().block_hash, valid.hash());
    assert_eq!(rules.calls(), (1, 1, 1));
    assert_eq!(hooks.counts(), (0, 0, 0, 0));

    let mut tampered = valid.block().clone();
    tampered.header.mrkl_root = Hash::from([7u8; 32]);
    let tampered = base::types::BlockRef::from_block(
        tampered,
        leaf_hasher(),
        chain_policy::ChainPolicy::from_bits(1, chain_policy::Signer::Version(0))
            .unwrap()
            .context(),
    )
    .unwrap();
    let Err(err) = chain.evaluate_historical_block(
        &tampered,
        branch(),
        VALIDATION_TIME,
        HistoricalMode::Archive,
    ) else {
        panic!("archive must verify Merkle roots");
    };
    assert!(err.msg.contains("merkle root does not match"));

    let probe = skip_probe_tx(&leaf_account(1), 1, 10).unwrap();
    let prepare = build_block(genesis.hash(), 1, 10, prelude(miner(), 10), vec![probe]);
    let Err(err) = chain.evaluate_historical_block(
        &prepare,
        branch(),
        VALIDATION_TIME,
        HistoricalMode::Archive,
    ) else {
        panic!("archive must run full preparation");
    };
    assert!(err.msg.contains("executed under full preparation"));
    assert_eq!(storage.durable_snapshot().bind().height, 0);
}

#[test]
fn probe_rule_rejection_discards_the_product_without_commit() {
    let rules = TestRules::new();
    let (eng, storage, genesis_view) = setup(LeafEngineConfig::new());
    let parent = storage.durable_snapshot();

    rules
        .reject_after
        .store(true, std::sync::atomic::Ordering::SeqCst);
    let block = build_block(genesis_view.hash(), 1, 10, prelude(miner(), 10), vec![]);
    let history = TestHistory {
        genesis: Arc::clone(&genesis_view),
    };
    let hooks = TestHooks::new();
    let Err(e) = leaf::host_strict_sequence(
        &eng,
        &block,
        &genesis_view,
        parent,
        &history,
        &rules,
        &hooks,
    ) else {
        panic!("probe rule rejection must fail the block");
    };
    assert!(e.msg.contains("reject after-state"), "got {}", e.msg);
    assert_eq!(hooks.counts(), (1, 1, 1, 0));
    // Nothing was written: the durable base is unchanged (still genesis).
    let durable = storage.durable_snapshot();
    assert_eq!(durable.bind().height, 0);
    assert_eq!(durable.bind().block_hash, genesis_view.hash());
}
