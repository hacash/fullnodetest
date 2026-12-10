//! T4: parameters that omit their type — CLI-level assertions.
//!
//! `function entry(x)` / `function pair(a, b)` compile to the `()` signature
//! plus an injected `param { .. }` prelude (byte-identical to the hand-written
//! form), the contract map annotates such parameters as "any", calling a `()`
//! function with arguments warns, and abstracts reject omitted types.

use std::fs;
use std::path::PathBuf;
use std::process::Command;

fn bin() -> Command {
    Command::new(env!("CARGO_BIN_EXE_fitshc"))
}

fn tmp_dir(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("t4-{}-{}", tag, std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    d
}

fn write(dir: &PathBuf, name: &str, body: &str) -> PathBuf {
    let p = dir.join(name);
    fs::write(&p, body).unwrap();
    p
}

fn run_build(path: &PathBuf) -> (bool, String, String) {
    let out = bin().arg("build").arg(path).output().expect("spawn fitshc");
    (
        out.status.success(),
        String::from_utf8_lossy(&out.stdout).to_string(),
        String::from_utf8_lossy(&out.stderr).to_string(),
    )
}

/// The same build with the opt-in call checks enabled (golden T7 C2).
fn run_build_flagged(path: &PathBuf) -> (bool, String, String) {
    let out = bin()
        .arg("build")
        .arg(path)
        .arg("--header-check")
        .output()
        .expect("spawn fitshc");
    (
        out.status.success(),
        String::from_utf8_lossy(&out.stdout).to_string(),
        String::from_utf8_lossy(&out.stderr).to_string(),
    )
}

fn read_json(path: &PathBuf) -> serde_json::Value {
    serde_json::from_str(&fs::read_to_string(path).unwrap()).unwrap()
}

const UNTYPED: &str = r#"pragma fitsh 1.0.0
contract Untyped {
    function external entry(x) {
        return x
    }
    function external pair(a, b) {
        return a
    }
    function external typed(v: u64) -> u8 {
        return 1
    }
    function external zero() {
        return 2
    }
}
"#;

/// Build succeeds and the contract map annotates untyped parameters as
/// "any", typed ones with the declared type name, and `()` functions with an
/// empty list. The build record carries the new-format fields.
/// (BTP WP4/WP5 sync: artifacts live under `<target>/<flavor>/`, the old
/// source-side `*.deploy.json` product is gone — the build record
/// (`*.build.json`) is the on-disk metadata contract now.)
#[test]
fn build_annotates_untyped_params_as_any() {
    let dir = tmp_dir("any");
    let f = write(&dir, "untyped.fitsh", UNTYPED);
    let (ok, stdout, stderr) = run_build(&f);
    assert!(ok, "stdout={stdout} stderr={stderr}");

    // BTP WP4 sync: artifacts carry the UNIT (contract) name.
    let flavor = dir.join("target/release");
    let map = read_json(&flavor.join("Untyped.contractmap.json"));
    let funcs: Vec<_> = map["funcs"].as_array().unwrap().to_vec();
    let types_of = |name: &str| {
        funcs
            .iter()
            .find(|f| f["name"] == name)
            .unwrap_or_else(|| panic!("missing {name} in {funcs:?}"))
            .get("param_types")
            .unwrap_or_else(|| panic!("missing param_types on {name}"))
            .clone()
    };
    assert_eq!(types_of("entry").to_string(), r#"["any"]"#);
    assert_eq!(types_of("pair").to_string(), r#"["any","any"]"#);
    assert_eq!(types_of("typed").to_string(), r#"["u64"]"#);
    assert_eq!(types_of("zero").to_string(), r#"[]"#);
    // the parameter names stay available for tooling
    let entry = funcs.iter().find(|f| f["name"] == "entry").unwrap();
    assert_eq!(entry["params"].to_string(), r#"["x"]"#);

    // the build record: unit + flags + output digest
    let build = read_json(&flavor.join("Untyped.build.json"));
    let mut fields: Vec<&str> = build
        .as_object()
        .unwrap()
        .keys()
        .map(|k| k.as_str())
        .collect();
    fields.sort_unstable();
    assert_eq!(
        fields,
        vec![
            "burn_relocation",
            "fitsh_toml_sha256",
            "fitshc",
            "flags",
            "kernels",
            "output",
            "sources",
            "unit",
        ]
    );
    assert_eq!(build["unit"], "Untyped");
    // the retired `use_cache` face → `prefer_artifacts` (B1/84ae5017).
    assert_eq!(build["flags"]["prefer_artifacts"], false);
    fs::remove_dir_all(&dir).ok();
}

/// The compiled artifact of `function entry(x)` is byte-identical to the
/// hand-written `param { x }` form: same contract bytes ⇒ same deploy action
/// hex under identical fee/nonce.
#[test]
fn untyped_function_deploys_identical_bytes_to_manual_param_block() {
    // Two separate projects: artifacts carry the UNIT name now (BTP WP4),
    // and both forms declare the same contract `Same` — one directory would
    // collide on Same.code.
    let dir_a = tmp_dir("bytes-a");
    let dir_b = tmp_dir("bytes-b");
    let untyped = write(
        &dir_a,
        "a.fitsh",
        "pragma fitsh 1.0.0\ncontract Same {\n    function external entry(x) {\n        return x\n    }\n}\n",
    );
    let manual = write(
        &dir_b,
        "b.fitsh",
        "pragma fitsh 1.0.0\ncontract Same {\n    function external entry() {\n        param { x }\n        return x\n    }\n}\n",
    );
    let (ok_a, _, err_a) = run_build(&untyped);
    let (ok_b, _, err_b) = run_build(&manual);
    assert!(ok_a, "{err_a}");
    assert!(ok_b, "{err_b}");
    // The payload equality is the .code bytes (the deploy action wraps
    // exactly these).
    let code_a = fs::read(dir_a.join("target/release/Same.code")).unwrap();
    let code_b = fs::read(dir_b.join("target/release/Same.code")).unwrap();
    assert_eq!(
        code_a, code_b,
        "untyped and manual param forms must compile to identical bytes"
    );
    fs::remove_dir_all(&dir_a).ok();
    fs::remove_dir_all(&dir_b).ok();
}

/// Calling a `()` function with arguments warns on both build paths:
/// fsr/c2 G3 un-gated the framed call argument checks ("no longer depend
/// on --header-check" — argument counts can't fabricate false negatives
/// against incomplete header sets; only the name-shape check keeps the
/// switch), so the default build warns exactly like the flagged one.
/// Calling an untyped-parameter function with any arity stays silent.
#[test]
fn calling_zero_param_function_with_args_warns_on_stdout() {
    let dir = tmp_dir("warn");
    let f = write(
        &dir,
        "warn.fitsh",
        "pragma fitsh 1.0.0\ncontract Warn {\n    function external take(x) {\n        return self.noargs(1, 2)\n    }\n    function external noargs() {\n        return 2\n    }\n}\n",
    );
    // Default path: fsr/c2 G3 — the `()` arity warning surfaces here too.
    let (ok, stdout, stderr) = run_build(&f);
    assert!(ok, "stdout={stdout} stderr={stderr}");
    assert!(
        stdout.contains("Warning:")
            && stdout.contains("'noargs'")
            && stdout.contains("declared '()'")
            && stdout.contains("2 argument"),
        "stdout={stdout}"
    );
    // `--header-check`: same warning (the framed checks were never
    // switch-gated after G3; this path just adds the name-shape checks).
    let (ok, stdout, stderr) = run_build_flagged(&f);
    assert!(ok, "stdout={stdout} stderr={stderr}");
    assert!(
        stdout.contains("Warning:")
            && stdout.contains("'noargs'")
            && stdout.contains("declared '()'")
            && stdout.contains("2 argument"),
        "stdout={stdout}"
    );

    // untyped `()` signatures receive the data — no warning
    let f = write(
        &dir,
        "quiet.fitsh",
        "pragma fitsh 1.0.0\ncontract Quiet {\n    function external take(x) {\n        return self.entry(1, 2)\n    }\n    function external entry(x) {\n        return x\n    }\n}\n",
    );
    let (ok, stdout, stderr) = run_build_flagged(&f);
    assert!(ok, "stdout={stdout} stderr={stderr}");
    assert!(!stdout.contains("Warning:"), "stdout={stdout}");
    fs::remove_dir_all(&dir).ok();
}

/// Abstracts must keep explicit parameter types; mixing typed and untyped
/// parameters is an error on both counts the CLI reports on stderr.
#[test]
fn untyped_params_rejected_where_not_allowed() {
    let dir = tmp_dir("reject");

    let f = write(
        &dir,
        "abst.fitsh",
        "pragma fitsh 1.0.0\ncontract A {\n    abstract PermitHACD(to, count: u32, names: bytes) {\n        return 1\n    }\n}\n",
    );
    let (ok, _, stderr) = run_build(&f);
    assert!(!ok);
    assert!(
        stderr.contains("cannot omit its type") && stderr.contains("PermitHACD"),
        "stderr={stderr}"
    );

    let f = write(
        &dir,
        "mix.fitsh",
        "pragma fitsh 1.0.0\ncontract M {\n    function external mix(a: u64, b) {\n        return a\n    }\n}\n",
    );
    let (ok, _, stderr) = run_build(&f);
    assert!(!ok);
    assert!(
        stderr.contains("mixes typed and untyped parameters"),
        "stderr={stderr}"
    );
    fs::remove_dir_all(&dir).ok();
}
