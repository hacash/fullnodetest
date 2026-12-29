use crate::*;

#[test]
fn initialize_identity_and_reinit_refused() {
    let store = new_store();
    assert!(
        !store.initialized().unwrap(),
        "fresh store is uninitialized"
    );
    assert_eq!(
        store.checkpoint().generation(),
        0,
        "uninitialized placeholder checkpoint"
    );

    // Committing into an uninitialized store has no durable base.
    let placeholder = store.durable_snapshot();
    let (child, delta) = child_snapshot(&placeholder, 1, H1, &[(b"k", Some(b"v"))]);
    let err = store
        .commit_batch(
            child.as_ref(),
            steps_batch(vec![step(placeholder.id(), H1, &delta)]),
        )
        .fail_err();
    assert!(
        err.is(codes::COMMIT_BASE_STALE),
        "uninitialized commit: {err:?}"
    );

    let d0 = init_store(&store, GENESIS, &[(b"a", b"1"), (b"b", b"2")]);
    assert!(store.initialized().unwrap());
    let cp = store.checkpoint();
    assert_eq!(cp.generation(), 0);
    assert_eq!(cp.height(), 0);
    assert_eq!(cp.hash(), GENESIS);
    assert_eq!(cp.snapshot(), d0.id());
    assert_eq!(get(&d0, b"a"), Some(b"1".to_vec()));

    // Double initialize is refused (host path: init_genesis checks first).
    let marker = CommitMeta {
        height: 0,
        hash: GENESIS,
        marker: b"genesis".to_vec(),
    };
    let err = store
        .initialize(Vec::new(), marker.clone(), Vec::new())
        .fail_err();
    assert!(err.is(codes::ALREADY_INITIALIZED), "double init: {err:?}");

    // A marker above height 0 is never a genesis marker.
    let fresh = new_store();
    let bad = CommitMeta {
        height: 3,
        hash: GENESIS,
        marker: b"genesis".to_vec(),
    };
    let err = fresh.initialize(Vec::new(), bad, Vec::new()).fail_err();
    assert!(err.is(codes::GENESIS_INVALID), "marker height: {err:?}");
}

#[test]
fn commit_single_step_publishes_generation() {
    let store = new_store();
    let d0 = init_store(&store, GENESIS, &[(b"a", b"1"), (b"b", b"2")]);

    let (s1, d1) = child_snapshot(&d0, 1, H1, &[(b"a", Some(b"10")), (b"c", Some(b"3"))]);
    let new_durable = commit_steps(&store, &d0, vec![step(d0.id(), H1, &d1)]).expect("commit");

    // Post-commit identity equality (section 9.2).
    assert_eq!(new_durable.id(), s1.id());
    assert_eq!(new_durable.depth(), 0, "durable snapshots have depth 0");
    let cp = store.checkpoint();
    assert_eq!(cp.generation(), 1);
    assert_eq!(cp.height(), 1);
    assert_eq!(cp.hash(), H1);
    assert_eq!(cp.snapshot(), s1.id());
    let bind = new_durable.bind();
    assert_eq!((bind.height, bind.block_hash), (1, H1));

    assert_eq!(get(&new_durable, b"a"), Some(b"10".to_vec()));
    assert_eq!(get(&new_durable, b"b"), Some(b"2".to_vec()));
    assert_eq!(get(&new_durable, b"c"), Some(b"3".to_vec()));

    // scan_state: full rows, tombstone-free, key-ordered.
    let rows = scan(new_durable.as_ref(), &store);
    assert_eq!(
        rows,
        vec![
            (b"a".to_vec(), b"10".to_vec()),
            (b"b".to_vec(), b"2".to_vec()),
            (b"c".to_vec(), b"3".to_vec()),
        ]
    );
}

#[test]
fn commit_multi_step_batch_fast_sync_shape() {
    let store = new_store();
    let d0 = init_store(&store, GENESIS, &[]);

    let (s1, d1) = child_snapshot(&d0, 1, H1, &[(b"k1", Some(b"v1"))]);
    let (s2, d2) = child_snapshot(&s1, 2, H2, &[(b"k2", Some(b"v2"))]);
    let (s3, d3) = child_snapshot(&s2, 3, H3, &[(b"k1", Some(b"v3"))]);

    let tip = commit_steps(
        &store,
        &d0,
        vec![
            step(d0.id(), H1, &d1),
            step(s1.id(), H2, &d2),
            step(s2.id(), H3, &d3),
        ],
    )
    .expect("multi-step commit");
    assert_eq!(tip.id(), s3.id());
    assert_eq!(store.checkpoint().height(), 3);
    assert_eq!(get(&tip, b"k1"), Some(b"v3".to_vec()));
    assert_eq!(get(&tip, b"k2"), Some(b"v2".to_vec()));
}

