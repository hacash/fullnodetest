use crate::*;

type StateRows = BTreeMap<Vec<u8>, Vec<u8>>;

#[derive(Clone, Default)]
struct TestState {
    rows: Arc<Mutex<StateRows>>,
    before_write: Option<Arc<dyn Fn() -> Rerr + Send + Sync>>,
}

struct TestSnapshot(StateRows);

impl DBRead for TestSnapshot {
    fn get(&self, key: &[u8]) -> Ret<Option<Vec<u8>>> {
        Ok(self.0.get(key).cloned())
    }

    fn scan_prefix(&self, prefix: &[u8], visit: &mut dyn FnMut(&[u8], &[u8])) -> Rerr {
        for (key, value) in self.0.iter().filter(|(key, _)| key.starts_with(prefix)) {
            visit(key, value);
        }
        Ok(())
    }
}

impl StateDB for TestState {
    fn snapshot(&self) -> Ret<Arc<dyn DBRead>> {
        Ok(Arc::new(TestSnapshot(self.rows.lock().unwrap().clone())))
    }

    fn write_sync(&self, writes: &[DBWrite<'_>]) -> Rerr {
        if let Some(before_write) = &self.before_write {
            before_write()?;
        }
        let mut rows = self.rows.lock().unwrap();
        for write in writes {
            match write.value {
                Some(value) => {
                    rows.insert(write.key.to_vec(), value.to_vec());
                }
                None => {
                    rows.remove(write.key);
                }
            }
        }
        Ok(())
    }
}

#[derive(Clone, Default)]
struct CountingBlocks(Arc<Mutex<BlockRows>>);

#[derive(Default)]
struct BlockRows {
    bodies: BTreeMap<Hash, (u64, Bytes)>,
    reads: BTreeMap<Hash, usize>,
    writes: usize,
}

impl BlockDB for CountingBlocks {
    fn get(&self, hash: &Hash) -> Ret<Option<(u64, Vec<u8>)>> {
        Ok(self
            .get_shared(hash)?
            .map(|(height, bytes)| (height, bytes.into_vec())))
    }

    fn get_shared(&self, hash: &Hash) -> Ret<Option<(u64, Bytes)>> {
        let mut rows = self.0.lock().unwrap();
        *rows.reads.entry(*hash).or_default() += 1;
        Ok(rows.bodies.get(hash).cloned())
    }

    fn is_empty(&self) -> Ret<bool> {
        Ok(self.0.lock().unwrap().bodies.is_empty())
    }

