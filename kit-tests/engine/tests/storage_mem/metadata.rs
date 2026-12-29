use crate::*;

#[test]
fn metadata_only_batches() {
    let store = new_store();
    let d0 = init_store(&store, GENESIS, &[(b"a", b"1")]);

    // Pure metadata batch: state id unchanged, generation moves.
    let meta_batch = StorageBatch {
        steps: Vec::new(),
        bodies: Vec::new(),
        meta_puts: vec![(b"idx".to_vec(), b"1".to_vec())],
        meta_dels: Vec::new(),
        state_marker: None,
    };
    store
        .commit_batch(d0.as_ref(), meta_batch)
        .expect("meta-only commit");
    let stale = store.commit_batch(
        d0.as_ref(),
        StorageBatch {
            steps: Vec::new(),
            bodies: Vec::new(),
            meta_puts: vec![(b"idx".to_vec(), b"stale".to_vec())],
            meta_dels: Vec::new(),
            state_marker: None,
        },
    );
    assert!(
        stale.fail_err().is(codes::COMMIT_BASE_STALE),
        "metadata-only keeps the snapshot id, so generation must reject the stale handle"
    );
    let cp = store.checkpoint();
    assert_eq!(cp.generation(), 1);
    assert_eq!(cp.snapshot(), d0.id(), "metadata-only keeps the state id");
    assert_eq!(cp.height(), 0);
    assert_eq!(store.read_meta(b"idx").unwrap(), Some(b"1".to_vec()));
    assert_eq!(get(&store.durable_snapshot(), b"a"), Some(b"1".to_vec()));

    // Meta delete wins visibility.
    let del_batch = StorageBatch {
        steps: Vec::new(),
        bodies: Vec::new(),
        meta_puts: Vec::new(),
        meta_dels: vec![b"idx".to_vec()],
        state_marker: None,
    };
    store
        .commit_batch(store.durable_snapshot().as_ref(), del_batch)
        .expect("meta del");
    assert_eq!(store.read_meta(b"idx").unwrap(), None);

    // Marker update with correct (unchanged) identity is legal.
    let marker_batch = StorageBatch {
        steps: Vec::new(),
        bodies: Vec::new(),
        meta_puts: Vec::new(),
        meta_dels: Vec::new(),
        state_marker: Some(CommitMeta {
            height: 0,
            hash: GENESIS,
            marker: b"checkpoint-root".to_vec(),
        }),
    };
    store
        .commit_batch(store.durable_snapshot().as_ref(), marker_batch)
        .expect("marker-only commit");
    assert_eq!(store.checkpoint().generation(), 3);

    // Tampering with the state identity via a metadata-only marker is
    // refused.
    let tamper = StorageBatch {
        steps: Vec::new(),
        bodies: Vec::new(),
        meta_puts: Vec::new(),
        meta_dels: Vec::new(),
        state_marker: Some(CommitMeta {
            height: 9,
            hash: H1,
            marker: b"evil".to_vec(),
        }),
    };
    let err = store
        .commit_batch(store.durable_snapshot().as_ref(), tamper)
        .fail_err();
    assert!(err.is(codes::COMMIT_REJECTED), "marker tamper: {err:?}");
}

#[test]
fn empty_and_bodies_only_batches_rejected() {
    let store = new_store();
    let d0 = init_store(&store, GENESIS, &[]);

    let empty = StorageBatch {
        steps: Vec::new(),
        bodies: Vec::new(),
        meta_puts: Vec::new(),
        meta_dels: Vec::new(),
        state_marker: None,
    };
    let err = store.commit_batch(d0.as_ref(), empty).fail_err();
    assert!(err.is(codes::COMMIT_REJECTED), "empty batch: {err:?}");

    // Bodies alone change no state and no metadata: rejected.
    let bodies_only = StorageBatch {
        steps: Vec::new(),
        bodies: vec![(1, H1, b"body".to_vec())],
        meta_puts: Vec::new(),
        meta_dels: Vec::new(),
        state_marker: None,
    };
    let err = store.commit_batch(d0.as_ref(), bodies_only).fail_err();
    assert!(err.is(codes::COMMIT_REJECTED), "bodies-only batch: {err:?}");
    assert_eq!(store.checkpoint().generation(), 0);
}

#[test]
fn state_marker_must_agree_with_steps() {
    let store = new_store();
    let d0 = init_store(&store, GENESIS, &[]);

    let (_s1, d1) = child_snapshot(&d0, 1, H1, &[(b"k", Some(b"1"))]);
    let st1 = step(d0.id(), H1, &d1);

    // Wrong height / hash in the marker contradicts the committed steps.
    let bad = StorageBatch {
        steps: vec![st1.clone()],
        bodies: Vec::new(),
        meta_puts: Vec::new(),
        meta_dels: Vec::new(),
        state_marker: Some(CommitMeta {
            height: 2,
            hash: H1,
            marker: b"m".to_vec(),
        }),
    };
    let err = store.commit_batch(d0.as_ref(), bad).fail_err();
    assert!(
        err.is(codes::COMMIT_REJECTED),
        "marker height mismatch: {err:?}"
    );

    let bad2 = StorageBatch {
        steps: vec![st1.clone()],
        bodies: Vec::new(),
        meta_puts: Vec::new(),
        meta_dels: Vec::new(),
        state_marker: Some(CommitMeta {
            height: 1,
            hash: H2,
            marker: b"m".to_vec(),
        }),
    };
    let err = store.commit_batch(d0.as_ref(), bad2).fail_err();
    assert!(
        err.is(codes::COMMIT_REJECTED),
        "marker hash mismatch: {err:?}"
    );

    // The agreeing marker publishes with the batch.
    let ok = StorageBatch {
        steps: vec![st1],
        bodies: Vec::new(),
        meta_puts: Vec::new(),
        meta_dels: Vec::new(),
        state_marker: Some(CommitMeta {
            height: 1,
            hash: H1,
            marker: b"m".to_vec(),
        }),
    };
    store
        .commit_batch(d0.as_ref(), ok)
        .expect("marker agrees with steps");
    assert_eq!(store.checkpoint().height(), 1);
}
