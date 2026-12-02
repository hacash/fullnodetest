//! FIX WP9c — acceptance for the read-only tool group: F9.6
//! `fitshc gas-report`. (Golden T9 D4/D6: the F9.7 `--dump-on-fail` flag
//! and the F9.8 `sync-upstream` subcommand are RETIRED — each now falls to
//! the generic unknown-flag / unknown-command error, pinned below; the
//! former dump/sync acceptance suites and their fixtures retired with the
//! surfaces they drove.)
//!
//! Everything runs in scratch directories under `std::env::temp_dir()`, so
//! no repository/corpus file is written. Lock bytes are compared
//! before/after every read-only invocation.

use std::path::{Path, PathBuf};
use std::process::Command;

fn scratch(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("fitshc-wp9c-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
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

fn bytes(path: &Path) -> Vec<u8> {
    std::fs::read(path).unwrap()
}

fn write(path: &Path, text: &str) {
    std::fs::write(path, text).unwrap();
}

// ---------------------------------------------------------------------------
// F9.6 gas-report
// ---------------------------------------------------------------------------

const LOCK_V1_A: &str = "\
# fitshc test lock v1
# fitshc 1.0.0  params mainnet deadbeef  height 100000  kernels 

[a::root_one]
gas = compute 10 resource 20 storage 30
result = ok

[a::root_one#2]
gas = compute 1 resource 2 storage 3
result = ok

[a::root_two]
hac alice = 1:248
result = ok
";

/// A v2-shaped lock with an unknown header chunk, an unknown entry line and
/// an extra `gas` pair — all must be ignored, never rejected (WP4 parallel).
const LOCK_V2_B: &str = "\
# fitshc test lock v2
# fitshc 1.1.0  params mainnet deadbeef  height 100000  kernels aabb  flavor debug  extra chunk

[b::only]
gas = compute 100 resource 200 storage 300 priority 7
revert = require failed: 401
result = ok
";

#[test]
fn gas_report_reads_v1_and_v2_without_writing() {
    let dir = scratch("gas");
    let locks = dir.join("locks");
    std::fs::create_dir_all(&locks).unwrap();
    let p1 = locks.join("one.test.fitsh.lock");
    let p2 = locks.join("two.test.fitsh.lock");
    write(&p1, LOCK_V1_A);
    write(&p2, LOCK_V2_B);
    let before1 = bytes(&p1);
    let before2 = bytes(&p2);

    let out = run(&dir, &["gas-report", "locks", "--json", "--segments"]);
    assert_eq!(out.code, 0, "stderr: {}", out.stderr);
    let doc: serde_json::Value = serde_json::from_str(&out.stdout).expect("parseable JSON");
    assert_eq!(doc["segments"], 4);
    assert_eq!(doc["roots"], 3);

    // v1 file: a::root_one = two segments summed; a::root_two has no gas.
    let files = doc["files"].as_array().unwrap();
    let f1 = files
        .iter()
        .find(|f| f["path"].as_str().unwrap().ends_with("one.test.fitsh.lock"))
        .unwrap();
    let r1 = &f1["roots"][0];
    assert_eq!(r1["id"], "a::root_one");
    assert_eq!(r1["segments"], 2);
    assert_eq!(r1["compute"], 11);
    assert_eq!(r1["resource"], 22);
    assert_eq!(r1["storage"], 33);
    assert_eq!(r1["total"], 66);
    assert_eq!(f1["totals"]["total"], 66);
    assert_eq!(f1["segments"].as_array().unwrap().len(), 3);

    // v2 file: unknown header fields / entry fields ignored.
    let f2 = files
        .iter()
        .find(|f| f["path"].as_str().unwrap().ends_with("two.test.fitsh.lock"))
        .unwrap();
    assert_eq!(f2["roots"][0]["compute"], 100);
    assert_eq!(f2["roots"][0]["resource"], 200);
    assert_eq!(f2["roots"][0]["storage"], 300);
    assert_eq!(f2["totals"]["total"], 600);

    // Grand total and read-only behavior.
    assert_eq!(doc["totals"]["compute"], 111);
    assert_eq!(doc["totals"]["resource"], 222);
    assert_eq!(doc["totals"]["storage"], 333);
    assert_eq!(bytes(&p1), before1);
    assert_eq!(bytes(&p2), before2);
}

#[test]
fn gas_report_text_table_matches_the_json_sums() {
    let dir = scratch("gas-text");
    let p = dir.join("one.test.fitsh.lock");
    write(&p, LOCK_V1_A);
    let out = run(&dir, &["gas-report", "one.test.fitsh.lock", "--segments"]);
    assert_eq!(out.code, 0, "stderr: {}", out.stderr);
    assert!(
        out.stdout
            .contains("gas report: 1 file(s), 2 root(s), 3 segment(s)")
    );
    assert!(out.stdout.contains("a::root_one"));
    assert!(out.stdout.contains("11"));
    assert!(out.stdout.contains("ALL FILES"));
    // Per-segment rows are present with --segments.
    assert!(out.stdout.contains("a::root_one#2"));
    // A directory with no lock files is an explicit error, not an empty table.
    let empty = dir.join("empty");
    std::fs::create_dir_all(&empty).unwrap();
    let out = run(&dir, &["gas-report", "empty"]);
    assert_ne!(out.code, 0);
    assert!(out.stderr.contains("no lock files found"));
}

// ---------------------------------------------------------------------------
// F9.7/F9.8 retired surfaces (golden T9 D4/D6)
// ---------------------------------------------------------------------------

/// T9 D4: `--dump-on-fail` is retired — the flag falls into the test
/// subcommand's generic unknown-flag error (port of golden_cli's pin).
#[test]
fn dump_on_fail_flag_is_retired() {
    let dir = scratch("dump-retired");
    let out = run(
        &dir,
        &[
            "test",
            "whatever.test.fitsh",
            "--state",
            "state.json",
            "--dump-on-fail",
            "dumps",
        ],
    );
    assert_ne!(out.code, 0);
    assert!(
        out.stderr
            .contains("unknown flag '--dump-on-fail' for `fitshc test`"),
        "{}",
        out.stderr
    );
}

/// T9 D6: the retired sync-upstream subcommand answers the generic
/// unknown-command error (port of golden_cli's pin).
#[test]
fn sync_upstream_command_is_retired() {
    let dir = scratch("sync-retired");
    let out = run(&dir, &["sync-upstream", "all"]);
    assert_ne!(out.code, 0);
    assert!(
        out.stderr
            .contains("unknown command 'sync-upstream' (try --help)"),
        "{}",
        out.stderr
    );
}
