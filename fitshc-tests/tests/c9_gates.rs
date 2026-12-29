//! Compare burned and recompiled contract artifacts. Lockscript principals
//! are compiled and recorded separately because they have no contract table.
//! Each source runs in a worker with a hard deadline. Invalid output,
//! crashes and timeouts fail the test and report the input and arguments.
//!
//! Scan release builds at the guard level specified by each matrix fixture
//! (otherwise L2), then distribute the differential checks over both flavors
//! and all four guard levels. Set C9G_FULL_MATRIX=1 for all eight combinations,
//! C9G_SCAN_ONLY=1 for a scan without the differential checks, or C9G_FAMILY=1
//! to include address, bool and bytes slots in those checks.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use serde_json::Value;

const PROBE: &str = env!("CARGO_BIN_EXE_c9_gate_probe");

/// Paths relative to the compatibility directory.
const CORPUS_ROOTS: &[&str] = &[
    // Explicit fixtures for each typed slot family.
    "fitshc-tests/tests/burn-certs",
    "defi-tests",
    "fitshc-tests/tests/golden",
    "fitshc-tests/tests/guard-matrix",
    "fitshc-tests/tests/rv64-struct",
    "fitshc-tests/tests/painpoints-corpus",
    "fitshc-tests/tests/p2sh_accept",
];

/// Lower floor for the discovered corpus size: if a root moves or a corpus
/// is deleted this fails before the gates silently shrink to nothing.
const CORPUS_FLOOR: usize = 100;

fn ft_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .to_path_buf()
}

fn records_dir() -> PathBuf {
    let d = Path::new(env!("CARGO_TARGET_TMPDIR")).join("c9g-records");
    std::fs::create_dir_all(&d).expect("records dir");
    d
}

fn discover_corpus() -> Vec<PathBuf> {
    let root = ft_root();
    let mut out = Vec::new();
    for r in CORPUS_ROOTS {
        let dir = root.join(r);
        assert!(dir.is_dir(), "missing corpus directory {}", dir.display());
        walk(&dir, &mut out);
    }
    out.sort();
    out.dedup();
    out
}

fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for e in entries.flatten() {
        let p = e.path();
        if p.is_dir() {
            // Build outputs never carry corpus sources.
            if p.file_name()
                .map(|n| n == "target" || n == "fixtures")
                .unwrap_or(false)
            {
                continue;
            }
            walk(&p, out);
        } else if p.extension().map(|e| e == "fitsh").unwrap_or(false) {
            out.push(p);
        }
    }
}

/// Guard-matrix entries end in `_lN.test.fitsh` or `_lN.fitsh`.
fn fixture_guard(file: &Path) -> Option<&'static str> {
    let stem = file.file_stem()?.to_str()?;
    let stem = stem.strip_suffix(".test").unwrap_or(stem);
    match stem.rsplit_once('_')?.1 {
        "l0" => Some("L0"),
        "l1" => Some("L1"),
        "l2" => Some("L2"),
        "l3" => Some("L3"),
        _ => None,
    }
}

/// The round-robin (flavor, guard) assignment: corpus-wide coverage of both
/// flavors x all guard levels, one extra configuration per unit.
const EXTRA_COMBOS: &[(&str, &str)] = &[
    ("debug", "L0"),
    ("debug", "L1"),
    ("debug", "L2"),
    ("debug", "L3"),
    ("release", "L0"),
    ("release", "L1"),
    ("release", "L2"),
    ("release", "L3"),
];

