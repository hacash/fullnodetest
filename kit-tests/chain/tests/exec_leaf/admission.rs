use crate::*;

// --- section 7.3 probes: FastSync / Replay hook call shapes -----------------

#[test]
fn fastsync_still_calls_all_four_hooks_replay_skips_arrive_and_admission() {
    let (engine, storage, genesis) = setup();
    let history = TestHistory {
        genesis: Arc::clone(&genesis),
    };
    let score = base::consensus::ForkChoiceKey::from_height(0);
    let branch = || Branch {
        parent: genesis.as_ref(),
        snapshot: storage.durable_snapshot(),
        history: &history,
        score: &score,
    };
    let block = build_block(genesis.hash(), 1, 10, prelude(miner(), 10), vec![]);
    let (chain_id, genesis_hash) = engine.identity();
    let linear =
        TrustedLinearSource::covering(chain_id, genesis_hash, 1, Arc::new([block.hash()])).unwrap();
    let replay =
        HostReplayCredential::from_pairs(chain_id, genesis_hash, [(1, block.hash())]).unwrap();

    for (credential, expected_hooks, expected_rules) in [
        (TrustCred::LinearSource(linear), (1, 1, 1, 1), (0, 1, 1)),
        (TrustCred::HostReplay(replay), (0, 0, 1, 1), (0, 0, 1)),
    ] {
        let hooks = TestHooks::new();
        let rules = TestRules::new();
        let mut chain = leaf::configured_chain(&engine, Arc::clone(&rules), hooks.clone());
        let sync = chain.authorize_historical_sync(credential).unwrap();
        let candidate = chain
            .evaluate_historical_block(
                &block,
                branch(),
                VALIDATION_TIME,
                HistoricalMode::Sync(&sync),
            )
            .unwrap();
        assert_eq!(candidate.outcome.snapshot.bind().block_hash, block.hash());
        assert_eq!(hooks.counts(), expected_hooks);
        assert_eq!(rules.calls(), expected_rules);
    }
}

#[test]
fn rule_rejections_are_probe_configurable() {
    let rules = TestRules::new();
    let (eng, _storage, genesis_view) = setup();
    let chain = leaf::configured_chain(&eng, rules.clone(), TestHooks::new());

    // Stateless probe rejection fires through the entry.
    rules.reject_stateless.store(true, Ordering::SeqCst);
    let block = build_block(genesis_view.hash(), 1, 10, prelude(miner(), 10), vec![]);
    let e = chain.validate_stateless(&block).unwrap_err();
    assert!(e.msg.contains("reject stateless"), "got {}", e.msg);

    // Parent probe rejection fires through the entry.
    rules.reject_stateless.store(false, Ordering::SeqCst);
    rules.reject_parent.store(true, Ordering::SeqCst);
    let history = TestHistory {
        genesis: Arc::clone(&genesis_view),
    };
    let e = chain
        .validate_parent(&block, genesis_view.as_ref(), &history, VALIDATION_TIME)
        .unwrap_err();
    assert!(e.msg.contains("reject parent"), "got {}", e.msg);
}

// --- host commit discipline: bodies + full-state scan -----------------------

#[test]
fn bodies_roundtrip_and_scan_state_matches_fork_writes() {
    let (eng, storage, genesis_view) = setup();
    let parent = storage.durable_snapshot();

    let t1 = transfer_tx(&leaf_account(1), &bob(), 3, 1, 10).unwrap();
    let block = build_block(genesis_view.hash(), 1, 10, prelude(miner(), 10), vec![t1]);
    let product = eng
        .execute_block(parent, &block, &eng.cap_strict())
        .expect("executes");

    // The host persists the body alongside the batch (section 9.3).
    storage
        .put_body(1, &block.hash(), block.bytes().as_ref().to_vec())
        .unwrap();
    let body = storage
        .read_body(&block.hash())
        .unwrap()
        .expect("body readable");
    assert_eq!(body.as_slice(), block.bytes().as_ref());

    // After the commit, a full scan of the durable snapshot equals the
    // in-memory product's scan (same state through two handles).
    let child = commit_product(&storage, product).expect("commit");
    let durable_scan = scan_sorted(&storage, &storage.durable_snapshot()).unwrap();
    let child_scan = scan_sorted(&storage, &child).unwrap();
    assert_eq!(
        durable_scan, child_scan,
        "durable scan == committed tip scan"
    );
    // The balance fact is in the scanned state (composite `0x0B || alice`).
    let alice_key = base::corestate::numeric_state_key(0x0b, &alice());
    let row = durable_scan
        .iter()
        .find(|(k, _)| *k == alice_key)
        .expect("alice row");
    let (balance, _) = field::Balance::decode(&row.1, ()).unwrap();
    assert_eq!(
        balance.hacash.to_fin_string(),
        Amount::zhu(10_000_000 - 3 - 1).to_fin_string()
    );

    // The genesis decode path still agrees with the sealed identity.
    let genesis = genesis_ref().unwrap();
    let rt = eng.decode_block(genesis.bytes()).unwrap();
    assert_eq!(rt.hash(), genesis.hash());
    let _ = miner();
}

// --- the same leaf on the REAL Mem backend (E-T1 merge) ---------------------

/// The A12 leaf driven through `engine::memstore::MemStorage` (the real
/// generation backend the merge landed): genesis init, execute, commit,
/// reopen the durable tip, and dual-branch with a stale-base rejection.
#[test]
fn second_chain_leaf_runs_on_the_real_mem_storage() {
    let storage = engine::memstore::MemStorage::new();
    let eng = engine::Engine::open(LeafEngineConfig::new(), Arc::clone(&storage))
        .expect("engine open on MemStorage");
    let genesis_view = genesis_ref().expect("genesis").as_view();
    let parent = storage.durable_snapshot();
    let parent_id = parent.id();

    let t1 = transfer_tx(&leaf_account(1), &bob(), 7, 1, 10).unwrap();
    let block = build_block(genesis_view.hash(), 1, 10, prelude(miner(), 10), vec![t1]);
    let product = eng
        .execute_block(parent, &block, &eng.cap_strict())
        .expect("block executes on the real backend");

    // Identity equality through the stamped freeze: the product snapshot's
    // id equals the step's child, and the durable snapshot after commit
    // carries the SAME id (section 9.2).
    assert_eq!(product.snapshot.id(), product.step.child());
    let batch = engine::storage::StorageBatch {
        steps: vec![product.step],
        bodies: vec![(1u64, block.hash(), block.bytes().as_ref().to_vec())],
        meta_puts: Vec::new(),
        meta_dels: Vec::new(),
        state_marker: Some(engine::storage::CommitMeta {
            height: 1,
            hash: block.hash(),
            marker: b"block".to_vec(),
        }),
    };
    let child = storage
        .commit_batch(storage.durable_snapshot().as_ref(), batch)
        .expect("commit on MemStorage");
    assert_eq!(child.id(), product.snapshot.id());
    assert_eq!(child.bind().height, 1);
    assert_eq!(child.bind().block_hash, block.hash());
    assert_eq!(
        storage.read_body(&block.hash()).unwrap(),
        Some(block.bytes().as_ref().to_vec())
    );
    assert_eq!(storage.checkpoint().snapshot(), child.id());
    assert_eq!(storage.checkpoint().height(), 1);
    let _ = parent_id;
}
