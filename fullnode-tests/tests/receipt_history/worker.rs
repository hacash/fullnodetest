//! Control the stable body reader without changing the live chain or the HTTP layer.
use std::sync::{
    atomic::{AtomicBool, AtomicUsize, Ordering::SeqCst},
    mpsc, Arc, Mutex,
};
use std::time::{Duration, Instant};

use api_service::HistoryIndex;
use engine::state::{Checkpoint, StateSnapshot};
use engine::storage::{CommitMeta, Storage, StorageBatch};
use field::Hash;
use sys::{Rerr, Ret};

#[derive(Default)]
struct Probe {
    pause: Mutex<Option<(mpsc::Sender<()>, mpsc::Receiver<()>)>>,
    fail: AtomicBool,
    attempts: AtomicUsize,
}

struct MeasuredStore(Arc<dyn Storage>, Arc<Probe>);
impl Storage for MeasuredStore {
    fn read_body(&self, hash: &Hash) -> Ret<Option<Vec<u8>>> {
        self.1.attempts.fetch_add(1, SeqCst);
        let pause = self.1.pause.lock().unwrap().take();
        if let Some((entered, release)) = pause {
            entered.send(()).unwrap();
            release
                .recv_timeout(Duration::from_secs(5))
                .expect("reader did not release the worker");
        }
        if self.1.fail.load(SeqCst) {
            return Err(sys::errc(
                engine::codes::STORAGE_CORRUPT,
                "fixture unavailable",
            ));
        }
        self.0.read_body(hash)
    }
    fn durable_snapshot(&self) -> Arc<dyn StateSnapshot> {
        self.0.durable_snapshot()
    }
    fn checkpoint(&self) -> Checkpoint {
        self.0.checkpoint()
    }
    fn initialize(
        &self,
        rows: Vec<(Vec<u8>, Vec<u8>)>,
        marker: CommitMeta,
        meta: Vec<(Vec<u8>, Vec<u8>)>,
    ) -> Ret<Arc<dyn StateSnapshot>> {
        self.0.initialize(rows, marker, meta)
    }
    fn initialized(&self) -> Ret<bool> {
        self.0.initialized()
    }
    fn commit_batch(
        &self,
        base: &dyn StateSnapshot,
        batch: StorageBatch,
    ) -> Ret<Arc<dyn StateSnapshot>> {
        self.0.commit_batch(base, batch)
    }
    fn put_body(&self, h: u64, hash: &Hash, data: Vec<u8>) -> Rerr {
        self.0.put_body(h, hash, data)
    }
    fn read_meta(&self, key: &[u8]) -> Ret<Option<Vec<u8>>> {
        self.0.read_meta(key)
    }
    fn read_meta_at(&self, snapshot: &dyn StateSnapshot, key: &[u8]) -> Ret<Option<Vec<u8>>> {
        self.0.read_meta_at(snapshot, key)
    }
    fn scan_state(&self, s: &dyn StateSnapshot, f: &mut dyn FnMut(&[u8], &[u8])) -> Rerr {
        self.0.scan_state(s, f)
    }
}

fn setup(n: usize) -> Ret<(mainnet::Chain, Arc<Probe>)> {
    let probe = Arc::new(Probe::default());
    let mut chain = super::receipt_chain(Arc::new(MeasuredStore(
        engine::memstore::MemStorage::new(),
        probe.clone(),
    )))?;
    super::commit_example(&mut chain, n)?;
    probe.attempts.store(0, SeqCst);
    Ok((chain, probe))
}

#[test]
fn delayed_worker_does_not_serialize_queries_or_spawn_duplicate_scans() -> Rerr {
    for n in [1, 10] {
        let (chain, probe) = setup(n)?;
        let r = chain.reader();
        let (entered, wait) = mpsc::channel();
        let (release, paused) = mpsc::channel();
        *probe.pause.lock().unwrap() = Some((entered, paused));
        let index = HistoryIndex::new(r.clone());
        wait.recv_timeout(Duration::from_secs(5))
            .expect("the writer should start without an HTTP miss");
        std::thread::scope(|scope| {
            for _ in 0..8 {
                scope.spawn(|| {
                    let value = r.read_canonical(|v, _| index.exact_fees(v).map(|f| f.paid));
                    if n == 1 {
                        assert!(value.unwrap().is_zero());
                    } else {
                        assert!(value.unwrap_err().is("history_index_building"));
                    }
                });
            }
        });
        if n == 10 {
            assert_eq!(probe.attempts.load(SeqCst), 1);
        }
        release.send(()).unwrap();
    }
    Ok(())
}

#[test]
fn failed_history_is_shared_and_retried_without_waiting_for_a_new_block() -> Rerr {
    let (chain, probe) = setup(10)?;
    probe.fail.store(true, SeqCst);
    let r = chain.reader();
    let index = HistoryIndex::new(r.clone());
    let query = || r.read_canonical(|v, _| index.exact_fees(v).map(|f| f.paid));
    let start = Instant::now();
    loop {
        let e = query().unwrap_err();
        if e.is("history_index_failed") {
            break;
        }
        assert!(e.is("history_index_building") && start.elapsed() < Duration::from_secs(5));
        std::thread::yield_now();
    }
    for _ in 0..100 {
        assert!(query().unwrap_err().is("history_index_failed"));
    }
    assert_eq!(probe.attempts.load(SeqCst), 1);
    probe.fail.store(false, SeqCst);
    loop {
        match query() {
            Ok(amount) => {
                assert!(amount.is_zero());
                break;
            }
            Err(e) => {
                assert!(e.is("history_index_failed") && start.elapsed() < Duration::from_secs(6))
            }
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    Ok(())
}
