//! Scan a frozen block store through Chain and commit the resulting state
//! in batches. The host supplies branch history and a fixed validation clock.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

use base::consensus::ForkChoiceKey;
use base::types::BlockPkgView;
use chain::{Branch, HistoricalMode};
use engine::cap::{TrustCred, TrustedLinearSource};
use engine::storage::{CommitMeta, Storage, StorageBatch};
const ARCHIVE_HEIGHT: u64 = 809_918;
// Terminal hash of the frozen reference dump.
const ARCHIVE_TIP: &str = "0000000000590b9b156a7d4aa227d925aea4037fb852a26776b1fb34418cf45e";
use mainnet::{Mainnet, MainnetHooks, MainnetRules};
use sys::{Ret, ToHex};

use crate::compare::{scan_into_sink, ScanSink};
use crate::history::ReplayHistory;
use crate::source::BlockSource;
use crate::store::ReplayStorage;

/// Default replay tip: the old state snapshot's root height (E-ORCH).
pub const DEFAULT_TARGET: u64 = ARCHIVE_HEIGHT;
/// Default frozen dataset location (absolute, read-only).
pub const DEFAULT_DATA: &str = "replay-data/blk-snap";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Archive,
    Trusted,
    /// Fully trusted state bootstrap with parallel decode and pipelined commits.
    FastSync,
    Strict,
    /// Canonical replay: HostReplay credential, skip arrive/admission and
    /// structural verify, still call before/after with fast_sync=true.
    Replay,
    /// Side-branch recovery: FullPrepare, skip verify and hooks.
    Side,
}

#[derive(Clone, Debug)]
pub enum StorageKind {
    /// The replay-efficient backend in this crate (default; memory-bounded).
    Replay,
    /// The engine's reference in-memory backend (smoke scale only).
    Mem,
    Db(PathBuf),
}

/// Injected `validate_parent` clock. The engine never reads the wall clock.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ValidationTime {
    /// Unix seconds captured once at run start (old `curtimes()` stand-in).
    HostStart,
    /// Caller-fixed unix seconds, including `u64::MAX` (`max`).
    Fixed(u64),
}

#[derive(Clone, Debug)]
pub struct Config {
    pub mode: Mode,
    pub data: PathBuf,
    pub from: Option<u64>,
    pub to: u64,
    pub commit_every: usize,
    pub storage: StorageKind,
    pub dump: Option<PathBuf>,
    pub compare: Option<PathBuf>,
    pub progress_every: u64,
    /// Host debugging: save/load the replay backend durable state.
    pub save_ckpt: Option<PathBuf>,
    pub load_ckpt: Option<PathBuf>,
    /// Injected parent-validation clock.
    pub validation_time: ValidationTime,
    /// After the linear prefix, FullPrepare-execute these bodies by hash
    /// in order, without admission/verify and without moving the durable tip.
    pub side_hashes: Vec<field::Hash>,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            mode: Mode::Archive,
            data: PathBuf::from(DEFAULT_DATA),
            from: None,
            to: DEFAULT_TARGET,
            commit_every: 2000,
            storage: StorageKind::Replay,
            dump: None,
            compare: None,
            progress_every: 10_000,
            save_ckpt: None,
            load_ckpt: None,
            validation_time: ValidationTime::HostStart,
            side_hashes: Vec::new(),
        }
    }
}

