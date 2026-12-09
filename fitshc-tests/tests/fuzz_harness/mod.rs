//! Shared harness for the hard-h10 fuzz lanes (`fuzz_syntax.rs`,
//! `fuzz_entries.rs`): seeded PRNG, corpus loading, mutation engine,
//! in-process hang watchdog, panic capture and the subprocess probe driver.
//!
//! Plan §H10 / brief hard-h10. The two-phase design demanded there:
//!
//! 1. **in-process batch** — thousands of mutated samples per round are
//!    compiled in-process (fast). Panics are caught with `catch_unwind`;
//!    hangs cannot be caught in-process, so a watchdog thread watches
//!    per-sample progress and, 2s after the last progress tick (the
//!    hard-hang budget of CONVENTIONS §2.9), persists the culprit sample
//!    path (`HANG.txt` + `CURRENT.txt` under the scratch dir) and aborts
//!    the process — a hang is a defect, never a skip.
//! 2. **subprocess re-verification** — every pinned regression sample
//!    (`tests/fixtures/fuzz-regressions/`) and every dynamic finding is
//!    re-driven through the `fuzz_probe` helper binary with a hard 2s
//!    kill timeout, so panic/hang evidence is out-of-process and
//!    deterministic (exit contract: 0 = compiled, 1 = directed error,
//!    101 = panic, killed = hang).
//!
//! Tiering: the default round executes the reduced tier (≥ 2000 samples
//! per the brief's 7-lane-concurrency note); `--full` on the test args or
//! `FITSHC_FUZZ_FULL=1` selects the plan-default 20k tier for the
//! orchestrator's nightly run. Every number is reported by the tests.

// The two fuzz test faces use different subsets of this shared module, so
// dead_code is expected per compilation unit.
#![allow(dead_code)]

use std::collections::HashMap;
use std::fmt::Write as _;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Child, Command};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread;
use std::time::{Duration, Instant};

// ---------------------------------------------------------------------------
// Tier selection
// ---------------------------------------------------------------------------
// Reduced default tier: the brief caps this lane at ≥ 2000 executions in
// the 7-lane-concurrent daytime window (1400 mutation + 600 structured in
// `fuzz_syntax`, 240 per entry in `fuzz_entries`) and reserves the
// plan-default 20k tier for the orchestrator (`--full` = ×10).
// Plan §H10 default tier: 20k per round, ≤ 120s budget.

/// Returns true when the orchestrator asked for the full tier
/// (`cargo test -- --full` or `FITSHC_FUZZ_FULL=1`).
pub fn full_tier() -> bool {
    if std::env::var("FITSHC_FUZZ_FULL").ok().as_deref() == Some("1") {
        return true;
    }
    std::env::args().any(|a| a == "--full")
}

/// Iterations for a batch: `base` is the reduced-tier count; the full tier
/// multiplies by 10.
pub fn tier_iters(base: usize) -> usize {
    if full_tier() { base * 10 } else { base }
}

// ---------------------------------------------------------------------------
// Seeded PRNG (splitmix64) — fixed seeds only, plan §7.7 reproducibility.
// ---------------------------------------------------------------------------

pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Rng {
        Rng(seed.wrapping_add(0x9E3779B97F4A7C15))
    }

    pub fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E3779B97F4A7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58476D1CE4E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D049BB133111EB);
        z ^ (z >> 31)
    }

    pub fn below(&mut self, n: usize) -> usize {
        if n == 0 {
            0
        } else {
            (self.next_u64() % n as u64) as usize
        }
    }

    pub fn pick<'a, T>(&mut self, xs: &'a [T]) -> &'a T {
        &xs[self.below(xs.len())]
    }
}

// ---------------------------------------------------------------------------
// Corpus seeds
// ---------------------------------------------------------------------------

/// Every committed FitSH corpus file usable as a mutation seed:
/// `tests/{golden,painpoints-corpus,p2sh_accept,guard-matrix}` (plan §H10.1
/// names golden/painpoints/p2sh_accept; guard-matrix adds 89 more seeds at
/// zero cost). Files > 16 KiB are skipped to keep single compiles fast.
pub fn corpus_sources() -> Vec<(String, String)> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests");
    let mut out = Vec::new();
    for dir in ["golden", "painpoints-corpus", "p2sh_accept", "guard-matrix"] {
        walk_fitsh(&root.join(dir), &mut out);
    }
    out.sort();
    out
}

