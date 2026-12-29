//! Lazy, cached block history for a frozen source.

use std::sync::{Arc, Mutex};

use base::consensus::BlockHistory;
use base::types::BlockPkgView;
use engine::engine::Engine;
use mainnet::Mainnet;
use sys::Ret;

use crate::source::BlockSource;

/// Cache capacity (the ASERT anchor and the strict arrive parent are the only
/// repeated lookups).
const CACHE_CAP: usize = 8;

pub struct ReplayHistory {
    source: BlockSource,
    engine: Arc<Engine<Mainnet>>,

    cache: Mutex<Vec<(u64, Arc<dyn BlockPkgView>)>>,
}

impl ReplayHistory {
    pub fn new(source: BlockSource, engine: Arc<Engine<Mainnet>>) -> Self {
        Self { source, engine, cache: Mutex::new(Vec::new()) }
    }
}

impl BlockHistory for ReplayHistory {
    fn stable_height(&self) -> Ret<u64> {
        Ok(self.engine.durable_snapshot().bind().height)
    }
    fn block_at_height(&self, height: u64) -> Ret<Option<Arc<dyn BlockPkgView>>> {
        {
            let cache = self.cache.lock().expect("replay history cache lock");
            if let Some((_, view)) = cache.iter().find(|(h, _)| *h == height) {
                return Ok(Some(Arc::clone(view)));
            }
        }
        let (hash, body) = match self.source.read_height(height) {
            Ok(pair) => pair,
            Err(e) => {
                return Err(sys::errc(
                    sys::codes::STORAGE_READ_FAILED,
                    format!("history read at {height}: {e}"),
                ))
            }
        };
        let block = self
            .engine
            .decode_block(sys::Bytes::from_vec(body))
            .map_err(|e| sys::errf!("history decode at {height}: {}", e.msg))?;
        if block.hash() != hash || block.block().header.height != height {
            return Err(sys::errf!("history block at height {height} does not match the index"));
        }
        let view: Arc<dyn BlockPkgView> = block.as_view();
        let mut cache = self.cache.lock().expect("replay history cache lock");
        if cache.iter().any(|(h, _)| *h == height) {
            return Ok(Some(view));
        }
        if cache.len() >= CACHE_CAP {
            cache.remove(0);
        }
        cache.push((height, Arc::clone(&view)));
        Ok(Some(view))
    }
}
