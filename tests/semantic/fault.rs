//! Out-of-band read failures in DIA-032 and AST-040.
//! No key in the snapshot represents this condition.
#![allow(dead_code)]
use crate::s::Snap;
use engine::state::*;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
#[derive(Copy, Clone)]
pub enum ReadFailure {
    Diamond,
    Account,
}
impl ReadFailure {
    pub fn at(id: &str, index: usize) -> Option<Self> {
        match (id, index) {
            ("DIA-032", 0) => Some(Self::Diamond),
            ("RECOVERY.AST-040", 0) => Some(Self::Account),
            _ => None,
        }
    }
    pub fn apply(self, p: &Snap) -> (Snap, Arc<AtomicBool>) {
        use crate::s::{account, addr};
        let (key, err) = match self {
            Self::Diamond => (b"\x0dYWWWWW".to_vec(), "b read failed"),
            Self::Account => (
                base::corestate::balance_key(&addr(&account("semantic B"))).to_vec(),
                "AST balance interrupted",
            ),
        };
        let hit = Arc::new(AtomicBool::new(false));
        (
            Arc::new(Fault(
                p.clone(),
                Arc::new(Trigger {
                    hit: hit.clone(),
                    key,
                    err,
                }),
            )),
            hit,
        )
    }
}
struct Trigger {
    hit: Arc<AtomicBool>,
    key: Vec<u8>,
    err: &'static str,
}
type Flag = Arc<Trigger>;
struct Fault(Snap, Flag);
struct Overlay(Box<dyn StateOverlay>, Flag);
fn get<T: StateRead + ?Sized>(s: &T, flag: &Flag, k: &[u8]) -> sys::Ret<Option<Vec<u8>>> {
    if k == flag.key {
        flag.hit.store(true, Ordering::SeqCst);
        return Err(sys::errc(sys::codes::STORAGE_READ_FAILED, flag.err));
    }
    s.get(k)
}
impl StateRead for Fault {
    fn get(&self, k: &[u8]) -> sys::Ret<Option<Vec<u8>>> {
        get(&*self.0, &self.1, k)
    }
}
impl StateRead for Overlay {
    fn get(&self, k: &[u8]) -> sys::Ret<Option<Vec<u8>>> {
        get(&*self.0, &self.1, k)
    }
}
impl StateSnapshot for Fault {
    fn fork(&self) -> Box<dyn StateOverlay> {
        Box::new(Overlay(self.0.fork(), self.1.clone()))
    }
    fn parent(&self) -> Option<Snap> {
        self.0.parent()
    }
    fn delta(&self) -> Option<&Arc<FrozenDelta>> {
        self.0.delta()
    }
    fn depth(&self) -> u64 {
        self.0.depth()
    }
    fn bind(&self) -> ParentBind {
        self.0.bind()
    }
    fn id(&self) -> SnapshotId {
        self.0.id()
    }
    fn checkpoint_record(&self) -> Checkpoint {
        self.0.checkpoint_record()
    }
}
impl StateOverlay for Overlay {
    fn set(&mut self, k: &[u8], v: Vec<u8>) {
        self.0.set(k, v)
    }
    fn del(&mut self, k: &[u8]) {
        self.0.del(k)
    }
    fn checkpoint(&mut self) -> u64 {
        self.0.checkpoint()
    }
    fn commit_to(&mut self, t: u64) -> sys::Rerr {
        self.0.commit_to(t)
    }
    fn rollback_to(&mut self, t: u64) -> sys::Rerr {
        self.0.rollback_to(t)
    }
    fn freeze(self: Box<Self>) -> sys::Ret<(Snap, Arc<FrozenDelta>)> {
        self.0.freeze()
    }
    fn stamp_producing_bind(&mut self, b: ParentBind) {
        self.0.stamp_producing_bind(b)
    }
}

pub fn interrupted(p: &Snap) -> (Snap, Arc<AtomicBool>) {
    ReadFailure::Diamond.apply(p)
}
