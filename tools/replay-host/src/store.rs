//! The replay-efficient `Storage` backend (out-of-crate implementor of the
//! pinned `engine::storage::Storage` trait — the surface E-T2 widened for
//! exactly this use).
//!
//! This backend keeps the SAME section-9.2 guarantees (batch shape, base
//! identity, step chaining, duplicate-child rejection, per-step child-id
//! verification through the public `VersionStep::verify_child`, marker
//! consistency) but materializes a commit with ONE base clone and in-place
//! delta application: O(rows + total delta entries) per commit. Generations
//! REPLACE each other (the old generation is dropped once its handles are
//! gone), so memory stays bounded at ~one full state + the current batch's
//! delta chain.
//!
//! Snapshot ids: genesis = `H("engine.genesis.v1" || genesis_hash)` (the
//! documented, reopen-stable formula from `engine::state`), children come
//! from the engine's own `VersionStep` chain, so ids match the reference
//! backends' for the same block sequence.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, RwLock};

use field::Hash;
use sys::{errc, Bytes, Ret, Rerr};

use engine::codes;
use engine::state::{
    Checkpoint, FrozenDelta, ParentBind, SnapshotId, StateOverlay, StateRead, StateSnapshot,
    VersionStep,
};
use engine::storage::{CommitMeta, SharedStorageBatch, Storage, StorageBatch};

// ---------------------------------------------------------------------------
// snapshots
// ---------------------------------------------------------------------------

/// Shared snapshot of one state version. Durable generations own the full
/// row map (`rows = Some`); frozen children above the durable base are
/// read-through (`delta` first, then the parent chain), so freezing a block
/// costs only its delta.
#[derive(Clone)]
pub struct ReplaySnapshot {
    parent: Option<Arc<dyn StateSnapshot>>,
    delta: Option<Arc<FrozenDelta>>,
    rows: Option<Arc<BTreeMap<Vec<u8>, Vec<u8>>>>,
    bind: ParentBind,
    id: SnapshotId,
    depth: u64,
    checkpoint: Checkpoint,
}

impl ReplaySnapshot {
    /// Durable snapshot over full rows.
    fn durable(
        rows: Arc<BTreeMap<Vec<u8>, Vec<u8>>>,
        bind: ParentBind,
        id: SnapshotId,
        checkpoint: Checkpoint,
    ) -> Self {
        ReplaySnapshot { parent: None, delta: None, rows: Some(rows), bind, id, depth: 0, checkpoint }
    }
}

impl StateRead for ReplaySnapshot {
    fn get(&self, key: &[u8]) -> Ret<Option<Vec<u8>>> {
        if let Some(delta) = &self.delta {
            match delta.changes().get(key) {
                Some(Some(v)) => return Ok(Some(v.clone())),
                // A tombstone shadows the whole chain below (D24).
                Some(None) => return Ok(None),
                None => {}
            }
        }
        match (&self.parent, &self.rows) {
            (Some(parent), _) => parent.get(key),
            (None, Some(rows)) => Ok(rows.get(key).cloned()),
            (None, None) => Ok(None),
        }
    }
}

impl StateSnapshot for ReplaySnapshot {
    fn fork(&self) -> Box<dyn StateOverlay> {
        let me: Arc<dyn StateSnapshot> = Arc::new(self.clone());
        Box::new(ReplayOverlay::new(me))
    }

    fn parent(&self) -> Option<Arc<dyn StateSnapshot>> {
        self.parent.clone()
    }

    fn delta(&self) -> Option<&Arc<FrozenDelta>> {
        self.delta.as_ref()
    }

    fn depth(&self) -> u64 {
        self.depth
    }

    fn bind(&self) -> ParentBind {
        self.bind
    }

    fn id(&self) -> SnapshotId {
        self.id
    }

    fn checkpoint_record(&self) -> Checkpoint {
        self.checkpoint.clone()
    }
}

// ---------------------------------------------------------------------------
// overlay (port of the engine's layered MemOverlay discipline)
// ---------------------------------------------------------------------------

