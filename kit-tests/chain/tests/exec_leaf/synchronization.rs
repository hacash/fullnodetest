use crate::*;

#[test]
fn live_sync_flushes_valid_prefix_before_deferral_and_bad_frames() {
    use base::consensus::LongestHeightForkChoice;
    use chain::sync::SyncOptions;
    use chain::Chain;
    use engine::memstore::MemStorage;
    use sys::Bytes;

    let storage = MemStorage::new();
    let hooks = TestHooks::new();
    let open = || {
        let engine = engine::Engine::open(LeafEngineConfig::new(), storage.clone()).unwrap();
        Chain::<leaf::LeafChain>::open(
            engine,
            TestRules::new(),
            hooks.clone(),
            LongestHeightForkChoice,
        )
        .unwrap()
        .with_confirmation_window(1)
    };
    let mut chain = open();
    let genesis = genesis_ref().unwrap();
    let b1 = build_block(genesis.hash(), 1, 10, prelude(miner(), 10), vec![]);
    let b2 = build_block(b1.hash(), 2, 20, prelude(miner(), 20), vec![]);
    let b3 = build_block(b2.hash(), 3, 30, prelude(miner(), 30), vec![]);

    let mut options = SyncOptions {
        precheck_workers: 2,
        max_in_flight: 2,
        checkpoint_every: 10,
    };
    hooks.probes.defer_after_height.store(2, Ordering::SeqCst);
    let mut frames = [b1.bytes(), b2.bytes(), b3.bytes()].into_iter();
    let stopped = chain
        .sync_blocks(
            move |_: &std::sync::atomic::AtomicBool| Ok(frames.next()),
            options,
            || VALIDATION_TIME,
        )
        .unwrap();
    assert_eq!(stopped.connected, 1);
    assert_eq!(stopped.checkpoint.block_hash, b1.hash());
    assert_eq!(stopped.head, stopped.checkpoint);
    assert_eq!(stopped.held.unwrap().block.block_hash, b2.hash());
    assert_eq!(hooks.counts(), (2, 2, 2, 2));

    hooks.probes.defer_after_height.store(0, Ordering::SeqCst);
    let mut frames = [b1.bytes(), b2.bytes(), Bytes::from_vec(vec![]), b3.bytes()].into_iter();
    assert!(chain
        .sync_blocks(
            move |_: &std::sync::atomic::AtomicBool| Ok(frames.next()),
            options,
            || VALIDATION_TIME,
        )
        .is_err());
    assert_eq!(chain.head().unwrap().block_hash, b2.hash());
    assert_eq!(chain.checkpoint().unwrap().block_hash, b2.hash());
    assert_eq!(chain.stable().unwrap().block_hash, b1.hash());

    options.checkpoint_every = 1;
    let mut frames = [b1.bytes(), b2.bytes(), b3.bytes()].into_iter();
    let tree = chain.tree().unwrap();
    let report = chain
        .sync_blocks(
            move |stop: &std::sync::atomic::AtomicBool| {
                if let Some(frame) = frames.next() {
                    return Ok(Some(frame));
                }
                let started = std::time::Instant::now();
                while tree.positions().checkpoint.height < 3 && !stop.load(Ordering::Acquire) {
                    if started.elapsed() > std::time::Duration::from_secs(5) {
                        return Err(sys::errf!("commit was not published while source paused"));
                    }
                    std::thread::sleep(std::time::Duration::from_millis(5));
                }
                Ok(None)
            },
            options,
            || VALIDATION_TIME,
        )
        .unwrap();
    assert_eq!((report.connected, report.already_known), (1, 2));
    assert_eq!(report.stable.block_hash, b2.hash());
    assert!(report.held.is_none());
    drop(chain);

    let reopened = open();
    assert_eq!(reopened.head().unwrap(), report.head);
    assert_eq!(reopened.checkpoint().unwrap(), report.checkpoint);
    assert_eq!(reopened.stable().unwrap(), report.stable);
    assert_eq!(reopened.head().unwrap().block_hash, b3.hash());
}

#[test]
fn live_sync_honors_stable_window_between_checkpoints() {
    use base::consensus::LongestHeightForkChoice;
    use chain::sync::SyncOptions;
    use chain::Chain;
    use engine::memstore::MemStorage;

    let engine = engine::Engine::open(LeafEngineConfig::new(), MemStorage::new()).unwrap();
    let mut chain = Chain::<leaf::LeafChain>::open(
        engine,
        TestRules::new(),
        TestHooks::new(),
        LongestHeightForkChoice,
    )
    .unwrap()
    .with_confirmation_window(1);
    let genesis = genesis_ref().unwrap();
    let b1 = build_block(genesis.hash(), 1, 10, prelude(miner(), 10), vec![]);
    let b2 = build_block(b1.hash(), 2, 20, prelude(miner(), 20), vec![]);
    let conflict = build_block(genesis.hash(), 1, 30, prelude(miner(), 30), vec![]);
    let mut frames = [b1.bytes(), b2.bytes(), conflict.bytes()].into_iter();
    let error = chain
        .sync_blocks(
            move |_: &std::sync::atomic::AtomicBool| Ok(frames.next()),
            SyncOptions::default(),
            || VALIDATION_TIME,
        )
        .unwrap_err();
    assert!(error.is("chain_below_stable"), "{error}");
    assert_eq!(chain.stable().unwrap().block_hash, b1.hash());
    assert_eq!(chain.checkpoint().unwrap().block_hash, b2.hash());
    assert_eq!(chain.head().unwrap().block_hash, b2.hash());
}

