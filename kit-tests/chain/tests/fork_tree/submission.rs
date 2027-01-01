use crate::*;

#[test]
fn receipts_and_canonical_block_reads_follow_live_submission() {
    use leaf::NOTE_EVENT;
    let genesis = genesis_ref().unwrap();
    let first = block(&genesis, 10, 1);
    for expected in [&[][..], &[LOG_KIND], &[NOTE_EVENT], &[LOG_KIND, NOTE_EVENT]] {
        let receipt_config = (!expected.is_empty()).then(|| ReceiptConfig {
            open_height: 1,
            keep_blocks: 0,
            features: Features::new(expected.iter().map(|kind| kind.selector())),
        });
        let storage = MemStorage::with_receipts(receipt_config.clone());
        let mut chain = open(storage.clone(), TestHooks::new());
        let reader = chain.reader();
        assert_eq!(reader.block(None).unwrap().unwrap().hash(), genesis.hash());
        assert!(reader.block(Some(1)).unwrap().is_none());

        let decoded = chain.codec().decode_block(first.bytes()).unwrap();
        let outcome = chain
            .submit_network_block(&decoded, VALIDATION_TIME)
            .unwrap();
        assert_eq!(outcome, SubmitOutcome::Connected(decoded.bind()));
        assert_eq!(chain.checkpoint().unwrap(), decoded.bind());
        let receipts = reader.receipts(1).unwrap();
        if receipt_config.is_some() {
            let record = receipts.as_ref().expect("block receipts enabled");
            assert_eq!(record.block_hash, first.hash());
            assert_eq!(record.transactions.len(), first.block().txs.len());
            assert_eq!(record.transactions[0].events.len(), 0);
            let events = &record.transactions[1].events;
            assert!(events.iter().map(|e| e.kind).eq(expected.iter().copied()));
            let policy = LeafEngineConfig::new().address_policy;
            let copy = engine::receipts::BlockReceipts::decode(&record.encode()).unwrap();
            assert_eq!(&copy, record.as_ref());
            for event in events.iter() {
                assert_eq!(event.path.as_slice(), [0]);
                match EventData::decode(event, policy.context()).unwrap() {
                    EventData::Log(log) => {
                        assert_eq!(log.topic, "note");
                        assert_eq!(log.data, [1]);
                    }
                    EventData::Extension { kind, data } => {
                        assert_eq!(kind, NOTE_EVENT);
                        assert_eq!(data, [0xff, 1]);
                    }
                    other => panic!("unexpected event {other:?}"),
                }
            }
        } else {
            assert!(receipts.is_none());
        }
        assert_eq!(
            chain
                .tree()
                .unwrap()
                .read_head(|head| head.get(&note_key(1)))
                .unwrap(),
            Some(vec![1])
        );
        assert_eq!(reader.block(None).unwrap().unwrap().hash(), first.hash());
        assert_eq!(
            reader.block(Some(0)).unwrap().unwrap().hash(),
            genesis.hash()
        );
        assert!(reader.block(Some(2)).unwrap().is_none());

        let checkpoint = storage.checkpoint();
        let outcome = chain
            .submit_network_block(&decoded, VALIDATION_TIME)
            .unwrap();
        assert_eq!(outcome, SubmitOutcome::AlreadyKnown(decoded.bind()));
        assert_eq!(reader.receipts(1).unwrap(), receipts);
        assert_eq!(storage.checkpoint(), checkpoint);
    }
}

#[test]
fn fast_network_sync_uses_strict_execution_for_a_competing_branch() {
    let genesis = genesis_ref().unwrap();
    let candidate = block(&genesis, 20, 2);
    let options = SyncOptions {
        precheck_workers: 1,
        max_in_flight: 1,
        checkpoint_every: 1,
    };

    let mut linear = open(MemStorage::new(), TestHooks::new());
    let decoded = linear.codec().decode_block(candidate.bytes()).unwrap();
    let range = std::slice::from_ref(&decoded);
    let error = linear
        .sync_network_blocks_with_mode(range, options, || VALIDATION_TIME, true)
        .unwrap_err();
    assert!(error.to_string().contains("strict-only action"), "{error}");
    assert_eq!(linear.head().unwrap().block_hash, genesis.hash());

    let strict = linear
        .sync_network_blocks(range, options, || VALIDATION_TIME)
        .unwrap();
    assert_eq!(strict.connected, 1);
    assert_eq!(strict.head, decoded.bind());

    let mut forked = open(MemStorage::new(), TestHooks::new());
    let sibling = block(&genesis, 10, 1);
    submit(&mut forked, &sibling);
    forked.select_head(&sibling.hash()).unwrap();
    assert_eq!(forked.head().unwrap().block_hash, sibling.hash());

    let competing = forked.codec().decode_block(candidate.bytes()).unwrap();
    let fork_report = forked
        .sync_network_blocks_with_mode(
            std::slice::from_ref(&competing),
            options,
            || VALIDATION_TIME,
            true,
        )
        .unwrap();
    assert_eq!(fork_report.connected, 1);
    assert_eq!(fork_report.head, competing.bind());
    assert_eq!(
        forked
            .tree()
            .unwrap()
            .read_head(|head| head.get(&note_key(2)))
            .unwrap(),
        Some(vec![1])
    );
}

