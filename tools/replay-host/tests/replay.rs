//! replay-host integration tests.
//!
//! Live-dataset tests run against the FROZEN replay snapshot when it is
//! present at the default path (or `$REPLAY_HOST_DATA`) and are skipped
//! otherwise, so `cargo test` stays green on machines without the dataset.

#![forbid(unsafe_code)]

use std::collections::BTreeMap;
use std::sync::Arc;

use engine::state::{FrozenDelta, SnapshotId, VersionStep};
use engine::storage::{CommitMeta, SharedStorageBatch, Storage, StorageBatch};
use field::Hash;
use sys::{Bytes, ToHex};

use replay_host::run::{Mode, DEFAULT_TARGET};
use replay_host::store::ReplayStorage;
use replay_host::test_support;

/// One dump row: `hex(key) TAB hex(value)`.
fn line(k: &[u8], v: &[u8]) -> String {
    format!("{}\t{}\n", k.to_hex(), v.to_hex())
}

/// The frozen block snapshot (read-only).
fn data_dir() -> Option<std::path::PathBuf> {
    if let Ok(dir) = std::env::var("REPLAY_HOST_DATA") {
        let p = std::path::PathBuf::from(dir);
        return if p.is_dir() { Some(p) } else { None };
    }
    let p = std::path::PathBuf::from(replay_host::run::DEFAULT_DATA);
    if p.is_dir() {
        Some(p)
    } else {
        None
    }
}

/// The replay-efficient backend opens the mainnet engine on a fresh store:
/// genesis state installed, identity = (0, pinned genesis hash), durable
/// snapshot bound to height 0, rows = the old initialize rows.
#[test]
fn genesis_feed_and_identity() {
    let storage = ReplayStorage::new();
    let engine = engine::Engine::open(mainnet::Mainnet, storage).expect("open");
    let (chain_id, genesis_hash) = engine.identity();
    assert_eq!(chain_id, mainnet::params::MAINNET_CHAIN_ID);
    assert_eq!(genesis_hash.to_hex(), oldblocks::GENESIS_HASH_HEX);

    let snap = engine.durable_snapshot();
    let bind = snap.bind();
    assert_eq!(bind.height, 0);
    assert_eq!(bind.block_hash, genesis_hash);

    let rows = test_support::dump_rows(&engine.storage().clone(), &snap);
    assert_eq!(rows.len(), 6, "genesis rows: 5 balances + _consensus.diamond_form");
    assert!(rows.contains_key(b"_consensus.diamond_form".as_slice()));
}

/// The frozen genesis body decodes under the sealed hasher to the pinned
/// hash (the same bytes the old store serves for height 0 via constants).
#[test]
fn frozen_genesis_body_decodes() {
    let body = oldblocks::genesis::genesis_body().expect("genesis constants");
    let engine = engine::Engine::open(mainnet::Mainnet, ReplayStorage::new()).expect("open");
    let block = engine.decode_block(sys::Bytes::from_vec(body)).expect("decode");
    assert_eq!(block.hash().to_hex(), oldblocks::GENESIS_HASH_HEX);
    assert_eq!(block.block().header.height, 0);
}

