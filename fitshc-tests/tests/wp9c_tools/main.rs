//! Gas-report aggregation and read-only behavior with ordinary and extended locks.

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
        .args(["--address-policy", "35:0:1:5"])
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

const LOCK_PLAIN: &str = "\
# fitshc test lock
# fitshc params mainnet deadbeef  height 100000  kernels   guard L2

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

/// A lock with an unknown header chunk, an unknown entry line and
/// an extra `gas` pair — all must be ignored, never rejected.
const LOCK_EXTRA: &str = "\
# fitshc test lock
# fitshc params mainnet deadbeef  height 100000  kernels aabb  guard L2  flavor debug  extra chunk

[b::only]
gas = compute 100 resource 200 storage 300 priority 7
future entry = additional detail
result = ok
";

#[test]
fn gas_report_reads_plain_and_extended_locks_without_writing() {
    let dir = scratch("gas");
    let locks = dir.join("locks");
    std::fs::create_dir_all(&locks).unwrap();
    let p1 = locks.join("one.test.fitsh.lock");
    let p2 = locks.join("two.test.fitsh.lock");
    write(&p1, LOCK_PLAIN);
    write(&p2, LOCK_EXTRA);
    let before1 = bytes(&p1);
    let before2 = bytes(&p2);

    let out = run(&dir, &["gas-report", "locks", "--json", "--segments"]);
    assert_eq!(out.code, 0, "stderr: {}", out.stderr);
    let doc: serde_json::Value = serde_json::from_str(&out.stdout).expect("parseable JSON");
    assert_eq!(doc["segments"], 4);
    assert_eq!(doc["roots"], 3);

    // First file: a::root_one = two segments summed; a::root_two has no gas.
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

    // Second file: unknown header fields / entry fields ignored.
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
fn gas_report_rejects_noncanonical_magic_without_writing() {
    let dir = scratch("gas-header");
    let path = dir.join("invalid.test.fitsh.lock");
    let input = LOCK_PLAIN.replacen("# fitshc test lock", "# fitshc test lock extra", 1);
    write(&path, &input);
    let out = run(&dir, &["gas-report", "invalid.test.fitsh.lock", "--json"]);
    assert_eq!(out.code, 1, "{}", out.stderr);
    assert!(
        out.stderr.contains("not a fitshc lock file"),
        "{}",
        out.stderr
    );
    assert_eq!(bytes(&path), input.as_bytes());
}

#[test]
fn gas_report_text_table_matches_the_json_sums() {
    let dir = scratch("gas-text");
    let p = dir.join("one.test.fitsh.lock");
    write(&p, LOCK_PLAIN);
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
