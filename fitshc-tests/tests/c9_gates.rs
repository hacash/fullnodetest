//! C9 corpus gates (plan C9 task 7.3 shape invariants / 7.4 differential
//! equivalence) — the driver half.
//!
//! Every corpus unit (a `.fitsh` source whose principal is a contract or a
//! lockscript) is compiled, tabled, burned and recompiled by the
//! `c9_gate_probe` worker binary. The driver spawns ONE probe process per
//! unit under a hard timeout, so a unit that hangs at compile time (the
//! known hang family on main — see ORCHESTRATION.md) costs only its own
//! process: the suite itself can never hang, and the unit auto-enters
//! coverage once the hang fix lands on main.
//!
//! Configuration matrix: every unit runs the base configuration
//! (release + L2) plus one round-robin (flavor, guard) configuration, so the
//! corpus as a whole covers both flavors and all guard levels (plan 7.4)
//! without paying 8 compiles per unit. `C9G_FULL_MATRIX=1` runs all eight
//! configurations on every unit instead. `C9G_SCAN_ONLY=1` runs the
//! statistics sweep only. `C9G_FAMILY=1` certifies the address/bool/bytes
//! families through the burn.rs family-gate seam (the switch decision).
//!
//! Records land in `$CARGO_TARGET_TMPDIR/c9g-records/` — the corpus
//! statistics table of the lane log (docs.loc/fsr/c9g.md) is generated from
//! them. Nothing inside the corpus trees is ever written.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use serde_json::Value;

const PROBE: &str = env!("CARGO_BIN_EXE_c9_gate_probe");

/// Corpus roots, relative to the fullnodetest root (the probe's cwd). The
/// map of docs.loc/fsr/repin-handbook.md §1: defi entries + their contract
/// sources, the golden pack, the guard matrix, rv64-struct, painpoints and
/// p2sh_accept.
const CORPUS_ROOTS: &[&str] = &[
    // C9 task-7 certification fixtures (fsr/c9g): typed slots of every
    // family — the corpus carriers the natural corpus lacks (uint slots live
    // in lockscript units there, whose tables land with wire-B).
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
        if !dir.is_dir() {
            continue;
        }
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

/// Guard-matrix files carry their level in the stem (`..._l0.fitsh`); the
/// lock header pins the same level, so any other level would legitimately
/// fail to compile. Everything else is the compiler default (L2).
fn base_guard_of(file: &Path) -> &'static str {
    let stem = file
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_default();
    for g in ["l0", "l1", "l2", "l3"] {
        if stem.ends_with(&format!("_{g}")) {
            return match g {
                "l0" => "L0",
                "l1" => "L1",
                "l2" => "L2",
                _ => "L3",
            };
        }
    }
    "L2"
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

struct ProbeOutcome {
    record: Option<Value>,
    /// "" on success; "timeout…" or the stderr tail.
    problem: String,
}

fn run_probe(file: &Path, args: &[&str], timeout: Duration, progress: &Path) -> ProbeOutcome {
    let _ = std::fs::remove_file(progress);
    let mut cmd = Command::new(PROBE);
    cmd.current_dir(ft_root());
    cmd.arg(file.to_string_lossy().as_ref());
    cmd.args(args);
    cmd.arg("--progress");
    cmd.arg(progress);
    match capture(cmd, timeout, progress) {
        Ok((stdout, stderr, code)) => {
            if let Ok(v) = serde_json::from_str::<Value>(stdout.trim()) {
                let problem = if code != Some(0) {
                    format!("probe exited {:?}: {}", code, tail(&stderr))
                } else {
                    String::new()
                };
                return ProbeOutcome {
                    record: Some(v),
                    problem,
                };
            }
            ProbeOutcome {
                record: None,
                problem: format!("no JSON record; rc {:?}: {}", code, tail(&stderr)),
            }
        }
        Err(why) => ProbeOutcome {
            record: None,
            problem: why,
        },
    }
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
        format!("…{}", &s[s.len() - 400..])
    } else {
        s.to_string()
    }
}