fn walk_fitsh(dir: &Path, out: &mut Vec<(String, String)>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            walk_fitsh(&path, out);
        } else if path.extension().and_then(|e| e.to_str()) == Some("fitsh") {
            let Ok(meta) = fs::metadata(&path) else {
                continue;
            };
            if meta.len() > 16 * 1024 {
                continue;
            }
            let Ok(text) = fs::read_to_string(&path) else {
                continue;
            };
            let rel = path
                .strip_prefix(&PathBuf::from(env!("CARGO_MANIFEST_DIR")))
                .unwrap_or(&path)
                .display()
                .to_string();
            out.push((rel, text));
        }
    }
}

/// Committed binary artifacts used as loader-fuzz seeds (all tracked in
/// git, so every derived mutation is deterministic across runs).
pub fn corpus_binaries() -> Vec<(String, PathBuf)> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let mut out: Vec<(String, PathBuf)> = Vec::new();
    for rel in [
        "tests/golden/target/release/Calc.code",
        "tests/golden/target/release/App.code",
        "tests/golden/target/release/double.hcf1",
        "tests/golden/target/release/checksum.hcf1",
        "tests/fixtures/prebuilt/hash.elf",
        "tests/fixtures/prebuilt/pack.elf",
    ] {
        let p = root.join(rel);
        if p.is_file() {
            out.push((rel.to_string(), p));
        }
    }
    out
}

// ---------------------------------------------------------------------------
// Lexish token split + mutation engine
// ---------------------------------------------------------------------------

const TWO_CHAR: &[&str] = &[
    "<=", ">=", "==", "!=", "**", "<<", ">>", "++", "&&", "||", "::", "+=", "-=", "*=", "/=",
];

/// Alphabet of interesting tokens injected by the token-level mutator.
pub const TOKEN_ALPHABET: &[&str] = &[
    "as",
    "is",
    "pragma",
    "fitsh",
    "1.0.0",
    "contract",
    "function",
    "external",
    "inline",
    "return",
    "if",
    "else",
    "while",
    "var",
    "assert",
    "require",
    "list",
    "map",
    "tuple",
    "struct",
    "ref",
    "u8",
    "u16",
    "u32",
    "u64",
    "u128",
    "bool",
    "bytes",
    "address",
    "com",
    "nil",
    "true",
    "false",
    "bytecode",
    "rv64im",
    "abstract",
    "kernel",
    "library",
    "use",
    "codecall",
    "throw",
    "abort",
    "end",
    "{",
    "}",
    "(",
    ")",
    "<",
    ">",
    "<=",
    ">=",
    "==",
    "!=",
    "+",
    "-",
    "*",
    "/",
    "%",
    "**",
    "<<",
    ">>",
    "&",
    "|",
    "^",
    "&&",
    "||",
    "++",
    ":",
    ";",
    ",",
    ".",
    "$",
    "@",
    "#",
    "1hac",
    "2mei",
    "3zhu",
    "4shuo",
    "5ai",
    "6miao",
    "0x",
    "1h256",
    "100:248",
    "0",
    "1",
    "2",
    "255",
    "256",
    "18446744073709551615",
    "u64::MAX",
    "s\"\"",
    "a\"\"",
    "\"",
    "\\",
];

const INTERESTING_BYTES: &[u8] = &[
    b'{', b'}', b'(', b')', b'<', b'>', b':', b';', b',', b'+', b'-', b'*', b'/', b'%', b'&', b'|',
    b'^', b'!', b'~', b'`', b'"', b'\'', b'\\', b' ', b'\t', b'\n', b'\r', 0x00, 0xFF, 0x80,
];

