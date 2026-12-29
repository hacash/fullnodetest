use crate::*;

#[test]
fn template_history_stays_pinned_without_blocking_head_selection() {
    let mut chain = open(MemStorage::new(), TestHooks::new());
    let genesis = genesis_ref().unwrap();
    let left = block(&genesis, 10, 1);
    let right = block(&genesis, 20, 2);
    submit(&mut chain, &left);
    submit(&mut chain, &right);
    chain.select_head(&left.hash()).unwrap();
    let reader = chain.reader();
    let parent = chain.head_position().unwrap();
    let left_hash = left.hash();
    let left_header = left.header().clone();
    let (entered, ready) = mpsc::channel();
    let (resume, changed) = mpsc::channel();
    let worker = std::thread::spawn(move || {
        reader.with_head_history(|position, header, history| {
            assert_eq!(position, parent);
            assert_eq!(header, &left_header);
            entered.send(()).unwrap();
            changed.recv_timeout(Duration::from_secs(3)).unwrap();
            assert_eq!(history.block_at_height(1)?.unwrap().hash(), left_hash);
            Ok(())
        })
    });
    ready.recv_timeout(Duration::from_secs(3)).unwrap();
    chain.select_head(&right.hash()).unwrap();
    chain.select_head(&left_hash).unwrap();
    resume.send(()).unwrap();
    assert!(worker
        .join()
        .unwrap()
        .unwrap_err()
        .is(chain::codes::READ_HEAD_CHANGED));
}

#[test]
fn failed_stable_commit_requires_recovery_and_leaves_positions_unpublished() {
    let storage = MemStorage::new();
    let mut chain = open(Arc::clone(&storage), TestHooks::new());
    let genesis = genesis_ref().unwrap();
    let a1 = block(&genesis, 10, 1);
    submit(&mut chain, &a1);
    chain.select_head(&a1.hash()).unwrap();
    chain.save_checkpoint().unwrap();

    let positions = chain.positions().unwrap();
    let job = chain.prepare_commit(Some(&a1.hash())).unwrap();
    let base = storage.durable_snapshot();
    storage
        .commit_batch(
            base.as_ref(),
            StorageBatch {
                steps: Vec::new(),
                bodies: Vec::new(),
                meta_puts: vec![(b"test-marker".to_vec(), vec![1])],
                meta_dels: Vec::new(),
                state_marker: None,
            },
        )
        .unwrap();

    let error = chain.publish_commit(job.write()).unwrap_err();
    assert!(error.is(engine::codes::COMMIT_BASE_STALE));
    assert_eq!(chain.positions().unwrap(), positions);
    assert!(chain
        .tree()
        .unwrap()
        .read_head(|_| Ok(()))
        .unwrap_err()
        .is(chain::codes::READ_PUBLICATION_FAILED));
    drop(chain);

    let reopened = open(storage, TestHooks::new());
    assert_eq!(reopened.head().unwrap(), positions.head);
    assert_eq!(reopened.stable().unwrap(), positions.stable);
}