/// Live-dataset window (single test: the old LevelDB snapshot takes an
/// exclusive open lock, so dataset users must serialize). Part 1: the first
/// 100 blocks execute and commit; the durable snapshot reaches the target
/// height and its bind hash matches the store's height-index hash. Part 2:
/// trusted replay must also complete through 20,000; a height-tagged
/// failure is useful diagnostics, not a passing replay.
#[test]
fn frozen_dataset_replay_windows() {
    let Some(dir) = data_dir() else {
        eprintln!("skipping: frozen replay dataset not present");
        return;
    };

    let cfg = test_support::run_config(dir.clone(), 100, Mode::Trusted);
    let summary = test_support::run(cfg).expect("replay to 100");
    assert!(summary.contains("durable_height=100"), "{summary}");

    let db = tempfile::tempdir().unwrap();
    for (from, to, mode) in
        [(0, 30, Mode::Trusted), (30, 70, Mode::FastSync), (70, 100, Mode::Trusted)]
    {
        let mut cfg = test_support::run_config(dir.clone(), to, mode);
        cfg.storage = replay_host::run::StorageKind::Db(db.path().to_path_buf());
        cfg.commit_every = 17;
        let resumed = test_support::run(cfg).expect("persistent replay");
        assert!(resumed.contains(&format!("from={from} to={to} ")), "{resumed}");
        assert!(resumed.contains(&format!("durable_height={to} ")), "{resumed}");
        if to == 100 {
            let hash =
                summary.split_once("durable_hash=").unwrap().1.split_whitespace().next().unwrap();
            assert!(resumed.contains(&format!("durable_hash={hash} ")), "{resumed}");
        }
    }

    let cfg = test_support::run_config(dir.clone(), 20_000, Mode::Trusted);
    let summary = test_support::run(cfg).expect("replay to 20000");
    assert!(summary.contains("durable_height=20000"), "{summary}");

    // B3: extra noncanonical bodies vs the height index (same exclusive
    // LevelDB lock as the windows above — keep this in the serialized test).
    let source = replay_host::source::BlockSource::open(&dir).expect("open frozen store");
    let scan = source.scan_body_index().expect("scan");
    eprintln!(
        "B3 scan body_count={} index_count={} extra={} dangling={}",
        scan.body_count,
        scan.index_count,
        scan.extra_bodies.len(),
        scan.dangling_index.len()
    );
    assert!(scan.dangling_index.is_empty(), "dangling index entries");
    let engine = engine::Engine::open(mainnet::Mainnet, ReplayStorage::new()).expect("open");
    // Check the Explorer contract fixture against the actual fee-inclusive leaf.
    if source.cursor() >= 807_453 {
        use base::types::merkle::{transaction_path, verify_transaction_path};
        use mainnet::headers::{verify_header, ASERT_UPGRADE_HEIGHT};
        let read = |height| {
            let (hash, body) = source.read_height(height).unwrap();
            let block = engine.decode_block(sys::Bytes::from_vec(body)).unwrap();
            assert_eq!(block.hash(), hash);
            block
        };
        let anchor = read(ASERT_UPGRADE_HEIGHT);
        let parent = read(807_452);
        let block = read(807_453);
        let h = &block.block().header;
        let pow = verify_header(
            h,
            &parent.block().header,
            h.timestamp.value(),
            Some(&anchor.block().header),
        )
        .unwrap();
        assert_eq!(pow, block.hash());
        let leaves = block.block().tx_hashes();
        let index = leaves
            .iter()
            .position(|hash| {
                hash.to_hex() == "c0edbf7690e3509e471678f2958ffeae45e69f35c4464df48df410d2d3ea7d18"
            })
            .expect("contract transaction in block 807453");
        let path = transaction_path(&leaves, index).unwrap();
        let included = |hash| {
            verify_transaction_path(hash, index, h.tx_count as usize, &path, &h.mrkl_root)
        };
        assert!(included(leaves[index]));
        assert!(!included(block.block().txs[index].id()));
    }
    let mut obtainable = 0usize;
    let sample = {
        let bytes = sys::bytes_from_hex(
            b"00000000003b961571cc5fef433fd29785f1c40018ff5fd1a646083a620e8998",
            32,
        )
        .expect("sample hash");
        let mut raw = [0u8; 32];
        raw.copy_from_slice(&bytes);
        Hash::from(raw)
    };
    let mut saw_sample = false;
    for hash_bytes in &scan.extra_bodies {
        let hash = Hash::from(*hash_bytes);
        let body = source.read_by_hash(&hash).expect("read hash").expect("extra body present");
        let block = engine
            .decode_block(sys::Bytes::from_vec(body))
            .unwrap_or_else(|e| panic!("decode extra {}: {}", hash.to_hex(), e.msg));
        assert_eq!(block.hash(), hash, "sealed hash must match store key");
        let height = block.block().header.height;
        let prev = block.block().header.prev_hash;
        let parent_canonical = if height == 0 {
            false
        } else {
            match source.read_height(height - 1) {
                Ok((parent_hash, _)) => parent_hash == prev,
                Err(_) => false,
            }
        };
        if hash == sample {
            saw_sample = true;
            assert_eq!(height, 807668);
            assert!(parent_canonical, "B3 sample parent must be canonical");
        }
        if parent_canonical {
            obtainable += 1;
        }
    }
    eprintln!("B3 extras with canonical parent: {obtainable}/{}", scan.extra_bodies.len());
    if !scan.extra_bodies.is_empty() {
        assert!(saw_sample, "expected frozen B3 sample hash in extra bodies");
        assert!(obtainable >= 1, "at least one extra body must have a canonical parent");
    }
}

