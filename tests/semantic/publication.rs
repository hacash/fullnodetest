//! Publish each executed branch to a fresh SplitStorage, drop it, then reopen.
//! Only its parent is synthetic. The current block body, versions, receipts,
//! canonical index, storage batch and extraction all use the production code.
//! The in-memory KV adapter models atomic writes, not host crash durability.
use super::{ExecuteProduct, ReceiptConfig, Snap};
use base::types::BlockHeader;
use engine::storage::{
    CommitMeta, DBRead, DBWrite, KvBlockDB, KvReceiptStore, SharedStorageBatch, SplitStorage,
    StateDB, Storage,
};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    sync::{Arc, Mutex},
};
use sys::{Rerr, Ret};
type Rows = BTreeMap<Vec<u8>, Vec<u8>>;
#[derive(Default, Clone)]
struct Buffer(Arc<Mutex<Rows>>);
struct View(Rows);
impl DBRead for View {
    fn get(&self, k: &[u8]) -> Ret<Option<Vec<u8>>> {
        Ok(self.0.get(k).cloned())
    }
    fn scan_prefix(&self, p: &[u8], f: &mut dyn FnMut(&[u8], &[u8])) -> Rerr {
        for (key, v) in self
            .0
            .range(p.to_vec()..)
            .take_while(|(k, _)| k.starts_with(p))
        {
            f(key, v)
        }
        Ok(())
    }
}
impl StateDB for Buffer {
    fn snapshot(&self) -> Ret<Arc<dyn DBRead>> {
        Ok(Arc::new(View(self.0.lock().unwrap().clone())))
    }
    fn write_sync(&self, changes: &[DBWrite<'_>]) -> Rerr {
        let mut view = self.0.lock().unwrap();
        for chg in changes {
            match chg.value {
                Some(v) => {
                    view.insert(chg.key.to_vec(), v.to_vec());
                }
                None => {
                    view.remove(chg.key);
                }
            }
        }
        Ok(())
    }
}
fn key(prefix: u8, raw: &[u8]) -> Vec<u8> {
    let mut v = vec![prefix];
    v.extend_from_slice(raw);
    v
}
// Walk immutable versions independently of the storage writer. Include
// genesis and all setup blocks, not just the accounts named by the case.
pub(crate) fn materialize(p: &Snap) -> Rows {
    let mut parent = p.clone();
    let mut layers = vec![];
    while let Some(previous) = parent.parent() {
        layers.push(parent.delta().expect("memory overlay").clone());
        parent = previous
    }
    let mut rows = Rows::new();
    assert!(
        parent.visit_ordered(&mut |k, v| { assert_eq!(rows.insert(k.to_vec(), v.to_vec()), None) })
    );
    for layer in layers.into_iter().rev() {
        for (k, v) in layer.changes() {
            if let Some(value) = v {
                rows.insert(k.to_vec(), value.to_vec());
            } else {
                rows.remove(k.as_slice());
            }
        }
    }
    rows
}
pub(crate) fn digest(rows: &Rows) -> String {
    let mut hash = Sha256::new();
    for (k, v) in rows {
        for bytes in [k, v] {
            hash.update((bytes.len() as u64).to_be_bytes());
            hash.update(bytes)
        }
    }
    hex::encode(hash.finalize())
}
pub struct Branch {
    state: Buffer,
    block: Buffer,
    receipt: Buffer,
    opening: Rows,
    config: Option<ReceiptConfig>,
}
impl Branch {
    pub fn new(p: &Snap) -> Self {
        let branch = Self {
            state: Buffer::default(),
            block: Buffer::default(),
            receipt: Buffer::default(),
            opening: materialize(p),
            config: None,
        };
        let bind = p.bind();
        let h = bind.height.to_be_bytes();
        // A single detached parent at the selected rule height. No ancestor
        // body is claimed. Only its binding and an intro for the KV index
        // are needed to mount that checkpoint.
        let mut marker = b"HCS1".to_vec();
        marker.extend_from_slice(&1u64.to_be_bytes());
        marker.extend_from_slice(&h);
        marker.extend_from_slice(p.id().as_bytes());
        marker.extend_from_slice(bind.block_hash.as_ref());
        {
            let mut state = branch.state.0.lock().unwrap();
            state.insert(b"\0split".to_vec(), marker);
            for (k, v) in &branch.opening {
                state.insert(key(2, k), v.clone());
            }
        }
        if bind.height > 0 {
            let mut index = branch.block.0.lock().unwrap();
            index.insert(b"_block.cursor".to_vec(), h.to_vec());
            index.insert(key(2, &h), bind.block_hash.as_ref().to_vec());
            index.insert(
                key(1, bind.block_hash.as_ref()),
                BlockHeader {
                    height: bind.height,
                    ..Default::default()
                }
                .encode_intro()
                .to_vec(),
            );
        }
        branch
    }
    fn mount(&self) -> Arc<SplitStorage> {
        let db = Box::new(KvBlockDB::new(Box::new(self.block.clone())));
        let state = Box::new(self.state.clone());
        match &self.config {
            None => SplitStorage::open(db, state).unwrap(),
            Some(config) => SplitStorage::open_with_receipts(
                db,
                state,
                Some(config.clone()),
                Some(Box::new(
                    KvReceiptStore::open(Box::new(self.receipt.clone())).unwrap(),
                )),
            )
            .unwrap(),
        }
    }
    fn compare(db: &SplitStorage, s: &Snap, expected: &Rows) {
        let mut actual = Rows::new();
        db.scan_state(s.as_ref(), &mut |k, v| {
            assert!(actual.insert(k.to_vec(), v.to_vec()).is_none())
        })
        .unwrap();
        assert_eq!(actual, *expected);
    }
    pub fn inspect(mut self, p: &Snap, success: Option<(&ExecuteProduct, sys::Bytes)>) -> Value {
        if let Some((out, _)) = &success {
            self.config = out.step.receipts().map(|r| ReceiptConfig {
                open_height: 0,
                keep_blocks: 0,
                features: r.features.clone(),
            });
        }
        let db = self.mount();
        let original = db.durable_snapshot();
        assert_eq!(original.id(), p.id());
        assert_eq!(original.bind(), p.bind());
        Self::compare(&db, &original, &self.opening);
        let opened = digest(&self.opening);
        let mut observed = json!({"before":opened,"rows_before":self.opening.len()});
        if !super::compact_binary() {
            observed["opening"] = json!(
                self.opening
                    .iter()
                    .map(|(k, v)| (hex::encode(k), super::pack(v)))
                    .collect::<Vec<_>>()
            );
        }
        let Some((out, wire)) = success else {
            // There is no production step for a rejected block. Check both
            // the original parent and a second independent database handle.
            assert_eq!(materialize(p), self.opening);
            let db = self.mount();
            assert_eq!(db.checkpoint().snapshot(), p.id());
            Self::compare(&db, &db.durable_snapshot(), &self.opening);
            observed["status"] = json!("UNCHANGED");
            observed["after"] = json!(opened);
            return observed;
        };
        let hash = out.block_hash;
        let h = out.height;
        let batch = SharedStorageBatch {
            steps: vec![out.step.clone()],
            bodies: vec![(h, hash, wire.clone())],
            state_marker: Some(CommitMeta {
                height: h,
                hash,
                marker: b"case-head".to_vec(),
            }),
            meta_puts: vec![],
            meta_dels: vec![],
        };
        let committed = db.commit_batch_shared(original.as_ref(), batch).unwrap();
        assert_eq!(committed.id(), out.child_id);
        assert_eq!(committed.bind(), out.snapshot.bind());
        let closing = materialize(&out.snapshot);
        Self::compare(&db, &committed, &closing);
        Self::compare(&db, &original, &self.opening);
        drop((committed, original, db));
        let reopened = self.mount();
        let head = reopened.durable_snapshot();
        assert_eq!(head.id(), out.child_id);
        assert_eq!(head.bind(), out.snapshot.bind());
        assert_eq!(reopened.checkpoint().height(), h);
        assert_eq!(reopened.checkpoint().hash(), hash);
        assert_eq!(reopened.checkpoint().generation(), 2);
        assert_eq!(
            reopened.read_body(&hash).unwrap().unwrap().as_slice(),
            wire.as_ref()
        );
        Self::compare(&reopened, &head, &closing);
        assert_eq!(
            reopened
                .load_receipts(h, &hash)
                .unwrap()
                .map(|r| r.encode()),
            out.step.receipts().map(|r| r.encode())
        );
        observed["status"] = json!("COMMIT_REOPEN");
        observed["after"] = json!(digest(&closing));
        observed["rows_after"] = json!(closing.len());
        observed
    }
}
