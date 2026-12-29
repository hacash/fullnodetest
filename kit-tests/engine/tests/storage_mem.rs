//! Exercise generations, version links, pinned snapshots and body storage in memory.

mod store_util;

use std::sync::Arc;

use engine::codes;
use engine::memstore::MemStorage;
use engine::state::VersionStep;
use engine::storage::{CommitMeta, Storage, StorageBatch};
use field::Hash;
use store_util::*;

const GENESIS: Hash = Hash::from([0x11u8; 32]);
const H1: Hash = Hash::from([0xa1u8; 32]);
const H2: Hash = Hash::from([0xa2u8; 32]);
const H3: Hash = Hash::from([0xa3u8; 32]);

fn new_store() -> Arc<dyn Storage> {
    MemStorage::new()
}

mod storage_mem {
    mod bodies_and_state;
    mod generations;
    mod metadata;
}
