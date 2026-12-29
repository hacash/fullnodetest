//! Temporary B3 host: boot the old `ChainEngine` on a reconstructed temp
//! database, recover historical side bodies through `boot::replay_side`,
//! then reconstruct the side-tip state from parent keys plus
//! `StateChunkRef::frozen_state` write keys.
//!
//! `--work-dir` must be a fresh empty path. This process never deletes an
//! existing work dir.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use base::{ChainView, DiskDB, EngineConfig, MemDB, PowBlockExt, StateChunkRef, Store};
use field::Hash;
use sys::ToHex;

const CURSOR_KEY: &[u8] = b"_block.cursor";
const ROOT_HASH: &[u8] = b"_chain.root_hash";
const ROOT_HEIGHT: &[u8] = b"_chain.root_height";

struct Args {
    block_dir: PathBuf,
    work_dir: PathBuf,
    parent_dump: PathBuf,
    expect_dump: PathBuf,
    out_dump: PathBuf,
    delta_out: Option<PathBuf>,
    root_height: u64,
    root_hash: Hash,
    side_hashes: Vec<Hash>,
    tip_hash: Hash,
}

fn usage() -> ! {
    eprintln!(
        "usage: b3-oldhost --block-dir <copied-leveldb> --work-dir <fresh-empty> \\\n\
         --parent-dump <parent.jsonl> --expect-dump <new-side.jsonl> \\\n\
         --out-dump <old-side.jsonl> [--delta-out <delta.txt>] \\\n\
         --root-height <h> --root-hash <hex> \\\n\
         --side-hash <hex> [--side-hash <hex> ...] --tip-hash <hex>\n\
         b3-oldhost pow-check --block <file> --work-dir <fresh-empty>"
    );
    std::process::exit(2);
}

fn parse_hash(raw: &str) -> Hash {
    let bytes = sys::bytes_from_hex(raw.as_bytes(), 32).unwrap_or_else(|e| {
        eprintln!("bad hash {raw}: {e}");
        std::process::exit(2);
    });
    let mut buf = [0u8; 32];
    buf.copy_from_slice(&bytes);
    Hash::from(buf)
}

fn require_fresh_work_dir(path: &Path) {
    if path.exists() {
        let empty = fs::read_dir(path)
            .map(|mut d| d.next().is_none())
            .unwrap_or(false);
        if !empty {
            eprintln!(
                "work dir {} exists and is not empty; pass a fresh isolated path",
                path.display()
            );
            std::process::exit(2);
        }
    } else {
        fs::create_dir_all(path).expect("create work dir");
    }
}

fn parse_compare_args(raw: impl Iterator<Item = String>) -> Args {
    let mut block_dir = None;
    let mut work_dir = None;
    let mut parent_dump = None;
    let mut expect_dump = None;
    let mut out_dump = None;
    let mut delta_out = None;
    let mut root_height = None;
    let mut root_hash = None;
    let mut side_hashes = Vec::new();
    let mut tip_hash = None;
    let mut it = raw;
    while let Some(arg) = it.next() {
        let mut take = |name: &str| {
            it.next().unwrap_or_else(|| {
                eprintln!("{name} requires a value");
                std::process::exit(2);
            })
        };
        match arg.as_str() {
            "--block-dir" => block_dir = Some(PathBuf::from(take("--block-dir"))),
            "--work-dir" => work_dir = Some(PathBuf::from(take("--work-dir"))),
            "--parent-dump" => parent_dump = Some(PathBuf::from(take("--parent-dump"))),
            "--expect-dump" => expect_dump = Some(PathBuf::from(take("--expect-dump"))),
            "--out-dump" => out_dump = Some(PathBuf::from(take("--out-dump"))),
            "--delta-out" => delta_out = Some(PathBuf::from(take("--delta-out"))),
            "--root-height" => {
                root_height = Some(take("--root-height").parse().expect("root height"))
            }
            "--root-hash" => root_hash = Some(parse_hash(&take("--root-hash"))),
            "--side-hash" => side_hashes.push(parse_hash(&take("--side-hash"))),
            "--tip-hash" => tip_hash = Some(parse_hash(&take("--tip-hash"))),
            "-h" | "--help" => usage(),
            other => {
                eprintln!("unknown argument {other}");
                usage();
            }
        }
    }
    Args {
        block_dir: block_dir.unwrap_or_else(|| usage()),
        work_dir: work_dir.unwrap_or_else(|| usage()),
        parent_dump: parent_dump.unwrap_or_else(|| usage()),
        expect_dump: expect_dump.unwrap_or_else(|| usage()),
        out_dump: out_dump.unwrap_or_else(|| usage()),
        delta_out,
        root_height: root_height.unwrap_or_else(|| usage()),
        root_hash: root_hash.unwrap_or_else(|| usage()),
        side_hashes,
        tip_hash: tip_hash.unwrap_or_else(|| usage()),
    }
}

