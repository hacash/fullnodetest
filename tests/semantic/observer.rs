//! Passive StateOverlay adapter for a repeat of the signed candidate.
//! Every operation delegates exactly once and returns the original result.
//! There is no extra get() in set() or del(). An independent reader applies
//! the events to the original opening and checks every successful read.
use crate::s::Snap;
use engine::state::*;
use serde_json::{Value, json};
use std::sync::{Arc, Mutex};

#[derive(Clone, Default)]
pub struct Tape(Arc<Mutex<Vec<Value>>>);

impl Tape {
    fn log(&self, item: Value) {
        self.0.lock().unwrap().push(item)
    }
    pub fn take(self) -> Vec<Value> {
        std::mem::take(&mut *self.0.lock().unwrap())
    }
}

struct Observed(Snap, Tape);
pub fn observe(s: Snap) -> (Snap, Tape) {
    let tape = Tape::default();
    (Arc::new(Observed(s, tape.clone())), tape)
}

impl StateRead for Observed {
    fn get(&self, key: &[u8]) -> sys::Ret<Option<Vec<u8>>> {
        self.0.get(key)
    }
}
impl StateSnapshot for Observed {
    fn fork(&self) -> Box<dyn StateOverlay> {
        self.1.log(json!(["fork"]));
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

struct Overlay(Box<dyn StateOverlay>, Tape);

impl StateRead for Overlay {
    fn get(&self, key: &[u8]) -> sys::Ret<Option<Vec<u8>>> {
        let r = self.0.get(key);
        let k = hex::encode(key);
        match &r {
            Ok(a) => self.1.log(json!(["read", k, a.as_ref().map(hex::encode)])),
            Err(e) => self.1.log(json!(["fault", k, format!("{e:?}")])),
        }
        r
    }
}
impl StateOverlay for Overlay {
    fn set(&mut self, key: &[u8], value: Vec<u8>) {
        self.1
            .log(json!(["write", hex::encode(key), hex::encode(&value)]));
        self.0.set(key, value)
    }
    fn del(&mut self, key: &[u8]) {
        self.1.log(json!(["delete", hex::encode(key)]));
        self.0.del(key)
    }
    fn checkpoint(&mut self) -> u64 {
        let t = self.0.checkpoint();
        self.1.log(json!(["save", t]));
        t
    }
    fn commit_to(&mut self, t: u64) -> sys::Rerr {
        let r = self.0.commit_to(t);
        self.1.log(json!(["commit", t, r.is_ok()]));
        r
    }
    fn rollback_to(&mut self, t: u64) -> sys::Rerr {
        let r = self.0.rollback_to(t);
        self.1.log(json!(["undo", t, r.is_ok()]));
        r
    }
    fn freeze(self: Box<Self>) -> sys::Ret<(Snap, Arc<FrozenDelta>)> {
        let r = self.0.freeze();
        self.1.log(json!(["freeze", r.is_ok()]));
        r
    }
    fn stamp_producing_bind(&mut self, b: ParentBind) {
        self.0.stamp_producing_bind(b)
    }
}