/// Writable overlay over one snapshot: a layered stack of `BTreeMap` layers
/// with `u64` depth tokens (same discipline as `engine::state::MemOverlay`):
/// the root layer always exists, `checkpoint` pushes a scope, `commit_to`
/// merges scopes upward (later writes win), `rollback_to` drops them.
/// Tombstones shadow the base.
pub struct ReplayOverlay {
    base: Arc<dyn StateSnapshot>,
    layers: Vec<BTreeMap<Vec<u8>, Option<Vec<u8>>>>,
    producing_bind: Option<ParentBind>,
}

impl ReplayOverlay {
    fn new(base: Arc<dyn StateSnapshot>) -> Self {
        ReplayOverlay { base, layers: vec![BTreeMap::new()], producing_bind: None }
    }

    /// Validate a depth token; returns the target stack length.
    fn token_target(&self, token: u64) -> Ret<usize> {
        if token as usize >= self.layers.len() {
            return Err(errc(
                sys::codes::INVALID_FORMAT,
                format!(
                    "overlay token {} is above the current depth {}",
                    token,
                    self.layers.len() - 1
                ),
            ));
        }
        Ok(token as usize + 1)
    }
}

impl StateRead for ReplayOverlay {
    fn get(&self, key: &[u8]) -> Ret<Option<Vec<u8>>> {
        for layer in self.layers.iter().rev() {
            match layer.get(key) {
                Some(Some(v)) => return Ok(Some(v.clone())),
                Some(None) => return Ok(None),
                None => continue,
            }
        }
        self.base.get(key)
    }
}

impl StateOverlay for ReplayOverlay {
    fn set(&mut self, key: &[u8], value: Vec<u8>) {
        let top = self.layers.last_mut().expect("root overlay always present");
        top.insert(key.to_vec(), Some(value));
    }

    fn del(&mut self, key: &[u8]) {
        let top = self.layers.last_mut().expect("root overlay always present");
        top.insert(key.to_vec(), None);
    }

    fn checkpoint(&mut self) -> u64 {
        let token = (self.layers.len() - 1) as u64;
        self.layers.push(BTreeMap::new());
        token
    }

    fn commit_to(&mut self, token: u64) -> Rerr {
        let target = self.token_target(token)?;
        while self.layers.len() > target {
            let top = self.layers.pop().expect("target checked above");
            let parent = self.layers.last_mut().expect("parent layer exists");
            for (key, val) in top {
                parent.insert(key, val);
            }
        }
        Ok(())
    }

    fn rollback_to(&mut self, token: u64) -> Rerr {
        let target = self.token_target(token)?;
        self.layers.truncate(target);
        Ok(())
    }

    fn stamp_producing_bind(&mut self, bind: ParentBind) {
        self.producing_bind = Some(bind);
    }

    fn freeze(mut self: Box<Self>) -> Ret<(Arc<dyn StateSnapshot>, Arc<FrozenDelta>)> {
        if self.layers.len() != 1 {
            return Err(errc(
                sys::codes::INVALID_FORMAT,
                format!(
                    "freeze with {} open scope(s); commit or roll back every scope first",
                    self.layers.len() - 1
                ),
            ));
        }
        let changes = std::mem::take(&mut self.layers[0]);
        let delta = Arc::new(FrozenDelta::from_changes(changes));
        let bind = self.producing_bind.take().unwrap_or_else(|| self.base.bind());
        // The frozen child id MUST equal the engine's `VersionStep::child`
        // for the same (parent, hash, delta) — derive it through the same
        // constructor so the identity equality of spec section 9.2 holds.
        let id = VersionStep::new(self.base.id(), bind.block_hash, Arc::clone(&delta)).child();
        let depth = self.base.depth() + 1;
        let checkpoint = self.base.checkpoint_record();
        let snapshot = ReplaySnapshot {
            parent: Some(Arc::clone(&self.base)),
            delta: Some(Arc::clone(&delta)),
            rows: None,
            bind,
            id,
            depth,
            checkpoint,
        };
        Ok((Arc::new(snapshot) as Arc<dyn StateSnapshot>, delta))
    }
}

// ---------------------------------------------------------------------------
// the backend
// ---------------------------------------------------------------------------

