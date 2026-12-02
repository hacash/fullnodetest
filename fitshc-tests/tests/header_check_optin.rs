//! Golden T7 C2 regression locks: the cross-contract header/call-check
//! feature is OPT-IN (`--header-check`). With the flag (default off), the
//! three misuse shapes — a call to a missing own function (`self.f`), a
//! parent-less `super.f` and a parent-less `upper.f` — all build; with
//! `--header-check` they must keep reporting all three. The wrong-name /
//! wrong-visibility misuse fails at RUNTIME with the deterministic call
//! dispatch error (see the backend test
//! `t7_c2_wrong_super_call_fails_at_runtime` in `testrt.rs`).

use std::path::{Path, PathBuf};
use std::process::Command;

fn bin() -> &'static str {
    env!("CARGO_BIN_EXE_fitshc")
}

fn project(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("fitshc-hcopt-{tag}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn write(dir: &Path, name: &str, text: &str) {
    std::fs::write(dir.join(name), text).unwrap();
}

/// Run `fitshc build <args..>` with cwd = `dir`; returns (ok, stderr).
fn build(dir: &Path, args: &[&str]) -> (bool, String) {
    let out = Command::new(bin())
        .arg("build")
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap();
    (
        out.status.success(),
        String::from_utf8_lossy(&out.stderr).to_string(),
    )
}

fn expect_default_builds_and_flag_errors(tag: &str, contract: &str, src: &str, err_needle: &str) {
    let dir = project(tag);
    let file = format!("{contract}.fitsh");
    write(&dir, &file, src);

    // Default path: the whole feature is off — the misuse builds.
    let (ok, err) = build(&dir, &[&file]);
    assert!(ok, "default build must not check {tag}: {err}");
    assert!(
        dir.join(format!("target/release/{contract}.code"))
            .is_file(),
        "the artifact must exist"
    );

    // `--header-check`: the whole feature is on, the misuse is a directed
    // compile error naming the problem.
    let (ok, err) = build(&dir, &[&file, "--header-check"]);
    assert!(!ok, "--header-check must keep rejecting {tag}: {err}");
    assert!(err.contains(err_needle), "{tag}: {err}");
}

/// `self.f` on a function this contract does not define: the own-function
/// name check arms only under `--header-check`.
#[test]
fn header_check_rejects_missing_own_function() {
    expect_default_builds_and_flag_errors(
        "self",
        "C",
        "pragma fitsh 1.0.0\ncontract C {\n    function external go(x: bytes) -> bytes {\n        return self.nonexistent(x)\n    }\n}\n",
        "not found in this contract",
    );
}

/// `super.f` without any `inherit`: the parent-set check arms only under
/// `--header-check`.
#[test]
fn header_check_rejects_parentless_super_call() {
    expect_default_builds_and_flag_errors(
        "super",
        "S",
        "pragma fitsh 1.0.0\ncontract S {\n    function external go(x: bytes) -> bytes {\n        return super.helper(x)\n    }\n}\n",
        "declares no parent contracts",
    );
}

/// `upper.f` without any `inherit`: `parents_complete` was vacuously true,
/// so the name lookup fabricated a "not found" error — under the opt-in
/// flag it reports, default builds.
#[test]
fn header_check_rejects_parentless_upper_call() {
    expect_default_builds_and_flag_errors(
        "upper",
        "U",
        "pragma fitsh 1.0.0\ncontract U {\n    function external go(x: bytes) -> bytes {\n        return upper.ghost(x)\n    }\n}\n",
        "not found in this contract or its parent contracts",
    );
}
