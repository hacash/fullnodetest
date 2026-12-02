//! FIX WP3 — CLI-level acceptance for the new-track capabilities
//! (FIX-PLAN WP3 F3.1/F3.2/F3.3/F3.4/F3.5/F3.6), migrated to the current
//! laws (T8 corpus sync): the JSON document is one-per-run with a
//! `files[]` array (T1); `--debug` is the default FLAVOR and reads/writes
//! the same lock as any mode (the F3.2 "debug ignores locks / never exits
//! 1" law is retired); `--locked`/`--bless`/`--prune` compose with
//! `--debug`; the C-12 artifact flavor follows `--debug` (default) /
//! `--release`.
//!
//! The tests drive the real `fitshc` binary (CARGO_BIN_EXE) against the
//! `tests/wp3_fixtures/` project copied into a scratch directory, so exit
//! codes, stdout and stderr surfaces are observed exactly as run-all sees
//! them. No repo file is ever written (locks land in the scratch copy).
//!
//! Library-level unit tests for the same surfaces live in `testrt.rs`
//! (`wp3_tests` module).

use std::path::{Path, PathBuf};
use std::process::Command;

/// The fixture project: pick.test.fitsh + Counter.fitsh (selector / debug /
/// merge / summary / noise surfaces) and flavor.test.fitsh +
/// FlavorCounter.fitsh (C-12 debug/release halves).
fn fixtures_src() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/wp3_fixtures")
}

/// A fresh scratch copy of the fixture project (locks never touch the repo).
fn project(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "fitshc-wp3-cli-{}-{}-{}",
        tag,
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("clock before epoch")
            .as_nanos()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    for entry in std::fs::read_dir(fixtures_src()).unwrap() {
        let f = entry.unwrap().path();
        let dst = dir.join(f.file_name().unwrap());
        std::fs::copy(&f, &dst).unwrap();
    }
    dir
}

struct Out {
    code: i32,
    stdout: String,
    stderr: String,
}

fn run(dir: &Path, args: &[&str]) -> Out {
    let out = Command::new(env!("CARGO_BIN_EXE_fitshc"))
        .arg("test")
        .arg("pick.test.fitsh")
        .arg("--state")
        .arg("state.json")
        .args(args)
        .current_dir(dir)
        .output()
        .expect("run fitshc test");
    Out {
        code: out.status.code().unwrap_or(-1),
        stdout: String::from_utf8_lossy(&out.stdout).to_string(),
        stderr: String::from_utf8_lossy(&out.stderr).to_string(),
    }
}

fn run_flavor(dir: &Path, args: &[&str]) -> Out {
    let out = Command::new(env!("CARGO_BIN_EXE_fitshc"))
        .arg("test")
        .arg("flavor.test.fitsh")
        .arg("--state")
        .arg("state.json")
        .args(args)
        .current_dir(dir)
        .output()
        .expect("run fitshc test");
    Out {
        code: out.status.code().unwrap_or(-1),
        stdout: String::from_utf8_lossy(&out.stdout).to_string(),
        stderr: String::from_utf8_lossy(&out.stderr).to_string(),
    }
}

fn summary_of(stdout: &str) -> String {
    // The run-all gate's extraction, mirrored: `--- N passed(, M failed)?`
    // out of `--- N passed, M failed, K lock mismatch`.
    for line in stdout.lines() {
        if let Some(head) = line.strip_prefix("--- ") {
            let kept: Vec<&str> = head
                .split(", ")
                .take_while(|part| !part.ends_with("lock mismatch"))
                .collect();
            return format!("--- {}", kept.join(", "));
        }
    }
    String::new()
}

fn lock_text(dir: &Path) -> String {
    std::fs::read_to_string(dir.join("pick.test.fitsh.lock")).expect("lock file")
}

// ---------------------------------------------------------------------------
// F3.1 — selectors and --json
// ---------------------------------------------------------------------------