/// One durable generation: full live state + metadata + checkpoint.
struct ReplayGen {
    rows: Arc<BTreeMap<Vec<u8>, Vec<u8>>>,
    meta: Arc<BTreeMap<Vec<u8>, Vec<u8>>>,
    checkpoint: Checkpoint,
    snapshot: ReplaySnapshot,
}

/// Deterministic identity of the EMPTY placeholder store (never part of a
/// real chain: every mutating path rejects until `initialize`).
fn empty_store_id() -> SnapshotId {
    SnapshotId::new(sys::calculate_hash(b"replay-host.empty.v1"))
}

/// The uninitialized placeholder both reference backends also hand out.
fn empty_placeholder() -> ReplaySnapshot {
    let id = empty_store_id();
    ReplaySnapshot::durable(
        Arc::new(BTreeMap::new()),
        ParentBind { height: 0, block_hash: Hash::default() },
        id,
        Checkpoint::new(0, id, 0, Hash::default()),
    )
}

/// Genesis snapshot identity — the documented `engine::state` formula
/// (`H("engine.genesis.v1" || genesis_hash)`), stable across reopen.
fn genesis_snapshot_id(genesis_hash: &Hash) -> SnapshotId {
    let mut buf = Vec::with_capacity(16 + 32);
    buf.extend_from_slice(b"engine.genesis.v1");
    buf.extend_from_slice(genesis_hash.as_ref());
    SnapshotId::new(sys::calculate_hash(&buf))
}

/// In-memory replay backend: commit = one base clone + in-place delta
/// application; generations replace each other (memory bounded).
pub struct ReplayStorage {
    inner: RwLock<Option<Arc<ReplayGen>>>,
    bodies: RwLock<BTreeMap<Hash, (u64, Bytes)>>,
}

impl ReplayStorage {
    pub fn new() -> Arc<dyn Storage> {
        ReplayStorage::new_store()
    }

    /// Concrete handle for hosts that also need checkpoint save/load.
    pub fn new_store() -> Arc<ReplayStorage> {
        Arc::new(ReplayStorage { inner: RwLock::new(None), bodies: RwLock::new(BTreeMap::new()) })
    }

    /// Save the current durable generation (rows + metadata + checkpoint
    /// identity) to a fast local checkpoint file (host debugging aid only).
    pub fn save_checkpoint(&self, path: &std::path::Path) -> Ret<()> {
        use std::io::Write as _;
        let gen = self
            .current_gen()
            .ok_or_else(|| errc(codes::STORAGE_CORRUPT, "save checkpoint on uninitialized store"))?;
        let mut buf: Vec<u8> = Vec::new();
        buf.extend_from_slice(b"RHCKPT1\0");
        buf.extend_from_slice(&gen.checkpoint.generation().to_be_bytes());
        buf.extend_from_slice(&gen.checkpoint.height().to_be_bytes());
        buf.extend_from_slice(gen.checkpoint.hash().as_ref());
        buf.extend_from_slice(gen.checkpoint.snapshot().as_bytes());
        let write_map = |buf: &mut Vec<u8>, map: &BTreeMap<Vec<u8>, Vec<u8>>| {
            buf.extend_from_slice(&(map.len() as u64).to_be_bytes());
            for (k, v) in map {
                buf.extend_from_slice(&(k.len() as u32).to_be_bytes());
                buf.extend_from_slice(k);
                buf.extend_from_slice(&(v.len() as u32).to_be_bytes());
                buf.extend_from_slice(v);
            }
        };
        write_map(&mut buf, &gen.meta);
        write_map(&mut buf, &gen.rows);
        let mut f = std::fs::File::create(path)
            .map_err(|e| errc(sys::codes::STORAGE_READ_FAILED, format!("create checkpoint: {e}")))?;
        f.write_all(&buf)
            .map_err(|e| errc(sys::codes::STORAGE_READ_FAILED, format!("write checkpoint: {e}")))?;
        f.sync_all()
            .map_err(|e| errc(sys::codes::STORAGE_READ_FAILED, format!("sync checkpoint: {e}")))?;
        Ok(())
    }

