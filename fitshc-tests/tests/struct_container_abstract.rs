//! HARDENING H6 lane · plan item H6-5 — abstract hooks at CLI level: the
//! signature binding against the fixed hook table (names, arity, param
//! types, integer error-code returns), typed-only parameters, the CN23
//! reference-form rejection, modifier conflicts, duplicates, error
//! POSITIONING inside hook bodies, and the C9 no-region law pair: a
//! bytecode hook's reference table decodes burn regions (its const stays
//! burnable) while an `abstract ircode` hook carries NO regions — its
//! references are invisible to the burn table (RefInNonBurnableFunction).
//!
//! Laws probed 2026-12-07 against fullnode `b763451e`
//! (`vm/src/fitshc/parse_top.rs` abstract arm + `vm/src/fitshc/burn.rs` are
//! the L0 authorities).

use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;

const EXE: &str = env!("CARGO_BIN_EXE_fitshc");
const FIXTURE: &str = "tests/fixtures/struct-container/abstract_legal.fitsh";

struct Proj {
    dir: PathBuf,
}

impl Proj {
    fn new(tag: &str) -> Proj {
        let dir = std::env::temp_dir().join(format!(
            "fitshc-h6e-{}-{}-{}",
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

    fn write(&self, name: &str, text: &str) -> PathBuf {
        let p = self.dir.join(name);
        std::fs::write(&p, text).unwrap();
        p
    }

    fn fixture(&self, fixture_rel: &str, name: &str) -> PathBuf {
        let src = Path::new(env!("CARGO_MANIFEST_DIR")).join(fixture_rel);
        let dst = self.dir.join(name);
        std::fs::copy(&src, &dst).unwrap_or_else(|e| panic!("copy {fixture_rel}: {e}"));
        dst
    }

    fn build(&self, args: &[&str]) -> (Option<i32>, String, String) {
        let out = Command::new(EXE)
            .arg("build")
            .args(args)
            .current_dir(&self.dir)
            .env("FITSHC_CACHE", self.dir.join("cache"))
            .env_remove("HACASH_STORAGE_FEE_PERIODS")
            .output()
            .expect("spawn fitshc build");
        (
            out.status.code(),
            String::from_utf8_lossy(&out.stdout).to_string(),
            String::from_utf8_lossy(&out.stderr).to_string(),
        )
    }

    fn ok(&self, args: &[&str]) -> String {
        let (code, out, err) = self.build(args);
        assert_eq!(
            code,
            Some(0),
            "build {args:?} failed (expect: legal abstract shapes compile)\nstdout: {out}\nstderr: {err}"
        );
        out
    }

    fn rejects(&self, src: &str, needle: &str, semantics: &str) {
        let path = self.write("neg.fitsh", src);
        let (code, _out, err) = self.build(&[path.to_str().unwrap()]);
        assert_ne!(
            code,
            Some(0),
            "expected compile failure ({semantics}) but succeeded:\n{src}"
        );
        assert!(
            err.contains(needle),
            "directed-error needle mismatch\n  expect semantics: {semantics}\n  expect needle: {needle}\n  got stderr: {err}\n  source:\n{src}"
        );
    }

    fn json(&self, unit: &str) -> Value {
        let bytes = std::fs::read(
            self.dir
                .join("target/release")
                .join(format!("{unit}.build.json")),
        )
        .unwrap_or_else(|e| panic!("read {unit}.build.json: {e}"));
        serde_json::from_slice(&bytes).unwrap_or_else(|e| panic!("parse {unit}.build.json: {e}"))
    }
}

// ---------------------------------------------------------------------------
// E-positive · legal hook shapes (fixture)
// ---------------------------------------------------------------------------

#[test]
fn legal_abstract_hooks_build() {
    let p = Proj::new("legal");
    p.fixture(FIXTURE, "abstract_legal.fitsh");
    p.ok(&["abstract_legal.fitsh"]);
    let code = std::fs::read(p.dir.join("target/release/AbstractLegal.code")).expect("artifact");
    assert!(!code.is_empty());
}

// ---------------------------------------------------------------------------
// E-negative · signature binding against the fixed table
// ---------------------------------------------------------------------------

#[test]
fn signature_binding_directed_errors() {
    let p = Proj::new("sig");
    let cases: &[(&str, &str, &str)] = &[
        (
            "contract C { abstract nosuch(code: u64) -> u64 { return code } }",
            "AbstCall name nosuch not found",
            "hook names are the fixed AbstCall table, not free identifiers",
        ),
        (
            "contract C { abstract PermitHAC(to: address) -> u64 { return 1 } }",
            "params length mismatch: expected 2, got 1",
            "hook arity is fixed by the table",
        ),
        (
            "contract C { abstract PermitHAC(to: address, data: u64) -> u64 { return 1 } }",
            "param 1 type mismatch",
            "hook param types are fixed by the table (slot 1 is Bytes)",
        ),
        (
            "contract C { abstract PermitHAC(to: address, data: bytes) -> bytes { return data } }",
            "return type must be integer",
            "hook returns are integer error codes",
        ),
        (
            "contract C { abstract PermitHAC(to: address, data) -> u64 { return 1 } }",
            "cannot omit its type",
            "hook params cannot omit types (T4)",
        ),
        (
            "contract C { struct Token { id: u64 } abstract PermitHAC(to: address, data: ref Token) -> u64 { return 1 } }",
            "reference-form struct 'ref Token' is not allowed",
            "CN23: ref-form structs are rejected in hook signatures",
        ),
        (
            "contract C { abstract PermitHAC(to: address, data: bytes) -> u64 { return 1 } abstract PermitHAC(to: address, data: bytes) -> u64 { return 2 } }",
            "duplicate abstract 'PermitHAC'",
            "duplicate hook declarations are directed",
        ),
    ];
    for (src, needle, semantics) in cases {
        p.rejects(src, needle, semantics);
    }
}

// ---------------------------------------------------------------------------
// E-negative · hook body error POSITIONING (file:line:col lands in the body)
// ---------------------------------------------------------------------------

#[test]
fn hook_body_errors_carry_body_positions() {
    let p = Proj::new("loc");
    // The undefined name sits on body line 5, column 23 (after `return HELP + `);
    // HELP itself is a declared contract const, so the hook body sees it.
    let src = "pragma fitsh 1.0.0\ncontract C {\n    const HELP: u64 = 7\n    abstract PermitHAC(to: address, data: bytes) -> u64 {\n        return HELP + nosuchvar\n    }\n}\n";
    let path = p.write("loc.fitsh", src);
    let (code, _out, err) = p.build(&[path.to_str().unwrap()]);
    assert_ne!(code, Some(0), "expected the hook body error");
    assert!(
        err.contains("loc.fitsh:5:23") && err.contains("not found: nosuchvar"),
        "hook body errors must carry the body's own file:line:col, got: {err}"
    );
}

// ---------------------------------------------------------------------------
// E-cross · C9 no-region law: bytecode hook decodes, ircode hook does not
// ---------------------------------------------------------------------------

/// `const HELP: u64 = 7` referenced ONLY inside a hook:
/// - bytecode hook: the reference decodes into a burn region → burnable.
/// - `abstract ircode` hook: no regions (not decoded) → the reference is
///   invisible to the burn table → RefInNonBurnableFunction.
#[test]
fn c9_no_region_law_bytecode_hook_decodes_ircode_hook_does_not() {
    // bytecode hook side
    let a = Proj::new("c9-bc");
    let sa = a.write(
        "a.fitsh",
        "pragma fitsh 1.0.0\ncontract A {\n    const HELP: u64 = 7\n    abstract PermitHAC(to: address, data: bytes) -> u64 {\n        return HELP + data[0]\n    }\n    function external touch() -> u64 { return 1 }\n}\n",
    );
    a.ok(&[sa.to_str().unwrap()]);
    let doc = a.json("A");
    let consts = doc["burn_relocation"]["consts"]
        .as_array()
        .expect("burn_relocation.consts");
    let help = consts
        .iter()
        .find(|c| c["name"] == "HELP")
        .expect("HELP slot");
    assert_eq!(
        help["burnable"],
        serde_json::json!(true),
        "HELP slot: {help}"
    );
    assert_eq!(help["refs_in_burnable_fns"], serde_json::json!(1));
    let funcs = doc["burn_relocation"]["funcs"]
        .as_array()
        .expect("burn_relocation.funcs");
    let hook = funcs
        .iter()
        .find(|f| f["target"].get("abst").is_some())
        .expect("the hook's funcs entry");
    assert!(
        hook["regions"].as_array().expect("regions").len() >= 1,
        "bytecode hook must decode regions: {hook}"
    );

    // ircode hook side
    let b = Proj::new("c9-irc");
    let sb = b.write(
        "b.fitsh",
        "pragma fitsh 1.0.0\ncontract A {\n    const HELP: u64 = 7\n    abstract ircode Change() -> u64 {\n        return HELP\n    }\n    function external touch() -> u64 { return 1 }\n}\n",
    );
    b.ok(&[sb.to_str().unwrap()]);
    let doc = b.json("A");
    let consts = doc["burn_relocation"]["consts"]
        .as_array()
        .expect("burn_relocation.consts");
    let help = consts
        .iter()
        .find(|c| c["name"] == "HELP")
        .expect("HELP slot");
    assert_eq!(
        help["burnable"],
        serde_json::json!(false),
        "HELP slot: {help}"
    );
    assert_eq!(
        help["refusal"],
        serde_json::json!("RefInNonBurnableFunction"),
        "ircode hook references are non-burnable: {help}"
    );
    assert_eq!(help["refs_in_burnable_fns"], serde_json::json!(0));
}
