use crate::*;

// --- 4. capability + hook probes (section 3.4 / section 7.3) ---------------

#[test]
fn strict_cap_never_flips_the_trusted_switches() {
    let (eng, _storage, genesis_view) = setup(LeafEngineConfig::new());
    let parent = eng.durable_snapshot();

    // SkipProbe succeeds ONLY under the Sync switches -> strict fails.
    let probe = skip_probe_tx(&leaf_account(1), 1, 10).unwrap();
    let block = build_block(
        genesis_view.hash(),
        1,
        10,
        prelude(miner(), 10),
        vec![probe],
    );
    let Err(e) = eng.execute_block(parent, &block, &eng.cap_strict()) else {
        panic!("SkipProbe must reject full preparation");
    };
    assert!(
        e.msg.contains("executed under full preparation"),
        "strict must run full preparation: got {}",
        e.msg
    );
}

#[test]
fn trusted_cap_flips_the_switches_but_never_outside_coverage() {
    let (eng, _storage, genesis_view) = setup(LeafEngineConfig::new());
    let parent = eng.durable_snapshot();

    let probe = skip_probe_tx(&leaf_account(1), 1, 10).unwrap();
    let block = build_block(
        genesis_view.hash(),
        1,
        10,
        prelude(miner(), 10),
        vec![probe],
    );
    let hash = block.hash();

    // Coverage refusal first: a credential for a DIFFERENT block.
    let (cid, ghash) = eng.identity();
    let wrong_cred = TrustCred::HostReplay(
        HostReplayCredential::from_pairs(cid, ghash, vec![(1u64, Hash::from([8u8; 32]))]).unwrap(),
    );
    let wrong_cap = eng
        .cap_trusted(wrong_cred)
        .expect("well-formed credential accepted");
    let Err(e) = eng.execute_block(parent.clone(), &block, &wrong_cap) else {
        panic!("non-covering cap must be refused");
    };
    assert!(
        e.msg.contains("outside the cap coverage"),
        "non-covering credential must be refused: got {}",
        e.msg
    );

    // The covering credential executes with the TrustedSkip switches.
    let cred = TrustCred::HostReplay(
        HostReplayCredential::from_pairs(cid, ghash, vec![(1u64, hash)]).unwrap(),
    );
    let cap = eng.cap_trusted(cred).expect("covering credential accepted");
    let product = eng
        .execute_block(parent, &block, &cap)
        .expect("covered trusted execution succeeds");
    assert_eq!(
        product.mode,
        ExecMode::Sync,
        "TrustedSkip maps to the Sync switches"
    );
    let receipts = product.step.receipts().expect("block receipts enabled");
    assert!(receipts.transactions[1]
        .events.iter().any(|e|matches!(EventData::decode(e,eng.address_policy().context()).unwrap(),EventData::Log(log) if log.topic=="skip-probe")));
}

#[test]
fn strict_only_actions_reject_the_trusted_path() {
    let (eng, _storage, genesis_view) = setup(LeafEngineConfig::new());
    let parent = eng.durable_snapshot();

    let note = note_tx(&leaf_account(1), 5, 1, 10).unwrap();
    let block = build_block(genesis_view.hash(), 1, 10, prelude(miner(), 10), vec![note]);
    let (cid, ghash) = eng.identity();
    let cred = TrustCred::HostReplay(
        HostReplayCredential::from_pairs(cid, ghash, vec![(1u64, block.hash())]).unwrap(),
    );
    let cap = eng.cap_trusted(cred).expect("covering credential accepted");
    let foreign = TrustCred::HostReplay(
        HostReplayCredential::from_pairs(cid ^ 1, ghash, vec![(1u64, block.hash())]).unwrap(),
    );
    let Err(e) = eng.cap_trusted(foreign) else {
        panic!("foreign-identity credential must be refused");
    };
    assert!(
        e.msg.contains("identity"),
        "foreign credential must fail identity binding: got {}",
        e.msg
    );
    let Err(e) = eng.execute_block(parent, &block, &cap) else {
        panic!("strict-only action must reject the trusted path");
    };
    assert!(
        e.msg.contains("TrustedSkip switches"),
        "strict-only action must reject the trusted path: got {}",
        e.msg
    );
}