    /// Load a checkpoint written by [`Self::save_checkpoint`].
    pub fn load_checkpoint(path: &std::path::Path) -> Ret<Arc<ReplayStorage>> {
        let data = std::fs::read(path)
            .map_err(|e| errc(sys::codes::STORAGE_READ_FAILED, format!("read checkpoint: {e}")))?;
        if data.len() < 8 + 8 + 8 + 32 + 32 || &data[..8] != b"RHCKPT1\0" {
            return Err(errc(codes::STORAGE_CORRUPT, "checkpoint magic/size mismatch"));
        }
        let mut off = 8usize;
        let mut take_u64 = || {
            let v = u64::from_be_bytes(data[off..off + 8].try_into().unwrap());
            off += 8;
            v
        };
        let generation = take_u64();
        let height = take_u64();
        let mut hash_bytes = [0u8; 32];
        hash_bytes.copy_from_slice(&data[off..off + 32]);
        off += 32;
        let hash = field::Hash::from(hash_bytes);
        let mut id_bytes = [0u8; 32];
        id_bytes.copy_from_slice(&data[off..off + 32]);
        off += 32;
        let snapshot_id = SnapshotId::new(id_bytes);
        fn read_map(data: &[u8], off: &mut usize, what: &str) -> Ret<BTreeMap<Vec<u8>, Vec<u8>>> {
            if *off + 8 > data.len() {
                return Err(errc(codes::STORAGE_CORRUPT, format!("checkpoint {what} count truncated")));
            }
            let n = u64::from_be_bytes(data[*off..*off + 8].try_into().unwrap()) as usize;
            *off += 8;
            let mut map = BTreeMap::new();
            for _ in 0..n {
                if *off + 4 > data.len() {
                    return Err(errc(codes::STORAGE_CORRUPT, format!("checkpoint {what} key truncated")));
                }
                let kl = u32::from_be_bytes(data[*off..*off + 4].try_into().unwrap()) as usize;
                *off += 4;
                if *off + kl + 4 > data.len() {
                    return Err(errc(codes::STORAGE_CORRUPT, format!("checkpoint {what} key body truncated")));
                }
                let k = data[*off..*off + kl].to_vec();
                *off += kl;
                let vl = u32::from_be_bytes(data[*off..*off + 4].try_into().unwrap()) as usize;
                *off += 4;
                if *off + vl > data.len() {
                    return Err(errc(codes::STORAGE_CORRUPT, format!("checkpoint {what} val truncated")));
                }
                let v = data[*off..*off + vl].to_vec();
                *off += vl;
                map.insert(k, v);
            }
            Ok(map)
        }
        let meta = read_map(&data, &mut off, "meta")?;
        let rows = read_map(&data, &mut off, "rows")?;
        if off != data.len() {
            return Err(errc(codes::STORAGE_CORRUPT, "checkpoint trailing bytes"));
        }
        let rows = Arc::new(rows);
        let checkpoint = Checkpoint::new(generation, snapshot_id, height, hash);
        let bind = ParentBind { height, block_hash: hash };
        let snapshot = ReplaySnapshot::durable(Arc::clone(&rows), bind, snapshot_id, checkpoint.clone());
        let inner = Arc::new(ReplayGen {
            rows,
            meta: Arc::new(meta),
            checkpoint,
            snapshot,
        });
        Ok(Arc::new(ReplayStorage {
            inner: RwLock::new(Some(inner)),
            bodies: RwLock::new(BTreeMap::new()),
        }))
    }

    fn current_gen(&self) -> Option<Arc<ReplayGen>> {
        self.inner.read().expect("replay storage lock").as_ref().map(Arc::clone)
    }

    /// Idempotent content-addressed body writes. Height 0 is rejected.
    /// A hash collision on different bytes is corruption.
    fn apply_bodies(
        bodies: &mut BTreeMap<Hash, (u64, Bytes)>,
        batch_bodies: Vec<(u64, Hash, Bytes)>,
    ) -> Rerr {
        for (height, hash, data) in &batch_bodies {
            if *height == 0 {
                return Err(errc(
                    codes::COMMIT_REJECTED,
                    "genesis block (height 0) must not be stored as a body",
                ));
            }
            if let Some((h, d)) = bodies.get(hash) {
                if *h != *height || d != data {
                    return Err(errc(
                        codes::STORAGE_CORRUPT,
                        "body hash collision: stored body differs from the submitted bytes",
                    ));
                }
            }
        }
        for (height, hash, data) in batch_bodies {
            bodies.insert(hash, (height, data.into_compact()));
        }
        Ok(())
    }

