//! FIX WP10 F10.1 — contract-update chain (N1) acceptance.
//!
//! Drives the real `fitshc` binary (CARGO_BIN_EXE) against a scratch copy of
//! `tests/wp10_fixtures/`, so lock output, exit codes and stderr are observed
//! exactly as `run-all` sees them. No repo file is written (locks land in the
//! scratch copy).
//!
//! Acceptance (FIX-PLAN WP10 F10.1):
//!   1. structural edit -> the `Change` hook is called (storage/receipt proof);
//!   2. purely additive edit -> the `Append` hook is called;
//!   3. unauthorized update -> transaction fails, zero state change;
//!   4. edition / behavior change is observable (lock `edition` line +
//!      post-update call behavior).

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

fn fixtures_src() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/wp10_fixtures")
}

/// A fresh scratch copy of the fixture project (locks never touch the
/// repo). F-FLAKE law: the directory is UNIQUE PER CALL
/// (`{tag}-{pid}-{seq}`) — the old fixed `fitshc-wp10-update-{tag}` path
/// shared the truncate-write window of the fixture copy and the blessed
/// lock with any concurrent run of the same tests (cross-process: two
/// `cargo test` workers collide on the same path; the F-FLAKE root-cause
/// shape), so unique dirs give the write/read pairs zero shared state and
/// fixed content needs no idempotence guarantee (same prescription as the
/// main repo txbuild `fixture()` / testrt `r1_draft_entry`).
fn project(tag: &str) -> PathBuf {
    static SEQ: AtomicU64 = AtomicU64::new(0);
    let dir = std::env::temp_dir().join(format!(
        "fitshc-wp10-update-{tag}-{}-{}",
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
        .arg("upd.test.fitsh")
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

fn lock_text(dir: &Path) -> String {
    std::fs::read_to_string(dir.join("upd.test.fitsh.lock")).expect("lock file")
}

/// The blessed + locked run must both be green (`--locked` re-checks the very
/// entries the run produced).
fn blessed_and_locked(tag: &str) -> (PathBuf, String, String) {
    let dir = project(tag);
    let bless = run(&dir, &["--bless"]);
    assert_eq!(bless.code, 0, "{}\n{}", bless.stdout, bless.stderr);
    let lock = lock_text(&dir);
    let locked = run(&dir, &["--locked"]);
    assert_eq!(locked.code, 0, "{}\n{}", locked.stdout, locked.stderr);
    (dir, bless.stdout, lock)
}

// ---------------------------------------------------------------------------
// 1 + 2: Change vs Append hook classification
// ---------------------------------------------------------------------------

#[test]
fn structural_edit_calls_the_change_hook_and_additive_edit_calls_append() {
    let (_dir, stdout, _lock) = blessed_and_locked("hooks");
    // The roots assert the hook bookkeeping themselves:
    //   root_change : change_hits == 1, append_hits == 0, version == 2
    //   root_append : append_hits == 1, change_hits == 0, version == 1,
    //                 the appended `triple` is callable
    assert!(stdout.contains("upd::root_change ... ok"), "{stdout}");
    assert!(stdout.contains("upd::root_append ... ok"), "{stdout}");
    assert!(
        stdout.contains("--- 4 passed, 0 failed"),
        "all four roots must pass: {stdout}"
    );
}

/// F-FLAKE regression pin (twin of the main repo's
/// `fixture_publication_is_race_free_under_concurrency`): concurrent
/// `project()` calls with the SAME tag must never share a directory, and
/// every published copy must be whole — the old fixed
/// `fitshc-wp10-update-{tag}` path let one caller's remove+truncate
/// surface under another caller's read.
#[test]
fn project_publication_is_race_free_under_concurrency() {
    let want = std::fs::read(fixtures_src().join("upd.test.fitsh")).expect("fixture source");
    let mut handles = Vec::new();
    for _ in 0..4 {
        handles.push(std::thread::spawn(|| {
            (0..25)
                .map(|_| {
                    let dir = project("race-pin");
                    let copied = std::fs::read(dir.join("upd.test.fitsh")).expect("copied fixture");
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
// 3: unauthorized updates (owner check + hookless contract)
// ---------------------------------------------------------------------------

#[test]
fn unauthorized_update_fails_with_zero_state_change() {
    let (dir, stdout, _lock) = blessed_and_locked("unauth");
    assert!(
        stdout.contains("upd::root_unauthorized ... ok"),
        "the non-owner update must fail at the Change hook: {stdout}"
    );
    assert!(
        stdout.contains("upd::root_no_authorization ... ok"),
        "a hookless contract has no authorizing hook: {stdout}"
    );
    // The negative roots submit failed receipts; the exact text is asserted in
    // the fixture (`require failed: 71u8` — the Change hook's owner check).
    // The lock records only successful segments' state changes, so an absent
    // `edition` line for the failed roots is the zero-state-change proof.
    let lock = lock_text(&dir);
    let editions: Vec<&str> = lock.lines().filter(|l| l.starts_with("edition ")).collect();
    assert_eq!(
        editions.len(),
        2,
        "only the two successful updates may change an edition: {lock}"
    );
}

// ---------------------------------------------------------------------------
// 4: edition + behavior observability
// ---------------------------------------------------------------------------

#[test]
fn edition_and_behavior_changes_are_observable_in_the_lock() {
    let (_dir, stdout, lock) = blessed_and_locked("edition");
    // Edition: the 0xca contract-edition record carries revision old -> new.
    let editions: Vec<&str> = lock.lines().filter(|l| l.starts_with("edition ")).collect();
    assert_eq!(
        editions,
        vec!["edition UpdCounter 0 -> 1", "edition UpdCounter 0 -> 1"],
        "each successful update bumps the stored revision: {lock}"
    );
    // Behavior: the structural-update root ran the updated `add` (doubling)
    // through a main call and read the result back through a view.
    assert!(stdout.contains("upd::root_change ... ok"), "{stdout}");
    // Hook bookkeeping is a storage change inside the same lock segment.
    assert!(
        lock.contains("storage UpdCounter 0x06 = 0 -> 1")
            || lock.contains("storage UpdCounter 0x06"),
        "the Change hook's write must be recorded: {lock}"
    );
}
