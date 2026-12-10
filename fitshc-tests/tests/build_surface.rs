//! HARDENING H3 lane — the `fitshc build` artifact surface through the real
//! binary: the product-set matrix (`.code` / `.lockscript` / `.build.json` /
//! `.contractmap.json` × `--unit` / `--all` × debug/release), the
//! `build.json` schema (field-set snapshots, `burn_relocation` structure,
//! `source_hash` / output digest, address-slot `default_addr` semantics,
//! the burnable `consts` list and its `refusal` labels), `--require-burn`
//! against the recompile fallback, the kernel/body/header resolution chains
//! (`--calc` / `--body` / `--header-path` / `--use-cache`), the `--const` /
//! `--addr` compile-time overrides, multi-unit files and the `[project] main`
//! fallback.
//!
//! Every case here is kernel-FREE (no rust toolchain driven): fitsh-body
//! kernels and prebuilt containers only, so the file stays fast enough for
//! the 7-lane shared machine.
//!
//! Laws come from the plan §H3 plus `fitshc/src/bin/fitshc/build.rs` /
//! `main.rs` / `burn_wire.rs` at fullnode `b763451e`.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;
use vm::calc::sha256_bytes;

const EXE: &str = env!("CARGO_BIN_EXE_fitshc");
const FIXTURES: &str = "tests/fixtures/build-surface";

/// CONTRACT-type address (the one every hardening fixture reuses).
const CONTRACT_ADDR: &str = "emqjNS9PscqdBpMtnC3Jfuc4mvZUPYTPS";
/// USER-type address — rejected where a contract address is required.
const USER_ADDR: &str = "1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9";

// ---------------------------------------------------------------------------
// harness
// ---------------------------------------------------------------------------

struct Proj {
    dir: PathBuf,
}

