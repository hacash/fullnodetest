use crate::*;

#[test]
fn import_preserves_updates_and_deletions_across_batches_and_reopen() {
    let path = ScratchDir::new();
    let engine = Engine::open(
        LeafEngineConfig::new(),
        db::open(&path.0, "test", db::Backend::Redb, false, true).unwrap(),
    )
    .unwrap();
    let blocks = blocks(
        engine.identity().1,
        &[
            (0, 1),
            (1, 2),
            (2, 3),
            (3, 0),
            (0, 4),
            (4, 5),
            (5, 0),
            (0, 6),
            (6, 7),
        ],
        true,
    );
    // The strict reference executes every step against its actual parent overlay.
    let mut reference = engine.durable_snapshot();
    for block in &blocks {
        reference = engine
            .execute_block(reference, block, &engine.cap_strict())
            .unwrap()
            .snapshot;
    }
    let report = import(&engine, &blocks);
    assert_eq!(
        (report.blocks, report.transactions, report.commits),
        (9, 18, 5)
    );
    assert_eq!(report.durable, reference.bind());
    assert_eq!(engine.durable_snapshot().id(), reference.id());
    assert_probe(&engine, 7);
    let expected_id = reference.id();
    drop(reference);
    drop(engine);

    let reopened = Engine::open(
        LeafEngineConfig::new(),
        db::open(&path.0, "test", db::Backend::Redb, false, true).unwrap(),
    )
    .unwrap();
    assert_eq!(reopened.durable_snapshot().id(), expected_id);
    assert_probe(&reopened, 7);
    for block in &blocks {
        let height = block.block().header.height;
        assert_eq!(reopened.stable_hash(height).unwrap(), Some(block.hash()));
        assert_eq!(
            reopened.read_block(&block.hash()).unwrap().unwrap().bytes(),
            block.bytes()
        );
    }
}

#[test]
fn fast_sync_skips_signature_preparation_for_trusted_bodies() {
    let engine = Engine::open(LeafEngineConfig::new(), MemStorage::new()).unwrap();
    let blocks = blocks(engine.identity().1, &[(0, 1)], false);
    let initial = engine.durable_snapshot();
    let error = engine
        .execute_block(initial.clone(), &blocks[0], &engine.cap_strict())
        .err()
        .expect("strict execution must reject the unsigned transaction");
    assert!(error.msg.contains("signature"), "{error}");
    assert_eq!(engine.durable_snapshot().id(), initial.id());

    let report = import(&engine, &blocks);
    assert_eq!(report.durable.block_hash, blocks[0].hash());
    assert_probe(&engine, 1);
}

#[test]
fn bad_body_stops_at_the_last_complete_commit_and_can_resume_on_reopen() {
    let path = ScratchDir::new();
    let engine = Engine::open(
        LeafEngineConfig::new(),
        db::open(&path.0, "test", db::Backend::Redb, false, true).unwrap(),
    )
    .unwrap();
    let blocks = blocks(
        engine.identity().1,
        &[(0, 1), (1, 2), (2, 0), (0, 4), (4, 5)],
        true,
    );
    let error = fast_sync(&engine, coverage(&engine, &blocks), OPTIONS, |height, _| {
        let index = if height == 4 {
            0
        } else {
            (height - 1) as usize
        };
        Ok(FastBody::Import(blocks[index].bytes()))
    })
    .unwrap_err();
    assert!(error.is(codes::IDENTITY_MISMATCH), "{error}");
    assert_eq!(engine.durable_snapshot().bind().height, 2);
    assert_probe(&engine, 2);
    assert_eq!(engine.stable_hash(3).unwrap(), None);
    assert!(engine.read_block(&blocks[2].hash()).unwrap().is_none());
    drop(engine);

    let reopened = Engine::open(
        LeafEngineConfig::new(),
        db::open(&path.0, "test", db::Backend::Redb, false, true).unwrap(),
    )
    .unwrap();
    assert_eq!(
        reopened.durable_snapshot().bind().block_hash,
        blocks[1].hash()
    );
    let resumed = import(&reopened, &blocks[2..]);
    assert_eq!((resumed.blocks, resumed.commits), (3, 2));
    assert_eq!(resumed.durable.block_hash, blocks[4].hash());
    assert_probe(&reopened, 5);
}