fn run_probe(file: &Path, args: &[&str], timeout: Duration, progress: &Path) -> Value {
    let _ = std::fs::remove_file(progress);
    let mut cmd = Command::new(PROBE);
    cmd.current_dir(ft_root())
        .arg(file)
        .args(args)
        .arg("--progress")
        .arg(progress);
    let (stdout, stderr, code) = capture(cmd, timeout, progress)
        .unwrap_or_else(|e| panic!("{} {args:?}: {e}", file.display()));
    assert_eq!(
        code,
        Some(0),
        "{} {args:?}: {}",
        file.display(),
        tail(&stderr)
    );
    let record: Value = serde_json::from_str(&stdout).unwrap_or_else(|e| {
        panic!(
            "{} {args:?}: invalid JSON ({e}): {}",
            file.display(),
            tail(&stderr)
        )
    });
    match record["outcome"].as_str() {
        Some("no_units" | "skipped_lockscript") => {}
        Some("scanned" | "ok") => {
            let configs = record["configs"]
                .as_array()
                .expect("missing probe configurations");
            let expected = if args.contains(&"full") { 8 } else { 1 };
            assert_eq!(
                configs.len(),
                expected,
                "{} {args:?}: incomplete probe",
                file.display()
            );
            for cfg in configs {
                assert_eq!(cfg["outcome"], "ok", "{} {args:?}: {cfg}", file.display());
            }
        }
        _ => panic!(
            "{} {args:?}: {} {} {}",
            file.display(),
            record["outcome"],
            record["error"],
            record["failures"]
        ),
    }
    record
}

/// Spawn + capture with a hard kill at `timeout` (std has no timeout API):
/// reader threads drain the pipes, the driver polls `try_wait` and kills on
/// deadline. A probe that hangs (the known compile-hang family) loses only
/// its own process.
fn capture(
    mut cmd: Command,
    timeout: Duration,
    progress: &Path,
) -> Result<(String, String, Option<i32>), String> {
    use std::io::Read;
    use std::process::Stdio;
    use std::sync::mpsc;
    cmd.stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .stdin(Stdio::null());
    let mut child = cmd.spawn().map_err(|e| format!("spawn: {e}"))?;
    let mut stdout = child.stdout.take().unwrap();
    let mut stderr = child.stderr.take().unwrap();
    let (tx_o, rx_o) = mpsc::channel::<Vec<u8>>();
    let (tx_e, rx_e) = mpsc::channel::<Vec<u8>>();
    std::thread::spawn(move || {
        let mut buf = Vec::new();
        let _ = stdout.read_to_end(&mut buf);
        let _ = tx_o.send(buf);
    });
    std::thread::spawn(move || {
        let mut buf = Vec::new();
        let _ = stderr.read_to_end(&mut buf);
        let _ = tx_e.send(buf);
    });
    let deadline = Instant::now() + timeout;
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                let out = rx_o
                    .recv_timeout(Duration::from_secs(15))
                    .unwrap_or_default();
                let err = rx_e
                    .recv_timeout(Duration::from_secs(15))
                    .unwrap_or_default();
                return Ok((
                    String::from_utf8_lossy(&out).into_owned(),
                    String::from_utf8_lossy(&err).into_owned(),
                    status.code(),
                ));
            }
            Ok(None) => {}
            Err(e) => return Err(format!("wait: {e}")),
        }
        if Instant::now() >= deadline {
            let _ = child.kill();
            let _ = child.wait();
            let phase = std::fs::read_to_string(progress).unwrap_or_default();
            return Err(format!(
                "timeout after {}s (last phase: {})",
                timeout.as_secs(),
                phase
            ));
        }
        std::thread::sleep(Duration::from_millis(25));
    }
}

fn tail(s: &str) -> String {
    let s = s.trim();
    if s.len() > 400 {
        format!("…{}", &s[s.ceil_char_boundary(s.len() - 400)..])
    } else {
        s.to_string()
    }
}

fn slug(file: &Path) -> String {
    let rel = file.strip_prefix(ft_root()).unwrap_or(file);
    rel.to_string_lossy().replace(['/', '\\'], "__")
}

