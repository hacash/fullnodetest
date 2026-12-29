use crate::*;

// --- A12 shape: custom T0, shared actions, one new kind ---------------------

#[test]
fn second_chain_leaf_decodes_custom_t0_shared_and_new_kinds() {
    let (eng, _storage, _genesis_view) = setup();

    // The sealed kit decodes its OWN genesis (custom shared T0 shape).
    let genesis_bytes = genesis_ref().unwrap().bytes();
    let decoded = eng
        .decode_block(genesis_bytes.clone())
        .expect("genesis decodes");
    assert_eq!(decoded.hash(), genesis_ref().unwrap().hash());

    // A standard block with the shared + new kinds round-trips through the
    // sealed decode (identity hashes under the leaf hasher).
    let t1 = transfer_tx(&leaf_account(1), &bob(), 1, 1, 10).unwrap();
    let t2 = note_tx(&leaf_account(1), 1, 1, 10).unwrap();
    let block = build_block(
        Hash::from([1u8; 32]),
        1,
        10,
        prelude(miner(), 10),
        vec![t1, t2],
    );
    let (from_wire, used) = eng
        .decode_block_prefix(block.bytes().as_ref())
        .expect("block prefix decodes");
    assert_eq!(used, block.bytes().as_ref().len());
    assert_eq!(from_wire.hash(), block.hash());
    assert_eq!(from_wire.block().txs.len(), 3);
}

#[test]
fn unknown_action_kind_fails_leaf_decode() {
    // The closed list refuses unknown kinds at decode (wire kind 9 is not
    // on the leaf list; the byte image is a kind-prefixed action head).
    let bogus = [0x09u8, 0x00, 0x01, 0x02];
    let e = leaf::Action::decode(
        &bogus,
        chain_policy::ChainPolicy::from_bits(1, chain_policy::Signer::Version(0))
            .unwrap()
            .context(),
    )
    .expect_err("unknown kind must fail");
    assert!(!e.msg.is_empty(), "{}", e.msg);
    // A wire kind ABOVE the list fails the same way.
    let bogus2 = [0xFFu8, 0xFF, 0x00, 0x01];
    assert!(leaf::Action::decode(
        &bogus2,
        chain_policy::ChainPolicy::from_bits(1, chain_policy::Signer::Version(0))
            .unwrap()
            .context()
    )
    .is_err());
}

// --- execution + isolation --------------------------------------------------

#[test]
fn new_kind_executes_and_writes_deterministic_state() {
    let rules = TestRules::new();
    let (eng, storage, genesis_view) = setup();
    let parent = storage.durable_snapshot();
    let history = TestHistory {
        genesis: Arc::clone(&genesis_view),
    };
    let hooks = TestHooks::new();

    let t1 = transfer_tx(&leaf_account(1), &bob(), 10, 2, 10).unwrap();
    let t2 = note_tx(&leaf_account(1), 7, 2, 10).unwrap();
    let block = build_block(
        genesis_view.hash(),
        1,
        10,
        prelude(miner(), 10),
        vec![t1, t2],
    );
    let product = leaf::host_strict_sequence(
        &eng,
        &block,
        &genesis_view,
        parent,
        &history,
        &rules,
        &hooks,
    )
    .expect("block executes");

    // The Note effect landed in the child state.
    let child = commit_product(&storage, product).expect("commit");
    assert_eq!(read_at(&child, &note_key(7)).unwrap(), Some(vec![1u8]));

    // Re-reading through the DURABLE snapshot (fresh handle, new gen).
    let durable = storage.durable_snapshot();
    assert_eq!(read_at(&durable, &note_key(7)).unwrap(), Some(vec![1u8]));
    assert_eq!(
        balance_at(&durable, &bob()).unwrap().to_fin_string(),
        Amount::zhu(5_000_000 + 10).to_fin_string()
    );
}