pub fn usage() -> String {
    format!(
        "usage: replay-host [archive|strict|trusted|fast-sync|replay|side] [options]\n\
         \x20 modes:\n\
         \x20   archive  Full validation of the pinned mainnet archive (default)\n\
         \x20            with historical pre-ASERT difficulty rules\n\
         \x20   fast-sync Trusted frozen bodies ONLY; skip consensus and admission,\n\
         \x20             parallel decode, ordered execution and async state commits\n\
         \x20   trusted  FastSync cap; hooks short-circuit; THIS HOST still runs\n\
         \x20            validate_parent as a frozen-history integrity check\n\
         \x20            (not Legacy Replay)\n\
         \x20   replay   Legacy canonical Replay: HostReplay, skip arrive/admission\n\
         \x20            and structural verify, still before/after with fast_sync=true\n\
         \x20   strict   cap_strict; order = validate_stateless -> parent available\n\
         \x20            -> arrive/admission -> validate_parent\n\
         \x20   side     FullPrepare; skip verify and hooks (old replay_side)\n\
         \x20 --data <dir>          frozen blk-snap directory (default {DEFAULT_DATA})\n\
         \x20 --to <height>         replay tip (default {DEFAULT_TARGET})\n\
         \x20 --from <height>       start height (default: durable checkpoint height)\n\
         \x20 --commit-every <n>    blocks per commit_batch (default 2000)\n\
         \x20 --storage <kind>      replay | mem | db:<dir> (default replay)\n\
         \x20 --dump <out.jsonl>    write the scan_state dump (key_hex TAB value_hex)\n\
         \x20 --compare <old.jsonl> diff against the old dump (excl. _chain.* markers)\n\
         \x20 --progress-every <n>  progress line interval (default 10000)\n\
         \x20 --save-ckpt <file>    save replay storage durable state at the end\n\
         \x20 --load-ckpt <file>    resume replay storage from a saved checkpoint\n\
         \x20 --validation-time <n|max>\n\
         \x20                       injected validate_parent clock (default: host Unix\n\
         \x20                       seconds captured once at start). `max` = u64::MAX,\n\
         \x20                       the historical-sample integrity stand-in.\n\
         \x20 --side-hash <hex>     after the linear prefix, read this body by hash and\n\
         \x20                       FullPrepare-execute it without admission/verify;\n\
         \x20                       durable canonical tip is unchanged.\n\
         exit: 0 ok (diff 0 or no compare); 2 usage; 3 replay failure or diff>0"
    )
}

/// Parse the CLI mode and option pairs.
pub fn parse_args(args: impl Iterator<Item = String>) -> Ret<Config> {
    let mut cfg = Config::default();
    let mut mode: Option<Mode> = None;
    let mut it: std::collections::VecDeque<String> = args.collect();
    while let Some(arg) = it.pop_front() {
        let flag = |name: &str, it: &mut std::collections::VecDeque<String>| -> Option<String> {
            if arg == name {
                it.pop_front()
            } else if let Some(rest) = arg.strip_prefix(&format!("{name}=")) {
                Some(rest.to_string())
            } else {
                None
            }
        };
        if !arg.starts_with("--") {
            match arg.as_str() {
                "archive" => {
                    mode = Some(Mode::Archive);
                    continue;
                }
                "fast-sync" => {
                    mode = Some(Mode::FastSync);
                    continue;
                }
                "trusted" => {
                    mode = Some(Mode::Trusted);
                    continue;
                }
                "strict" => {
                    mode = Some(Mode::Strict);
                    continue;
                }
                "replay" => {
                    mode = Some(Mode::Replay);
                    continue;
                }
                "side" => {
                    mode = Some(Mode::Side);
                    continue;
                }
                _ => return Err(sys::errf!("unknown positional argument {arg:?}\n{}", usage())),
            }
        }
        if arg == "--help" || arg == "-h" {
            return Err(sys::errf!("{}", usage()));
        }
        if let Some(v) = flag("--data", &mut it) {
            cfg.data = PathBuf::from(v);
            continue;
        }
        if let Some(v) = flag("--to", &mut it) {
            cfg.to = v.parse::<u64>().map_err(|_| sys::errf!("--to: bad height {v:?}"))?;
            continue;
        }
        if let Some(v) = flag("--from", &mut it) {
            cfg.from = Some(v.parse::<u64>().map_err(|_| sys::errf!("--from: bad height {v:?}"))?);
            continue;
        }
        if let Some(v) = flag("--commit-every", &mut it) {
            cfg.commit_every =
                v.parse::<usize>().map_err(|_| sys::errf!("--commit-every: bad count {v:?}"))?;
            if cfg.commit_every == 0 {
                return Err(sys::errf!("--commit-every must be >= 1"));
            }
            continue;
        }
        if let Some(v) = flag("--storage", &mut it) {
            cfg.storage = if v == "replay" {
                StorageKind::Replay
            } else if v == "mem" {
                StorageKind::Mem
            } else if let Some(dir) = v.strip_prefix("db:") {
                StorageKind::Db(PathBuf::from(dir))
            } else {
                return Err(sys::errf!("--storage: expected replay | mem | db:<dir>"));
            };
            continue;
        }
        if let Some(v) = flag("--dump", &mut it) {
            cfg.dump = Some(PathBuf::from(v));
            continue;
        }
        if let Some(v) = flag("--compare", &mut it) {
            cfg.compare = Some(PathBuf::from(v));
            continue;
        }
        if let Some(v) = flag("--progress-every", &mut it) {
            cfg.progress_every =
                v.parse::<u64>().map_err(|_| sys::errf!("--progress-every: bad count {v:?}"))?;
            continue;
        }
        if let Some(v) = flag("--save-ckpt", &mut it) {
            cfg.save_ckpt = Some(PathBuf::from(v));
            continue;
        }
        if let Some(v) = flag("--load-ckpt", &mut it) {
            cfg.load_ckpt = Some(PathBuf::from(v));
            continue;
        }
        if let Some(v) = flag("--validation-time", &mut it) {
            cfg.validation_time = parse_validation_time(&v)?;
            continue;
        }
        if let Some(v) = flag("--side-hash", &mut it) {
            cfg.side_hashes.push(parse_hash_hex(&v)?);
            continue;
        }
        return Err(sys::errf!("unknown argument {arg:?}\n{}", usage()));
    }
    if let Some(m) = mode {
        cfg.mode = m;
    }
    Ok(cfg)
}

