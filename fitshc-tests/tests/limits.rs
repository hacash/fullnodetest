//! HARDENING H11 lane — resource ceilings & big data (plan §H11), through
//! the REAL binary (`env!("CARGO_BIN_EXE_fitshc")`) against
//! `tests/fixtures/limits/` copied into self-deleting scratch dirs.
//!
//! Groups:
//!   A the five-rung ceiling matrix (`0 / 1 / exactly / +1 / huge`) for
//!     `--message-max` / `--blob-max` / `--dispatch-cap` / `--sandbox-gas`
//!     (plus the `call --gas-max` u8 ceiling parse faces)
//!   B scale: generated big sources (10k statements, 1000 consts, deep
//!     nesting, macro caps, container element budgets, 100-function files)
//!     — every case must COMPILE or answer a DIRECTED error; a panic or a
//!     hang past the watchdog is a defect
//!   D cache-key completeness: with the build inputs (source / kernel /
//!     header / bindings / flavor / guard) flipped one at a time, the
//!     artifact must change or the cache must miss (`--use-cache`
//!     resolution law: prebuilt artifacts win over sources BY DESIGN, so
//!     the kernel face pins the documented order, not a content hash)
//!
//! Budget law (plan §H11 item 3): a scale case may take up to 30s — the
//! 2s CLI watchdog applies to the argument/ceiling faces, scale faces get
//! the relaxed 30s watchdog (logged in docs.loc/hardening/h11.md). Peak
//! RSS was measured separately with /usr/bin/time -v (the budget table
//! lives in the lane log); every scale case here also asserts the 30s
//! wall-clock budget.

use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use vm::calc::sha256_bytes;

/// CONVENTIONS §2.9: a suspect entry point gets a 2s hard subprocess
/// timeout; a timeout is a defect, not a skip.
const TIMEOUT: Duration = Duration::from_secs(2);
/// PLAN §H11 item 3: scale faces are allowed 30s (and must stay under it).
const SCALE_TIMEOUT: Duration = Duration::from_secs(30);

// ---------------------------------------------------------------------------
// harness
// ---------------------------------------------------------------------------

/// Self-deleting temp dir (no tempfile dev-dependency).
struct Scratch(PathBuf);

impl Scratch {
    fn new(tag: &str) -> Scratch {
        let base = std::env::temp_dir().join(format!(
            "fitshc-limits-{tag}-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .expect("clock before epoch")
                .as_nanos()
        ));
        fs::create_dir_all(&base).expect("create scratch dir");
        Scratch(base)
    }

    fn path(&self) -> &Path {
        &self.0
    }

    /// Copy fixture files by name from `tests/fixtures/limits/`.
    fn stage(&self, names: &[&str]) {
        for n in names {
            let src = Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("tests/fixtures/limits")
                .join(n);
            let dst = self.0.join(n);
            fs::copy(&src, &dst).unwrap_or_else(|e| panic!("copy {}: {e}", src.display()));
        }
    }

    fn read(&self, rel: &str) -> Vec<u8> {
        fs::read(self.0.join(rel)).unwrap_or_else(|e| panic!("read {rel}: {e}"))
    }

