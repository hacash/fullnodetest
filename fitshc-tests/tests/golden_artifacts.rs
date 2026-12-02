//!
//!
//!
//!
//!
//!
//!
//!
//! * `build --all fitshc-tests/tests/golden --debug`;
//!
//!
//!
//!
//!
//!
//!
//!

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::Value;

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("fitshc-tests package lives directly under the corpus workspace root")
        .to_path_buf()
}

fn golden_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden")
}

/// Self-deleting temp directory (no tempfile dev-dependency).
struct TempTarget(PathBuf);

impl TempTarget {
    fn new() -> TempTarget {
        let base = std::env::temp_dir().join(format!(
            "fitshc-golden-artifacts-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .expect("clock before epoch")
                .as_nanos()
        ));
        fs::create_dir_all(&base).expect("create temp target root");
        TempTarget(base)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempTarget {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn run_fitshc(cwd: &Path, args: &[&str], target: &Path) {
    let out = Command::new(env!("CARGO_BIN_EXE_fitshc"))
        .current_dir(cwd)
        .args(args)
        .arg("--target")
        .arg(target)
        .output()
        .expect("spawn the fitshc binary");
    assert!(
        out.status.success(),
        "`fitshc {}` failed (cwd {}):\nstdout:\n{}\nstderr:\n{}",
        args.join(" "),
        cwd.display(),
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
}

///
fn file_set(dir: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    fn walk(dir: &Path, prefix: &Path, out: &mut Vec<PathBuf>) {
        for ent in fs::read_dir(dir).unwrap_or_else(|e| panic!("read {}: {e}", dir.display())) {
            let ent = ent.expect("readdir entry");
            let path = ent.path();
            let rel = prefix.join(ent.file_name());
            if path.is_dir() {
                walk(&path, &rel, out);
            } else if path.extension().map(|e| e != "tx").unwrap_or(true) {
                out.push(rel);
            }
        }
    }
    walk(dir, Path::new(""), &mut out);
    out.sort();
    out
}

fn is_submit_json(rel: &Path) -> bool {
    rel.to_string_lossy().ends_with(".submit.json")
}

#[test]
fn golden_artifacts_match_a_fresh_build() {
    let golden = golden_dir();
    let fixture_target = golden.join("target");
    assert!(
        fixture_target.join("release/App.code").is_file(),
        "golden fixtures missing — regenerate per tests/golden/README.md"
    );
    assert!(
        !fixture_target.join("App.code").exists(),
        "stale artifact at the old top-level layout; fixtures must live under target/"
    );

    let tmp = TempTarget::new();
    run_fitshc(
        &repo_root(),
        &["build", "--all", "fitshc-tests/tests/golden"],
        tmp.path(),
    );
    run_fitshc(
        &repo_root(),
        &["build", "--all", "fitshc-tests/tests/golden", "--debug"],
        tmp.path(),
    );
    run_fitshc(&golden, &["deploy", "--unit", "App"], tmp.path());
    run_fitshc(&golden, &["deploy", "--unit", "Client"], tmp.path());

    for flavor in ["release", "debug"] {
        let fixture_dir = fixture_target.join(flavor);
        let fresh_dir = tmp.path().join(flavor);
        let expected = file_set(&fixture_dir);
        let actual = file_set(&fresh_dir);
        assert_eq!(
            expected, actual,
            "`{flavor}`: fixture vs fresh file set differs (*.tx excluded)"
        );
        for rel in &expected {
            let fixture_path = fixture_dir.join(rel);
            let fresh_path = fresh_dir.join(rel);
            if is_submit_json(rel) {
                let mut expected_doc: Value =
                    serde_json::from_slice(&fs::read(&fixture_path).unwrap()).unwrap();
                let mut fresh_doc: Value =
                    serde_json::from_slice(&fs::read(&fresh_path).unwrap()).unwrap();
                for doc in [&mut expected_doc, &mut fresh_doc] {
                    let obj = doc.as_object_mut().expect("submit.json is an object");
                    obj.remove("tx");
                    obj.remove("sign_hash");
                }
                assert_eq!(
                    expected_doc,
                    fresh_doc,
                    "{}: submit.json differs beyond tx/sign_hash",
                    fixture_path.display()
                );
            } else {
                let expected_bytes = fs::read(&fixture_path).unwrap();
                let fresh_bytes = fs::read(&fresh_path).unwrap();
                assert_eq!(
                    expected_bytes,
                    fresh_bytes,
                    "{}: fixture bytes differ from a fresh build",
                    fixture_path.display()
                );
            }
        }
    }
}
