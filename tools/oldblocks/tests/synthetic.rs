//! Synthetic-store tests: build leveldb directories with rusty-leveldb
//! itself (same key layout as the old node's block store), then read them
//! back through the `oldblocks` adapter.
//!
//! Covers snappy-compressed and uncompressed tables, WAL-only (unflushed)
//! data — the situation of the real live mainnet dir — snapshot-based
//! opens, and the error classes (bad cursor, bad index entry, dangling
//! index entry).

use std::fs;
use std::path::{Path, PathBuf};
use std::process;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use oldblocks::genesis::{resolve_genesis, GenesisOrigin};
use oldblocks::snapshot::{create_snapshot, default_scratch_root};
use oldblocks::store::{
    block_key, height_key, parse_block_key, HeightIndexSummary, OldBlockStore, CURSOR_KEY,
    KEY_PREFIX_BLOCK, KEY_PREFIX_BLOCK_INDEX,
};
use rusty_leveldb::{compressor, CompressorId, Options, WriteBatch, DB};

static DIR_SEQ: AtomicU32 = AtomicU32::new(0);

/// Unique temp directory that removes itself on drop.
struct TempDir(PathBuf);

impl TempDir {
    fn new(label: &str) -> Self {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or(Duration::ZERO)
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "oldblocks-test-{}-{}-{}-{}",
            label,
            process::id(),
            DIR_SEQ.fetch_add(1, Ordering::Relaxed),
            nanos
        ));
        fs::create_dir_all(&dir).unwrap();
        TempDir(dir)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn hash_for(height: u64) -> [u8; 32] {
    let mut hash = [0u8; 32];
    hash[..8].copy_from_slice(&height.to_be_bytes());
    hash[31] = 0xab;
    hash
}

/// Deterministic body of ~`size` bytes, repetitive so snappy actually
/// compresses.
fn body_for(height: u64, size: usize) -> Vec<u8> {
    let pattern = height.to_be_bytes().to_vec();
    let mut body = Vec::with_capacity(size);
    while body.len() < size {
        body.extend_from_slice(&pattern);
        body.push(b'x');
    }
    body.truncate(size);
    body
}

fn open_synth(dir: &Path, compressor_id: u8, write_buffer: usize) -> DB {
    let mut opt = Options::default();
    opt.create_if_missing = true;
    opt.compressor = compressor_id;
    opt.write_buffer_size = write_buffer;
    DB::open(dir, opt).unwrap()
}

/// Writes heights `1..=top` (body + index) plus the cursor, then closes.
/// When `wal_only` is set the last entry is written without any log flush,
/// and the handle is intentionally leaked so the data lives ONLY in the WAL
/// exactly like a crashed/live writer (rusty's Drop would flush the log and
/// the memtable would stay in memory — leaking skips even the log flush,
/// but the record must still be recoverable after a buffered rewrite; so we
/// flush the log but never create tables).
fn write_store(
    dir: &Path,
    compressor_id: u8,
    top: u64,
    body_size: usize,
    force_tables: bool,
) {
    let mut db = open_synth(dir, compressor_id, 64 * 1024);
    let mut wb = WriteBatch::default();
    wb.put(CURSOR_KEY, &top.to_be_bytes());
    for height in 1..=top {
        wb.put(&block_key(&hash_for(height)), &body_for(height, body_size));
        wb.put(&height_key(height), &hash_for(height));
    }
    db.write(wb, false).unwrap();
    db.flush().unwrap(); // durable in the WAL; memtable may stay in memory
    if force_tables {
        // Push everything into real SST files (compressed per `compressor`).
        db.compact_range(b"", b"\xff").unwrap();
    }
    drop(db);
}

fn expect_block(store: &OldBlockStore, height: u64, size: usize) {
    let (hash, body) = store.read_by_height(height).unwrap().expect("indexed");
    assert_eq!(hash, hash_for(height), "hash at height {}", height);
    assert_eq!(body, body_for(height, size), "body at height {}", height);
    assert_eq!(
        store.read_by_hash(&hash).unwrap().unwrap(),
        body_for(height, size)
    );
}