#[test]
fn selector_runs_only_the_named_root() {
    let dir = project("sel-single");
    run(&dir, &["--bless"]);
    let o = run(&dir, &["pick::root_a"]);
    assert_eq!(o.code, 0, "{} {}", o.stdout, o.stderr);
    assert!(o.stdout.contains("pick::root_a ... ok"));
    assert!(!o.stdout.contains("pick::root_b"));
    assert!(!o.stdout.contains("pick::root_neg"));
    assert_eq!(summary_of(&o.stdout), "--- 1 passed, 0 failed");
}

#[test]
fn selector_list_runs_the_listed_roots() {
    let dir = project("sel-list");
    run(&dir, &["--bless"]);
    let o = run(&dir, &["[pick::root_a, pick::root_b]"]);
    assert_eq!(o.code, 0, "{} {}", o.stdout, o.stderr);
    assert!(o.stdout.contains("pick::root_a ... ok"));
    assert!(o.stdout.contains("pick::root_b ... ok"));
    assert!(!o.stdout.contains("pick::root_neg"));
    assert!(!o.stdout.contains("pick::root_fail"));
    assert_eq!(summary_of(&o.stdout), "--- 2 passed, 0 failed");
}

#[test]
fn selector_unsupported_forms_are_explicit_errors() {
    let dir = project("sel-errors");
    // A bare word (no `::`) must error, never silently run everything.
    let o = run(&dir, &["root_a"]);
    assert_eq!(o.code, 1);
    assert!(o.stderr.contains("not supported"), "{}", o.stderr);
    // Unclosed bracket.
    let o = run(&dir, &["[pick::root_a"]);
    assert_eq!(o.code, 1);
    assert!(o.stderr.contains("not supported"), "{}", o.stderr);
    // Unknown root: the error names the file's roots.
    let o = run(&dir, &["pick::nope"]);
    assert_eq!(o.code, 1);
    assert!(o.stderr.contains("no such root"), "{}", o.stderr);
    assert!(o.stderr.contains("pick::root_a"), "{}", o.stderr);
    // `::`-laden root.
    let o = run(&dir, &["pick::a::b"]);
    assert_eq!(o.code, 1);
    assert!(o.stderr.contains("not supported"), "{}", o.stderr);
}

#[test]
fn json_report_is_parseable_and_complete() {
    let dir = project("json");
    run(&dir, &["--bless"]);
    let o = run(&dir, &["--json", "pick::root_a"]);
    assert_eq!(o.code, 0, "{} {}", o.stdout, o.stderr);
    let doc: serde_json::Value = serde_json::from_str(&o.stdout).expect("parseable JSON");
    // T1: one document per run — every file is an entry of `files[]`, the
    // totals sit at the top level.
    let file = doc["files"]
        .as_array()
        .expect("files[]")
        .iter()
        .find(|f| f["file"] == "pick.test.fitsh")
        .expect("the pick file's entry")
        .clone();
    assert_eq!(file["passed"], 1);
    assert_eq!(file["failed"], 0);
    assert_eq!(file["lock_mismatch"], 0);
    assert_eq!(file["roots"][0]["id"], "pick::root_a");
    assert_eq!(file["roots"][0]["ok"], true);
    assert_eq!(doc["passed"], 1);
    assert_eq!(doc["failed"], 0);
    assert_eq!(doc["lock_mismatch"], 0);
    assert_eq!(doc["errors"], 0);
    // Full run with one failing root: the failure rides the JSON too.
    let o = run(&dir, &["--json"]);
    assert_eq!(o.code, 1);
    let doc: serde_json::Value = serde_json::from_str(&o.stdout).expect("parseable JSON");
    assert_eq!(doc["passed"], 3);
    assert_eq!(doc["failed"], 1);
    let fail = doc["files"][0]["roots"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["ok"] == false)
        .expect("one failed root");
    assert_eq!(fail["id"], "pick::root_fail");
    assert_ne!(fail["failure"], "");
}

