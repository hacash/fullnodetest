//! FIX WP9b — CLI-level acceptance for the smooth-package additions
//! (FIX-PLAN WP9b F9.1 `test.fee`, F9.2 `test.expect_log`, F9.5
//! `test.advance_to`).
//!
//! Every test drives the real `fitshc` binary (CARGO_BIN_EXE) against a
//! scratch copy of `tests/wp9b_fixtures/`, so exit codes and the lock
//! surface are observed exactly as run-all sees them. The repository is
//! never written (locks land in the scratch copy); the fixture's green and
//! negative roots are run through selectors.

use std::path::{Path, PathBuf};
use std::process::Command;

fn fixtures_src() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/wp9b_fixtures")
}

/// A fresh scratch copy of the fixture project (locks never touch the repo).
fn project(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "fitshc-wp9b-{}-{}-{}",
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
        .arg("wp9b.test.fitsh")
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
    std::fs::read_to_string(dir.join("wp9b.test.fitsh.lock")).expect("lock file")
}

/// The lock block of one `[id]` entry, without the following blank line.
fn block<'a>(lock: &'a str, id: &str) -> &'a str {
    let marker = format!("[{id}]");
    let start = lock
        .find(&marker)
        .unwrap_or_else(|| panic!("lock entry {id} missing:\n{lock}"));
    let rest = &lock[start..];
    let end = rest.find("\n\n").map(|p| p + 1).unwrap_or(rest.len());
    &rest[..end]
}

/// The fixture author (state.json) receives the transaction fee.
const AUTHOR: &str = "1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9";

// ---------------------------------------------------------------------------
// F9.1 — fee is configurable per envelope draft
// ---------------------------------------------------------------------------

#[test]
fn fee_hook_changes_the_paid_fee_and_new_tx_resets_it() {
    let dir = project("fee");
    // Bless both green fee roots (per-root bless; the second merges).
    let o = run(&dir, &["--bless", "wp9b::root_fee"]);
    assert_eq!(o.code, 0, "{}\n{}", o.stdout, o.stderr);
    let o = run(&dir, &["--bless", "wp9b::root_fee_reset"]);
    assert_eq!(o.code, 0, "{}\n{}", o.stdout, o.stderr);

    let lock = lock_text(&dir);
    let fee = block(&lock, "wp9b::root_fee");
    // `1:250` = 100 HAC = 10^10 zhu. The author collects exactly the
    // declared fee: 1 zhu (1:240) → 1 + 10^10 zhu (10000000001:240).
    assert!(
        fee.contains(&format!("hac {AUTHOR} 1:240 -> 10000000001:240")),
        "custom fee line must carry 1:250:\n{fee}"
    );
    // The same run's `by` account pays the fee plus the protocol gas burn
    // (the start balance is the post-prelude state; the prelude deploy's
    // cost shape moved with the T4/T6 deploy path).
    assert!(fee.contains("hac alice 9999999999175999:240 -> "), "{fee}");
    // T4 sync: the parameterized maincall submits burn+template —
    // compute +3 / resource +9 over the folded-payload shape; the
    // END-tail law (plan §function-body-ending) takes one compute unit back off
    // the template body (was compute 112 under the PNIL+RET tail).
    assert!(
        fee.contains("gas = compute 111 resource 54 storage 15"),
        "{fee}"
    );

    // test.new_tx() reset: the second root uses the default 1:240 again.
    let reset = block(&lock, "wp9b::root_fee_reset");
    assert!(
        reset.contains(&format!("hac {AUTHOR} 1:240 -> 2:240")),
        "new_tx must restore the default 1:240 fee:\n{reset}"
    );
}

#[test]
fn insufficient_fee_fails_whole_tx_with_zero_state_change() {
    let dir = project("fee-insufficient");
    let o = run(&dir, &["--bless", "wp9b::root_fee_insufficient"]);
    // The root passes: it asserts the receipt failure and the unchanged
    // balances/height (the failed submit measured its own failure).
    assert_eq!(o.code, 0, "{}\n{}", o.stdout, o.stderr);
    let lock = lock_text(&dir);
    let entry = block(&lock, "wp9b::root_fee_insufficient");
    // Zero-state: the set balance is the only ledger line (no fee movement
    // and no gas burn survive the discard), and the receipt is a revert.
    assert!(entry.contains("hac alice = 5:240"), "{entry}");
    assert!(
        !entry.contains(" -> "),
        "a discarded tx must leave no ledger movement:\n{entry}"
    );
    assert!(
        entry.contains("gas = compute 0 resource 0 storage 0"),
        "a discarded tx burns zero gas in the lock:\n{entry}"
    );
    assert!(!entry.contains(&format!("hac {AUTHOR}")), "{entry}");
    assert!(entry.contains("result = ok"), "{entry}");
    // The discarded submit's revert reason renders on its own line.
    assert!(entry.contains("revert = address "), "{entry}");
}

