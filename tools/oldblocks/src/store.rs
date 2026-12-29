//! Read-only access to the old node's block store key layout.
//!
//! Layout (evidence: `old/db/src/block_store.rs` in the read-only old tree):
//! - `0x01 || hash32 -> body`
//! - `0x02 || height (u64 BE) -> hash32`
//! - `"_block.cursor" -> height (u64 BE)`
//!
//! Error semantics mirror the old `KvBlockStore` reads: a missing entry is
//! `Ok(None)`; malformed stored values are errors, never silently coerced
//! (`read_cursor` of a missing cursor yields 0 like the old `raw_cursor`,
//! which classifies "empty store" at boot).

use std::path::Path;
use std::sync::{Mutex, MutexGuard};

use rusty_leveldb::LdbIterator;

use crate::error::{Error, Result};
use crate::snapshot::{self, SnapshotGuard};

/// Namespace prefix of block body records.
pub const KEY_PREFIX_BLOCK: u8 = 0x01;
/// Namespace prefix of the height index.
pub const KEY_PREFIX_BLOCK_INDEX: u8 = 0x02;
/// Singleton cursor key (kept human-readable in the old store on purpose).
pub const CURSOR_KEY: &[u8] = b"_block.cursor";

/// `0x01 || hash32`.
pub fn block_key(hash: &[u8; 32]) -> [u8; 33] {
    let mut key = [0u8; 33];
    key[0] = KEY_PREFIX_BLOCK;
    key[1..].copy_from_slice(hash);
    key
}

/// `0x02 || height (u64 BE)`.
pub fn height_key(height: u64) -> [u8; 9] {
    let mut key = [0u8; 9];
    key[0] = KEY_PREFIX_BLOCK_INDEX;
    key[1..].copy_from_slice(&height.to_be_bytes());
    key
}

/// Inverse of [`height_key`] for keys of the right shape.
pub fn parse_height_key(key: &[u8]) -> Option<u64> {
    if key.len() == 9 && key[0] == KEY_PREFIX_BLOCK_INDEX {
        Some(u64::from_be_bytes(key[1..9].try_into().unwrap()))
    } else {
        None
    }
}

/// Inverse of [`block_key`] for keys of the right shape (`0x01 || hash32`).
pub fn parse_block_key(key: &[u8]) -> Option<[u8; 32]> {
    if key.len() == 33 && key[0] == KEY_PREFIX_BLOCK {
        let mut hash = [0u8; 32];
        hash.copy_from_slice(&key[1..]);
        Some(hash)
    } else {
        None
    }
}

fn parse_index_hash(value: &[u8], height: u64) -> Result<[u8; 32]> {
    if value.len() != 32 {
        return Err(Error::corrupt(format!(
            "block height index is malformed: expected 32 bytes, got {} at height {}",
            value.len(),
            height
        )));
    }
    let mut hash = [0u8; 32];
    hash.copy_from_slice(value);
    Ok(hash)
}

fn parse_cursor(value: &[u8]) -> Result<u64> {
    if value.len() != 8 {
        return Err(Error::corrupt(format!(
            "block available cursor is malformed: expected 8 bytes, got {}",
            value.len()
        )));
    }
    let mut bytes = [0u8; 8];
    bytes.copy_from_slice(value);
    Ok(u64::from_be_bytes(bytes))
}

/// Read-only handle to an old block store. Cloning-free: open once, share
/// behind an `Arc` if a host needs it from several places (all methods take
/// `&self`; internal state is a mutex around the leveldb handle).
pub struct OldBlockStore {
    db: Mutex<rusty_leveldb::DB>,
    _snapshot: Option<SnapshotGuard>,
}

impl OldBlockStore {
    /// Opens a directory directly. Only use this on directories you own (a
    /// frozen copy or a synthetic test db) — opening a live directory would
    /// let leveldb recovery mutate it.
    pub fn open_path(path: &Path) -> Result<Self> {
        Self::open_in(path, None)
    }