/// Dump format: sorted `key_hex TAB value_hex` rows.
#[test]
fn dump_format_is_sorted_hex() {
    let engine = engine::Engine::open(mainnet::Mainnet, ReplayStorage::new()).expect("open");
    let tmp = std::env::temp_dir().join(format!("replay-host-dump-{}.jsonl", std::process::id()));
    let cfg = test_support::DumpConfig { dump: Some(tmp.clone()), compare: None };
    let report = test_support::dump_and_compare(&engine.storage().clone(), &cfg)
        .expect("dump")
        .expect("report");
    assert!(report.contains("diff_count=0"), "{report}");
    let text = std::fs::read_to_string(&tmp).expect("read dump");
    let mut prev: Option<String> = None;
    for line in text.lines() {
        let (k, v) = line.split_once('\t').expect("tab");
        assert!(!k.is_empty() && !v.is_empty());
        assert!(k.chars().all(|c| c.is_ascii_hexdigit()));
        assert!(v.chars().all(|c| c.is_ascii_hexdigit()));
        if let Some(prev) = &prev {
            assert!(k > prev.as_str(), "rows must be sorted: {k} after {prev}");
        }
        prev = Some(k.to_string());
    }
    assert!(text.lines().count() >= 6);
    let _ = std::fs::remove_file(&tmp);
}