fn decode_hex(s: &str) -> Vec<u8> {
    sys::bytes_from_hex(s.as_bytes(), s.len() / 2).expect("hex")
}

fn load_dump(path: &Path) -> BTreeMap<Vec<u8>, Vec<u8>> {
    let file = fs::File::open(path).unwrap_or_else(|e| panic!("open {}: {e}", path.display()));
    let mut rows = BTreeMap::new();
    for line in BufReader::new(file).lines() {
        let line = line.expect("read dump");
        if line.is_empty() {
            continue;
        }
        let (k, v) = line.split_once('\t').expect("tab");
        let key = decode_hex(k);
        if key.as_slice() == ROOT_HASH || key.as_slice() == ROOT_HEIGHT {
            continue;
        }
        rows.insert(key, decode_hex(v));
    }
    rows
}

fn write_cursor(block_dir: &Path, height: u64) {
    let disk = db::DiskKV::open(block_dir).expect("open copied block db");
    disk.save(CURSOR_KEY, &height.to_be_bytes());
}

fn import_state(state_dir: &Path, rows: &BTreeMap<Vec<u8>, Vec<u8>>, height: u64, hash: &Hash) {
    fs::create_dir_all(state_dir).expect("state dir");
    let disk = db::DiskKV::open(state_dir).expect("open state db");
    let mut batch = base::MemKV::new();
    let mut n = 0usize;
    for (k, v) in rows {
        batch.put(k.clone(), v.clone());
        n += 1;
        if n % 20_000 == 0 {
            disk.try_write(&batch).expect("write state batch");
            batch = base::MemKV::new();
        }
    }
    batch.put(ROOT_HASH.to_vec(), hash.0.to_vec());
    batch.put(ROOT_HEIGHT.to_vec(), height.to_be_bytes().to_vec());
    disk.try_write(&batch).expect("write final state batch");
}

fn write_side_list(work_dir: &Path, hashes: &[Hash]) {
    let mut bytes = Vec::with_capacity(hashes.len() * 32);
    for h in hashes {
        bytes.extend_from_slice(&h.0);
    }
    fs::write(work_dir.join("side_hash_list"), bytes).expect("write side_hash_list");
}

struct FrozenDelta {
    height: u64,
    puts: BTreeMap<Vec<u8>, Vec<u8>>,
    dels: BTreeSet<Vec<u8>>,
}

fn collect_side_deltas(tip: &StateChunkRef, root_height: u64) -> Vec<FrozenDelta> {
    let mut chain = Vec::new();
    let mut cur = tip.clone();
    loop {
        let height = cur.block_height().unwrap_or(0);
        if height <= root_height {
            break;
        }
        let mut puts = BTreeMap::new();
        let mut dels = BTreeSet::new();
        if let Some(frozen) = cur.frozen_state() {
            frozen.for_each(&mut |k, v| match v {
                Some(val) => {
                    puts.insert(k.to_vec(), val.to_vec());
                }
                None => {
                    dels.insert(k.to_vec());
                }
            });
        }
        chain.push(FrozenDelta { height, puts, dels });
        match cur.parent() {
            Some(parent) => cur = parent,
            None => break,
        }
    }
    chain.reverse();
    chain
}

fn apply_deltas(
    parent: &BTreeMap<Vec<u8>, Vec<u8>>,
    deltas: &[FrozenDelta],
) -> BTreeMap<Vec<u8>, Vec<u8>> {
    let mut state = parent.clone();
    for delta in deltas {
        for key in &delta.dels {
            state.remove(key);
        }
        for (k, v) in &delta.puts {
            state.insert(k.clone(), v.clone());
        }
    }
    state
}

fn write_dump(path: &Path, rows: &BTreeMap<Vec<u8>, Vec<u8>>) {
    let mut f = fs::File::create(path).expect("create dump");
    for (k, v) in rows {
        writeln!(f, "{}\t{}", k.to_hex(), v.to_hex()).expect("write dump");
    }
}