/// Approximate lexical split (whitespace / alnum+_$ runs / two-char symbol
/// / string literal / single char). Good enough to seed token-level
/// mutations; the real lexer is the thing under test.
pub fn lexish(s: &str) -> Vec<String> {
    let cs: Vec<char> = s.chars().collect();
    let mut out: Vec<String> = Vec::new();
    let mut i = 0;
    while i < cs.len() {
        let c = cs[i];
        if c.is_whitespace() {
            let start = i;
            while i < cs.len() && cs[i].is_whitespace() {
                i += 1;
            }
            out.push(cs[start..i].iter().collect());
        } else if c.is_alphanumeric() || c == '_' || c == '$' {
            let start = i;
            while i < cs.len() && (cs[i].is_alphanumeric() || cs[i] == '_' || cs[i] == '$') {
                i += 1;
            }
            out.push(cs[start..i].iter().collect());
        } else if c == '"' {
            let start = i;
            i += 1;
            while i < cs.len() && cs[i] != '"' && cs[i] != '\n' {
                i += 1;
            }
            if i < cs.len() && cs[i] == '"' {
                i += 1;
            }
            out.push(cs[start..i].iter().collect());
        } else {
            let rest: String = cs[i..(i + 2).min(cs.len())].iter().collect();
            if TWO_CHAR.iter().any(|t| *t == rest) {
                out.push(rest);
                i += 2;
            } else {
                out.push(c.to_string());
                i += 1;
            }
        }
    }
    out
}

/// One fuzz sample destined for a scratch file on disk.
pub struct Sample {
    pub bytes: Vec<u8>,
    pub ext: &'static str,
    /// One-line provenance (seed name + op) for failure reports.
    pub note: String,
}

impl Sample {
    pub fn text(text: String, note: String) -> Sample {
        Sample {
            bytes: text.into_bytes(),
            ext: "fitsh",
            note,
        }
    }

    pub fn binary(bytes: Vec<u8>, ext: &'static str, note: String) -> Sample {
        Sample { bytes, ext, note }
    }

    pub fn as_text_lossy(&self) -> String {
        String::from_utf8_lossy(&self.bytes).into_owned()
    }

    /// Cap sample size so a single in-process compile stays well inside the
    /// 2s watchdog budget (mutations of 16 KiB seeds stay small anyway).
    pub fn capped(mut self, max: usize) -> Sample {
        if self.bytes.len() > max {
            self.bytes.truncate(max);
        }
        self
    }
}

/// Apply one random mutation (token-level / char-level / line-level) to a
/// seed text. `extra_seed` optionally splices a second corpus file in.
pub fn mutate_text(rng: &mut Rng, seed: &str, extra_seed: Option<&str>) -> String {
    let toks = lexish(seed);
    let mut out: Vec<String>;
    match rng.below(10) {
        // token insert
        0 => {
            out = toks;
            let at = rng.below(out.len() + 1);
            out.insert(at, rng.pick(TOKEN_ALPHABET).to_string());
        }
        // token delete
        1 => {
            out = toks;
            if !out.is_empty() {
                out.remove(rng.below(out.len()));
            }
        }
        // token replace
        2 => {
            out = toks;
            if !out.is_empty() {
                let at = rng.below(out.len());
                out[at] = rng.pick(TOKEN_ALPHABET).to_string();
            }
        }
        // adjacent swap
        3 => {
            out = toks;
            if out.len() >= 2 {
                let at = rng.below(out.len() - 1);
                out.swap(at, at + 1);
            }
        }
        // block duplicate (1..4 tokens)
        4 => {
            out = toks;
            if !out.is_empty() {
                let at = rng.below(out.len());
                let len = 1 + rng.below(4.min(out.len() - at));
                let block: Vec<String> = out[at..at + len].to_vec();
                let ins = at + len;
                for (k, t) in block.into_iter().enumerate() {
                    out.insert(ins + k, t);
                }
            }
        }
        // cross-seed splice: prefix of A + suffix of B
        5 => {
            let extra = match extra_seed {
                Some(s) => lexish(s),
                None => toks.clone(),
            };
            let cut_a = rng.below(toks.len() + 1);
            let cut_b = rng.below(extra.len() + 1);
            let mut v: Vec<String> = toks[..cut_a].to_vec();
            v.extend(extra[cut_b..].iter().cloned());
            out = v;
        }
        // char-level ops (insert/delete/replace/swap/truncate at byte level)
        6 | 7 => {
            let mut bytes = seed.as_bytes().to_vec();
            if bytes.is_empty() {
                bytes.push(b'x');
            }
            match rng.below(5) {
                0 => {
                    let at = rng.below(bytes.len() + 1);
                    bytes.insert(at, *rng.pick(INTERESTING_BYTES));
                }
                1 => {
                    let at = rng.below(bytes.len());
                    bytes.remove(at);
                }
                2 => {
                    let at = rng.below(bytes.len());
                    bytes[at] = *rng.pick(INTERESTING_BYTES);
                }
                3 => {
                    if bytes.len() >= 2 {
                        let at = rng.below(bytes.len() - 1);
                        bytes.swap(at, at + 1);
                    }
                }
                _ => {
                    bytes.truncate(rng.below(bytes.len() + 1));
                }
            }
            out = vec![String::from_utf8_lossy(&bytes).into_owned()];
        }
        // line-level ops (delete / duplicate / swap two lines)
        _ => {
            let lines: Vec<&str> = seed.lines().collect();
            let mut lines: Vec<String> = lines.into_iter().map(|l| l.to_string()).collect();
            if lines.is_empty() {
                lines.push(String::new());
            }
            match rng.below(3) {
                0 => {
                    lines.remove(rng.below(lines.len()));
                }
                1 => {
                    let at = rng.below(lines.len());
                    let dup = lines[at].clone();
                    lines.insert(at, dup);
                }
                _ => {
                    let a = rng.below(lines.len());
                    let b = rng.below(lines.len());
                    lines.swap(a, b);
                }
            }
            out = vec![lines.join("\n")];
        }
    }
    let mut text = out.join(" ");
    if text.len() > 12 * 1024 {
        text.truncate(12 * 1024);
    }
    text
}

