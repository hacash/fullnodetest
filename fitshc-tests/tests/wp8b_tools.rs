//! FIX WP8b — CLI/tooling acceptance (F8.1/F8.2/F8.3/F8.8/F8.10/F8.11).
//!
//! Drives the real `fitshc` binary (CARGO_BIN_EXE) against a scratch copy of
//! `tests/wp8b_fixtures/`, so stdout/stderr/exit codes are observed exactly
//! as a user sees them. Locks and reports land in the scratch copy only.
//!
//! T8 sync: locks apply in every mode now (the "no lock read/write" era is
//! gone) — the runs that compare green bless first; a prepare error rides
//! the JUnit document as an `<error>` case (T1).

use std::path::{Path, PathBuf};
use std::process::Command;

fn fixtures_src() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/wp8b_fixtures")
}

fn project(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "fitshc-wp8b-{}-{}-{}",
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
        std::fs::copy(&f, dir.join(f.file_name().unwrap())).unwrap();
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
        .args(args)
        .current_dir(dir)
        .output()
        .expect("run fitshc");
    Out {
        code: out.status.code().unwrap_or(-1),
        stdout: String::from_utf8_lossy(&out.stdout).to_string(),
        stderr: String::from_utf8_lossy(&out.stderr).to_string(),
    }
}

fn run_test(dir: &Path, file: &str, extra: &[&str]) -> Out {
    let mut args = vec!["test", file, "--state", "state.json"];
    args.extend_from_slice(extra);
    run(dir, &args)
}

/// F8.1 — `fitshc test --help` exits 0 and lists the flag surface (the WP3
/// selectors/--json/--debug/--bless/--prune/--locked set included).
#[test]
fn test_help_exits_zero_and_lists_the_flags() {
    let dir = project("help");
    let out = run(&dir, &["test", "--help"]);
    assert_eq!(out.code, 0, "stderr: {}", out.stderr);
    assert!(out.stderr.is_empty(), "help goes to stdout: {}", out.stderr);
    for flag in [
        "--state",
        "--bless",
        "--prune",
        "--locked",
        "--json",
        "--debug",
        "--junit",
        "--sandbox-gas",
        "--dispatch-cap",
        "section::root",
    ] {
        assert!(
            out.stdout.contains(flag),
            "help misses {flag}:\n{}",
            out.stdout
        );
    }
    // -h behaves the same.
    let short = run(&dir, &["test", "-h"]);
    assert_eq!(short.code, 0);
    assert!(short.stdout.contains("--junit"));
}

/// F8.2 — per-test `(Nms)` and the `finished in` total line; the
/// `--- N passed` summary keeps its exact prefix (run-all's extraction).
#[test]
fn timings_and_total_line_are_printed_in_plain_mode() {
    let dir = project("timing");
    // Locks apply in every mode now: the plain runs compare, so bless first.
    let bless = run_test(&dir, "submit.test.fitsh", &["--bless"]);
    assert_eq!(bless.code, 0, "stderr: {}", bless.stderr);
    let out = run_test(&dir, "submit.test.fitsh", &["--debug"]);
    assert_eq!(out.code, 0, "stderr: {}", out.stderr);
    assert!(
        out.stdout.contains("draft_form ... ok ("),
        "missing per-test timing:\n{}",
        out.stdout
    );
    let mut saw_finished = false;
    let mut summary = None;
    for line in out.stdout.lines() {
        if line.starts_with("finished in ") {
            saw_finished = true;
            assert!(line.ends_with('s'), "total line shape: {line}");
        }
        if line.starts_with("--- ") {
            summary = Some(line.to_string());
        }
    }
    assert!(saw_finished, "missing finished-in line:\n{}", out.stdout);
    let summary = summary.expect("summary line");
    // The run-all regex (`--- [0-9]+ passed`) still matches the head.
    let rest = summary.strip_prefix("--- ").unwrap();
    let n: usize = rest
        .split(' ')
        .next()
        .expect("count")
        .parse()
        .expect("numeric passed count");
    assert_eq!(n, 2, "summary: {summary}");
    // `--json` keeps its documented document shape (no timing noise). The
    // bless form is used so the scratch copy gets its lock written (the
    // document is the same shape either way).
    let json = run_test(&dir, "submit.test.fitsh", &["--json", "--bless"]);
    assert_eq!(json.code, 0);
    let doc: serde_json::Value = serde_json::from_str(json.stdout.trim()).expect("json doc");
    assert_eq!(doc["passed"], 2);
}