// ---------------------------------------------------------------------------
// F3.1 — the lock comparison covers only the selected entries
// ---------------------------------------------------------------------------

#[test]
fn locked_selection_compares_only_selected_entries() {
    let dir = project("sel-locked");
    run(&dir, &["--bless"]);
    // Drift inside root_b's and root_neg's blocks (unselected entries).
    {
        let text = lock_text(&dir);
        let marker = "[pick::root_b]";
        let pos = text.find(marker).unwrap();
        let tail = text[pos..]
            .replacen(
                "gas = compute 304 resource 90 storage 161",
                "gas = drift",
                1,
            )
            .replacen("pick::root_neg\n", "pick::root_neg\n", 0);
        // root_neg's entry: patch its result line.
        let neg_marker = "[pick::root_neg]";
        let neg_pos = tail.find(neg_marker).unwrap();
        let neg_tail = tail[neg_pos..].replacen("result = ok", "result = drift", 1);
        let drifted = format!("{}{}{}", &text[..pos], &tail[..neg_pos], neg_tail);
        assert_ne!(text, drifted, "fixture drift must change something");
        std::fs::write(dir.join("pick.test.fitsh.lock"), drifted).unwrap();
    }
    // Locked over root_a only: the unselected drift is invisible.
    let o = run(&dir, &["--locked", "pick::root_a"]);
    assert_eq!(o.code, 0, "{} {}", o.stdout, o.stderr);
    assert_eq!(summary_of(&o.stdout), "--- 1 passed, 0 failed");
    assert!(!o.stderr.contains("lock mismatch"), "{}", o.stderr);
    // Locked over root_neg only: its drift IS seen.
    let o = run(&dir, &["--locked", "pick::root_neg"]);
    assert_eq!(o.code, 1);
    assert!(o.stderr.contains("lock mismatch"), "{}", o.stderr);
}

// ---------------------------------------------------------------------------
// F3.2, current law — --debug is the default flavor: the lock applies like
// in every mode; a corrupted lock is a file-level error (T7 dispute law);
// the lock flags compose with it.
// ---------------------------------------------------------------------------

#[test]
fn a_tampered_lock_is_a_file_level_error() {
    let dir = project("debug-tamper");
    run(&dir, &["--bless"]);
    std::fs::write(dir.join("pick.test.fitsh.lock"), "GARBAGE\n").unwrap();
    // A corrupt lock cannot be kept-or-compared: file-level error, exit 1,
    // the parse error names the file (T7: bless reads the old lock to keep
    // failed roots' entries; a plain run reads it to compare).
    let o = run(&dir, &["--debug", "pick::root_a"]);
    assert_eq!(o.code, 1, "{} {}", o.stdout, o.stderr);
    assert!(o.stderr.contains("pick.test.fitsh.lock"), "{}", o.stderr);
    // The garbage lock was not rewritten.
    assert_eq!(lock_text(&dir), "GARBAGE\n");
}

#[test]
fn lock_flags_compose_with_the_debug_flavor() {
    let dir = project("debug-mutex");
    // --prune still demands --bless.
    let o = run(&dir, &["--prune"]);
    assert_eq!(o.code, 1, "{}", o.stderr);
    assert!(o.stderr.contains("--prune only applies"), "{}", o.stderr);
    // --bless --debug writes the flavor lock; --locked --debug compares it.
    let o = run(&dir, &["--bless", "--debug", "pick::root_a"]);
    assert_eq!(o.code, 0, "{} {}", o.stdout, o.stderr);
    assert!(lock_text(&dir).contains("[pick::root_a]"));
    let o = run(&dir, &["--locked", "--debug", "pick::root_a"]);
    assert_eq!(o.code, 0, "{} {}", o.stdout, o.stderr);
    assert_eq!(summary_of(&o.stdout), "--- 1 passed, 0 failed");
}

