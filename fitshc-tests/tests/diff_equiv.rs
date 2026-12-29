//! Equivalent build and invocation paths must agree on their results.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde_json::Value;

const EXE: &str = env!("CARGO_BIN_EXE_fitshc");

/// Generous kill cap for legal-input runs (NOT the 2s malformed-input rule:
/// nothing here is malformed, but a compiler hang on a legal source is a
/// defect all the same — it panics this case instead of hanging the suite).
const RUN_CAP: Duration = Duration::from_secs(120);

// --- harness ---------------------------------------------------------------

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/diff-equiv")
}

/// Self-deleting temp dir, unique per call (F-FLAKE law: no shared paths
/// between workers or runs).
struct Scratch(PathBuf);

impl Scratch {
    fn new(tag: &str) -> Scratch {
        let base = std::env::temp_dir().join(format!(
            "fitshc-diff-equiv-{tag}-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .expect("clock before epoch")
                .as_nanos()
        ));
        fs::create_dir_all(&base).expect("create scratch dir");
        Scratch(base)
    }

    fn path(&self) -> &Path {
        &self.0
    }

    fn join(&self, rel: &str) -> PathBuf {
        self.0.join(rel)
    }

    /// Copy a fixture into the scratch under its own name.
    fn fixture(&self, name: &str) -> PathBuf {
        let src = fixtures().join(name);
        let dst = self.0.join(name);
        fs::copy(&src, &dst).unwrap_or_else(|e| panic!("copy {}: {e}", src.display()));
        dst
    }

