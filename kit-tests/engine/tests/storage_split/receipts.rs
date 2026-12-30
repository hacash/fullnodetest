use super::*;
use base::tx_view::LogEntry;
use engine::receipts::{BlockReceipts, CoreEvent, Event, Features, ReceiptConfig, LOG_KIND};
use engine::storage::{KvReceiptStore, ReceiptStore};
use std::sync::mpsc;
use std::time::Duration;

// Model a reopened node with one previously collected height. No new receipts
// are due at height 2, so these tests also cover gaps in collection.
fn reopened(keep_blocks: u64) -> (Arc<SplitStorage>, TestKV, TestKV) {
    let (store, state, records, _) = reopened_with_blocks(keep_blocks);
    (store, state, records)
}

fn reopened_with_blocks(keep_blocks: u64) -> (Arc<SplitStorage>, TestKV, TestKV, TestKV) {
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
        Box::new(KvBlockDB::new(Box::new(blocks.clone()))),
        Box::new(state.clone()),
        Some(ReceiptConfig {
            open_height: 3,
            keep_blocks,
            features: Features::new([LOG_KIND.selector()]),
        }),
        Some(Box::new(db)),
    )
    .unwrap();
    (store, state, records, blocks)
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
fn repeated_reads_share_metadata_but_recheck_receipts_and_uncertain_floors() {
    let (store, state, records) = reopened(0);
    let reads = |db: &TestKV| {
        db.0.lock()
            .unwrap()
            .receipt_meta_reads
            .load(Ordering::Relaxed)
    };
    let (s, r) = (reads(&state), reads(&records));
    for _ in 0..8 {
        assert_eq!(
            store.load_receipts(1, &ONE).unwrap().unwrap().block_hash,
            ONE
        );
    }
    assert_eq!((reads(&state) - s, reads(&records) - r), (1, 1));
    assert!(store
        .load_receipts(1, &SIDE)
        .unwrap_err()
        .is(codes::STORAGE_CORRUPT));

    // The deletion and floor write have landed, but the writer reported an
    // error. Readers must not reuse the old floor and report a missing record.
    records.0.lock().unwrap().fault = Fault::AfterWrite;
    assert!(store
        .prune_receipts(2)
        .unwrap_err()
        .is(codes::COMMIT_UNCERTAIN));
    assert!(store.load_receipts(1, &ONE).unwrap().is_none());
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

fn empty_receipt(h: u64) -> (u64, Arc<BlockReceipts>) {
    (
        h,
        Arc::new(BlockReceipts {
            block_hash: Hash::from([h as u8; 32]),
            features: Features::default(),
            transactions: vec![],
            block_events: vec![],
        }),
    )
}

#[test]
fn unordered_sparse_batches_survive_reopen_and_have_real_bounds() {
    for heights in [[1, 3, 2], [3, 2, 1], [2, 1, 3], [1, 2, 3], [3, 8, 1]] {
        for truncate in [true, false] {
            let kv = TestKV::default();
            let store = KvReceiptStore::open(Box::new(kv.clone())).unwrap();
            store.write_receipts(&heights.map(empty_receipt)).unwrap();
            drop(store);
            let store = KvReceiptStore::open(Box::new(kv)).unwrap();
            for h in heights {
                assert_eq!(store.load_receipt(h).unwrap(), Some(empty_receipt(h).1));
            }
            if truncate {
                store.truncate_after(2).unwrap()
            } else {
                store.prune_before(9).unwrap()
            }
            for h in heights {
                assert_eq!(store.load_receipt(h).unwrap().is_some(), truncate && h <= 2);
            }
        }
    }
}

#[test]
fn invalid_receipt_batches_do_not_change_rows_bounds_or_revision() {
    let kv = TestKV::default();
    let store = KvReceiptStore::open(Box::new(kv.clone())).unwrap();
    store.write_receipts(&[empty_receipt(2)]).unwrap();
    let before = kv.0.lock().unwrap().rows.clone();
    for heights in [[2, 3, 2], [0, 3, 4], [4, 1, 1]] {
        assert!(store
            .write_receipts(&heights.map(empty_receipt))
            .unwrap_err()
            .is(codes::COMMIT_REJECTED));
        assert_eq!(kv.0.lock().unwrap().rows, before);
    }
    store.prune_before(3).unwrap();
    store
        .write_receipts(&[5, 1, 3, 2, 4].map(empty_receipt))
        .unwrap();
    store.truncate_after(4).unwrap();
    for h in 1..=5 {
        assert_eq!(
            store.load_receipt(h).unwrap().is_some(),
            (3..=4).contains(&h)
        );
    }
}

#[test]
fn upgrade_repairs_plausible_and_reversed_legacy_bounds_once() {
    for (lo, hi) in [(1u64, 2u64), (2, 3), (3, 1)] {
        let kv = TestKV::default();
        let db = KvReceiptStore::open(Box::new(kv.clone())).unwrap();
        db.write_receipts(&[1, 2, 3].map(empty_receipt)).unwrap();
        let old = db.revision().unwrap();
        drop(db);
        let raw = [lo.to_be_bytes(), hi.to_be_bytes()].concat();
        kv.write_sync(&[
            DBWrite {
                key: b"\0bounds",
                value: Some(&raw),
            },
            DBWrite {
                key: b"\0bounds.checked",
                value: None,
            },
        ])
        .unwrap();
        let db = KvReceiptStore::open(Box::new(kv.clone())).unwrap();
        let fixed = db.revision().unwrap();
        assert_ne!(old, fixed);
        assert_eq!(db.load_receipt(3).unwrap(), Some(empty_receipt(3).1));
        drop(db);
        let db = KvReceiptStore::open(Box::new(kv)).unwrap();
        assert_eq!(db.revision().unwrap(), fixed);
        db.truncate_after(2).unwrap();
        assert!(db.load_receipt(3).unwrap().is_none());
        db.prune_before(4).unwrap();
        assert!(db.load_receipt(1).unwrap().is_none());
    }
}

#[test]
fn interrupted_legacy_scan_never_marks_bounds_checked() {
    let kv = TestKV::default();
    let db = KvReceiptStore::open(Box::new(kv.clone())).unwrap();
    db.write_receipts(&[empty_receipt(1)]).unwrap();
    drop(db);
    kv.write_sync(&[DBWrite {
        key: b"\0bounds.checked",
        value: None,
    }])
    .unwrap();
    kv.0.lock().unwrap().scan_fault = true;
    let before = kv.0.lock().unwrap().rows.clone();
    assert!(KvReceiptStore::open(Box::new(kv.clone())).is_err());
    assert_eq!(before, kv.0.lock().unwrap().rows);
    kv.0.lock().unwrap().scan_fault = false;
    assert!(KvReceiptStore::open(Box::new(kv)).is_ok());
}

#[test]
fn selector_mismatch_is_unavailable_without_losing_the_legacy_anchor() {
    let (store, state, records, blocks) = reopened_with_blocks(0);
    let mut record = (*store.load_receipts(1, &ONE).unwrap().unwrap()).clone();
    record.features = Default::default();
    drop(store);
    let key = [&[1][..], &1u64.to_be_bytes()].concat();
    let wire = record.encode();
    records
        .write_sync(&[DBWrite {
            key: &key,
            value: Some(&wire),
        }])
        .unwrap();
    let open = || {
        SplitStorage::open_with_receipts(
            Box::new(KvBlockDB::new(Box::new(blocks.clone()))),
            Box::new(state.clone()),
            None,
            Some(Box::new(
                KvReceiptStore::open(Box::new(records.clone())).unwrap(),
            )),
        )
    };
    let db = open().unwrap();
    assert!(db
        .load_receipts(1, &ONE)
        .unwrap_err()
        .is(codes::STORAGE_CORRUPT));
    assert_eq!(records.get(&key).unwrap(), Some(wire));
    drop(db);
    record.block_hash = Hash::default();
    records
        .write_sync(&[DBWrite {
            key: &key,
            value: Some(&record.encode()),
        }])
        .unwrap();
    assert!(open().is_err());
}

#[test]
fn simultaneous_raw_writers_keep_the_largest_published_bound() {
    // Pause before entering the underlying DB. Its own lock must not hide
    // a read-modify-write race in KvReceiptStore.
    struct Gate {
        db: TestKV,
        entered: mpsc::Sender<()>,
        resume: std::sync::Mutex<mpsc::Receiver<()>>,
    }
    impl StateDB for Gate {
        fn snapshot(&self) -> Ret<Arc<dyn DBRead>> {
            self.db.snapshot()
        }
        fn write_sync(&self, batch: &[DBWrite<'_>]) -> Rerr {
            if batch
                .iter()
                .any(|w| w.key == [&[1][..], &2u64.to_be_bytes()].concat() && w.value.is_some())
            {
                self.entered.send(()).unwrap();
                self.resume
                    .lock()
                    .unwrap()
                    .recv_timeout(Duration::from_secs(5))
                    .unwrap();
            }
            self.db.write_sync(batch)
        }
    }
    let (entered, wait) = mpsc::channel();
    let (resume, pause) = mpsc::channel();
    let store = KvReceiptStore::open(Box::new(Gate {
        db: TestKV::default(),
        entered,
        resume: std::sync::Mutex::new(pause),
    }))
    .unwrap();
    store.write_receipts(&[empty_receipt(1)]).unwrap();
    std::thread::scope(|s| {
        let first = s.spawn(|| store.write_receipts(&[empty_receipt(2)]));
        wait.recv_timeout(Duration::from_secs(5)).unwrap();
        let (sent, recv) = mpsc::channel();
        let db = &store;
        let second = s.spawn(move || {
            let out = db.write_receipts(&[empty_receipt(3)]);
            sent.send(()).unwrap();
            out
        });
        let blocked = recv.recv_timeout(Duration::from_millis(80)).is_err();
        resume.send(()).unwrap();
        first.join().unwrap().unwrap();
        second.join().unwrap().unwrap();
        assert!(blocked);
    });
    store.truncate_after(2).unwrap();
    assert!(store.load_receipt(3).unwrap().is_none());
}

#[test]
fn receipt_stamp_is_invalidated_even_if_the_writer_reports_an_uncertain_delete() {
    for fail in [false, true] {
        let (store, _, records) = reopened(0);
        let before = store.receipt_revision().unwrap();
        assert_eq!(before, store.receipt_revision().unwrap());
        if fail {
            records.0.lock().unwrap().fault = Fault::AfterWrite;
        }
        let result = store.delete_events(1, &ONE, LOG_KIND.selector());
        if fail {
            assert!(result.unwrap_err().is(codes::COMMIT_UNCERTAIN));
        } else {
            assert_eq!(result.unwrap(), 1);
        }
        let rewritten = store.receipt_revision().unwrap();
        assert_ne!(before.0, rewritten.0);
        assert_eq!(before.1, rewritten.1);
        if !fail {
            store.prune_receipts(2).unwrap();
            assert_eq!(store.receipt_revision().unwrap(), (rewritten.0, 1));
        }
    }
}

#[test]
fn legacy_rows_left_behind_a_prune_floor_stay_unavailable_after_migration() {
    let kv = TestKV::default();
    let store = KvReceiptStore::open(Box::new(kv.clone())).unwrap();
    store.write_receipts(&[1, 3, 5].map(empty_receipt)).unwrap();
    drop(store);
    // An older writer published its final input height as the upper bound.
    let wrong = [1u64.to_be_bytes(), 1u64.to_be_bytes()].concat();
    kv.write_sync(&[
        DBWrite {
            key: b"\0bounds",
            value: Some(&wrong),
        },
        DBWrite {
            key: b"\0bounds.checked",
            value: None,
        },
        DBWrite {
            key: b"\0pruned",
            value: Some(&4u64.to_be_bytes()),
        },
    ])
    .unwrap();
    for _ in 0..2 {
        let store = KvReceiptStore::open(Box::new(kv.clone())).unwrap();
        assert!(store.load_receipt(1).unwrap().is_none());
        assert!(store.load_receipt(3).unwrap().is_none());
        assert_eq!(store.load_receipt(5).unwrap(), Some(empty_receipt(5).1));
    }
}
