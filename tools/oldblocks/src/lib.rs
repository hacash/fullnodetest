//! `oldblocks` — read-only adapter for the old (pre-refactor) Hacash node's
//! LevelDB data directories.
//!
//! The old node stores blocks in a content-addressed LevelDB ("block" store):
//!
//! - `0x01 || hash32` -> raw block body bytes,
//! - `0x02 || height (u64 big-endian)` -> hash32 (height index),
//! - `"_block.cursor"` -> height (u64 big-endian), the contiguous available
//!   tip of the height index.
//!
//! (Key layout evidence: `old/db/src/block_store.rs` in the read-only old
//! tree. Note the old store never persists height 0: genesis is held in
//! constants — see [`genesis`].)
//!
//! The stores were written by C++ leveldb (via `leveldb-sys`) and may be
//! LIVE (a running node appends to the WAL). This crate therefore never
//! opens a data directory in place: [`store::OldBlockStore::open_snapshot`]
//! first takes a verified point-in-time file copy (CURRENT + MANIFEST-* +
//! `*.ldb` + `*.log`) into a scratch directory and opens only that copy.
//! Opening a copied/stopped directory directly is available via
//! [`store::OldBlockStore::open_path`] for hosts that already own a frozen
//! copy.

pub mod error;
pub mod genesis;
pub mod hexutil;
pub mod snapshot;
pub mod store;

pub use error::{Error, Result};
pub use genesis::{
    genesis_body, genesis_hash, GenesisOrigin, GENESIS_BLOCK_HEX, GENESIS_HASH_HEX,
};
pub use snapshot::SnapshotGuard;
pub use store::{
    block_key, height_key, parse_block_key, parse_height_key, BodyIndexScan,
    HeightIndexSummary, OldBlockStore, CURSOR_KEY, KEY_PREFIX_BLOCK,
    KEY_PREFIX_BLOCK_INDEX,
};