    fn apply_meta(
        base: &BTreeMap<Vec<u8>, Vec<u8>>,
        puts: &[(Vec<u8>, Vec<u8>)],
        dels: &[Vec<u8>],
    ) -> BTreeMap<Vec<u8>, Vec<u8>> {
        let mut meta = base.clone();
        for (key, value) in puts {
            meta.insert(key.clone(), value.clone());
        }
        for key in dels {
            meta.remove(key);
        }
        meta
    }

    /// Apply every step delta in chain order with a SINGLE base clone.
    fn materialize(
        base: &BTreeMap<Vec<u8>, Vec<u8>>,
        steps: &[VersionStep],
    ) -> BTreeMap<Vec<u8>, Vec<u8>> {
        let mut rows = base.clone();
        for step in steps {
            for (key, val) in step.delta().changes() {
                match val {
                    Some(v) => {
                        rows.insert(key.clone(), v.clone());
                    }
                    None => {
                        rows.remove(key);
                    }
                }
            }
        }
        rows
    }

    /// The section-9.2 batch checks shared by every commit with steps.
    fn validate_steps(base_id: SnapshotId, steps: &[VersionStep]) -> Rerr {
        if steps[0].parent() != base_id {
            return Err(errc(
                codes::COMMIT_STEP_MALFORMED,
                "first step does not chain from the committed base snapshot",
            ));
        }
        let mut seen = BTreeSet::new();
        for step in steps {
            if !seen.insert(step.child()) {
                return Err(errc(
                    codes::COMMIT_STEP_MALFORMED,
                    "duplicate child snapshot id in the step chain",
                ));
            }
        }
        for pair in steps.windows(2) {
            if pair[1].parent() != pair[0].child() {
                return Err(errc(
                    codes::COMMIT_STEP_MALFORMED,
                    "version steps are gapped, reordered or duplicated",
                ));
            }
        }
        for step in steps {
            step.verify_child()?;
        }
        Ok(())
    }
}

impl Default for ReplayStorage {
    fn default() -> Self {
        Self { inner: RwLock::new(None), bodies: RwLock::new(BTreeMap::new()) }
    }
}

impl Storage for ReplayStorage {
    fn durable_snapshot(&self) -> Arc<dyn StateSnapshot> {
        match self.current_gen() {
            Some(gen) => Arc::new(gen.snapshot.clone()) as Arc<dyn StateSnapshot>,
            None => Arc::new(empty_placeholder()) as Arc<dyn StateSnapshot>,
        }
    }

    fn checkpoint(&self) -> Checkpoint {
        match self.current_gen() {
            Some(gen) => gen.checkpoint.clone(),
            None => empty_placeholder().checkpoint_record(),
        }
    }

    fn initialize(
        &self,
        rows: Vec<(Vec<u8>, Vec<u8>)>,
        marker: CommitMeta,
        meta_puts: Vec<(Vec<u8>, Vec<u8>)>,
    ) -> Ret<Arc<dyn StateSnapshot>> {
        if marker.height != 0 {
            return Err(errc(codes::GENESIS_INVALID, "genesis marker height must be 0"));
        }
        let mut inner = self.inner.write().expect("replay storage lock");
        if inner.is_some() {
            return Err(errc(
                codes::ALREADY_INITIALIZED,
                "store already carries a committed genesis",
            ));
        }
        let mut state = BTreeMap::new();
        for (key, value) in rows {
            state.insert(key, value);
        }
        let mut meta = BTreeMap::new();
        for (key, value) in meta_puts {
            meta.insert(key, value);
        }
        let id = genesis_snapshot_id(&marker.hash);
        let bind = ParentBind { height: 0, block_hash: marker.hash };
        let checkpoint = Checkpoint::new(0, id, 0, marker.hash);
        let rows = Arc::new(state);
        let snapshot =
            ReplaySnapshot::durable(Arc::clone(&rows), bind, id, checkpoint.clone());
        *inner = Some(Arc::new(ReplayGen {
            rows,
            meta: Arc::new(meta),
            checkpoint,
            snapshot: snapshot.clone(),
        }));
        Ok(Arc::new(snapshot) as Arc<dyn StateSnapshot>)
    }