#[test]
fn precheck_uses_selected_next_height_across_reselection() {
    let mut kit = LeafEngineConfig::new();
    kit.require_chain_id_from = Some(2);
    let engine = Engine::open(kit, MemStorage::new()).unwrap();
    let mut chain =
        Chain::<LiveChain>::open(engine, TestRules::new(), TestHooks::new(), BranchScore).unwrap();
    let genesis = genesis_ref().unwrap();
    let a1 = block(&genesis, 10, 1);
    let api = chain.api();
    let raw = note_tx(&leaf_account(1), 2, 1, 20).unwrap().bytes();
    assert!(api.precheck_transaction(raw.clone()).is_ok());
    submit(&mut chain, &a1);
    chain.select_head(&a1.hash()).unwrap();
    assert!(api.precheck_transaction(raw.clone()).is_err());
    chain.select_head(&genesis.hash()).unwrap();
    assert!(api.precheck_transaction(raw).is_ok());
}

#[test]
fn typed_seal_uses_configured_hash_and_known_block_checks_the_published_index() {
    let mut chain = open(MemStorage::new(), TestHooks::new());
    let genesis = genesis_ref().unwrap();
    let first = block(&genesis, 10, 1);
    let successor = block(&first, 20, 2);
    let fork = block(&genesis, 30, 3);
    let mut candidate = first.block().clone();
    candidate.header.tx_count = 1;
    candidate.header.mrkl_root = Hash::default();
    let sealed = chain.codec().seal_block(candidate.clone()).unwrap();
    assert_eq!(sealed.bytes(), first.bytes());
    assert_eq!(sealed.bind().block_hash, first.hash());
    candidate.header.height = field::Uint5::MAX + 1;
    assert!(chain
        .codec()
        .seal_block(candidate)
        .err()
        .unwrap()
        .is(sys::codes::INVALID_FORMAT));
    assert!(!chain.known_block(sealed.bind()).unwrap());
    assert_eq!(
        chain
            .submit_network_block(&sealed, VALIDATION_TIME)
            .unwrap(),
        SubmitOutcome::Connected(sealed.bind())
    );
    assert!(chain.known_block(sealed.bind()).unwrap());
    assert_eq!(
        chain
            .submit_network_block(&sealed, VALIDATION_TIME)
            .unwrap(),
        SubmitOutcome::AlreadyKnown(sealed.bind())
    );
    assert!(!chain
        .known_block(chain::ParentBind {
            height: 2,
            ..sealed.bind()
        })
        .unwrap());

    let fork = chain.codec().seal_block(fork.block().clone()).unwrap();
    chain.submit_network_block(&fork, VALIDATION_TIME).unwrap();
    submit(&mut chain, &successor);
    chain.select_head(&successor.hash()).unwrap();
    let reader = chain.reader();
    assert!(reader
        .checkpointed_head_position()
        .unwrap_err()
        .is(chain::codes::READ_PUBLISHING));
    chain.advance_stable(&successor.hash()).unwrap();
    assert_eq!(
        reader.checkpointed_head_position().unwrap(),
        reader.head_position().unwrap()
    );
    assert!(chain.known_block(sealed.bind()).unwrap());
    assert!(!chain.known_block(fork.bind()).unwrap());
}

#[test]
fn cached_stats_follow_reselection_stable_windows_and_reopening() {
    let open = |storage: Arc<dyn Storage>, hooks| {
        let engine = Engine::open(LeafEngineConfig::new(), storage).unwrap();
        Chain::<LiveChain>::open_with_options(engine, TestRules::new(), hooks, BranchScore,
            chain::ChainOptions { recent_blocks: true, average_fee_purity: true, ..Default::default() }).unwrap()
    };
    let storage = MemStorage::new();
    let mut chain = open(storage.clone(), TestHooks::new()).with_confirmation_window(1);
    let genesis = genesis_ref().unwrap();
    let a = block(&genesis, 10, 1);
    let b = block(&genesis, 20, 2);
    let child = block(&b, 30, 3);
    assert!(chain.recent_blocks().unwrap().is_empty());
    for candidate in [&a, &b, &child] {
        submit(&mut chain, candidate);
    }
    for candidate in [&child, &a, &b, &child] {
        chain.select_head(&candidate.hash()).unwrap();
        let recent = chain.recent_blocks().unwrap();
        assert_eq!(recent[0].hash, candidate.hash());
        assert_eq!(recent[0].arrive, VALIDATION_TIME);
        assert_eq!(recent.len() as u64, candidate.header().height);
        assert_eq!(chain.fee_samples().unwrap().len(), recent.len());
    }
    chain.advance_stable(&child.hash()).unwrap();
    assert_eq!(chain.recent_blocks().unwrap().len(), 1);
    assert_eq!(chain.fee_samples().unwrap().len(), 2);
    drop(chain);
    let reopened = open(storage, TestHooks::new()).with_confirmation_window(2);
    let recent = reopened.recent_blocks().unwrap();
    assert_eq!(
        recent.iter().map(|block| block.hash).collect::<Vec<_>>(),
        [child.hash(), b.hash()]
    );
    assert!(recent.iter().all(|block| block.arrive == 0));
}