/// Binary mutation for loader-entry seeds: truncation, magic flips,
/// byte flips, length-table inflation, splices.
pub fn mutate_bytes(rng: &mut Rng, bytes: &[u8]) -> Vec<u8> {
    let mut v = bytes.to_vec();
    if v.is_empty() {
        v.extend_from_slice(&[0u8; 8]);
    }
    match rng.below(8) {
        0 => v.truncate(rng.below(v.len() + 1)), // truncation anywhere
        1 => {
            // flip a header-ish byte (first 64 bytes cover the magic)
            let at = rng.below(64.min(v.len()));
            v[at] ^= 0xFF;
        }
        2 => {
            let at = rng.below(v.len());
            v[at] = *rng.pick(INTERESTING_BYTES);
        }
        3 => {
            // inflate a u32/u64-shaped run at a random offset (out-of-bounds
            // table-length classic)
            let at = rng.below(v.len().saturating_sub(8) + 1);
            for k in 0..8.min(v.len() - at) {
                v[at + k] = 0xFF;
            }
        }
        4 => v.truncate(v.len() / 2),
        5 => {
            v.insert(rng.below(v.len() + 1), *rng.pick(INTERESTING_BYTES));
        }
        6 => {
            // zero a window (tables vanish)
            let at = rng.below(v.len());
            let len = 1 + rng.below(32.min(v.len() - at));
            for b in &mut v[at..at + len] {
                *b = 0;
            }
        }
        _ => {
            // shuffle a window (kept in bounds: 2..=16, never past EOF)
            let at = rng.below(v.len());
            let avail = v.len() - at;
            if avail >= 2 {
                let len = 2 + rng.below((avail - 2).min(15) + 1);
                let a = rng.below(len);
                let b = rng.below(len);
                v[at..at + len].swap(a, b);
            }
        }
    }
    v
}

// ---------------------------------------------------------------------------
// Hang watchdog (in-process, per-thread progress slots)
// ---------------------------------------------------------------------------

struct WatchSlot {
    since: Instant,
    label: String,
    sample: String,
}

struct Watchdog {
    slots: Mutex<HashMap<thread::ThreadId, WatchSlot>>,
    armed: AtomicBool,
}

static WATCHDOG: OnceLock<Arc<Watchdog>> = OnceLock::new();

/// Hard-hang budget for ONE in-process sample (CONVENTIONS §2.9: 2s).
const WATCH_BUDGET: Duration = Duration::from_secs(2);

