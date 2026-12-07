//! PLAN T9 — reproducible builds and source verification, through the real
//! `fitshc` binary. The default cases use kernel-free contracts (no rust
//! toolchain driven); the kernel cases are `#[ignore]` and need the same
//! prerequisites as `e2e_build.rs`:
//!
//! ```sh
//! cargo test -p fitshc-tests --test repro_build -- --ignored --nocapture
//! ```

use std::collections::BTreeSet;
use std::path::PathBuf;
use std::process::Command;

use serde_json::Value;
use vm::calc::sha256_bytes;

const EXE: &str = env!("CARGO_BIN_EXE_fitshc");

const CONTRACT: &str = "pragma fitsh 1.0.0\ncontract Demo {\n    function external ping(x: bytes) -> bytes { return x }\n    function external hi(name: bytes) -> bytes\n}\n";
const HI_FI: &str = "function external hi(name: bytes) -> bytes {\n    return name\n}\n";

struct Proj {
    dir: PathBuf,
}

impl Proj {
    fn new(tag: &str) -> Proj {
        let dir = std::env::temp_dir().join(format!(
            "fitshc-t9-{}-{}-{}",
            tag,
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .expect("clock before epoch")
                .as_nanos()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Proj { dir }
    }

    fn write(&self, rel: &str, text: &str) -> PathBuf {
        let p = self.dir.join(rel);
        if let Some(parent) = p.parent() {
            std::fs::create_dir_all(parent).unwrap();
        }
        std::fs::write(&p, text).unwrap();
        p
    }

    fn fitshc<I: AsRef<str>>(&self, args: &[I]) -> (Option<i32>, String, String) {
        let out = Command::new(EXE)
            .args(args.iter().map(|a| a.as_ref()))
            .current_dir(&self.dir)
            .env("FITSHC_CACHE", self.dir.join("cache"))
            .env_remove("HACASH_STORAGE_FEE_PERIODS")
            .output()
            .expect("run fitshc");
        (
            out.status.code(),
            String::from_utf8_lossy(&out.stdout).to_string(),
            String::from_utf8_lossy(&out.stderr).to_string(),
        )
    }

    fn read(&self, rel: &str) -> Vec<u8> {
        std::fs::read(self.dir.join(rel)).unwrap()
    }

    fn json(&self, rel: &str) -> Value {
        serde_json::from_slice(&self.read(rel)).unwrap()
    }

    /// A kernel-free contract with one split body file.
    fn simple_contract(&self) {
        self.write("demo.fitsh", CONTRACT);
        self.write("hi.fi", HI_FI);
    }
}

fn assert_keys(doc: &Value, want: &[&str]) {
    let keys: BTreeSet<&str> = doc
        .as_object()
        .unwrap()
        .keys()
        .map(|k| k.as_str())
        .collect();
    assert_eq!(keys, BTreeSet::from_iter(want.iter().copied()), "{doc}");
}

// ---------------------------------------------------------------------------
// byte-identical artifacts across directories (no toml, no kernel)
// ---------------------------------------------------------------------------

#[test]
fn same_source_in_two_dirs_builds_identical_artifacts() {
    let a = Proj::new("two-a");
    let b = Proj::new("two-b");
    a.simple_contract();
    b.simple_contract();

    for p in [&a, &b] {
        let (code, out, err) = p.fitshc(&["build", "demo.fitsh"]);
        assert_eq!(code, Some(0), "stdout={out} stderr={err}");
    }
    // BTP WP4/WP5 sync: artifacts live under <target>/<flavor>/ (unit
    // names), and the old `*.deploy.json` product is gone.
    assert_eq!(
        a.read("target/release/Demo.code"),
        b.read("target/release/Demo.code"),
        ".code must match"
    );
    assert_eq!(
        a.read("target/release/Demo.build.json"),
        b.read("target/release/Demo.build.json"),
        "build.json must match byte for byte (no paths, no timestamps)"
    );
}

#[test]
fn build_json_golden_no_toml_no_kernel_and_stable_across_runs() {
    let p = Proj::new("golden");
    p.simple_contract();
    let (code, out, err) = p.fitshc(&["build", "demo.fitsh"]);
    assert_eq!(code, Some(0), "stdout={out} stderr={err}");

    let doc = p.json("target/release/Demo.build.json");
    // BTP WP5 sync: the `deploy` block moved to the `deploy` command's
    // submit.json; the output block keeps only the code digest.
    assert_keys(
        &doc,
        &[
            "burn_relocation",
            "fitshc",
            "fitsh_toml_sha256",
            "sources",
            "kernels",
            "flags",
            "output",
            "unit",
        ],
    );
    assert_eq!(doc["fitshc"], json_str(env!("CARGO_PKG_VERSION")));
    assert!(doc["fitsh_toml_sha256"].is_null(), "no toml → null");

    let sources = doc["sources"].as_array().unwrap();
    assert_eq!(sources.len(), 2, "{doc}");
    assert_eq!(sources[0]["path"], json_str("demo.fitsh"));
    assert_eq!(sources[1]["path"], json_str("hi.fi"));
    assert_eq!(
        sources[0]["sha256"],
        json_str(&hex::encode(sha256_bytes(&p.read("demo.fitsh"))))
    );
    assert_eq!(
        sources[1]["sha256"],
        json_str(&hex::encode(sha256_bytes(&p.read("hi.fi"))))
    );
    assert_eq!(doc["kernels"], serde_json::json!([]));
    assert_eq!(doc["unit"], json_str("Demo"));

    let output = &doc["output"];
    assert_keys(output, &["sha256"]);
    assert_eq!(
        output["sha256"],
        json_str(&hex::encode(sha256_bytes(
            &p.read("target/release/Demo.code")
        )))
    );

    // No absolute path anywhere in the manifest, no time-dependent drift.
    let text = String::from_utf8(p.read("target/release/Demo.build.json")).unwrap();
    assert!(
        !text.contains(&p.dir.display().to_string()),
        "absolute path leaked: {text}"
    );

    // A second build reproduces the manifest byte for byte.
    let first = p.read("target/release/Demo.build.json");
    let (code, out, err) = p.fitshc(&["build", "demo.fitsh"]);
    assert_eq!(code, Some(0), "stdout={out} stderr={err}");
    assert_eq!(
        p.read("target/release/Demo.build.json"),
        first,
        "manifest must be stable"
    );
}

#[test]
fn build_json_records_toml_digest_and_deploy_values_move_to_deploy() {
    let p = Proj::new("tomlshape");
    p.simple_contract();
    p.write(
        "fitsh.toml",
        "[project]\nmain = \"demo.fitsh\"\n\n[deploy]\nby = \"1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9\"\nfee = \"2:248\"\nnonce = 7\nprotocol_cost = \"1:244\"\n",
    );
    let (code, out, err) = p.fitshc(&["build"]);
    assert_eq!(code, Some(0), "stdout={out} stderr={err}");

    // BTP WP5 sync: the build record keeps only the toml digest — the
    // deploy envelope values are the `deploy` command's business.
    let doc = p.json("target/release/Demo.build.json");
    assert_eq!(
        doc["fitsh_toml_sha256"],
        json_str(&hex::encode(sha256_bytes(&p.read("fitsh.toml"))))
    );
    assert!(
        doc.get("deploy").is_none(),
        "deploy block left the build record: {doc}"
    );

    // The build's removed positional fee/nonce are rejected outright.
    let (code, _out, err) = p.fitshc(&["build", "demo.fitsh", "3:248", "9"]);
    assert_ne!(code, Some(0), "positional fee/nonce must be gone: {err}");

    // The [deploy] toml values surface on the deploy product instead.
    let (code, out, err) = p.fitshc(&["deploy", "--unit", "Demo"]);
    assert_eq!(code, Some(0), "stdout={out} stderr={err}");
    let submit = p.json("target/release/Demo.submit.json");
    assert_eq!(submit["fee"], json_str("2:248"));
    assert_eq!(submit["nonce"], serde_json::json!(7));
    assert_eq!(submit["protocol_cost"], json_str("1:244"));
}

// ---------------------------------------------------------------------------
// verify
// ---------------------------------------------------------------------------

#[test]
fn verify_matching_code_exits_zero_and_edited_source_exits_one() {
    let p = Proj::new("verify");
    p.simple_contract();
    let (code, _, _) = p.fitshc(&["build", "demo.fitsh"]);
    assert_eq!(code, Some(0));

    let (code, out, err) =
        p.fitshc(&["verify", "demo.fitsh", "--code", "target/release/Demo.code"]);
    assert_eq!(code, Some(0), "stdout={out} stderr={err}");
    assert!(out.contains("Verified:"), "stdout={out}");

    // One byte changed in a body file → mismatch naming the function.
    p.write(
        "hi.fi",
        "function external hi(name: bytes) -> bytes {\n    return 0x00\n}\n",
    );
    let (code, out, err) =
        p.fitshc(&["verify", "demo.fitsh", "--code", "target/release/Demo.code"]);
    assert_eq!(code, Some(1), "stdout={out} stderr={err}");
    assert!(out.contains("Mismatch:"), "stdout={out}");
    assert!(out.contains("'hi'"), "function name missing: {out}");

    // Restored → matches again.
    p.write("hi.fi", HI_FI);
    let (code, _, _) = p.fitshc(&["verify", "demo.fitsh", "--code", "target/release/Demo.code"]);
    assert_eq!(code, Some(0));
}

#[test]
fn verify_tampered_metas_is_reported_as_metas() {
    let p = Proj::new("metas");
    p.simple_contract();
    let (code, _, _) = p.fitshc(&["build", "demo.fitsh"]);
    assert_eq!(code, Some(0));
    let mut tampered = p.read("target/release/Demo.code");
    tampered[0] ^= 1; // first byte of the encoded metas section
    std::fs::write(p.dir.join("bad.code"), &tampered).unwrap();
    let (code, out, err) = p.fitshc(&["verify", "demo.fitsh", "--code", "bad.code"]);
    assert_eq!(code, Some(1), "stdout={out} stderr={err}");
    assert!(out.contains("metas"), "stdout={out}");
}

#[test]
fn verify_deleted_function_names_it_and_which_side() {
    let p = Proj::new("deleted");
    p.simple_contract();
    let (code, _, _) = p.fitshc(&["build", "demo.fitsh"]);
    assert_eq!(code, Some(0));
    // Drop the hi declaration (and its body file) from the source.
    p.write(
        "demo.fitsh",
        "pragma fitsh 1.0.0\ncontract Demo {\n    function external ping(x: bytes) -> bytes { return x }\n}\n",
    );
    std::fs::remove_file(p.dir.join("hi.fi")).unwrap();
    let (code, out, err) =
        p.fitshc(&["verify", "demo.fitsh", "--code", "target/release/Demo.code"]);
    assert_eq!(code, Some(1), "stdout={out} stderr={err}");
    assert!(
        out.contains("'hi'") && out.contains("only in the .code"),
        "stdout={out}"
    );

    // The mirror case: a function added to the source is only-in-recompiled.
    p.simple_contract();
    p.write(
        "demo.fitsh",
        "pragma fitsh 1.0.0\ncontract Demo {\n    function external ping(x: bytes) -> bytes { return x }\n    function external hi(name: bytes) -> bytes\n    function external extra(x: bytes) -> bytes { return x }\n}\n",
    );
    let (code, out, err) =
        p.fitshc(&["verify", "demo.fitsh", "--code", "target/release/Demo.code"]);
    assert_eq!(code, Some(1), "stdout={out} stderr={err}");
    assert!(
        out.contains("'extra'") && out.contains("only in the recompiled source"),
        "stdout={out}"
    );
}

#[test]
fn verify_reports_version_mismatch_before_the_bytes_and_exit_follows_bytes() {
    let p = Proj::new("versions");
    p.simple_contract();
    let (code, _, _) = p.fitshc(&["build", "demo.fitsh"]);
    assert_eq!(code, Some(0));
    // Same bytes, different recorded fitshc version → note, but exit 0.
    let doc = p.json("target/release/Demo.build.json");
    let mut doc = doc;
    doc["fitshc"] = json_str("0.0.0-test");
    std::fs::write(
        p.dir.join("target/release/Demo.build.json"),
        serde_json::to_string_pretty(&doc).unwrap(),
    )
    .unwrap();
    let (code, out, err) =
        p.fitshc(&["verify", "demo.fitsh", "--code", "target/release/Demo.code"]);
    assert_eq!(code, Some(0), "bytes decide: stdout={out} stderr={err}");
    assert!(out.contains("fitshc 0.0.0-test"), "stdout={out}");

    // Different bytes on top: the note prints first, the mismatch after,
    // exit 1.
    let mut tampered = p.read("target/release/Demo.code");
    tampered[0] ^= 1;
    std::fs::write(p.dir.join("bad.code"), &tampered).unwrap();
    let (code, out, err) = p.fitshc(&["verify", "demo.fitsh", "--code", "bad.code"]);
    assert_eq!(code, Some(1), "stdout={out} stderr={err}");
    let note = out.find("Note:").expect("version note");
    let mismatch = out.find("Mismatch:").expect("byte mismatch");
    assert!(note < mismatch, "version must print before bytes: {out}");
}

#[test]
fn verify_without_build_json_is_plain_byte_comparison() {
    let p = Proj::new("nobuildjson");
    p.simple_contract();
    let (code, _, _) = p.fitshc(&["build", "demo.fitsh"]);
    assert_eq!(code, Some(0));
    std::fs::remove_file(p.dir.join("target/release/Demo.build.json")).unwrap();
    let (code, out, err) =
        p.fitshc(&["verify", "demo.fitsh", "--code", "target/release/Demo.code"]);
    assert_eq!(code, Some(0), "stdout={out} stderr={err}");
    assert!(!out.contains("Note:"), "stdout={out}");
}

// ---------------------------------------------------------------------------
// entry-directory confinement
// ---------------------------------------------------------------------------

#[test]
fn body_file_outside_the_entry_dir_is_rejected() {
    let p = Proj::new("outside-body");
    p.simple_contract();
    let outside = Proj::new("outside-src");
    let ext = outside.write("hi.fi", HI_FI);
    let (code, out, err) = p.fitshc(&[
        "build",
        "demo.fitsh",
        "--body",
        &format!("hi={}", ext.display()),
    ]);
    assert_ne!(code, Some(0), "stdout={out} stderr={err}");
    assert!(err.contains("outside the entry directory"), "stderr={err}");
    // Nothing half-written: no artifact root was ever created (source
    // validation precedes any artifact write; WP3/WP4 layout).
    assert!(!p.dir.join("target").exists());
}

#[test]
fn verify_rejects_flags_that_only_make_sense_for_build() {
    let p = Proj::new("vflags");
    p.simple_contract();
    let (code, out, err) = p.fitshc(&["build", "demo.fitsh"]);
    assert_eq!(code, Some(0), "stdout={out} stderr={err}");
    for args in [
        vec![
            "verify",
            "demo.fitsh",
            "--code",
            "target/release/Demo.code",
            "--periods",
            "100",
        ],
        vec![
            "verify",
            "demo.fitsh",
            "--code",
            "target/release/Demo.code",
            "--out-dir",
            "o",
        ],
        vec![
            "verify",
            "demo.fitsh",
            "--code",
            "target/release/Demo.code",
            "-o",
            "x",
        ],
        vec!["build", "demo.fitsh", "--code", "demo.code"],
    ] {
        let (code, _out, err) = p.fitshc(&args);
        assert_ne!(code, Some(0), "accepted invalid args {args:?}");
        assert!(err.starts_with("fitshc:"), "args {args:?}: {err}");
    }
    // BTP WP4: `--code` is optional — bare verify takes
    // <target>/<flavor>/<unit>.code and passes on the fresh build.
    let (code, out, _err) = p.fitshc(&["verify", "demo.fitsh"]);
    assert_eq!(code, Some(0), "stdout={out}");
    assert!(out.contains("Verified:"), "stdout={out}");
}

// ---------------------------------------------------------------------------
// kernel cases (real toolchain; --ignored)
// ---------------------------------------------------------------------------

const KERNEL_RS: &str = "// fitshc: profile = rv64im\nmod helpers;\npub fn hash(input: &[u8], out: &mut [u8]) -> usize {\n    out[0] = helpers::VALUE;\n    out[1] = input.len() as u8;\n    2\n}\n";
const HELPERS_RS: &str = "pub const VALUE: u8 = 1;\n";

/// build.json with a rust kernel: kernels[0] carries the version lines, the
/// recipe and the image id, and sources lists the `mod` dependency. Changing
/// the dependency or growing it must fail verify.
#[test]
#[ignore = "drives the real rust toolchain"]
fn kernel_build_json_fields_and_dependency_changes_fail_verify() {
    let p = Proj::new("kernel");
    p.write(
        "demo.fitsh",
        "pragma fitsh 1.0.0\ncontract Demo {\n    function rv64im hash(data: bytes) -> bytes\n    function external ping(x: bytes) -> bytes { return self::hash(x) }\n}\n",
    );
    p.write("hash.rs", KERNEL_RS);
    p.write("helpers.rs", HELPERS_RS);

    let (code, out, err) = p.fitshc(&["build", "demo.fitsh"]);
    assert_eq!(code, Some(0), "stdout={out} stderr={err}");

    let doc = p.json("target/release/Demo.build.json");
    let kernels = doc["kernels"].as_array().expect("kernels array");
    assert_eq!(kernels.len(), 1);
    let k = &kernels[0];
    assert_keys(k, &["name", "rustc", "cargo", "recipe", "image_id"]);
    assert_eq!(k["name"], json_str("hash"));
    assert!(
        k["rustc"].as_str().unwrap().starts_with("rustc "),
        "rustc version line: {k}"
    );
    assert!(
        k["cargo"].as_str().unwrap().starts_with("cargo "),
        "cargo version line: {k}"
    );
    assert_eq!(k["recipe"], json_str("rv64im"));
    assert_eq!(k["image_id"].as_str().unwrap().len(), 64, "sha256 hex");

    let paths: Vec<&str> = doc["sources"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["path"].as_str().unwrap())
        .collect();
    assert_eq!(
        paths,
        vec!["demo.fitsh", "hash.rs", "helpers.rs"],
        "mod dependency must be listed"
    );

    // Matching source verifies.
    let (code, out, err) =
        p.fitshc(&["verify", "demo.fitsh", "--code", "target/release/Demo.code"]);
    assert_eq!(code, Some(0), "stdout={out} stderr={err}");

    // Changed mod dependency (kernel file untouched) → mismatch.
    p.write("helpers.rs", "pub const VALUE: u8 = 2;\n");
    let (code, out, err) =
        p.fitshc(&["verify", "demo.fitsh", "--code", "target/release/Demo.code"]);
    assert_eq!(code, Some(1), "stdout={out} stderr={err}");

    // A newly `mod`-ed dependency changes the image too.
    p.write("helpers.rs", HELPERS_RS);
    p.write("extra.rs", "pub const EXTRA: u8 = 7;\n");
    p.write(
        "hash.rs",
        "// fitshc: profile = rv64im\nmod helpers;\nmod extra;\npub fn hash(input: &[u8], out: &mut [u8]) -> usize {\n    out[0] = helpers::VALUE + extra::EXTRA;\n    out[1] = input.len() as u8;\n    2\n}\n",
    );
    let (code, out, err) =
        p.fitshc(&["verify", "demo.fitsh", "--code", "target/release/Demo.code"]);
    assert_eq!(code, Some(1), "stdout={out} stderr={err}");
    // And the manifest of a fresh build lists the new dependency.
    let (code, out, err) = p.fitshc(&["build", "demo.fitsh"]);
    assert_eq!(code, Some(0), "stdout={out} stderr={err}");
    // BTP WP4/WP5 sync: the manifest lives at
    // `<target>/<flavor>/<unit>.build.json`, never at the repo root.
    let doc = p.json("target/release/Demo.build.json");
    let paths: Vec<&str> = doc["sources"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["path"].as_str().unwrap())
        .collect();
    assert!(paths.contains(&"extra.rs"), "{paths:?}");
    let (code, _, _) = p.fitshc(&["verify", "demo.fitsh", "--code", "target/release/Demo.code"]);
    assert_eq!(code, Some(0));
}

#[test]
#[ignore = "drives the real rust toolchain"]
fn kernel_rustc_version_note_prints_before_the_verdict() {
    let p = Proj::new("kversion");
    p.write(
        "demo.fitsh",
        "pragma fitsh 1.0.0\ncontract Demo {\n    function rv64im hash(data: bytes) -> bytes\n    function external ping(x: bytes) -> bytes { return self::hash(x) }\n}\n",
    );
    p.write("hash.rs", KERNEL_RS);
    p.write("helpers.rs", HELPERS_RS);
    let (code, out, err) = p.fitshc(&["build", "demo.fitsh"]);
    assert_eq!(code, Some(0), "stdout={out} stderr={err}");

    // BTP WP4/WP5 sync: read and fake the manifest at its real location,
    // `<target>/<flavor>/<unit>.build.json` — verify reads it from there.
    let mut doc = p.json("target/release/Demo.build.json");
    doc["kernels"][0]["rustc"] = json_str("rustc 0.0.0 (faked 1970-01-01)");
    std::fs::write(
        p.dir.join("target/release/Demo.build.json"),
        serde_json::to_string_pretty(&doc).unwrap(),
    )
    .unwrap();
    let (code, out, err) =
        p.fitshc(&["verify", "demo.fitsh", "--code", "target/release/Demo.code"]);
    assert_eq!(code, Some(0), "bytes decide: stdout={out} stderr={err}");
    let note = out.find("kernel 'hash'").expect("kernel rustc note: {out}");
    let verdict = out.find("Verified:").expect("verdict");
    assert!(note < verdict, "note first: {out}");
}

#[test]
#[ignore = "drives the real rust toolchain"]
fn calc_override_rs_outside_entry_dir_is_rejected() {
    let p = Proj::new("outside-kernel");
    p.write(
        "demo.fitsh",
        "pragma fitsh 1.0.0\ncontract Demo {\n    function rv64im hash(data: bytes) -> bytes\n}\n",
    );
    let outside = Proj::new("outside-kernel-src");
    let rs = outside.write("hash.rs", KERNEL_RS);
    outside.write("helpers.rs", HELPERS_RS);
    let (code, out, err) = p.fitshc(&[
        "build",
        "demo.fitsh",
        "--calc",
        &format!("hash={}", rs.display()),
    ]);
    assert_ne!(code, Some(0), "stdout={out} stderr={err}");
    assert!(err.contains("outside the entry directory"), "stderr={err}");
}

// ---------------------------------------------------------------------------
// helpers
// ---------------------------------------------------------------------------

fn json_str(s: &str) -> Value {
    Value::String(s.to_string())
}

/// Extended spec (audit fix): a fitsh-body kernel enters build.json `kernels` with
/// `rustc`/`cargo` null and `recipe: "fitsh"` — the manifest records every
/// kernel the build consumed, not only rust-compiled ones.
#[test]
fn fitsh_body_kernel_is_listed_in_build_json() {
    let p = Proj::new("fitsh-kernel");
    p.write(
        "demo.fitsh",
        "pragma fitsh 1.0.0\ncontract Demo {\n    function rv64im size8(data: bytes) -> bytes { var n = size(data)\nreturn n as bytes }\n    function external ping() -> u64 { return 1 }\n}\n",
    );
    let (code, out, err) = p.fitshc(&["build", "demo.fitsh"]);
    assert_eq!(code, Some(0), "stdout={out} stderr={err}");

    let doc = p.json("target/release/Demo.build.json");
    let kernels = doc["kernels"].as_array().expect("kernels array");
    assert_eq!(kernels.len(), 1, "the fitsh kernel is listed: {doc}");
    let k = &kernels[0];
    assert_eq!(k["name"], json_str("size8"));
    assert!(k["rustc"].is_null(), "no toolchain: {k}");
    assert!(k["cargo"].is_null(), "no toolchain: {k}");
    // BTP WP5 sync: the recipe tag is gone from the new build record.
    assert!(k["recipe"].is_null(), "no recipe tag: {k}");
    assert_eq!(k["image_id"].as_str().unwrap().len(), 64, "sha256 hex");
    // sources: the entry only (the kernel body lives in it).
    let paths: Vec<&str> = doc["sources"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["path"].as_str().unwrap())
        .collect();
    assert_eq!(paths, vec!["demo.fitsh"], "{doc}");
}
