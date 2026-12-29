//! `oldblocks` CLI — read-only adapter for the old Hacash node's LevelDB
//! data directories (block store, state store).
//!
//! Subcommands:
//! - `info <db>` — acceptance probe: cursor height, height-index entry
//!   count, first/last indexed heights, byte sizes of 3 sample blocks.
//! - `export <blockdb> <out-dir> [from] [to]` — writes `<out>/<height>.block`
//!   (raw body bytes) for every indexed height in the inclusive range;
//!   height 0 comes from the store if present, else from the mainnet
//!   genesis constants.
//! - `state <statedb> <out.jsonl>` — dumps the whole store as
//!   `key_hex<TAB>value_hex` lines in ascending key order.
//! - `genesis [blockdb] [--out <file>]` — resolves the height-0 genesis
//!   bytes (store if present, else locked constants).
//! - `scan-bodies <db>` — count `0x01||hash` bodies vs `0x02||height`
//!   index; list extra noncanonical body hashes (B3 probe).
//! - `get <db> --hash <hex>` — read one body by content hash.
//!
//! Safety: the given data directory is NEVER opened in place by default.
//! A verified point-in-time file copy is taken into a scratch dir
//! (`--scratch-dir`, env `OLDBLOCKS_SCRATCH_DIR`) and only that copy is
//! opened. `--direct` skips the copy for directories already frozen.

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::{SystemTime, UNIX_EPOCH};

use oldblocks::genesis::{resolve_genesis, GenesisOrigin};
use oldblocks::hexutil;
use oldblocks::store::OldBlockStore;

const USAGE: &str = "\
oldblocks — read-only adapter for old Hacash node LevelDB data

USAGE:
  oldblocks info <db>
  oldblocks export <blockdb> <out-dir> [from] [to]
  oldblocks state <statedb> <out.jsonl>
  oldblocks genesis [blockdb] [--out <file>]
  oldblocks scan-bodies <db>
  oldblocks get <db> --hash <hex>
  oldblocks help