fn compare(
    old: &BTreeMap<Vec<u8>, Vec<u8>>,
    expect: &BTreeMap<Vec<u8>, Vec<u8>>,
) -> (usize, usize, usize) {
    let mut value_diff = 0usize;
    let mut old_only = 0usize;
    let mut new_only = 0usize;
    let mut shown = 0usize;
    let mut keys: BTreeSet<&Vec<u8>> = BTreeSet::new();
    keys.extend(old.keys());
    keys.extend(expect.keys());
    for key in keys {
        match (old.get(key), expect.get(key)) {
            (Some(a), Some(b)) if a == b => {}
            (Some(_), Some(_)) => {
                value_diff += 1;
                if shown < 20 {
                    eprintln!("value diff key={}", key.to_hex());
                    shown += 1;
                }
            }
            (Some(_), None) => {
                old_only += 1;
                if shown < 20 {
                    eprintln!("old-only key={}", key.to_hex());
                    shown += 1;
                }
            }
            (None, Some(_)) => {
                new_only += 1;
                if shown < 20 {
                    eprintln!("new-only key={}", key.to_hex());
                    shown += 1;
                }
            }
            (None, None) => {}
        }
    }
    (value_diff, old_only, new_only)
}

fn write_delta_report(path: &Path, deltas: &[FrozenDelta]) {
    let mut f = fs::File::create(path).expect("delta report");
    for delta in deltas {
        writeln!(
            f,
            "height={} puts={} dels={}",
            delta.height,
            delta.puts.len(),
            delta.dels.len()
        )
        .unwrap();
        for (k, v) in &delta.puts {
            writeln!(f, "  put {} {}", k.to_hex(), v.to_hex()).unwrap();
        }
        for k in &delta.dels {
            writeln!(f, "  del {}", k.to_hex()).unwrap();
        }
    }
}

fn open_engine(work_dir: &Path, block_dir: &Path, state_dir: &Path, log_dir: &Path) -> Arc<chain::ChainEngine> {
    fs::create_dir_all(log_dir).expect("vmlog");
    let store = Arc::new(db::StoreInst::open(block_dir, state_dir, log_dir).expect("open store"))
        as Arc<dyn Store>;
    let registry = Arc::new(mint::registry::standard_registry().expect("registry"));
    let consensus = Arc::new(
        mint::HacashConsensus::with_config(
            registry.as_ref(),
            mint::MintConf::default(),
            mint::MinerConf::default(),
        )
        .expect("consensus"),
    );
    let config = EngineConfig {
        data_dir: work_dir.display().to_string(),
        recent_blocks: false,
        average_fee_purity: false,
        ..EngineConfig::default()
    };
    chain::ChainEngine::open(
        registry,
        config,
        consensus,
        store,
        sys::Waiter::new(),
        0,
    )
    .unwrap_or_else(|e| {
        eprintln!("ChainEngine::open failed: {e}");
        std::process::exit(3);
    })
}

fn run_compare(args: Args) {
    if args.side_hashes.is_empty() {
        eprintln!("need at least one --side-hash");
        std::process::exit(2);
    }
    require_fresh_work_dir(&args.work_dir);
    let state_dir = args.work_dir.join("state");
    let log_dir = args.work_dir.join("vmlog");

    eprintln!("prepare: set copied block cursor to {}", args.root_height);
    write_cursor(&args.block_dir, args.root_height);

    eprintln!("prepare: import parent dump {}", args.parent_dump.display());
    let parent = load_dump(&args.parent_dump);
    eprintln!("parent rows {}", parent.len());
    import_state(&state_dir, &parent, args.root_height, &args.root_hash);
    write_side_list(&args.work_dir, &args.side_hashes);

    eprintln!("open old ChainEngine (canonical replay + replay_side)");
    let engine = open_engine(&args.work_dir, &args.block_dir, &state_dir, &log_dir);

    let list_after = fs::read(args.work_dir.join("side_hash_list")).unwrap_or_default();
    eprintln!(
        "after open: head_height={} side_hash_list_bytes={}",
        engine.latest_height(),
        list_after.len()
    );
    if list_after.is_empty() {
        eprintln!("side_hash_list was cleared; replay_side failed");
        std::process::exit(3);
    }

    let session = engine
        .state_at_session(&args.tip_hash)
        .unwrap_or_else(|e| {
            eprintln!("state_at_session error: {e}");
            std::process::exit(3);
        })
        .unwrap_or_else(|| {
            eprintln!(
                "state_at_session({}) returned None; side tip not in recovered tree",
                args.tip_hash
            );
            std::process::exit(3);
        });
    eprintln!(
        "session tip_height={} tip_hash={}",
        session.tip_height(),
        session.tip_hash()
    );

    let deltas = collect_side_deltas(session.diagnostic_chunk(), args.root_height);
    let put_keys: usize = deltas.iter().map(|d| d.puts.len()).sum();
    let del_keys: usize = deltas.iter().map(|d| d.dels.len()).sum();
    eprintln!(
        "frozen_state deltas={} put_keys={} del_keys={}",
        deltas.len(),
        put_keys,
        del_keys
    );
    if let Some(path) = &args.delta_out {
        write_delta_report(path, &deltas);
    }

    let reconstructed = apply_deltas(&parent, &deltas);
    // Session get must agree with reconstruction on every reconstructed key
    // and every parent/new key (catches overlay vs frozen mismatch).
    let expect = load_dump(&args.expect_dump);
    let mut probe: BTreeSet<Vec<u8>> = reconstructed.keys().cloned().collect();
    probe.extend(parent.keys().cloned());
    probe.extend(expect.keys().cloned());
    let mut session_mismatch = 0usize;
    for key in &probe {
        let got = session.view().get(key).expect("session get");
        let rec = reconstructed.get(key).cloned();
        if got != rec {
            session_mismatch += 1;
            if session_mismatch <= 10 {
                eprintln!("session/reconstruct mismatch key={}", key.to_hex());
            }
        }
    }

    write_dump(&args.out_dump, &reconstructed);
    let (value_diff, old_only, new_only) = compare(&reconstructed, &expect);
    let diffs = value_diff + old_only + new_only;
    println!(
        "b3 old compare tip={} parent_rows={} frozen_deltas={} put_keys={} del_keys={} \
         old_rows={} expect_rows={} session_mismatch={} value_diff={} old_only={} new_only={} diff_count={}",
        args.tip_hash,
        parent.len(),
        deltas.len(),
        put_keys,
        del_keys,
        reconstructed.len(),
        expect.len(),
        session_mismatch,
        value_diff,
        old_only,
        new_only,
        diffs
    );
    if diffs != 0 || session_mismatch != 0 {
        std::process::exit(3);
    }
}