#[test]
fn external_finality_survives_restart_and_state_version_rebuild() {
    use base::consensus::LongestHeightForkChoice;
    use chain::{Chain, Finality, ParentBind};
    use leaf::{LeafChain, TestHooks, TestRules, VALIDATION_TIME};

    let path = ScratchDir::new();
    let db = db::Database::new(&path.0, db::Backend::Redb, false, true).unwrap();
    let boot = |version, anchor| {
        Chain::<LeafChain>::boot(
            &db,
            version,
            LeafEngineConfig::new,
            TestRules::new(),
            TestHooks::new(),
            LongestHeightForkChoice,
            Finality::External(anchor),
            || false,
        )
    };
    let genesis = ParentBind {
        height: 0,
        block_hash: leaf::genesis_ref().unwrap().hash(),
    };
    let blocks = blocks(genesis.block_hash, &[(0, 1), (1, 2), (2, 3), (3, 4)], true);
    let anchor = ParentBind {
        height: 1,
        block_hash: blocks[0].hash(),
    };
    let mut chain = boot(1, genesis).unwrap();
    let range: Vec<_> = blocks[..3]
        .iter()
        .map(|b| chain.codec().decode_block(b.bytes()).unwrap())
        .collect();
    chain
        .sync_network_blocks(&range, OPTIONS, || VALIDATION_TIME)
        .unwrap();
    assert_eq!(chain.stable().unwrap(), genesis);
    chain.confirm_external(anchor).unwrap();
    drop(chain);
    assert!(boot(1, genesis).is_err());
    assert_eq!(boot(1, anchor).unwrap().stable().unwrap(), anchor);
    let wrong = ParentBind {
        height: 1,
        block_hash: blocks[1].hash(),
    };
    assert!(boot(2, wrong).is_err());
    let mut rebuilt = boot(2, anchor).unwrap();
    assert!(rebuilt.confirm_external(genesis).is_err());
    assert_eq!(rebuilt.stable().unwrap(), anchor);
    assert_eq!(rebuilt.head().unwrap().height, 3);
    rebuilt
        .submit_and_checkpoint(blocks[3].bytes(), VALIDATION_TIME)
        .unwrap();
    assert_eq!(rebuilt.stable().unwrap(), anchor);
    drop(rebuilt);
    let next = ParentBind {
        height: 2,
        block_hash: blocks[1].hash(),
    };
    assert_eq!(boot(2, next).unwrap().stable().unwrap(), next);
}

#[test]
fn persistent_receipts_restart_prune_resume_and_offline_rebuild() {
    use base::consensus::LongestHeightForkChoice;
    use chain::{Chain, Finality, ParentBind};
    use engine::receipts::{Features, ReceiptConfig, FEE, GAS};
    use engine::storage::BootStore;
    use leaf::{LeafChain, TestHooks, TestRules, VALIDATION_TIME};
    let root = ScratchDir::new();
    let db = db::Database::new(&root.0, db::Backend::Redb, false, true)
        .unwrap()
        .with_receipts(Some(ReceiptConfig {
            open_height: 1,
            keep_blocks: 0,
            features: Features::from_groups([GAS, FEE]),
        }));
    let boot = |anchor| {
        Chain::<LeafChain>::boot(
            &db,
            1,
            LeafEngineConfig::new,
            TestRules::new(),
            TestHooks::new(),
            LongestHeightForkChoice,
            Finality::External(anchor),
            || false,
        )
        .unwrap()
    };
    let genesis = ParentBind {
        height: 0,
        block_hash: leaf::genesis_ref().unwrap().hash(),
    };
    let blocks = blocks(genesis.block_hash, &[(0, 1), (1, 2)], true);
    let mut anchor = genesis;
    let mut expected = Vec::new();
    for (index, block) in blocks.iter().enumerate() {
        let mut chain = boot(anchor);
        chain
            .submit_and_checkpoint(block.bytes(), VALIDATION_TIME)
            .unwrap();
        anchor = chain.head().unwrap();
        chain.confirm_external(anchor).unwrap();
        let record = chain.reader().receipts(anchor.height).unwrap().unwrap();
        assert!(!record.transactions[1].events.is_empty());
        drop(chain);
        let store = db.open(1).unwrap();
        assert_eq!(
            store
                .load_receipts(anchor.height, &block.hash())
                .unwrap()
                .as_ref(),
            Some(&record)
        );
        expected.push(record);
        if index == 0 {
            store.prune_receipts(2).unwrap();
        }
        assert!(store.load_receipts(1, &blocks[0].hash()).unwrap().is_none());
    }
    Chain::<LeafChain>::rebuild_receipts(&db, 1, LeafEngineConfig::new, || false, |_| {}).unwrap();
    let store = db.open(1).unwrap();
    for (i, record) in expected.iter().enumerate() {
        let rebuilt = store
            .load_receipts(i as u64 + 1, &blocks[i].hash())
            .unwrap()
            .unwrap();
        assert_eq!(&rebuilt, record);
    }
}
