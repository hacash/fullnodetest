use super::*;

/// One durable generation of [`TestStorage`].
pub(crate) struct TestGen {
    /// Full state of this generation (tombstones applied).
    pub(super) state: Arc<BTreeMap<Vec<u8>, Vec<u8>>>,
    pub(super) meta: BTreeMap<Vec<u8>, Vec<u8>>,
    pub(super) bodies: BTreeMap<Hash, (u64, Vec<u8>)>,
    pub(super) marker: Option<CommitMeta>,
    pub(super) id: SnapshotId,
    pub(super) ckpt: Checkpoint,
    pub(super) bind: ParentBind,
}

/// The store owns the tip. Readers pin earlier state through TestSnapshot::flat.
pub struct TestStorage {
    inner: RwLock<Option<Arc<TestGen>>>,
    receipt_config: Option<engine::receipts::ReceiptConfig>,
}

impl TestStorage {
    /// Fresh UNINITIALIZED store.
    pub fn new() -> Arc<dyn Storage> {
        Self::with_receipts(None)
    }

    pub fn with_receipts(
        receipt_config: Option<engine::receipts::ReceiptConfig>,
    ) -> Arc<dyn Storage> {
        Arc::new(TestStorage {
            receipt_config,
            inner: RwLock::new(None),
        })
    }

    fn current_gen(&self) -> Option<Arc<TestGen>> {
        let g = self.inner.read().expect("test storage lock");
        g.clone()
    }
}

impl Storage for TestStorage {
    fn receipt_config(&self) -> Option<engine::receipts::ReceiptConfig> {
        self.receipt_config.clone()
    }

    fn durable_snapshot(&self) -> Arc<dyn StateSnapshot> {
        match self.current_gen() {
            Some(gen) => TestSnapshot::durable(&gen),
            None => {
                // The empty store's base: an empty flat map at height 0.
                let empty: BTreeMap<Vec<u8>, Vec<u8>> = BTreeMap::new();
                let bind = ParentBind {
                    height: 0,
                    block_hash: Hash::DEFAULT,
                };
                let id = SnapshotId::new(sys::calculate_hash(b"test-storage-empty"));
                let ckpt = Checkpoint::new(0, id, 0, Hash::DEFAULT);
                Arc::new(TestSnapshot {
                    parent: None,
                    delta: None,
                    flat: Some(Arc::new(empty)),
                    bind,
                    id,
                    depth: 0,
                    ckpt,
                })
            }
        }
    }

    fn checkpoint(&self) -> Checkpoint {
        match self.current_gen() {
            Some(gen) => gen.ckpt.clone(),
            None => {
                let id = SnapshotId::new(sys::calculate_hash(b"test-storage-empty"));
                Checkpoint::new(0, id, 0, Hash::DEFAULT)
            }
        }
    }

    fn initialize(
        &self,
        rows: Vec<(Vec<u8>, Vec<u8>)>,
        marker: CommitMeta,
        meta_puts: Vec<(Vec<u8>, Vec<u8>)>,
    ) -> Ret<Arc<dyn StateSnapshot>> {
        if marker.height != 0 {
            return Err(sys::errc(
                engine::codes::GENESIS_INVALID,
                "genesis marker height must be 0",
            ));
        }
        let mut g = self.inner.write().expect("test storage lock");
        if g.is_some() {
            return Err(sys::errc(
                engine::codes::ALREADY_INITIALIZED,
                "test store already carries a genesis",
            ));
        }
        let mut state = BTreeMap::new();
        for (k, v) in rows {
            state.insert(k, v);
        }
        let mut meta = BTreeMap::new();
        for (k, v) in meta_puts {
            meta.insert(k, v);
        }
        let id = SnapshotId::new(sys::calculate_hash(
            &[b"test-genesis", marker.hash.as_ref()].concat(),
        ));
        let bind = ParentBind {
            height: marker.height,
            block_hash: marker.hash,
        };
        let ckpt = Checkpoint::new(0, id, marker.height, marker.hash);
        let gen = Arc::new(TestGen {
            state: Arc::new(state),
            meta,
            bodies: BTreeMap::new(),
            marker: Some(marker),
            id,
            ckpt,
            bind,
        });
        *g = Some(Arc::clone(&gen));
        Ok(TestSnapshot::durable(&gen))
    }

    fn initialized(&self) -> Ret<bool> {
        Ok(self
            .current_gen()
            .map(|g| g.marker.is_some())
            .unwrap_or(false))
    }