fn gate_unit(idx: usize, file: &Path, full_matrix: bool, family: bool) -> String {
    let progress = records_dir().join(format!("{}.progress", slug(file)));
    let guard = fixture_guard(file);
    if std::env::var("C9G_SKIP_SCAN").ok().as_deref() != Some("1") {
        let args = [
            "--scan-only",
            "--configs",
            "one",
            "--guard",
            guard.unwrap_or("L2"),
        ];
        let timeout = Duration::from_secs(env_num("C9G_SCAN_TIMEOUT_SECS", 150));
        let scan = run_probe(file, &args, timeout, &progress);
        write_record(file, "scan", &scan, &args);
        if scan["outcome"] == "no_units"
            || std::env::var("C9G_SCAN_ONLY").ok().as_deref() == Some("1")
        {
            return scan["outcome"].as_str().unwrap().to_owned();
        }
    }
    let mut args = vec!["--configs"];
    if full_matrix {
        args.push("full");
    } else {
        let (flavor, level) = EXTRA_COMBOS[idx % EXTRA_COMBOS.len()];
        args.extend(["one", "--flavor", flavor, "--guard", guard.unwrap_or(level)]);
    }
    if family {
        args.push("--eval-family-gate");
    }
    let timeout = Duration::from_secs(env_num("C9G_GATE_TIMEOUT_SECS", 600));
    let gate = run_probe(file, &args, timeout, &progress);
    write_record(file, "gate", &gate, &args);
    gate["outcome"].as_str().unwrap().to_owned()
}

fn write_record(file: &Path, kind: &str, rec: &Value, args: &[&str]) {
    // Cross-run record pin (C9G_PIN_RECORDS=0 to disable for exploratory
    // runs): the gate record of a unit is a pure function of (source,
    // compiler, config assignment), so two consecutive runs must produce
    // identical records — any drift is a real change in bytecode, table
    // content, slot verdicts or gate failures.
    if kind == "gate" && std::env::var("C9G_PIN_RECORDS").ok().as_deref() != Some("0") {
        let prev = records_dir().join(format!("{}.{}.gate.prev.json", slug(file), args.join(".")));
        if let Ok(old) = std::fs::read_to_string(&prev) {
            let same = match serde_json::from_str::<Value>(&old) {
                Ok(v) => v == *rec,
                Err(_) => false,
            };
            assert!(
                same,
                "gate record drift on {} between consecutive runs (records are deterministic; this is a real change)",
                file.display()
            );
        }
        std::fs::write(&prev, rec.to_string()).expect("write pinned gate record");
    }
    let path = records_dir().join(format!("{}.{}.json", slug(file), kind));
    std::fs::write(path, rec.to_string()).expect("write probe record");
}

fn env_num(name: &str, default: u64) -> u64 {
    std::env::var(name)
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(default)
}

fn run_partition(part: usize, parts: usize) {
    let corpus = discover_corpus();
    if part == 0 {
        assert!(
            corpus.len() >= CORPUS_FLOOR,
            "corpus discovery found only {} files (floor {CORPUS_FLOOR}); roots moved?",
            corpus.len()
        );
    }
    let mine: Vec<(usize, PathBuf)> = corpus
        .into_iter()
        .enumerate()
        .filter(|(i, _)| i % parts == part)
        .collect();
    let mine_len = mine.len();
    let full_matrix = std::env::var("C9G_FULL_MATRIX").ok().as_deref() == Some("1");
    let family = std::env::var("C9G_FAMILY").ok().as_deref() == Some("1");
    let mut histogram: BTreeMap<String, usize> = BTreeMap::new();
    for (idx, file) in mine {
        let outcome = gate_unit(idx, file.as_path(), full_matrix, family);
        *histogram.entry(outcome).or_insert(0) += 1;
    }
    println!("c9_gates part {part}/{parts}: {mine_len} units, {histogram:?}");
}

#[test]
fn c9_gates_part0() {
    run_partition(0, 8);
}
#[test]
fn c9_gates_part1() {
    run_partition(1, 8);
}
#[test]
fn c9_gates_part2() {
    run_partition(2, 8);
}
#[test]
fn c9_gates_part3() {
    run_partition(3, 8);
}
#[test]
fn c9_gates_part4() {
    run_partition(4, 8);
}
#[test]
fn c9_gates_part5() {
    run_partition(5, 8);
}
#[test]
fn c9_gates_part6() {
    run_partition(6, 8);
}
#[test]
fn c9_gates_part7() {
    run_partition(7, 8);
}