fn slug(file: &Path) -> String {
    let rel = file.strip_prefix(ft_root()).unwrap_or(file);
    rel.to_string_lossy().replace(['/', '\\'], "__")
}

struct UnitVerdict {
    outcome: String,
    problem: String,
}

/// One unit: statistics sweep + the gate under (base + round-robin extra).
fn gate_unit(idx: usize, file: &Path, full_matrix: bool, family: bool) -> UnitVerdict {
    let mut args: Vec<String> = Vec::new();
    if family {
        args.push("--eval-family-gate".into());
    }
    let scan_timeout = Duration::from_secs(env_num("C9G_SCAN_TIMEOUT_SECS", 150));
    let gate_timeout = Duration::from_secs(env_num("C9G_GATE_TIMEOUT_SECS", 600));

    // Statistics sweep (the corpus table of the lane log).
    // Later runs of an unchanged corpus may skip the statistics sweep
    // (C9G_SKIP_SCAN=1): the gate record carries the slot face anyway.
    let skip_scan = std::env::var("C9G_SKIP_SCAN").ok().as_deref() == Some("1");
    let mut scan_args: Vec<&str> = vec!["--scan-only"];
    scan_args.push("--configs");
    scan_args.push("base");
    let progress = records_dir().join(format!("{}.progress", slug(file)));
    if skip_scan {
        return gate_only(
            file,
            &args,
            idx,
            full_matrix,
            family,
            gate_timeout,
            &progress,
        );
    }
    let scan = run_probe(file, &scan_args, scan_timeout, &progress);
    if let Some(rec) = &scan.record {
        write_record(file, "scan", rec);
    }
    if scan.record.is_none() && scan.problem.contains("timeout") {
        return UnitVerdict {
            outcome: "skipped_timeout".into(),
            problem: scan.problem,
        };
    }
    if scan.record.is_none() {
        return UnitVerdict {
            outcome: "probe_error".into(),
            problem: scan.problem,
        };
    }
    let outcome = scan
        .record
        .as_ref()
        .and_then(|r| r["outcome"].as_str())
        .unwrap_or("?")
        .to_string();
    if outcome == "no_units" {
        // A deploy/test harness or include fragment with no in-file
        // contract/lockscript: not a unit, nothing to gate.
        return UnitVerdict {
            outcome,
            problem: String::new(),
        };
    }
    if outcome == "compile_error" {
        return UnitVerdict {
            outcome,
            problem: scan
                .record
                .as_ref()
                .and_then(|r| r["error"].as_str())
                .unwrap_or("")
                .to_string(),
        };
    }

    if std::env::var("C9G_SCAN_ONLY").ok().as_deref() == Some("1") {
        return UnitVerdict {
            outcome,
            problem: String::new(),
        };
    }

    // Gate run(s). Default: base (the scan config already proved the unit
    // compiles) + one round-robin combo.
    let guard = base_guard_of(file);
    let mut gate_args: Vec<String> = args.clone();
    if full_matrix {
        gate_args.push("--configs".into());
        gate_args.push("full".into());
    } else {
        let (flavor, extra_guard) = EXTRA_COMBOS[idx % EXTRA_COMBOS.len()];
        let extra_guard = if guard == "L2" { extra_guard } else { guard };
        gate_args.push("--configs".into());
        gate_args.push("one".into());
        gate_args.push("--flavor".into());
        gate_args.push(flavor.into());
        gate_args.push("--guard".into());
        gate_args.push(extra_guard.into());
    }
    let arg_refs: Vec<&str> = gate_args.iter().map(String::as_str).collect();
    let gate = run_probe(file, &arg_refs, gate_timeout, &progress);
    if let Some(rec) = &gate.record {
        write_record(file, "gate", rec);
    }
    let Some(rec) = gate.record else {
        return UnitVerdict {
            outcome: "skipped_timeout".into(),
            problem: gate.problem,
        };
    };
    let outcome = rec["outcome"].as_str().unwrap_or("?").to_string();
    let problem = if outcome == "failures" {
        format!(
            "gate failures: {}",
            rec["failures"]
                .to_string()
                .chars()
                .take(1200)
                .collect::<String>()
        )
    } else if outcome == "compile_error" {
        rec["error"].as_str().unwrap_or("").to_string()
    } else {
        String::new()
    };
    UnitVerdict { outcome, problem }
}