fn watchdog() -> Arc<Watchdog> {
    WATCHDOG
        .get_or_init(|| {
            let wd = Arc::new(Watchdog {
                slots: Mutex::new(HashMap::new()),
                armed: AtomicBool::new(true),
            });
            let wd2 = Arc::clone(&wd);
            thread::Builder::new()
                .name("fuzz-h10-watchdog".into())
                .spawn(move || {
                    loop {
                        thread::sleep(Duration::from_millis(250));
                        if !wd2.armed.load(Ordering::SeqCst) {
                            continue;
                        }
                        let mut culprit: Option<(thread::ThreadId, String, String, Duration)> =
                            None;
                        if let Ok(slots) = wd2.slots.lock() {
                            for (id, s) in slots.iter() {
                                let elapsed = s.since.elapsed();
                                if elapsed > WATCH_BUDGET {
                                    culprit =
                                        Some((*id, s.label.clone(), s.sample.clone(), elapsed));
                                    break;
                                }
                            }
                        }
                        if let Some((_id, label, sample, elapsed)) = culprit {
                            // Persist the evidence BEFORE dying: a hang is a
                            // defect (never skipped, never absorbed).
                            let dir = scratch_root();
                            let _ = fs::create_dir_all(&dir);
                            let _ = fs::write(
                                dir.join("HANG.txt"),
                                format!(
                                    "label: {label}\n\
                                 exceeded: {elapsed:?} (budget 2s)\n\
                                 sample file: {sample}\n\
                                 (the bytes of the culprit are at the path above)\n"
                                ),
                            );
                            eprintln!(
                                "FUZZ-H10 HANG: label={label} sample={sample} \
                             after {elapsed:?}; wrote {} — aborting (hard-hang \
                             defect, CONVENTIONS §2.9)",
                                dir.join("HANG.txt").display()
                            );
                            std::process::abort();
                        }
                    }
                })
                .expect("spawn fuzz watchdog");
            wd
        })
        .clone()
}

/// Scratch root shared by all fuzz tests of this process.
pub fn scratch_root() -> PathBuf {
    let base = std::env::var("CARGO_TARGET_TMPDIR")
        .map(PathBuf::from)
        .unwrap_or_else(|_| std::env::temp_dir());
    base.join(format!("fitshc-fuzz-h10-pid{}", std::process::id()))
}

// ---------------------------------------------------------------------------
// In-process batch runner (phase 1)
// ---------------------------------------------------------------------------

/// Verdict of one in-process execution.
pub enum Verdict {
    /// Entry returned Ok — nothing to report.
    Ok,
    /// Entry returned a directed error — must be non-empty (a diagnostic
    /// that says nothing is itself a defect; CONVENTIONS §2.8).
    Directed(String),
}

/// A captured crash (in-process panic). Hangs never become Findings here —
/// they abort the process via the watchdog.
pub struct Finding {
    pub label: String,
    pub idx: usize,
    pub sample_path: PathBuf,
    pub note: String,
    pub detail: String,
}

struct BatchGuard {
    label: String,
    dir: PathBuf,
}

impl Drop for BatchGuard {
    fn drop(&mut self) {
        // Disarm the watchdog slot for this thread and drop the CURRENT
        // marker; leave the dir (cheap) — one per test binary process.
        if let Ok(mut slots) = watchdog().slots.lock() {
            slots.remove(&thread::current().id());
        }
        let _ = fs::remove_file(self.dir.join("CURRENT.txt"));
    }
}