    fn initialized(&self) -> Ret<bool> {
        Ok(self.current_gen().is_some())
    }

    fn commit_batch(
        &self,
        base: &dyn StateSnapshot,
        batch: StorageBatch,
    ) -> Ret<Arc<dyn StateSnapshot>> {
        self.commit_batch_shared(base, batch.into())
    }

    fn commit_batch_shared(
        &self,
        base: &dyn StateSnapshot,
        batch: SharedStorageBatch,
    ) -> Ret<Arc<dyn StateSnapshot>> {
        let mut inner = self.inner.write().expect("replay storage lock");
        let current: Arc<ReplayGen> = inner
            .as_ref()
            .cloned()
            .ok_or_else(|| errc(codes::COMMIT_BASE_STALE, "commit into an uninitialized store"))?;

        batch.validate_shape()?;
        if base.id() != current.checkpoint.snapshot() {
            return Err(errc(
                codes::COMMIT_BASE_STALE,
                "commit base is not the current durable snapshot",
            ));
        }

        // Metadata-only batch (spec section 9.3).
        if batch.steps.is_empty() {
            if batch.meta_puts.is_empty()
                && batch.meta_dels.is_empty()
                && batch.state_marker.is_none()
            {
                return Err(errc(
                    codes::COMMIT_REJECTED,
                    "batch carries no state steps and no metadata or marker change",
                ));
            }
            if let Some(marker) = &batch.state_marker {
                if marker.height != current.snapshot.bind().height
                    || marker.hash != current.snapshot.bind().block_hash
                {
                    return Err(errc(
                        codes::COMMIT_REJECTED,
                        "metadata-only batch must not retarget the state marker height/hash",
                    ));
                }
            }
            {
                let mut bodies = self.bodies.write().expect("replay bodies lock");
                Self::apply_bodies(&mut bodies, batch.bodies)?;
            }
            let meta = Self::apply_meta(&current.meta, &batch.meta_puts, &batch.meta_dels);
            let checkpoint = Checkpoint::new(
                current.checkpoint.generation() + 1,
                current.checkpoint.snapshot(),
                current.checkpoint.height(),
                current.checkpoint.hash(),
            );
            // SnapshotId stays; generation advances (spec section 9.3).
            let snapshot = ReplaySnapshot::durable(
                Arc::clone(&current.rows),
                current.snapshot.bind(),
                current.snapshot.id(),
                checkpoint.clone(),
            );
            let snap: Arc<dyn StateSnapshot> = Arc::new(snapshot.clone());
            *inner = Some(Arc::new(ReplayGen {
                rows: Arc::clone(&current.rows),
                meta: Arc::new(meta),
                checkpoint,
                snapshot,
            }));
            return Ok(snap);
        }

        Self::validate_steps(current.checkpoint.snapshot(), &batch.steps)?;

        let last = batch.steps.last().expect("steps non-empty");
        let expected_height = current.snapshot.bind().height + batch.steps.len() as u64;
        let expected_hash = last.block_hash();
        if let Some(marker) = &batch.state_marker {
            if marker.height != expected_height || marker.hash != expected_hash {
                return Err(errc(
                    codes::COMMIT_REJECTED,
                    "state marker contradicts the committed steps (height/hash mismatch)",
                ));
            }
        }

        // Bodies: content-addressed, idempotent, verified BEFORE publishing.
        {
            let mut bodies = self.bodies.write().expect("replay bodies lock");
            Self::apply_bodies(&mut bodies, batch.bodies)?;
        }

        // ONE base clone + in-place application of every step delta.
        let rows = Arc::new(Self::materialize(&current.rows, &batch.steps));
        let id = last.child();
        let bind = ParentBind { height: expected_height, block_hash: expected_hash };
        let checkpoint = Checkpoint::new(
            current.checkpoint.generation() + 1,
            id,
            expected_height,
            expected_hash,
        );
        let meta = Self::apply_meta(&current.meta, &batch.meta_puts, &batch.meta_dels);
        let snapshot = ReplaySnapshot::durable(Arc::clone(&rows), bind, id, checkpoint.clone());
        let snap: Arc<dyn StateSnapshot> = Arc::new(snapshot.clone());
        *inner = Some(Arc::new(ReplayGen {
            rows,
            meta: Arc::new(meta),
            checkpoint,
            snapshot,
        }));
        Ok(snap)
    }