    /// Takes a verified point-in-time snapshot of `source` (which may be
    /// live) under `scratch_root` (default: [`snapshot::default_scratch_root`])
    /// and opens only the snapshot. The source directory is never written.
    pub fn open_snapshot(source: &Path, scratch_root: Option<&Path>) -> Result<Self> {
        let scratch = match scratch_root {
            Some(dir) => dir.to_path_buf(),
            None => snapshot::default_scratch_root(),
        };
        let guard = snapshot::create_snapshot(source, &scratch, false, 5)?;
        let snap_path = guard.path().to_path_buf();
        Self::open_in(&snap_path, Some(guard))
    }

    fn open_in(path: &Path, snapshot: Option<SnapshotGuard>) -> Result<Self> {
        let mut opt = rusty_leveldb::Options::default();
        // Never create, never write a fresh db over a missing one: a wrong
        // path must fail loudly.
        opt.create_if_missing = false;
        opt.error_if_exists = false;
        let db = rusty_leveldb::DB::open(path, opt)
            .map_err(|e| Error::db(format!("open {}: {}", path.display(), e)))?;
        Ok(Self {
            db: Mutex::new(db),
            _snapshot: snapshot,
        })
    }

    /// Poison-tolerant lock, mirroring the old rusty-leveldb backend: a
    /// panicked writer must not wedge reads of the still-valid store.
    fn lock(&self) -> MutexGuard<'_, rusty_leveldb::DB> {
        self.db.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn get(&self, key: &[u8]) -> Result<Option<Vec<u8>>> {
        let mut db = self.lock();
        Ok(db.get(key))
    }

    /// The persisted available cursor: missing -> 0 (matching the old
    /// `raw_cursor`; "empty store" classification is the caller's job),
    /// malformed -> error.
    pub fn read_cursor(&self) -> Result<u64> {
        match self.get(CURSOR_KEY)? {
            None => Ok(0),
            Some(raw) => parse_cursor(&raw),
        }
    }

    /// Height-index hash lookup: `Ok(None)` is the only not-found answer.
    pub fn hash_by_height(&self, height: u64) -> Result<Option<[u8; 32]>> {
        match self.get(&height_key(height))? {
            None => Ok(None),
            Some(raw) => parse_index_hash(&raw, height).map(Some),
        }
    }

    /// Content-addressed body lookup.
    pub fn read_by_hash(&self, hash: &[u8; 32]) -> Result<Option<Vec<u8>>> {
        self.get(&block_key(hash))
    }

    /// Height lookup returning `(hash, body)`; `Ok(None)` when the height is
    /// not indexed. An index entry pointing at a missing body is an error
    /// (same as the old `read_by_height`).
    pub fn read_by_height(&self, height: u64) -> Result<Option<([u8; 32], Vec<u8>)>> {
        let Some(hash) = self.hash_by_height(height)? else {
            return Ok(None);
        };
        let Some(body) = self.read_by_hash(&hash)? else {
            return Err(Error::corrupt(format!(
                "block height index references missing body at height {} hash {}",
                height,
                crate::hexutil::encode(&hash)
            )));
        };
        Ok(Some((hash, body)))
    }

    /// Streams every key/value pair in ascending key order under the db
    /// lock. The callback receives `(key, value)` and returns `false` to
    /// stop. Because iteration holds the lock, the callback MUST NOT call
    /// back into this store (use [`Self::for_each_height`] for that).
    pub fn for_each_entry<F>(&self, mut f: F) -> Result<()>
    where
        F: FnMut(&[u8], &[u8]) -> Result<bool>,
    {
        let mut db = self.lock();
        let mut iter = db
            .new_iter()
            .map_err(|e| Error::db(format!("new iterator: {}", e)))?;
        iter.seek_to_first();
        let mut key = Vec::new();
        let mut value = Vec::new();
        while iter.valid() {
            if !iter.current(&mut key, &mut value) {
                break;
            }
            if !f(&key, &value)? {
                break;
            }
            if !iter.advance() {
                break;
            }
        }
        Ok(())
    }