    fn write_sync(&self, bodies: &[(u64, Hash, &[u8])]) -> Rerr {
        let mut rows = self.0.lock().unwrap();
        for (height, hash, body) in bodies {
            assert!(
                !rows.bodies.contains_key(hash),
                "existing body must remain read-only"
            );
            rows.bodies
                .insert(*hash, (*height, Bytes::from_slice(body)));
            rows.writes += 1;
        }
        Ok(())
    }
}

#[test]
fn stored_bodies_are_read_once_even_when_mixed_with_an_imported_body() {
    let state = TestState::default();
    let block_db = CountingBlocks::default();
    let storage = SplitStorage::open(Box::new(block_db.clone()), Box::new(state.clone())).unwrap();
    let engine = Engine::open(LeafEngineConfig::new(), storage.clone()).unwrap();
    let blocks = blocks(engine.identity().1, &[(0, 1), (1, 2), (2, 0), (0, 4)], true);

    // Omit #1 from the preload, so #2's ticket is behind an imported body
    // in the same batch. The second batch then consists entirely of Stored.
    for block in &blocks[1..] {
        engine.prewrite_block(block).unwrap();
    }
    let report = fast_sync(&engine, coverage(&engine, &blocks), OPTIONS, |height, _| {
        if height == 1 {
            Ok(FastBody::Import(blocks[0].bytes()))
        } else {
            Ok(FastBody::Stored)
        }
    })
    .unwrap();
    assert_eq!((report.durable.height, report.commits), (4, 2));
    {
        let rows = block_db.0.lock().unwrap();
        assert_eq!(rows.writes, 4);
        let expected = blocks[1..].iter().map(|block| (block.hash(), 1)).collect();
        assert_eq!(rows.reads, expected);
    }
    assert_eq!(storage.checkpoint().hash(), blocks[3].hash());
    assert_eq!(engine.stable_hash(2).unwrap(), Some(blocks[1].hash()));
    drop(engine);
    drop(storage);

    let storage = SplitStorage::open(Box::new(block_db), Box::new(state)).unwrap();
    let engine = Engine::open(LeafEngineConfig::new(), storage).unwrap();
    assert_eq!(engine.durable_snapshot().bind(), report.durable);
    assert_probe(&engine, 4);
}

const PIPELINE_OPTIONS: SyncOptions = SyncOptions {
    max_in_flight: 16,
    ..OPTIONS
};

fn gated_engine(fail_second: bool) -> (TestEngine, CountingBlocks, Arc<AtomicUsize>) {
    let (signal, executed) = mpsc::channel();
    leaf::signal_state_probe_after(7, signal);

    let started = Arc::new(AtomicBool::new(false));
    let writes = Arc::new(AtomicUsize::new(0));
    let started_hook = Arc::clone(&started);
    let writes_hook = Arc::clone(&writes);
    let executed = Mutex::new(executed);
    let state = TestState {
        before_write: Some(Arc::new(move || {
            if !started_hook.load(Ordering::Acquire) {
                return Ok(());
            }
            match writes_hook.fetch_add(1, Ordering::Relaxed) {
                0 => executed
                    .lock()
                    .unwrap()
                    .recv_timeout(Duration::from_secs(5))
                    .map_err(|error| {
                        errc(
                            "test_fast_sync_lead",
                            format!("seven blocks must execute before the first commit: {error}"),
                        )
                    }),
                1 if fail_second => Err(errc(
                    "test_second_state_write_failed",
                    "injected second state write failure",
                )),
                _ => Ok(()),
            }
        })),
        ..TestState::default()
    };
    let blocks = CountingBlocks::default();
    let storage = SplitStorage::open(Box::new(blocks.clone()), Box::new(state)).unwrap();
    let engine = Engine::open(LeafEngineConfig::new(), storage).unwrap();
    started.store(true, Ordering::Release);
    (engine, blocks, writes)
}

#[test]
fn multiple_unpublished_batches_keep_hot_and_durable_values_visible() {
    let (engine, _, writes) = gated_engine(false);
    let changes = [
        Some((0, 1)),
        Some((1, 2)),
        Some((2, 0)),
        Some((0, 3)),
        Some((3, 4)),
        Some((4, 5)),
        Some((5, 0)),
        Some((0, 6)),
    ]
    .into_iter()
    // Leave the first value untouched beyond two 128-block windows.
    .chain(std::iter::repeat_n(None, 260))
    .chain([Some((6, 0)), Some((0, 7)), Some((7, 0)), Some((0, 8))])
    .chain(std::iter::repeat_n(None, 120))
    .chain([Some((8, 9))]);
    let blocks = blocks_with_sparse_probe(engine.identity().1, changes, false);
    let mut progress = Vec::new();
    let report = fast_sync_with_progress(
        &engine,
        coverage(&engine, &blocks),
        PIPELINE_OPTIONS,
        |height, _| Ok(FastBody::Import(blocks[(height - 1) as usize].bytes())),
        |bind| {
            assert!(engine.storage().checkpoint().height() >= bind.height);
            progress.push((bind.height, bind.block_hash));
        },
    )
    .unwrap();

    let expected: Vec<_> = blocks
        .chunks(PIPELINE_OPTIONS.checkpoint_every)
        .map(|batch| {
            let last = batch.last().unwrap();
            (last.block().header.height, last.hash())
        })
        .collect();
    assert_eq!(progress, expected);
    assert_eq!(report.durable.height, blocks.len() as u64);
    assert_eq!(report.commits, expected.len() as u64);
    assert_eq!(writes.load(Ordering::Relaxed), expected.len());
    assert_probe(&engine, 9);
}

#[test]
fn failed_writer_stops_queued_batches_without_publishing_them() {
    let (engine, block_db, writes) = gated_engine(true);
    let blocks = blocks(
        engine.identity().1,
        &[
            (0, 1),
            (1, 2),
            (2, 3),
            (3, 4),
            (4, 5),
            (5, 6),
            (6, 7),
            (7, 8),
        ],
        false,
    );
    let mut progress = Vec::new();
    let error = fast_sync_with_progress(
        &engine,
        coverage(&engine, &blocks),
        PIPELINE_OPTIONS,
        |height, _| Ok(FastBody::Import(blocks[(height - 1) as usize].bytes())),
        |bind| progress.push((bind.height, bind.block_hash)),
    )
    .unwrap_err();
    assert!(error.is(codes::COMMIT_UNCERTAIN), "{error}");
    assert!(
        error.msg.contains("injected second state write failure"),
        "{error}"
    );
    assert_eq!(writes.load(Ordering::Relaxed), 2);
    assert_eq!(progress, [(2, blocks[1].hash())]);
    assert_eq!(engine.durable_snapshot().bind().height, 2);
    assert_eq!(engine.stable_hash(3).unwrap(), None);
    assert_probe(&engine, 2);
    // The failed batch can prewrite bodies, but subsequent queued batches
    // must not reach either database.
    let rows = block_db.0.lock().unwrap();
    assert_eq!(rows.writes, 4);
    assert!(!rows.bodies.contains_key(&blocks[4].hash()));
}

#[test]
fn input_failure_publishes_the_complete_queued_batches_only() {
    let (engine, block_db, writes) = gated_engine(false);
    let blocks = blocks(
        engine.identity().1,
        &[
            (0, 1),
            (1, 2),
            (2, 3),
            (3, 4),
            (4, 5),
            (5, 6),
            (6, 7),
            (7, 8),
        ],
        false,
    );
    let mut progress = Vec::new();
    let error = fast_sync_with_progress(
        &engine,
        coverage(&engine, &blocks),
        PIPELINE_OPTIONS,
        |height, _| {
            let index = if height == 8 {
                0
            } else {
                (height - 1) as usize
            };
            Ok(FastBody::Import(blocks[index].bytes()))
        },
        |bind| progress.push((bind.height, bind.block_hash)),
    )
    .unwrap_err();
    assert!(error.is(codes::IDENTITY_MISMATCH), "{error}");
    assert_eq!(writes.load(Ordering::Relaxed), 3);
    assert_eq!(
        progress,
        [
            (2, blocks[1].hash()),
            (4, blocks[3].hash()),
            (6, blocks[5].hash())
        ]
    );
    assert_eq!(engine.durable_snapshot().bind().height, 6);
    assert_eq!(engine.stable_hash(7).unwrap(), None);
    assert_probe(&engine, 6);
    let rows = block_db.0.lock().unwrap();
    assert_eq!(rows.writes, 6);
    assert!(!rows.bodies.contains_key(&blocks[6].hash()));
}
