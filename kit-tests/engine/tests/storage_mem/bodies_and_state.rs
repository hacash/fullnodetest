use crate::*;

#[test]
fn bodies_idempotent_and_validated() {
    let store = new_store();
    let d0 = init_store(&store, GENESIS, &[]);

    // Height 0 is never a stored body (genesis).
    let err = store.put_body(0, &H1, b"genesis-body".to_vec()).fail_err();
    assert!(err.is(codes::COMMIT_REJECTED), "height 0 body: {err:?}");

    store
        .put_body(7, &H1, b"body-v1".to_vec())
        .expect("put body");
    // Idempotent re-write with identical content.
    store
        .put_body(7, &H1, b"body-v1".to_vec())
        .expect("idempotent put body");
    assert_eq!(store.read_body(&H1).unwrap(), Some(b"body-v1".to_vec()));
    assert_eq!(store.read_body(&H2).unwrap(), None);

    // Batch bodies become visible together with the batch.
    let (s1, d1) = child_snapshot(&d0, 1, H1, &[(b"k", Some(b"1"))]);
    let batch = StorageBatch {
        steps: vec![step(d0.id(), H1, &d1)],
        bodies: vec![(1, H2, b"body-batch".to_vec())],
        meta_puts: Vec::new(),
        meta_dels: Vec::new(),
        state_marker: None,
    };
    store
        .commit_batch(d0.as_ref(), batch)
        .expect("commit with body");
    assert_eq!(store.read_body(&H2).unwrap(), Some(b"body-batch".to_vec()));
    let _ = s1;

    // Same hash with different bytes is corruption and rejects the batch.
    let (s2, d2) = child_snapshot(&store.durable_snapshot(), 2, H2, &[(b"k", Some(b"2"))]);
    let conflicting = StorageBatch {
        steps: vec![step(store.durable_snapshot().id(), H2, &d2)],
        bodies: vec![(2, H1, b"DIFFERENT".to_vec())],
        meta_puts: Vec::new(),
        meta_dels: Vec::new(),
        state_marker: None,
    };
    let err = store
        .commit_batch(store.durable_snapshot().as_ref(), conflicting)
        .fail_err();
    assert!(
        err.is(codes::STORAGE_CORRUPT),
        "body hash conflict: {err:?}"
    );
    assert_eq!(
        store.checkpoint().height(),
        1,
        "conflicting batch published nothing"
    );
    let _ = s2;
}

#[test]
fn scan_state_merges_fork_writes_with_tombstones() {
    let store = new_store();
    let d0 = init_store(&store, GENESIS, &[(b"a", b"1"), (b"b", b"2"), (b"c", b"3")]);

    // Two uncommitted levels above the durable base: write + tombstone.
    let (s1, _) = child_snapshot(&d0, 1, H1, &[(b"b", None), (b"d", Some(b"4"))]);
    let (s2, _) = child_snapshot(&s1, 2, H2, &[(b"c", Some(b"33")), (b"e", Some(b"5"))]);

    // The uncommitted child scans durable rows + its overlay chain.
    assert_eq!(
        scan(s2.as_ref(), &store),
        vec![
            (b"a".to_vec(), b"1".to_vec()),
            (b"c".to_vec(), b"33".to_vec()),
            (b"d".to_vec(), b"4".to_vec()),
            (b"e".to_vec(), b"5".to_vec()),
        ]
    );
    assert_eq!(
        scan(s1.as_ref(), &store),
        vec![
            (b"a".to_vec(), b"1".to_vec()),
            (b"c".to_vec(), b"3".to_vec()),
            (b"d".to_vec(), b"4".to_vec()),
        ]
    );
    // The durable base itself is untouched by fork writes.
    assert_eq!(
        scan(d0.as_ref(), &store),
        vec![
            (b"a".to_vec(), b"1".to_vec()),
            (b"b".to_vec(), b"2".to_vec()),
            (b"c".to_vec(), b"3".to_vec()),
        ]
    );
}

