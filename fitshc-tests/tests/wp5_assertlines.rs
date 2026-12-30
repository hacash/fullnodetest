//! Assertion locations and guard policy through the CLI.

use std::path::{Path, PathBuf};
use std::process::Command;

fn fixtures_src() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/wp5_fixtures")
}

/// A fresh scratch copy of the fixture project (locks never touch the repo).
fn project(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "fitshc-wp5-{}-{}-{}",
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

#[derive(Debug)]
struct Out {
    code: i32,
    stdout: String,
    stderr: String,
}

fn run(dir: &Path, file: &str, args: &[&str]) -> Out {
    let out = Command::new(env!("CARGO_BIN_EXE_fitshc"))
        .args(["--address-policy", "35:0:1:5"])
        .arg("test")
        .arg(file)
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

fn write_toml(dir: &Path, text: &str) {
    std::fs::write(dir.join("fitsh.toml"), text).unwrap();
}

fn lock_path(dir: &Path, file: &str) -> PathBuf {
    dir.join(format!("{file}.lock"))
}

/// The fixture's contract source lines the receipts must name: the assert at
/// line 6 (Wp5Contract.check) and the abort at line 10 (Wp5Contract.die).
/// Pinned here so fixture drift fails loudly instead of silently changing
/// what the receipt assertions mean.
#[test]
fn fixture_contract_lines_are_pinned() {
    let src = std::fs::read_to_string(fixtures_src().join("Wp5Contract.fitsh")).unwrap();
    let lines: Vec<&str> = src.lines().collect();
    assert_eq!(
        lines.get(5).map(|l| l.trim()),
        Some("assert x == 1"),
        "Wp5Contract.fitsh:6 must stay the assert"
    );
    assert_eq!(
        lines.get(9).map(|l| l.trim()),
        Some("abort"),
        "Wp5Contract.fitsh:10 must stay the abort"
    );
}

/// The source-line receipt is the law with the switch OFF: the fixture's
/// `require failed: 6u8` / `10u8` (contract lines 6 / 10) assertions pass
/// without the flag, and the bless/locked pair is green.
#[test]
fn switch_off_keeps_the_source_line_receipt() {
    let dir = project("default");
    let blessed = run(&dir, "default.test.fitsh", &["--bless"]);
    assert_eq!(blessed.code, 0, "bless: {blessed:?}");
    assert!(
        blessed
            .stdout
            .contains("--- 2 passed, 0 failed, 0 lock mismatch"),
        "summary: {blessed:?}"
    );
    assert!(
        blessed.stdout.contains("wp5off::root_assert_fail ... ok")
            && blessed.stdout.contains("wp5off::root_abort ... ok"),
        "the source-line receipts are the off law too: {blessed:?}"
    );
    let locked = run(&dir, "default.test.fitsh", &["--locked"]);
    assert_eq!(locked.code, 0, "locked: {locked:?}");
    assert!(
        locked
            .stdout
            .contains("--- 2 passed, 0 failed, 0 lock mismatch"),
        "{locked:?}"
    );
    assert!(lock_path(&dir, "default.test.fitsh").is_file());
}

/// CLI `--assert-as-require-line` (the renamed switch): contract
/// assert/abort failures carry the CONTRACT source line (6 / 10) — the
/// fixture's r["error"] text assertions pass on a blessed and a locked run.
#[test]
fn cli_switch_reports_contract_source_lines() {
    let dir = project("cli-on");
    let blessed = run(
        &dir,
        "on.test.fitsh",
        &["--assert-as-require-line", "--bless"],
    );
    assert_eq!(blessed.code, 0, "bless: {blessed:?}");
    assert!(
        blessed
            .stdout
            .contains("--- 2 passed, 0 failed, 0 lock mismatch"),
        "{blessed:?}"
    );
    assert!(
        !blessed.stderr.contains("reverted:"),
        "green run stderr must stay clean: {blessed:?}"
    );
    let locked = run(
        &dir,
        "on.test.fitsh",
        &["--assert-as-require-line", "--locked"],
    );
    assert_eq!(locked.code, 0, "locked: {locked:?}");
    assert!(
        locked
            .stdout
            .contains("--- 2 passed, 0 failed, 0 lock mismatch"),
        "{locked:?}"
    );
}

#[test]
fn toml_rung_and_cli_priority() {
    // toml true, no flag → enabled (the receipt-green run).
    let dir = project("toml-true");
    write_toml(&dir, "[build]\nassert_as_require_line = true\n");
    let out = run(&dir, "on.test.fitsh", &["--bless"]);
    assert_eq!(out.code, 0, "{out:?}");
    assert!(
        out.stdout
            .contains("--- 2 passed, 0 failed, 0 lock mismatch"),
        "{out:?}"
    );

    // toml false + CLI flag → CLI wins: the deployed contract compiles
    // under the CLI's switch. Observed on the build-path artifacts.
    let dir = project("toml-false-cli");
    write_toml(&dir, "[build]\nassert_as_require_line = false\n");
    let build = |extra: &[&str], target: &str| {
        let out = Command::new(env!("CARGO_BIN_EXE_fitshc"))
            .args(["--address-policy", "35:0:1:5"])
            .arg("build")
            .arg("Wp5Contract.fitsh")
            .args(extra)
            .arg("--target")
            .arg(target)
            .current_dir(&dir)
            .output()
            .expect("run fitshc build");
        assert!(
            out.status.success(),
            "build {:?}: {}",
            extra,
            String::from_utf8_lossy(&out.stderr)
        );
        std::fs::read(dir.join(target).join("release").join("Wp5Contract.code")).unwrap()
    };
    let toml_false = build(&[], "o-toml-false");
    let cli_on = build(&["--assert-as-require-line"], "o-cli-on");
    assert_ne!(
        toml_false, cli_on,
        "the CLI flag must win over the toml false (different rewrite)"
    );
}

/// A call-body (`mc_` template) assert is rewritten by the token-level
/// `rewrite_asserts` law only: the receipt value is the TEST FILE line (13 — post lib-pair injection),
/// byte-identical with the switch off and on — no double rewrite.
#[test]
fn call_body_assert_is_not_double_rewritten() {
    let dir = project("call-body");
    // Locks apply in every mode now: bless (green roots only — the root
    // asserts the failure) and surface the live receipt with --verbose.
    let off = run(&dir, "call_assert.test.fitsh", &["--verbose", "--bless"]);
    let on = run(
        &dir,
        "call_assert.test.fitsh",
        &["--verbose", "--assert-as-require-line", "--bless"],
    );
    for (tag, out) in [("off", &off), ("on", &on)] {
        assert_eq!(out.code, 0, "{tag}: {out:?}");
        assert!(
            out.stdout.contains(
                r#"main.mc_bad_body() => {"code":13,"error":"require failed: 13u8","gas_compute":54,"gas_resource":1,"gas_storage":0,"ok":false}"#
            ),
            "{tag}: call-body receipt must carry the test-file line: {out:?}"
        );
        assert!(
            out.stdout.contains("wp5call::root_call_assert ... ok"),
            "{tag}: {out:?}"
        );
    }
    let note = "  [testrt] reverted: require failed: 13u8";
    assert!(
        off.stderr.contains(note) && on.stderr.contains(note),
        "both modes must produce the same call-body receipt note: off={off:?} on={on:?}"
    );
}

#[test]
fn include_fragment_attribution_is_unchanged() {
    let dir = project("include");
    // The root's failing assert is the attribution vehicle: exit 1 with the
    // fragment-rendered failure line, identical with the switch off and on.
    let off = run(&dir, "include.test.fitsh", &[]);
    let on = run(&dir, "include.test.fitsh", &["--assert-as-require-line"]);
    let expected = "wp5inc::root_inc ... FAILED: inc_frag.fitsh:2: assert failed: assert x > 100";
    for (tag, out) in [("off", &off), ("on", &on)] {
        assert_eq!(out.code, 1, "{tag}: {out:?}");
        assert!(
            out.stdout.contains(expected),
            "{tag}: include attribution must be unchanged: {out:?}"
        );
    }
}

#[test]
fn the_lock_applies_in_every_mode() {
    let dir = project("debug-lock");
    // No lock yet: the green run still exits 1 with the mismatch pointer.
    let out = run(&dir, "on.test.fitsh", &["--assert-as-require-line"]);
    assert_eq!(out.code, 1, "{out:?}");
    assert!(out.stderr.contains("no lock file at"), "{out:?}");
    // Bless writes it; the plain run compares it green.
    let blessed = run(
        &dir,
        "on.test.fitsh",
        &["--assert-as-require-line", "--bless"],
    );
    assert_eq!(blessed.code, 0, "{blessed:?}");
    assert!(blessed.stdout.contains("lock file written:"), "{blessed:?}");
    let again = run(&dir, "on.test.fitsh", &["--assert-as-require-line"]);
    assert_eq!(again.code, 0, "{again:?}");
    // A corrupted lock cannot be compared: file-level error.
    std::fs::write(lock_path(&dir, "on.test.fitsh"), "garbage\n").unwrap();
    let bad = run(&dir, "on.test.fitsh", &["--assert-as-require-line"]);
    assert_eq!(bad.code, 1, "{bad:?}");
    assert!(bad.stderr.contains("on.test.fitsh.lock"), "{bad:?}");
}

#[test]
fn build_ignores_the_test_section_and_honors_build() {
    let mut codes = Vec::new();
    for (tag, toml) in [
        (
            "build-false",
            "[test]\nstate = \"state.json\"\n\n[build]\nassert_as_require_line = false\n",
        ),
        (
            "build-true",
            "[test]\nstate = \"state.json\"\n\n[build]\nassert_as_require_line = true\n",
        ),
    ] {
        let dir = project(tag);
        write_toml(&dir, toml);
        let out = Command::new(env!("CARGO_BIN_EXE_fitshc"))
            .args(["--address-policy", "35:0:1:5"])
            .arg("build")
            .arg("Wp5Contract.fitsh")
            .arg("--use-cache")
            .arg("--target")
            .arg("art")
            .current_dir(&dir)
            .output()
            .expect("run fitshc build");
        assert!(
            out.status.success(),
            "{tag}: build failed: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        let code =
            std::fs::read(dir.join("art/release").join("Wp5Contract.code")).expect("code artifact");
        codes.push((tag, code));
    }
    assert_ne!(
        codes[0].1, codes[1].1,
        "[build] assert_as_require_line steers the rewrite (different require codes)"
    );

    // A [test]-only toml is inert for the build: same bytes as no toml.
    let plain_dir = project("build-notest");
    let out = Command::new(env!("CARGO_BIN_EXE_fitshc"))
        .args(["--address-policy", "35:0:1:5"])
        .arg("build")
        .arg("Wp5Contract.fitsh")
        .arg("--target")
        .arg("art")
        .current_dir(&plain_dir)
        .output()
        .expect("run fitshc build");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let plain_code = std::fs::read(plain_dir.join("art/release/Wp5Contract.code")).unwrap();
    assert_eq!(
        codes[0].1, plain_code,
        "[test]-only toml must not touch the artifact"
    );
}
