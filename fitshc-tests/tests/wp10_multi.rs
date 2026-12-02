//! FIX WP10 F10.2 — same-tx multi-action minimal form (N2) acceptance.
//!
//! One submission = 1 main call + N transfers (HAC / SAT / asset), packed in a
//! single type-3 transaction in declaration order. Driven through the real
//! `fitshc` binary against a scratch copy of `tests/wp10_fixtures/`.
//!
//! Acceptance (FIX-PLAN WP10 F10.2):
//!   1. main call + transfers both succeed, action count/order as declared
//!      (the order half is pinned in `txbuild::txbuild_tests::*`);
//!   2. a failing main call leaves the transfers without effect (whole-tx
//!      rollback, zero state change);
//!   3. an unaffordable transfer leaves the main call without effect.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

fn fixtures_src() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/wp10_fixtures")
}

/// A fresh scratch copy of the fixture project. F-FLAKE law: the directory
/// is UNIQUE PER CALL (`{tag}-{pid}-{seq}`) — the old fixed
/// `fitshc-wp10-multi-{tag}` path shared the truncate-write window of the
/// fixture copy and the blessed lock with any concurrent run of the same
/// tests (cross-process: two `cargo test` workers collide on the same
/// path; the F-FLAKE root-cause shape), so unique dirs give the
/// write/read pairs zero shared state and fixed content needs no
/// idempotence guarantee (same prescription as the main repo txbuild
/// `fixture()` / testrt `r1_draft_entry`).
fn project(tag: &str) -> PathBuf {
    static SEQ: AtomicU64 = AtomicU64::new(0);
    let dir = std::env::temp_dir().join(format!(
        "fitshc-wp10-multi-{tag}-{}-{}",
        std::process::id(),
        SEQ.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::create_dir_all(&dir).unwrap();
    for entry in std::fs::read_dir(fixtures_src()).unwrap() {
        let f = entry.unwrap().path();
        if f.is_file() {
            std::fs::copy(&f, dir.join(f.file_name().unwrap())).unwrap();
        }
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
        .arg("multi.test.fitsh")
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

/// The `[id]` block body of one lock entry (lines up to the next `[...]`).
fn entry_body<'a>(lock: &'a str, id: &str) -> Option<Vec<&'a str>> {
    let mut out = Vec::new();
    let mut inside = false;
    for line in lock.lines() {
        if let Some(tag) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            if inside {
                return Some(out);
            }
            inside = tag == id;
            continue;
        }
        if inside {
            out.push(line);
        }
    }
    inside.then_some(out)
}

fn blessed_and_locked(tag: &str) -> (PathBuf, String, String) {
    let dir = project(tag);
    let bless = run(&dir, &["--bless"]);
    assert_eq!(bless.code, 0, "{}\n{}", bless.stdout, bless.stderr);
    let lock = std::fs::read_to_string(dir.join("multi.test.fitsh.lock")).expect("lock file");
    let locked = run(&dir, &["--locked"]);
    assert_eq!(locked.code, 0, "{}\n{}", locked.stdout, locked.stderr);
    (dir, bless.stdout, lock)
}

// ---------------------------------------------------------------------------
// 1: one transaction carries the main call AND all transfers
// ---------------------------------------------------------------------------

#[test]
fn maincall_and_attached_transfers_land_in_one_segment() {
    let (_dir, stdout, lock) = blessed_and_locked("ok");
    assert!(stdout.contains("multi::root_multi_ok ... ok"), "{stdout}");
    // The fixture asserts bob's HAC/SAT balances and the contract storage
    // write inside the root: both effects are in the same transaction.
    let body = entry_body(&lock, "multi::root_multi_ok").expect("segment for root_multi_ok");
    let has_hac = body.iter().any(|l| l.starts_with("hac bob "));
    let has_sat = body.iter().any(|l| l.starts_with("sat bob "));
    let has_asset = body.iter().any(|l| l.starts_with("asset bob 36 "));
    let has_storage = body.iter().any(|l| l.starts_with("storage MultiCounter "));
    assert!(
        has_hac && has_sat && has_asset && has_storage,
        "the single segment must carry all three transfers and the main-call write: {body:?}"
    );
    // Exactly one segment: the transfers are not separate transactions.
    assert!(
        entry_body(&lock, "multi::root_multi_ok#2").is_none(),
        "attached transfers must not open a second segment: {lock}"
    );
    // The after-main-call form is the same single-transaction shape.
    assert!(
        stdout.contains("multi::root_post_transfer ... ok"),
        "{stdout}"
    );
    let post = entry_body(&lock, "multi::root_post_transfer").expect("segment");
    assert!(
        post.iter().any(|l| l.starts_with("hac bob "))
            && post.iter().any(|l| l.starts_with("storage MultiCounter ")),
        "the post-main-call transfer rides the same transaction: {post:?}"
    );
    assert!(entry_body(&lock, "multi::root_post_transfer#2").is_none());
}

/// F-FLAKE regression pin (twin of the main repo's
/// `fixture_publication_is_race_free_under_concurrency`): concurrent
/// `project()` calls with the SAME tag must never share a directory, and
/// every published copy must be whole — the old fixed
/// `fitshc-wp10-multi-{tag}` path let one caller's remove+truncate
/// surface under another caller's read.
#[test]
fn project_publication_is_race_free_under_concurrency() {
    let want = std::fs::read(fixtures_src().join("multi.test.fitsh")).expect("fixture source");
    let mut handles = Vec::new();
    for _ in 0..4 {
        handles.push(std::thread::spawn(|| {
            (0..25)
                .map(|_| {
                    let dir = project("race-pin");
                    let copied =
                        std::fs::read(dir.join("multi.test.fitsh")).expect("copied fixture");
                    (dir, copied)
                })
                .collect::<Vec<_>>()
        }));
    }
    let mut dirs: Vec<PathBuf> = Vec::new();
    for h in handles {
        for (dir, copied) in h.join().unwrap() {
            assert_eq!(
                copied,
                want,
                "{}: the copy raced a concurrent rewrite",
                dir.display()
            );
            dirs.push(dir);
        }
    }
    assert_eq!(dirs.len(), 100, "4 threads x 25 calls");
    let unique: std::collections::HashSet<&PathBuf> = dirs.iter().collect();
    assert_eq!(
        unique.len(),
        dirs.len(),
        "100 calls must land in 100 distinct directories"
    );
}

// ---------------------------------------------------------------------------
// 2 + 3: whole-transaction atomicity in both failure directions
// ---------------------------------------------------------------------------

#[test]
fn failing_maincall_rolls_back_the_transfers() {
    let (_dir, stdout, lock) = blessed_and_locked("maincall-fail");
    assert!(
        stdout.contains("multi::root_maincall_fails ... ok"),
        "the negative root asserts: receipt failed, bob unchanged, no storage write: {stdout}"
    );
    // A failed transaction still records a segment (gas + receipt), but it must
    // carry NO state change lines at all.
    let body = entry_body(&lock, "multi::root_maincall_fails").expect("segment");
    assert!(
        !body
            .iter()
            .any(|l| l.starts_with("hac ") || l.starts_with("storage ")),
        "a failed multi-action tx must leave zero state change: {body:?}"
    );
}

#[test]
fn failing_transfer_rolls_back_the_maincall() {
    let (_dir, stdout, lock) = blessed_and_locked("transfer-fail");
    assert!(
        stdout.contains("multi::root_transfer_fails ... ok"),
        "the negative root asserts: receipt failed, bob unchanged, no storage write: {stdout}"
    );
    let body = entry_body(&lock, "multi::root_transfer_fails").expect("segment");
    assert!(
        !body
            .iter()
            .any(|l| l.starts_with("hac ") || l.starts_with("storage ")),
        "an unaffordable transfer must roll the main call back: {body:?}"
    );
}
