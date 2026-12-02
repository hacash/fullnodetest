//! Regression lock for the contractmap provenance (audit A1 IA-BUILD-14):
//! `funcs[].source` must not vary with the invocation form — building the
//! same contract through a relative and an absolute path records the same
//! `source` (the fitsh.toml-base-dir-relative spelling, matching the
//! build.json `sources` convention). Both invocations share the default
//! target directory, so the artifacts are captured between runs.

use std::path::{Path, PathBuf};
use std::process::Command;

fn bin() -> &'static str {
    env!("CARGO_BIN_EXE_fitshc")
}

fn project(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("fitshc-contractmap-{tag}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn write(dir: &Path, name: &str, text: &str) {
    std::fs::write(dir.join(name), text).unwrap();
}

fn build(cwd: &Path, args: &[&str]) {
    let out = Command::new(bin())
        .arg("build")
        .args(args)
        .current_dir(cwd)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "build {args:?} failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

fn sources_of(path: &Path) -> Vec<String> {
    let doc: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    doc.as_object()
        .and_then(|o| o.get("funcs"))
        .and_then(|f| f.as_array())
        .unwrap()
        .iter()
        .filter_map(|f| f.get("source").and_then(|s| s.as_str()).map(String::from))
        .collect()
}

fn build_json_sources(path: &Path) -> Vec<String> {
    let doc: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    doc["sources"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["path"].as_str().unwrap().to_string())
        .collect()
}

fn flags_of(path: &Path) -> serde_json::Map<String, serde_json::Value> {
    let doc: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    doc["flags"]
        .as_object()
        .expect("build.json flags object")
        .clone()
}

/// IA-BUILD-02: the build.json `flags` must record every switch that changes
/// the `.code` bytes — assert-line receipts embed file:line into the image
/// and `--debug` keeps the debug code — so a byte drift is explainable from
/// the manifest ("the build is fully described by <unit>.build.json").
#[test]
fn build_json_flags_record_byte_changing_switches() {
    let dir = project("flags");
    write(
        &dir,
        "C.fitsh",
        // `require` exercises --require-as-assert, `assert` the
        // assert-as-require-line receipts.
        "pragma fitsh 1.0.0\ncontract C {\n    function external go(x: bytes) -> bytes {\n        assert size(x) > 0\n        require 11, size(x) == 1\n        return x\n    }\n}\n",
    );

    build(&dir, &["C.fitsh"]);
    let release = dir.join("target/release");
    let default_flags = flags_of(&release.join("C.build.json"));
    let default_code = std::fs::read(release.join("C.code")).unwrap();
    assert_eq!(
        default_flags.get("assert_as_require_line"),
        Some(&serde_json::json!(false)),
        "{default_flags:?}"
    );
    assert_eq!(
        default_flags.get("require_as_assert"),
        Some(&serde_json::json!(false)),
        "{default_flags:?}"
    );
    assert_eq!(
        default_flags.get("debug_flavor"),
        Some(&serde_json::json!(false)),
        "{default_flags:?}"
    );

    for (cli_flag, key) in [
        ("--assert-as-require-line", "assert_as_require_line"),
        ("--require-as-assert", "require_as_assert"),
        ("--debug", "debug_flavor"),
    ] {
        build(&dir, &["C.fitsh", cli_flag]);
        let (json, code) = if cli_flag == "--debug" {
            (
                dir.join("target/debug/C.build.json"),
                std::fs::read(dir.join("target/debug/C.code")).unwrap(),
            )
        } else {
            (
                release.join("C.build.json"),
                std::fs::read(release.join("C.code")).unwrap(),
            )
        };
        let flags = flags_of(&json);
        assert_eq!(
            flags.get(key),
            Some(&serde_json::json!(true)),
            "{cli_flag} must be recorded in build.json flags: {flags:?}"
        );
        assert_ne!(
            default_code, code,
            "{cli_flag} changes the .code bytes, so the manifest must distinguish it"
        );
    }
}

#[test]
fn contractmap_source_is_invocation_independent() {
    let dir = project("forms");
    write(
        &dir,
        "C.fitsh",
        "pragma fitsh 1.0.0\ncontract C {\n    function external go(x: bytes) -> bytes\n}\n",
    );
    write(
        &dir,
        "go.fi",
        "function external go(x: bytes) -> bytes {\n    assert size(x) > 0\n    return x\n}\n",
    );

    // Relative invocation, then the same build through the absolute path.
    build(&dir, &["C.fitsh"]);
    let rel_map = sources_of(&dir.join("target/release/C.contractmap.json"));
    let rel_build = build_json_sources(&dir.join("target/release/C.build.json"));
    build(&dir, &[&dir.join("C.fitsh").display().to_string()]);
    let abs_map = sources_of(&dir.join("target/release/C.contractmap.json"));
    let abs_build = build_json_sources(&dir.join("target/release/C.build.json"));

    assert!(
        rel_map.contains(&"go.fi".to_string()),
        "relative invocation contractmap sources: {rel_map:?}"
    );
    assert_eq!(
        rel_map, abs_map,
        "funcs[].source must not vary with the invocation form"
    );
    // The build.json sources were already invocation-independent; keep that
    // pinned so the two provenance records stay comparable.
    assert_eq!(rel_build, abs_build, "build.json sources drifted");
}