impl Proj {
    fn new(tag: &str) -> Proj {
        let dir = std::env::temp_dir().join(format!(
            "fitshc-h3s-{}-{}-{}",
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

    /// Copy a `tests/fixtures/build-surface/<name>` file into the project
    /// (optionally under a different project-local name) and return its path.
    fn fixture(&self, name: &str, as_name: &str) -> PathBuf {
        let src = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join(FIXTURES)
            .join(name);
        let dst = self.dir.join(as_name);
        std::fs::copy(&src, &dst).unwrap_or_else(|e| panic!("copy {name}: {e}"));
        dst
    }

    fn write(&self, rel: &str, text: &str) -> PathBuf {
        let p = self.dir.join(rel);
        if let Some(parent) = p.parent() {
            std::fs::create_dir_all(parent).unwrap();
        }
        std::fs::write(&p, text).unwrap();
        p
    }

    fn mkdir(&self, rel: &str) -> PathBuf {
        let d = self.dir.join(rel);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    /// Run `fitshc build …` in the project dir. Environment is hermetic: a
    /// private FITSHC_CACHE and no ambient storage-fee periods.
    fn build(&self, args: &[&str]) -> (Option<i32>, String, String) {
        self.build_in(&self.dir, args)
    }

    fn build_in(&self, cwd: &Path, args: &[&str]) -> (Option<i32>, String, String) {
        let out = Command::new(EXE)
            .arg("build")
            .args(args)
            .current_dir(cwd)
            .env("FITSHC_CACHE", self.dir.join("cache"))
            .env_remove("HACASH_STORAGE_FEE_PERIODS")
            .output()
            .expect("run fitshc build");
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
            "build {args:?} failed\nstdout: {out}\nstderr: {err}"
        );
        out
    }

    fn fails(&self, args: &[&str]) -> String {
        let (code, out, err) = self.build(args);
        assert_ne!(
            code,
            Some(0),
            "build {args:?} unexpectedly succeeded: {out}"
        );
        err
    }

    fn read(&self, rel: &str) -> Vec<u8> {
        std::fs::read(self.dir.join(rel)).unwrap_or_else(|e| panic!("read {rel}: {e}"))
    }

    fn json(&self, rel: &str) -> Value {
        serde_json::from_slice(&self.read(rel)).unwrap_or_else(|e| panic!("parse {rel}: {e}"))
    }

    /// The sorted (name, bytes) list of every file under `rel` — the whole
    /// artifact set of one flavor dir in comparable form.
    fn artifact_set(&self, rel: &str) -> Vec<(String, Vec<u8>)> {
        let root = self.dir.join(rel);
        let mut out: Vec<(String, Vec<u8>)> = std::fs::read_dir(&root)
            .unwrap_or_else(|e| panic!("read_dir {rel}: {e}"))
            .flatten()
            .filter(|e| e.file_type().map(|t| t.is_file()).unwrap_or(false))
            .map(|e| {
                let name = e.file_name().to_string_lossy().to_string();
                let bytes = std::fs::read(e.path()).unwrap();
                (name, bytes)
            })
            .collect();
        out.sort_by(|a, b| a.0.cmp(&b.0));
        out
    }

    fn names(&self, rel: &str) -> BTreeSet<String> {
        self.artifact_set(rel).into_iter().map(|(n, _)| n).collect()
    }
}

fn keys_of(doc: &Value) -> BTreeSet<&str> {
    doc.as_object()
        .expect("build.json is an object")
        .keys()
        .map(|k| k.as_str())
        .collect()
}

fn sha256_hex(bytes: &[u8]) -> String {
    hex::encode(sha256_bytes(bytes))
}

fn json_str(s: &str) -> Value {
    Value::String(s.to_string())
}

/// The `burn_relocation` consts entry schema, rendered for failures.
fn const_slot_report(c: &Value) -> String {
    format!(
        "{} burnable={} refusal={:?} declared={:?} refs={} defdep={} ctime={}",
        c["name"].as_str().unwrap_or("?"),
        c["burnable"].as_bool().unwrap_or(false),
        c["refusal"].as_str(),
        c["declared_ty"].as_str(),
        c["refs_in_burnable_fns"].as_u64().unwrap_or(0),
        c["has_definition_dependents"].as_bool().unwrap_or(false),
        c["has_compile_time_face"].as_bool().unwrap_or(false),
    )
}

// ---------------------------------------------------------------------------
// A1 · artifact-set matrix
// ---------------------------------------------------------------------------

/// A kernel-free contract unit ships exactly `.code` + `.contractmap.json` +
/// `.build.json` under `<target>/release` — no `.lockscript`, no `.deploy.json`
/// (retired), no `.hcf1` (no kernel), nothing else.
#[test]
fn contract_unit_release_artifact_set() {
    let p = Proj::new("set-contract");
    p.fixture("single_contract.fitsh", "c.fitsh");
    p.ok(&["c.fitsh"]);
    let set = p.names("target/release");
    assert_eq!(
        set,
        BTreeSet::from([
            "Single.code".to_string(),
            "Single.contractmap.json".to_string(),
            "Single.build.json".to_string(),
        ]),
        "unexpected artifact set: {set:?}"
    );
}

/// Sanity rail for the test above: the artifact name is the CONTRACT name
/// (`Single`), not the file stem.
#[test]
fn artifact_name_is_the_contract_name_not_the_file_stem() {
    let p = Proj::new("set-unitname");
    p.fixture("single_contract.fitsh", "totally-different.fitsh");
    p.ok(&["totally-different.fitsh"]);
    let set = p.names("target/release");
    assert_eq!(
        set,
        BTreeSet::from([
            "Single.code".to_string(),
            "Single.contractmap.json".to_string(),
            "Single.build.json".to_string(),
        ]),
        "artifacts must be named after the contract: {set:?}"
    );
}

/// `--debug` moves the whole artifact set to `<target>/debug`; the release
/// dir stays absent (flavor selects the directory, not a suffix).
#[test]
fn debug_flavor_builds_into_the_debug_dir() {
    let p = Proj::new("set-debug");
    p.fixture("single_contract.fitsh", "c.fitsh");
    p.ok(&["c.fitsh", "--debug"]);
    let dbg = p.names("target/debug");
    assert_eq!(
        dbg,
        BTreeSet::from([
            "Single.code".to_string(),
            "Single.contractmap.json".to_string(),
            "Single.build.json".to_string(),
        ]),
        "debug set: {dbg:?}"
    );
    assert!(
        !p.dir.join("target/release").exists(),
        "--debug must not touch target/release"
    );
    let flags = p.json("target/debug/Single.build.json")["flags"].clone();
    assert_eq!(flags["debug_flavor"], serde_json::json!(true), "{flags}");
}

/// A lockscript unit ships `.lockscript` + `<unit>.lockscript.json` +
/// `<address>.lockscript.json` + `.build.json` (with the `address` field) —
/// and never a `.code` / `.contractmap.json`.
#[test]
fn lockscript_unit_artifact_set() {
    let p = Proj::new("set-lockscript");
    p.fixture("lockscript_plain.fitsh", "lks.fitsh");
    p.ok(&["lks.fitsh"]);
    let doc = p.json("target/release/lks.build.json");
    let addr = doc["address"]
        .as_str()
        .expect("lockscript build.json address")
        .to_string();
    let set = p.names("target/release");
    assert_eq!(
        set,
        BTreeSet::from([
            "lks.lockscript".to_string(),
            "lks.lockscript.json".to_string(),
            format!("{addr}.lockscript.json"),
            "lks.build.json".to_string(),
        ]),
        "lockscript set: {set:?}"
    );
    let script = p.read("target/release/lks.lockscript");
    assert_eq!(
        doc["output"]["sha256"],
        json_str(&sha256_hex(&script)),
        "output digest must cover the shipped .lockscript"
    );
    // The address-named manifest is a byte-equal twin of the unit-named one.
    assert_eq!(
        p.read(&format!("target/release/{addr}.lockscript.json")),
        p.read("target/release/lks.lockscript.json"),
        "the two lockscript manifests are the same bytes"
    );
}

/// A multi-unit file with no `--unit` builds the LAST principal only
/// (usage: "default: last principal in the file").
#[test]
fn multi_unit_file_default_builds_the_last_principal() {
    let p = Proj::new("set-last");
    p.fixture("multi_units.fitsh", "multi.fitsh");
    p.ok(&["multi.fitsh"]);
    let set = p.names("target/release");
    assert!(
        set.contains("B.code") && !set.contains("A.code"),
        "default must emit the last principal B only: {set:?}"
    );
}

/// `--unit A` emits exactly that unit; an unknown name is a directed error
/// listing the available units.
#[test]
fn explicit_unit_selects_and_unknown_unit_errors() {
    let p = Proj::new("set-select");
    p.fixture("multi_units.fitsh", "multi.fitsh");
    p.ok(&["multi.fitsh", "--unit", "A"]);
    let set = p.names("target/release");
    assert!(
        set.contains("A.code") && !set.contains("B.code"),
        "--unit A must emit A only: {set:?}"
    );
    let err = p.fails(&["multi.fitsh", "--unit", "Zed"]);
    assert!(
        err.contains("unit 'Zed' not found") && err.contains("A, B"),
        "expected the not-found error naming the available units: {err}"
    );
}

// ---------------------------------------------------------------------------
// A2 · build.json schema
// ---------------------------------------------------------------------------

/// Field-set snapshot of a plain contract build (no toml, no kernel): the
/// manifest has exactly the documented top-level keys, `kernels` is empty,
/// `fitsh_toml_sha256` is null, and both digests are real sha256 of the
/// bytes on disk (the source_hash + output face of plan §H3 item 2).
#[test]
fn build_json_field_set_snapshot_plain_contract() {
    let p = Proj::new("schema-contract");
    p.fixture("single_contract.fitsh", "c.fitsh");
    p.ok(&["c.fitsh"]);
    let doc = p.json("target/release/Single.build.json");
    assert_eq!(
        keys_of(&doc),
        BTreeSet::from([
            "fitshc",
            "unit",
            "fitsh_toml_sha256",
            "sources",
            "kernels",
            "output",
            "flags",
            // Every contract build carries the burn relocation table (the
            // burnable list; empty here) — the C9 wire-A face.
            "burn_relocation",
        ]),
        "top-level field set drifted: {doc}"
    );
    let rel = &doc["burn_relocation"];
    assert_eq!(
        keys_of(rel),
        BTreeSet::from([
            "function_size",
            "funcs",
            "consts",
            "addrs",
            "function_reports"
        ]),
        "{rel}"
    );
    assert_eq!(doc["unit"], json_str("Single"));
    assert_eq!(doc["fitshc"], json_str(env!("CARGO_PKG_VERSION")));
    assert!(doc["fitsh_toml_sha256"].is_null(), "no toml → null: {doc}");
    assert_eq!(doc["kernels"], serde_json::json!([]));

    let sources = doc["sources"].as_array().expect("sources array");
    assert_eq!(sources.len(), 1, "{doc}");
    assert_eq!(sources[0]["path"], json_str("c.fitsh"), "{doc}");
    assert_eq!(
        sources[0]["sha256"],
        json_str(&sha256_hex(&p.read("c.fitsh"))),
        "sources[].sha256 must digest the source bytes"
    );
    let flags = &doc["flags"];
    assert_eq!(
        keys_of(flags),
        BTreeSet::from([
            "header_check",
            // the retired `use_cache` face → `prefer_artifacts` (B1/84ae5017).
            "prefer_artifacts",
            "strict",
            "assert_as_require_line",
            "guard_level",
            "require_as_assert",
            "debug_flavor",
        ]),
        "flags field set drifted: {flags}"
    );
    assert_eq!(
        flags["guard_level"],
        json_str("L2"),
        "compiler default: {flags}"
    );
    assert_eq!(flags["debug_flavor"], serde_json::json!(false), "{flags}");

    let output = &doc["output"];
    assert_eq!(keys_of(output), BTreeSet::from(["sha256"]), "{output}");
    assert_eq!(
        output["sha256"],
        json_str(&sha256_hex(&p.read("target/release/Single.code"))),
        "output.sha256 must digest the shipped .code"
    );
    // Reproducibility face: no absolute path anywhere in the manifest.
    let text = String::from_utf8(p.read("target/release/Single.build.json")).unwrap();
    assert!(
        !text.contains(&p.dir.display().to_string()),
        "absolute path leaked into build.json: {text}"
    );
}

/// The lockscript manifest adds exactly one top-level key — `address`.
#[test]
fn build_json_field_set_snapshot_lockscript() {
    let p = Proj::new("schema-lks");
    p.fixture("lockscript_plain.fitsh", "lks.fitsh");
    p.ok(&["lks.fitsh"]);
    let doc = p.json("target/release/lks.build.json");
    assert_eq!(
        keys_of(&doc),
        BTreeSet::from([
            "fitshc",
            "unit",
            "fitsh_toml_sha256",
            "sources",
            "kernels",
            "output",
            "flags",
            "address",
            // The lockscript face of the relocation table: the burn PLAN.
            "burn_relocation",
        ]),
        "lockscript manifest field set drifted: {doc}"
    );
    assert_eq!(
        keys_of(&doc["burn_relocation"]),
        BTreeSet::from(["leaves", "lib_slots", "consts"]),
        "the lockscript plan schema: {doc}"
    );
    assert!(
        doc["address"].as_str().unwrap().len() >= 30,
        "address is the readable merkle form: {doc}"
    );
}

/// `burn_relocation` section structure of a plain contract build: exact key
/// set at the section level and per entry kind (consts / addrs /
/// function_reports), per `burn_wire::burn_relocation_json`.
#[test]
fn burn_relocation_section_structure() {
    let p = Proj::new("schema-reloc");
    p.fixture("consts_burnable.fitsh", "c.fitsh");
    p.ok(&["c.fitsh"]);
    let doc = p.json("target/release/CB.build.json");
    let rel = doc
        .get("burn_relocation")
        .expect("plain builds carry the table");
    assert_eq!(
        keys_of(&rel),
        BTreeSet::from([
            "function_size",
            "funcs",
            "consts",
            "addrs",
            "function_reports"
        ]),
        "burn_relocation field set drifted: {rel}"
    );
    let consts = rel["consts"].as_array().unwrap();
    assert_eq!(consts.len(), 1, "one referenced slot: {rel}");
    assert_eq!(
        keys_of(&consts[0]),
        BTreeSet::from([
            "name",
            "declared_ty",
            "burnable",
            "refusal",
            "refs_in_burnable_fns",
            "has_definition_dependents",
            "has_compile_time_face",
        ]),
        "consts entry schema drifted: {}",
        const_slot_report(&consts[0])
    );
    let addrs = rel["addrs"].as_array().unwrap();
    assert!(addrs.is_empty(), "no library slots in this source: {rel}");
    let funcs = rel["function_reports"].as_array().unwrap();
    for f in funcs {
        assert_eq!(
            keys_of(&f),
            BTreeSet::from(["target", "patchable", "refusal"]),
            "function_reports entry schema drifted: {f}"
        );
    }
}

/// The burnable `consts` list and its refusal labels (the Debug spellings of
/// `SlotRefusal`): a typed referenced u64 is burnable with `refusal: null`;
/// an untyped slot reports `NoTypeAnnotation`; a definition-dependent slot
/// reports `DefinitionDependent`; the never-referenced const is not even a
/// slot (nothing binds it).
#[test]
fn consts_burnable_list_and_refusal_labels() {
    let p = Proj::new("schema-refusals");
    p.fixture("consts_refusals.fitsh", "c.fitsh");
    p.ok(&["c.fitsh"]);
    let rel = p.json("target/release/RF.build.json")["burn_relocation"].clone();
    let by_name: BTreeMap<String, Value> = rel["consts"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| (c["name"].as_str().unwrap().to_string(), c.clone()))
        .collect();
    let untyped = by_name
        .get("UNTYPED")
        .unwrap_or_else(|| panic!("UNTYPED slot missing: {:?}", by_name.keys()));
    assert_eq!(untyped["burnable"], serde_json::json!(false), "{untyped}");
    assert_eq!(
        untyped["refusal"],
        json_str("NoTypeAnnotation"),
        "untyped slot refusal label: {}",
        const_slot_report(untyped)
    );
    assert!(untyped["declared_ty"].is_null(), "{untyped}");
    let dep = by_name.get("DEP").expect("DEP slot missing");
    assert_eq!(
        dep["refusal"],
        json_str("DefinitionDependent"),
        "definition-dependent refusal label: {}",
        const_slot_report(dep)
    );
    assert_eq!(dep["declared_ty"], json_str("u64"), "{dep}");
    assert!(
        !by_name.contains_key("UNUSED"),
        "never-referenced constants carry no slot (nothing binds them): {:?}",
        by_name.keys()
    );
    assert!(
        !by_name.contains_key("DERIVED"),
        "the dependent const is referenced nowhere either: {:?}",
        by_name.keys()
    );
}

/// The third kernel-free-reachable refusal label: a reference inside an
/// `ircode` (non-burnable) function classifies the slot as
/// `RefInNonBurnableFunction` even though a burnable reference also exists
/// (the gate is "any non-burnable reference refuses").
#[test]
fn refusal_label_ref_in_non_burnable_function() {
    let p = Proj::new("schema-ir-refusal");
    p.fixture("const_ircode_ref.fitsh", "c.fitsh");
    p.ok(&["c.fitsh"]);
    let rel = p.json("target/release/IR.build.json")["burn_relocation"].clone();
    let consts = rel["consts"].as_array().unwrap();
    assert_eq!(consts.len(), 1, "{rel}");
    assert_eq!(
        consts[0]["refusal"],
        json_str("RefInNonBurnableFunction"),
        "the ircode reference refuses the slot: {}",
        const_slot_report(&consts[0])
    );
    assert_eq!(consts[0]["burnable"], serde_json::json!(false), "{rel}");
    assert_eq!(
        consts[0]["refs_in_burnable_fns"],
        serde_json::json!(1),
        "{rel}"
    );
}

/// A value whose TYPE is outside the declared slot's cluster is a directed
/// error (no cross-cluster casts), and nothing ships.
#[test]
fn const_type_mismatch_directed_error() {
    let p = Proj::new("const-type");
    p.fixture("consts_burnable.fitsh", "c.fitsh");
    for value in ["true", "0xaabb"] {
        let err = p.fails(&["c.fitsh", "--const", &format!("X={value}")]);
        assert!(
            err.contains("outside the same-cluster domain"),
            "--const X={value} must be a cluster error: {err}"
        );
    }
    assert!(
        !p.dir.join("target").exists(),
        "a rejected override ships nothing"
    );
}

/// Address-slot `default_addr` semantics (plan §H3 item 2): an INLINE
/// `library [Callee: <addr>]` records the address itself; a name-only slot
/// resolved by `[addr]` records `null` (the resolved value is a binding, not
/// a default) and the burn record carries the bound value instead.
#[test]
fn default_addr_inline_is_some_and_name_only_binding_is_null() {
    // Inline: no bindings at all → plain compile, default_addr = the address.
    let p = Proj::new("schema-addr-inline");
    p.fixture("addr_inline.fitsh", "c.fitsh");
    p.ok(&["c.fitsh"]);
    let doc = p.json("target/release/AI.build.json");
    let addrs = doc["burn_relocation"]["addrs"].as_array().unwrap();
    assert_eq!(addrs.len(), 1, "{doc}");
    assert_eq!(addrs[0]["name"], json_str("Callee"), "{doc}");
    assert_eq!(addrs[0]["table"], json_str("library"), "{doc}");
    assert_eq!(addrs[0]["index"], serde_json::json!(0), "{doc}");
    assert_eq!(
        keys_of(&addrs[0]),
        BTreeSet::from(["name", "table", "index", "default_addr"]),
        "addrs entry schema drifted: {}",
        addrs[0]
    );
    assert_eq!(
        addrs[0]["default_addr"],
        json_str(CONTRACT_ADDR),
        "inline default is the source address: {doc}"
    );
    assert!(
        doc.get("burn").is_none(),
        "no bindings → no burn section: {doc}"
    );

    // Name-only + [addr] binding: default_addr stays null; the burn record
    // carries the resolved binding.
    let q = Proj::new("schema-addr-named");
    q.fixture("addr_name_only.fitsh", "c.fitsh");
    q.write(
        "fitsh.toml",
        &format!("[const]\nX = 5\n[addr]\nCallee = \"{CONTRACT_ADDR}\"\n"),
    );
    q.ok(&["c.fitsh"]);
    let doc = q.json("target/release/AN.build.json");
    let addrs = doc["burn_relocation"]["addrs"].as_array().unwrap();
    assert_eq!(addrs.len(), 1, "{doc}");
    assert!(
        addrs[0]["default_addr"].is_null(),
        "the [addr] value is a binding, not a default: {doc}"
    );
    let bindings = doc["burn"]["bindings"]
        .as_array()
        .expect("burn record bindings");
    assert!(
        bindings
            .iter()
            .any(|b| b["name"] == json_str("Callee") && b["value"] == json_str(CONTRACT_ADDR)),
        "the record carries the address binding: {bindings:?}"
    );
    assert!(
        bindings
            .iter()
            .any(|b| b["name"] == json_str("X") && b["value"] == json_str("5")),
        "the record carries the const binding too: {bindings:?}"
    );
}

/// A `fitsh.toml` present next to the entry digests into
/// `fitsh_toml_sha256`; the contract bytes are unchanged by it (the record
/// differs on purpose).
#[test]
fn toml_digest_lands_in_the_manifest() {
    let p = Proj::new("schema-tomldigest");
    p.fixture("single_contract.fitsh", "c.fitsh");
    p.write("fitsh.toml", "# nothing configured\n");
    p.ok(&["c.fitsh"]);
    let doc = p.json("target/release/Single.build.json");
    assert_eq!(
        doc["fitsh_toml_sha256"],
        json_str(&sha256_hex(&p.read("fitsh.toml"))),
        "{doc}"
    );
}

// ---------------------------------------------------------------------------
// A3 · --require-burn vs the recompile fallback
// ---------------------------------------------------------------------------

/// `--require-burn` with a burnable binding succeeds: the burn section
/// marks `recompiled: false`, carries the binding, and stdout announces the
/// burn (no silent fallback).
#[test]
fn require_burn_hits_burnable_binding_succeeds() {
    let p = Proj::new("rb-hit");
    p.fixture("consts_burnable.fitsh", "c.fitsh");
    let out = p.ok(&["c.fitsh", "--const", "X=7", "--require-burn"]);
    assert!(
        out.contains("Burn: 'CB'"),
        "burn announcement missing: {out}"
    );
    let doc = p.json("target/release/CB.build.json");
    let burn = doc.get("burn").expect("burn section present");
    assert_eq!(burn["recompiled"], serde_json::json!(false), "{burn}");
    assert_eq!(
        burn["bindings"],
        serde_json::json!([{ "name": "X", "value": "7" }]),
        "{burn}"
    );
    assert_eq!(
        burn["output_sha256"],
        json_str(&sha256_hex(&p.read("target/release/CB.code"))),
        "the record covers the shipped bytes: {burn}"
    );
    assert!(
        burn["template_sha256"].as_str().unwrap().len() == 64,
        "template hash is a sha256 hex: {burn}"
    );
}

/// `--require-burn` on an unburnable slot refuses the fallback outright:
/// directed error, NO artifact served, not even the artifact directory
/// (the publish transaction drops on any failure).
#[test]
fn require_burn_refuses_unburnable_fallback_and_writes_nothing() {
    let p = Proj::new("rb-refuse");
    p.fixture("const_untyped.fitsh", "c.fitsh");
    let err = p.fails(&["c.fitsh", "--const", "X=7", "--require-burn"]);
    assert!(
        err.contains("--require-burn") && err.contains("no artifact served"),
        "expected the refusal naming the flag: {err}"
    );
    assert!(
        !p.dir.join("target").exists(),
        "a refused build must not create the artifact root"
    );
}

/// `--no-fallback` is an alias: the same refusal with the same face.
#[test]
fn no_fallback_alias_arms_the_same_refusal() {
    let p = Proj::new("rb-alias");
    p.fixture("const_untyped.fitsh", "c.fitsh");
    let err = p.fails(&["c.fitsh", "--const", "X=7", "--no-fallback"]);
    assert!(
        err.contains("--require-burn"),
        "the alias must arm the same switch: {err}"
    );
}

/// `--require-burn` with NO bindings at all is a plain build — nothing to
/// burn, the flag stays inert (build keeps zero-hit legal).
#[test]
fn require_burn_without_bindings_is_a_plain_build() {
    let p = Proj::new("rb-plain");
    p.fixture("single_contract.fitsh", "c.fitsh");
    let out = p.ok(&["c.fitsh", "--require-burn"]);
    assert!(out.contains("Generated:"), "{out}");
    let doc = p.json("target/release/Single.build.json");
    assert!(
        doc.get("burn").is_none(),
        "no bindings → no burn section: {doc}"
    );
}

/// Without `--require-burn` the same unburnable binding falls back to a
/// full recompile — loudly: warning on stderr, the record marks
/// `recompiled: true`, the served bytes equal the variant-source build (the
/// C9 differential law through the build CLI).
#[test]
fn fallback_serves_recompile_marked_and_variant_equal() {
    let p = Proj::new("rb-fallback");
    p.fixture("const_untyped.fitsh", "c.fitsh");
    let (code, out, err) = p.build(&["c.fitsh", "--const", "X=7"]);
    assert_eq!(code, Some(0), "stdout={out} stderr={err}");
    assert!(
        err.contains("the bindings did not burn") && err.contains("NoTypeAnnotation"),
        "fallback must warn on stderr with the reason: {err}"
    );
    let doc = p.json("target/release/CU.build.json");
    assert_eq!(
        doc["burn"]["recompiled"],
        serde_json::json!(true),
        "the record marks the fallback: {doc}"
    );
    let served = p.read("target/release/CU.code");

    // The variant build (X=7 baked in the source) must equal the fallback.
    let q = Proj::new("rb-variant");
    let text = String::from_utf8(p.read("c.fitsh")).unwrap();
    q.write("v.fitsh", &text.replace("const X = 200", "const X = 7"));
    q.ok(&["v.fitsh"]);
    assert_eq!(
        served,
        q.read("target/release/CU.code"),
        "the fallback equals the variant-source build (C9 differential)"
    );
}

// ---------------------------------------------------------------------------
// A4 · resolution chains (--calc / --body / --header-path / --use-cache)
// ---------------------------------------------------------------------------

/// Kernel resolution priority: `--calc` (override) > fitsh body > `.rs`
/// source > prebuilt `.hcf1`. The poisoned `hash.rs` (meta that fails to
/// parse) is the tripwire: reaching it fails the build, so exit codes alone
/// prove which branch ran.
#[test]
fn calc_override_beats_poisoned_source_and_prebuilt() {
    let p = Proj::new("calc-priority");
    p.fixture("kernel_decl_only.fitsh", "decl.fitsh");
    p.fixture("kernel_poison.rs", "hash.rs");

    // Pack a genuine container from the fitsh-body kernel (no toolchain).
    // Prebuilt discovery is by KERNEL NAME, so the file must be `hash.hcf1`.
    p.fixture("kernel_body.fitsh", "body.mk.fitsh");
    let hcf1 = p.dir.join("hash.hcf1");
    let img = Command::new(EXE)
        .arg("image")
        .arg(p.dir.join("body.mk.fitsh"))
        .arg("-o")
        .arg(&hcf1)
        .output()
        .unwrap();
    let _ = std::fs::remove_file(p.dir.join("body.mk.fitsh"));
    assert!(
        img.status.success(),
        "image failed: {}",
        String::from_utf8_lossy(&img.stderr)
    );

    // Default order: the poisoned `.rs` is reached → directed meta error
    // (sources beat prebuilt artifacts, and a decl-only entry has no body).
    let err = p.fails(&["decl.fitsh"]);
    assert!(
        err.contains("unknown profile 'avx'"),
        "default must take the .rs road (poison trips): {err}"
    );

    // `--calc` beats every source form: the build succeeds and the kernel
    // line names the override path.
    let out = p.ok(&["decl.fitsh", "--calc", &format!("hash={}", hcf1.display())]);
    let line = out
        .lines()
        .find(|l| l.contains("Calc kernel 'hash'"))
        .expect("kernel line on stdout");
    assert!(
        line.contains(&hcf1.display().to_string()),
        "--calc override must name its path: {line}"
    );

    // `--use-cache` moves the prebuilt artifact ahead of the poisoned `.rs`.
    let out = p.ok(&["decl.fitsh", "--use-cache"]);
    let line = out
        .lines()
        .find(|l| l.contains("Calc kernel 'hash'"))
        .expect("kernel line on stdout");
    assert!(
        line.contains("hash.hcf1"),
        "--use-cache must serve the prebuilt container: {line}"
    );
}

/// The fitsh BODY beats the `.rs` and the prebuilt by default; `--use-cache`
/// flips the order and serves the prebuilt instead (that IS the cache law:
/// artifacts win over sources). The genuine container is packed once via
/// `image` — no toolchain anywhere.
#[test]
fn use_cache_flips_body_vs_prebuilt_order() {
    let p = Proj::new("usecache-order");
    p.fixture("kernel_body.fitsh", "body.fitsh");
    p.fixture("kernel_poison.rs", "hash.rs");
    p.fixture("kernel_body.fitsh", "body.mk.fitsh");
    let img = Command::new(EXE)
        .arg("image")
        .arg(p.dir.join("body.mk.fitsh"))
        .arg("-o")
        .arg(p.dir.join("hash.hcf1"))
        .output()
        .unwrap();
    let _ = std::fs::remove_file(p.dir.join("body.mk.fitsh"));
    assert!(
        img.status.success(),
        "image failed: {}",
        String::from_utf8_lossy(&img.stderr)
    );

    let out = p.ok(&["body.fitsh"]);
    let line = out
        .lines()
        .find(|l| l.contains("Calc kernel 'hash'"))
        .expect("kernel line");
    assert!(
        line.contains("built from body.fitsh"),
        "default order must serve the fitsh body: {line}"
    );

    let out = p.ok(&["body.fitsh", "--use-cache"]);
    let line = out
        .lines()
        .find(|l| l.contains("Calc kernel 'hash'"))
        .expect("kernel line");
    assert!(
        line.contains("hash.hcf1"),
        "--use-cache must jump the prebuilt ahead of the body: {line}"
    );
}

/// Malformed `--calc` / `--body` values are directed parse errors.
#[test]
fn junk_calc_and_body_forms_rejected() {
    let p = Proj::new("chain-junk");
    p.fixture("single_contract.fitsh", "c.fitsh");
    for flag in ["--calc", "--body"] {
        let err = p.fails(&["c.fitsh", flag, "noform"]);
        assert!(
            err.contains("expects name=path"),
            "{flag} noform must be a directed error: {err}"
        );
    }
}

/// Body-file chain: a bodyless declaration fails naming the function and
/// both repairs (sibling `hi.fi` / `--body hi=<path>`); an explicit
/// `--body` outside the entry directory is rejected BEFORE any artifact
/// write.
#[test]
fn body_chain_sibling_explicit_and_outside_rejected() {
    let p = Proj::new("body-chain");
    p.fixture("body_decl_only.fitsh", "d.fitsh");

    // Negative: no body anywhere → directed error naming the function.
    let err = p.fails(&["d.fitsh"]);
    assert!(
        err.contains("'hi'") && err.contains("--body"),
        "missing body must name the function and the repair: {err}"
    );
    assert!(!p.dir.join("target").exists(), "no artifacts on failure");

    // Positive: the sibling `hi.fi` resolves.
    p.fixture("body_hi.fi", "hi.fi");
    p.ok(&["d.fitsh"]);
    assert!(p.dir.join("target/release/D.code").is_file());

    // Positive: `--body` wins by name even against a poisoned sibling.
    p.write(
        "hi.fi",
        "function external hi(name: bytes) -> bytes {\n    return 0x00\n}\n",
    );
    let good = p.mkdir("bodies");
    p.fixture("body_hi.fi", "bodies/hi.fi");
    let out = p.ok(&[
        "d.fitsh",
        "--body",
        &format!("hi={}", good.join("hi.fi").display()),
    ]);
    assert!(out.contains("Generated:"), "{out}");

    // Negative: the override path escapes the entry directory.
    let outside = Proj::new("body-outside");
    let ext = outside.fixture("body_hi.fi", "hi.fi");
    let err = p.fails(&["d.fitsh", "--body", &format!("hi={}", ext.display())]);
    assert!(err.contains("outside the entry directory"), "{err}");
}

/// `--header-path` extends the header search: a WRONG-signature header found
/// through it fails the `--header-check` build with the directed type error;
/// the RIGHT-signature header passes; an empty search dir (header not found)
/// keeps the build legal; and without `--header-check` the wrong header is
/// simply not consulted (default OFF, golden T7 C2).
#[test]
fn header_path_extends_the_header_search() {
    let p = Proj::new("header-path");
    p.fixture("header_caller.fitsh", "hc.fitsh");
    let wrong = p.mkdir("hdr-wrong");
    p.fixture("header_wrong.fitsh", "hdr-wrong/H.fitsh");
    let right = p.mkdir("hdr-right");
    p.fixture("header_right.fitsh", "hdr-right/H.fitsh");
    let empty = p.mkdir("hdr-empty");

    let err = p.fails(&[
        "hc.fitsh",
        "--header-check",
        "--header-path",
        wrong.to_str().unwrap(),
    ]);
    assert!(
        err.contains("expects 'bytes'"),
        "wrong-signature header must fail the check: {err}"
    );

    p.ok(&[
        "hc.fitsh",
        "--header-check",
        "--header-path",
        right.to_str().unwrap(),
    ]);

    // Header not found in the search dirs → no check → builds.
    p.ok(&[
        "hc.fitsh",
        "--header-check",
        "--header-path",
        empty.to_str().unwrap(),
    ]);

    // Default OFF: the wrong header present is not consulted.
    p.ok(&["hc.fitsh", "--header-path", wrong.to_str().unwrap()]);
}

// ---------------------------------------------------------------------------
// A5 · --const / --addr compile-time overrides
// ---------------------------------------------------------------------------

/// `--const` overriding the source default burns the CLI value in: the
/// artifact equals the variant-source build with the same value inline (the
/// binding never disagrees with the recompile).
#[test]
fn const_override_conflicts_with_source_default_and_burns_the_cli_value() {
    let p = Proj::new("const-conflict");
    p.fixture("consts_burnable.fitsh", "c.fitsh");
    p.ok(&["c.fitsh", "--const", "X=7"]);
    let burned = p.read("target/release/CB.code");

    let q = Proj::new("const-variant");
    q.fixture("variant_burnable.fitsh", "c.fitsh");
    q.ok(&["c.fitsh"]);
    assert_eq!(
        burned,
        q.read("target/release/CB.code"),
        "the burned build equals the variant-source build"
    );
}

/// An override outside the declared width is a directed error (the
/// recompile road answers it), and no artifact ships.
#[test]
fn const_value_out_of_declared_width_directed_error() {
    let p = Proj::new("const-width");
    p.fixture("const_u8.fitsh", "c.fitsh");
    let err = p.fails(&["c.fitsh", "--const", "N=300"]);
    assert!(
        err.contains("overflows u8"),
        "expected the width error: {err}"
    );
    assert!(
        !p.dir.join("target").exists(),
        "a failed override must ship nothing"
    );
}

/// Unknown binding names stay legal on build (an `--all` pack shares one
/// chain across units) — they only warn.
#[test]
fn unknown_const_name_warns_but_builds() {
    let p = Proj::new("const-unknown");
    p.fixture("single_contract.fitsh", "c.fitsh");
    let (code, _out, err) = p.build(&["c.fitsh", "--const", "NOPE=5"]);
    assert_eq!(code, Some(0), "zero-hit bindings stay legal: {err}");
    assert!(
        err.contains("NOPE") && err.contains("names no slot"),
        "expected the unmatched-binding warning: {err}"
    );
}

/// Duplicate `--const NAME=…`: the last spelling wins (BTreeMap insert).
#[test]
fn duplicate_const_bindings_last_one_wins() {
    let p = Proj::new("const-dup");
    p.fixture("const_u8.fitsh", "c.fitsh");
    p.ok(&["c.fitsh", "--const", "N=7", "--const", "N=9"]);
    let doc = p.json("target/release/W8.build.json");
    assert_eq!(
        doc["burn"]["bindings"],
        serde_json::json!([{ "name": "N", "value": "9" }]),
        "the last --const wins: {doc}"
    );
}

/// `--addr` demands a CONTRACT-type address — a user address is a directed
/// parse-time error.
#[test]
fn addr_override_requires_contract_type_address() {
    let p = Proj::new("addr-type");
    p.fixture("single_contract.fitsh", "c.fitsh");
    let err = p.fails(&["c.fitsh", "--addr", &format!("L={USER_ADDR}")]);
    assert!(
        err.contains("must be CONTRACT type"),
        "user address must be rejected: {err}"
    );
    // And the contract-typed address is accepted.
    let _ = p.ok(&["c.fitsh", "--addr", &format!("L={CONTRACT_ADDR}")]);
}

/// An `--addr` binding to a name-only slot burns and lands in the record.
#[test]
fn addr_binding_burns_into_the_template() {
    let p = Proj::new("addr-bind");
    p.fixture("addr_name_only.fitsh", "c.fitsh");
    p.write("fitsh.toml", "[const]\nX = 5\n");
    let _ = p.ok(&["c.fitsh", "--addr", &format!("Callee={CONTRACT_ADDR}")]);
    let doc = p.json("target/release/AN.build.json");
    let bindings = doc["burn"]["bindings"].as_array().expect("bindings");
    assert!(
        bindings.iter().any(|b| b["name"] == json_str("Callee")),
        "the address binding rides the record: {bindings:?}"
    );
    assert!(
        doc["burn_relocation"]["addrs"][0]["default_addr"].is_null(),
        "the binding is not a default: {doc}"
    );
}

// ---------------------------------------------------------------------------
// A6 · multi-unit files / --all / pack
// ---------------------------------------------------------------------------

/// `--all` over a `[project] entries` pack builds every entry; the shared
/// `[const]` chain applies per unit (unit with the slot burns it, unit
/// without the slot stays a plain compile with the zero-hit warning).
#[test]
fn all_pack_builds_every_entry_and_shares_the_const_chain() {
    let p = Proj::new("pack-all");
    p.fixture("multi_units.fitsh", "a.fitsh"); // contracts A (slot X) + B
    p.write(
        "fitsh.toml",
        "[project]\nentries = [{ file = \"a.fitsh\", unit = \"A\" }, { file = \"a.fitsh\", unit = \"B\" }]\n\n[const]\nX = 9\n",
    );
    let (code, out, err) = p.build(&["--all"]);
    assert_eq!(code, Some(0), "stdout={out} stderr={err}");
    assert_eq!(
        out.matches("Generated:").count(),
        2,
        "one Generated line per unit: {out}"
    );
    assert!(
        err.contains("X") && err.contains("names no slot"),
        "unit B must warn about the shared chain's zero hit: {err}"
    );
    let a = p.json("target/release/A.build.json");
    assert_eq!(
        a["burn"]["recompiled"],
        serde_json::json!(false),
        "A burned its binding: {a}"
    );
    assert_eq!(
        a["burn"]["bindings"],
        serde_json::json!([{ "name": "X", "value": "9" }]),
        "{a}"
    );
    let b = p.json("target/release/B.build.json");
    assert!(
        b.get("burn").is_none(),
        "a zero-hit unit ships a plain face (no burn section): {b}"
    );
    assert!(
        b["burn_relocation"]["consts"]
            .as_array()
            .unwrap()
            .is_empty(),
        "B has no slots at all: {b}"
    );
}

/// `--all` × flavor: `--all --debug` puts every pack unit into
/// `<target>/debug` and nothing into release; the explicit `--all --release`
/// spelling lands back in release (the flavor flag and the pack selection
/// compose).
#[test]
fn all_pack_debug_release_cross() {
    let p = Proj::new("pack-flavor");
    p.fixture("multi_units.fitsh", "multi.fitsh");
    p.write(
        "fitsh.toml",
        "[project]\nentries = [{ file = \"multi.fitsh\", unit = \"A\" }, { file = \"multi.fitsh\", unit = \"B\" }]\n",
    );
    let _ = p.ok(&["--all", "--debug"]);
    let dbg = p.names("target/debug");
    assert!(
        dbg.contains("A.code") && dbg.contains("B.code"),
        "both units in debug: {dbg:?}"
    );
    assert!(
        !p.dir.join("target/release").exists(),
        "--all --debug must not touch release"
    );
    let _ = p.ok(&["--all", "--release"]);
    let rel = p.names("target/release");
    assert!(
        rel.contains("A.code") && rel.contains("B.code"),
        "both units in release: {rel:?}"
    );
    // `--debug` + `--release` together are mutually exclusive.
    let err = p.fails(&["--all", "--debug", "--release"]);
    assert!(err.contains("mutually exclusive"), "{err}");
}

/// A lockscript unit under `--debug`: the lockscript artifact set moves to
/// the debug dir as a whole (the flavor split is unit-kind agnostic).
#[test]
fn lockscript_debug_flavor_artifact_set() {
    let p = Proj::new("lks-debug");
    p.fixture("lockscript_plain.fitsh", "lks.fitsh");
    p.ok(&["lks.fitsh", "--debug"]);
    let set = p.names("target/debug");
    assert!(
        set.contains("lks.lockscript") && set.contains("lks.build.json"),
        "lockscript set in debug: {set:?}"
    );
    assert!(
        !set.iter().any(|n| n.ends_with(".code")),
        "lockscript units never ship a .code: {set:?}"
    );
}

/// The `--all` flag rejections: no `--unit` alongside, no file argument,
/// and no `[project] entries` → the directed error (main-only packs fall
/// back to the main entry).
#[test]
fn all_flag_rejections_and_main_fallback() {
    let p = Proj::new("pack-errors");
    p.fixture("multi_units.fitsh", "multi.fitsh");

    let err = p.fails(&["--all", "--unit", "A", "multi.fitsh"]);
    assert!(err.contains("--all does not take --unit"), "{err}");
    let err = p.fails(&["--all", "multi.fitsh"]);
    assert!(err.contains("--all does not take a file argument"), "{err}");

    // main-only toml: --all falls back to the [project] main entry.
    let q = Proj::new("pack-main-fallback");
    q.fixture("single_contract.fitsh", "c.fitsh");
    q.write("fitsh.toml", "[project]\nmain = \"c.fitsh\"\n");
    let out = q.ok(&["--all"]);
    assert!(out.contains("Generated:"), "{out}");

    // No entries and no main at all → the directed error.
    let r = Proj::new("pack-empty");
    r.write("fitsh.toml", "[toolchain]\nrustc = \"1.0.0\"\n");
    let err = r.fails(&["--all"]);
    assert!(err.contains("needs [project] entries"), "{err}");
}

/// `[project] main` spares the file argument — including the `{ file, unit }`
/// form selecting the named unit — and a toml without `main` keeps the
/// directed guidance error.
#[test]
fn project_main_fallback_positive_and_negative() {
    let p = Proj::new("main-forms");
    p.fixture("multi_units.fitsh", "multi.fitsh");
    p.write(
        "fitsh.toml",
        "[project]\nmain = { file = \"multi.fitsh\", unit = \"A\" }\n",
    );
    // From a deep subdirectory: discovery walks upward.
    let deep = p.mkdir("a/b/c");
    let out = std::process::Command::new(EXE)
        .arg("build")
        .current_dir(&deep)
        .env("FITSHC_CACHE", p.dir.join("cache"))
        .env_remove("HACASH_STORAGE_FEE_PERIODS")
        .output()
        .unwrap();
    let out_str = String::from_utf8_lossy(&out.stdout).to_string();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(out_str.contains("Generated:"), "{out_str}");
    assert!(
        p.dir.join("target/release/A.code").is_file(),
        "the main form's unit wins: A"
    );

    // Negative: no main anywhere.
    let q = Proj::new("main-none");
    q.write("fitsh.toml", "[toolchain]\nrustc = \"1.0.0\"\n");
    q.fixture("single_contract.fitsh", "c.fitsh");
    let err = q.fails(&[]);
    assert!(
        err.contains("missing <file.fitsh>") && err.contains("[project] main"),
        "{err}"
    );
}
