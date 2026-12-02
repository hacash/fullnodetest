//! IMP hygiene gate: both repositories stay rustfmt-clean.
//!
//! The fmt baseline was unified in one pass (IMP batch). This gate pins it
//! for the fullnode workspace (all members) and for this repository (whose
//! module tree also reaches the fullnode fitshc sources through the
//! zero-copy bin path, so the check covers those too). `--check` is
//! read-only, so crossing the zero-copy boundary never writes there.

use std::path::{Path, PathBuf};
use std::process::Command;

/// `<corpus>/fitshc-tests` -> `<corpus>` (the fullnodetest root).
fn corpus_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("fitshc-tests lives directly under the corpus root")
        .to_path_buf()
}

/// `<corpus>/../fullnode` — the sibling main repository.
fn fullnode_root() -> PathBuf {
    corpus_root()
        .parent()
        .expect("the corpus root lives next to the fullnode root")
        .join("fullnode")
}

fn assert_rustfmt_clean(root: &Path) {
    let out = Command::new("cargo")
        .args(["fmt", "--check"])
        .current_dir(root)
        .output()
        .unwrap_or_else(|e| panic!("cannot spawn cargo fmt --check in {}: {e}", root.display()));
    assert!(
        out.status.success(),
        "cargo fmt --check is not clean in {}:\n{}",
        root.display(),
        String::from_utf8_lossy(&out.stdout)
    );
}

#[test]
fn both_repositories_are_rustfmt_clean() {
    assert_rustfmt_clean(&fullnode_root());
    assert_rustfmt_clean(&corpus_root());
}