    fn put_body(&self, height: u64, hash: &Hash, data: Vec<u8>) -> Rerr {
        self.put_body_shared(height, hash, Bytes::from_vec(data))
    }

    fn put_body_shared(&self, height: u64, hash: &Hash, data: Bytes) -> Rerr {
        if height == 0 {
            return Err(errc(
                codes::COMMIT_REJECTED,
                "genesis block (height 0) must not be stored as a body",
            ));
        }
        let mut bodies = self.bodies.write().expect("replay bodies lock");
        if let Some((h, d)) = bodies.get(hash) {
            if *h != height || d != &data {
                return Err(errc(
                    codes::STORAGE_CORRUPT,
                    "body hash collision: stored body differs from the submitted bytes",
                ));
            }
            return Ok(());
        }
        bodies.insert(*hash, (height, data.into_compact()));
        Ok(())
    }

    fn read_body(&self, hash: &Hash) -> Ret<Option<Vec<u8>>> {
        Ok(self.read_body_shared(hash)?.map(Bytes::into_vec))
    }

    fn read_body_shared(&self, hash: &Hash) -> Ret<Option<Bytes>> {
        Ok(self
            .bodies
            .read()
            .expect("replay bodies lock")
            .get(hash)
            .map(|(_, data)| data.clone()))
    }

    fn read_meta(&self, key: &[u8]) -> Ret<Option<Vec<u8>>> {
        match self.current_gen() {
            Some(gen) => Ok(gen.meta.get(key).cloned()),
            None => Ok(None),
        }
    }

    fn scan_state(
        &self,
        snapshot: &dyn StateSnapshot,
        f: &mut dyn FnMut(&[u8], &[u8]),
    ) -> Rerr {
        let current = self
            .current_gen()
            .ok_or_else(|| errc(codes::STORAGE_CORRUPT, "scan on an uninitialized store"))?;

        // Collect the overlay-chain deltas above the durable base (the base
        // is always the CURRENT durable generation in this backend: deltas
        // can only stack on top of it). Climb through owned `Arc` handles
        // (same pattern as the engine's shared scan helper) and identify the
        // base by its snapshot id — no downcasts.
        let mut deltas: Vec<Arc<FrozenDelta>> = Vec::new();
        if let Some(d) = snapshot.delta() {
            deltas.push(Arc::clone(d));
        }
        let mut node: Option<Arc<dyn StateSnapshot>> = snapshot.parent();
        let mut base_id: Option<SnapshotId> = None;
        while let Some(n) = node {
            if let Some(d) = n.delta() {
                deltas.push(Arc::clone(d));
            }
            node = n.parent();
            if node.is_none() {
                base_id = Some(n.id());
            }
        }
        match base_id {
            // The snapshot IS a durable generation itself.
            None => {
                if snapshot.id() != current.checkpoint.snapshot() {
                    return Err(errc(
                        codes::STORAGE_CORRUPT,
                        "scan snapshot is not this store's current durable snapshot",
                    ));
                }
            }
            // The snapshot sits on a chain; its base must be the current
            // durable generation.
            Some(base) => {
                if base != current.checkpoint.snapshot() {
                    return Err(errc(
                        codes::STORAGE_CORRUPT,
                        "scan snapshot chain is not anchored at the current durable snapshot",
                    ));
                }
            }
        }

        let mut merged = (*current.rows).clone();
        for delta in deltas.iter().rev() {
            for (key, val) in delta.changes() {
                match val {
                    Some(v) => {
                        merged.insert(key.clone(), v.clone());
                    }
                    None => {
                        merged.remove(key);
                    }
                }
            }
        }
        for (key, val) in &merged {
            f(key.as_slice(), val.as_slice());
        }
        Ok(())
    }
}