/// Dual branches from ONE parent: independent snapshots, sequential
/// commits, stale-base rejection, and no cross-pollution of state.
#[test]
fn dual_branch_isolation_from_one_parent() {
    let (eng, storage, genesis_view) = setup();
    let parent = storage.durable_snapshot();

    // Two siblings off the genesis, each writing a distinct Note marker.
    let note_a = note_tx(&leaf_account(1), 0x10, 1, 10).unwrap();
    let note_b = note_tx(&leaf_account(1), 0x20, 1, 10).unwrap();
    let block_a = build_block(
        genesis_view.hash(),
        1,
        10,
        prelude(miner(), 10),
        vec![note_a],
    );
    let block_b = build_block(
        genesis_view.hash(),
        1,
        10,
        prelude(miner(), 10),
        vec![note_b],
    );

    let product_a = eng
        .execute_block(parent.clone(), &block_a, &eng.cap_strict())
        .expect("branch A executes");
    let product_b = eng
        .execute_block(parent.clone(), &block_b, &eng.cap_strict())
        .expect("branch B executes");

    // Both children see ONLY their own writes over the shared parent.
    assert_eq!(
        read_at(&product_a.snapshot, &note_key(0x10)).unwrap(),
        Some(vec![1u8])
    );
    assert_eq!(read_at(&product_a.snapshot, &note_key(0x20)).unwrap(), None);
    assert_eq!(
        read_at(&product_b.snapshot, &note_key(0x20)).unwrap(),
        Some(vec![1u8])
    );
    assert_eq!(read_at(&product_b.snapshot, &note_key(0x10)).unwrap(), None);
    // The parent is untouched by either execution.
    assert_eq!(read_at(&parent, &note_key(0x10)).unwrap(), None);
    assert_eq!(read_at(&parent, &note_key(0x20)).unwrap(), None);

    // Commit A, then B: B's step points at the GENESIS (now stale).
    let child_a = commit_product(&storage, product_a).expect("commit A");
    assert_eq!(child_a.bind().height, 1);
    let stale_batch = engine::storage::StorageBatch {
        steps: vec![product_b.step],
        bodies: Vec::new(),
        meta_puts: Vec::new(),
        meta_dels: Vec::new(),
        state_marker: Some(engine::storage::CommitMeta {
            height: product_b.height,
            hash: product_b.block_hash,
            marker: b"block".to_vec(),
        }),
    };
    let Err(e) = storage.commit_batch(child_a.as_ref(), stale_batch) else {
        panic!("stale branch commit must be rejected");
    };
    assert!(
        e.msg.contains("chain gap"),
        "stale branch commit must fail: got {}",
        e.msg
    );

    // The durable state holds ONLY branch A; B's snapshot handle stays
    // pinned and readable (its own effects, never A's).
    let durable = storage.durable_snapshot();
    assert_eq!(durable.bind().block_hash, block_a.hash());
    assert_eq!(read_at(&durable, &note_key(0x10)).unwrap(), Some(vec![1u8]));
    assert_eq!(read_at(&durable, &note_key(0x20)).unwrap(), None);
    assert_eq!(
        read_at(&product_b.snapshot, &note_key(0x20)).unwrap(),
        Some(vec![1u8])
    );
    assert_eq!(read_at(&product_b.snapshot, &note_key(0x10)).unwrap(), None);

    // Branch B can be REBASED by re-executing on top of the new tip (its
    // note still applies; A's note is now also visible).
    let block_b2 = build_block(
        child_a.bind().block_hash,
        2,
        20,
        prelude(miner(), 20),
        vec![note_tx(&leaf_account(1), 0x20, 1, 20).unwrap()],
    );
    let product_b2 = eng
        .execute_block(child_a, &block_b2, &eng.cap_strict())
        .expect("rebased branch B executes");
    assert_eq!(
        read_at(&product_b2.snapshot, &note_key(0x10)).unwrap(),
        Some(vec![1u8])
    );
    assert_eq!(
        read_at(&product_b2.snapshot, &note_key(0x20)).unwrap(),
        Some(vec![1u8])
    );
}

#[test]
fn failure_atomicity_and_parent_purity() {
    let (eng, storage, genesis_view) = setup();
    let parent = storage.durable_snapshot();
    let before = scan_sorted(&storage, &parent).unwrap();

    // A good transfer followed by an underfunded one: the WHOLE block
    // fails, nothing lands.
    let good = transfer_tx(&leaf_account(1), &bob(), 1, 1, 10).unwrap();
    let bad = transfer_tx(&leaf_account(99), &bob(), 1, 1, 10).unwrap();
    let block = build_block(
        genesis_view.hash(),
        1,
        10,
        prelude(miner(), 10),
        vec![good, bad],
    );
    assert!(eng
        .execute_block(parent.clone(), &block, &eng.cap_strict())
        .is_err());

    // Bad topology (all-guard tx) also fails the whole block.
    let guards = leaf::guards_tx(&leaf_account(1), 10).unwrap();
    let block2 = build_block(
        genesis_view.hash(),
        1,
        10,
        prelude(miner(), 10),
        vec![guards],
    );
    assert!(eng
        .execute_block(parent.clone(), &block2, &eng.cap_strict())
        .is_err());

    // The durable base is byte-identical to before the failed attempts.
    let after = scan_sorted(&storage, &storage.durable_snapshot()).unwrap();
    assert_eq!(before, after);
}
