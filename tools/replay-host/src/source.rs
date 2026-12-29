//! The frozen block source: a direct-mode (`open_path`) handle to the
//! snapshot copy of the old node's block LevelDB, with the genesis height-0
//! body served from the locked `oldblocks::genesis` constants (the old store
//! never persists height 0).
//!
//! The path handed to [`BlockSource::open`] must be a FROZEN copy the host
//! owns; the live node directory is never touched (no snapshot-taking is
//! needed for an already-frozen directory).

use std::path::Path;
use std::sync::Arc;

use field::Hash;
use sys::{errc, Ret};

use oldblocks::genesis::resolve_genesis;
use oldblocks::store::OldBlockStore;

/// Read handle over one frozen old block store + the genesis constants.
#[derive(Clone)]
pub struct BlockSource {
    store: Arc<OldBlockStore>,
    genesis_body: Arc<Vec<u8>>,
    genesis_hash: Hash,
    cursor: u64,
}

impl BlockSource {
    /// Open a frozen block directory in direct mode.
    pub fn open(path: &Path) -> Ret<Self> {
        let store = OldBlockStore::open_path(path)
            .map_err(|e| errc(sys::codes::STORAGE_READ_FAILED, format!("open block store: {e}")))?;
        let genesis = resolve_genesis(Some(&store))
            .map_err(|e| errc(sys::codes::STORAGE_READ_FAILED, format!("resolve genesis: {e}")))?;
        let cursor = store
            .read_cursor()
            .map_err(|e| errc(sys::codes::STORAGE_READ_FAILED, format!("read cursor: {e}")))?;
        Ok(BlockSource {
            store: Arc::new(store),
            genesis_body: Arc::new(genesis.body),
            genesis_hash: Hash::from(genesis.hash),
            cursor,
        })
    }

    /// The store's contiguous height cursor (blocks 1..=cursor are dense).
    pub fn cursor(&self) -> u64 {
        self.cursor
    }

    /// `(hash, body)` of the genesis block (height 0, locked constants).
    pub fn genesis(&self) -> (Hash, Vec<u8>) {
        (self.genesis_hash, (*self.genesis_body).clone())
    }

    /// `(index_hash, body)` of one height. Height 0 resolves to the genesis
    /// constants; a missing height entry is an error (the replay range must
    /// be dense inside the cursor).
    pub fn read_height(&self, height: u64) -> Ret<(Hash, Vec<u8>)> {
        if height == 0 {
            return Ok((self.genesis_hash, (*self.genesis_body).clone()));
        }
        match self
            .store
            .read_by_height(height)
            .map_err(|e| errc(sys::codes::STORAGE_READ_FAILED, format!("read height {height}: {e}")))?
        {
            Some((hash, body)) => Ok((Hash::from(hash), body)),
            None => Err(errc(
                sys::codes::STORAGE_READ_FAILED,
                format!("height {height} is not in the block store (cursor {})", self.cursor),
            )),
        }
    }

    /// Content-addressed body lookup (`0x01 || hash`). Height-0 genesis is
    /// served from the locked constants when the hash matches.
    pub fn read_by_hash(&self, hash: &Hash) -> Ret<Option<Vec<u8>>> {
        if *hash == self.genesis_hash {
            return Ok(Some((*self.genesis_body).clone()));
        }
        let mut bytes = [0u8; 32];
        bytes.copy_from_slice(hash.as_ref());
        self.store
            .read_by_hash(&bytes)
            .map_err(|e| errc(sys::codes::STORAGE_READ_FAILED, format!("read hash: {e}")))
    }

    /// Body-vs-index scan of the frozen store (B3 extra-body probe).
    pub fn scan_body_index(&self) -> Ret<oldblocks::BodyIndexScan> {
        self.store
            .scan_body_index()
            .map_err(|e| errc(sys::codes::STORAGE_READ_FAILED, format!("scan bodies: {e}")))
    }

    /// Height-index hashes for `[from, to]`, ascending, for the trusted
    /// coverage credential. Small windows use point lookups; the full range
    /// uses one ordered index scan.
    pub fn collect_hashes(&self, from: u64, to: u64) -> Ret<Arc<[Hash]>> {
        if from > to {
            return Err(errc(
                sys::codes::INVALID_FORMAT,
                format!("empty hash range [{from}, {to}]"),
            ));
        }
        let span = to - from + 1;
        let mut hashes: Vec<Hash> = Vec::with_capacity(span as usize);
        if span <= 100_000 {
            for height in from..=to {
                let hash = self
                    .store
                    .hash_by_height(height)
                    .map_err(|e| {
                        errc(sys::codes::STORAGE_READ_FAILED, format!("hash at {height}: {e}"))
                    })?
                    .ok_or_else(|| {
                        errc(
                            sys::codes::STORAGE_READ_FAILED,
                            format!("height {height} missing from the index"),
                        )
                    })?;
                hashes.push(Hash::from(hash));
            }
        } else {
            let found = self
                .store
                .for_each_height(|height, hash| {
                    if height < from {
                        return Ok(true);
                    }
                    if height > to {
                        return Ok(false);
                    }
                    hashes.push(Hash::from(*hash));
                    Ok(true)
                })
                .map_err(|e| {
                    errc(sys::codes::STORAGE_READ_FAILED, format!("index scan: {e}"))
                })?;
            if found < span {
                return Err(errc(
                    sys::codes::STORAGE_READ_FAILED,
                    format!(
                        "index scan found {} entries but the range [{from}, {to}] needs {span}",
                        hashes.len()
                    ),
                ));
            }
        }
        if hashes.len() != span as usize {
            return Err(errc(
                sys::codes::STORAGE_READ_FAILED,
                format!(
                    "index range [{from}, {to}] is not dense: found {} hashes",
                    hashes.len()
                ),
            ));
        }
        Ok(hashes.into())
    }

}