#[test]
fn roundtrip_plain_tables() {
    let dir = TempDir::new("plain");
    write_store(dir.path(), compressor::NoneCompressor::ID, 5, 256, true);
    let store = OldBlockStore::open_path(dir.path()).unwrap();
    assert_eq!(store.read_cursor().unwrap(), 5);
    for height in 1..=5u64 {
        expect_block(&store, height, 256);
    }
    assert!(store.read_by_height(6).unwrap().is_none());
    assert!(store.read_by_height(0).unwrap().is_none());
    let summary = store.height_index_summary().unwrap();
    assert_eq!(
        summary,
        HeightIndexSummary {
            entries: 5,
            first: Some(1),
            last: Some(5)
        }
    );
}

#[test]
fn roundtrip_snappy_tables() {
    let dir = TempDir::new("snappy");
    // Large repetitive bodies force compressed blocks in the SST files.
    write_store(
        dir.path(),
        compressor::SnappyCompressor::ID,
        8,
        8 * 1024,
        true,
    );
    // The synthetic writer really produced table files.
    let tables = fs::read_dir(dir.path())
        .unwrap()
        .filter_map(|e| e.ok())
        .filter(|e| e.file_name().to_string_lossy().ends_with(".ldb"))
        .count();
    assert!(tables > 0, "compact_range should have produced .ldb files");
    let store = OldBlockStore::open_path(dir.path()).unwrap();
    assert_eq!(store.read_cursor().unwrap(), 8);
    for height in 1..=8u64 {
        expect_block(&store, height, 8 * 1024);
    }
}

#[test]
fn wal_only_entries_replay_through_snapshot() {
    // Data exists ONLY in the WAL (no tables ever written, log flushed once)
    // — the situation of the live mainnet block dir at batch time.
    let dir = TempDir::new("wal");
    write_store(dir.path(), compressor::SnappyCompressor::ID, 3, 128, false);
    let has_tables = fs::read_dir(dir.path())
        .unwrap()
        .filter_map(|e| e.ok())
        .any(|e| e.file_name().to_string_lossy().ends_with(".ldb"));
    assert!(!has_tables, "precondition: data must live in the WAL only");

    let names_before = file_names(dir.path());
    let scratch = TempDir::new("wal-scratch");
    let store =
        OldBlockStore::open_snapshot(dir.path(), Some(scratch.path())).unwrap();
    assert_eq!(store.read_cursor().unwrap(), 3);
    for height in 1..=3u64 {
        expect_block(&store, height, 128);
    }
    // Snapshot flow must not touch the source.
    assert_eq!(file_names(dir.path()), names_before);
}

#[test]
fn create_snapshot_copies_and_cleans_up() {
    let dir = TempDir::new("snap");
    write_store(dir.path(), compressor::NoneCompressor::ID, 2, 64, true);
    let scratch = TempDir::new("snap-scratch");
    let names_before = file_names(dir.path());

    let guard = create_snapshot(dir.path(), scratch.path(), false, 3).unwrap();
    let snap_path = guard.path().to_path_buf();
    assert!(snap_path.join("CURRENT").exists());
    // The snapshot dir sits under the given scratch root.
    assert!(snap_path.starts_with(scratch.path()));
    // Guard drop removes the snapshot.
    drop(guard);
    assert!(!snap_path.exists());
    assert_eq!(file_names(dir.path()), names_before);
}

#[test]
fn kept_snapshot_survives_guard() {
    let dir = TempDir::new("keep");
    write_store(dir.path(), compressor::NoneCompressor::ID, 2, 64, true);
    let scratch_root = default_scratch_root();
    let guard = create_snapshot(dir.path(), &scratch_root, true, 3).unwrap();
    let snap_path = guard.path().to_path_buf();
    drop(guard);
    assert!(snap_path.exists());
    let _ = fs::remove_dir_all(&snap_path);
}

#[test]
fn missing_cursor_reads_as_zero() {
    let dir = TempDir::new("nocursor");
    {
        let mut db = open_synth(dir.path(), compressor::NoneCompressor::ID, 64 * 1024);
        let mut wb = WriteBatch::default();
        wb.put(&block_key(&hash_for(1)), b"body");
        db.write(wb, false).unwrap();
        db.compact_range(b"", b"\xff").unwrap();
    }
    let store = OldBlockStore::open_path(dir.path()).unwrap();
    assert_eq!(store.read_cursor().unwrap(), 0);
}