/// F8.3 — the three canonical error samples: no duplicated path prefix and
/// the directed error text (T9 D7: the Levenshtein "did you mean" suffix is
/// retired — the closed-set listing is the guidance).
#[test]
fn error_reports_are_unified_and_directed() {
    let dir = project("errors");

    let kw = run_test(&dir, "bad_keyword.test.fitsh", &["--debug"]);
    assert_eq!(kw.code, 1);
    assert!(
        kw.stderr.contains("unexpected 'acount'"),
        "keyword sample: {}",
        kw.stderr
    );
    assert!(
        !kw.stderr.contains("did you mean"),
        "the nearest-term hint is retired: {}",
        kw.stderr
    );
    assert_eq!(
        kw.stderr.matches("bad_keyword.test.fitsh").count(),
        2,
        "path prefix count (error line + T1 exit summary): {}",
        kw.stderr
    );

    let hook = run_test(&dir, "bad_hook.test.fitsh", &["--debug"]);
    assert_eq!(hook.code, 1);
    assert!(
        hook.stderr.contains("test.gass is not a test hook"),
        "hook sample: {}",
        hook.stderr
    );
    assert_eq!(hook.stderr.matches("bad_hook.test.fitsh").count(), 2);

    let main = run_test(&dir, "bad_main.test.fitsh", &["--debug"]);
    assert_eq!(main.code, 1);
    assert!(
        main.stderr
            .contains("main.targett references no declared function"),
        "maincall sample: {}",
        main.stderr
    );
    assert_eq!(main.stderr.matches("bad_main.test.fitsh").count(), 2);
}

/// F8.8 — `--junit <path>` writes a JUnit document; escaping keeps it
/// well-formed and the counts/attributes match the run.
#[test]
fn junit_report_is_written_and_well_formed() {
    let dir = project("junit");
    let report = dir.join("report.xml");
    // Locks apply in every mode now: bless first, then the reporting run.
    let bless = run_test(&dir, "submit.test.fitsh", &["--bless"]);
    assert_eq!(bless.code, 0, "stderr: {}", bless.stderr);
    let out = run_test(
        &dir,
        "submit.test.fitsh",
        &["--debug", "--junit", report.to_str().unwrap()],
    );
    assert_eq!(out.code, 0, "stderr: {}", out.stderr);
    let xml = std::fs::read_to_string(&report).expect("junit report");
    assert!(xml.starts_with("<?xml version=\"1.0\" encoding=\"UTF-8\"?>"));
    assert!(xml.contains("tests=\"2\" failures=\"0\" errors=\"0\""));
    assert!(xml.contains("<testsuite name=\"submit.test.fitsh\""));
    assert!(xml.contains("<testcase classname=\"sec\" name=\"draft_form\" time=\""));
    assert!(xml.contains("<testcase classname=\"sec\" name=\"inline_form\" time=\""));
    assert!(xml.trim_end().ends_with("</testsuites>"));
    // Balanced element counts (a minimal well-formedness proxy; the report
    // documents the python3 xml.etree acceptance run).
    assert_eq!(xml.matches("<testcase ").count(), 2);
    assert_eq!(
        xml.matches("</testcase>").count(),
        0,
        "passing cases self-close"
    );
    assert_eq!(xml.matches("<testsuite ").count(), 1);
    assert_eq!(xml.matches("</testsuite>").count(), 1);
    // A failing run records a <failure> element (separate scratch project).
    let dir2 = project("junit-fail");
    let report2 = dir2.join("report.xml");
    let bad = run_test(
        &dir2,
        "bad_main.test.fitsh",
        &["--debug", "--junit", report2.to_str().unwrap()],
    );
    // A prepare failure exits non-zero — and lands IN the document as an
    // `<error>` case now (T1's file-level error law).
    assert_ne!(bad.code, 0);
    assert!(
        bad.stderr
            .contains("main.targett references no declared function")
    );
    let xml2 = std::fs::read_to_string(&report2).expect("junit report (prepare error)");
    assert!(
        xml2.contains("<error"),
        "prepare error must be a suite case: {xml2}"
    );
    assert!(xml2.contains("errors=\"1\""), "{xml2}");

    // A runtime failure (not a prepare failure) yields a <failure> element.
    let dir3 = project("junit-runtime-fail");
    // Invert the fixture's assertion by pointing at a contract-less run: the
    // add_tx maincall fails only if the expected value is wrong; simplest is
    // to write a local failing entry.
    let failing = r#"pragma fitsh 1.0.0

debug sec {
    lib main = 255
    lib test = 254
    account alice
    deploy Counter = { by: alice, gas_max: 60, construct: 0x01 }

    function add_tx() { assert Counter.add(0) == 0 }

    function broken() {
        test.new_tx()
        var r = main.add_tx()
        assert r["ok"]
    }
}
"#;
    std::fs::write(dir3.join("fail.test.fitsh"), failing).unwrap();
    let report3 = dir3.join("report.xml");
    let out3 = run_test(
        &dir3,
        "fail.test.fitsh",
        &["--debug", "--junit", report3.to_str().unwrap()],
    );
    // The F3.2 "debug never exits 1" law is retired (BTP WP3/T8 sync): a
    // failed root — or a missing lock — is non-zero in every flavor. The JUnit
    // document still carries the failure.
    assert_ne!(
        out3.code, 0,
        "--debug keeps the exit contract: {}",
        out3.stderr
    );
    let xml3 = std::fs::read_to_string(&report3).expect("junit report (fail)");
    // T1 (§10.3): a lock mismatch is its own `<failure name="lock">` case, so
    // this scratch run (no lock file) carries two failures — the failing root
    // and the lock.
    assert!(xml3.contains("failures=\"2\""), "{xml3}");
    assert!(xml3.contains("name=\"broken\""), "{xml3}");
    assert!(xml3.contains("name=\"lock\""), "{xml3}");
    assert!(xml3.contains("<failure message="), "{xml3}");
}