    /// Calls `f` for every height-index entry in ascending height order;
    /// returns the number of entries visited (a `false` return from `f`
    /// stops early and is counted). Unlike [`Self::for_each_entry`] the
    /// callback may use the store (entries are gathered batch-free but
    /// released before callbacks run).
    pub fn for_each_height<F>(&self, mut f: F) -> Result<u64>
    where
        F: FnMut(u64, &[u8; 32]) -> Result<bool>,
    {
        let mut entries: Vec<(u64, [u8; 32])> = Vec::new();
        self.for_each_entry(|key, value| {
            if key.first() != Some(&KEY_PREFIX_BLOCK_INDEX) {
                return Ok(true);
            }
            let Some(height) = parse_height_key(key) else {
                return Ok(true);
            };
            let hash = parse_index_hash(value, height)?;
            entries.push((height, hash));
            Ok(true)
        })?;
        let mut visited = 0u64;
        for (height, hash) in &entries {
            visited += 1;
            if !f(*height, hash)? {
                break;
            }
        }
        Ok(visited)
    }

    /// Read-only scan of body keys vs the height index.
    ///
    /// Extra bodies are content-addressed records (`0x01 || hash32`) whose
    /// hash is not named by any height-index entry. That is the frozen-store
    /// signal for a historical side-branch body the canonical cursor never
    /// selected. Dangling index entries (index hash with no body) are
    /// reported separately.
    pub fn scan_body_index(&self) -> Result<BodyIndexScan> {
        let mut body_hashes: std::collections::BTreeSet<[u8; 32]> = std::collections::BTreeSet::new();
        let mut index: Vec<(u64, [u8; 32])> = Vec::new();
        let mut malformed_keys = 0u64;
        let mut other_keys = 0u64;
        self.for_each_entry(|key, value| {
            if let Some(hash) = parse_block_key(key) {
                body_hashes.insert(hash);
                return Ok(true);
            }
            if let Some(height) = parse_height_key(key) {
                let hash = parse_index_hash(value, height)?;
                index.push((height, hash));
                return Ok(true);
            }
            if key.first() == Some(&KEY_PREFIX_BLOCK) || key.first() == Some(&KEY_PREFIX_BLOCK_INDEX)
            {
                malformed_keys += 1;
            } else if key != CURSOR_KEY {
                other_keys += 1;
            }
            Ok(true)
        })?;
        let index_hashes: std::collections::BTreeSet<[u8; 32]> =
            index.iter().map(|(_, hash)| *hash).collect();
        let extra_bodies: Vec<[u8; 32]> = body_hashes
            .iter()
            .copied()
            .filter(|hash| !index_hashes.contains(hash))
            .collect();
        let dangling_index: Vec<(u64, [u8; 32])> = index
            .iter()
            .copied()
            .filter(|(_, hash)| !body_hashes.contains(hash))
            .collect();
        Ok(BodyIndexScan {
            body_count: body_hashes.len() as u64,
            index_count: index.len() as u64,
            extra_bodies,
            dangling_index,
            malformed_keys,
            other_keys,
        })
    }

    /// Aggregate view of the height index (used by `info`).
    pub fn height_index_summary(&self) -> Result<HeightIndexSummary> {
        let mut summary = HeightIndexSummary::default();
        self.for_each_entry(|key, value| {
            if parse_height_key(key).is_some() {
                if value.len() != 32 {
                    return Err(Error::corrupt(format!(
                        "block height index is malformed: expected 32 bytes, got {}",
                        value.len()
                    )));
                }
                let height = parse_height_key(key).unwrap();
                summary.entries += 1;
                summary.first = Some(summary.first.unwrap_or(height));
                summary.last = Some(summary.last.unwrap_or(height).max(height));
            }
            Ok(true)
        })?;
        Ok(summary)
    }
}

/// Count + first/last heights of the height index.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct HeightIndexSummary {
    pub entries: u64,
    pub first: Option<u64>,
    pub last: Option<u64>,
}

/// Body-vs-index scan of a frozen block store (B3 orphan-body probe).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BodyIndexScan {
    pub body_count: u64,
    pub index_count: u64,
    /// Body hashes present under `0x01 || hash` but absent from the height index.
    pub extra_bodies: Vec<[u8; 32]>,
    /// Height-index hashes whose body record is missing.
    pub dangling_index: Vec<(u64, [u8; 32])>,
    pub malformed_keys: u64,
    pub other_keys: u64,
}