// ---------------------------------------------------------------------------
// F3.3 — merged bless / --prune
// ---------------------------------------------------------------------------

#[test]
fn merge_bless_keeps_unselected_entries_byte_for_byte() {
    let dir = project("merge");
    run(&dir, &["--bless"]);
    let full = lock_text(&dir);
    // Drift root_b's entry (an unselected one): patch the first gas line
    // after the [pick::root_b] marker. The gas line is located dynamically
    // (not spelled) — the END-tail compiler law (plan §function-body-ending) shifts
    // compute/resource numbers per migration, and this test's subject is
    // the merge law, not the gas census.
    let marker = "[pick::root_b]";
    let pos = full.find(marker).unwrap();
    let gas_at = pos + full[pos..].find("\ngas = ").unwrap() + 1;
    let gas_end = gas_at + full[gas_at..].find('\n').unwrap();
    assert_ne!(&full[gas_at..gas_end], "gas = drift");
    let drifted = format!("{}gas = drift{}", &full[..gas_at], &full[gas_end..]);
    std::fs::write(dir.join("pick.test.fitsh.lock"), drifted.clone()).unwrap();
    // Merge-bless root_a only: root_a refreshes, root_b's drift survives.
    let o = run(&dir, &["--bless", "pick::root_a"]);
    assert_eq!(o.code, 0, "{} {}", o.stdout, o.stderr);
    let merged = lock_text(&dir);
    assert!(
        merged.contains("gas = drift"),
        "unselected drift must survive:\n{merged}"
    );
    // root_a's block was refreshed (matches the full bless text's block).
    let block = |t: &str, id: &str| -> String {
        let s = t.find(id).unwrap();
        let e = t[s..].find("\n[").map(|i| s + i + 1).unwrap_or(t.len());
        t[s..e].to_string()
    };
    assert_eq!(
        block(&merged, "[pick::root_a]"),
        block(&full, "[pick::root_a]")
    );
    // --prune restores the old whole-write law: only the selected root.
    let o = run(&dir, &["--bless", "--prune", "pick::root_a"]);
    assert_eq!(o.code, 0, "{} {}", o.stdout, o.stderr);
    let pruned = lock_text(&dir);
    assert!(pruned.contains("[pick::root_a]"));
    assert!(!pruned.contains("[pick::root_b]"), "{}", pruned);
    assert!(!pruned.contains("[pick::root_neg]"), "{}", pruned);
    assert!(!pruned.contains("[pick::root_fail]"), "{}", pruned);
}

#[test]
fn merge_bless_without_a_base_writes_the_selection() {
    let dir = project("merge-fresh");
    let o = run(&dir, &["--bless", "pick::root_b"]);
    assert_eq!(o.code, 0, "{} {}", o.stdout, o.stderr);
    let text = lock_text(&dir);
    assert!(text.contains("[pick::root_b]"));
    assert!(!text.contains("[pick::root_a]"), "no base to merge: {text}");
}

// ---------------------------------------------------------------------------
// F3.4 — summary line with the lock mismatch count
// ---------------------------------------------------------------------------