    /// Copy the whole `inc/` fragment directory (include fixtures keep
    /// their relative shape).
    fn inc_dir(&self) -> PathBuf {
        let src = fixtures().join("inc");
        let dst = self.0.join("inc");
        fs::create_dir_all(&dst).expect("create inc dir");
        for entry in fs::read_dir(&src).unwrap_or_else(|e| panic!("read {}: {e}", src.display())) {
            let f = entry.expect("inc entry").path();
            if f.is_file() {
                fs::copy(&f, dst.join(f.file_name().unwrap()))
                    .unwrap_or_else(|e| panic!("copy {}: {e}", f.display()));
            }
        }
        dst
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

struct Out {
    code: i32,
    stdout: String,
    stderr: String,
}

/// Run the real binary in `dir`, killing it past `RUN_CAP` (a hang is a
/// DEFECT: this case panics, the suite never hangs).
fn run(dir: &Path, args: &[&str]) -> Out {
    let mut child = Command::new(EXE)
        .args(["--address-policy", "35:0:1:5"])
        .args(args)
        .current_dir(dir)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .stdin(Stdio::null())
        .spawn()
        .expect("spawn the fitshc binary");
    let start = Instant::now();
    loop {
        match child.try_wait().expect("wait on the fitshc binary") {
            Some(status) => {
                use std::io::Read;
                let mut stdout = String::new();
                let mut stderr = String::new();
                let _ = child.stdout.take().unwrap().read_to_string(&mut stdout);
                let _ = child.stderr.take().unwrap().read_to_string(&mut stderr);
                return Out {
                    code: status.code().unwrap_or(-1),
                    stdout,
                    stderr,
                };
            }
            None if start.elapsed() >= RUN_CAP => {
                let _ = child.kill();
                let _ = child.wait();
                panic!(
                    "DEFECT (CONVENTIONS §2.9): `fitshc {}` hung past the {}s kill cap on a \
                     legal input",
                    args.join(" "),
                    RUN_CAP.as_secs()
                );
            }
            None => std::thread::sleep(Duration::from_millis(10)),
        }
    }
}

fn ok(out: Out, ctx: &str) -> Out {
    assert_eq!(
        out.code, 0,
        "{ctx}: expected exit 0, got {}.\nstdout: {}\nstderr: {}",
        out.code, out.stdout, out.stderr
    );
    out
}

/// `build <file> [extra...] --target T` — the workhorse.
fn build(dir: &Path, file: &str, flavor: Option<&str>, guard: Option<&str>, target: &str) -> Out {
    let mut args = vec!["build", file];
    if let Some(f) = flavor {
        args.push(f);
    }
    if let Some(g) = guard {
        args.push("--guard-level");
        args.push(g);
    }
    args.push("--target");
    args.push(target);
    ok(
        run(dir, &args),
        &format!("build {file} flavor={flavor:?} guard={guard:?}"),
    )
}

/// The three product files of a contract unit under `<target>/<flavor>/`.
struct Artifacts {
    code: Vec<u8>,
    build_json: Vec<u8>,
    contractmap: Vec<u8>,
}

fn artifacts(dir: &Path, target: &str, flavor: &str, unit: &str) -> Artifacts {
    let base = dir.join(target).join(flavor);
    let read = |name: String| {
        fs::read(base.join(&name)).unwrap_or_else(|e| panic!("read {}/{name}: {e}", base.display()))
    };
    Artifacts {
        code: read(format!("{unit}.code")),
        build_json: read(format!("{unit}.build.json")),
        contractmap: read(format!("{unit}.contractmap.json")),
    }
}

fn json_of(bytes: &[u8], ctx: &str) -> Value {
    serde_json::from_slice(bytes).unwrap_or_else(|e| panic!("{ctx}: not JSON: {e}"))
}

fn fn_raw(dir: &Path, file: &str, name: &str) -> String {
    let out = ok(
        run(dir, &["fn", file, name, "--raw"]),
        &format!("fn {file} {name} --raw"),
    );
    out.stdout
}

/// `fitshc fn <file> --all --json` → name → (code_bytes, instructions,
/// slots, selector, external, encoding). The size table must be
/// order-invariant as a map.
fn fn_table(dir: &Path, file: &str) -> std::collections::BTreeMap<String, Value> {
    let out = ok(
        run(dir, &["fn", file, "--all", "--json"]),
        "fn --all --json",
    );
    let doc: Value = serde_json::from_str(&out.stdout).expect("fn --all --json parses");
    let mut map = std::collections::BTreeMap::new();
    for f in doc["functions"].as_array().expect("functions array") {
        let name = f["name"].as_str().expect("fn name").to_string();
        let row = serde_json::json!({
            "code_bytes": f["code_bytes"],
            "instructions": f["instructions"],
            "slots": f["slots"],
            "selector": f["selector"],
            "external": f["external"],
            "encoding": f["encoding"],
        });
        assert!(
            map.insert(name, row).is_none(),
            "duplicate function row in the size table: {doc}"
        );
    }
    map
}

fn assert_bytes_eq(a: &[u8], b: &[u8], what: &str) {
    assert!(
        a == b,
        "DIFFERENTIAL RED: {what} must be byte-identical ({} vs {} bytes).\n\
         first divergence at byte {}",
        a.len(),
        b.len(),
        a.iter()
            .zip(b.iter())
            .position(|(x, y)| x != y)
            .map(|i| i.to_string())
            .unwrap_or_else(|| "length".to_string())
    );
}

fn assert_bytes_ne(a: &[u8], b: &[u8], what: &str) {
    assert!(
        a != b,
        "DIFFERENTIAL VACUOUS: {what} was expected to DIFFER but the bytes are identical — \
         the differential face asserts nothing"
    );
}

fn n5_identical(tag: &str, fixture: &str, unit: &str, guard: Option<&str>) {
    const N: usize = 5;
    let s = Scratch::new(tag);
    s.fixture(fixture);
    let mut first: Option<Artifacts> = None;
    for i in 0..N {
        let t = format!("n{i}");
        build(s.path(), fixture, None, guard, &t);
        let arts = artifacts(s.path(), &t, "release", unit);
        match &first {
            None => first = Some(arts),
            Some(f) => {
                assert_bytes_eq(&arts.code, &f.code, &format!("run {i}: .code"));
                assert_bytes_eq(
                    &arts.build_json,
                    &f.build_json,
                    &format!("run {i}: .build.json"),
                );
                assert_bytes_eq(
                    &arts.contractmap,
                    &f.contractmap,
                    &format!("run {i}: .contractmap.json"),
                );
            }
        }
    }
}

#[test]
fn a_n5_plain_builds_byte_identical() {
    n5_identical("n5plain", "plain.fitsh", "Plain", None);
}

#[test]
fn a_n5_guarded_builds_byte_identical() {
    n5_identical("n5guarded", "guard_decode.fitsh", "Guarded", Some("L2"));
}

#[test]
fn a_guarded_levels_distinct_and_each_deterministic() {
    let s = Scratch::new("guardface");
    s.fixture("guard_decode.fitsh");
    let mut codes: Vec<Vec<u8>> = Vec::new();
    for level in ["L0", "L1", "L2", "L3"] {
        build(s.path(), "guard_decode.fitsh", None, Some(level), "a");
        let first = artifacts(s.path(), "a", "release", "Guarded");
        build(s.path(), "guard_decode.fitsh", None, Some(level), "b");
        let second = artifacts(s.path(), "b", "release", "Guarded");
        assert_bytes_eq(
            &second.code,
            &first.code,
            "guard {level}: rebuild at one level must be deterministic",
        );
        let doc = json_of(&first.build_json, "guard build.json");
        assert_eq!(
            doc["flags"]["guard_level"],
            serde_json::json!(level),
            "build.json must record the guard level that produced the artifact"
        );
        codes.push(first.code);
    }
    for i in 0..codes.len() {
        for j in (i + 1)..codes.len() {
            assert_bytes_ne(
                &codes[i],
                &codes[j],
                "guarded source at distinct guard levels (the declared guard byte face)",
            );
        }
    }
}

#[test]
fn a_unguarded_source_is_level_invariant() {
    let s = Scratch::new("guardinvar");
    s.fixture("plain.fitsh");
    let mut first: Option<Vec<u8>> = None;
    for level in ["L0", "L1", "L2", "L3"] {
        build(s.path(), "plain.fitsh", None, Some(level), "a");
        let arts = artifacts(s.path(), "a", "release", "Plain");
        match &first {
            None => first = Some(arts.code),
            Some(f) => assert_bytes_eq(&arts.code, f, &format!("unguarded source at {level}")),
        }
    }
}

#[test]
fn b_unmarked_source_flavors_identical() {
    let s = Scratch::new("flavplain");
    s.fixture("plain.fitsh");
    build(s.path(), "plain.fitsh", Some("--release"), None, "rel");
    build(s.path(), "plain.fitsh", Some("--debug"), None, "dbg");
    let rel = artifacts(s.path(), "rel", "release", "Plain");
    let dbg = artifacts(s.path(), "dbg", "debug", "Plain");
    assert_bytes_eq(
        &dbg.code,
        &rel.code,
        "unmarked source: debug vs release .code",
    );
    assert_bytes_eq(
        &dbg.contractmap,
        &rel.contractmap,
        "unmarked source: debug vs release .contractmap.json",
    );
    // The build record face: identical once the flavor-recording flags are
    // masked (debug_flavor itself and its documented companion default
    // assert_as_require_line).
    let strip_flavor_flags = |bytes: &[u8]| {
        let mut doc = json_of(bytes, "build.json");
        for k in ["debug_flavor", "assert_as_require_line"] {
            doc["flags"]
                .as_object_mut()
                .expect("flags object")
                .remove(k);
        }
        doc
    };
    assert_eq!(
        strip_flavor_flags(&dbg.build_json),
        strip_flavor_flags(&rel.build_json),
        "unmarked source: build.json must differ ONLY in the flavor flag fields"
    );
}

#[test]
fn b_release_half_isolation() {
    let s = Scratch::new("relhalf");
    s.fixture("halves.fitsh");
    s.fixture("halves_rel_only.fitsh");
    build(s.path(), "halves.fitsh", Some("--release"), None, "full");
    build(
        s.path(),
        "halves_rel_only.fitsh",
        Some("--release"),
        None,
        "half",
    );
    let full = artifacts(s.path(), "full", "release", "Halves");
    let half = artifacts(s.path(), "half", "release", "Halves");
    assert_bytes_eq(
        &half.code,
        &full.code,
        "release bytes of the full halves source vs the release-half-only source",
    );
}

#[test]
fn b_debug_half_isolation() {
    let s = Scratch::new("dbghalf");
    s.fixture("halves.fitsh");
    s.fixture("halves_dbg_only.fitsh");
    build(s.path(), "halves.fitsh", Some("--debug"), None, "full");
    build(
        s.path(),
        "halves_dbg_only.fitsh",
        Some("--debug"),
        None,
        "half",
    );
    let full = artifacts(s.path(), "full", "debug", "Halves");
    let half = artifacts(s.path(), "half", "debug", "Halves");
    assert_bytes_eq(
        &half.code,
        &full.code,
        "debug bytes of the full halves source vs the debug-half-only source",
    );
}

#[test]
fn b_halves_differential_nonvacuous() {
    let s = Scratch::new("halvesnv");
    s.fixture("halves.fitsh");
    build(s.path(), "halves.fitsh", Some("--release"), None, "rel");
    build(s.path(), "halves.fitsh", Some("--debug"), None, "dbg");
    let rel = artifacts(s.path(), "rel", "release", "Halves");
    let dbg = artifacts(s.path(), "dbg", "debug", "Halves");
    assert_bytes_ne(
        &dbg.code,
        &rel.code,
        "halves source: debug vs release (the picked half differs by body)",
    );
}

#[test]
fn b_debug_block_release_equals_stripped() {
    let s = Scratch::new("dbgblk");
    s.fixture("debug_block.fitsh");
    s.fixture("debug_block_stripped.fitsh");
    build(
        s.path(),
        "debug_block.fitsh",
        Some("--release"),
        None,
        "blk",
    );
    build(
        s.path(),
        "debug_block_stripped.fitsh",
        Some("--release"),
        None,
        "strip",
    );
    build(s.path(), "debug_block.fitsh", Some("--debug"), None, "blkd");
    let blk = artifacts(s.path(), "blk", "release", "Blk");
    let strip = artifacts(s.path(), "strip", "release", "Blk");
    let dbg = artifacts(s.path(), "blkd", "debug", "Blk");
    assert_bytes_eq(
        &strip.code,
        &blk.code,
        "release bytes with a debug block vs the hand-stripped source",
    );
    assert_bytes_ne(
        &dbg.code,
        &blk.code,
        "debug artifact (block kept) vs release artifact (block stripped)",
    );
}

#[test]
fn c_function_order_single_function_bytes() {
    let s = Scratch::new("forder");
    s.fixture("order_a.fitsh");
    s.fixture("order_b.fitsh");
    for name in ["first", "second"] {
        let a = fn_raw(s.path(), "order_a.fitsh", name);
        let b = fn_raw(s.path(), "order_b.fitsh", name);
        assert_eq!(
            a, b,
            "function '{name}' must compile to the same bytes in either declaration order"
        );
    }
    assert_eq!(
        fn_table(s.path(), "order_a.fitsh"),
        fn_table(s.path(), "order_b.fitsh"),
        "the fn size table must be order-invariant as a map"
    );
}

#[test]
fn c_function_order_whole_artifact_exemption() {
    let s = Scratch::new("fexempt");
    s.fixture("order_a.fitsh");
    s.fixture("order_b.fitsh");
    build(s.path(), "order_a.fitsh", None, None, "a");
    build(s.path(), "order_b.fitsh", None, None, "b");
    let a = artifacts(s.path(), "a", "release", "Ord");
    let b = artifacts(s.path(), "b", "release", "Ord");
    let strip = |bytes: &[u8]| {
        let mut doc = json_of(bytes, "build.json");
        // sources (path + content sha) legitimately differ — the two files
        // carry different text; flags/output identity is the face here.
        doc["sources"] = serde_json::json!(null);
        doc["output"] = serde_json::json!(null);
        doc
    };
    assert_eq!(
        strip(&a.build_json),
        strip(&b.build_json),
        "build.json must be order-invariant outside sources/output digests"
    );
    assert_eq!(
        a.code.len(),
        b.code.len(),
        "the order exemption covers table ORDER, not artifact size: same functions must lay out \
         the same total bytes"
    );
}

#[test]
fn c_include_order_single_function_bytes() {
    let s = Scratch::new("fincorder");
    s.inc_dir();
    for (file, name) in [
        ("inc/main_ab.fitsh", "fa_work"),
        ("inc/main_ab.fitsh", "fb_work"),
        ("inc/main_ab.fitsh", "both"),
    ] {
        let ab = fn_raw(s.path(), file, name);
        let ba = fn_raw(s.path(), "inc/main_ba.fitsh", name);
        assert_eq!(
            ab, ba,
            "function '{name}' must compile to the same bytes in either include order"
        );
    }
    assert_eq!(
        fn_table(s.path(), "inc/main_ab.fitsh"),
        fn_table(s.path(), "inc/main_ba.fitsh"),
        "the fn size table must be include-order-invariant as a map"
    );
}

#[test]
fn c_include_order_duplicate_is_directed_error_both_orders() {
    let s = Scratch::new("fincdup");
    s.inc_dir();
    for file in ["inc/main_dup_ab.fitsh", "inc/main_dup_ba.fitsh"] {
        let out = run(s.path(), &["build", file, "--target", "x"]);
        assert_ne!(
            out.code, 0,
            "{file}: duplicate declarations must fail, not silently cover"
        );
        assert!(
            out.stderr.contains("duplicate function"),
            "{file}: expected the directed duplicate error, got: {} {}",
            out.stdout,
            out.stderr
        );
    }
}

#[test]
fn d_build_verify_green_and_stays_green() {
    let s = Scratch::new("idemverify");
    s.fixture("plain.fitsh");
    ok(run(s.path(), &["build", "plain.fitsh"]), "build");
    for i in 1..=2 {
        let out = ok(
            run(s.path(), &["verify", "plain.fitsh"]),
            &format!("verify round {i}"),
        );
        assert!(
            out.stdout.contains("Verified:"),
            "verify round {i} must report success: {}",
            out.stdout
        );
    }
}

#[test]
fn d_fmt_roundtrip_byte_identical_and_idempotent() {
    let s = Scratch::new("idemfmt");
    s.fixture("messy.fitsh");
    build(s.path(), "messy.fitsh", None, None, "b1");
    let before = artifacts(s.path(), "b1", "release", "Messy");

    let check1 = run(s.path(), &["fmt", "--check", "messy.fitsh"]);
    assert_eq!(
        check1.code, 1,
        "fmt --check on the messy source must report 'would change' (exit 1)"
    );
    ok(run(s.path(), &["fmt", "messy.fitsh"]), "fmt");
    let check2 = run(s.path(), &["fmt", "--check", "messy.fitsh"]);
    assert_eq!(
        check2.code, 0,
        "fmt --check after formatting must be clean: {}",
        check2.stdout
    );

    build(s.path(), "messy.fitsh", None, None, "b2");
    let after = artifacts(s.path(), "b2", "release", "Messy");
    assert_bytes_eq(&after.code, &before.code, "build → fmt → build: .code");
    assert_bytes_eq(
        &after.contractmap,
        &before.contractmap,
        "build → fmt → build: .contractmap.json",
    );

    // fmt idempotence: formatting the formatted file changes nothing.
    let once = fs::read(s.join("messy.fitsh")).expect("formatted source");
    ok(run(s.path(), &["fmt", "messy.fitsh"]), "fmt (second)");
    let twice = fs::read(s.join("messy.fitsh")).expect("re-formatted source");
    assert_bytes_eq(&twice, &once, "fmt(fmt(x)) == fmt(x)");
}

#[test]
fn d_burn_empty_bindings_equals_build() {
    let s = Scratch::new("idemburn");
    s.fixture("bindable.fitsh");
    build(s.path(), "bindable.fitsh", None, None, "bld");
    ok(
        run(
            s.path(),
            &[
                "burn",
                "bindable.fitsh",
                "--unit",
                "Bindable@empty",
                "--target",
                "brn",
            ],
        ),
        "burn with no bindings",
    );
    let built = artifacts(s.path(), "bld", "release", "Bindable");
    let burned_bytes =
        fs::read(s.join("brn/release/Bindable@empty.code")).expect("burned artifact");
    assert_bytes_eq(
        &burned_bytes,
        &built.code,
        "burn(template, ∅) vs build: the empty-binding burn must degrade to the template",
    );
    let rec: Value = json_of(
        &fs::read(s.join("brn/release/Bindable@empty.burn.json")).expect("burn record"),
        "burn record",
    );
    assert_eq!(
        rec["bindings"].as_array().map(Vec::len),
        Some(0),
        "empty-binding record: {rec}"
    );
    assert_eq!(
        rec["recompiled"],
        serde_json::json!(false),
        "the empty-binding burn must serve the template, not a fallback recompile: {rec}"
    );
    assert_eq!(
        rec["template_sha256"], rec["output_sha256"],
        "template == output on the empty-binding face: {rec}"
    );
}

#[test]
fn e_state_binding_moves_bound_slot_bytes() {
    let s = Scratch::new("statectl");
    s.fixture("bindable.fitsh");
    fs::write(s.join("s7.json"), r#"{ "height": 1, "const": { "X": 7 } }"#).unwrap();
    fs::write(s.join("s9.json"), r#"{ "height": 1, "const": { "X": 9 } }"#).unwrap();
    ok(
        run(
            s.path(),
            &[
                "burn",
                "bindable.fitsh",
                "--unit",
                "Bindable@x7",
                "--state",
                "s7.json",
                "--target",
                "b7",
            ],
        ),
        "burn with state X=7",
    );
    ok(
        run(
            s.path(),
            &[
                "burn",
                "bindable.fitsh",
                "--unit",
                "Bindable@x9",
                "--state",
                "s9.json",
                "--target",
                "b9",
            ],
        ),
        "burn with state X=9",
    );
    let b7 = fs::read(s.join("b7/release/Bindable@x7.code")).expect("burned X=7");
    let b9 = fs::read(s.join("b9/release/Bindable@x9.code")).expect("burned X=9");
    assert_bytes_ne(
        &b7,
        &b9,
        "two states binding the same slot to different values (positive control)",
    );
}

#[test]
fn e_state_unrelated_binding_changes_nothing() {
    let s = Scratch::new("stateunrel");
    s.fixture("bindable.fitsh");
    fs::write(
        s.join("sun.json"),
        r#"{ "height": 1, "const": { "TOTALLY_UNRELATED": 42 } }"#,
    )
    .unwrap();
    ok(
        run(
            s.path(),
            &[
                "burn",
                "bindable.fitsh",
                "--unit",
                "Bindable@plain",
                "--target",
                "b0",
            ],
        ),
        "burn without state",
    );
    ok(
        run(
            s.path(),
            &[
                "burn",
                "bindable.fitsh",
                "--unit",
                "Bindable@unrel",
                "--state",
                "sun.json",
                "--target",
                "bu",
            ],
        ),
        "burn with an unrelated state binding",
    );
    let b0 = fs::read(s.join("b0/release/Bindable@plain.code")).expect("no-state burn");
    let bu = fs::read(s.join("bu/release/Bindable@unrel.code")).expect("unrelated-state burn");
    assert_bytes_eq(
        &bu,
        &b0,
        "a state that binds nothing of this unit must not move a byte",
    );
}

#[test]
fn e_state_world_only_changes_nothing() {
    let s = Scratch::new("stateworld");
    s.fixture("bindable.fitsh");
    fs::write(
        s.join("sw.json"),
        r#"{ "height": 100000, "author": "1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9",
  "balances": { "alice": { "hac": "100000:248" } }, "storage": {} }"#,
    )
    .unwrap();
    ok(
        run(
            s.path(),
            &[
                "burn",
                "bindable.fitsh",
                "--unit",
                "Bindable@plain",
                "--target",
                "b0",
            ],
        ),
        "burn without state",
    );
    ok(
        run(
            s.path(),
            &[
                "burn",
                "bindable.fitsh",
                "--unit",
                "Bindable@world",
                "--state",
                "sw.json",
                "--target",
                "bw",
            ],
        ),
        "burn with a world-only state",
    );
    let b0 = fs::read(s.join("b0/release/Bindable@plain.code")).expect("no-state burn");
    let bw = fs::read(s.join("bw/release/Bindable@world.code")).expect("world-state burn");
    assert_bytes_eq(
        &bw,
        &b0,
        "a world-only state must not move an unbound unit's bytes",
    );
}

#[test]
fn e_verify_with_state_stays_green_on_unbound_unit() {
    let s = Scratch::new("stateverify");
    s.fixture("plain.fitsh");
    fs::write(
        s.join("sw.json"),
        r#"{ "height": 5, "const": { "NOT_A_SLOT": 1 } }"#,
    )
    .unwrap();
    ok(run(s.path(), &["build", "plain.fitsh"]), "build");
    let out = ok(
        run(s.path(), &["verify", "plain.fitsh", "--state", "sw.json"]),
        "verify --state",
    );
    assert!(
        out.stdout.contains("Verified:"),
        "verify --state on an unbound unit must still verify: {}",
        out.stdout
    );
}