// ---------------------------------------------------------------------------
// F9.2 — test.expect_log
// ---------------------------------------------------------------------------

#[test]
fn expect_log_matches_a_successful_transaction_log() {
    let dir = project("log-hit");
    let o = run(&dir, &["--bless", "wp9b::root_expect_log_hit"]);
    assert_eq!(o.code, 0, "{}\n{}", o.stdout, o.stderr);
    let lock = lock_text(&dir);
    let entry = block(&lock, "wp9b::root_expect_log_hit");
    // `log("Deposit", 123)` — the topic renders as TEXT when the bytes are
    // printable (the render law the corpus snapshot predates).
    assert!(entry.contains("log Depot Deposit 123"), "{entry}");
}

#[test]
fn expect_log_sees_the_logs_of_a_failed_transaction() {
    let dir = project("log-failed");
    let o = run(&dir, &["--bless", "wp9b::root_expect_log_failed_tx"]);
    assert_eq!(o.code, 0, "{}\n{}", o.stdout, o.stderr);
    let lock = lock_text(&dir);
    let entry = block(&lock, "wp9b::root_expect_log_failed_tx");
    // The tx reverted (gas 0/0/0 on the lock segment) yet `BeforeBoom 7`
    // was captured before SimChain discarded the child draft.
    assert!(
        entry.contains("gas = compute 0 resource 0 storage 0"),
        "{entry}"
    );
    assert!(entry.contains("log Depot BeforeBoom 7"), "{entry}");
    assert!(entry.contains("result = ok"), "{entry}");
}

#[test]
fn expect_log_miss_fails_the_root_and_prints_the_actual_logs() {
    let dir = project("log-miss");
    let o = run(&dir, &["--bless", "wp9b::root_expect_log_miss"]);
    assert_eq!(o.code, 1, "{}\n{}", o.stdout, o.stderr);
    assert!(
        o.stdout.contains("wp9b::root_expect_log_miss ... FAILED"),
        "{}",
        o.stdout
    );
    assert!(
        o.stdout.contains("test.expect_log: no log matches"),
        "{}",
        o.stdout
    );
    // The diagnostic lists the logs actually observed in this root (the
    // printable topic renders as text; the filters echo in brackets).
    assert!(
        o.stdout.contains("actual logs: log Depot Deposit 123"),
        "{}",
        o.stdout
    );
}

#[test]
fn expect_log_accepts_the_debug_text_topic() {
    // Under --debug the log decoder renders printable bytes as text
    // ("Deposit" instead of 0x4465...). expect_log accepts BOTH forms, so
    // the same root pattern matches the debug observation too.
    let dir = project("log-debug");
    // Locks apply in every mode now: bless under the same debug flavor,
    // then the debug run compares green. T8 sync: `--debug` now names the
    // FLAVOR only — the live `[emitter] log tag: parts` surface is `--verbose`.
    let bless = run(
        &dir,
        &[
            "--debug",
            "--verbose",
            "--bless",
            "wp9b::root_expect_log_hit",
        ],
    );
    assert_eq!(bless.code, 0, "{}\n{}", bless.stdout, bless.stderr);
    let o = run(&dir, &["--debug", "--verbose", "wp9b::root_expect_log_hit"]);
    assert_eq!(o.code, 0, "{}\n{}", o.stdout, o.stderr);
    assert!(
        o.stdout.contains("wp9b::root_expect_log_hit ... ok"),
        "{}",
        o.stdout
    );
    assert!(
        o.stdout.contains("[Depot] log Deposit: 123"),
        "{}",
        o.stdout
    );
}

// ---------------------------------------------------------------------------
// F9.5 — test.advance_to
// ---------------------------------------------------------------------------

#[test]
fn advance_to_lands_exactly_on_the_target_height() {
    let dir = project("advance");
    let o = run(&dir, &["--bless", "wp9b::root_advance_to"]);
    assert_eq!(o.code, 0, "{}\n{}", o.stdout, o.stderr);
    let lock = lock_text(&dir);
    // The submit moved 99999 → 100000, then advance_to(100000 + 5).
    let advance = block(&lock, "wp9b::root_advance_to#2");
    assert!(advance.contains("height 100005"), "{advance}");
}

#[test]
fn advance_to_the_past_is_an_explicit_error() {
    let dir = project("advance-past");
    let o = run(&dir, &["--bless", "wp9b::root_advance_to_past"]);
    assert_eq!(o.code, 1, "{}\n{}", o.stdout, o.stderr);
    assert!(
        o.stdout.contains("wp9b::root_advance_to_past ... FAILED"),
        "{}",
        o.stdout
    );
    assert!(
        o.stdout
            .contains("test.advance_to: target height 99998 is below the current height 99999"),
        "{}",
        o.stdout
    );
}