/// Run `iters` in-process samples. `gen` produces the sample for iteration
/// `i`; `exec` compiles/decodes it. Panics are caught and returned as
/// findings; the sample bytes are always on disk first (CURRENT.txt names
/// the in-flight sample for the watchdog).
pub fn run_batch(
    label: &str,
    iters: usize,
    seed: u64,
    mut sample_of: impl FnMut(&mut Rng, usize) -> Sample,
    mut exec: impl FnMut(&Sample) -> Verdict,
) -> Vec<Finding> {
    let wd = watchdog();
    let dir = scratch_root();
    let _ = fs::create_dir_all(&dir);
    let _guard = BatchGuard {
        label: label.to_string(),
        dir: dir.clone(),
    };

    let mut rng = Rng::new(seed);
    let mut findings = Vec::new();
    for i in 0..iters {
        let sample = sample_of(&mut rng, i).capped(16 * 1024);
        let path = dir.join(format!("sample-{i}.{}", sample.ext));
        if fs::write(&path, &sample.bytes).is_err() {
            continue; // scratch write failure: skip, don't mask compile state
        }
        // Tick the watchdog BEFORE the (possibly hanging) call.
        if let Ok(mut slots) = wd.slots.lock() {
            slots.insert(
                thread::current().id(),
                WatchSlot {
                    since: Instant::now(),
                    label: label.to_string(),
                    sample: path.display().to_string(),
                },
            );
        }
        let _ = fs::write(
            dir.join("CURRENT.txt"),
            format!("{label} iter {i}: {}\n", path.display()),
        );

        let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| exec(&sample)));
        match outcome {
            Ok(Verdict::Ok) | Ok(Verdict::Directed(_)) => {}
            Err(panic) => {
                let detail = panic_message(&panic);
                let keep = keep_finding(&label, i, sample.ext, &sample.bytes);
                findings.push(Finding {
                    label: label.to_string(),
                    idx: i,
                    sample_path: keep,
                    note: sample.note.clone(),
                    detail,
                });
            }
        }
    }
    findings
}

/// Panic hook silencer used while fuzz batches run (the catch_unwind
/// result is the report; the default hook's backtrace spew for thousands
/// of would-be samples is noise and slows the round).
pub struct QuietPanics;

impl QuietPanics {
    pub fn set() -> QuietPanics {
        std::panic::set_hook(Box::new(|_| {}));
        QuietPanics
    }
}

impl Drop for QuietPanics {
    fn drop(&mut self) {
        let _ = std::panic::take_hook();
    }
}

fn panic_message(panic: &Box<dyn std::any::Any + Send>) -> String {
    if let Some(s) = panic.downcast_ref::<&str>() {
        (*s).to_string()
    } else if let Some(s) = panic.downcast_ref::<String>() {
        s.clone()
    } else {
        "opaque panic payload".to_string()
    }
}

/// Copy a finding sample to a durable path (outside the per-run scratch)
/// so it survives scratch cleanup and can be attached to the defect ticket.
fn keep_finding(label: &str, idx: usize, ext: &str, bytes: &[u8]) -> PathBuf {
    let dir = std::env::temp_dir().join("fitshc-fuzz-h10-findings");
    let _ = fs::create_dir_all(&dir);
    let path = dir.join(format!(
        "{}-{idx}-{}.{}",
        label.replace(['/', ' '], "-"),
        std::process::id(),
        ext
    ));
    let _ = fs::write(&path, bytes);
    path
}

/// Compose the failure message for a finding list (CONVENTIONS §2.8: the
/// input snippet and the expected semantics must be in the message).
pub fn assert_no_findings(findings: &[Finding], expected: &str) {
    assert!(
        findings.is_empty(),
        "fuzz found {} crash(es) — zero-panic law violated (plan §H10: \
         either compiles or a directed error; {})\n{}",
        findings.len(),
        expected,
        format_findings(findings)
    );
}

fn format_findings(findings: &[Finding]) -> String {
    let mut out = String::new();
    for f in findings.iter().take(10) {
        let _ = writeln!(
            out,
            "- [{}] iter {} sample={} note={}\n    panic: {}",
            f.label,
            f.idx,
            f.sample_path.display(),
            f.note,
            f.detail
        );
    }
    if findings.len() > 10 {
        let _ = writeln!(out, "- ... and {} more", findings.len() - 10);
    }
    out
}

// ---------------------------------------------------------------------------
// Subprocess probe driver (phase 2) — the true 2s hard timeout
// ---------------------------------------------------------------------------

#[derive(Debug, PartialEq, Eq, Clone)]
pub enum ProbeVerdict {
    /// Exit 0: entry returned Ok.
    Ok,
    /// Exit 1: entry returned a directed error.
    Directed,
    /// Exit 101: the entry panicked inside the probe.
    Panic(String),
    /// Not done within the budget: killed — a hang.
    Hang,
    /// Could not spawn (broken harness, always a test failure).
    Spawn(String),
}