#[test]
fn malformed_cursor_is_an_error() {
    let dir = TempDir::new("badcursor");
    {
        let mut db = open_synth(dir.path(), compressor::NoneCompressor::ID, 64 * 1024);
        let mut wb = WriteBatch::default();
        wb.put(CURSOR_KEY, b"7bytes!");
        db.write(wb, false).unwrap();
        db.compact_range(b"", b"\xff").unwrap();
    }
    let store = OldBlockStore::open_path(dir.path()).unwrap();
    let err = store.read_cursor().unwrap_err();
    assert!(err.to_string().contains("cursor is malformed"), "{}", err);
}

#[test]
fn malformed_index_value_is_an_error() {
    let dir = TempDir::new("badindex");
    {
        let mut db = open_synth(dir.path(), compressor::NoneCompressor::ID, 64 * 1024);
        let mut wb = WriteBatch::default();
        wb.put(&height_key(4), &[0u8; 31]); // one byte short
        db.write(wb, false).unwrap();
        db.compact_range(b"", b"\xff").unwrap();
    }
    let store = OldBlockStore::open_path(dir.path()).unwrap();
    let err = store.read_by_height(4).unwrap_err();
    assert!(err.to_string().contains("malformed"), "{}", err);
}

#[test]
fn dangling_index_entry_is_an_error() {
    let dir = TempDir::new("dangling");
    {
        let mut db = open_synth(dir.path(), compressor::NoneCompressor::ID, 64 * 1024);
        let mut wb = WriteBatch::default();
        wb.put(&height_key(7), &hash_for(7)); // no body behind it
        db.write(wb, false).unwrap();
        db.compact_range(b"", b"\xff").unwrap();
    }
    let store = OldBlockStore::open_path(dir.path()).unwrap();
    let err = store.read_by_height(7).unwrap_err();
    assert!(
        err.to_string().contains("references missing body"),
        "{}",
        err
    );
}

#[test]
fn for_each_height_orders_and_stops() {
    let dir = TempDir::new("foreach");
    write_store(dir.path(), compressor::NoneCompressor::ID, 6, 32, true);
    let store = OldBlockStore::open_path(dir.path()).unwrap();

    let mut seen: Vec<(u64, [u8; 32])> = Vec::new();
    let visited = store
        .for_each_height(|height, hash| {
            seen.push((height, *hash));
            Ok(height < 4) // stop after height 4
        })
        .unwrap();
    assert_eq!(visited, 4);
    assert_eq!(
        seen.iter().map(|(h, _)| *h).collect::<Vec<_>>(),
        vec![1, 2, 3, 4]
    );
    assert_eq!(seen[0].1, hash_for(1));

    // Full scan counts every index entry, skipping non-index namespaces.
    let visited = store.for_each_height(|_, _| Ok(true)).unwrap();
    assert_eq!(visited, 6);
}

#[test]
fn key_layout_matches_old_store() {
    // Exact bytes of the old key layout: 0x01||hash, 0x02||height BE,
    // "_block.cursor".
    let mut expected = vec![0x01u8];
    expected.extend_from_slice(&[0x11; 32]);
    assert_eq!(block_key(&[0x11; 32]).as_slice(), expected.as_slice());
    let key = height_key(0x0102030405060708);
    assert_eq!(key.len(), 9);
    assert_eq!(key[0], KEY_PREFIX_BLOCK_INDEX);
    assert_eq!(key[1..], [0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08]);
    assert_eq!(oldblocks::parse_height_key(&key), Some(0x0102030405060708));
    assert_eq!(CURSOR_KEY, b"_block.cursor");
    let body = block_key(&[0x11; 32]);
    assert_eq!(parse_block_key(&body), Some([0x11; 32]));
    assert_eq!(parse_block_key(&key), None);
    assert_eq!(body[0], KEY_PREFIX_BLOCK);
}