fn run_pow_check(raw: impl Iterator<Item = String>) {
    let mut block = None;
    let mut work_dir = None;
    let mut it = raw;
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "--block" => block = it.next().map(PathBuf::from),
            "--work-dir" => work_dir = it.next().map(PathBuf::from),
            _ => usage(),
        }
    }
    let block = block.unwrap_or_else(|| usage());
    let work_dir = work_dir.unwrap_or_else(|| usage());
    require_fresh_work_dir(&work_dir);
    let body = fs::read(&block).unwrap_or_else(|e| panic!("read {}: {e}", block.display()));

    // Fresh empty store: genesis init only. check_block_data reads mint
    // params + hasher, not chain tip state.
    let block_dir = work_dir.join("block");
    let state_dir = work_dir.join("state");
    let log_dir = work_dir.join("vmlog");
    fs::create_dir_all(&block_dir).unwrap();
    fs::create_dir_all(&state_dir).unwrap();
    let engine = open_engine(&work_dir, &block_dir, &state_dir, &log_dir);

    let data_result = engine
        .consensus()
        .check_block_data(&body, engine.as_ref());
    println!("old Consensus::check_block_data bytes={}", body.len());
    match &data_result {
        Ok(()) => println!("old_check_block_data=ok"),
        Err(e) => println!("old_check_block_data=err msg={}", e.msg),
    }

    match engine.services().decode_block(&body) {
        Ok((blk, _)) => {
            let params = engine.consensus().mint_params();
            let tx_count = blk.transaction_count() as usize;
            let size = body.len();
            let intrinsic_tx = params.max_block_txs > 0 && tx_count > params.max_block_txs;
            let intrinsic_size = params.max_block_size > 0 && size > params.max_block_size + 100;
            println!(
                "decoded height={} hash={} tx_count={} difficulty={}",
                blk.height(),
                blk.hash(),
                tx_count,
                blk.pow_difficulty()
            );
            println!(
                "old_check_intrinsic tx_over={} size_over={} (discover/strict-sync early gate; no PoW)",
                intrinsic_tx, intrinsic_size
            );
        }
        Err(e) => println!("old_decode=err msg={}", e.msg),
    }
    println!("old_raw_ingress=node submit calls Consensus::check_block_data before discover");
    println!("old_discover_strict_sync=check_intrinsic then arrive/admission; not check_block_data");
    println!("old_historical_replay=skips check_block_data, intrinsic, arrive/admission");
}

fn main() {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().map(|s| s.as_str()) == Some("pow-check") {
        args.remove(0);
        run_pow_check(args.into_iter());
        return;
    }
    run_compare(parse_compare_args(args.into_iter()));
}