/// Drive `fuzz_probe <mode> <path>` with a hard kill timeout. The exit
/// contract lives in `fitshc-tests/src/bin/fuzz_probe.rs`.
pub fn probe(mode: &str, path: &Path, budget: Duration) -> ProbeVerdict {
    let mut child = match Command::new(env!("CARGO_BIN_EXE_fuzz_probe"))
        .arg(mode)
        .arg(path)
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
    {
        Ok(c) => c,
        Err(e) => return ProbeVerdict::Spawn(format!("spawn fuzz_probe: {e}")),
    };
    match wait_with_timeout(&mut child, budget) {
        WaitOutcome::Done(status) => {
            let mut err = String::new();
            if let Some(mut s) = child.stderr.take() {
                let _ = s.read_to_string(&mut err);
            }
            match status.code() {
                Some(0) => ProbeVerdict::Ok,
                Some(1) => ProbeVerdict::Directed,
                Some(101) => ProbeVerdict::Panic(err),
                Some(code) => ProbeVerdict::Panic(format!("exit {code}: {err}")),
                None => ProbeVerdict::Panic(format!("killed by signal: {err}")),
            }
        }
        WaitOutcome::TimedOut => {
            let _ = child.kill();
            let _ = child.wait();
            ProbeVerdict::Hang
        }
    }
}

enum WaitOutcome {
    Done(std::process::ExitStatus),
    TimedOut,
}

fn wait_with_timeout(child: &mut Child, budget: Duration) -> WaitOutcome {
    let start = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) => return WaitOutcome::Done(status),
            Ok(None) => {
                if start.elapsed() > budget {
                    return WaitOutcome::TimedOut;
                }
                thread::sleep(Duration::from_millis(20));
            }
            Err(_) => {
                // Polling error: kill and reap; if even the reap fails we
                // report a hang (loud, never silently swallowed).
                let _ = child.kill();
                return match child.wait() {
                    Ok(status) => WaitOutcome::Done(status),
                    Err(_) => WaitOutcome::TimedOut,
                };
            }
        }
    }
}

/// Deterministic shrinker (brief task D): try to delete lines, then tokens,
/// then characters, keeping the property each time. `prop` must return true
/// while the sample still reproduces.
pub fn shrink(mut prop: impl FnMut(&str) -> bool, src: &str) -> String {
    let mut cur = src.to_string();
    if !prop(&cur) {
        return cur;
    }
    // 1. line deletion (greedy, single pass repeats until stable)
    loop {
        let mut changed = false;
        let lines: Vec<&str> = cur.lines().collect();
        for skip in 0..lines.len() {
            let candidate = lines
                .iter()
                .enumerate()
                .filter(|(i, _)| *i != skip)
                .map(|(_, l)| *l)
                .collect::<Vec<_>>()
                .join("\n");
            if prop(&candidate) {
                cur = candidate;
                changed = true;
                break;
            }
        }
        if !changed {
            break;
        }
    }
    // 2. token deletion. Whitespace tokens are dropped up front: deleting
    // one and re-joining with " " would reproduce the same string, turning
    // `changed` into a zero-advance infinite loop (the exact failure shape
    // docs.loc/fsr/hang.md documents for scanners — here in our own
    // shrinker, caught by its self-test).
    loop {
        let mut changed = false;
        let toks: Vec<String> = lexish(&cur)
            .into_iter()
            .filter(|t| !t.chars().all(char::is_whitespace))
            .collect();
        for skip in 0..toks.len() {
            let candidate = toks
                .iter()
                .enumerate()
                .filter(|(i, _)| *i != skip)
                .map(|(_, t)| t.as_str())
                .collect::<Vec<_>>()
                .join(" ");
            if prop(&candidate) {
                cur = candidate;
                changed = true;
                break;
            }
        }
        if !changed {
            break;
        }
    }
    // 3. byte deletion (bounded rounds so pathological inputs stay cheap)
    for _ in 0..256 {
        let bytes: Vec<char> = cur.chars().collect();
        if bytes.is_empty() {
            break;
        }
        let mut changed = false;
        for skip in 0..bytes.len() {
            let candidate: String = bytes
                .iter()
                .enumerate()
                .filter(|(i, _)| *i != skip)
                .map(|(_, c)| c)
                .collect();
            if prop(&candidate) {
                cur = candidate;
                changed = true;
                break;
            }
        }
        if !changed {
            break;
        }
    }
    cur
}