/// F8.10 — the inline `test.submit(...)` primitive and the draft form run
/// side by side (old-form cases unchanged).
#[test]
fn submit_primitive_passes_and_draft_form_is_unchanged() {
    let dir = project("submit");
    let bless = run_test(&dir, "submit.test.fitsh", &["--bless"]);
    assert_eq!(bless.code, 0, "stderr: {}", bless.stderr);
    let out = run_test(&dir, "submit.test.fitsh", &["--debug"]);
    assert_eq!(out.code, 0, "stderr: {}", out.stderr);
    assert!(
        out.stdout.contains("sec::draft_form ... ok"),
        "{}",
        out.stdout
    );
    assert!(
        out.stdout.contains("sec::inline_form ... ok"),
        "{}",
        out.stdout
    );
    // Both roots pass in the locked (non-debug) mode as well — bless then
    // compare in the scratch copy.
    let bless = run_test(&dir, "submit.test.fitsh", &["--bless"]);
    assert_eq!(bless.code, 0, "stderr: {}", bless.stderr);
    let locked = run_test(&dir, "submit.test.fitsh", &["--locked"]);
    assert_eq!(locked.code, 0, "stderr: {}", locked.stderr);
    assert!(locked.stdout.contains("--- 2 passed"));
}

/// F8.11 — the entry file's own `contract` block deploys (prelude statement
/// and the runtime `test.deploy` hook), no sibling source needed.
#[test]
fn same_file_contract_deploys_in_prelude_and_at_runtime() {
    let dir = project("selfdep");
    assert!(
        !dir.join("SelfCounter.fitsh").exists(),
        "the fixture must not carry a sibling source"
    );
    let bless = run_test(&dir, "selfdep.test.fitsh", &["--bless"]);
    assert_eq!(bless.code, 0, "stderr: {}", bless.stderr);
    let out = run_test(&dir, "selfdep.test.fitsh", &["--debug"]);
    assert_eq!(out.code, 0, "stderr: {}", out.stderr);
    assert!(
        out.stdout.contains("selfdep::prelude_same_file_ok ... ok"),
        "{}",
        out.stdout
    );
    assert!(
        out.stdout.contains("selfdep::runtime_same_file_ok ... ok"),
        "{}",
        out.stdout
    );
}
