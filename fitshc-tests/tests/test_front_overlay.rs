//! IA-TESTFR-01: the test track anchors its fitsh.toml reads to the DEBUG
//! overlay — state, the compile-side [src]/[addr]/[const] and the rewrite
//! switches all come from the SAME overlay (`fitsh.debug.toml`), so a
//! `fitsh.release.toml` difference key can never split them. `--release`
//! decides ONLY which of the dbg/rel build artifacts deploys and executes
//! (and the `<file>.release.lock` name).
//!
//! Pinned against the REAL binary on a fixture whose overlays disagree on
//! two keys:
//! - `[test] state`: debug → `state-debug.json` (alice 1000 HAC), release →
//!   `state-release.json` (alice 7 HAC). The `State` section asserts the
//!   debug figure — red if the release overlay's state were read.
//! - `[src] Ctr`: debug → `ctr-debug.fitsh` (logs `dbg`), release →
//!   `ctr-rel.fitsh` (logs `rel`). The `SrcMap` section expects `dbg` — red
//!   if the compile read the release overlay.
//! The `Flavor` section pins the other half of the contract (the G1 law):
//! under `--release` the RELEASE artifact deploys (its `rel` variant logs
//! `rel`), under the default debug flavor the debug artifact deploys and
//! the same root is red BY DESIGN.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn fixture_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("fitshc-overlay-contract-{tag}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn write(dir: &Path, name: &str, text: &str) {
    std::fs::write(dir.join(name), text).expect("write fixture file");
}

/// The fixture pack: base toml, disagreeing overlays, two state files,
/// two [src] variants of Ctr, the dbg/rel-variant contract V, and the
/// three-section entry.
fn build_fixture(tag: &str) -> PathBuf {
    let dir = fixture_dir(tag);
    write(
        &dir,
        "fitsh.toml",
        r#"[addr]
Ctr = "ZYrR5xoGyXhaqt7y2fCUkeqNRRjBBUZiV"
V = "QLbz7JHiBTtN3dkzAjuaRhnUFLgybGJom"

[src]
V = "v.fitsh"
"#,
    );
    // The overlay difference keys: state and src BOTH disagree.
    write(
        &dir,
        "fitsh.debug.toml",
        r#"[test]
state = "state-debug.json"

[src]
Ctr = "ctr-debug.fitsh"
"#,
    );
    write(
        &dir,
        "fitsh.release.toml",
        r#"[test]
state = "state-release.json"

[src]
Ctr = "ctr-rel.fitsh"
"#,
    );
    write(
        &dir,
        "state-debug.json",
        r#"{
  "height": 100000,
  "author": "1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9",
  "balances": {
    "alice": { "hac": "1000:248" }
  },
  "storage": {}
}
"#,
    );
    write(
        &dir,
        "state-release.json",
        r#"{
  "height": 100000,
  "author": "1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9",
  "balances": {
    "alice": { "hac": "7:248" }
  },
  "storage": {}
}
"#,
    );
    write(
        &dir,
        "ctr-debug.fitsh",
        r#"pragma fitsh 1.0.0
contract Ctr {
    function external tag() {
        log("dbg", 1)
    }
}
"#,
    );
    write(
        &dir,
        "ctr-rel.fitsh",
        r#"pragma fitsh 1.0.0
contract Ctr {
    function external tag() {
        log("rel", 1)
    }
}
"#,
    );
    write(
        &dir,
        "v.fitsh",
        r#"pragma fitsh 1.0.0
contract V {
    function external debug tag() {
        log("dbg", 1)
    }
    function external release tag() {
        log("rel", 1)
    }
}
"#,
    );
    write(
        &dir,
        "ov.test.fitsh",
        r#"pragma fitsh 1.0.0

debug State {
    lib main = 255
    lib test = 254
    account alice = "golden-alice"

    function stateroot() {
        assert hac_to_zhu(test.balance_hac(alice)) == 100000000000
    }
}

debug SrcMap {
    lib main = 255
    lib test = 254
    account alice = "golden-alice"

    deploy Ctr = { by: alice, gas_max: 99 }

    function ctr_tag() {
        Ctr.tag()
    }

    function srcroot() {
        test.by(alice)
        test.gas(99)
        var r = main.ctr_tag()
        assert r["ok"]
        test.expect_log("dbg")
    }
}

debug Flavor {
    lib main = 255
    lib test = 254
    account alice = "golden-alice"

    deploy V = { by: alice, gas_max: 99 }

    function tx_tag() {
        V.tag()
    }

    function flavorroot() {
        test.by(alice)
        test.gas(99)
        var r = main.tx_tag()
        assert r["ok"]
        test.expect_log("rel")
    }
}
"#,
    );
    dir
}

fn run_test(dir: &Path, extra: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_fitshc"))
        .current_dir(dir)
        .args(["test", "ov.test.fitsh"])
        .args(extra)
        .output()
        .expect("spawn the fitshc binary")
}

fn stdout_of(out: &Output) -> String {
    String::from_utf8_lossy(&out.stdout).into_owned()
}

/// `test --release`: state AND compile both read the Debug overlay, so all
/// three sections are green — the release overlay's disagreeing `[test]
/// state` and `[src]` keys never take effect on the test track.
#[test]
fn release_run_anchors_toml_reads_to_the_debug_overlay() {
    let dir = build_fixture("release");
    // A run always reads the flavor's lock file (a missing one is a
    // mismatch), so seed the `<file>.release.lock` first.
    run_test(&dir, &["--release", "--bless"]);
    let out = run_test(&dir, &["--release"]);
    let stdout = stdout_of(&out);
    assert!(
        out.status.success(),
        "the --release run must be green with every toml read Debug-anchored:\n{stdout}"
    );
    assert!(stdout.contains("3 passed"), "{stdout}");
    assert!(
        stdout.contains("State::stateroot ... ok"),
        "the state came from the debug overlay's state-debug.json: {stdout}"
    );
    assert!(
        stdout.contains("SrcMap::srcroot ... ok"),
        "the compile came from the debug overlay's [src] Ctr: {stdout}"
    );
    assert!(
        stdout.contains("Flavor::flavorroot ... ok"),
        "--release still deploys the release artifact: {stdout}"
    );
}

/// The default debug flavor keeps the G1 law: the debug artifact deploys,
/// the `rel`-expecting root is red BY DESIGN while the debug-overlay reads
/// (state, src) stay green.
#[test]
fn debug_run_deploys_the_debug_artifact_and_stays_debug_anchored() {
    let dir = build_fixture("debug");
    // Seed `<file>.lock`. The Flavor root is red by design, so the bless
    // withholds it (`, 1 not blessed`) — its seeding status is irrelevant.
    run_test(&dir, &["--bless"]);
    let out = run_test(&dir, &[]);
    let stdout = stdout_of(&out);
    assert!(
        !out.status.success(),
        "the debug run must stay red on the rel-expecting root:\n{stdout}"
    );
    assert!(stdout.contains("2 passed"), "{stdout}");
    assert!(stdout.contains("1 failed"), "{stdout}");
    assert!(
        stdout.contains("no log matches"),
        "the miss must be the expect_log hook:\n{stdout}"
    );
}