#[test]
fn old_snapshots_readable_across_commits() {
    let store = new_store();
    let d0 = init_store(&store, GENESIS, &[(b"base", b"0")]);

    let (s1, d1) = child_snapshot(&d0, 1, H1, &[(b"h1", Some(b"1"))]);
    let g1 = commit_steps(&store, &d0, vec![step(d0.id(), H1, &d1)]).expect("gen 1");

    let (s2, d2) = child_snapshot(&g1, 2, H2, &[(b"h2", Some(b"2"))]);
    let g2 = commit_steps(&store, &g1, vec![step(g1.id(), H2, &d2)]).expect("gen 2");

    // The genesis snapshot survives two commits (pinned generation).
    assert_eq!(d0.checkpoint_record().generation(), 0);
    assert_eq!(get(&d0, b"base"), Some(b"0".to_vec()));
    assert_eq!(get(&d0, b"h1"), None);
    assert_eq!(
        scan(d0.as_ref(), &store),
        vec![(b"base".to_vec(), b"0".to_vec())]
    );

    // Intermediate in-memory snapshot still scans through its own chain
    // onto the pinned base generation it was built on.
    assert_eq!(get(&s1, b"h1"), Some(b"1".to_vec()));
    assert_eq!(
        scan(s1.as_ref(), &store),
        vec![
            (b"base".to_vec(), b"0".to_vec()),
            (b"h1".to_vec(), b"1".to_vec())
        ]
    );

    // Current durable view is the newest generation.
    assert_eq!(get(&g2, b"h2"), Some(b"2".to_vec()));
    assert_eq!(store.checkpoint().generation(), 2);
    let _ = s2;
}

#[test]
fn stale_base_rejected_and_batch_can_retry() {
    let store = new_store();
    let d0 = init_store(&store, GENESIS, &[(b"a", b"0")]);

    let (s1, d1) = child_snapshot(&d0, 1, H1, &[(b"a", Some(b"1"))]);
    commit_steps(&store, &d0, vec![step(d0.id(), H1, &d1)]).expect("gen 1");

    // A stale handle (the old durable snapshot) is refused as a base.
    let (sa, da) = child_snapshot(&d0, 2, H2, &[(b"a", Some(b"2"))]);
    let err = store
        .commit_batch(sa.as_ref(), steps_batch(vec![step(d0.id(), H2, &da)]))
        .fail_err();
    assert!(err.is(codes::COMMIT_BASE_STALE), "stale base: {err:?}");

    // Resubmitting the SAME batch from the step-1 parent (spec 9.2 debug
    // case epilogue) is the stale-base case.
    let (_s2, d2) = child_snapshot(&s1, 2, H2, &[(b"a", Some(b"1x"))]);
    let err = store
        .commit_batch(
            d0.as_ref(),
            steps_batch(vec![step(d0.id(), H1, &d1), step(s1.id(), H2, &d2)]),
        )
        .fail_err();
    assert!(err.is(codes::COMMIT_BASE_STALE), "replayed batch: {err:?}");

    // The correct continuation from the CURRENT durable snapshot works.
    let g1 = store.durable_snapshot();
    assert_eq!(g1.id(), s1.id());
    commit_steps(&store, &g1, vec![step(g1.id(), H2, &d2)]).expect("retry on fresh base");
    assert_eq!(store.checkpoint().height(), 2);
}

#[test]
fn gapped_reordered_duplicate_and_forged_steps_rejected() {
    let store = new_store();
    let d0 = init_store(&store, GENESIS, &[]);

    let (s1, d1) = child_snapshot(&d0, 1, H1, &[(b"k", Some(b"1"))]);
    let (s2, d2) = child_snapshot(&s1, 2, H2, &[(b"k", Some(b"2"))]);
    let (_s3, d3) = child_snapshot(&s2, 3, H3, &[(b"k", Some(b"3"))]);
    let st1 = step(d0.id(), H1, &d1);
    let st2 = step(s1.id(), H2, &d2);
    let st3 = step(s2.id(), H3, &d3);

    // Gap: middle step missing.
    let err = store
        .commit_batch(d0.as_ref(), steps_batch(vec![st1.clone(), st3.clone()]))
        .fail_err();
    assert!(err.is(codes::COMMIT_STEP_MALFORMED), "gap: {err:?}");

    // Reorder: steps do not chain (steps[1].parent != steps[0].child).
    let err = store
        .commit_batch(d0.as_ref(), steps_batch(vec![st2.clone(), st1.clone()]))
        .fail_err();
    assert!(err.is(codes::COMMIT_STEP_MALFORMED), "reorder: {err:?}");

    // First step not chaining from the committed base.
    let err = store
        .commit_batch(d0.as_ref(), steps_batch(vec![st2.clone()]))
        .fail_err();
    assert!(
        err.is(codes::COMMIT_STEP_MALFORMED),
        "wrong base chain: {err:?}"
    );

    // Duplicate child id inside one batch.
    let dup = VersionStep::from_parts_unchecked(s1.id(), s1.id(), H1, Arc::clone(&d1));
    let err = store
        .commit_batch(d0.as_ref(), steps_batch(vec![st1.clone(), dup]))
        .fail_err();
    assert!(
        err.is(codes::COMMIT_STEP_MALFORMED),
        "duplicate child: {err:?}"
    );

    // Forged step: child id does not reproduce H(parent || hash || delta).
    let forged = VersionStep::from_parts_unchecked(d0.id(), s1.id(), H1, Arc::clone(&d2));
    let err = store
        .commit_batch(d0.as_ref(), steps_batch(vec![forged]))
        .fail_err();
    assert!(
        err.is(codes::COMMIT_STEP_MALFORMED),
        "forged child: {err:?}"
    );

    // Nothing was published by any failed batch.
    assert_eq!(store.checkpoint().generation(), 0);
    assert_eq!(store.durable_snapshot().id(), d0.id());

    // The honest chain still commits after all the failures.
    let g3 = commit_steps(&store, &d0, vec![st1, st2, st3])
        .expect("honest multi-step commit after failures");
    assert_eq!(store.checkpoint().height(), 3);
    let _ = g3;
}