fn parse_validation_time(raw: &str) -> Ret<ValidationTime> {
    if raw.eq_ignore_ascii_case("max") {
        return Ok(ValidationTime::Fixed(u64::MAX));
    }
    let n = raw
        .parse::<u64>()
        .map_err(|_| sys::errf!("--validation-time: expected unix seconds or max, got {raw:?}"))?;
    Ok(ValidationTime::Fixed(n))
}

fn parse_hash_hex(raw: &str) -> Ret<field::Hash> {
    if raw.len() != 64 {
        return Err(sys::errf!("--side-hash: expected 64 hex chars, got {}", raw.len()));
    }
    let bytes = sys::bytes_from_hex(raw.as_bytes(), 32)
        .map_err(|e| sys::errf!("--side-hash: bad hex: {}", e.msg))?;
    let mut hash = [0u8; 32];
    hash.copy_from_slice(&bytes);
    Ok(field::Hash::from(hash))
}

/// Resolve the injected clock. HostStart reads the wall clock once; the
/// engine still never does.
pub fn resolve_validation_time(rule: ValidationTime) -> (u64, &'static str) {
    match rule {
        ValidationTime::Fixed(n) if n == u64::MAX => (n, "cli-max"),
        ValidationTime::Fixed(n) => (n, "cli-fixed"),
        ValidationTime::HostStart => {
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0);
            (now, "host-unix-start")
        }
    }
}

/// Parse `diff_count=N` from a run summary. `None` when compare/dump was
/// not requested.
pub fn summary_diff_count(summary: &str) -> Option<usize> {
    for line in summary.lines() {
        if let Some(idx) = line.find("diff_count=") {
            let rest = &line[idx + "diff_count=".len()..];
            let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
            if let Ok(n) = digits.parse::<usize>() {
                return Some(n);
            }
        }
    }
    None
}

/// Resident set size in MiB (host-side observability; never consensus).
pub fn rss_mib() -> u64 {
    let Ok(stat) = std::fs::read_to_string("/proc/self/statm") else {
        return 0;
    };
    let Some(pages) = stat.split_whitespace().nth(1).and_then(|p| p.parse::<u64>().ok()) else {
        return 0;
    };
    pages * 4096 / (1024 * 1024)
}

fn describe_err(e: &sys::Error) -> String {
    match e.class() {
        Some(class) => format!("class={class} code={} msg={}", e.code, e.msg),
        None => format!("code={} msg={}", e.code, e.msg),
    }
}

