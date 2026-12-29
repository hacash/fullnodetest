use super::*;

/// Deterministic test rules with call counters and probe reject switches.
#[derive(Default)]
pub struct TestRules {
    pub allow_same_second: bool,
    pub stateless_calls: AtomicU64,
    pub parent_calls: AtomicU64,
    pub after_calls: AtomicU64,
    pub reject_stateless: AtomicBool,
    pub reject_parent: AtomicBool,
    pub reject_after: AtomicBool,
}

impl TestRules {
    pub fn new() -> Arc<Self> {
        Arc::new(TestRules::default())
    }

    /// (stateless, parent, after-state) call counters.
    pub fn calls(&self) -> (u64, u64, u64) {
        (
            self.stateless_calls.load(Ordering::SeqCst),
            self.parent_calls.load(Ordering::SeqCst),
            self.after_calls.load(Ordering::SeqCst),
        )
    }
}

impl BlockValidator<Action, DefaultPreludeTx> for Arc<TestRules> {
    fn validate_stateless(
        &self,
        _block: &BlockRef<Action, DefaultPreludeTx>,
        _mint: &MintParams,
    ) -> Rerr {
        self.stateless_calls.fetch_add(1, Ordering::SeqCst);
        if self.reject_stateless.load(Ordering::SeqCst) {
            return Err(sys::errf!("probe rules reject stateless"));
        }
        Ok(())
    }

    fn validate_block_time(
        &self,
        header: &BlockHeader,
        parent: &BlockHeader,
        validation_time: u64,
    ) -> Rerr {
        let time = header.timestamp.value();
        if time > validation_time {
            return Err(sys::errf!("test block in the future"));
        }
        let prev = parent.timestamp.value();
        if time < prev || (time == prev && !self.allow_same_second) {
            return Err(sys::errf!("test block must be later than parent timestamp"));
        }
        Ok(())
    }

    fn validate_against_parent(
        &self,
        _block: &BlockRef<Action, DefaultPreludeTx>,
        _parent: &dyn BlockPkgView,
        _history: &dyn BlockHistory,
        _validation_time: u64,
        _flags: UpgradeFlags,
    ) -> Rerr {
        self.parent_calls.fetch_add(1, Ordering::SeqCst);
        if self.reject_parent.load(Ordering::SeqCst) {
            return Err(sys::errf!("probe rules reject parent"));
        }
        Ok(())
    }

    fn verify_after_state(
        &self,
        _block: &BlockRef<Action, DefaultPreludeTx>,
        _new_state: &dyn base::state::StateRead,
        _parent_state: &dyn base::state::StateRead,
    ) -> Rerr {
        self.after_calls.fetch_add(1, Ordering::SeqCst);
        if self.reject_after.load(Ordering::SeqCst) {
            return Err(sys::errf!("probe rules reject after-state"));
        }
        Ok(())
    }
}

/// Probe admission hooks with call counters (the ENGINE never calls these;
/// the host sequence in the tests does).
#[derive(Clone, Default)]
pub struct TestHooks {
    pub probes: Arc<AdmissionProbes>,
}

#[derive(Default)]
pub struct AdmissionProbes {
    pub arrive_calls: AtomicU64,
    pub admission_calls: AtomicU64,
    pub before_calls: AtomicU64,
    pub after_calls: AtomicU64,
    pub reject_arrive: AtomicBool,
    pub fail_arrive: AtomicBool,
    pub reject_admission: AtomicBool,
    pub reject_before: AtomicBool,
    pub reject_after: AtomicBool,
    pub defer_after_height: AtomicU64,
    pub held_blocks: std::sync::Mutex<Vec<AdmissionBlock<TestBlock>>>,
    pub retry_batch: std::sync::Mutex<Option<DeferredBatch<TestBlock>>>,
    pub retry_finishes: std::sync::Mutex<Vec<(u64, bool)>>,
}

type TestBlock = BlockRef<Action, DefaultPreludeTx>;

impl TestHooks {
    pub fn new() -> Self {
        Self::default()
    }

    /// (arrive, admission, before, after) call counters.
    pub fn counts(&self) -> (u64, u64, u64, u64) {
        (
            self.probes.arrive_calls.load(Ordering::SeqCst),
            self.probes.admission_calls.load(Ordering::SeqCst),
            self.probes.before_calls.load(Ordering::SeqCst),
            self.probes.after_calls.load(Ordering::SeqCst),
        )
    }
}