    fn commit_batch(
        &self,
        base: &dyn StateSnapshot,
        batch: StorageBatch,
    ) -> Ret<Arc<dyn StateSnapshot>> {
        batch.validate_shape()?;
        let mut g = self.inner.write().expect("test storage lock");
        let current = g.clone().ok_or_else(|| {
            sys::errc(
                engine::codes::COMMIT_BASE_STALE,
                "no durable generation yet",
            )
        })?;
        if base.id() != current.id {
            return Err(sys::errc(
                engine::codes::COMMIT_BASE_STALE,
                "commit base is not the current durable snapshot",
            ));
        }
        // Step-chain verification (section 9.2): gap / reorder / forged
        // child ids are rejected before anything is applied.
        let mut prev = base.id();
        let mut children = Vec::new();
        for step in &batch.steps {
            if step.parent() != prev {
                return Err(sys::errc(
                    engine::codes::COMMIT_REJECTED,
                    "version step chain gap or reorder",
                ));
            }
            step.verify_child()?;
            children.push(step.child());
            prev = step.child();
        }
        {
            let mut sorted = children.clone();
            sorted.sort();
            sorted.dedup();
            if sorted.len() != children.len() {
                return Err(sys::errc(
                    engine::codes::COMMIT_REJECTED,
                    "duplicate child id in batch",
                ));
            }
        }
        // Apply the deltas oldest -> newest.
        let mut state = (*current.state).clone();
        for step in &batch.steps {
            for (k, v) in step.delta().changes() {
                match v {
                    Some(val) => {
                        state.insert(k.clone(), val.clone());
                    }
                    None => {
                        state.remove(k);
                    }
                }
            }
        }
        // Bodies (idempotent, content-addressed; height 0 already rejected
        // by validate_shape).
        let mut bodies = current.bodies.clone();
        for (height, hash, data) in batch.bodies {
            bodies.entry(hash).or_insert((height, data));
        }
        // Meta.
        let mut meta = current.meta.clone();
        for (k, v) in batch.meta_puts {
            meta.insert(k, v);
        }
        for k in batch.meta_dels {
            meta.remove(&k);
        }
        // Marker + identity of the new generation.
        let marker = batch.state_marker.or_else(|| current.marker.clone());
        let (new_height, new_hash) = marker
            .as_ref()
            .map(|m| (m.height, m.hash))
            .unwrap_or((current.bind.height, current.bind.block_hash));
        let new_id = batch.steps.last().map(|s| s.child()).unwrap_or(current.id);
        if batch.steps.is_empty()
            && (new_height != current.bind.height || new_hash != current.bind.block_hash)
        {
            return Err(sys::errc(
                engine::codes::COMMIT_REJECTED,
                "metadata-only batch may not rewrite the state marker height/hash",
            ));
        }
        let bind = ParentBind {
            height: new_height,
            block_hash: new_hash,
        };
        let ckpt = Checkpoint::new(current.ckpt.generation() + 1, new_id, new_height, new_hash);
        let gen = Arc::new(TestGen {
            state: Arc::new(state),
            meta,
            bodies,
            marker,
            id: new_id,
            ckpt,
            bind,
        });
        *g = Some(Arc::clone(&gen));
        Ok(TestSnapshot::durable(&gen))
    }

    fn put_body(&self, height: u64, hash: &Hash, data: Vec<u8>) -> Rerr {
        if height == 0 {
            return Err(sys::errc(
                engine::codes::COMMIT_REJECTED,
                "genesis block (height 0) must not be stored as a body",
            ));
        }
        let mut g = self.inner.write().expect("test storage lock");
        let current = g
            .clone()
            .ok_or_else(|| sys::errc(engine::codes::COMMIT_FAILED, "no durable generation yet"))?;
        let mut bodies = current.bodies.clone();
        bodies.entry(*hash).or_insert((height, data));
        let gen = Arc::new(TestGen {
            state: Arc::clone(&current.state),
            meta: current.meta.clone(),
            bodies,
            marker: current.marker.clone(),
            id: current.id,
            ckpt: current.ckpt.clone(),
            bind: current.bind,
        });
        *g = Some(gen);
        Ok(())
    }

    fn read_body(&self, hash: &Hash) -> Ret<Option<Vec<u8>>> {
        let g = self.inner.read().expect("test storage lock");
        Ok(g.as_ref()
            .and_then(|gen| gen.bodies.get(hash).map(|(_, data)| data.clone())))
    }

    fn read_meta(&self, key: &[u8]) -> Ret<Option<Vec<u8>>> {
        Ok(self
            .current_gen()
            .and_then(|gen| gen.meta.get(key).cloned()))
    }

    fn scan_state(&self, snapshot: &dyn StateSnapshot, f: &mut dyn FnMut(&[u8], &[u8])) -> Rerr {
        // Collect the parent chain (immediate parent first, durable root
        // last). Bound snapshots override only the TOP id, so the chain
        // root identifies the durable generation.
        let mut parents: Vec<Arc<dyn StateSnapshot>> = Vec::new();
        let mut cur = snapshot.parent();
        while let Some(p) = cur {
            let next = p.parent();
            parents.push(p);
            cur = next;
        }
        let apply_delta = |d: &FrozenDelta, merged: &mut BTreeMap<Vec<u8>, Vec<u8>>| {
            for (k, v) in d.changes() {
                match v {
                    Some(val) => {
                        merged.insert(k.clone(), val.clone());
                    }
                    None => {
                        merged.remove(k);
                    }
                }
            }
        };
        let root = parents.last().map(AsRef::as_ref).unwrap_or(snapshot);
        let mut merged = BTreeMap::new();
        if !root.visit_ordered(&mut |k, v| {
            merged.insert(k.to_vec(), v.to_vec());
        }) {
            return Err(sys::errc(
                engine::codes::STORAGE_CORRUPT,
                "missing test snapshot rows",
            ));
        }
        for snap in parents
            .iter()
            .rev()
            .map(AsRef::as_ref)
            .chain(std::iter::once(snapshot))
        {
            if let Some(delta) = snap.delta() {
                apply_delta(delta, &mut merged);
            }
        }
        for (k, v) in merged {
            f(&k, &v);
        }
        Ok(())
    }
}