/// The first-failure report (spec: height, error class + message, stop).
fn fail_at(height: u64, stage: &str, e: &sys::Error) -> sys::Error {
    sys::errf!("REPLAY FAILURE at height {height} stage={stage}: {}", describe_err(e))
}

/// Decode one block body and verify it against the store's height-index
/// hash (frozen-snapshot integrity; the hash is already computed by the
/// sealed hasher during decode).
fn decode_and_check(
    engine: &Arc<engine::Engine<mainnet::Mainnet>>,
    source: &BlockSource,
    height: u64,
) -> Ret<mainnet::BlockRef> {
    let (index_hash, body) = source.read_height(height)?;
    let block = engine
        .decode_block(sys::Bytes::from_vec(body))
        .map_err(|e| sys::errf!("decode at {height}: {}", e.msg))?;
    if block.block().header.height != height {
        return Err(sys::errf!(
            "block index at {height} references a block at height {}",
            block.block().header.height
        ));
    }
    if block.hash() != index_hash {
        return Err(sys::errf!(
            "height {height}: sealed block hash {} does not match the store index {}",
            block.hash().to_hex(),
            index_hash.to_hex()
        ));
    }
    Ok(block)
}

/// Dump + compare pass over the durable state. `Ok(None)` when neither
/// flag is set; `Ok(Some(report))` otherwise (the report names the diff
/// count and the first differing keys).
pub fn dump_and_compare(
    storage: &Arc<dyn Storage>,
    dump: Option<&std::path::Path>,
    compare: Option<&std::path::Path>,
) -> Ret<Option<String>> {
    if dump.is_none() && compare.is_none() {
        return Ok(None);
    }
    let snapshot = storage.durable_snapshot();
    let mut sink = ScanSink::new(dump, compare)?;
    scan_into_sink(storage, snapshot, &mut sink)?;
    let report = sink.finish()?;
    let mut out = format!(
        "dump rows={} old rows={} diff_count={}",
        report.our_rows, report.old_rows, report.diff_count
    );
    if report.diff_count > 0 {
        out.push_str("\nfirst differing keys (side: key_hex):");
        for d in &report.first {
            out.push_str(&format!("\n  {}: {}", d.side, d.key_hex));
        }
    }
    Ok(Some(out))
}