#[test]
fn independent_validation_and_execution_stages_leave_admission_untouched() {
    let rules = TestRules::new();
    let (eng, _storage, genesis_view) = setup(LeafEngineConfig::new());
    let parent = eng.durable_snapshot();
    let history = TestHistory {
        genesis: Arc::clone(&genesis_view),
    };
    let hooks = TestHooks::new();
    let validation = chain::BlockValidation::new(Arc::clone(&rules), eng.mint_params());

    let block = build_block(genesis_view.hash(), 1, 10, prelude(miner(), 10), vec![]);
    validation.validate_stateless(&block).unwrap();
    validation
        .validate_parent(
            &block,
            genesis_view.as_ref(),
            &history,
            VALIDATION_TIME,
            eng.flags_at(1),
        )
        .unwrap();
    let outcome = eng
        .execute_block(Arc::clone(&parent), &block, &eng.cap_strict())
        .unwrap();
    assert_eq!(rules.calls(), (1, 1, 0));
    validation
        .verify_after_state(
            &block,
            &engine::overlay::SnapshotReader::new(
                outcome.snapshot,
                chain_policy::ChainPolicy::from_bits(1, chain_policy::Signer::Version(0))
                    .unwrap()
                    .context(),
            ),
            &engine::overlay::SnapshotReader::new(
                parent,
                chain_policy::ChainPolicy::from_bits(1, chain_policy::Signer::Version(0))
                    .unwrap()
                    .context(),
            ),
        )
        .unwrap();
    assert_eq!(rules.calls(), (1, 1, 1));
    assert_eq!(hooks.counts(), (0, 0, 0, 0));
}

#[test]
fn host_sequence_probe_rejection_blocks_the_commit() {
    let rules = TestRules::new();
    let (eng, storage, genesis_view) = setup(LeafEngineConfig::new());
    let parent = storage.durable_snapshot();
    let history = TestHistory {
        genesis: Arc::clone(&genesis_view),
    };
    let hooks = TestHooks::new();

    let block = build_block(genesis_view.hash(), 1, 10, prelude(miner(), 10), vec![]);

    // arrive rejection: the host stops before any execution.
    hooks
        .probes
        .reject_arrive
        .store(true, std::sync::atomic::Ordering::SeqCst);
    let Err(e) = leaf::host_strict_sequence(
        &eng,
        &block,
        &genesis_view,
        parent.clone(),
        &history,
        &rules,
        &hooks,
    ) else {
        panic!("arrive rejection must stop the host sequence");
    };
    assert!(e.msg.contains("arrive"), "got {}", e.msg);
    assert_eq!(
        hooks.counts(),
        (1, 0, 0, 0),
        "arrive rejection stops the sequence"
    );
    hooks
        .probes
        .reject_arrive
        .store(false, std::sync::atomic::Ordering::SeqCst);

    // after_execute rejection: the tentative product is discarded and the
    // durable base never moves.
    hooks
        .probes
        .reject_after
        .store(true, std::sync::atomic::Ordering::SeqCst);
    let Err(e) = leaf::host_strict_sequence(
        &eng,
        &block,
        &genesis_view,
        parent.clone(),
        &history,
        &rules,
        &hooks,
    ) else {
        panic!("after_execute rejection must discard the product");
    };
    assert!(e.msg.contains("after_execute"), "got {}", e.msg);
    assert_eq!(
        hooks.counts(),
        (2, 1, 1, 1),
        "the after probe saw every earlier phase"
    );
    assert_eq!(storage.durable_snapshot().bind().height, 0);
    hooks
        .probes
        .reject_after
        .store(false, std::sync::atomic::Ordering::SeqCst);

    // The clean pass calls all four hooks once (fresh probe counters).
    let hooks = TestHooks::new();
    let product = leaf::host_strict_sequence(
        &eng,
        &block,
        &genesis_view,
        parent,
        &history,
        &rules,
        &hooks,
    )
    .expect("clean pass");
    assert_eq!(hooks.counts(), (1, 1, 1, 1));
    commit_product(&storage, product).expect("commit after the clean pass");
    assert_eq!(storage.durable_snapshot().bind().height, 1);
}