    fn write(&self, rel: &str, text: &str) -> PathBuf {
        let p = self.0.join(rel);
        fs::write(&p, text).expect("write scratch source");
        p
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

struct Out {
    code: i32,
    stdout: String,
    stderr: String,
    timed_out: bool,
}

/// Run the real `fitshc` binary with a hard watchdog. Pipes are drained by
/// threads so a verbose child cannot deadlock on a full pipe.
fn run_to(dir: &Path, timeout: Duration, args: &[&str]) -> Out {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_fitshc"));
    cmd.current_dir(dir)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    for a in args {
        cmd.arg(a);
    }
    let mut child = cmd.spawn().expect("spawn the fitshc binary");

    let out_pipe = child.stdout.take();
    let err_pipe = child.stderr.take();
    fn drain_any<R: Read + Send + 'static>(pipe: Option<R>) -> String {
        let mut pipe = match pipe {
            Some(p) => p,
            None => return String::new(),
        };
        let mut bytes = Vec::new();
        let _ = pipe.read_to_end(&mut bytes);
        String::from_utf8_lossy(&bytes).into_owned()
    }
    let out_thread = std::thread::spawn(move || drain_any(out_pipe));
    let err_thread = std::thread::spawn(move || drain_any(err_pipe));

    let deadline = Instant::now() + timeout;
    let mut timed_out = false;
    let status = loop {
        match child.try_wait().expect("try_wait the fitshc child") {
            Some(st) => break Some(st),
            None if Instant::now() >= deadline => {
                timed_out = true;
                let _ = child.kill();
                break child.wait().ok();
            }
            None => std::thread::sleep(Duration::from_millis(10)),
        }
    };
    let stdout = out_thread.join().unwrap_or_default();
    let stderr = err_thread.join().unwrap_or_default();
    let code = status.and_then(|s| s.code()).unwrap_or(-1);
    Out {
        code,
        stdout,
        stderr,
        timed_out,
    }
}

fn run_in(dir: &Path, args: &[&str]) -> Out {
    run_to(dir, TIMEOUT, args)
}

/// No hang, no panic — the floor every case stands on.
fn assert_alive(out: &Out, ctx: &str) {
    assert!(
        !out.timed_out,
        "{ctx}: DEFECT — the child hung past its hard timeout \
         (stdout: {}, stderr: {})",
        out.stdout, out.stderr
    );
    assert!(
        !out.stderr.contains("panicked at"),
        "{ctx}: DEFECT — the child panicked:\n{}",
        out.stderr
    );
    assert!(
        !out.stderr.contains("RUST_BACKTRACE"),
        "{ctx}: DEFECT — a Rust backtrace leaked (unwrap/panic surface):\n{}",
        out.stderr
    );
}

/// A green run: exit 0, and the error channel stays silent.
fn expect_ok(out: &Out, ctx: &str) {
    assert_alive(out, ctx);
    assert_eq!(
        out.code, 0,
        "{ctx}: expected exit 0, got {}\n-- stdout --\n{}\n-- stderr --\n{}",
        out.code, out.stdout, out.stderr
    );
    assert!(
        !out.stderr.contains("fitshc: "),
        "{ctx}: a green run must not carry error diagnostics on stderr:\n{}",
        out.stderr
    );
}

/// A directed user/usage error: exit 1 with the uniform `fitshc: ` prefix,
/// and the named law appears on stderr.
fn expect_directed(out: &Out, needle: &str, ctx: &str) -> String {
    assert_alive(out, ctx);
    assert_eq!(
        out.code, 1,
        "{ctx}: expected the directed-error exit 1, got {}\n-- stdout --\n{}\n-- stderr --\n{}",
        out.code, out.stdout, out.stderr
    );
    assert!(
        out.stderr.contains("fitshc: "),
        "{ctx}: stderr must carry the uniform `fitshc: ` prefix:\n{}",
        out.stderr
    );
    assert!(
        out.stderr.contains(needle),
        "{ctx}: stderr must name the law ({needle}):\n{}",
        out.stderr
    );
    out.stderr.clone()
}

/// A guard FAULT during `fitshc test`: exit 1 (the trailing summary line on
/// stderr carries the `fitshc: ` prefix), and the guard's error-not-truncate
/// text rides the REPORT channel (stdout) — the h2 flag-matrix convention.
fn expect_guard_fault(out: &Out, needle: &str, ctx: &str) {
    assert_alive(out, ctx);
    assert_eq!(
        out.code, 1,
        "{ctx}: expected the guard-fault exit 1, got {}\n-- stdout --\n{}\n-- stderr --\n{}",
        out.code, out.stdout, out.stderr
    );
    assert!(
        out.stdout.contains(needle),
        "{ctx}: the report must name the guard law ({needle}):\n{}",
        out.stdout
    );
}

/// A `fitshc test` run against the staged guards fixture (h2 pattern: the
/// state file rides along explicitly).
fn run_test(dir: &Path, file: &str, extra: &[&str]) -> Out {
    let mut args = vec!["test", file, "--state", "state.json"];
    args.extend_from_slice(extra);
    run_in(dir, &args)
}

/// sha256 of a scratch file (the artifact-sensitivity witness).
fn sha_of(dir: &Path, rel: &str) -> String {
    hex(&sha256_bytes(
        &fs::read(dir.join(rel)).expect("read artifact"),
    ))
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// Build `<file>.fitsh` in the scratch dir, return the .code sha256 (the
/// artifact is named after the CONTRACT inside, which may differ from the
/// file stem).
fn build_code(dir: &Path, file: &str, artifact: &str, extra: &[&str]) -> String {
    let src = format!("{file}.fitsh");
    let mut args = vec!["build", src.as_str()];
    args.extend_from_slice(extra);
    let out = run_in(dir, &args);
    expect_ok(&out, &format!("build {file} {}", extra.join(" ")));
    sha_of(dir, &format!("target/release/{artifact}.code"))
}

// ===========================================================================
// A — the five-rung ceiling matrix (plan §H11 item 1)
// ===========================================================================

fn a_stage() -> Scratch {
    let scratch = Scratch::new("a");
    scratch.stage(&["guards.test.fitsh", "Doubler.fitsh", "state.json"]);
    scratch
}

/// `--message-max` × {0, 1, exactly, +1, huge}: cap 0 rejects even the 1B
/// message; cap 1 admits it (the exact rung); the 255B message sits
/// exactly at the u8 wire ceiling (cap 255 admits, cap 256 = +1 admits,
/// cap 254 rejects); the u64::MAX cap parses (`usize`) and behaves; junk
/// past u64::MAX is a directed parse error. Enforcement is always the
/// error-not-truncate guard text.
#[test]
fn a_message_max_five_rungs() {
    let scratch = a_stage();
    let dir = scratch.path();

    // 0 — everything over: even the 1-byte message.
    let out = run_test(
        dir,
        "guards.test.fitsh",
        &["--message-max", "0", "guards::msg_1b"],
    );
    expect_guard_fault(
        &out,
        "test.message size 1 exceeds the cap 0 (guard, not truncation)",
        "message-max 0 vs 1B",
    );

    // 1 — exactly at the 1B payload.
    let out = run_test(
        dir,
        "guards.test.fitsh",
        &["--message-max", "1", "--bless", "--prune", "guards::msg_1b"],
    );
    expect_ok(&out, "message-max exactly 1 admits the 1B message");

    // exactly (255) / +1 (256) / −1 (254) around the u8 wire ceiling.
    let out = run_test(
        dir,
        "guards.test.fitsh",
        &[
            "--message-max",
            "255",
            "--bless",
            "--prune",
            "guards::msg_255b",
        ],
    );
    expect_ok(&out, "message-max exactly 255 admits the 255B message");
    let out = run_test(
        dir,
        "guards.test.fitsh",
        &[
            "--message-max",
            "256",
            "--bless",
            "--prune",
            "guards::msg_255b",
        ],
    );
    expect_ok(&out, "message-max +1 (256) admits the 255B message");
    let out = run_test(
        dir,
        "guards.test.fitsh",
        &["--message-max", "254", "guards::msg_255b"],
    );
    expect_guard_fault(
        &out,
        "size 255 exceeds the cap 254 (guard, not truncation)",
        "message-max 254 vs 255B",
    );

    // huge — u64::MAX parses into the usize cap and behaves.
    let out = run_test(
        dir,
        "guards.test.fitsh",
        &[
            "--message-max",
            "18446744073709551615",
            "--bless",
            "--prune",
            "guards::msg_1b",
        ],
    );
    expect_ok(&out, "message-max u64::MAX parses and admits");
    // past u64::MAX — directed parse error, not a wrap.
    let out = run_test(
        dir,
        "guards.test.fitsh",
        &["--message-max", "18446744073709551616"],
    );
    expect_directed(
        &out,
        "missing/invalid value for --message-max",
        "message-max past u64::MAX",
    );
}

/// `--blob-max` × {0, 1..=15, exactly, +1, huge} on the 16B blob fixture.
#[test]
fn a_blob_max_five_rungs() {
    let scratch = a_stage();
    let dir = scratch.path();

    // 0.
    let out = run_test(
        dir,
        "guards.test.fitsh",
        &["--blob-max", "0", "guards::blob_16b"],
    );
    expect_guard_fault(
        &out,
        "test.blob size 16 exceeds the cap 0 (guard, not truncation)",
        "blob-max 0 vs 16B",
    );
    // −1.
    let out = run_test(
        dir,
        "guards.test.fitsh",
        &["--blob-max", "15", "guards::blob_16b"],
    );
    expect_guard_fault(
        &out,
        "size 16 exceeds the cap 15 (guard, not truncation)",
        "blob-max 15 vs 16B",
    );
    // exactly / +1.
    let out = run_test(
        dir,
        "guards.test.fitsh",
        &["--blob-max", "16", "--bless", "--prune", "guards::blob_16b"],
    );
    expect_ok(&out, "blob-max exactly 16 admits the 16B blob");
    let out = run_test(
        dir,
        "guards.test.fitsh",
        &["--blob-max", "17", "--bless", "--prune", "guards::blob_16b"],
    );
    expect_ok(&out, "blob-max +1 (17) admits the 16B blob");
    // 1 — the smallest non-zero cap still admits nothing over 1B; the 16B
    // blob is over (the 1B *message* root is the payload that fits).
    let out = run_test(
        dir,
        "guards.test.fitsh",
        &["--blob-max", "1", "guards::blob_16b"],
    );
    expect_guard_fault(
        &out,
        "test.blob size 16 exceeds the cap 1 (guard, not truncation)",
        "blob-max 1 vs 16B",
    );
    // huge — u64::MAX parses; past it is a directed parse error.
    let out = run_test(
        dir,
        "guards.test.fitsh",
        &[
            "--blob-max",
            "18446744073709551615",
            "--bless",
            "--prune",
            "guards::blob_16b",
        ],
    );
    expect_ok(&out, "blob-max u64::MAX parses and admits");
    let out = run_test(
        dir,
        "guards.test.fitsh",
        &["--blob-max", "18446744073709551616"],
    );
    expect_directed(
        &out,
        "missing/invalid value for --blob-max",
        "blob-max past u64::MAX",
    );
}

/// `--dispatch-cap` × {0, 1, exactly, +1, huge} on the exactly-3-dispatch
/// root (test.by + test.gas + the main submit): caps below 3 fail naming
/// the crossed count, 3 and 4 admit, u64::MAX admits.
#[test]
fn a_dispatch_cap_five_rungs() {
    let scratch = a_stage();
    let dir = scratch.path();

    for (cap, want) in [
        (
            "0",
            "orchestration dispatch cap exceeded (1 > 0; guard, not truncation)",
        ),
        (
            "1",
            "orchestration dispatch cap exceeded (2 > 1; guard, not truncation)",
        ),
        (
            "2",
            "orchestration dispatch cap exceeded (3 > 2; guard, not truncation)",
        ),
    ] {
        let out = run_test(
            dir,
            "guards.test.fitsh",
            &["--dispatch-cap", cap, "guards::cap_3"],
        );
        expect_guard_fault(&out, want, &format!("dispatch-cap {cap} vs 3 dispatches"));
    }

    // exactly / +1.
    let out = run_test(
        dir,
        "guards.test.fitsh",
        &["--dispatch-cap", "3", "--bless", "--prune", "guards::cap_3"],
    );
    expect_ok(&out, "dispatch-cap exactly 3 admits the 3-dispatch root");
    let out = run_test(
        dir,
        "guards.test.fitsh",
        &["--dispatch-cap", "4", "--bless", "--prune", "guards::cap_3"],
    );
    expect_ok(&out, "dispatch-cap +1 (4) admits the 3-dispatch root");

    // huge — u64::MAX parses and behaves; past it is a parse error.
    let out = run_test(
        dir,
        "guards.test.fitsh",
        &[
            "--dispatch-cap",
            "18446744073709551615",
            "--bless",
            "--prune",
            "guards::cap_3",
        ],
    );
    expect_ok(&out, "dispatch-cap u64::MAX parses and admits");
    let out = run_test(
        dir,
        "guards.test.fitsh",
        &["--dispatch-cap", "18446744073709551616"],
    );
    expect_directed(
        &out,
        "missing/invalid value for --dispatch-cap",
        "dispatch-cap past u64::MAX",
    );
}

/// `--sandbox-gas` × {0, 1, mid, i64::MAX, past-i64}: the budget governs
/// the orchestration instruction loop; 0 and 1 exhaust the pure
/// orchestration root with the directed guard text, a mid budget admits,
/// i64::MAX admits, anything past i64::MAX is a directed parse error (the
/// bare-cast wrap regression face).
#[test]
fn a_sandbox_gas_five_rungs() {
    let scratch = a_stage();
    let dir = scratch.path();

    for gas in ["0", "1"] {
        let out = run_test(
            dir,
            "guards.test.fitsh",
            &["--sandbox-gas", gas, "guards::orch_only"],
        );
        expect_guard_fault(
            &out,
            &format!("sandbox budget exhausted (guard: {gas})"),
            &format!("sandbox-gas {gas} vs orch_only"),
        );
    }

    // mid / i64::MAX admit.
    let out = run_test(
        dir,
        "guards.test.fitsh",
        &[
            "--sandbox-gas",
            "1000000",
            "--bless",
            "--prune",
            "guards::orch_only",
        ],
    );
    expect_ok(&out, "sandbox-gas 1e6 admits the orch root");
    let out = run_test(
        dir,
        "guards.test.fitsh",
        &[
            "--sandbox-gas",
            "9223372036854775807",
            "--bless",
            "--prune",
            "guards::orch_only",
        ],
    );
    expect_ok(&out, "sandbox-gas i64::MAX admits the orch root");

    // past i64::MAX: directed rejection at the parse surface.
    for bad in ["9223372036854775808", "18446744073709551615"] {
        let out = run_test(dir, "guards.test.fitsh", &["--sandbox-gas", bad]);
        expect_directed(
            &out,
            "exceeds the i64 gas budget",
            &format!("sandbox-gas {bad}"),
        );
    }
}

/// `call --gas-max` — the u8 gas ceiling (0..=99): 100 and junk are
/// directed parse errors naming the range; 0 and 99 parse and move on to
/// target resolution (usage error here — no target — never a crash).
#[test]
fn a_gas_max_call_ceiling() {
    let scr = Scratch::new("a-gasmax");
    let dir = scr.path();

    let out = run_in(dir, &["call", "--gas-max", "100"]);
    expect_directed(&out, "--gas-max expects 0..=99", "gas-max 100");
    let out = run_in(dir, &["call", "--gas-max", "junk"]);
    expect_directed(&out, "--gas-max expects 0..=99, got 'junk'", "gas-max junk");

    // Boundary values parse; the run then fails target resolution (also
    // directed) — the parse face is what this rung pins.
    for ok in ["0", "99"] {
        let out = run_in(dir, &["call", "--gas-max", ok]);
        expect_directed(&out, "usage: fitshc call", &format!("gas-max {ok} parses"));
    }
}

// ===========================================================================
// B — scale & big data (plan §H11 item 2)
// ===========================================================================

/// Every scale face rides the relaxed 30s watchdog and asserts the budget.
fn run_scale(dir: &Path, args: &[&str]) -> (Out, Duration) {
    let start = Instant::now();
    let out = run_to(dir, SCALE_TIMEOUT, args);
    (out, start.elapsed())
}

/// The generated-source generator: N `x = x + i` statements in one
/// function of a solo contract (PLAN §H11 item 2: 10k statements).
fn gen_statements(dir: &Path, name: &str, n: usize) {
    let mut src = String::from("pragma fitsh 1.0.0\ncontract Scale {\n");
    src.push_str("    function external ping(a: u64) -> u64 {\n        var x = a\n");
    for i in 0..n {
        src.push_str(&format!("        x = x + {i}\n"));
    }
    src.push_str("        return x\n    }\n}\n");
    scratch_write(dir, name, &src);
}

fn scratch_write(dir: &Path, name: &str, text: &str) {
    fs::write(dir.join(name), text).expect("write generated source");
}

/// 1000 statements compile green within the budget (the smaller leg of the
/// statement scale face).
#[test]
fn b_scale_statements_thousand_green() {
    let scr = Scratch::new("b-stmts1k");
    let dir = scr.path();
    gen_statements(dir, "Scale.fitsh", 1000);
    let (out, elapsed) = run_scale(dir, &["build", "Scale.fitsh"]);
    expect_ok(&out, "1000 statements compile");
    assert!(
        elapsed < SCALE_TIMEOUT,
        "budget: 1000 statements took {elapsed:?} (limit 30s)"
    );
}

/// 10k statements in ONE function: the compiled body crosses the u16::MAX
/// code-segment ceiling and the compiler answers the directed CodeTooLong
/// verifier error (exit 1, `fitshc: ` prefix) — never a panic, never a
/// hang, within the 30s budget. DEF-h11-2 FIXED (hard-b5): the message used
/// to be the bare `CodeTooLong(12): ` internal-code leak; it now carries
/// the human copy (sizes + ceiling + the fix hint) and the owning function
/// name — both pinned here.
#[test]
fn b_scale_statements_ten_k_directed_codelong() {
    let scr = Scratch::new("b-stmts10k");
    let dir = scr.path();
    gen_statements(dir, "Scale.fitsh", 10000);
    let (out, elapsed) = run_scale(dir, &["build", "Scale.fitsh"]);
    let err = expect_directed(
        &out,
        "CodeTooLong",
        "10k statements vs the u16 code ceiling",
    );
    assert!(
        err.contains("code segment ceiling"),
        "DEF-h11-2: the over-ceiling error must carry the human copy \
         (sizes + ceiling), not the bare internal code:\n{err}"
    );
    assert!(
        err.contains("function 'ping'"),
        "DEF-h11-2: the over-ceiling error must name the owning function:\n{err}"
    );
    assert!(
        elapsed < SCALE_TIMEOUT,
        "budget: 10k statements took {elapsed:?} (limit 30s)"
    );
}

/// 1000 consts in one contract compile green within the budget.
#[test]
fn b_scale_thousand_consts_green() {
    let scr = Scratch::new("b-consts");
    let dir = scr.path();
    let mut src = String::from("pragma fitsh 1.0.0\ncontract Consts {\n");
    for i in 0..1000 {
        src.push_str(&format!("    const K{i}: u64 = {i}\n"));
    }
    src.push_str("    function external ping(a: u64) -> u64 { return a }\n}\n");
    scratch_write(dir, "Consts.fitsh", &src);
    let (out, elapsed) = run_scale(dir, &["build", "Consts.fitsh"]);
    expect_ok(&out, "1000 consts compile");
    assert!(
        elapsed < SCALE_TIMEOUT,
        "budget: 1000 consts took {elapsed:?} (limit 30s)"
    );
}

/// Deep nesting: 256 paren levels compile green (DEF-h11-1 FIXED in
/// hard-b5: the parser now carries an explicit depth cap — 512 levels stay
/// on the green side, see `b_scale_parse_depth_cap`; 256 stays well inside
/// it), plus the REAL syntax caps that DO exist: the 32-deep
/// recursive-macro cap and the 256-total-expansion cap (300 invocations
/// answer the directed limit, 200 compile green).
#[test]
fn b_scale_nesting_and_macro_caps() {
    let scr = Scratch::new("b-nest");
    let dir = scr.path();

    // 256 paren levels — green.
    let expr = format!("{}a{}", "(".repeat(256), ")".repeat(256));
    scratch_write(
        dir,
        "Deep.fitsh",
        &format!(
            "pragma fitsh 1.0.0\ncontract Deep {{\n    function external \
             ping(a: u64) -> u64 {{\n        return {expr}\n    }}\n}}\n"
        ),
    );
    let (out, elapsed) = run_scale(dir, &["build", "Deep.fitsh"]);
    expect_ok(&out, "256 paren levels compile");
    assert!(elapsed < SCALE_TIMEOUT, "budget: parens took {elapsed:?}");

    // Recursive macro: the expansion CHAIN cap (32) answers directed.
    scratch_write(
        dir,
        "MacroRec.fitsh",
        "pragma fitsh 1.0.0\ncontract MacroRec {\n    define loop() { macro loop() }\n    \
         function external ping(a: u64) -> u64 {\n        macro loop()\n        return a\n    \
         }\n}\n",
    );
    let out = run_in(dir, &["build", "MacroRec.fitsh"]);
    expect_directed(
        &out,
        "macro expansion depth limit exceeded (32",
        "recursive macro depth cap",
    );

    // Total-expansion cap: 300 invocations over the 256 cap → directed.
    let calls: String = (0..300)
        .map(|_| "        macro m()\n".to_string())
        .collect();
    scratch_write(
        dir,
        "Macro300.fitsh",
        &format!(
            "pragma fitsh 1.0.0\ncontract Macro300 {{\n    define m() {{ var t0 = 1 }}\n    \
             function external ping(a: u64) -> u64 {{\n        var x = a\n{calls}        \
             return x\n    }}\n}}\n"
        ),
    );
    let out = run_in(dir, &["build", "Macro300.fitsh"]);
    expect_directed(
        &out,
        "macro expansion limit exceeded (possible recursion)",
        "300 macro invocations vs the 256 cap",
    );

    // 200 invocations — under the cap — compile green.
    let calls: String = (0..200)
        .map(|_| "        macro m()\n".to_string())
        .collect();
    scratch_write(
        dir,
        "Macro200.fitsh",
        &format!(
            "pragma fitsh 1.0.0\ncontract Macro200 {{\n    define m() {{ var t0 = 1 }}\n    \
             function external ping(a: u64) -> u64 {{\n        var x = a\n{calls}        \
             return x\n    }}\n}}\n"
        ),
    );
    let out = run_in(dir, &["build", "Macro200.fitsh"]);
    expect_ok(&out, "200 macro invocations compile");
}

/// DEF-h11-1 (FIXED in hard-b5) — the parser depth cap. Before the fix the
/// recursive-descent parser had no recursion budget: ~540 nested `(` levels
/// killed the process with SIGABRT (stack overflow — an uncatchable abort,
/// measured bisection on the pre-fix build: 520 ok / 540 abort; the h11
/// lane log recorded 512 ok / 768 abort). The law pinned here:
/// - 512 nested paren levels (the empirically green leg) still compile;
/// - 768 levels answer the LOCATED directed error naming the cap — same
///   process, exit 1, `fitshc: ` prefix — never a crash.
#[test]
fn b_scale_parse_depth_cap() {
    let scr = Scratch::new("b-depth-cap");
    let dir = scr.path();

    // 512 levels — the green side of the cap.
    let expr = format!("{}a{}", "(".repeat(512), ")".repeat(512));
    scratch_write(
        dir,
        "Depth512.fitsh",
        &format!(
            "pragma fitsh 1.0.0\ncontract Deep {{\n    function external \
             ping(a: u64) -> u64 {{\n        return {expr}\n    }}\n}}\n"
        ),
    );
    let out = run_in(dir, &["build", "Depth512.fitsh"]);
    expect_ok(&out, "512 paren levels compile (green side of the cap)");

    // 768 levels — the pre-fix SIGABRT face, now a directed error.
    let expr = format!("{}a{}", "(".repeat(768), ")".repeat(768));
    scratch_write(
        dir,
        "Depth768.fitsh",
        &format!(
            "pragma fitsh 1.0.0\ncontract Deep {{\n    function external \
             ping(a: u64) -> u64 {{\n        return {expr}\n    }}\n}}\n"
        ),
    );
    let out = run_in(dir, &["build", "Depth768.fitsh"]);
    let err = expect_directed(
        &out,
        "parser depth cap of 520",
        "768 paren levels vs the parser depth cap",
    );
    assert!(
        err.contains("Depth768.fitsh:"),
        "the depth-cap error must carry the file:line:col location prefix:\n{err}"
    );
}

/// The container element budget on the KERNEL track (the REAL constant:
/// LIST_BLOCK_MAX = 1024B — 128 × u64 / 64 × u128): exactly-at compiles,
/// +1 answers the directed kernel-subset error with the canned budget
/// text.
#[test]
fn b_scale_container_element_budget() {
    let scr = Scratch::new("b-container");
    let dir = scr.path();

    let kernel_list = |name: &str, n: usize, suffix: &str| {
        let elems: Vec<String> = (0..n).map(|i| format!("{i}{suffix}")).collect();
        scratch_write(
            dir,
            &format!("{name}.fitsh"),
            &format!(
                "pragma fitsh 1.0.0\ncontract {name} {{\n    function rv64im \
                 hash(data: bytes) -> bytes {{\n        var l = [{}]\n        return data\n    \
                 }}\n    function external ping(x: bytes) -> bytes {{ return x }}\n}}\n",
                elems.join(", ")
            ),
        );
    };

    // u64: 128 × 8B = 1024B exactly → green.
    kernel_list("K128", 128, "u64");
    let out = run_in(dir, &["build", "K128.fitsh"]);
    expect_ok(&out, "128 u64 elements compile (1024B block exactly)");

    // u64 +1: 129 × 8B = 1032B > 1024B → directed.
    kernel_list("K129", 129, "u64");
    let out = run_in(dir, &["build", "K129.fitsh"]);
    expect_directed(
        &out,
        "escapes the supported list shapes",
        "129 u64 elements over the block budget",
    );

    // u128: 64 × 16B = 1024B exactly → green; 65 → directed.
    kernel_list("K64x", 64, "u128");
    let out = run_in(dir, &["build", "K64x.fitsh"]);
    expect_ok(&out, "64 u128 elements compile (1024B block exactly)");
    kernel_list("K65x", 65, "u128");
    let out = run_in(dir, &["build", "K65x.fitsh"]);
    expect_directed(
        &out,
        "escapes the supported list shapes",
        "65 u128 elements over the block budget",
    );

    // The CONTRACT track has no such block budget: a 130-element list
    // compiles green there (the budget is a kernel-subset law).
    let elems: Vec<String> = (0..130).map(|i| format!("{i}u64")).collect();
    scratch_write(
        dir,
        "Contract130.fitsh",
        &format!(
            "pragma fitsh 1.0.0\ncontract Contract130 {{\n    function external \
             ping(a: u64) -> u64 {{\n        var l = [{}]\n        return a\n    }}\n}}\n",
            elems.join(", ")
        ),
    );
    let out = run_in(dir, &["build", "Contract130.fitsh"]);
    expect_ok(&out, "130-element list compiles on the contract track");
}

/// A single file with 100 functions compiles green within the budget.
#[test]
fn b_scale_multi_function_file_green() {
    let scr = Scratch::new("b-multifn");
    let dir = scr.path();
    let mut src = String::from("pragma fitsh 1.0.0\ncontract Many {\n");
    for i in 0..100 {
        src.push_str(&format!(
            "    function external f{i}(a: u64) -> u64 {{ return a + {i} }}\n"
        ));
    }
    src.push_str("}\n");
    scratch_write(dir, "Many.fitsh", &src);
    let (out, elapsed) = run_scale(dir, &["build", "Many.fitsh"]);
    expect_ok(&out, "100-function file compiles");
    assert!(
        elapsed < SCALE_TIMEOUT,
        "budget: 100 functions took {elapsed:?} (limit 30s)"
    );
}

// ===========================================================================
// D — cache-key completeness (plan §H11 item 4)
// ===========================================================================

/// SOURCE flip: the contract bytecode is recompiled from source on every
/// build — an edited body must change the .code bytes (the prebuilt
/// .hcf1/.elf can never shadow the CONTRACT source).
#[test]
fn d_cache_source_flip_changes_artifact() {
    let scr = Scratch::new("d-src");
    let dir = scr.path();
    scr.stage(&["bindingunit.fitsh"]);
    let base = build_code(dir, "bindingunit", "BindingUnit", &[]);

    let src = fs::read_to_string(dir.join("bindingunit.fitsh")).expect("read staged source");
    let flipped = src.replace("a + MAGIC", "a + MAGIC + 1");
    assert_ne!(flipped, src, "the flip must change the text");
    fs::write(dir.join("bindingunit.fitsh"), flipped).expect("flip source");
    let flipped_hash = build_code(dir, "bindingunit", "BindingUnit", &[]);
    assert_ne!(
        base, flipped_hash,
        "DEFECT — a source flip did not change the artifact (cache key misses the source)"
    );
}

/// BINDINGS flip (`--const NAME=VAL`): a different binding must produce a
/// different artifact.
#[test]
fn d_cache_const_binding_flip_changes_artifact() {
    let scr = Scratch::new("d-const");
    let dir = scr.path();
    scr.stage(&["bindingunit.fitsh"]);
    let base = build_code(dir, "bindingunit", "BindingUnit", &[]);
    let flipped = build_code(dir, "bindingunit", "BindingUnit", &["--const", "MAGIC=8"]);
    assert_ne!(
        base, flipped,
        "DEFECT — a --const flip did not change the artifact (cache key misses bindings)"
    );
}

/// FLAVOR flip (`--debug`): the debug flavor keeps debug code — different
/// bytes, written under the flavor-separated target dir.
#[test]
fn d_cache_flavor_flip_changes_artifact() {
    let scr = Scratch::new("d-flavor");
    let dir = scr.path();
    // An assert-carrying body: the trivial bodies compile byte-identical
    // across flavors; asserts carry debug-facing code.
    scratch_write(
        dir,
        "Asserting.fitsh",
        "pragma fitsh 1.0.0\ncontract Asserting {\n    function external ping(a: u64, b: u64) \
         -> u64 {\n        assert b > 0\n        var d = a / b\n        return d\n    }\n}\n",
    );
    let release = build_code(dir, "Asserting", "Asserting", &[]);
    let out = run_in(dir, &["build", "Asserting.fitsh", "--debug"]);
    expect_ok(&out, "debug-flavor build");
    let debug = sha_of(dir, "target/debug/Asserting.code");
    assert_ne!(
        release, debug,
        "DEFECT — the flavor flip did not change the artifact (cache key misses the flavor)"
    );
}

/// GUARD flip (`--guard-level`): L0 vs the L2 default must emit different
/// guard bytes around the `as Struct` boundary decode.
#[test]
fn d_cache_guard_level_flip_changes_artifact() {
    let scr = Scratch::new("d-guard");
    let dir = scr.path();
    scr.stage(&["structcast.fitsh"]);
    let base = build_code(dir, "structcast", "StructCast", &[]);
    let l0 = build_code(dir, "structcast", "StructCast", &["--guard-level", "0"]);
    assert_ne!(
        base, l0,
        "DEFECT — a --guard-level flip did not change the artifact (cache key misses the guard)"
    );
}

/// HEADER flip: under the opt-in `--header-check` the sibling
/// `<Name>.fitsh` header is a build input — editing the header's
/// signature must flip the verdict (green → directed); without the flag
/// the same flip is ignored (the opt-in law).
#[test]
fn d_cache_header_flip_rejects_under_header_check() {
    let scr = Scratch::new("d-header");
    let dir = scr.path();
    scr.stage(&["caller.fitsh", "Other.fitsh"]);

    let out = run_in(dir, &["build", "caller.fitsh", "--header-check"]);
    expect_ok(&out, "matching header builds green");

    // Flip the header's signature: the cross-contract check must reject.
    let header = fs::read_to_string(dir.join("Other.fitsh")).expect("read header");
    let flipped = header.replace(
        "function balance(a: u64)",
        "function balance(a: u64, z: u64)",
    );
    assert_ne!(flipped, header, "the header flip must change the text");
    fs::write(dir.join("Other.fitsh"), flipped).expect("flip header");

    let out = run_in(dir, &["build", "caller.fitsh", "--header-check"]);
    expect_directed(
        &out,
        "declares 2 parameter(s) but is called with 1",
        "flipped header under --header-check",
    );

    // Opt-in law: without the flag the same flip is ignored (green).
    let out = run_in(dir, &["build", "caller.fitsh"]);
    expect_ok(&out, "without --header-check the flipped header is ignored");
}

/// KERNEL flip under `--use-cache`: the documented resolution law is the
/// cache — prebuilt `<name>.hcf1` jumps ahead of every source form
/// (artifact-locked BY DESIGN, not content-keyed: the lane log records
/// the documented key gap). The faces pinned here: the default order
/// compiles the fitsh body fresh; `--use-cache` serves the prebuilt
/// container; deleting the artifact is a cache MISS and falls back to the
/// (editable) source.
#[test]
fn d_cache_kernel_prebuilt_serves_and_miss_recompiles() {
    let scr = Scratch::new("d-kernel");
    let dir = scr.path();
    scr.stage(&["kernelbody.fitsh"]);

    // Default order: sources win — the fitsh body compiles fresh.
    let out = run_in(dir, &["build", "kernelbody.fitsh"]);
    expect_ok(&out, "default build compiles the body kernel");
    assert!(
        out.stdout.contains("built from kernelbody.fitsh"),
        "default must serve the fitsh body: {}",
        out.stdout
    );

    // Pack the body kernel into a prebuilt container (no toolchain).
    let out = run_in(dir, &["image", "kernelbody.fitsh", "-o", "hash.hcf1"]);
    expect_ok(&out, "pack the prebuilt container");

    // `--use-cache`: the prebuilt artifact wins over the body (the law).
    let out = run_in(dir, &["build", "kernelbody.fitsh", "--use-cache"]);
    expect_ok(&out, "use-cache serves the prebuilt container");
    assert!(
        out.stdout.contains("built from hash.hcf1"),
        "--use-cache must jump the prebuilt ahead of the body: {}",
        out.stdout
    );

    // Cache MISS: deleting the artifact falls back to the source compile.
    fs::remove_file(dir.join("hash.hcf1")).expect("delete the prebuilt");
    let out = run_in(dir, &["build", "kernelbody.fitsh", "--use-cache"]);
    expect_ok(&out, "use-cache with no artifact misses to the source");
    assert!(
        out.stdout.contains("built from kernelbody.fitsh"),
        "the miss must recompile from the body: {}",
        out.stdout
    );
}
