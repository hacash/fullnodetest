use super::*;

/// An immutable state version of the test backend: either the durable base
/// (flat map, zero delta) or an in-memory child over a base snapshot.
#[derive(Clone)]
pub struct TestSnapshot {
    pub(super) parent: Option<Arc<dyn StateSnapshot>>,
    pub(super) delta: Option<Arc<FrozenDelta>>,
    pub(super) flat: Option<Arc<BTreeMap<Vec<u8>, Vec<u8>>>>,
    pub(super) bind: ParentBind,
    pub(super) id: SnapshotId,
    pub(super) depth: u64,
    pub(super) ckpt: Checkpoint,
}

impl TestSnapshot {
    /// The durable base of one generation.
    pub(super) fn durable(gen: &TestGen) -> Arc<dyn StateSnapshot> {
        Arc::new(TestSnapshot {
            parent: None,
            delta: None,
            flat: Some(Arc::clone(&gen.state)),
            bind: gen.bind,
            id: gen.id,
            depth: 0,
            ckpt: gen.ckpt.clone(),
        })
    }
}

impl engine::state::StateRead for TestSnapshot {
    fn get(&self, key: &[u8]) -> Ret<Option<Vec<u8>>> {
        if let Some(flat) = &self.flat {
            return Ok(flat.get(key).cloned());
        }
        if let Some(delta) = &self.delta {
            match delta.changes().get(key) {
                Some(Some(v)) => return Ok(Some(v.clone())),
                // Tombstone shadows everything below.
                Some(None) => return Ok(None),
                None => {}
            }
        }
        match &self.parent {
            Some(p) => p.get(key),
            None => Ok(None),
        }
    }
}

impl StateSnapshot for TestSnapshot {
    fn visit_ordered(&self, f: &mut dyn FnMut(&[u8], &[u8])) -> bool {
        let Some(rows) = &self.flat else { return false };
        for (key, value) in rows.iter() {
            f(key, value);
        }
        true
    }

    fn fork(&self) -> Box<dyn StateOverlay> {
        Box::new(TestOverlay {
            base: Arc::new(self.clone()),
            layers: vec![BTreeMap::new()],
            producing_bind: None,
        })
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
        self.ckpt.clone()
    }
}

/// The writable overlay of the test backend (layered tombstone maps over a
/// base snapshot; LayeredState token discipline; open scope = freeze
/// error). The stamp semantics mirror the merged MemOverlay: the frozen
/// child's bind and id derive from the LAST stamp; an unstamped freeze
/// inherits the base bind (and its id will not match a real block step).
pub struct TestOverlay {
    base: Arc<dyn StateSnapshot>,
    layers: Vec<BTreeMap<Vec<u8>, Option<Vec<u8>>>>,
    producing_bind: Option<ParentBind>,
}

impl TestOverlay {
    fn token_target(&self, token: u64) -> Ret<usize> {
        if token as usize >= self.layers.len() {
            return Err(sys::errc(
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

impl engine::state::StateRead for TestOverlay {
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

impl StateOverlay for TestOverlay {
    fn set(&mut self, key: &[u8], value: Vec<u8>) {
        let top = self.layers.last_mut().expect("root layer always present");
        top.insert(key.to_vec(), Some(value));
    }

    fn del(&mut self, key: &[u8]) {
        let top = self.layers.last_mut().expect("root layer always present");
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
            let top = self.layers.pop().expect("len checked");
            let parent = self.layers.last_mut().expect("len >= 1");
            for (k, v) in top {
                parent.insert(k, v);
            }
        }
        Ok(())
    }

    fn rollback_to(&mut self, token: u64) -> Rerr {
        let target = self.token_target(token)?;
        while self.layers.len() > target {
            self.layers.pop();
        }
        Ok(())
    }

    fn stamp_producing_bind(&mut self, bind: ParentBind) {
        self.producing_bind = Some(bind);
    }

    fn freeze(mut self: Box<Self>) -> Ret<(Arc<dyn StateSnapshot>, Arc<FrozenDelta>)> {
        if self.layers.len() != 1 {
            return Err(sys::errc(
                sys::codes::INVALID_FORMAT,
                format!(
                    "cannot freeze an overlay with {} open scopes",
                    self.layers.len() - 1
                ),
            ));
        }
        let root = self.layers.pop().expect("len == 1");
        let delta = Arc::new(FrozenDelta::from_changes(root));
        // Same discipline as the merged MemOverlay: bind from the stamp
        // (inheriting the base when unstamped), id from the shared child
        // formula H(base id || block_hash || delta_bytes).
        let bind = self.producing_bind.unwrap_or_else(|| self.base.bind());
        let mut buf = Vec::with_capacity(64 + delta.delta_bytes().len());
        buf.extend_from_slice(self.base.id().as_bytes());
        buf.extend_from_slice(bind.block_hash.as_ref());
        buf.extend_from_slice(delta.delta_bytes());
        let id = SnapshotId::new(sys::calculate_hash(&buf));
        let depth = self.base.depth() + 1;
        let ckpt = self.base.checkpoint_record();
        let snapshot = Arc::new(TestSnapshot {
            parent: Some(self.base),
            delta: Some(Arc::clone(&delta)),
            flat: None,
            bind,
            id,
            depth,
            ckpt,
        });
        Ok((snapshot, delta))
    }
}