/// Compare-mode diff counting against a synthetic old dump pair:
/// value drift + old-only + replay-only are each counted once; the
/// `_chain.root_hash` marker is excluded.
#[test]
fn compare_counts_diffs_by_class() {
    let dir = std::env::temp_dir().join(format!("replay-host-cmp-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("tmp dir");
    // Rows are hex-encoded in the dump format (the real dump writes the
    // human keys as the hex of their ASCII bytes). Byte order: the numeric
    // keys (0x30..) sort before the 0x5f `_chain.*` marker.
    let mut text = line(b"0001", &[0x00]);
    text += &line(b"0002", &[0x01]);
    text += &line(b"0003", &[0x02]);
    text += &line(b"0004", &[0x03]);
    text += &line(b"_chain.root_hash", &[0x00]);
    let old = dir.join("old.jsonl");
    std::fs::write(&old, text).expect("write old");
    let cfg = test_support::DumpConfig { dump: None, compare: Some(old.clone()) };
    let rows = vec![
        (b"0001".to_vec(), vec![0x00u8]),
        (b"0002".to_vec(), vec![0x99u8]), // value drift
        (b"0004".to_vec(), vec![0x03u8]), // shared
        (b"0005".to_vec(), vec![0x04u8]), // replay-only
    ];
    let report = test_support::compare_rows(&cfg, rows).expect("compare");
    assert_eq!(
        report.diff_count,
        3,
        "{:?}",
        report.first.iter().map(|d| (d.side, d.key_hex.clone())).collect::<Vec<_>>()
    );
    let sides: Vec<&str> = report.first.iter().map(|d| d.side).collect();
    assert!(sides.contains(&"value"));
    assert!(sides.contains(&"old"));
    assert!(sides.contains(&"replay"));
    let _ = std::fs::remove_dir_all(&dir);
}

/// An equal synthetic pair diffs to zero (and the marker is excluded even
/// when only the old side carries it).
#[test]
fn compare_equal_pair_diffs_zero() {
    let dir = std::env::temp_dir().join(format!("replay-host-eq-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("tmp dir");
    // Byte order: 0x5f (`_chain.*`) sorts before 0x61 (`aa`).
    let mut text = line(b"_chain.root_height", &[0x0c, 0x5b, 0xbe]);
    text += &line(b"aa", &[0x01, 0x02]);
    text += &line(b"bb", &[0x03, 0x04]);
    let old = dir.join("old.jsonl");
    std::fs::write(&old, text).expect("write old");
    let cfg = test_support::DumpConfig { dump: None, compare: Some(old) };
    let rows = vec![(b"aa".to_vec(), vec![0x01u8, 0x02]), (b"bb".to_vec(), vec![0x03u8, 0x04])];
    let report = test_support::compare_rows(&cfg, rows).expect("compare");
    assert_eq!(report.diff_count, 0);
    assert_eq!(report.old_rows, 2, "marker excluded from the old side count");
    let _ = std::fs::remove_dir_all(&dir);
}

/// CLI parse: persistent storage, validation-time, side-hash, and mode names.
#[test]
fn parse_cli_db_validation_time_and_modes() {
    for storage in ["file:/tmp/old", "delta:/tmp/old"] {
        let args = ["trusted", "--storage", storage].into_iter().map(str::to_owned);
        assert!(replay_host::run::parse_args(args).is_err());
    }
    let cfg = replay_host::run::parse_args(
        ["strict", "--storage", "db:/tmp/replay-db", "--validation-time", "max", "--to", "4"]
            .into_iter()
            .map(str::to_string),
    )
    .expect("parse");
    assert_eq!(cfg.mode, Mode::Strict);
    match cfg.storage {
        replay_host::run::StorageKind::Db(dir) => {
            assert_eq!(dir, std::path::PathBuf::from("/tmp/replay-db"));
        }
        other => panic!("expected db storage, got {other:?}"),
    }
    assert_eq!(cfg.validation_time, replay_host::run::ValidationTime::Fixed(u64::MAX));

    let cfg = replay_host::run::parse_args(
        ["replay", "--validation-time", "1700000000"].into_iter().map(str::to_string),
    )
    .expect("parse replay");
    assert_eq!(cfg.mode, Mode::Replay);
    assert_eq!(cfg.validation_time, replay_host::run::ValidationTime::Fixed(1_700_000_000));

    let default = replay_host::run::parse_args(std::iter::empty()).expect("parse default mode");
    assert_eq!(default.mode, Mode::Archive);
    let archive =
        replay_host::run::parse_args(["archive".to_string()].into_iter()).expect("parse archive");
    assert_eq!(archive.mode, Mode::Archive);

    let usage = replay_host::run::usage();
    assert!(usage.contains("not Legacy Replay") || usage.contains("Legacy canonical Replay"));
    assert!(usage.contains("db:<dir>"));
    assert!(usage.contains("--validation-time"));
}

/// mismatch exit contract: diff_count=0 is success; any other count is a
/// mismatch. `diff_count=10` must not be mistaken for zero.
#[test]
fn mismatch_diff_count_parser() {
    assert_eq!(
        replay_host::run::summary_diff_count("dump rows=1 old rows=1 diff_count=0"),
        Some(0)
    );
    assert_eq!(
        replay_host::run::summary_diff_count("dump rows=1 old rows=1 diff_count=10"),
        Some(10)
    );
    assert_eq!(replay_host::run::summary_diff_count("replay complete"), None);
}

/// Strict Chain order: a block that fails validate_stateless must not reach
/// arrive/admission (old discover: intrinsic first).
#[test]
fn strict_stateless_runs_before_arrive() {
    use std::sync::atomic::{AtomicUsize, Ordering};

    use base::consensus::{BlockHistory, ForkChoiceKey, LongestHeightForkChoice};
    use base::types::BlockPkgView;
    use chain::{AdmissionBlock, AdmissionDecision, AdmissionHooks, Branch, Chain, ChainConfig};
    use mainnet::{BlockRef, Mainnet, MainnetRules};

    struct ProbeChain;
    impl ChainConfig for ProbeChain {
        type Engine = Mainnet;
        type Validator = MainnetRules;
        type Admission = RecHooks;
        type Choice = LongestHeightForkChoice;
    }

    struct RecHooks {
        arrive: Arc<AtomicUsize>,
        admission: Arc<AtomicUsize>,
    }
    impl AdmissionHooks<BlockRef> for RecHooks {
        fn arrive(
            &self,
            _block: &AdmissionBlock<BlockRef>,
            _fast_sync: bool,
            _now: u64,
            _canonical_history: Option<&dyn BlockHistory>,
        ) -> sys::Rerr {
            self.arrive.fetch_add(1, Ordering::SeqCst);
            Ok(())
        }
        fn admission(
            &self,
            _block: &AdmissionBlock<BlockRef>,
            _fast_sync: bool,
            _now: u64,
        ) -> sys::Ret<AdmissionDecision> {
            self.admission.fetch_add(1, Ordering::SeqCst);
            Ok(AdmissionDecision::Accept)
        }
    }
    struct EmptyHistory;
    impl BlockHistory for EmptyHistory {
        fn stable_height(&self) -> sys::Ret<u64> {
            Ok(0)
        }
        fn block_at_height(
            &self,
            _height: u64,
        ) -> sys::Ret<Option<std::sync::Arc<dyn BlockPkgView>>> {
            Ok(None)
        }
    }

    let engine = engine::Engine::open(mainnet::Mainnet, ReplayStorage::new()).expect("open");
    let genesis = engine::EngineConfig::genesis(&mainnet::Mainnet).expect("genesis");
    let arrive = Arc::new(AtomicUsize::new(0));
    let admission = Arc::new(AtomicUsize::new(0));
    let mut chain = Chain::<ProbeChain>::new(
        engine.clone(),
        MainnetRules::new(),
        RecHooks { arrive: arrive.clone(), admission: admission.clone() },
        LongestHeightForkChoice,
    );
    let err = match chain.evaluate_block(
        &genesis,
        Branch {
            parent: &genesis,
            snapshot: engine.durable_snapshot(),
            history: &EmptyHistory,
            score: &ForkChoiceKey::from_height(0),
        },
        u64::MAX,
    ) {
        Ok(_) => panic!("genesis fails the claimed-difficulty PoW gate"),
        Err(err) => err,
    };
    assert!(err.msg.contains("block data PoW check failed"), "stateless must fail first: {err}");
    assert_eq!(arrive.load(Ordering::SeqCst), 0, "arrive must not run");
    assert_eq!(admission.load(Ordering::SeqCst), 0, "admission must not run");
}

#[test]
fn replay_body_buffers_share_full_ranges_and_compact_slices() {
    let storage = ReplayStorage::new_store();
    let _engine = engine::Engine::open(mainnet::Mainnet, storage.clone()).unwrap();
    let hash = Hash::from([1; 32]);
    let body = vec![1, 2, 3, 4];
    let ptr = body.as_ptr();
    storage.put_body(1, &hash, body).unwrap();
    let shared = storage.read_body_shared(&hash).unwrap().unwrap();
    assert_eq!(shared.as_ptr(), ptr);
    let mut owned = storage.read_body(&hash).unwrap().unwrap();
    owned[0] = 9;
    assert_eq!(shared.as_ref(), &[1, 2, 3, 4]);
    let conflict = storage.put_body_shared(1, &hash, Bytes::from_vec(owned));
    assert!(conflict.unwrap_err().is(engine::codes::STORAGE_CORRUPT));
    assert_eq!(storage.read_body_shared(&hash).unwrap().unwrap().as_ptr(), ptr);

    let sliced_hash = Hash::from([2; 32]);
    let full_hash = Hash::from([3; 32]);
    let slice = shared.slice(1, 2);
    let batch = SharedStorageBatch {
        steps: Vec::new(),
        bodies: vec![(2, sliced_hash, slice.clone()), (3, full_hash, shared)],
        meta_puts: vec![(b"published".to_vec(), b"yes".to_vec())],
        meta_dels: Vec::new(),
        state_marker: None,
    };
    storage.commit_batch_shared(storage.durable_snapshot().as_ref(), batch).unwrap();
    let stored = storage.read_body_shared(&sliced_hash).unwrap().unwrap();
    assert_eq!(stored, slice);
    assert_ne!(stored.as_ptr(), slice.as_ptr());
    let again = storage.read_body_shared(&sliced_hash).unwrap().unwrap();
    assert_eq!(again.as_ptr(), stored.as_ptr());
    assert_eq!(storage.read_body_shared(&full_hash).unwrap().unwrap().as_ptr(), ptr);
    assert_eq!(storage.read_meta(b"published").unwrap(), Some(b"yes".to_vec()));
}

/// Metadata-only commit: SnapshotId stays, generation advances, meta is
/// visible, and a later step-carrying batch still applies meta_puts.
#[test]
fn replay_backend_metadata_only_generation() {
    let storage = ReplayStorage::new_store();
    let marker_hash = Hash::from([7u8; 32]);
    let snap = storage
        .initialize(
            vec![(b"k1".to_vec(), vec![1u8])],
            CommitMeta { height: 0, hash: marker_hash, marker: b"genesis".to_vec() },
            vec![(b"meta".to_vec(), vec![9u8])],
        )
        .expect("initialize");
    let gen0 = storage.checkpoint().generation();
    let id0 = snap.id();

    let batch = StorageBatch {
        steps: Vec::new(),
        bodies: Vec::new(),
        meta_puts: vec![(b"meta2".to_vec(), vec![8u8])],
        meta_dels: Vec::new(),
        state_marker: Some(CommitMeta { height: 0, hash: marker_hash, marker: b"opaque".to_vec() }),
    };
    let after = storage.commit_batch(snap.as_ref(), batch).expect("metadata-only");
    assert_eq!(after.id(), id0, "metadata-only must keep SnapshotId");
    assert_eq!(storage.checkpoint().generation(), gen0 + 1);
    assert_eq!(after.checkpoint_record().generation(), gen0 + 1);
    assert_eq!(after.bind().height, 0);
    assert_eq!(storage.read_meta(b"meta2").expect("meta").as_deref(), Some(&[8u8][..]));
    assert_eq!(storage.read_meta(b"meta").expect("meta").as_deref(), Some(&[9u8][..]));

    // Step-carrying commit must still apply meta_puts (was dropped before).
    let mut changes = BTreeMap::new();
    changes.insert(b"k1".to_vec(), Some(vec![11u8]));
    let delta = Arc::new(FrozenDelta::from_changes(changes));
    let parent = storage.durable_snapshot();
    let step = VersionStep::new(parent.id(), marker_hash, Arc::clone(&delta));
    let batch = StorageBatch {
        steps: vec![step],
        bodies: Vec::new(),
        meta_puts: vec![(b"after-step".to_vec(), vec![1u8])],
        meta_dels: Vec::new(),
        state_marker: Some(CommitMeta { height: 1, hash: marker_hash, marker: b"r".to_vec() }),
    };
    storage.commit_batch(parent.as_ref(), batch).expect("step+meta");
    assert_eq!(storage.read_meta(b"after-step").expect("meta").as_deref(), Some(&[1u8][..]));

    // Empty everything is rejected.
    let empty = StorageBatch {
        steps: Vec::new(),
        bodies: Vec::new(),
        meta_puts: Vec::new(),
        meta_dels: Vec::new(),
        state_marker: None,
    };
    let err = match storage.commit_batch(after.as_ref(), empty) {
        Err(e) => e,
        Ok(_) => panic!("empty batch must be refused"),
    };
    assert!(err.msg.contains("no metadata") || err.msg.contains("empty"), "{err}");
}

/// The replay backend's commit chain: steps chain from the durable base,
/// child ids verify, forged steps and stale bases are refused, and the
/// default target constant is the E-ORCH root height.
#[test]
fn replay_backend_commit_validation() {
    assert_eq!(DEFAULT_TARGET, 809_918);

    let storage = ReplayStorage::new();
    let marker_hash = Hash::from([7u8; 32]);
    let marker = CommitMeta { height: 0, hash: marker_hash, marker: b"genesis".to_vec() };
    let snap = storage
        .initialize(
            vec![(b"k1".to_vec(), vec![1u8]), (b"k2".to_vec(), vec![2u8])],
            marker,
            vec![(b"meta".to_vec(), vec![9u8])],
        )
        .expect("initialize");

    // A legitimate step: put k1=10, delete k2.
    let mut changes = BTreeMap::new();
    changes.insert(b"k1".to_vec(), Some(vec![10u8]));
    changes.insert(b"k2".to_vec(), None);
    let delta = Arc::new(FrozenDelta::from_changes(changes));
    let step = VersionStep::new(snap.id(), marker_hash, Arc::clone(&delta));
    let base = storage.durable_snapshot();
    let batch = StorageBatch {
        steps: vec![step.clone()],
        bodies: Vec::new(),
        meta_puts: Vec::new(),
        meta_dels: Vec::new(),
        state_marker: Some(CommitMeta { height: 1, hash: marker_hash, marker: b"r".to_vec() }),
    };
    let new_snap = storage.commit_batch(base.as_ref(), batch).expect("commit");
    assert_eq!(new_snap.id(), step.child());
    assert_eq!(new_snap.bind().height, 1);
    assert_eq!(new_snap.get(b"k1").expect("get").as_deref(), Some(&[10u8][..]));
    assert_eq!(new_snap.get(b"k2").expect("get"), None);
    // Metadata lives in its own namespace (read_meta), never in state rows.
    assert_eq!(storage.read_meta(b"meta").expect("read_meta").as_deref(), Some(&[9u8][..]));

    // A forged child id is refused.
    let forged = VersionStep::from_parts_unchecked(
        new_snap.id(),
        SnapshotId::new([0xAAu8; 32]),
        marker_hash,
        Arc::new(FrozenDelta::from_changes(BTreeMap::new())),
    );
    let base = storage.durable_snapshot();
    let batch = StorageBatch {
        steps: vec![forged],
        bodies: Vec::new(),
        meta_puts: Vec::new(),
        meta_dels: Vec::new(),
        state_marker: None,
    };
    let err = match storage.commit_batch(base.as_ref(), batch) {
        Err(e) => e,
        Ok(_) => panic!("forged step must be refused"),
    };
    assert!(err.msg.contains("child id"), "{err}");

    // A stale base is refused: `snap` is the pre-commit genesis handle, the
    // current durable generation is one step ahead of it.
    let batch = StorageBatch {
        steps: vec![step],
        bodies: Vec::new(),
        meta_puts: Vec::new(),
        meta_dels: Vec::new(),
        state_marker: None,
    };
    let err = match storage.commit_batch(snap.as_ref(), batch) {
        Err(e) => e,
        Ok(_) => panic!("stale base must be refused"),
    };
    assert!(err.msg.contains("not the current durable"), "{err}");
}