/// Run the replay per `cfg`; returns the completion summary (or the
/// first-failure report). A diff > 0 surfaces inside the summary via
/// `dump_and_compare` and must be checked by the caller.
pub fn run(cfg: Config) -> Ret<String> {
    let started = Instant::now();

    // ----- the frozen block source (direct mode; never the live dir) -----
    let source = BlockSource::open(&cfg.data)?;
    eprintln!("block source: {} (cursor {})", cfg.data.display(), source.cursor());
    if cfg.to > source.cursor() {
        return Err(sys::errf!(
            "--to {} exceeds the store cursor {} (the range must be dense)",
            cfg.to,
            source.cursor()
        ));
    }

    // ----- storage + engine ----------------------------------------------
    let mut replay_store: Option<Arc<ReplayStorage>> = None;
    let storage: Arc<dyn Storage> = match &cfg.storage {
        StorageKind::Replay => {
            if let Some(path) = &cfg.load_ckpt {
                let loaded = ReplayStorage::load_checkpoint(path)?;
                let out = Arc::clone(&loaded) as Arc<dyn Storage>;
                replay_store = Some(loaded);
                out
            } else {
                let s = ReplayStorage::new_store();
                let out = Arc::clone(&s) as Arc<dyn Storage>;
                replay_store = Some(s);
                out
            }
        }
        StorageKind::Db(dir) => db::open(dir, "replay", db::Backend::Redb, false, true)?,
        StorageKind::Mem => engine::memstore::MemStorage::new(),
    };
    let engine = engine::Engine::open(Mainnet, Arc::clone(&storage))?;

    // ----- genesis (height-0 body from the locked constants) --------------
    let (genesis_hash, genesis_body) = source.genesis();
    let genesis_ref = engine.decode_block(sys::Bytes::from_vec(genesis_body))?;
    let (chain_id, identity_hash) = engine.identity();
    if genesis_ref.hash() != identity_hash || identity_hash != genesis_hash {
        return Err(sys::errf!(
            "genesis identity mismatch: decoded {} / kit {} / store {}",
            genesis_ref.hash().to_hex(),
            identity_hash.to_hex(),
            genesis_hash.to_hex()
        ));
    }
    let (validation_time, validation_rule) = resolve_validation_time(cfg.validation_time);
    eprintln!(
        "engine open: chain_id {chain_id} genesis {} mode={:?} validation_time={} rule={}",
        identity_hash.to_hex(),
        cfg.mode,
        validation_time,
        validation_rule
    );

    // ----- start height: durable checkpoint (resume) or 0 -------
    let durable = engine.durable_snapshot();
    let durable_bind = durable.bind();
    let from = cfg.from.unwrap_or(durable_bind.height);
    if durable_bind.height != from {
        return Err(sys::errf!(
            "--from {} does not match the durable checkpoint height {}",
            from,
            durable_bind.height
        ));
    }
    if from > cfg.to {
        return Err(sys::errf!("--from {} is above --to {}", from, cfg.to));
    }
    let mut parent_view: Arc<dyn BlockPkgView> = if from == 0 {
        genesis_ref.as_view()
    } else {
        decode_and_check(&engine, &source, from)?.as_view()
    };
    if parent_view.hash() != durable_bind.block_hash {
        return Err(sys::errf!(
            "durable bind hash {} does not match the store block {} at height {from}",
            durable_bind.block_hash.to_hex(),
            parent_view.hash().to_hex()
        ));
    }
    let mut parent_snapshot: Arc<dyn engine::state::StateSnapshot> = durable;

    if cfg.mode == Mode::Archive {
        if cfg.to > ARCHIVE_HEIGHT || source.cursor() < ARCHIVE_HEIGHT {
            return Err(sys::errf!("archive requires blocks through {ARCHIVE_HEIGHT}"));
        }
        let mut previous = identity_hash;
        for height in 1..=ARCHIVE_HEIGHT {
            let block = decode_and_check(&engine, &source, height)?;
            if block.block().header.prev_hash != previous {
                return Err(sys::errf!("broken archive ancestry at {height}"));
            }
            previous = block.hash();
        }
        if previous.to_hex() != ARCHIVE_TIP {
            return Err(sys::errf!("unexpected archive tip"));
        }
    }
    let history = Arc::new(ReplayHistory::new(source.clone(), Arc::clone(&engine)));
    let mut chain = mainnet::Chain::new(
        Arc::clone(&engine),
        MainnetRules::new(),
        MainnetHooks::live(mainnet::params::mint_params()),
        base::consensus::LongestHeightForkChoice,
    );
    let mut score = ForkChoiceKey::from_height(from);
    // Reopen-at-tip (`from == to`) executes no blocks; trusted coverage
    // credentials cannot be empty.
    let sync = if from == cfg.to {
        None
    } else {
        match cfg.mode {
            Mode::Trusted => {
                let hashes = source.collect_hashes(from + 1, cfg.to)?;
                let (cid, ghash) = engine.identity();
                let credential = TrustedLinearSource::covering(cid, ghash, from + 1, hashes)?;
                Some(chain.authorize_historical_sync(TrustCred::LinearSource(credential))?)
            }
            Mode::Replay => {
                let hashes = source.collect_hashes(from + 1, cfg.to)?;
                let (cid, ghash) = engine.identity();
                let pairs = hashes.iter().enumerate().map(|(i, h)| (from + 1 + i as u64, *h));
                let credential = engine::cap::HostReplayCredential::from_pairs(cid, ghash, pairs)?;
                Some(chain.authorize_historical_sync(TrustCred::HostReplay(credential))?)
            }
            Mode::Archive | Mode::Strict | Mode::Side | Mode::FastSync => None,
        }
    };

    // ----- the replay loop (ENGINE-ARCH section 8) --------------------------
    let mut steps: Vec<engine::state::VersionStep> = Vec::new();
    let mut executed: u64 = 0;
    let mut since_print: u64 = 0;
    let mut last_progress = Instant::now();

    let mut height = from;
    if cfg.mode == Mode::FastSync && from < cfg.to {
        let hashes = source.collect_hashes(from + 1, cfg.to)?;
        let range = TrustedLinearSource::covering(chain_id, identity_hash, from + 1, hashes)?;
        let options = chain::sync::SyncOptions {
            checkpoint_every: cfg.commit_every,
            precheck_workers: 2,
            ..Default::default()
        };
        let mut last = from;
        let report = chain::sync::fast_sync_with_progress(
            &engine,
            range,
            options,
            |height, hash| {
                let bytes = source
                    .read_by_hash(&hash)?
                    .ok_or_else(|| sys::errf!("missing trusted block at height {height}"))?;
                let bytes = sys::Bytes::from_vec(bytes);
                Ok(match &cfg.storage {
                    StorageKind::Db(_) => chain::sync::FastBody::Import(bytes),
                    _ => chain::sync::FastBody::External(bytes),
                })
            },
            |tip| {
                if cfg.progress_every > 0
                    && (tip.height - last >= cfg.progress_every || tip.height == cfg.to)
                {
                    eprintln!(
                        "progress height={} blocks/s(window)={:.1} tip_hash={}",
                        tip.height,
                        (tip.height - last) as f64
                            / last_progress.elapsed().as_secs_f64().max(1e-9),
                        tip.block_hash.to_hex()
                    );
                    last_progress = Instant::now();
                    last = tip.height;
                }
            },
        )?;
        executed = report.blocks;
        height = report.durable.height;
        if !cfg.side_hashes.is_empty() {
            parent_view = decode_and_check(&engine, &source, height)?.as_view();
            parent_snapshot = engine.durable_snapshot();
            score = ForkChoiceKey::from_height(height);
        }
        eprintln!("fast-sync commits={} transactions={}", report.commits, report.transactions);
    }
    while height < cfg.to {
        height += 1;
        let block = decode_and_check(&engine, &source, height)
            .map_err(|e| fail_at(height, "decode/index", &e))?;
        let branch = Branch {
            parent: parent_view.as_ref(),
            snapshot: Arc::clone(&parent_snapshot),
            history: history.as_ref(),
            score: &score,
        };
        let candidate = match cfg.mode {
            Mode::FastSync => unreachable!("fast sync consumed the canonical range"),
            Mode::Strict => chain.evaluate_block(&block, branch, validation_time),
            Mode::Archive => chain.evaluate_historical_block(
                &block,
                branch,
                validation_time,
                HistoricalMode::Archive,
            ),
            Mode::Trusted | Mode::Replay => chain.evaluate_historical_block(
                &block,
                branch,
                validation_time,
                HistoricalMode::Sync(
                    sync.as_ref().ok_or_else(|| sys::errf!("missing history credential"))?,
                ),
            ),
            Mode::Side => chain.evaluate_historical_block(
                &block,
                branch,
                validation_time,
                HistoricalMode::Side,
            ),
        }
        .map_err(|e| fail_at(height, "chain_evaluate", &e))?;

        if matches!(&cfg.storage, StorageKind::Db(_)) {
            engine.prewrite_block(&block).map_err(|e| fail_at(height, "prewrite_block", &e))?;
        }
        steps.push(candidate.outcome.step);
        parent_view = candidate.block;
        parent_snapshot = candidate.outcome.snapshot;
        score = candidate.score;
        executed += 1;
        since_print += 1;

        // 8) periodic durable commit: keep only the new durable handle.
        if steps.len() >= cfg.commit_every || height == cfg.to {
            let base = engine.durable_snapshot();
            let batch = StorageBatch {
                steps: std::mem::take(&mut steps),
                bodies: Vec::new(),
                meta_puts: Vec::new(),
                meta_dels: Vec::new(),
                state_marker: Some(CommitMeta {
                    height,
                    hash: block.hash(),
                    marker: b"replay".to_vec(),
                }),
            };
            let new_durable = engine
                .storage()
                .commit_batch(base.as_ref(), batch)
                .map_err(|e| fail_at(height, "commit_batch", &e))?;
            // The committed tip and the new durable snapshot carry the same
            // state (spec section 9.2 identity equality); re-handle to
            // release the whole in-memory delta chain.
            parent_snapshot = new_durable;
        }

        // 9) progress line (host-side timing only).
        if cfg.progress_every > 0 && (height % cfg.progress_every == 0 || height == cfg.to) {
            let win_s = last_progress.elapsed().as_secs_f64();
            let total_s = started.elapsed().as_secs_f64();
            eprintln!(
                "progress height={height} blocks/s(window)={:.1} blocks/s(overall)={:.1} \
                 rss_mib={} tip_hash={}",
                since_print as f64 / win_s.max(1e-9),
                executed as f64 / total_s.max(1e-9),
                rss_mib(),
                block.hash().to_hex(),
            );
            since_print = 0;
            last_progress = Instant::now();
        }
    }

    if let Some(path) = &cfg.save_ckpt {
        replay_store
            .as_ref()
            .ok_or_else(|| sys::errf!("--save-ckpt requires --storage replay"))?
            .save_checkpoint(path)?;
        eprintln!("checkpoint saved: {}", path.display());
    }

    // ----- optional side bodies by hash (B3; does not move durable tip) ----
    let mut side_note = None;
    if !cfg.side_hashes.is_empty() {
        let mut notes = Vec::new();
        for side_hash in &cfg.side_hashes {
            let body = source.read_by_hash(side_hash)?.ok_or_else(|| {
                sys::errf!("side hash {} is not in the frozen block store", side_hash.to_hex())
            })?;
            let side_block = engine
                .decode_block(sys::Bytes::from_vec(body))
                .map_err(|e| sys::errf!("side decode {}: {}", side_hash.to_hex(), e.msg))?;
            if side_block.hash() != *side_hash {
                return Err(sys::errf!(
                    "side body hash {} does not match sealed decode {}",
                    side_hash.to_hex(),
                    side_block.hash().to_hex()
                ));
            }
            let candidate = chain
                .evaluate_historical_block(
                    &side_block,
                    Branch {
                        parent: parent_view.as_ref(),
                        snapshot: Arc::clone(&parent_snapshot),
                        history: history.as_ref(),
                        score: &score,
                    },
                    validation_time,
                    HistoricalMode::Side,
                )
                .map_err(|e| fail_at(side_block.block().header.height, "side_execute", &e))?;
            notes.push(format!(
                "side_hash={} height={} parent={} child_snapshot executed (durable tip unchanged)",
                side_hash.to_hex(),
                side_block.block().header.height,
                parent_view.hash().to_hex()
            ));
            parent_view = candidate.block;
            parent_snapshot = candidate.outcome.snapshot;
            score = candidate.score;
        }
        side_note = Some(notes.join("\n"));
        if let Some(path) = cfg.dump.as_deref() {
            let mut sink = ScanSink::new(Some(path), None)?;
            scan_into_sink(&engine.storage().clone(), Arc::clone(&parent_snapshot), &mut sink)?;
            let _ = sink.finish()?;
        }
    }

    // ----- dump + compare ---------------------------------------------------
    let diff_report = if !cfg.side_hashes.is_empty() && cfg.dump.is_some() && cfg.compare.is_none()
    {
        None
    } else {
        dump_and_compare(&engine.storage().clone(), cfg.dump.as_deref(), cfg.compare.as_deref())?
    };

    let total_s = started.elapsed().as_secs_f64();
    let checkpoint = engine.storage().checkpoint();
    let mut summary = format!(
        "replay complete: from={from} to={} blocks={executed} elapsed={:.1}s blocks/s={:.1} \
         rss_mib={} durable_height={} durable_hash={} storage={}",
        cfg.to,
        total_s,
        executed as f64 / total_s.max(1e-9),
        rss_mib(),
        checkpoint.height(),
        checkpoint.hash().to_hex(),
        match &cfg.storage {
            StorageKind::Replay => "replay".to_string(),
            StorageKind::Db(d) => format!("db:{}", d.display()),
            StorageKind::Mem => "mem".to_string(),
        },
    );
    if let Some(note) = side_note {
        summary.push('\n');
        summary.push_str(&note);
    }
    if let Some(report) = diff_report {
        summary.push('\n');
        summary.push_str(&report);
    }
    Ok(summary)
}
