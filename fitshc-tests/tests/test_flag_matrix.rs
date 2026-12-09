//! hard-h2 (FITSHC-HARDENING plan §H2) — the `fitshc test` FLAG MATRIX.
//! 19 flags × key combinations, each with positive, negative and boundary
//! faces, driving the REAL binary (`env!("CARGO_BIN_EXE_fitshc")`) against
//! `tests/fixtures/test-flags/` copied into self-deleting scratch dirs.
//! No repo file is ever written (bless only ever touches scratch locks).
//!
//! Groups (plan §H2 items 1–10):
//!   A `--guard-level` L0..L3 ladder × function kinds + verdict invariance
//!   B `--bless` / `--locked` / `--prune` three-state matrix
//!   C `--json` / `--junit` contract
//!   D `--blob-max` / `--dispatch-cap` / `--message-max` boundary ±1
//!   E `--sandbox-gas` + the gas buckets
//!   F `--require-as-assert` / `--assert-as-require-line` combos
//!   G `--state` semantics (schema / unknown keys / anchors / consistency)
//!   H `--const` / `--addr` resolution priority chain
//!   I `--verbose` output stability
//!   J selectors

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::Value;

fn fixtures_src() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/test-flags")
}

/// Self-deleting scratch dir (no tempfile dev-dependency).
struct Scratch(PathBuf);

impl Scratch {
    fn new(tag: &str) -> Scratch {
        let base = std::env::temp_dir().join(format!(
            "fitshc-flag-matrix-{tag}-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .expect("clock before epoch")
                .as_nanos()
        ));
        fs::create_dir_all(&base).expect("create scratch dir");
        Scratch(base)
    }

    /// Copy fixture files by name into the scratch dir.
    fn stage(&self, names: &[&str]) {
        for n in names {
            let src = fixtures_src().join(n);
            let dst = self.0.join(n);
            if let Some(parent) = dst.parent() {
                fs::create_dir_all(parent).expect("create parent");
            }
            fs::copy(&src, &dst).unwrap_or_else(|e| panic!("copy {}: {e}", src.display()));
        }
    }

    /// Stage the whole pack directory (recursive).
    fn stage_pack(&self) {
        let src = fixtures_src().join("pack");
        for entry in fs::read_dir(&src).unwrap() {
            let f = entry.unwrap().path();
            let dst = self.0.join("pack").join(f.file_name().unwrap());
            if let Some(parent) = dst.parent() {
                fs::create_dir_all(parent).expect("create pack dir");
            }
            fs::copy(&f, &dst).unwrap();
        }
    }

    fn path(&self) -> &Path {
        &self.0
    }

    fn write(&self, name: &str, text: &str) {
        fs::write(self.0.join(name), text).expect("write scratch file");
    }

