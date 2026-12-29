use crate::*;

// --- 6. precheck -----------------------------------------------------------

#[test]
fn precheck_tx_runs_the_stateless_rules() {
    let (eng, _storage, _genesis_view) = setup(LeafEngineConfig::new());

    let good = transfer_tx(&leaf_account(1), &bob(), 1, 1, 10).unwrap();
    eng.precheck_tx(&good, 1)
        .expect("a normal transfer prechecks");

    // All-GUARD topology is a precheck finding.
    let guards = guards_tx(&leaf_account(1), 10).unwrap();
    let e = eng.precheck_tx(&guards, 1).unwrap_err();
    assert!(e.msg.contains("cannot be all GUARD"), "got {}", e.msg);

    // Empty action list is a precheck finding.
    let empty = {
        let mut b =
            base::types::TxBuilder::<leaf::Action, protocol::prelude::DefaultPreludeTx>::standard(
                base::types::TX_TYPE_2,
                alice(),
                Amount::zhu(1),
            )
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
    let e = eng.precheck_tx(&empty, 1).unwrap_err();
    assert!(e.msg.contains("actions cannot be empty"), "got {}", e.msg);

    // The prelude body carries no stateless precheck.
    let prelude_ref: TxRef<leaf::Action, protocol::prelude::DefaultPreludeTx> =
        TxRef::from_transaction(
            Transaction::Prelude(prelude(miner(), 10)),
            chain_policy::ChainPolicy::from_bits(1, chain_policy::Signer::Version(0))
                .unwrap()
                .context(),
        )
        .unwrap();
    eng.precheck_tx(&prelude_ref, 1)
        .expect("prelude prechecks trivially");
}

// --- 7. failure atomicity + storage discipline ------------------------------

#[test]
fn a_failing_tx_fails_the_whole_block_and_leaves_the_parent_untouched() {
    let (eng, storage, genesis_view) = setup(LeafEngineConfig::new());
    let parent = storage.durable_snapshot();

    // A transfer FROM an unfunded account fails (insufficient balance), so
    // the whole block — including the good first transfer and the prelude
    // reward — must vanish.
    let good = transfer_tx(&leaf_account(1), &bob(), 1, 1, 10).unwrap();
    let bad = transfer_tx(&leaf_account(99), &bob(), 1, 1, 10).unwrap();
    let block = build_block(
        genesis_view.hash(),
        1,
        10,
        prelude(miner(), 10),
        vec![good, bad],
    );
    let Err(e) = eng.execute_block(parent.clone(), &block, &eng.cap_strict()) else {
        panic!("an underfunded transfer must fail the whole block");
    };
    assert!(
        e.msg.contains("insufficient balance") || e.msg.contains("balance"),
        "got {}",
        e.msg
    );
    // The parent is untouched and nothing was committed.
    let durable = storage.durable_snapshot();
    assert_eq!(durable.bind().height, 0);
    assert_eq!(
        balance_at(&durable, &alice()).unwrap(),
        Amount::zhu(10_000_000)
    );
}

#[test]
fn storage_rejects_stale_bases_and_broken_chains() {
    let rules = TestRules::new();
    let (eng, storage, genesis_view) = setup(LeafEngineConfig::new());
    let parent = storage.durable_snapshot();
    let history = TestHistory {
        genesis: Arc::clone(&genesis_view),
    };
    let hooks = TestHooks::new();

    let block = build_block(genesis_view.hash(), 1, 10, prelude(miner(), 10), vec![]);
    let sibling = build_block(genesis_view.hash(), 1, 10, prelude(miner(), 10), vec![]);
    let product = leaf::host_strict_sequence(
        &eng,
        &block,
        &genesis_view,
        parent,
        &history,
        &rules,
        &hooks,
    )
    .expect("executes");
    let sibling_product = eng
        .execute_block(storage.durable_snapshot(), &sibling, &eng.cap_strict())
        .expect("sibling executes");

    // Committing against a STALE base fails.
    let stale = storage.durable_snapshot();
    let committed = commit_product(&storage, product).expect("first commit ok");
    let Err(e) = storage.commit_batch(
        stale.as_ref(),
        StorageBatch {
            steps: Vec::new(),
            bodies: Vec::new(),
            meta_puts: vec![(b"k".to_vec(), b"v".to_vec())],
            meta_dels: Vec::new(),
            state_marker: None,
        },
    ) else {
        panic!("stale base must be rejected");
    };
    assert!(e.msg.contains("not the current durable"), "got {}", e.msg);

    // A broken chain: the sibling step's parent is the GENESIS id, not the
    // committed tip — rejected before anything is applied.
    let Err(e) = storage.commit_batch(
        committed.as_ref(),
        StorageBatch {
            steps: vec![sibling_product.step],
            bodies: Vec::new(),
            meta_puts: Vec::new(),
            meta_dels: Vec::new(),
            state_marker: None,
        },
    ) else {
        panic!("a broken step chain must be rejected");
    };
    assert!(e.msg.contains("chain gap"), "got {}", e.msg);

    // Metadata-only batch on the CURRENT base is legal.
    storage
        .commit_batch(
            committed.as_ref(),
            StorageBatch {
                steps: Vec::new(),
                bodies: Vec::new(),
                meta_puts: vec![(b"k".to_vec(), b"v".to_vec())],
                meta_dels: Vec::new(),
                state_marker: None,
            },
        )
        .expect("metadata-only batch accepted");
    // And an EMPTY batch is rejected.
    let Err(e) = storage.commit_batch(
        committed.as_ref(),
        StorageBatch {
            steps: Vec::new(),
            bodies: Vec::new(),
            meta_puts: Vec::new(),
            meta_dels: Vec::new(),
            state_marker: None,
        },
    ) else {
        panic!("an empty batch must be rejected");
    };
    assert!(e.msg.contains("empty storage batch"), "got {}", e.msg);
}

// --- 8. bodies -------------------------------------------------------------

#[test]
fn bodies_are_content_addressed_and_height0_rejected() {
    let (_eng, storage, _genesis_view) = setup(LeafEngineConfig::new());
    let data = b"block body bytes".to_vec();
    let hash = Hash::from(sys::calculate_hash(&data));
    storage
        .put_body(1, &hash, data.clone())
        .expect("body write");
    storage
        .put_body(1, &hash, data.clone())
        .expect("idempotent rewrite");
    assert_eq!(storage.read_body(&hash).unwrap(), Some(data));
    let Err(e) = storage.put_body(0, &hash, b"x".to_vec()) else {
        panic!("height 0 body must be rejected");
    };
    assert!(e.msg.contains("height 0"), "got {}", e.msg);
    assert!(storage.read_body(&Hash::from([1u8; 32])).unwrap().is_none());
}