#[test]
fn summary_line_carries_the_mismatch_count() {
    let dir = project("summary");
    // No lock file: one problem — "1 lock mismatch".
    let o = run(&dir, &["pick::root_a"]);
    assert_eq!(o.code, 1);
    assert!(
        o.stdout.contains("--- 1 passed, 0 failed, 1 lock mismatch"),
        "{}",
        o.stdout
    );
    // After a full bless every GREEN root matches; the failing root is never
    // blessed (BTP T7 §10.9 — a failed root keeps its old entry, and here it
    // had none), so `--locked` reports exactly one mismatch for it. The bless
    // run itself notes the withheld entry.
    let blessed = run(&dir, &["--bless"]);
    assert!(
        blessed
            .stdout
            .contains("--- 3 passed, 1 failed, 0 lock mismatch, 1 not blessed"),
        "{}",
        blessed.stdout
    );
    let o = run(&dir, &["--locked"]);
    assert_eq!(o.code, 1); // root_fail fails the run
    assert!(
        o.stdout.contains("--- 3 passed, 1 failed, 1 lock mismatch"),
        "{}",
        o.stdout
    );
    // F4 negative half (IA-FNT-04): `, N not blessed` is a bless-only suffix.
    // A --locked run writes no lock, so the withheld failed root must not
    // produce the count in any form.
    assert!(
        !o.stdout.contains("not blessed"),
        "a --locked run must not print `not blessed`:\n{}",
        o.stdout
    );
    // Same law from the green side: a locked run of the blessed green roots
    // is mismatch-free.
    let green = run(
        &dir,
        &["--locked", "[pick::root_a, pick::root_b, pick::root_neg]"],
    );
    assert_eq!(green.code, 0, "{} {}", green.stdout, green.stderr);
    assert!(
        green
            .stdout
            .contains("--- 3 passed, 0 failed, 0 lock mismatch"),
        "{}",
        green.stdout
    );
    // The run-all extraction still finds the `--- N passed` prefix.
    assert_eq!(summary_of(&o.stdout), "--- 3 passed, 1 failed");
}

// ---------------------------------------------------------------------------
// F4 — `not blessed` is a BLESS-only surface, at both report levels
// (text summary suffix and the conditional `not_blessed` JSON key). The
// reference behavior lives in the upstream `locked_not_blessed.rs`; here it
// is pinned against the wp3 fixture (three green roots + one failing root).
// IA-FNT-04.
// ---------------------------------------------------------------------------

#[test]
fn not_blessed_is_a_bless_only_surface_in_text_and_json() {
    let dir = project("notblessed");
    // ---- --locked with no lock file: the failed root is red and the lock
    // mismatch is counted, but `not blessed` appears nowhere ----
    let o = run(&dir, &["--locked"]);
    assert_eq!(o.code, 1);
    assert!(
        o.stdout.contains("--- 3 passed, 1 failed, 1 lock mismatch"),
        "{}",
        o.stdout
    );
    assert!(
        !o.stdout.contains("not blessed"),
        "--locked must not print `not blessed`:\n{}",
        o.stdout
    );
    // ---- the same under --json: the conditional key is absent at both
    // levels (totals and per-file) ----
    let o = run(&dir, &["--locked", "--json"]);
    assert_eq!(o.code, 1);
    let doc: serde_json::Value = serde_json::from_str(&o.stdout).expect("one JSON document");
    assert!(
        doc.get("not_blessed").is_none(),
        "no top-level key: {}",
        o.stdout
    );
    let file = &doc["files"][0];
    assert!(
        file.get("not_blessed").is_none(),
        "no per-file key: {}",
        o.stdout
    );
    assert_eq!(file["failed"], 1);
    assert_eq!(file["passed"], 3);
    assert_eq!(doc["failed"], 1);
    // ---- --bless keeps the T7 law: the failed root is withheld, counted,
    // and stays red (exit 1 even though the lock was written) ----
    let o = run(&dir, &["--bless", "--json"]);
    assert_eq!(
        o.code, 1,
        "a bless with a failed root stays red: {}",
        o.stdout
    );
    let doc: serde_json::Value = serde_json::from_str(&o.stdout).expect("one JSON document");
    assert_eq!(doc["not_blessed"], 1, "{}", o.stdout);
    assert_eq!(doc["files"][0]["not_blessed"], 1, "{}", o.stdout);
    assert_eq!(doc["files"][0]["failed"], 1);
    assert_eq!(doc["files"][0]["lock_mismatch"], 0);
    // ---- failure writes no new lock entry: the fresh lock holds exactly the
    // green roots; root_fail has no entry at all ----
    let lock = lock_text(&dir);
    assert!(lock.contains("[pick::root_a]"), "{lock}");
    assert!(lock.contains("[pick::root_neg]"), "{lock}");
    assert!(
        !lock.contains("[pick::root_fail]"),
        "a failed root must not be blessed into the lock:\n{lock}"
    );
    // ---- so the subsequent --locked run reports it as new ----
    let o = run(&dir, &["--locked"]);
    assert_eq!(o.code, 1);
    assert!(
        o.stderr.contains("[pick::root_fail] not in the lock file"),
        "{}",
        o.stderr
    );
    assert!(!o.stdout.contains("not blessed"), "{}", o.stdout);
    // ---- and --bless --prune is the only way the failed entry is dropped:
    // here there was never one, so the pruned lock still lacks root_fail ----
    let o = run(&dir, &["--bless", "--prune", "pick::root_a"]);
    assert_eq!(o.code, 0, "{} {}", o.stdout, o.stderr);
    let pruned = lock_text(&dir);
    assert!(pruned.contains("[pick::root_a]"));
    assert!(!pruned.contains("[pick::root_fail]"), "{pruned}");
}