/// Extra content-addressed bodies that the height index does not name are
/// the frozen-store signal for a historical side branch.
#[test]
fn scan_body_index_finds_extra_noncanonical_body() {
    let dir = TempDir::new("extra-body");
    write_store(dir.path(), compressor::NoneCompressor::ID, 3, 32, true);
    let orphan_hash = {
        let mut hash = [0u8; 32];
        hash[0] = 0xee;
        hash[31] = 0x01;
        hash
    };
    {
        let mut db = open_synth(dir.path(), compressor::NoneCompressor::ID, 64 * 1024);
        let mut wb = WriteBatch::default();
        wb.put(&block_key(&orphan_hash), b"side-branch-body");
        db.write(wb, false).unwrap();
        db.compact_range(b"", b"\xff").unwrap();
    }
    let store = OldBlockStore::open_path(dir.path()).unwrap();
    let scan = store.scan_body_index().unwrap();
    assert_eq!(scan.body_count, 4);
    assert_eq!(scan.index_count, 3);
    assert_eq!(scan.extra_bodies, vec![orphan_hash]);
    assert!(scan.dangling_index.is_empty());
    assert_eq!(
        store.read_by_hash(&orphan_hash).unwrap().as_deref(),
        Some(b"side-branch-body".as_slice())
    );
    // Canonical height lookup still returns the indexed body, not the extra.
    expect_block(&store, 1, 32);
}

#[test]
fn genesis_resolution_falls_back_to_constants() {
    // Without a store: constants.
    let resolved = resolve_genesis(None).unwrap();
    assert_eq!(resolved.origin, GenesisOrigin::Constants);
    assert_eq!(resolved.body.len(), 131);

    // With a store that has no height 0 (the normal old-store situation).
    let dir = TempDir::new("genesis");
    write_store(dir.path(), compressor::NoneCompressor::ID, 2, 32, true);
    let store = OldBlockStore::open_path(dir.path()).unwrap();
    let resolved = resolve_genesis(Some(&store)).unwrap();
    assert_eq!(resolved.origin, GenesisOrigin::Constants);
    assert_eq!(
        oldblocks::hexutil::encode(&resolved.hash),
        oldblocks::GENESIS_HASH_HEX
    );

    // With a store that DOES hold a height-0 entry: database wins.
    let dir2 = TempDir::new("genesis-db");
    {
        let mut db = open_synth(dir2.path(), compressor::NoneCompressor::ID, 64 * 1024);
        let mut wb = WriteBatch::default();
        let mut genesis_hash = [0u8; 32];
        genesis_hash.copy_from_slice(
            &oldblocks::hexutil::decode(oldblocks::GENESIS_HASH_HEX).unwrap(),
        );
        let genesis_body =
            oldblocks::hexutil::decode(oldblocks::GENESIS_BLOCK_HEX).unwrap();
        wb.put(&block_key(&genesis_hash), &genesis_body);
        wb.put(&height_key(0), &genesis_hash);
        db.write(wb, false).unwrap();
        db.compact_range(b"", b"\xff").unwrap();
    }
    let store2 = OldBlockStore::open_path(dir2.path()).unwrap();
    let resolved = resolve_genesis(Some(&store2)).unwrap();
    assert_eq!(resolved.origin, GenesisOrigin::Database);
    assert_eq!(resolved.body.len(), 131);
}

fn file_names(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(dir)
        .unwrap()
        .filter_map(|e| e.ok())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

/// Sanity: the iterator prefix scan sees the cursor key and both
/// namespaces (used by the state dump path).
#[test]
fn for_each_entry_covers_all_namespaces() {
    let dir = TempDir::new("namespaces");
    write_store(dir.path(), compressor::NoneCompressor::ID, 2, 32, true);
    let store = OldBlockStore::open_path(dir.path()).unwrap();
    let mut blocks = 0;
    let mut index = 0;
    let mut cursor_seen = false;
    store
        .for_each_entry(|key, _| {
            match key.first() {
                Some(&oldblocks::KEY_PREFIX_BLOCK) => blocks += 1,
                Some(&KEY_PREFIX_BLOCK_INDEX) => index += 1,
                _ => {
                    if key == CURSOR_KEY {
                        cursor_seen = true;
                    }
                }
            }
            Ok(true)
        })
        .unwrap();
    assert_eq!((blocks, index, cursor_seen), (2, 2, true));
}