FLAGS:
  --scratch-dir <dir>   where snapshots are taken (default: $OLDBLOCKS_SCRATCH_DIR
                        or <system temp>/oldblocks-scratch)
  --keep-snapshot       do not delete the snapshot when the command ends
  --out <file>          (genesis) also write the raw genesis block bytes here
  --hash <hex>          (get) 32-byte block hash to read by content address
  --direct              open <db> in place; ONLY for directories already frozen
                        (the tool normally copies CURRENT/MANIFEST/*.ldb/*.log to a
                        scratch snapshot first, so a live node is never touched)

KEY LAYOUT (old/db/src/block_store.rs):
  0x01 || hash32            -> raw block body
  0x02 || height u64 BE     -> hash32
  \"_block.cursor\"          -> height u64 BE
The old store never persists height 0 (genesis); `genesis`/`export` fall back
to the locked mainnet genesis constants from old/mint/src/consensus/genesis.rs.
";

struct Config {
    scratch_dir: Option<PathBuf>,
    keep_snapshot: bool,
    direct: bool,
    out: Option<PathBuf>,
    hash: Option<String>,
}

struct Args {
    positional: Vec<String>,
    cfg: Config,
}

fn parse_args(cmd_args: &[String]) -> Result<Args, String> {
    let mut positional = Vec::new();
    let mut cfg = Config {
        scratch_dir: None,
        keep_snapshot: false,
        direct: false,
        out: None,
        hash: None,
    };
    let mut i = 0;
    while i < cmd_args.len() {
        let arg = &cmd_args[i];
        match arg.as_str() {
            "--scratch-dir" => {
                i += 1;
                let value = cmd_args
                    .get(i)
                    .ok_or_else(|| "--scratch-dir requires a value".to_string())?;
                cfg.scratch_dir = Some(PathBuf::from(value));
            }
            "--out" => {
                i += 1;
                let value = cmd_args
                    .get(i)
                    .ok_or_else(|| "--out requires a value".to_string())?;
                cfg.out = Some(PathBuf::from(value));
            }
            "--hash" => {
                i += 1;
                let value = cmd_args
                    .get(i)
                    .ok_or_else(|| "--hash requires a value".to_string())?;
                cfg.hash = Some(value.clone());
            }
            "--keep-snapshot" => cfg.keep_snapshot = true,
            "--direct" => cfg.direct = true,
            _ => positional.push(arg.clone()),
        }
        i += 1;
    }
    Ok(Args { positional, cfg })
}

fn open_store(db: &Path, cfg: &Config) -> Result<OldBlockStore, String> {
    let opened = if cfg.direct {
        OldBlockStore::open_path(db)
    } else {
        OldBlockStore::open_snapshot(db, cfg.scratch_dir.as_deref())
    };
    opened.map_err(|e| format!("open {}: {}", db.display(), e))
}

fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn cmd_info(args: &Args) -> Result<(), String> {
    let [db] = args.positional.as_slice() else {
        return Err("info requires exactly one <db> argument".to_string());
    };
    let store = open_store(Path::new(db), &args.cfg)?;
    let cursor = store.read_cursor().map_err(|e| e.to_string())?;
    let summary = store
        .height_index_summary()
        .map_err(|e| e.to_string())?;

    println!("db: {}", db);
    if args.cfg.direct {
        println!("mode: direct (frozen copy assumed)");
    } else {
        println!("mode: snapshot");
        println!("as_of_unix: {}", now_unix());
    }
    println!("cursor_height: {}", cursor);
    println!("height_index_entries: {}", summary.entries);
    match (summary.first, summary.last) {
        (Some(first), Some(last)) => {
            println!("first_indexed_height: {}", first);
            println!("last_indexed_height: {}", last);
        }
        _ => {
            println!("first_indexed_height: -");
            println!("last_indexed_height: -");
        }
    }

    // Acceptance-probe sample: first, midpoint, last indexed height (fall
    // back to 1 / cursor/2 / cursor so an empty index is visible too).
    let first = summary.first.unwrap_or(1);
    let last = summary.last.unwrap_or(cursor);
    let mid = if last >= first {
        first + (last - first) / 2
    } else {
        first
    };
    let mut sample_total = 0u64;
    let mut seen = Vec::new();
    for height in [first, mid, last] {
        if seen.contains(&height) {
            continue;
        }
        seen.push(height);
        match store.read_by_height(height).map_err(|e| e.to_string())? {
            Some((_, body)) => {
                println!("sample: height={} bytes={}", height, body.len());
                sample_total += body.len() as u64;
            }
            None => println!("sample: height={} missing", height),
        }
    }
    println!("sample_total_bytes: {}", sample_total);
    Ok(())
}

fn cmd_export(args: &Args) -> Result<(), String> {
    let [blockdb, outdir, rest @ ..] = args.positional.as_slice() else {
        return Err(
            "export requires <blockdb> <out-dir> [from] [to]".to_string(),
        );
    };
    let parse_height = |label: &str, raw: &str| -> Result<u64, String> {
        raw.parse::<u64>()
            .map_err(|_| format!("{} must be a u64, got {:?}", label, raw))
    };
    let from = match rest.first() {
        Some(raw) => parse_height("from", raw)?,
        None => 1,
    };
    let store = open_store(Path::new(blockdb), &args.cfg)?;
    let cursor = store.read_cursor().map_err(|e| e.to_string())?;
    let to = match rest.get(1) {
        Some(raw) => parse_height("to", raw)?,
        None => cursor,
    };
    if from > to {
        return Err(format!("empty export range {}..={}", from, to));
    }

    let out = Path::new(outdir);
    std::fs::create_dir_all(out)
        .map_err(|e| format!("create out dir {}: {}", out.display(), e))?;

    let mut exported = 0u64;
    let mut total_bytes = 0u64;
    let mut missing = 0u64;
    for height in from..=to {
        let body = if height == 0 {
            // The old store never persists genesis; resolve via constants,
            // but honor a height-0 entry when the db actually has one.
            let resolved = resolve_genesis(Some(&store)).map_err(|e| e.to_string())?;
            if resolved.origin == GenesisOrigin::Database {
                println!("height 0 taken from the store");
            } else {
                println!(
                    "height 0 not in store; emitted genesis bytes from constants (hash {})",
                    resolved_hash(&resolved.hash)
                );
            }
            resolved.body
        } else {
            match store.read_by_height(height).map_err(|e| e.to_string())? {
                Some((_, body)) => body,
                None => {
                    missing += 1;
                    eprintln!("warn: height {} not indexed, skipped", height);
                    continue;
                }
            }
        };
        let file = out.join(format!("{}.block", height));
        std::fs::write(&file, &body)
            .map_err(|e| format!("write {}: {}", file.display(), e))?;
        exported += 1;
        total_bytes += body.len() as u64;
        if exported % 10_000 == 0 {
            eprintln!("... {} blocks exported", exported);
        }
    }
    println!(
        "exported: {} blocks ({}..={}) to {}",
        exported,
        from,
        to,
        out.display()
    );
    println!("missing_index_entries: {}", missing);
    println!("total_bytes: {}", total_bytes);
    Ok(())
}

fn resolved_hash(hash: &[u8; 32]) -> String {
    hexutil::encode(hash)
}

fn cmd_state(args: &Args) -> Result<(), String> {
    let [statedb, out] = args.positional.as_slice() else {
        return Err("state requires <statedb> <out.jsonl>".to_string());
    };
    let store = open_store(Path::new(statedb), &args.cfg)?;
    let out_path = Path::new(out);
    if let Some(parent) = out_path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("create {}: {}", parent.display(), e))?;
        }
    }
    let file = std::fs::File::create(out_path)
        .map_err(|e| format!("create {}: {}", out_path.display(), e))?;
    let mut writer = std::io::BufWriter::new(file);
    use std::io::Write;
    let mut rows = 0u64;
    // LevelDB iteration yields user keys in ascending byte order, which is
    // exactly the "sorted lines" contract of the state dump.
    store
        .for_each_entry(|key, value| {
            writeln!(writer, "{}\t{}", hexutil::encode(key), hexutil::encode(value))
                .map_err(|e| oldblocks::Error::Io(e))?;
            rows += 1;
            Ok(true)
        })
        .map_err(|e| format!("dump failed after {} rows: {}", rows, e))?;
    writer
        .flush()
        .map_err(|e| format!("flush {}: {}", out_path.display(), e))?;
    println!("state_dump: {} rows -> {}", rows, out_path.display());
    Ok(())
}

fn parse_hash32(raw: &str) -> Result<[u8; 32], String> {
    let bytes = hexutil::decode(raw).map_err(|e| format!("--hash: {e}"))?;
    bytes
        .try_into()
        .map_err(|v: Vec<u8>| format!("--hash must be 32 bytes, got {}", v.len()))
}

fn cmd_scan_bodies(args: &Args) -> Result<(), String> {
    let [db] = args.positional.as_slice() else {
        return Err("scan-bodies requires exactly one <db> argument".to_string());
    };
    let store = open_store(Path::new(db), &args.cfg)?;
    let scan = store.scan_body_index().map_err(|e| e.to_string())?;
    println!("db: {}", db);
    if args.cfg.direct {
        println!("mode: direct (frozen copy assumed)");
    } else {
        println!("mode: snapshot");
    }
    println!("body_count: {}", scan.body_count);
    println!("index_count: {}", scan.index_count);
    println!("extra_noncanonical_bodies: {}", scan.extra_bodies.len());
    println!("dangling_index_entries: {}", scan.dangling_index.len());
    println!("malformed_keys: {}", scan.malformed_keys);
    println!("other_keys: {}", scan.other_keys);
    for hash in &scan.extra_bodies {
        let body = store
            .read_by_hash(hash)
            .map_err(|e| e.to_string())?
            .ok_or_else(|| format!("extra body {} vanished during scan", hexutil::encode(hash)))?;
        println!(
            "extra: hash={} bytes={}",
            hexutil::encode(hash),
            body.len()
        );
    }
    for (height, hash) in &scan.dangling_index {
        println!(
            "dangling: height={} hash={}",
            height,
            hexutil::encode(hash)
        );
    }
    Ok(())
}

fn cmd_get(args: &Args) -> Result<(), String> {
    let [db] = args.positional.as_slice() else {
        return Err("get requires exactly one <db> argument".to_string());
    };
    let raw = args
        .cfg
        .hash
        .as_deref()
        .ok_or_else(|| "get requires --hash <hex>".to_string())?;
    let hash = parse_hash32(raw)?;
    let store = open_store(Path::new(db), &args.cfg)?;
    match store.read_by_hash(&hash).map_err(|e| e.to_string())? {
        Some(body) => {
            println!("hash: {}", hexutil::encode(&hash));
            println!("body_bytes: {}", body.len());
            Ok(())
        }
        None => Err(format!("body {} not found", hexutil::encode(&hash))),
    }
}

fn cmd_genesis(args: &Args) -> Result<(), String> {
    let store = match args.positional.first() {
        Some(blockdb) => Some(open_store(Path::new(blockdb), &args.cfg)?),
        None => None,
    };
    let resolved = resolve_genesis(store.as_ref()).map_err(|e| e.to_string())?;
    match resolved.origin {
        GenesisOrigin::Database => println!("source: database (height 0 present in store)"),
        GenesisOrigin::Constants if store.is_some() => println!(
            "source: constants (height 0 absent from the store; the old BlockStore never persists genesis)"
        ),
        GenesisOrigin::Constants => println!("source: constants (no store given)"),
    }
    println!("genesis_hash: {}", hexutil::encode(&resolved.hash));
    println!("body_bytes: {}", resolved.body.len());

    // The task calls the constant bytes the "genesis intro"; they are the
    // full serialized block (intro + coinbase), 131 bytes on mainnet.
    println!("body_hex: {}", hexutil::encode(&resolved.body));
    if let Some(out) = &args.cfg.out {
        std::fs::write(out, &resolved.body)
            .map_err(|e| format!("write {}: {}", out.display(), e))?;
        println!("written: {}", out.display());
    }
    Ok(())
}

fn run(cmd_args: Vec<String>) -> Result<(), String> {
    let (sub, rest) = match cmd_args.split_first() {
        Some(pair) => pair,
        None => {
            print!("{}", USAGE);
            return Ok(());
        }
    };
    match sub.as_str() {
        "help" | "--help" | "-h" => {
            print!("{}", USAGE);
            return Ok(());
        }
        _ => {}
    }
    let args = parse_args(rest)?;
    match sub.as_str() {
        "info" => cmd_info(&args),
        "export" => cmd_export(&args),
        "state" => cmd_state(&args),
        "genesis" => cmd_genesis(&args),
        "scan-bodies" => cmd_scan_bodies(&args),
        "get" => cmd_get(&args),
        other => {
            eprint!("{}", USAGE);
            Err(format!("unknown subcommand {:?}", other))
        }
    }
}

fn main() -> ExitCode {
    match run(std::env::args().skip(1).collect()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(msg) => {
            eprintln!("error: {}", msg);
            ExitCode::FAILURE
        }
    }
}
