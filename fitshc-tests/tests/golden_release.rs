//! IA-GOLD-02: the `--release` flavor half of the golden pack.
//!
//! `release.test.fitsh` pins App.tag's RELEASE variant (topic `rel`), so it
//! must never join the pack's `[test] files`: under the default debug
//! flavor the deployed App artifact strips the release variant, the hook
//! logs `dbg` instead and the root is red BY DESIGN. This file pins both
//! properties against the REAL binary, plus the zero-drift parity of the
//! committed `release.test.fitsh.release.lock` (the flavor picks the
//! `<file>.release.lock` name).
//!
//! Golden-pack law (see tests/golden/README.md): bless before commit, and
//! `--locked` must stay green afterwards.

use std::path::PathBuf;
use std::process::{Command, Output};

use fitshc::fitshcfg::{TomlFlavor, load_flavored};

fn golden_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/golden")
}

fn run_test(extra: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_fitshc"))
        .current_dir(golden_dir())
        .args(["test", "release.test.fitsh", "--state", "state.json"])
        .args(extra)
        .output()
        .expect("spawn the fitshc binary")
}

fn stdout_of(out: &Output) -> String {
    String::from_utf8_lossy(&out.stdout).into_owned()
}

#[test]
fn release_flavor_runs_the_rel_half() {
    let out = run_test(&["--release"]);
    assert!(
        out.status.success(),
        "the release run must be green:\n{}",
        stdout_of(&out)
    );
    let stdout = stdout_of(&out);
    assert!(stdout.contains("Release::release_tag ... ok"), "{stdout}");
    assert!(stdout.contains("1 passed"), "{stdout}");
    assert!(!stdout.contains("0x646267"), "no dbg topic under --release");
}

#[test]
fn release_entry_stays_locked() {
    // The committed release lock must match a rerun byte-for-byte (zero
    // drift): the flavor resolves the `<file>.release.lock` name.
    let lock = golden_dir().join("release.test.fitsh.release.lock");
    assert!(
        lock.is_file(),
        "the release lock must be committed: {lock:?}"
    );
    let out = run_test(&["--release", "--locked"]);
    assert!(
        out.status.success(),
        "--release --locked must be green:\n{}",
        stdout_of(&out)
    );
}

#[test]
fn release_entry_is_red_under_the_default_debug_flavor() {
    // Why this entry may not join [test] files: the debug run deploys the
    // debug artifact — the `rel` variant is stripped, the log says `dbg`
    // and the expect_log("rel") hook faults the root.
    let out = run_test(&[]);
    assert!(
        !out.status.success(),
        "the debug run must stay red:\n{}",
        stdout_of(&out)
    );
    let stdout = stdout_of(&out);
    assert!(stdout.contains("1 failed"), "{stdout}");
    assert!(
        stdout.contains("no log matches"),
        "the miss must be the expect_log hook:\n{stdout}"
    );
    assert!(stdout.contains("log App dbg 1"), "{stdout}");
}

#[test]
fn release_entry_is_not_in_the_pack_test_files() {
    // The pack expansion (either flavor) must never pick the entry up —
    // `fitshc test <dir>` runs only the five debug entries.
    for flavor in [TomlFlavor::Debug, TomlFlavor::Release] {
        let cfg = load_flavored(&golden_dir(), flavor).expect("fitsh.toml");
        let names: Vec<String> = cfg
            .test_files
            .iter()
            .map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
            .collect();
        assert!(
            !names.iter().any(|n| n == "release.test.fitsh"),
            "{flavor:?} pack expansion must not run the release entry: {names:?}"
        );
    }
}