#[test]
fn live_retry_reenters_strict_attachment_and_checkpoints_the_result() {
    use base::consensus::LongestHeightForkChoice;
    use chain::{Chain, DeferredBatch, SubmitOutcome};
    use engine::memstore::MemStorage;

    let engine = engine::Engine::open(LeafEngineConfig::new(), MemStorage::new()).unwrap();
    let hooks = TestHooks::new();
    let rules = TestRules::new();
    let mut chain = Chain::<leaf::LeafChain>::open(
        Arc::clone(&engine),
        Arc::clone(&rules),
        hooks.clone(),
        LongestHeightForkChoice,
    )
    .unwrap();
    let foreign_hooks = TestHooks::new();
    let mut foreign = Chain::<leaf::LeafChain>::open(
        engine,
        TestRules::new(),
        foreign_hooks.clone(),
        LongestHeightForkChoice,
    )
    .unwrap();
    let genesis = genesis_ref().unwrap();
    let b1 = build_block(
        genesis.hash(),
        1,
        10,
        prelude(miner(), 10),
        vec![note_tx(&leaf_account(1), 4, 2, 10).unwrap()],
    );
    let b2 = build_block(b1.hash(), 2, 20, prelude(miner(), 20), vec![]);
    leaf::take_note_decodes();
    foreign_hooks
        .probes
        .defer_after_height
        .store(1, Ordering::SeqCst);
    assert!(matches!(
        foreign
            .submit_and_checkpoint(b1.bytes(), VALIDATION_TIME)
            .unwrap(),
        SubmitOutcome::Deferred(_)
    ));
    let foreign_b1 = foreign_hooks.probes.held_blocks.lock().unwrap()[0].clone();
    hooks.probes.defer_after_height.store(1, Ordering::SeqCst);
    let outcome = chain
        .submit_and_checkpoint(b1.bytes(), VALIDATION_TIME)
        .unwrap();
    let SubmitOutcome::Deferred(hold) = outcome else {
        panic!("candidate should be held after execution");
    };
    assert_eq!(chain.head().unwrap().block_hash, genesis.hash());
    assert!(matches!(
        chain
            .submit_and_checkpoint(b2.bytes(), VALIDATION_TIME)
            .unwrap(),
        SubmitOutcome::Deferred(_)
    ));
    let held = hooks.probes.held_blocks.lock().unwrap().clone();
    assert_eq!(held.len(), 2);
    assert_eq!(
        leaf::take_note_decodes(),
        2,
        "both chains decoded the held action"
    );

    *hooks.probes.retry_batch.lock().unwrap() = Some(DeferredBatch {
        id: hold.id,
        candidates: vec![
            vec![foreign_b1],
            vec![AdmissionBlock::unbound(b1)],
            vec![held[1].clone()],
            held,
        ],
    });
    hooks.probes.fail_arrive.store(true, Ordering::SeqCst);
    let failure = chain.retry_deferred_blocks(hold.retry_at).unwrap_err();
    assert!(failure.is_fatal());
    assert_eq!(chain.head().unwrap().block_hash, genesis.hash());
    assert_eq!(chain.checkpoint().unwrap().block_hash, genesis.hash());
    assert_eq!(rules.calls(), (4, 1, 1));
    assert_eq!(leaf::take_note_decodes(), 0);

    hooks.probes.fail_arrive.store(false, Ordering::SeqCst);
    let retry = chain.retry_deferred_blocks(hold.retry_at).unwrap().unwrap();
    assert_eq!(retry.accepted_candidate, Some(3));
    assert_eq!(retry.connected, 2);
    assert_eq!(rules.calls(), (7, 3, 3));
    assert_eq!(
        *hooks.probes.retry_finishes.lock().unwrap(),
        [(hold.id, true), (hold.id, false)]
    );
    assert_eq!(leaf::take_note_decodes(), 0);
    assert_eq!(chain.checkpoint().unwrap().block_hash, b2.hash());
    assert!(chain
        .retry_deferred_blocks(hold.retry_at)
        .unwrap()
        .is_none());
}