impl AdmissionHooks<TestBlock> for TestHooks {
    fn arrive(
        &self,
        _block: &AdmissionBlock<TestBlock>,
        _fast_sync: bool,
        _now: u64,
        _canonical_history: Option<&dyn BlockHistory>,
    ) -> Rerr {
        self.probes.arrive_calls.fetch_add(1, Ordering::SeqCst);
        if self.probes.fail_arrive.load(Ordering::SeqCst) {
            return Err(sys::errc(
                sys::codes::STORAGE_READ_FAILED,
                "probe hooks failed during arrive",
            ));
        }
        if self.probes.reject_arrive.load(Ordering::SeqCst) {
            return Err(sys::errf!("probe hooks reject arrive"));
        }
        Ok(())
    }

    fn admission(
        &self,
        _block: &AdmissionBlock<TestBlock>,
        _fast_sync: bool,
        _now: u64,
    ) -> Ret<AdmissionDecision> {
        self.probes.admission_calls.fetch_add(1, Ordering::SeqCst);
        if self.probes.reject_admission.load(Ordering::SeqCst) {
            return Ok(AdmissionDecision::Reject(
                "probe hooks reject admission".into(),
            ));
        }
        Ok(AdmissionDecision::Accept)
    }

    fn defer_orphan(
        &self,
        block: &AdmissionBlock<TestBlock>,
        now: u64,
    ) -> Ret<Option<chain::AdmissionDeferral>> {
        let id = self.probes.defer_after_height.load(Ordering::SeqCst);
        let mut held = self.probes.held_blocks.lock().unwrap();
        let parent = block.block().header().prev_hash;
        if id == 0
            || !held
                .iter()
                .any(|candidate| candidate.block().hash() == parent)
        {
            return Ok(None);
        }
        held.push(block.clone());
        Ok(Some(chain::AdmissionDeferral {
            id,
            retry_at: now.saturating_add(1),
            reason: "probe deferred this block's parent".into(),
        }))
    }

    fn before_execute(
        &self,
        _block: &AdmissionBlock<TestBlock>,
        _parent: &dyn BlockPkgView,
        _history: &dyn BlockHistory,
        _fast_sync: bool,
    ) -> Rerr {
        self.probes.before_calls.fetch_add(1, Ordering::SeqCst);
        if self.probes.reject_before.load(Ordering::SeqCst) {
            return Err(sys::errf!("probe hooks reject before_execute"));
        }
        Ok(())
    }

    fn after_execute(
        &self,
        block: &AdmissionBlock<TestBlock>,
        _new_state: &dyn base::state::StateRead,
        _parent_state: &dyn base::state::StateRead,
        _fast_sync: bool,
        now: u64,
    ) -> Ret<AdmissionDecision> {
        self.probes.after_calls.fetch_add(1, Ordering::SeqCst);
        if self.probes.reject_after.load(Ordering::SeqCst) {
            return Err(sys::errf!("probe hooks reject after_execute"));
        }
        let height = block.block().header().height;
        if height != 0 && height == self.probes.defer_after_height.load(Ordering::SeqCst) {
            self.probes.held_blocks.lock().unwrap().push(block.clone());
            return Ok(AdmissionDecision::Defer(chain::AdmissionDeferral {
                id: height,
                retry_at: now.saturating_add(1),
                reason: "probe deferred this block".into(),
            }));
        }
        Ok(AdmissionDecision::Accept)
    }

    fn take_deferred_batch(
        &self,
        min_height: u64,
        max_height: u64,
        _now: u64,
    ) -> Ret<Option<DeferredBatch<TestBlock>>> {
        let next = self.probes.retry_batch.lock().unwrap();
        let Some(batch) = next
            .as_ref()
            .filter(|batch| (min_height..=max_height).contains(&batch.id))
        else {
            return Ok(None);
        };
        self.probes.defer_after_height.store(0, Ordering::SeqCst);
        Ok(Some(DeferredBatch {
            id: batch.id,
            candidates: batch.candidates.clone(),
        }))
    }

    fn finish_deferred_batch(&self, id: u64, retry: bool) {
        self.probes.retry_finishes.lock().unwrap().push((id, retry));
        if !retry {
            self.probes.retry_batch.lock().unwrap().take();
        }
    }
}

/// Deterministic history: the genesis block at height 0, nothing above.
pub struct TestHistory {
    pub genesis: Arc<dyn BlockPkgView>,
}

impl BlockHistory for TestHistory {
    fn stable_height(&self) -> Ret<u64> {
        Ok(0)
    }

    fn block_at_height(&self, height: u64) -> Ret<Option<Arc<dyn BlockPkgView>>> {
        Ok((height == 0).then(|| Arc::clone(&self.genesis)))
    }
}