#[test]
fn locked_run_reports_stale_entries_and_new_roots() {
    let dir = project("stale");
    run(&dir, &["--bless"]);
    // Source drift: rename a blessed root. The lock still carries the old
    // entry (stale) and the renamed root is new to the lock.
    let text = std::fs::read_to_string(dir.join("pick.test.fitsh")).unwrap();
    let drifted = text.replacen("function root_b()", "function root_b_renamed()", 1);
    assert_ne!(text, drifted, "fixture drift must change something");
    std::fs::write(dir.join("pick.test.fitsh"), drifted).unwrap();
    let o = run(&dir, &["--locked"]);
    assert_eq!(o.code, 1);
    assert!(
        o.stderr
            .contains("[pick::root_b] is locked but this run produced no result (stale entry?)"),
        "{}",
        o.stderr
    );
    assert!(
        o.stderr
            .contains("[pick::root_b_renamed] not in the lock file"),
        "{}",
        o.stderr
    );
    // The plain (non-locked) run is unaffected by the extra lock entry: a
    // root that has no lock entry yet is simply not compared — only
    // `--locked` rejects new tests.
    let o = run(&dir, &["pick::root_b_renamed"]);
    assert_eq!(o.code, 0, "{}", o.stdout);
    assert_eq!(summary_of(&o.stdout), "--- 1 passed, 0 failed");
    assert!(o.stdout.contains(", 0 lock mismatch"), "{}", o.stdout);
    // Merge-bless the renamed root: the stale entry survives (merge keeps
    // unselected entries byte for byte), so --locked still sees it as stale.
    let o = run(&dir, &["--bless", "pick::root_b_renamed"]);
    assert_eq!(o.code, 0, "{} {}", o.stdout, o.stderr);
    assert!(
        lock_text(&dir).contains("[pick::root_b]"),
        "merge keeps the old entry"
    );
    let o = run(&dir, &["--locked", "pick::root_b_renamed"]);
    assert_eq!(
        o.code, 0,
        "selection-scoped compare ignores unselected entries"
    );
    // --prune is what actually retires the stale entry.
    let o = run(&dir, &["--bless", "--prune", "pick::root_b_renamed"]);
    assert_eq!(o.code, 0, "{} {}", o.stdout, o.stderr);
    assert!(!lock_text(&dir).contains("[pick::root_b]"));
    let o = run(&dir, &["--locked", "pick::root_b_renamed"]);
    assert_eq!(o.code, 0, "{} {}", o.stdout, o.stderr);
}

// ---------------------------------------------------------------------------
// F3.6 — the reverted-noise surface
// ---------------------------------------------------------------------------

