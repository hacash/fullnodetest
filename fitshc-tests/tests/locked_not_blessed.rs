//! BTP-T9 (T7 §10.9, found by the corpus run): `, N not blessed` is a
//! BLESS-only summary suffix. A plain or `--locked` run writes no lock, so a
//! failed root there must not produce the count — the report used to take
//! `failed_bases.len()` unconditionally and every red `--locked` run printed
//! `, 1 not blessed` (and carried `"not_blessed": 1` in its JSON document).
//!
//! Drives the REAL binary (`env!("CARGO_BIN_EXE_fitshc")`) so the assertion
//! covers the renderers too: the plain-text summary line and the conditional
//! JSON key.
//!
//! `--bless` keeps the T7 law: the failed root is withheld and counted.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::Value;

/// Self-deleting temp dir (no tempfile dev-dependency).
struct Scratch(PathBuf);

impl Scratch {
    fn new(tag: &str) -> Scratch {
        let base = std::env::temp_dir().join(format!(
            "fitshc-not-blessed-{tag}-{}-{}",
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

    /// Write the two-file fixture (state + one section, two roots; `red`
    /// fails on purpose).
    fn fixture(&self) {
        fs::write(
            self.0.join("state.json"),
            r#"{
    "height": 100000,
    "author": "1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9",
    "balances": { "alice": { "hac": "100:248" } },
    "storage": {}
}"#,
        )
        .expect("state fixture");
        fs::write(
            self.0.join("pick.test.fitsh"),
            r#"pragma fitsh 1.0.0
debug pick {
    lib main = 255
    lib test = 254
    account alice = "t7-alice"

    function green() {
        test.advance(1)
    }

    function red() {
        require 1, false
    }
}
"#,
        )
        .expect("test fixture");
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn run(scratch: &Scratch, extra: &[&str]) -> Output {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_fitshc"));
    cmd.current_dir(scratch.path())
        .arg("test")
        .arg("pick.test.fitsh")
        .arg("--state")
        .arg("state.json")
        .arg("--debug")
        .args(extra);
    cmd.output().expect("spawn the fitshc binary")
}

fn stdout_of(out: &Output) -> String {
    String::from_utf8_lossy(&out.stdout).into_owned()
}

#[test]
fn locked_run_never_reports_not_blessed() {
    // ---- --locked: red root, no lock file -> mismatch, NO not-blessed ----
    let scratch = Scratch::new("locked");
    scratch.fixture();
    let out = run(&scratch, &["--locked"]);
    assert!(!out.status.success(), "the red root must fail the run");
    let stdout = stdout_of(&out);
    assert!(
        stdout.contains("1 failed"),
        "summary counts the failure:\n{stdout}"
    );
    assert!(
        stdout.contains("1 lock mismatch"),
        "summary counts the mismatch:\n{stdout}"
    );
    assert!(
        !stdout.contains("not blessed"),
        "a --locked run must not print `not blessed`:\n{stdout}"
    );

    // ---- the same under --json: the conditional key is absent at both
    // levels (per file and in the totals) ----
    let out = run(&scratch, &["--locked", "--json"]);
    assert!(!out.status.success());
    let stdout = stdout_of(&out);
    let doc: Value = serde_json::from_str(&stdout).expect("stdout is one JSON document");
    assert!(
        doc.get("not_blessed").is_none(),
        "no top-level key: {stdout}"
    );
    let file = &doc["files"][0];
    assert!(
        file.get("not_blessed").is_none(),
        "no per-file key: {stdout}"
    );
    assert_eq!(file["failed"], serde_json::json!(1));

    // ---- --bless keeps the T7 law: withheld root counted ----
    let blessed = Scratch::new("bless");
    blessed.fixture();
    let out = run(&blessed, &["--bless"]);
    assert!(
        !out.status.success(),
        "a bless with a failed root stays red"
    );
    let stdout = stdout_of(&out);
    assert!(
        stdout.contains(", 1 not blessed"),
        "a bless that withheld the failed root says so:\n{stdout}"
    );

    let out = run(&blessed, &["--bless", "--json"]);
    assert!(!out.status.success());
    let stdout = stdout_of(&out);
    let doc: Value = serde_json::from_str(&stdout).expect("stdout is one JSON document");
    assert_eq!(doc["not_blessed"], serde_json::json!(1), "{stdout}");
    assert_eq!(
        doc["files"][0]["not_blessed"],
        serde_json::json!(1),
        "{stdout}"
    );
}