    fn read(&self, name: &str) -> String {
        fs::read_to_string(self.0.join(name)).expect("read scratch file")
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[derive(Debug)]
struct Out {
    code: i32,
    stdout: String,
    stderr: String,
}

fn run_in(dir: &Path, args: &[&str]) -> Out {
    let out = Command::new(env!("CARGO_BIN_EXE_fitshc"))
        .args(args)
        .current_dir(dir)
        .output()
        .expect("spawn the fitshc binary");
    Out {
        code: out.status.code().unwrap_or(-1),
        stdout: String::from_utf8_lossy(&out.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
    }
}

/// `fitshc test <file> --state state.json [extra]` from the scratch dir.
fn run_test(dir: &Path, file: &str, extra: &[&str]) -> Out {
    let mut args = vec!["test", file, "--state", "state.json"];
    args.extend_from_slice(extra);
    run_in(dir, &args)
}

fn json_stdout(out: &Out, ctx: &str) -> Value {
    serde_json::from_str(out.stdout.trim())
        .unwrap_or_else(|e| panic!("{ctx}: stdout is one JSON document: {e}\n{}", out.stdout))
}

/// The directed error shape: exit 1, the law named on stderr (an arg-parse
/// error is one `fitshc: …` line; a file-level error prints bare and the
/// trailing run-summary line carries the `fitshc: ` prefix).
fn expect_directed_err(out: &Out, needle: &str, ctx: &str) {
    assert_eq!(out.code, 1, "{ctx}: expected exit 1: {out:?}");
    assert!(
        out.stderr.contains("fitshc: "),
        "{ctx}: stderr must carry the uniform prefix: {:?}",
        out.stderr
    );
    assert!(
        out.stderr.contains(needle),
        "{ctx}: stderr must name the law ({needle}): {:?}",
        out.stderr
    );
}

/// Strip the two plain-mode timing faces so two runs of the same input are
/// comparable byte for byte: the per-root `(Nms)` suffix and the `finished
/// in N.NNNs` total (F8.2 wall-clock — deliberately NOT part of the report
/// contract).
fn strip_plain_timings(text: &str) -> String {
    let mut out = String::new();
    for line in text.lines() {
        let line = if let Some(idx) = line.find(" ... ") {
            let head = &line[..idx];
            let tail = &line[idx..];
            match tail.rfind(" (") {
                Some(p) if tail.ends_with("ms)") => format!("{head}{} (Nms)", &tail[..p]),
                _ => line.to_string(),
            }
        } else if line.starts_with("finished in ") {
            "finished in Ns".to_string()
        } else {
            line.to_string()
        };
        out.push_str(&line);
        out.push('\n');
    }
    out
}

// ===========================================================================
// A — `--guard-level L0..L3` × function kinds: byte ladder + verdict law
// ===========================================================================

/// The guard-level flag accepts both spellings and rejects junk with the
/// directed text (parse surface, shared with build/verify).
#[test]
fn a_guard_level_flag_parse_surface() {
    let scratch = Scratch::new("a-parse");
    scratch.stage(&["guarded.test.fitsh", "Guarded.fitsh", "state.json"]);
    for bad in ["L9", "4", "nope", ""] {
        let out = run_test(
            scratch.path(),
            "guarded.test.fitsh",
            &["--guard-level", bad],
        );
        expect_directed_err(
            &out,
            "--guard-level expects 0-3 or L0-L3",
            &format!("--guard-level {bad:?}"),
        );
    }
    let out = run_test(scratch.path(), "guarded.test.fitsh", &["--guard-level"]);
    expect_directed_err(&out, "missing value for --guard-level", "no value");
    // Lowercase and digit spellings parse (the run itself proves it: the
    // lock header pins the level). The selected roots are the two
    // level-invariant greens, so the scoped bless is exit 0 at any level.
    for (raw, name) in [("l1", "L1"), ("2", "L2")] {
        let out = run_test(
            scratch.path(),
            "guarded.test.fitsh",
            &[
                "--guard-level",
                raw,
                "--bless",
                "--prune",
                "guarded::as_good",
                "guarded::splice_face",
            ],
        );
        assert_eq!(out.code, 0, "{raw}: {out:?}");
        let lock = scratch.read("guarded.test.fitsh.lock");
        assert!(
            lock.contains(&format!("guard {name}")),
            "{raw}: lock header must pin guard {name}:\n{lock}"
        );
    }
}

/// The byte ladder (plan §H2 item 1): the same contract built at L0..L3 has
/// strictly increasing artifact sizes — L0 is the zero-guard tier, L3 the
/// full-insurance tier — across the four function kinds the fixture carries
/// (framed external with `as Struct`, plain instance-internal with a struct
/// param, the `as` caller, the inline splice carrier).
#[test]
fn a_guard_level_byte_ladder_across_function_kinds() {
    let scratch = Scratch::new("a-ladder");
    scratch.stage(&["Guarded.fitsh"]);
    let dir = scratch.path();
    let mut sizes = Vec::new();
    for lvl in 0..4 {
        let out = run_in(
            dir,
            &[
                "build",
                "Guarded.fitsh",
                "--guard-level",
                &format!("L{lvl}"),
                "--target",
                &format!("t{lvl}"),
            ],
        );
        assert_eq!(out.code, 0, "build L{lvl}: {:?}", out.stderr);
        let code =
            fs::read(dir.join(format!("t{lvl}/release/Guarded.code"))).expect("build artifact");
        sizes.push(code.len());
    }
    assert!(
        sizes[0] < sizes[1],
        "L0 is the zero-guard tier: L0 bytes {:?} must be fewest",
        sizes
    );
    assert!(sizes[1] < sizes[2], "L1 skeleton adds bytes: {:?}", sizes);
    assert!(
        sizes[2] < sizes[3],
        "L3 internal boundary adds bytes: {:?}",
        sizes
    );
}

/// Verdict invariance (plan §H2 item 1): the same run file's pass/fail
/// verdicts are identical at all four levels EXCEPT the one recorded
/// per-level split (as_bool05: 0x05 is a non-canonical bool — accepted as
/// true at L0/L1, rejected by canonicalization at L2/L3). The splice face
/// (inline) stays green everywhere; the control root stays green
/// everywhere. The lock header pins the level that produced each entry.
#[test]
fn a_guard_level_verdicts_invariant_except_recorded_split() {
    let scratch = Scratch::new("a-verdict");
    scratch.stage(&["guarded.test.fitsh", "Guarded.fitsh", "state.json"]);
    let dir = scratch.path();
    // (level, expected verdicts for [as_good, as_bool05, splice_face])
    let law: &[(&str, [bool; 3])] = &[
        ("L0", [true, false, true]),
        ("L1", [true, false, true]),
        ("L2", [true, true, true]),
        ("L3", [true, true, true]),
    ];
    for (lvl, verdicts) in law {
        let out = run_test(
            dir,
            "guarded.test.fitsh",
            &["--guard-level", lvl, "--bless", "--prune", "--json"],
        );
        // The exit code follows the verdict law itself: red exactly when
        // the recorded split says a root fails (L0/L1: as_bool05).
        let want_exit: i32 = if verdicts.iter().all(|v| *v) { 0 } else { 1 };
        assert_eq!(
            out.code, want_exit,
            "{lvl}: the verdict law decides the exit: {out:?}"
        );
        let doc = json_stdout(&out, lvl);
        let roots = &doc["files"][0]["roots"];
        assert_eq!(roots.as_array().unwrap().len(), 3, "{lvl}: {doc}");
        for (i, want_ok) in verdicts.iter().enumerate() {
            assert_eq!(
                roots[i]["ok"],
                serde_json::json!(want_ok),
                "{lvl}: root {} verdict must be {want_ok}: {doc}",
                roots[i]["id"]
            );
        }
        let lock = scratch.read("guarded.test.fitsh.lock");
        assert!(
            lock.contains(&format!("guard {lvl}")),
            "{lvl}: lock header pins the level:\n{lock}"
        );
    }
}

/// The lock header's guard chunk participates in the RUN law: a lock
/// blessed at one level re-verifies green at the same level, and the
/// header chunk travels through render/parse (a lock whose header guard
/// chunk is corrupted is a directed parse error — the level fact is
/// load-bearing).
#[test]
fn a_guard_level_lock_header_law() {
    let scratch = Scratch::new("a-lock");
    scratch.stage(&["guarded.test.fitsh", "Guarded.fitsh", "state.json"]);
    let dir = scratch.path();
    // Bless the two level-invariant greens at L1 (scoped: the recorded
    // split root stays out of the bless).
    let out = run_test(
        dir,
        "guarded.test.fitsh",
        &[
            "--guard-level",
            "L1",
            "--bless",
            "guarded::as_good",
            "guarded::splice_face",
        ],
    );
    assert_eq!(out.code, 0, "{out:?}");
    // Same level re-run: the lock matches (exit 0, no mismatch line).
    let out = run_test(
        dir,
        "guarded.test.fitsh",
        &[
            "--guard-level",
            "L1",
            "--locked",
            "guarded::as_good",
            "guarded::splice_face",
        ],
    );
    assert_eq!(out.code, 0, "same-level locked run: {out:?}");
    assert!(
        out.stdout
            .contains("--- 2 passed, 0 failed, 0 lock mismatch"),
        "zero mismatch at the pinned level: {out:?}"
    );
    // A corrupt guard chunk in the header is a directed parse error.
    let lock = scratch.read("guarded.test.fitsh.lock");
    let broken = lock.replace("guard L1", "guard L9");
    scratch.write("guarded.test.fitsh.lock", &broken);
    let out = run_test(dir, "guarded.test.fitsh", &["--guard-level", "L1"]);
    expect_directed_err(
        &out,
        "guard level 'L9' is not 0-3/L0-L3",
        "corrupt guard chunk",
    );
}

// ===========================================================================
// B — `--bless` / `--locked` / `--prune` three-state matrix
// ===========================================================================

fn b_stage() -> Scratch {
    let scratch = Scratch::new("b");
    scratch.stage(&["pick.test.fitsh", "state.json"]);
    scratch
}

/// bless = MERGE (T7 law): a failed root never blesses — its fresh entries
/// are withheld, the summary counts `, 1 not blessed`, the exit stays
/// nonzero, and the JSON document carries `not_blessed` at both levels
/// while the greens are written. A plain (no-flag) run writes no lock.
#[test]
fn b_bless_withholds_failed_root_and_counts_it() {
    let scratch = b_stage();
    let dir = scratch.path();
    // A plain run must not write a lock.
    let out = run_test(dir, "pick.test.fitsh", &[]);
    assert_eq!(out.code, 1, "red root fails the run: {out:?}");
    assert!(
        !dir.join("pick.test.fitsh.lock").exists(),
        "plain run writes no lock"
    );

    // The bless: greens land, the red is withheld.
    let out = run_test(dir, "pick.test.fitsh", &["--bless"]);
    assert_eq!(out.code, 1, "a bless with a failed root stays red: {out:?}");
    assert!(
        out.stdout
            .contains("--- 2 passed, 1 failed, 0 lock mismatch, 1 not blessed"),
        "summary counts the withheld root:\n{}",
        out.stdout
    );
    assert!(out.stdout.contains("lock file written:"), "{out:?}");
    let lock = scratch.read("pick.test.fitsh.lock");
    assert!(lock.contains("[pick::green_a]"), "{lock}");
    assert!(lock.contains("[pick::green_b]"), "{lock}");
    assert!(
        !lock.contains("[pick::red]"),
        "the failed root never blesses:\n{lock}"
    );
    assert!(lock.contains("result = ok"), "{lock}");

    // The JSON face of the same law.
    let out = run_test(dir, "pick.test.fitsh", &["--bless", "--json"]);
    assert_eq!(out.code, 1, "{out:?}");
    let doc = json_stdout(&out, "bless json");
    assert_eq!(doc["not_blessed"], serde_json::json!(1), "{doc}");
    assert_eq!(
        doc["files"][0]["not_blessed"],
        serde_json::json!(1),
        "{doc}"
    );
    assert_eq!(doc["failed"], serde_json::json!(1), "{doc}");
    assert_eq!(doc["files"][0]["failed"], serde_json::json!(1), "{doc}");
    // `lock` appears because a bless wrote it.
    assert!(
        doc["files"][0]["lock"]
            .as_str()
            .is_some_and(|p| p.ends_with("pick.test.fitsh.lock")),
        "the written lock path travels: {doc}"
    );
}

/// The MERGE law's other half: a selector-scoped bless keeps the old
/// lock's unselected entries byte for byte; `--bless --prune` restores the
/// whole-write law (the lock holds exactly this run; the failed root is
/// dropped with its old entry).
#[test]
fn b_merge_keeps_unselected_and_prune_rewrites() {
    let scratch = b_stage();
    let dir = scratch.path();
    // Base lock: greens only (the red is withheld).
    let out = run_test(dir, "pick.test.fitsh", &["--bless"]);
    assert_eq!(out.code, 1, "{out:?}");
    let base_lock = scratch.read("pick.test.fitsh.lock");

    // Selector-scoped bless of green_a only: green_b's entry survives
    // byte for byte (the merge law), the red stays absent.
    let out = run_test(dir, "pick.test.fitsh", &["--bless", "pick::green_a"]);
    assert_eq!(out.code, 0, "a green-scoped bless is green: {out:?}");
    let merged = scratch.read("pick.test.fitsh.lock");
    let entry_of = |text: &str, base: &str| -> String {
        text.split(&format!("[{base}]"))
            .nth(1)
            .unwrap_or_else(|| panic!("entry [{base} missing"))
            .lines()
            .take_while(|l| !l.starts_with('['))
            .collect::<Vec<_>>()
            .join("\n")
    };
    assert_eq!(
        entry_of(&merged, "pick::green_b"),
        entry_of(&base_lock, "pick::green_b"),
        "unselected old entries survive byte for byte"
    );
    assert!(merged.contains("[pick::green_a]"), "{merged}");

    // `--bless --prune` on a red run: whole-write — the red is dropped
    // WITH its old entry; the summary still counts it as not blessed.
    scratch.write("pick.test.fitsh.lock", &base_lock);
    let out = run_test(dir, "pick.test.fitsh", &["--bless", "--prune"]);
    assert_eq!(out.code, 1, "the red still fails the run: {out:?}");
    assert!(
        out.stdout.contains(", 1 not blessed"),
        "the withheld count is reported even under prune:\n{}",
        out.stdout
    );
    let pruned = scratch.read("pick.test.fitsh.lock");
    assert_eq!(pruned.matches("[pick::green_a]").count(), 1, "{pruned}");
    assert!(
        !pruned.contains("[pick::red]"),
        "prune drops the failed root:\n{pruned}"
    );
}

/// `--locked` is the CI guard: a run producing a root absent from the lock
/// is a directed mismatch; a green selected run matches; a missing lock is
/// a mismatch pointer (never a silent pass).
#[test]
fn b_locked_rejects_new_and_missing_lock() {
    let scratch = b_stage();
    let dir = scratch.path();
    // No lock at all: the mismatch names the path and the remedy.
    let out = run_test(dir, "pick.test.fitsh", &["pick::green_a", "--locked"]);
    assert_eq!(out.code, 1, "{out:?}");
    assert!(
        out.stderr.contains("no lock file at") && out.stderr.contains("pick.test.fitsh.lock"),
        "{out:?}"
    );
    assert!(
        out.stderr.contains("--bless to create it"),
        "the mismatch names the remedy: {out:?}"
    );

    // Bless the green faces, then --locked over the full run: the red is
    // a NEW root the lock does not carry — directed mismatch.
    let out = run_test(dir, "pick.test.fitsh", &["--bless"]);
    assert_eq!(out.code, 1, "{out:?}");
    let out = run_test(dir, "pick.test.fitsh", &["--locked"]);
    assert_eq!(out.code, 1, "{out:?}");
    assert!(
        out.stderr
            .contains("[pick::red] not in the lock file (--locked rejects new tests)"),
        "{out:?}"
    );
    assert!(
        out.stdout.contains("1 lock mismatch"),
        "the summary counts it:\n{}",
        out.stdout
    );
    // The green-scoped --locked run matches: exit 0.
    let out = run_test(dir, "pick.test.fitsh", &["pick::green_b", "--locked"]);
    assert_eq!(out.code, 0, "green selected locked run: {out:?}");
}

/// Flag grammar: `--bless` and `--locked` are mutually exclusive;
/// `--prune` only applies to `--bless`. Both are directed parse errors.
#[test]
fn b_flag_grammar_mutex_errors() {
    let scratch = b_stage();
    let dir = scratch.path();
    let out = run_test(dir, "pick.test.fitsh", &["--bless", "--locked"]);
    expect_directed_err(
        &out,
        "--bless and --locked are mutually exclusive",
        "bless+locked",
    );
    let out = run_test(dir, "pick.test.fitsh", &["--prune"]);
    expect_directed_err(&out, "--prune only applies to --bless", "prune alone");
    // The lock is untouched by rejected command lines.
    assert!(
        !dir.join("pick.test.fitsh.lock").exists(),
        "no lock written"
    );
}

/// Corrupt locks are directed file-level errors in every shape (T7): bad
/// magic, an unknown header chunk, a duplicate entry id. A bless refuses
/// too (it must read the old lock to keep failed entries) and leaves the
/// corrupt file untouched.
#[test]
fn b_corrupt_lock_directed_errors() {
    let scratch = b_stage();
    let dir = scratch.path();
    let out = run_test(dir, "pick.test.fitsh", &["--bless"]);
    assert_eq!(out.code, 1, "{out:?}");
    let good = scratch.read("pick.test.fitsh.lock");

    // Bad magic.
    scratch.write("pick.test.fitsh.lock", "garbage\n");
    let out = run_test(dir, "pick.test.fitsh", &[]);
    expect_directed_err(
        &out,
        "first line must be '# fitshc test lock v2'",
        "bad magic",
    );
    // Unknown header chunk.
    scratch.write(
        "pick.test.fitsh.lock",
        &good.replace("guard L2", "guard L2  frobnicator  7"),
    );
    let out = run_test(dir, "pick.test.fitsh", &["--locked"]);
    expect_directed_err(
        &out,
        "unknown header chunk 'frobnicator'",
        "unknown header chunk",
    );
    // The same law on the bless path (T7: the bless must read the old lock).
    let out = run_test(dir, "pick.test.fitsh", &["--bless"]);
    expect_directed_err(
        &out,
        "unknown header chunk 'frobnicator'",
        "bless on corrupt lock",
    );
    assert_eq!(
        scratch.read("pick.test.fitsh.lock"),
        good.replace("guard L2", "guard L2  frobnicator  7"),
        "a refused bless leaves the corrupt file untouched"
    );
    // Duplicate entry id.
    let dup = format!("{good}\n[pick::green_a]\nresult = ok\n");
    scratch.write("pick.test.fitsh.lock", &dup);
    let out = run_test(dir, "pick.test.fitsh", &[]);
    expect_directed_err(
        &out,
        "duplicate or empty entry id 'pick::green_a'",
        "duplicate entry id",
    );
}

// ===========================================================================
// C — `--json` / `--junit` contract
// ===========================================================================

fn c_stage() -> Scratch {
    let scratch = Scratch::new("c");
    scratch.stage(&["pick.test.fitsh", "state.json"]);
    scratch
}

/// The `--json` document contract: one document on stdout (logs and file
/// headers to stderr), top-level totals, per-file shapes, per-root
/// id/ok/failure, the failure node's message, and the conditional keys
/// (`lock` only when a bless wrote it; `not_blessed` only when non-zero).
#[test]
fn c_json_document_contract() {
    let scratch = c_stage();
    let dir = scratch.path();
    let out = run_test(dir, "pick.test.fitsh", &["--json"]);
    assert_eq!(out.code, 1, "{out:?}");
    let doc = json_stdout(&out, "plain json");
    // Top-level fields.
    for key in ["files", "passed", "failed", "lock_mismatch", "errors"] {
        assert!(doc.get(key).is_some(), "top-level `{key}` present: {doc}");
    }
    assert_eq!(doc["passed"], serde_json::json!(2), "{doc}");
    assert_eq!(doc["failed"], serde_json::json!(1), "{doc}");
    assert_eq!(doc["errors"], serde_json::json!(0), "{doc}");
    assert!(
        doc.get("not_blessed").is_none(),
        "not_blessed only on a bless: {doc}"
    );
    assert!(doc.get("lock").is_none(), "no top-level lock key: {doc}");
    // Per-file fields.
    let file = &doc["files"][0];
    for key in [
        "file",
        "passed",
        "failed",
        "lock_mismatch",
        "error",
        "roots",
    ] {
        assert!(file.get(key).is_some(), "file-level `{key}` present: {doc}");
    }
    assert_eq!(file["file"], serde_json::json!("pick.test.fitsh"), "{doc}");
    assert!(
        file.get("lock").is_none(),
        "lock key only when written: {doc}"
    );
    assert!(file.get("not_blessed").is_none(), "{doc}");
    // Root nodes: the failure node carries the message.
    let roots = file["roots"].as_array().unwrap();
    assert_eq!(roots.len(), 3, "{doc}");
    assert_eq!(roots[0]["id"], serde_json::json!("pick::green_a"), "{doc}");
    assert_eq!(roots[0]["ok"], serde_json::json!(true), "{doc}");
    let red = roots.iter().find(|r| r["id"] == "pick::red").unwrap();
    assert_eq!(red["ok"], serde_json::json!(false), "{doc}");
    assert!(
        red["failure"]
            .as_str()
            .is_some_and(|f| f.contains("require failed")),
        "the failure node carries the message: {doc}"
    );
    // stdout carried ONLY the document (no `====` header, no id lines).
    assert!(
        !out.stdout.contains("========"),
        "no file header on stdout: {out:?}"
    );
    assert!(
        !out.stdout.contains("... ok"),
        "no plain id lines on stdout: {out:?}"
    );
}

/// The bless faces of the JSON contract (`lock` + `not_blessed` keys) and
/// the green-run shape (byte-stable: the conditional keys are absent).
#[test]
fn c_json_bless_and_green_shapes() {
    let scratch = c_stage();
    let dir = scratch.path();
    // The red bless: both conditional keys appear (file level + totals).
    let out = run_test(dir, "pick.test.fitsh", &["--json", "--bless"]);
    assert_eq!(out.code, 1, "{out:?}");
    let doc = json_stdout(&out, "bless json");
    assert_eq!(doc["not_blessed"], serde_json::json!(1), "{doc}");
    assert_eq!(
        doc["files"][0]["not_blessed"],
        serde_json::json!(1),
        "{doc}"
    );
    assert!(
        doc["files"][0]["lock"].as_str().is_some(),
        "the bless wrote the lock: {doc}"
    );

    // Green run (the lock now exists and matches): exit 0, no conditional
    // keys anywhere — the byte-stable green shape.
    let out = run_test(dir, "pick.test.fitsh", &["--json", "pick::green_a"]);
    assert_eq!(out.code, 0, "{out:?}");
    let doc = json_stdout(&out, "green json");
    let text = serde_json::to_string(&doc).unwrap();
    assert!(
        !text.contains("not_blessed") && !text.contains("\"lock\""),
        "{doc}"
    );
}

/// `--junit`: one document for the whole run — one `<testsuite>` per file,
/// one `<testcase>` per root, the failure node's `<failure>` with the
/// message, a `name="lock"` failure case on a mismatch, and an `<error>`
/// case for a file-level error. `--json --junit` together produce both.
#[test]
fn c_junit_contract() {
    let scratch = c_stage();
    let dir = scratch.path();
    let out = run_test(
        dir,
        "pick.test.fitsh",
        &["--junit", "report.xml", "pick::red"],
    );
    assert_eq!(out.code, 1, "the selected red fails the run: {out:?}");
    let xml = scratch.read("report.xml");
    assert!(
        xml.starts_with("<?xml version=\"1.0\" encoding=\"UTF-8\"?>"),
        "{xml}"
    );
    assert!(
        xml.contains("<testsuites name=\"fitshc\""),
        "the document root: {xml}"
    );
    // The selected red (no lock yet) renders TWO cases: the red's failure
    // node plus the lock-mismatch `lock` case.
    assert!(
        xml.contains("tests=\"2\""),
        "the root case + the lock case: {xml}"
    );
    assert!(xml.contains("failures=\"2\""), "{xml}");
    assert!(
        xml.contains("<testcase classname=\"pick\" name=\"red\""),
        "{xml}"
    );
    assert!(
        xml.contains("name=\"lock\""),
        "the lock mismatch is its own failure case: {xml}"
    );
    assert!(
        xml.contains("<failure message=") && xml.contains("require failed"),
        "the failure node carries the message: {xml}"
    );

    // A matching locked green run: one case, no failure nodes.
    let out = run_test(
        dir,
        "pick.test.fitsh",
        &["--bless", "pick::green_a", "--junit", "report.xml"],
    );
    assert_eq!(out.code, 0, "{out:?}");
    let xml = scratch.read("report.xml");
    assert!(
        xml.contains("tests=\"1\"") && xml.contains("failures=\"0\""),
        "{xml}"
    );
    assert!(
        !xml.contains("name=\"lock\""),
        "a matching lock renders no lock case: {xml}"
    );

    // A file-level error is an `<error>` case (missing state file).
    let out = run_in(
        dir,
        &[
            "test",
            "pick.test.fitsh",
            "--state",
            "nope.json",
            "--junit",
            "report.xml",
        ],
    );
    assert_eq!(out.code, 1, "{out:?}");
    let xml = scratch.read("report.xml");
    assert!(
        xml.contains("<error message=") && xml.contains("reading nope.json"),
        "the file-level error case: {xml}"
    );

    // Both reporters together: stdout JSON + the XML file.
    let out = run_test(
        dir,
        "pick.test.fitsh",
        &["--json", "--junit", "report.xml", "pick::green_a"],
    );
    assert_eq!(out.code, 0, "{out:?}");
    json_stdout(&out, "both reporters");
    let xml = scratch.read("report.xml");
    assert!(xml.contains("name=\"green_a\""), "{xml}");
}

/// The directory form (multi-file): streaming `==== file ====` headers
/// (stdout in plain mode, stderr under `--json`), one JSON document for
/// the whole run with one `files` entry per file.
#[test]
fn c_dir_form_streaming() {
    let scratch = Scratch::new("c-dir");
    scratch.stage(&["state.json"]);
    scratch.stage_pack();
    let dir = scratch.path();
    let args = ["test", "pack", "--state", "state.json"];

    // Plain mode: headers on stdout.
    let out = run_in(dir, &args);
    assert_eq!(out.code, 1, "pack_b::red fails the run: {out:?}");
    assert!(out.stdout.contains("======== pack"), "{out:?}");
    assert_eq!(
        out.stdout.matches("======== ").count(),
        2,
        "one header per file"
    );

    // JSON mode: headers on stderr, stdout is ONE document with two files.
    let out = run_in(dir, &[args.as_slice(), &["--json"]].concat());
    assert_eq!(out.code, 1, "{out:?}");
    assert!(
        out.stderr.contains("======== pack"),
        "headers to stderr under --json: {out:?}"
    );
    assert!(!out.stdout.contains("========"), "{out:?}");
    let doc = json_stdout(&out, "dir json");
    let files = doc["files"].as_array().unwrap();
    assert_eq!(files.len(), 2, "one files entry per file: {doc}");
    assert_eq!(doc["failed"], serde_json::json!(1), "{doc}");
    assert_eq!(doc["passed"], serde_json::json!(3), "{doc}");
}

// ===========================================================================
// D — `--blob-max` / `--dispatch-cap` / `--message-max` boundary ±1
// ===========================================================================

fn d_stage() -> Scratch {
    let scratch = Scratch::new("d");
    scratch.stage(&["msgwork.test.fitsh", "state.json"]);
    scratch
}

/// `--message-max` boundary ladder over the 1B/255B fixtures: 0 rejects
/// even the 1-byte message, the exact cap admits it, cap−1 rejects, the
/// u8 wire ceiling (255) is the default. Junk/negative/missing values are
/// directed parse errors.
#[test]
fn d_message_max_boundaries() {
    let scratch = d_stage();
    let dir = scratch.path();
    // cap 0: even 1 byte is over (error-not-truncate, directed text).
    let out = run_test(dir, "msgwork.test.fitsh", &["--message-max", "0"]);
    assert_eq!(out.code, 1, "{out:?}");
    assert!(
        out.stdout
            .contains("test.message size 1 exceeds the cap 0 (guard, not truncation)"),
        "{out:?}"
    );
    // cap 1: exactly-at passes (scoped to the 1B root), cap 0 fails it.
    let out = run_test(
        dir,
        "msgwork.test.fitsh",
        &[
            "--message-max",
            "1",
            "--bless",
            "--prune",
            "msgwork::msg_1b",
        ],
    );
    assert_eq!(out.code, 0, "cap exactly 1 admits the 1B message: {out:?}");
    let out = run_test(
        dir,
        "msgwork.test.fitsh",
        &["--message-max", "0", "msgwork::msg_1b"],
    );
    assert_eq!(out.code, 1, "{out:?}");
    // The 255B message against cap 254 (−1) and the default 255 (=).
    let out = run_test(
        dir,
        "msgwork.test.fitsh",
        &["--message-max", "254", "msgwork::msg_255b"],
    );
    assert_eq!(out.code, 1, "{out:?}");
    assert!(
        out.stdout
            .contains("size 255 exceeds the cap 254 (guard, not truncation)"),
        "{out:?}"
    );
    let out = run_test(dir, "msgwork.test.fitsh", &["msgwork::msg_255b"]);
    assert_eq!(
        out.code, 0,
        "default cap 255 admits the 255B message: {out:?}"
    );
    // Parse faces.
    for bad in ["-1", "abc", ""] {
        let out = run_test(dir, "msgwork.test.fitsh", &["--message-max", bad]);
        expect_directed_err(
            &out,
            "missing/invalid value for --message-max",
            &format!("--message-max {bad:?}"),
        );
    }
    let out = run_test(dir, "msgwork.test.fitsh", &["--message-max"]);
    expect_directed_err(&out, "missing/invalid value for --message-max", "no value");
}

/// `--blob-max` boundaries: 0 rejects, exact admits, −1 rejects; the
/// default is the u16::MAX wire ceiling (65535) — accepted as-is and
/// unreachable through the 255B value-form ceiling, which pins the flag's
/// cap arithmetic at the biggest blob the value path can carry. u64-scale
/// junk is a directed parse error.
#[test]
fn d_blob_max_boundaries() {
    let scratch = d_stage();
    let dir = scratch.path();
    let out = run_test(
        dir,
        "msgwork.test.fitsh",
        &["--blob-max", "0", "msgwork::blob_16b"],
    );
    assert_eq!(out.code, 1, "{out:?}");
    assert!(
        out.stdout
            .contains("test.blob size 16 exceeds the cap 0 (guard, not truncation)"),
        "{out:?}"
    );
    let out = run_test(
        dir,
        "msgwork.test.fitsh",
        &[
            "--blob-max",
            "16",
            "--bless",
            "--prune",
            "msgwork::blob_16b",
        ],
    );
    assert_eq!(out.code, 0, "cap exactly 16 admits the 16B blob: {out:?}");
    let out = run_test(
        dir,
        "msgwork.test.fitsh",
        &["--blob-max", "15", "msgwork::blob_16b"],
    );
    assert_eq!(out.code, 1, "{out:?}");
    assert!(
        out.stdout
            .contains("size 16 exceeds the cap 15 (guard, not truncation)"),
        "{out:?}"
    );
    // u16::MAX vicinity: 65534 and 65536 parse and behave as caps (the
    // 255B blob is far below; the arithmetic face is what the flag owns).
    for cap in ["65534", "65535", "65536"] {
        let out = run_test(dir, "msgwork.test.fitsh", &["--blob-max", cap]);
        assert_eq!(out.code, 0, "cap {cap} parses and admits: {out:?}");
    }
    // The enforcement face at the reachable ceiling: 255B blob vs cap 254.
    let out = run_test(
        dir,
        "msgwork.test.fitsh",
        &["--blob-max", "254", "msgwork::blob_255b"],
    );
    assert_eq!(out.code, 1, "{out:?}");
    assert!(
        out.stdout
            .contains("size 255 exceeds the cap 254 (guard, not truncation)"),
        "{out:?}"
    );
    // u64-scale junk.
    let out = run_test(
        dir,
        "msgwork.test.fitsh",
        &["--blob-max", "18446744073709551616"],
    );
    expect_directed_err(
        &out,
        "missing/invalid value for --blob-max",
        "over u64::MAX",
    );
}

/// `--dispatch-cap` boundary ladder on the 3-dispatch root (test.by +
/// test.gas + the main submit): 0 fails on the FIRST dispatch with the
/// directed text, exactly-at passes, −1 fails naming the counts. A root
/// with zero dispatches is immune even at cap 0 (the cap counts external
/// dispatches only).
#[test]
fn d_dispatch_cap_boundaries() {
    let scratch = Scratch::new("d-cap");
    scratch.stage(&["gaswork.test.fitsh", "Adder.fitsh", "state.json"]);
    let dir = scratch.path();
    let out = run_test(dir, "gaswork.test.fitsh", &["--dispatch-cap", "0"]);
    assert_eq!(out.code, 1, "{out:?}");
    assert!(
        out.stdout
            .contains("orchestration dispatch cap exceeded (1 > 0; guard, not truncation)"),
        "{out:?}"
    );
    // The zero-dispatch root is immune at cap 0 (scoped bless: green).
    let out = run_test(
        dir,
        "gaswork.test.fitsh",
        &[
            "--dispatch-cap",
            "0",
            "--bless",
            "--prune",
            "gaswork::orch_only",
        ],
    );
    assert_eq!(out.code, 0, "zero dispatches never trip the cap: {out:?}");
    // Exactly-at (3) passes; −1 (2) fails naming the counts.
    let out = run_test(
        dir,
        "gaswork.test.fitsh",
        &["--dispatch-cap", "3", "--bless", "--prune"],
    );
    assert_eq!(out.code, 0, "cap exactly at the dispatch count: {out:?}");
    let out = run_test(dir, "gaswork.test.fitsh", &["--dispatch-cap", "2"]);
    assert_eq!(out.code, 1, "{out:?}");
    assert!(
        out.stdout
            .contains("orchestration dispatch cap exceeded (3 > 2; guard, not truncation)"),
        "{out:?}"
    );
    // Parse faces.
    let out = run_test(dir, "gaswork.test.fitsh", &["--dispatch-cap", "junk"]);
    expect_directed_err(&out, "missing/invalid value for --dispatch-cap", "junk");
}

// ===========================================================================
// E — `--sandbox-gas` + the gas buckets
// ===========================================================================

/// The sandbox budget is the orchestration instruction budget: a tiny
/// budget exhausts it with the directed text (guard, not truncation) on
/// every root; i64::MAX is accepted; anything past it is a directed parse
/// error (the bare-cast wrap regression).
#[test]
fn e_sandbox_gas_boundaries() {
    let scratch = Scratch::new("e");
    scratch.stage(&["gaswork.test.fitsh", "Adder.fitsh", "state.json"]);
    let dir = scratch.path();
    let out = run_test(dir, "gaswork.test.fitsh", &["--sandbox-gas", "1"]);
    assert_eq!(out.code, 1, "{out:?}");
    assert_eq!(
        out.stdout
            .matches("sandbox budget exhausted (guard: 1)")
            .count(),
        2,
        "both roots exhaust:\n{}",
        out.stdout
    );
    // i64::MAX accepted.
    let out = run_test(
        dir,
        "gaswork.test.fitsh",
        &["--sandbox-gas", "9223372036854775807", "--bless", "--prune"],
    );
    assert_eq!(out.code, 0, "{out:?}");
    // Past i64::MAX: directed rejection at the parse surface.
    for bad in ["9223372036854775808", "18446744073709551615"] {
        let out = run_test(dir, "gaswork.test.fitsh", &["--sandbox-gas", bad]);
        expect_directed_err(
            &out,
            "exceeds the i64 gas budget",
            &format!("--sandbox-gas {bad}"),
        );
    }
    let out = run_test(dir, "gaswork.test.fitsh", &["--sandbox-gas", "junk"]);
    expect_directed_err(&out, "missing/invalid value for --sandbox-gas", "junk");
}

/// Gas-bucket stability (plan §H2 item 5): the lock's `gas = compute …
/// resource … storage …` lines are identical across different sandbox
/// budgets (the budget governs the orchestration VM, never the chain-side
/// buckets), and a lock blessed under one budget re-verifies under
/// another.
#[test]
fn e_gas_buckets_stable_across_budgets() {
    let scratch = Scratch::new("e-stable");
    scratch.stage(&["gaswork.test.fitsh", "Adder.fitsh", "state.json"]);
    let dir = scratch.path();
    let out = run_test(dir, "gaswork.test.fitsh", &["--bless"]);
    assert_eq!(out.code, 0, "{out:?}");
    let gas_line = |text: &str| -> String {
        text.lines()
            .find(|l| l.starts_with("gas = "))
            .expect("the contract-call root pins a gas line")
            .to_string()
    };
    let default_line = gas_line(&scratch.read("gaswork.test.fitsh.lock"));
    assert!(
        default_line.starts_with("gas = compute ") && default_line.contains(" resource "),
        "the three-bucket shape: {default_line}"
    );
    // A different budget: the same lock re-verifies green, buckets
    // unchanged.
    let out = run_test(
        dir,
        "gaswork.test.fitsh",
        &["--locked", "--sandbox-gas", "123456789"],
    );
    assert_eq!(out.code, 0, "buckets independent of the budget: {out:?}");
    assert_eq!(
        gas_line(&scratch.read("gaswork.test.fitsh.lock")),
        default_line,
        "the lock still holds the original line"
    );
}

// ===========================================================================
// F — `--require-as-assert` / `--assert-as-require-line` combos
// ===========================================================================

/// The four combinations (plan §H2 item 6). The debug flavor defaults
/// assert-line ON, so the resolution law yields: (require-as-assert alone)
/// and (both explicit ON) are directed conflicts; (require-as-assert with
/// assert-line OFF) and the explicit no-require spellings are legal. The
/// receipt text is the identity law: identical across every legal combo
/// (the rewrite changes compiled bytes, not receipts).
#[test]
fn f_rewrite_flag_combinations() {
    let scratch = Scratch::new("f");
    scratch.stage(&["pick.test.fitsh", "state.json"]);
    let dir = scratch.path();

    // Combo 1: --require-as-assert alone conflicts with the debug default.
    let out = run_test(dir, "pick.test.fitsh", &["--require-as-assert"]);
    expect_directed_err(
        &out,
        "--assert-as-require-line and --require-as-assert are mutually exclusive",
        "require alone vs debug default",
    );
    // Combo 2: both explicit ON — directed conflict.
    let out = run_test(
        dir,
        "pick.test.fitsh",
        &["--require-as-assert", "--assert-as-require-line"],
    );
    expect_directed_err(
        &out,
        "--assert-as-require-line and --require-as-assert are mutually exclusive",
        "both explicit",
    );
    // Combo 3: require ON with assert-line OFF — legal; verdict and
    // receipt text unchanged (the identity law).
    let out = run_test(
        dir,
        "pick.test.fitsh",
        &["--require-as-assert", "--no-assert-as-require-line"],
    );
    assert_eq!(out.code, 1, "the red stays red: {out:?}");
    assert!(
        out.stdout
            .contains("pick::red ... FAILED: require failed: 1u8"),
        "receipt text identical under the rewrite:\n{}",
        out.stdout
    );
    // Combo 4: explicit --assert-as-require-line alone (= the debug
    // default spelled out) — legal.
    let out = run_test(dir, "pick.test.fitsh", &["--assert-as-require-line"]);
    assert_eq!(out.code, 1, "{out:?}");
    assert!(
        out.stdout
            .contains("pick::red ... FAILED: require failed: 1u8"),
        "{out:?}"
    );
    // The explicit no/no pair is legal too.
    let out = run_test(
        dir,
        "pick.test.fitsh",
        &["--no-require-as-assert", "--no-assert-as-require-line"],
    );
    assert_eq!(out.code, 1, "{out:?}");
    assert!(
        out.stdout
            .contains("pick::red ... FAILED: require failed: 1u8"),
        "{out:?}"
    );
}

/// The toml rung ([build] require_as_assert / assert_as_require_line) and
/// the CLI priority: the toml rung conflicts with the debug default
/// exactly like the CLI; CLI `--no-require-as-assert` wins over a true
/// toml value; and the rewrite changes ARTIFACT bytes on the build path
/// while every legal test-track combo stays verdict- and receipt-stable.
#[test]
fn f_rewrite_toml_rung_and_cli_priority() {
    let scratch = Scratch::new("f-toml");
    scratch.stage(&["pick.test.fitsh", "state.json", "Adder.fitsh"]);
    let dir = scratch.path();

    // toml require_as_assert alone conflicts with the debug default.
    scratch.write("fitsh.toml", "[build]\nrequire_as_assert = true\n");
    let out = run_test(dir, "pick.test.fitsh", &[]);
    expect_directed_err(
        &out,
        "--assert-as-require-line and --require-as-assert are mutually exclusive",
        "toml rung vs debug default",
    );

    // toml sets both consistently: legal, receipts identical.
    scratch.write(
        "fitsh.toml",
        "[build]\nrequire_as_assert = true\nassert_as_require_line = false\n",
    );
    let out = run_test(dir, "pick.test.fitsh", &[]);
    assert_eq!(out.code, 1, "{out:?}");
    assert!(
        out.stdout
            .contains("pick::red ... FAILED: require failed: 1u8"),
        "receipt identity holds through the toml rung:\n{}",
        out.stdout
    );
    // CLI `--no-require-as-assert` beats the true toml value (legal run,
    // same receipts).
    let out = run_test(dir, "pick.test.fitsh", &["--no-require-as-assert"]);
    assert_eq!(out.code, 1, "{out:?}");
    assert!(
        out.stdout
            .contains("pick::red ... FAILED: require failed: 1u8"),
        "{out:?}"
    );

    // The artifact face: the rewrite changes compiled bytes (build path).
    let build = |extra: &[&str], target: &str| {
        let mut args: Vec<&str> = vec!["build", "Adder.fitsh", "--target", target];
        args.extend_from_slice(extra);
        let out = run_in(dir, &args);
        assert_eq!(out.code, 0, "build {extra:?}: {:?}", out.stderr);
        fs::read(dir.join(target).join("release/Adder.code")).expect("artifact")
    };
    let off = build(
        &["--no-require-as-assert", "--no-assert-as-require-line"],
        "t-off",
    );
    let on = build(
        &["--require-as-assert", "--no-assert-as-require-line"],
        "t-on",
    );
    assert_ne!(
        off, on,
        "the require→assert rewrite changes the compiled bytes (require 7 carried)"
    );
}

// ===========================================================================
// G — `--state` semantics
// ===========================================================================

/// `--state` error faces: a missing file is a directed file-level error;
/// a schema violation (unknown top-level field, the retired `names`
/// spelling, a bad nested field) names the line and the law.
#[test]
fn g_state_schema_errors() {
    let scratch = Scratch::new("g");
    scratch.stage(&["pick.test.fitsh", "state.json"]);
    let dir = scratch.path();
    // Missing file.
    let out = run_test(dir, "pick.test.fitsh", &["--state", "ghost.json"]);
    assert_eq!(out.code, 1, "{out:?}");
    assert!(
        out.stderr.contains("reading ghost.json"),
        "the read failure names the path: {out:?}"
    );
    // Unknown top-level field, with the line.
    scratch.write("state.json", "{\n  \"height\": 1,\n  \"nope\": true\n}\n");
    let out = run_test(dir, "pick.test.fitsh", &[]);
    expect_directed_err(&out, "unknown field 'nope'", "unknown top-level field");
    // The retired `names` spelling gets the directed migration text.
    scratch.write("state.json", "{\n  \"names\": {}\n}\n");
    let out = run_test(dir, "pick.test.fitsh", &[]);
    expect_directed_err(&out, "unknown field 'names'", "retired names");
    expect_directed_err(&out, "UNIFIED into 'addr'", "the migration hint");
    // Broken JSON names the line.
    scratch.write("state.json", "{\n  \"height\": ,\n}\n");
    let out = run_test(dir, "pick.test.fitsh", &[]);
    assert_eq!(out.code, 1, "{out:?}");
    assert!(
        out.stderr.contains("state.json"),
        "the parse error names the file: {out:?}"
    );
}

/// A non-contract anchor hit is a DIRECTED error at the resolution chain
/// (never a fall-through): a `library/inherit` name resolving to a plain
/// account anchor (or a pass entry) fails with the chain text. And a name
/// no rung answers fails the deploy source resolution.
#[test]
fn g_state_anchor_resolution_faces() {
    let scratch = Scratch::new("g-anchor");
    scratch.stage(&[
        "chain.test.fitsh",
        "BaseA.fitsh",
        "BaseB.fitsh",
        "BaseC.fitsh",
        "LinkMain.fitsh",
        "state.json",
    ]);
    let dir = scratch.path();
    // A plain-account anchor is not linkable.
    scratch.write(
        "state.json",
        "{\n  \"height\": 100000,\n  \"addr\": { \"Base\": \
         \"1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9\" }\n}\n",
    );
    let out = run_test(dir, "chain.test.fitsh", &["--state", "state.json"]);
    expect_directed_err(
        &out,
        "resolves to the state.json addr entry 1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9, \
         which is not a CONTRACT address",
        "non-contract anchor",
    );
    // A pass entry is equally not linkable.
    scratch.write(
        "state.json",
        "{\n  \"height\": 100000,\n  \"addr\": { \"Base\": { \"pass\": \"h2-nope\" } }\n}\n",
    );
    let out = run_test(dir, "chain.test.fitsh", &[]);
    expect_directed_err(
        &out,
        "resolves to the state.json addr pass entry, which is not a contract address",
        "pass anchor",
    );
    // No rung at all: the deploy-source resolution is the directed miss.
    scratch.write("state.json", "{\n  \"height\": 100000\n}\n");
    let out = run_test(dir, "chain.test.fitsh", &[]);
    expect_directed_err(&out, "bare library 'Base' unresolved", "no rung answers");
}

/// One state file feeding BOTH layers in ONE run (the single-path law):
/// the `const` layer answers the const probe while the `addr` anchor
/// answers the link probe — no double-write, each key one path. The two
/// probe files run as one pack ([test] files).
#[test]
fn g_state_feeds_consts_and_addrs_single_path() {
    let scratch = Scratch::new("g-single");
    scratch.stage(&[
        "const.test.fitsh",
        "chain.test.fitsh",
        "BaseA.fitsh",
        "BaseB.fitsh",
        "BaseC.fitsh",
        "LinkMain.fitsh",
        "ConstBox.fitsh",
    ]);
    let dir = scratch.path();
    // BaseC's address: alice's 3rd prelude deploy (declaration-order
    // nonce), computed through the same derivation the frontend uses.
    let alice = sys::Account::create_by("h2-chain-alice").expect("derive alice");
    let alice_addr = field::Address::from(*alice.address());
    let base_c = vm::ContractAddress::calculate(&alice_addr, &field::Uint4::from(3u32)).to_addr();
    scratch.write(
        "state.json",
        &format!(
            "{{\n  \"height\": 100000,\n  \"author\": \"1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9\",\n  \
             \"balances\": {{ \"alice\": {{ \"hac\": \"100:248\" }} }},\n  \"storage\": {{}},\n  \
             \"const\": {{ \"K\": \"3\" }},\n  \"addr\": \
             {{ \"Base\": \"{}\" }}\n}}\n",
            base_c.to_readable()
        ),
    );
    scratch.write(
        "fitsh.toml",
        "[test]\nfiles = [\"const.test.fitsh\", \"chain.test.fitsh\"]\n",
    );
    // One pack run: the const probe reads K=3 from the state const layer,
    // the addr probe's link reads Base from the same state's anchor
    // (BaseC, K=3) — both green, both EXPECT=3.
    let out = run_in(
        dir,
        &[
            "test",
            "--state",
            "state.json",
            "--const",
            "EXPECT=3",
            "--bless",
            "--prune",
        ],
    );
    assert_eq!(out.code, 0, "both probes green off one state file: {out:?}");
    let lock = scratch.read("const.test.fitsh.lock");
    assert!(lock.contains("result = ok"), "{lock}");
    let lock = scratch.read("chain.test.fitsh.lock");
    assert!(lock.contains("result = ok"), "{lock}");
}

// ===========================================================================
// H — `--const` / `--addr` resolution priority chain
// ===========================================================================

/// Const chain: CLI `--const` > state.json `const` > fitsh.toml `[const]`
/// > the source default (1). Each rung is constructed against the next
/// lower layer and probed through the EXPECT vehicle; the negative faces
/// prove a lower layer NEVER wins while a higher one is present, and a
/// mismatched expectation is the directed red.
#[test]
fn h_const_priority_chain() {
    let scratch = Scratch::new("h-const");
    scratch.stage(&["const.test.fitsh", "ConstBox.fitsh", "state.json"]);
    let dir = scratch.path();

    // Rung 1 — source default: no layers at all, K resolves to 1.
    let out = run_test(
        dir,
        "const.test.fitsh",
        &["--const", "EXPECT=1", "--bless", "--prune"],
    );
    assert_eq!(out.code, 0, "source default rung: {out:?}");

    // Rung 2 — fitsh.toml [const] K=2 beats the source: EXPECT=2 green,
    // and the negative (EXPECT=1) is the directed red proving the default
    // did NOT win.
    scratch.write("fitsh.toml", "[const]\nK = 2\n");
    let out = run_test(
        dir,
        "const.test.fitsh",
        &["--const", "EXPECT=2", "--bless", "--prune"],
    );
    assert_eq!(out.code, 0, "toml rung: {out:?}");
    let out = run_test(dir, "const.test.fitsh", &["--const", "EXPECT=1"]);
    assert_eq!(out.code, 1, "the lower rung must lose: {out:?}");
    assert!(
        out.stdout.contains("assert r[\"ok\"]") || out.stdout.contains("FAILED"),
        "the probe assert is the red: {out:?}"
    );

    // Rung 3 — state.json const K=3 beats the toml layer. (Same world
    // shape as the staged state so the lock entries stay comparable.)
    scratch.write(
        "state.json",
        "{\n  \"height\": 100000,\n  \"author\": \"1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9\",\n  \
         \"balances\": { \"alice\": { \"hac\": \"100:248\" } },\n  \"storage\": {},\n  \
         \"const\": { \"K\": \"3\" }\n}\n",
    );
    let out = run_test(
        dir,
        "const.test.fitsh",
        &[
            "--state",
            "state.json",
            "--const",
            "EXPECT=3",
            "--bless",
            "--prune",
        ],
    );
    assert_eq!(out.code, 0, "state rung beats toml: {out:?}");
    let out = run_test(
        dir,
        "const.test.fitsh",
        &["--state", "state.json", "--const", "EXPECT=2"],
    );
    assert_eq!(out.code, 1, "toml must lose to state: {out:?}");

    // Rung 4 — CLI --const K=4 beats state.
    let out = run_test(
        dir,
        "const.test.fitsh",
        &[
            "--state",
            "state.json",
            "--const",
            "K=4",
            "--const",
            "EXPECT=4",
            "--bless",
            "--prune",
        ],
    );
    assert_eq!(out.code, 0, "CLI rung beats state: {out:?}");

    // The parse surface: junk values and missing `=` are directed errors;
    // a repeated name replaces (last wins).
    let out = run_test(dir, "const.test.fitsh", &["--const", "nope"]);
    expect_directed_err(&out, "--const expects NAME=VAL", "missing =");
    let out = run_test(dir, "const.test.fitsh", &["--const", "K=not-a-literal"]);
    expect_directed_err(&out, "--const", "junk literal");
}

/// Addr chain: CLI `--addr` > state.json addr anchor > fitsh.toml
/// `[addr]` (a this-run deploy would top them all — the deploys here are
/// NAMED BaseA/B/C, so the `Base` link never hits rung 1). Each rung is
/// pinned to BaseC (K=3) and probed with EXPECT; the CLI rung is pinned to
/// BaseB (K=2) to prove it beats the state anchor. The non-contract and
/// unresolved faces are G's directed errors.
#[test]
fn h_addr_priority_chain() {
    let scratch = Scratch::new("h-addr");
    scratch.stage(&[
        "chain.test.fitsh",
        "BaseA.fitsh",
        "BaseB.fitsh",
        "BaseC.fitsh",
        "LinkMain.fitsh",
        "state.json",
    ]);
    let dir = scratch.path();
    // alice's prelude deploy nonces: BaseA=1, BaseB=2, BaseC=3, Link=4.
    let alice = sys::Account::create_by("h2-chain-alice").expect("derive alice");
    let alice_addr = field::Address::from(*alice.address());
    let addr_of = |n: u32| {
        vm::ContractAddress::calculate(&alice_addr, &field::Uint4::from(n))
            .to_addr()
            .to_readable()
    };
    let base_b = addr_of(2);
    let base_c = addr_of(3);

    // Rung 2 — CLI --addr beats the state anchor: state says BaseC (3),
    // CLI pins BaseB (2) → the probe returns 2. (Same world shape as the
    // fixture state so the lock entries stay comparable across rungs.)
    scratch.write(
        "state.json",
        &format!(
            "{{\n  \"height\": 100000,\n  \"author\": \"1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9\",\n  \
             \"balances\": {{ \"alice\": {{ \"hac\": \"100:248\" }} }},\n  \"storage\": {{}},\n  \
             \"addr\": {{ \"Base\": \"{}\" }}\n}}\n",
            base_c
        ),
    );
    let out = run_test(
        dir,
        "chain.test.fitsh",
        &[
            "--state",
            "state.json",
            "--addr",
            &format!("Base={base_b}"),
            "--const",
            "EXPECT=2",
            "--bless",
            "--prune",
        ],
    );
    assert_eq!(out.code, 0, "CLI addr rung beats the state anchor: {out:?}");

    // CLI removed: the state anchor answers (BaseC → 3); pinning the
    // expectation at BaseB is the directed red.
    let out = run_test(
        dir,
        "chain.test.fitsh",
        &[
            "--state",
            "state.json",
            "--const",
            "EXPECT=3",
            "--bless",
            "--prune",
        ],
    );
    assert_eq!(out.code, 0, "state anchor rung: {out:?}");
    let out = run_test(
        dir,
        "chain.test.fitsh",
        &["--state", "state.json", "--const", "EXPECT=2"],
    );
    assert_eq!(
        out.code, 1,
        "the state anchor must not answer BaseB: {out:?}"
    );

    // Rung 3 removed (no addr entry): fitsh.toml [addr] answers.
    scratch.write(
        "state.json",
        "{\n  \"height\": 100000,\n  \"author\": \"1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9\",\n  \
         \"balances\": { \"alice\": { \"hac\": \"100:248\" } },\n  \"storage\": {}\n}\n",
    );
    scratch.write("fitsh.toml", &format!("[addr]\nBase = \"{base_c}\"\n"));
    let out = run_test(
        dir,
        "chain.test.fitsh",
        &[
            "--state",
            "state.json",
            "--const",
            "EXPECT=3",
            "--bless",
            "--prune",
        ],
    );
    assert_eq!(out.code, 0, "toml [addr] rung: {out:?}");

    // `--addr` parse surface: non-contract addresses are rejected at the
    // flag itself (CONTRACT-only law).
    let out = run_test(
        dir,
        "chain.test.fitsh",
        &["--addr", "Base=1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9"],
    );
    expect_directed_err(&out, "must be CONTRACT type", "non-contract --addr");
    let out = run_test(dir, "chain.test.fitsh", &["--addr", "Base"]);
    expect_directed_err(&out, "--addr expects Name=address", "missing =");
}

// ===========================================================================
// I — `--verbose` stability
// ===========================================================================

/// Verdict + output stability (plan §H2 item 9): the same input run twice
/// with `--verbose` produces the same verdicts, byte-identical
/// timing-stripped plain output, and a byte-identical `--json` document
/// (no timings enter the JSON shape at all). `--verbose` also changes no
/// verdict.
#[test]
fn i_verbose_output_stability() {
    let scratch = Scratch::new("i");
    scratch.stage(&["verbose.test.fitsh", "Adder.fitsh", "state.json"]);
    let dir = scratch.path();
    // Setup: the lock (bless), so both compared runs take the same path.
    let setup = run_test(dir, "verbose.test.fitsh", &["--bless", "--prune"]);
    assert_eq!(setup.code, 0, "{setup:?}");
    // Two identical verbose runs: byte-identical modulo the wall-clock
    // timings (same report shape, same lock law on both).
    let first = run_test(dir, "verbose.test.fitsh", &["--verbose", "--locked"]);
    assert_eq!(first.code, 0, "{first:?}");
    let second = run_test(dir, "verbose.test.fitsh", &["--verbose", "--locked"]);
    assert_eq!(second.code, 0, "{second:?}");
    assert_eq!(
        strip_plain_timings(&first.stdout),
        strip_plain_timings(&second.stdout),
        "plain output stable across runs (timings stripped)"
    );
    // The JSON document: byte-identical across runs.
    let j1 = run_test(dir, "verbose.test.fitsh", &["--verbose", "--json"]);
    let j2 = run_test(dir, "verbose.test.fitsh", &["--verbose", "--json"]);
    assert_eq!(j1.code, 0, "{j1:?}");
    assert_eq!(
        j1.stdout, j2.stdout,
        "the JSON document is byte-identical across runs"
    );
    // --verbose never changes a verdict: the non-verbose run matches the
    // same lock.
    let plain = run_test(dir, "verbose.test.fitsh", &["--locked"]);
    assert_eq!(
        plain.code, 0,
        "verbose vs plain verdicts identical: {plain:?}"
    );
}

/// The verbose live surface: the `[ext]` external-call sequence and the
/// `[testrt] reverted:` note print live under `--verbose`; without it a
/// GREEN run's expected-negative notes stay silent (the WP3 F3.6 noise
/// law).
#[test]
fn i_verbose_live_surface() {
    let scratch = Scratch::new("i-live");
    scratch.stage(&["verbose.test.fitsh", "Adder.fitsh", "state.json"]);
    let dir = scratch.path();
    let quiet = run_test(dir, "verbose.test.fitsh", &["--bless", "--prune"]);
    assert_eq!(quiet.code, 0, "{quiet:?}");
    assert!(
        !quiet.stdout.contains("[ext]") && !quiet.stderr.contains("reverted:"),
        "green quiet run stays clean: stdout={:?} stderr={:?}",
        quiet.stdout,
        quiet.stderr
    );
    let loud = run_test(dir, "verbose.test.fitsh", &["--verbose"]);
    assert_eq!(loud.code, 0, "{loud:?}");
    assert!(
        loud.stdout.contains("[ext]"),
        "the external-call sequence prints live:\n{}",
        loud.stdout
    );
    assert!(
        loud.stderr.contains("reverted:"),
        "the expected-negative revert prints live: {:?}",
        loud.stderr
    );
}

// ===========================================================================
// J — selectors
// ===========================================================================

/// The selector grammar and its directed errors: `section::root`, the
/// `[a::b, c::d]` list form, empty/imbalanced/bare forms rejected with the
/// teaching text, and an unknown root naming the available set (a selector
/// never silently runs everything).
#[test]
fn j_selector_forms_and_directed_errors() {
    let scratch = Scratch::new("j");
    scratch.stage(&["pick.test.fitsh", "state.json"]);
    let dir = scratch.path();

    // The single form: exactly one root runs.
    let out = run_test(
        dir,
        "pick.test.fitsh",
        &["pick::green_a", "--bless", "--prune"],
    );
    assert_eq!(out.code, 0, "{out:?}");
    assert!(
        out.stdout
            .contains("--- 1 passed, 0 failed, 0 lock mismatch"),
        "{out:?}"
    );
    // The list form.
    let out = run_test(
        dir,
        "pick.test.fitsh",
        &["[pick::green_a, pick::green_b]", "--bless", "--prune"],
    );
    assert_eq!(out.code, 0, "{out:?}");
    assert!(out.stdout.contains("--- 2 passed"), "{out:?}");

    // Unknown root: the available set is named.
    let out = run_test(dir, "pick.test.fitsh", &["pick::nope"]);
    assert_eq!(out.code, 1, "{out:?}");
    assert!(
        out.stderr
            .contains("selector 'pick::nope': no such root in this file"),
        "{out:?}"
    );
    assert!(out.stderr.contains("available:"), "{out:?}");
    // Empty and malformed forms: the teaching text (a selector never
    // silently runs everything). The triple-colon form carries the short
    // variant of the text.
    for bad in ["", "[ ", "[pick::green_a", "green_a"] {
        let out = run_test(dir, "pick.test.fitsh", &[bad]);
        expect_directed_err(&out, "is not supported", &format!("selector {bad:?}"));
        assert!(
            out.stderr.contains("never silently runs everything"),
            "{bad:?}: the teaching text: {:?}",
            out.stderr
        );
    }
    let out = run_test(dir, "pick.test.fitsh", &["pick::green_a::x"]);
    expect_directed_err(
        &out,
        "selector 'pick::green_a::x' is not supported",
        "triple colon",
    );
}

/// Selectors compose with the directory form — with the PER-FILE
/// validation law: each file validates the selector against its own roots,
/// so a selector naming roots of one file is a directed error for the
/// other file (available set named; a selector never silently runs
/// everything). The bare run (no file, no selectors) falls back to
/// [project] main.
#[test]
fn j_selectors_over_dir_form_and_main_fallback() {
    let scratch = Scratch::new("j-dir");
    scratch.stage(&["state.json"]);
    scratch.stage_pack();
    let dir = scratch.path();
    // `packa::one` exists only in pack_a: pack_a runs the root, pack_b is
    // a directed file-level error naming its own available set.
    let out = run_in(
        dir,
        &["test", "pack", "--state", "state.json", "packa::one"],
    );
    assert_eq!(out.code, 1, "the per-file validation law: {out:?}");
    assert!(out.stdout.contains("packa::one ... ok"), "{out:?}");
    assert!(
        out.stderr.contains(
            "selector 'packa::one': no such root in this file (available: packb::green, \
             packb::red)"
        ),
        "pack_b names its available set: {out:?}"
    );

    // The bare run over the PACK ([test] files present) runs BOTH files —
    // [test] files outrank [project] main. pack_b::red fails the run.
    let pack = dir.join("pack");
    let out = run_in(&pack, &["test", "--state", "../state.json"]);
    assert_eq!(out.code, 1, "[test] files outrank [project] main: {out:?}");
    assert_eq!(
        out.stdout.matches("======== ").count(),
        2,
        "both files: {out:?}"
    );
    assert!(out.stdout.contains("packb::red ... FAILED"), "{out:?}");

    // The [project] main fallback needs a fitsh.toml with NO [test] files:
    // a main-only dir runs exactly the main file.
    let main_only = dir.join("mainonly");
    fs::create_dir_all(&main_only).unwrap();
    fs::copy(
        dir.join("pack/pack_a.test.fitsh"),
        main_only.join("pack_a.test.fitsh"),
    )
    .unwrap();
    scratch.write(
        "mainonly/fitsh.toml",
        "[project]\nmain = \"pack_a.test.fitsh\"\n",
    );
    let out = run_in(&main_only, &["test", "--state", "../state.json", "--bless"]);
    assert_eq!(
        out.code, 0,
        "pack_a (the [project] main) is all green: {out:?}"
    );
    // A single-target run renders no ====<header> at all.
    assert!(
        !out.stdout.contains("========"),
        "one file, no header: {out:?}"
    );
    assert!(out.stdout.contains("packa::one"), "{out:?}");
    let out = run_in(&main_only, &["test", "--state", "../state.json"]);
    assert_eq!(
        out.code, 0,
        "the bare run re-verifies against the lock: {out:?}"
    );
}

/// DEF-h2-1 regression pin (hard-b5): a `--const` name consumed by the test
/// unit's const face compiles in — the unmatched-binding sweep must NOT
/// warn `matched no unit` for it. Pre-fix, exactly this run printed
/// `warning: binding 'EXPECT' matched no unit of this run` on stderr while
/// staying green (the test-unit const face never folded its hits; only the
/// contract burn path did).
#[test]
fn h2_const_consumed_by_test_unit_never_warns_matched_no_unit() {
    let scratch = Scratch::new("h2-const-sweep");
    scratch.stage(&["const.test.fitsh", "ConstBox.fitsh", "state.json"]);
    let dir = scratch.path();
    // Box's K rides the state const layer (same world as the chain test's
    // state rung): K=3 so the EXPECT=3 probe is green.
    scratch.write(
        "state.json",
        "{\n  \"height\": 100000,\n  \"author\": \"1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9\",\n  \
         \"balances\": { \"alice\": { \"hac\": \"100:248\" } },\n  \"storage\": {},\n  \
         \"const\": { \"K\": \"3\" }\n}\n",
    );
    let out = run_test(
        dir,
        "const.test.fitsh",
        &["--const", "EXPECT=3", "--bless", "--prune"],
    );
    assert_eq!(out.code, 0, "the const probe must stay green: {out:?}");
    assert!(
        !out.stderr.contains("matched no unit"),
        "a consumed --const binding must not warn: {:?}",
        out.stderr
    );
}