#[test]
fn green_run_stderr_is_empty_even_with_negative_roots() {
    let dir = project("noise-green");
    run(&dir, &["--bless"]);
    // Green selected run including the negative root: its genuinely failed
    // receipt must NOT surface on stderr.
    let o = run(
        &dir,
        &["--locked", "[pick::root_a, pick::root_b, pick::root_neg]"],
    );
    assert_eq!(o.code, 0, "stdout:\n{}stderr:\n{}", o.stdout, o.stderr);
    assert_eq!(o.stderr, "", "green run stderr must be empty");
}

#[test]
fn failing_root_prints_the_reverted_note() {
    let dir = project("noise-fail");
    let o = run(&dir, &["pick::root_fail"]);
    assert_eq!(o.code, 1);
    assert!(
        o.stderr.contains("[testrt] reverted:"),
        "failed root must flush the note: {:?}",
        o.stderr
    );
}

// ---------------------------------------------------------------------------
// F3.5 — C-12: the debug artifact under --debug
// ---------------------------------------------------------------------------

#[test]
fn flavor_pair_halves_take_effect_per_mode() {
    // C-12, current law: the DEFAULT flavor is DEBUG — the debug artifact
    // (debug half, total = 5) runs; `--release` deploys the release
    // artifact (release half, total = 5 * 10) with its own
    // `<file>.release.lock`.
    let dir = project("flavor-pair");
    // Default: the debug half runs (selection-scoped bless — the failing
    // roots never bless green).
    let o = run_flavor(&dir, &["--bless", "flavor::pair_debug_half"]);
    assert_eq!(o.code, 0, "{} {}", o.stdout, o.stderr);
    let o = run_flavor(&dir, &["flavor::pair_debug_half"]);
    assert_eq!(o.code, 0, "{} {}", o.stdout, o.stderr);
    assert_eq!(summary_of(&o.stdout), "--- 1 passed, 0 failed");
    // ... and the release half does not (its value differs) — exit 1, the
    // honest failure (the F3.2 "debug never exits 1" law is retired).
    let o = run_flavor(&dir, &["flavor::pair_release_half"]);
    assert_eq!(o.code, 1);
    assert!(o.stdout.contains("FAILED"), "{}", o.stdout);
    // --release: the release half runs under its own lock ...
    let o = run_flavor(&dir, &["--release", "--bless", "flavor::pair_release_half"]);
    assert_eq!(o.code, 0, "{} {}", o.stdout, o.stderr);
    assert!(dir.join("flavor.test.fitsh.release.lock").is_file());
    let o = run_flavor(&dir, &["--release", "flavor::pair_release_half"]);
    assert_eq!(o.code, 0, "{} {}", o.stdout, o.stderr);
    assert_eq!(summary_of(&o.stdout), "--- 1 passed, 0 failed");
    // ... and the debug half does not.
    let o = run_flavor(&dir, &["--release", "flavor::pair_debug_half"]);
    assert_eq!(o.code, 1);
    assert!(o.stdout.contains("FAILED"), "{}", o.stdout);
}

#[test]
fn debug_only_half_runs_in_the_default_debug_artifact() {
    let dir = project("flavor-only");
    // Default (debug artifact): the debug-only half executes and its log
    // surfaces with --verbose (GP Phase A T1: the print sugar is retired —
    // receipt logs render uniformly as `log <tag>: <values>`).
    let o = run_flavor(&dir, &["--verbose", "--bless", "flavor::debug_only_root"]);
    assert_eq!(o.code, 0, "{} {}", o.stdout, o.stderr);
    assert_eq!(summary_of(&o.stdout), "--- 1 passed, 0 failed");
    assert!(
        o.stdout.contains("[FlavorCounter] log d: 42"),
        "the debug log must surface: {}",
        o.stdout
    );
    // --release: the function half is absent from the release artifact —
    // the maincall fails honestly (WP3 ruling: no skip semantics).
    let o = run_flavor(&dir, &["--release", "flavor::debug_only_root"]);
    assert_eq!(o.code, 1);
    assert!(o.stdout.contains("FAILED"), "{}", o.stdout);
}