#[test]
fn detached_checkpoint_reopens_both_branches_and_stable_prunes_conflicts() {
    struct Cleanup(std::path::PathBuf);
    impl Drop for Cleanup {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
    let path = Cleanup(std::env::temp_dir().join(format!(
        "hacash-configured-chain-{}-{:?}",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap(),
    )));
    let storage = db::open(&path.0, "test", db::Backend::Redb, false, true).unwrap();
    let genesis = genesis_ref().unwrap();
    let a1 = block(&genesis, 10, 1);
    let a2 = block(&a1, 20, 2);
    let b2 = block(&a1, 30, 3);
    let conflict = block(&genesis, 11, 4);
    let b3 = block(&b2, 40, 5);
    let hooks = TestHooks::new();
    let mut chain = open(Arc::clone(&storage), hooks.clone());
    for candidate in [&a1, &a2, &conflict, &b2] {
        submit(&mut chain, candidate);
    }
    assert_eq!(chain.head().unwrap().height, 0);
    assert_eq!(chain.select_best().unwrap().block_hash, b2.hash());
    assert_eq!(score(&mut chain, a2.hash()), ForkChoiceKey::from_height(30));

    let captured = chain.prepare_commit(None).unwrap();
    chain.select_head(&a2.hash()).unwrap();
    let receipt = std::thread::spawn(move || captured.write()).join().unwrap();
    chain.publish_commit(receipt).unwrap();
    let positions = chain.positions().unwrap();
    assert_eq!(positions.head.block_hash, a2.hash());
    assert_eq!(positions.checkpoint.block_hash, b2.hash());
    assert_eq!(positions.stable.block_hash, genesis.hash());
    assert!(chain.advance_stable(&conflict.hash()).is_err());
    let recovered = open(Arc::clone(&storage), TestHooks::new());
    assert_eq!(recovered.head().unwrap().block_hash, b2.hash());
    assert!(recovered
        .tree()
        .unwrap()
        .read_branch(&a2.hash(), |_| Ok(()))
        .is_ok());
    drop(recovered);

    let next = chain.prepare_commit(Some(&a1.hash())).unwrap();
    let tree = chain.tree().unwrap();
    assert!(tree
        .read_head(|_| Ok(()))
        .unwrap_err()
        .is(chain::codes::READ_PUBLISHING));
    assert!(chain.select_head(&b2.hash()).is_err());
    chain.publish_commit(next.write()).unwrap();
    assert_eq!(chain.stable().unwrap().block_hash, a1.hash());
    assert!(chain.select_head(&conflict.hash()).is_err());
    assert!(chain.advance_stable(&genesis.hash()).is_err());
    drop(tree);
    drop(chain);
    drop(storage);

    let pre_recovery_calls = hooks.counts();
    let storage = db::open(&path.0, "test", db::Backend::Redb, false, true).unwrap();
    let mut chain = open(storage, hooks.clone());
    assert_eq!(hooks.counts(), pre_recovery_calls);
    assert_eq!(chain.head().unwrap().block_hash, a2.hash());
    assert_eq!(chain.checkpoint().unwrap().block_hash, a2.hash());
    assert_eq!(chain.stable().unwrap().block_hash, a1.hash());
    assert!(chain.select_head(&conflict.hash()).is_err());
    assert_eq!(score(&mut chain, b2.hash()), ForkChoiceKey::from_height(40));
    assert_eq!(chain.select_best().unwrap().block_hash, b2.hash());
    let tree = chain.tree().unwrap();
    assert_eq!(
        tree.read_head(|view| {
            assert_eq!(view.block_at_height(0)?.unwrap().hash(), genesis.hash());
            assert_eq!(view.block_at_height(1)?.unwrap().hash(), a1.hash());
            assert_eq!(view.get(&note_key(1))?, Some(vec![1]));
            assert_eq!(view.get(&note_key(2))?, None);
            view.get(&note_key(3))
        })
        .unwrap(),
        Some(vec![1]),
    );

    hooks.probes.defer_after_height.store(3, Ordering::Relaxed);
    assert!(matches!(
        chain.submit_block(b3.bytes(), VALIDATION_TIME).unwrap(),
        SubmitOutcome::Deferred(deferred) if deferred.retry_at == VALIDATION_TIME + 1
    ));
    assert!(tree.read_branch(&b3.hash(), |_| Ok(())).is_err());
    assert_eq!(tree.read_head(|view| view.get(&note_key(5))).unwrap(), None);
    hooks.probes.defer_after_height.store(0, Ordering::Relaxed);
    submit(&mut chain, &b3);
    assert_eq!(
        score(&mut chain, b3.hash()),
        ForkChoiceKey::from_height(180)
    );
    assert!(matches!(
        chain.submit_block(a1.bytes(), VALIDATION_TIME).unwrap(),
        SubmitOutcome::AlreadyKnown(_),
    ));
}

#[test]
fn optimistic_reads_pin_ancestors_and_reject_changed_head_and_root() {
    let mut chain = open(MemStorage::new(), TestHooks::new());
    let genesis = genesis_ref().unwrap();
    let a1 = block(&genesis, 10, 1);
    let b1 = block(&genesis, 20, 2);
    let a2 = block(&a1, 30, 3);
    for candidate in [&a1, &b1, &a2] {
        submit(&mut chain, candidate);
    }
    chain.select_head(&a2.hash()).unwrap();
    let tree = chain.tree().unwrap();

    let read_during = |branch: Option<Hash>, change: &mut dyn FnMut()| {
        let tree = Arc::clone(&tree);
        let (started, entered) = mpsc::channel();
        let (resume, ready) = mpsc::channel();
        let read = std::thread::spawn(move || {
            let wait = |view: &chain::ForkRead<'_, LeafEngineConfig>| {
                let value = view.get(&note_key(3))?;
                started.send(()).unwrap();
                ready.recv().unwrap();
                Ok(value)
            };
            match branch {
                Some(hash) => tree.read_branch(&hash, wait),
                None => tree.read_head(wait),
            }
        });
        entered.recv().unwrap();
        change();
        resume.send(()).unwrap();
        read.join().unwrap()
    };

    let changed = read_during(None, &mut || {
        chain.select_head(&b1.hash()).unwrap();
        chain.select_head(&a2.hash()).unwrap();
    });
    assert!(changed.unwrap_err().is(chain::codes::READ_HEAD_CHANGED));

    let switched = read_during(Some(a2.hash()), &mut || {
        chain.select_head(&b1.hash()).unwrap();
    });
    assert_eq!(switched.unwrap(), Some(vec![1]));

    chain.select_head(&a2.hash()).unwrap();
    let root_changed = read_during(Some(a2.hash()), &mut || {
        chain.advance_stable(&a1.hash()).unwrap();
    });
    assert!(root_changed
        .unwrap_err()
        .is(chain::codes::READ_ROOT_CHANGED));
    assert!(tree
        .read_branch(&b1.hash(), |_| Ok(()))
        .unwrap_err()
        .is(chain::codes::READ_BRANCH_DISCONNECTED));
}
