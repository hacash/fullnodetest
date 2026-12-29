use super::*;
use base::tx_view::LogEntry;
use engine::receipts::{BlockReceipts, CoreEvent, Event, Features, ReceiptConfig, LOG_KIND};
use engine::storage::{KvReceiptStore, ReceiptStore};
use std::sync::mpsc;
use std::time::Duration;

// Model a reopened node with one previously collected height. No new receipts
// are due at height 2, so these tests also cover gaps in collection.
fn reopened(keep_blocks: u64) -> (Arc<SplitStorage>, TestKV, TestKV) {
    let (blocks, state, records) = (TestKV::default(), TestKV::default(), TestKV::default());
    let initial = open(&blocks, &state).unwrap();
    let genesis = initialize(&initial);
    initial
        .commit_batch(genesis.as_ref(), batch(genesis.as_ref()))
        .unwrap();
    drop(genesis);
    drop(initial);
    let db = KvReceiptStore::open(Box::new(records.clone())).unwrap();
    let record = BlockReceipts {
        block_hash: ONE,
        features: Features::new([LOG_KIND.selector()]),
        transactions: vec![],
        block_events: vec![Event::new(
            Default::default(),
            CoreEvent::Log(LogEntry {
                topic: "test".into(),
                data: vec![42],
            }),
        )],
    };
    db.write_receipts(&[(1, Arc::new(record))]).unwrap();
    SplitStorage::replace_receipt_coverage(&state, &1u64.to_be_bytes().repeat(2)).unwrap();
    let store = SplitStorage::open_with_receipts(
        Box::new(KvBlockDB::new(Box::new(blocks))),
        Box::new(state.clone()),
        Some(ReceiptConfig {
            open_height: 3,
            keep_blocks,
            features: Features::new([LOG_KIND.selector()]),
        }),
        Some(Box::new(db)),
    )
    .unwrap();
    (store, state, records)
}

fn pause_next_write(kv: &TestKV) -> (mpsc::Receiver<()>, mpsc::Sender<()>) {
    let (ready, waiting) = mpsc::channel();
    let (resume, paused) = mpsc::channel();
    kv.0.lock().unwrap().check_next_write = Some(Box::new(move |_| {
        ready.send(()).unwrap();
        paused.recv_timeout(Duration::from_secs(10)).unwrap();
    }));
    (waiting, resume)
}

#[test]
fn committed_read_completes_during_state_io_and_respects_automatic_pruning() {
    let (store, state, _) = reopened(1);
    let base = store.durable_snapshot();
    let mut changes = metadata_only();
    changes.steps.push(VersionStep::new(
        base.id(),
        SIDE,
        Arc::new(FrozenDelta::default()),
    ));
    let (entered, resume) = pause_next_write(&state);
    std::thread::scope(|scope| {
        let writer = scope.spawn(|| store.commit_batch(base.as_ref(), changes).unwrap());
        entered.recv_timeout(Duration::from_secs(5)).unwrap();
        let (send, recv) = mpsc::channel();
        let reader = &store;
        scope.spawn(move || send.send(reader.load_receipts(1, &ONE)).unwrap());
        let old = recv.recv_timeout(Duration::from_secs(3));
        resume.send(()).unwrap();
        assert_eq!(old.unwrap().unwrap().unwrap().block_hash, ONE);
        writer.join().unwrap();
    });
    assert!(store.load_receipts(1, &ONE).unwrap().is_none());
    assert!(store.load_receipts(2, &SIDE).unwrap().is_none());
}

#[test]
fn log_removal_and_explicit_pruning_preserve_previously_returned_records() {
    let (store, _, _) = reopened(0);
    let old = store.load_receipts(1, &ONE).unwrap().unwrap();
    assert!(store
        .load_receipts(1, &SIDE)
        .unwrap_err()
        .is(codes::STORAGE_CORRUPT));
    assert_eq!(
        store.delete_events(1, &ONE, LOG_KIND.selector()).unwrap(),
        1
    );
    assert_eq!(
        store.delete_events(1, &ONE, LOG_KIND.selector()).unwrap(),
        0
    );
    assert!(store
        .load_receipts(1, &ONE)
        .unwrap()
        .unwrap()
        .block_events
        .is_empty());
    store.prune_receipts(2).unwrap();
    assert!(store.load_receipts(1, &ONE).unwrap().is_none());
    assert_eq!(old.block_events.len(), 1);
}

#[test]
fn failed_prune_freezes_writes_without_hiding_committed_receipts() {
    let (store, _, records) = reopened(0);
    records.0.lock().unwrap().fault = Fault::BeforeWrite;
    assert!(store
        .prune_receipts(2)
        .unwrap_err()
        .is(codes::COMMIT_UNCERTAIN));
    assert!(store.load_receipts(1, &ONE).unwrap().is_some());
    assert!(store
        .delete_events(1, &ONE, LOG_KIND.selector())
        .unwrap_err()
        .is(codes::COMMIT_UNCERTAIN));
}

#[test]
fn incompatible_store_is_rejected_before_any_writes() {
    for (key, value) in [
        (&b"\0format"[..], &[2][..]),
        (&b"\0bounds"[..], &[0; 16][..]),
        (&b"\x01\0\0\0\0\0\0\0\x01"[..], &[2; 36][..]),
    ] {
        let records = TestKV::default();
        records
            .write_sync(&[DBWrite {
                key,
                value: Some(value),
            }])
            .unwrap();
        let before = records.0.lock().unwrap().rows.clone();
        let writes = records.0.lock().unwrap().writes;
        assert!(KvReceiptStore::open(Box::new(records.clone()))
            .err()
            .unwrap()
            .is(codes::STORAGE_CORRUPT));
        let after = records.0.lock().unwrap();
        assert_eq!(after.writes, writes);
        assert_eq!(after.rows, before);
    }
}
