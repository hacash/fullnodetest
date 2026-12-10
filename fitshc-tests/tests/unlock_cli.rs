//! `fitshc unlock` end to end (IA-FNT-05 — the subcommand had zero
//! coverage). The chain under test: `build` emits the lockscript manifests
//! (`<unit>.lockscript.json` + the `<address>.lockscript.json` archive);
//! `unlock --leaf <name|index>` picks a leaf, assembles the prove
//! transaction and stages `<unit>.<leaf>.tx` + `<unit>.unlock.json` into
//! the target flavor directory.
//!
//! Fixture: `tests/unlock_fixtures/MiniCtrl.fitsh` — a self-contained
//! minimal MultiAddrCtrl (golden semantics, no library / no `[addr]`
//! binding): two leaves in source order (`single_a` = 0, `two_of_two` = 1),
//! the script address is the merkle of that order. Locked outputs never
//! touch the repo: everything lands in a scratch copy.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;

const OWNER_A: &str = "1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9";
const OWNER_B: &str = "1EuGe2GU8tDKnHLNfBsgyffx66buK7PP6g";

fn fixtures_src() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/unlock_fixtures")
}

/// A fresh scratch copy with the lockscript source and a built
/// `t/release/` manifest tree; returns (dir, the script address).
fn built_project(tag: &str) -> (PathBuf, String) {
    let dir = std::env::temp_dir().join(format!("fitshc-unlock-cli-{tag}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    for entry in fs::read_dir(fixtures_src()).unwrap() {
        let f = entry.unwrap().path();
        fs::copy(&f, dir.join(f.file_name().unwrap())).unwrap();
    }
    let o = run(&dir, &["build", "MiniCtrl.fitsh", "--target", "t"]);
    assert_eq!(o.code, 0, "build must produce the manifests: {}", o.stderr);
    let manifest: Value = serde_json::from_str(
        &fs::read_to_string(dir.join("t/release/MiniCtrl.lockscript.json")).unwrap(),
    )
    .unwrap();
    let address = manifest["address"]
        .as_str()
        .expect("manifest address")
        .to_string();
    (dir, address)
}

struct Out {
    code: i32,
    stdout: String,
    stderr: String,
}

fn run(dir: &Path, args: &[&str]) -> Out {
    let out = Command::new(env!("CARGO_BIN_EXE_fitshc"))
        .args(args)
        .current_dir(dir)
        .output()
        .expect("run fitshc");
    Out {
        code: out.status.code().unwrap_or(-1),
        stdout: String::from_utf8_lossy(&out.stdout).to_string(),
        stderr: String::from_utf8_lossy(&out.stderr).to_string(),
    }
}

/// `unlock --by OWNER_A --target t` plus the caller's flags. Flags parse in
/// order, so a leg that needs another `--target` calls `run` directly.
fn unlock(dir: &Path, extra: &[&str]) -> Out {
    let mut args = vec!["unlock"];
    args.extend_from_slice(extra);
    args.extend_from_slice(&["--by", OWNER_A, "--target", "t"]);
    run(dir, &args)
}

fn unlock_json(dir: &Path) -> Value {
    serde_json::from_str(&fs::read_to_string(dir.join("t/release/MiniCtrl.unlock.json")).unwrap())
        .expect("unlock.json is one JSON document")
}

/// The tx is opaque (it embeds the wall-clock time), so only its shape is
/// asserted: non-empty lowercase hex.
fn assert_hex(text: &str, what: &str) {
    assert!(!text.is_empty(), "{what} must be non-empty");
    assert!(
        text.len() % 2 == 0 && text.chars().all(|c| c.is_ascii_hexdigit()),
        "{what} must be hex, got {} chars",
        text.len()
    );
}

// ---------------------------------------------------------------------------
// The green chain: build manifests -> leaf by name -> prove tx + report
// ---------------------------------------------------------------------------

#[test]
fn unlock_proves_a_leaf_by_name_and_writes_the_tx_and_report() {
    let (dir, address) = built_project("by-name");
    // The build side of the chain: unit manifest + address archive.
    assert!(dir.join("t/release/MiniCtrl.lockscript").is_file());
    assert!(dir.join("t/release/MiniCtrl.lockscript.json").is_file());
    let archive = dir.join(format!("t/release/{address}.lockscript.json"));
    assert!(
        archive.is_file(),
        "the address-named manifest must exist: {address}"
    );
    let archive_doc: Value = serde_json::from_str(&fs::read_to_string(&archive).unwrap()).unwrap();
    assert_eq!(archive_doc["address"], address);
    assert_eq!(archive_doc["leaves"].as_array().unwrap().len(), 2);

    let o = unlock(&dir, &["--unit", "MiniCtrl", "--leaf", "single_a"]);
    assert_eq!(o.code, 0, "{} {}", o.stdout, o.stderr);
    assert_eq!(o.stderr, "");
    assert!(
        o.stdout
            .contains(&format!("Unlock MiniCtrl leaf single_a: script {address}")),
        "{}",
        o.stdout
    );
    assert!(
        o.stdout
            .contains("Generated: t/release/MiniCtrl.single_a.tx"),
        "{}",
        o.stdout
    );
    assert!(
        o.stdout
            .contains(&format!("Sign {OWNER_A} (hash_with_fee): ")),
        "{}",
        o.stdout
    );

    // The staged files.
    let tx = fs::read(dir.join("t/release/MiniCtrl.single_a.tx")).expect("unlock tx staged");
    assert!(!tx.is_empty());
    let doc = unlock_json(&dir);
    assert_eq!(doc["unit"], "MiniCtrl");
    assert_eq!(doc["leaf"], "single_a");
    assert_eq!(doc["leaf_index"], 0);
    assert_eq!(
        doc["address"], address,
        "the script address from the manifest"
    );
    assert_eq!(doc["by"], OWNER_A);
    // U9 amount_lit: fee entries render in the unit face ("1hac").
    assert_eq!(doc["fee"], "1hac", "the [unlock]/[deploy]-less default fee");
    assert_eq!(doc["gas_max"], 8, "the default gas_max");
    assert_eq!(
        doc["flavor"], "release",
        "unlock defaults to the release flavor"
    );
    assert_hex(doc["tx"].as_str().expect("tx hex"), "unlock.json tx");
    // No --sign: the only hash listed is the fee payer's.
    let signers = doc["signers"].as_array().unwrap();
    assert_eq!(signers.len(), 1);
    assert_eq!(signers[0]["address"], OWNER_A);
    assert_eq!(signers[0]["with_fee"], true);
    assert_hex(signers[0]["hash"].as_str().expect("hash"), "signer hash");
}

#[test]
fn unlock_accepts_the_leaf_index_and_infers_the_sole_unit() {
    let (dir, address) = built_project("by-index");
    // `--leaf 1` selects by source order; `--unit` omitted resolves to the
    // sole lockscript unit of the target dir (the `<address>.lockscript.json`
    // archive never counts as a unit).
    let o = unlock(&dir, &["--leaf", "1"]);
    assert_eq!(o.code, 0, "{} {}", o.stdout, o.stderr);
    let doc = unlock_json(&dir);
    assert_eq!(doc["unit"], "MiniCtrl");
    assert_eq!(doc["leaf"], "two_of_two");
    assert_eq!(doc["leaf_index"], 1);
    assert_eq!(doc["address"], address);
    assert!(dir.join("t/release/MiniCtrl.two_of_two.tx").is_file());
}

#[test]
fn unlock_with_an_extra_signer_lists_both_hashes() {
    let (dir, _) = built_project("signers");
    let o = unlock(
        &dir,
        &[
            "--unit", "MiniCtrl", "--leaf", "single_a", "--sign", OWNER_B,
        ],
    );
    assert_eq!(o.code, 0, "{} {}", o.stdout, o.stderr);
    let doc = unlock_json(&dir);
    let signers = doc["signers"].as_array().unwrap();
    assert_eq!(signers.len(), 2);
    // The payer signs hash_with_fee; the extra signer gets the body hash.
    assert_eq!(signers[0]["address"], OWNER_A);
    assert_eq!(signers[0]["with_fee"], true);
    assert_eq!(signers[1]["address"], OWNER_B);
    assert_eq!(signers[1]["with_fee"], false);
    assert_ne!(
        signers[0]["hash"], signers[1]["hash"],
        "two distinct message hashes"
    );
    assert!(
        o.stdout.contains(&format!("Sign {OWNER_B} (hash): ")),
        "the extra signer's Sign line names the body hash: {}",
        o.stdout
    );
}

// ---------------------------------------------------------------------------
// The error branches
// ---------------------------------------------------------------------------

#[test]
fn unlock_error_branches_name_the_manifest_and_the_offender() {
    let (dir, _) = built_project("errors");

    // Unknown leaf: the error names the leaf and the manifest path, and
    // nothing is staged.
    let o = unlock(&dir, &["--unit", "MiniCtrl", "--leaf", "nope"]);
    assert_eq!(o.code, 1);
    assert!(
        o.stderr
            .contains("leaf 'nope' not found in t/release/MiniCtrl.lockscript.json"),
        "{}",
        o.stderr
    );
    assert!(!dir.join("t/release/MiniCtrl.unlock.json").exists());

    // No build in the target: the read error points at `fitshc build`. (The
    // --target here must win over the helper's, so this leg bypasses it.)
    let o = run(
        &dir,
        &[
            "unlock", "--unit", "MiniCtrl", "--leaf", "single_a", "--by", OWNER_A, "--target", "t2",
        ],
    );
    assert_eq!(o.code, 1);
    assert!(
        o.stderr
            .contains("reading t2/release/MiniCtrl.lockscript.json: No such file or directory"),
        "{}",
        o.stderr
    );
    assert!(
        o.stderr.contains("run `fitshc build` first"),
        "{}",
        o.stderr
    );

    // A corrupt manifest: the parse error carries the `lockscript json:`
    // prefix (serde's position detail is its own).
    fs::write(
        dir.join("t/release/MiniCtrl.lockscript.json"),
        r#"{"lockscript": "MiniCtrl""#,
    )
    .unwrap();
    let o = unlock(&dir, &["--unit", "MiniCtrl", "--leaf", "single_a"]);
    assert_eq!(o.code, 1);
    assert!(
        o.stderr
            .trim_start_matches("fitshc: ")
            .starts_with("lockscript json:"),
        "{}",
        o.stderr
    );
    assert!(!dir.join("t/release/MiniCtrl.unlock.json").exists());

    // Duplicate signers are rejected before any staging (restore the
    // manifest first by rebuilding from the fixture source).
    let o = run(&dir, &["build", "MiniCtrl.fitsh", "--target", "t"]);
    assert_eq!(o.code, 0, "{}", o.stderr);
    let o = unlock(
        &dir,
        &[
            "--unit", "MiniCtrl", "--leaf", "single_a", "--sign", OWNER_B, "--sign", OWNER_B,
        ],
    );
    assert_eq!(o.code, 1);
    assert!(
        o.stderr
            .contains(&format!("signer {OWNER_B} is listed twice")),
        "{}",
        o.stderr
    );
    assert!(!dir.join("t/release/MiniCtrl.unlock.json").exists());
}