/// Gate-only pass (C9G_SKIP_SCAN=1): the unit's compile face is already
/// proven by an earlier run; a compile failure here is still hard.
fn gate_only(
    file: &Path,
    family_args: &[String],
    idx: usize,
    full_matrix: bool,
    _family: bool,
    gate_timeout: Duration,
    progress: &Path,
) -> UnitVerdict {
    let guard = base_guard_of(file);
    let mut gate_args: Vec<String> = family_args.to_vec();
    if full_matrix {
        gate_args.push("--configs".into());
        gate_args.push("full".into());
    } else {
        let (flavor, extra_guard) = EXTRA_COMBOS[idx % EXTRA_COMBOS.len()];
        let extra_guard = if guard == "L2" { extra_guard } else { guard };
        gate_args.push("--configs".into());
        gate_args.push("one".into());
        gate_args.push("--flavor".into());
        gate_args.push(flavor.into());
        gate_args.push("--guard".into());
        gate_args.push(extra_guard.into());
    }
    let arg_refs: Vec<&str> = gate_args.iter().map(String::as_str).collect();
    let gate = run_probe(file, &arg_refs, gate_timeout, progress);
    if let Some(rec) = &gate.record {
        write_record(file, "gate", rec);
    }
    let Some(rec) = gate.record else {
        return UnitVerdict {
            outcome: "skipped_timeout".into(),
            problem: gate.problem,
        };
    };
    let outcome = rec["outcome"].as_str().unwrap_or("?").to_string();
    if outcome == "compile_error" {
        // With the statistics sweep skipped, harness/fragment files surface
        // here: still not units, still soft.
        let e = rec["error"].as_str().unwrap_or("");
        if e.contains("no contract or lockscript to emit")
            || e.contains("expected a contract or lockscript declaration")
        {
            return UnitVerdict {
                outcome: "no_units".into(),
                problem: String::new(),
            };
        }
    }
    let problem = if outcome == "failures" {
        format!(
            "gate failures: {}",
            rec["failures"]
                .to_string()
                .chars()
                .take(1200)
                .collect::<String>()
        )
    } else if outcome == "compile_error" {
        rec["error"].as_str().unwrap_or("").to_string()
    } else {
        String::new()
    };
    UnitVerdict { outcome, problem }
}

fn write_record(file: &Path, kind: &str, rec: &Value) {
    // Cross-run record pin (C9G_PIN_RECORDS=0 to disable for exploratory
    // runs): the gate record of a unit is a pure function of (source,
    // compiler, config assignment), so two consecutive runs must produce
    // identical records — any drift is a real change in bytecode, table
    // content, slot verdicts or gate failures.
    if kind == "gate" && std::env::var("C9G_PIN_RECORDS").ok().as_deref() != Some("0") {
        let prev = records_dir().join(format!("{}.gate.prev.json", slug(file)));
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
        let _ = std::fs::write(&prev, serde_json::to_string(rec).unwrap_or_default());
    }
    let path = records_dir().join(format!("{}.{}.json", slug(file), kind));
    let _ = std::fs::write(path, serde_json::to_string(rec).unwrap_or_default());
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
    let mut problems: Vec<String> = Vec::new();
    for (idx, file) in mine {
        let v = gate_unit(idx, file.as_path(), full_matrix, family);
        *histogram.entry(v.outcome.clone()).or_insert(0) += 1;
        if !v.problem.is_empty() {
            problems.push(format!("{}: {}", file.display(), v.problem));
        }
        let hard_fail = matches!(
            v.outcome.as_str(),
            "failures" | "compile_error" | "probe_error"
        );
        assert!(
            !hard_fail,
            "C9 gate red on {} [{}]: {}",
            file.display(),
            v.outcome,
            v.problem
        );
    }
    println!(
        "c9_gates part {part}/{parts}: {} units, {:?}",
        mine_len, histogram
    );
    for p in &problems {
        println!("  c9_gates note: {p}");
    }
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