/// Count root clones and actual tree node allocations. Even one rebuild
/// of all 50,000 rows would exceed the path-copy budget for this batch.
#[test]
fn commit_batch_clones_base_state_once_regardless_of_step_count() {
    use std::sync::atomic::Ordering as AtomicOrdering;
    let clones = || engine::COMMIT_BASE_STATE_CLONES.load(AtomicOrdering::SeqCst);
    let nodes = || engine::persist_map::PERSIST_NODE_ALLOCS.load(AtomicOrdering::Relaxed);

    let store = new_store();

    // 50k-row durable base (the fusion must make step count irrelevant to
    // the clone count, not just fast on small states).
    let rows: Vec<(Vec<u8>, Vec<u8>)> = (0..50_000u64)
        .map(|i| {
            (
                format!("base/{i:06}").into_bytes(),
                format!("v{i:06}").into_bytes(),
            )
        })
        .collect();
    store
        .initialize(
            rows,
            CommitMeta {
                height: 0,
                hash: GENESIS,
                marker: b"genesis".to_vec(),
            },
            Vec::new(),
        )
        .expect("initialize");
    let d0 = store.durable_snapshot();

    // 500 steps chained off the durable base in ONE batch: exactly ONE
    // base clone (the pre-fusion loop cloned the base once per step).
    let mut steps = Vec::new();
    let mut parent = d0.clone();
    for i in 1..=500u64 {
        let hash = block_hash(i, 0xF0);
        let key = format!("step/{i:06}");
        let value = format!("{i:06}");
        let (child, delta) = child_snapshot(
            &parent,
            i,
            hash,
            &[(key.as_bytes(), Some(value.as_bytes()))],
        );
        steps.push(step(parent.id(), hash, &delta));
        parent = child;
    }
    let before = clones();
    let start_nodes = nodes();
    let tip = commit_steps(&store, &d0, steps).expect("500-step commit");
    assert!(
        nodes() - start_nodes < 25_000,
        "batch rebuilt the state tree"
    );
    assert_eq!(get(&d0, b"step/000001"), None);
    assert_eq!(
        clones() - before,
        1,
        "500-step commit must clone the base root exactly once"
    );

    // The fused application is still semantically exact: chain id, last
    // writes, and untouched base rows all check out.
    assert_eq!(
        tip.id(),
        parent.id(),
        "durable id equals the last step child"
    );
    assert_eq!(get(&tip, b"step/000001"), Some(b"000001".to_vec()));
    assert_eq!(get(&tip, b"step/000500"), Some(b"000500".to_vec()));
    assert_eq!(get(&tip, b"base/000049"), Some(b"v000049".to_vec()));
    assert_eq!(store.checkpoint().height(), 500);

    // Baseline: a 1-step commit on the moved tip also clones exactly once.
    let base = store.durable_snapshot();
    let before = clones();
    let (s1, d1) = child_snapshot(&base, 501, H1, &[(b"step/000501", Some(b"501"))]);
    let start_nodes = nodes();
    commit_steps(&store, &base, vec![step(base.id(), H1, &d1)]).expect("1-step commit");
    assert!(
        nodes() - start_nodes < 512,
        "single step rebuilt the state tree"
    );
    assert_eq!(
        clones() - before,
        1,
        "1-step commit clones the base root exactly once"
    );
    assert_eq!(store.checkpoint().height(), 501);
    let _ = s1;

    // Metadata-only commit: no base-state clone at all (state unchanged).
    let before = clones();
    let meta_only = StorageBatch {
        steps: Vec::new(),
        bodies: Vec::new(),
        meta_puts: vec![(b"idx".to_vec(), b"1".to_vec())],
        meta_dels: Vec::new(),
        state_marker: None,
    };
    store
        .commit_batch(store.durable_snapshot().as_ref(), meta_only)
        .expect("metadata-only commit");
    assert_eq!(
        clones() - before,
        0,
        "metadata-only commit does not clone the base state"
    );
}
