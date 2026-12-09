//! hard-h4 · plan H4 — the `fitshc burn` CLI contract (the lane whose CLI
//! coverage was zero: FITSHC-HARDENING-PLAN §1.3 gap 1).
//!
//! Drives the REAL binary (`env!("CARGO_BIN_EXE_fitshc")`) across the ten
//! brief tasks A–J:
//!   A. basic path — instance artifacts, no side products, spec grammar
//!   B. binding-source priority chain (CLI > --state > fitsh.toml > source)
//!   C. value-slot encoding bands, width gate, as-cast law
//!   D. address slots — inline/name-only/inherit/duplicates/non-contract
//!   E. non-burnable recompile fallback + `--require-burn` refusals
//!   F. `.code` deploy source + bindings → directed failure
//!   G. record face — `.burn.json` four hashes, lock line, update reuse
//!   H. differential — burn == same-bindings recompile (3 directions × 2
//!      flavors)
//!   I. idempotence & isolation — reburn starts from the template
//!   J. sequential same-source multi-instance isolation
//!
//! Organization: positive → negative → boundary → interaction, per plan §2.
//! Every failure message carries the input fragment and the expected
//! semantic (CONVENTIONS §2.8). Fixtures live in `tests/fixtures/burn-cli/`;
//! differential variants are mechanical replacements written to the scratch
//! (the contract block name MUST stay — the unit name is part of the
//! artifact bytes). Self-deleting /tmp scratch dirs, zero repo writes.
//!
//! Reachability notes (pinned in docs.loc/hardening/h4.md): the brace and
//! this-run layers of the plan's priority chain are test-track faces not
//! reachable from the `burn` command; the JMPL/BRL/JMPS/BRS and
//! region-interior function refusals are not constructible from FitSH source
//! today (the compiler only emits whitelisted JMPSL/BRSL/BRSLN) — both faces
//! stay covered by the vm-side burn_tests / burn_wire_tests suites. The
//! plan's "`as T` out-of-position rejection" wording is RETIRED law: c9.md D2 (option c)
//! burns a truncating as-site binding as written; only the declared width is
//! gated.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde_json::Value;

// --- addresses (the c9 corpus contract/account literals) -------------------

/// CONTRACT-type address (version != 0).
const ADDR_C1: &str = "emqjNS9PscqdBpMtnC3Jfuc4mvZUPYTPS";
/// CONTRACT-type address, distinct from ADDR_C1.
const ADDR_C2: &str = "QLbz7JHiBTtN3dkzAjuaRhnUFLgybGJom";
/// CONTRACT-type address, distinct from both.
const ADDR_C3: &str = "ZYrR5xoGyXhaqt7y2fCUkeqNRRjBBUZiV";
/// CONTRACT-type address, distinct from all.
const ADDR_C4: &str = "Qo9NqVzymnbkpEw2SwxEtmXbwrMYhbis9";
/// ACCOUNT-type address (version 0) — never a legal address binding.
const ADDR_ACCOUNT: &str = "1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9";

// --- harness ---------------------------------------------------------------

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/burn-cli")
}

/// Self-deleting temp dir, unique per call (F-FLAKE law: no shared paths
/// between workers or runs).
struct Scratch(PathBuf);

impl Scratch {
    fn new(tag: &str) -> Scratch {
        let base = std::env::temp_dir().join(format!(
            "fitshc-burn-cli-{tag}-{}-{}",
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

    /// Copy a fixture into the scratch under its own name.
    fn fixture(&self, name: &str) -> PathBuf {
        let src = fixtures().join(name);
        let dst = self.0.join(name);
        fs::copy(&src, &dst).unwrap_or_else(|e| panic!("copy {}: {e}", src.display()));
        dst
    }

    /// Copy the update-track fixture directory (flat files) into the scratch.
    fn update_project(&self) -> PathBuf {
        let src = fixtures().join("update");
        for entry in fs::read_dir(&src).unwrap_or_else(|e| panic!("read {}: {e}", src.display())) {
            let f = entry.expect("update fixture entry").path();
            if f.is_file() {
                fs::copy(&f, self.0.join(f.file_name().unwrap()))
                    .unwrap_or_else(|e| panic!("copy {}: {e}", f.display()));
            }
        }
        self.0.clone()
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

fn raw(out: Output) -> Out {
    Out {
        code: out.status.code().unwrap_or(-1),
        stdout: String::from_utf8_lossy(&out.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
    }
}

fn run(dir: &Path, args: &[&str]) -> Out {
    let out = Command::new(env!("CARGO_BIN_EXE_fitshc"))
        .args(args)
        .current_dir(dir)
        .output()
        .expect("spawn the fitshc binary");
    raw(out)
}

/// CONVENTIONS §2.9: a suspicious (malformed-input) entry runs under a 2s
/// hard subprocess timeout — a hang is a DEFECT, recorded as a panic, never
/// skipped.
fn run_capped(dir: &Path, args: &[&str]) -> Out {
    let mut child = Command::new(env!("CARGO_BIN_EXE_fitshc"))
        .args(args)
        .current_dir(dir)
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .expect("spawn the fitshc binary");
    let cap = Duration::from_secs(2);
    let start = Instant::now();
    loop {
        match child.try_wait().expect("wait on the fitshc binary") {
            Some(status) => {
                let mut stdout = String::new();
                let mut stderr = String::new();
                use std::io::Read;
                let _ = child.stdout.take().unwrap().read_to_string(&mut stdout);
                let _ = child.stderr.take().unwrap().read_to_string(&mut stderr);
                return Out {
                    code: status.code().unwrap_or(-1),
                    stdout,
                    stderr,
                };
            }
            None if start.elapsed() >= cap => {
                let _ = child.kill();
                let _ = child.wait();
                panic!(
                    "DEFECT (CONVENTIONS §2.9): `fitshc {}` hung past the 2s hard timeout \
                     on malformed input",
                    args.join(" ")
                );
            }
            None => std::thread::sleep(Duration::from_millis(20)),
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

/// The directed-error law: exit 1 + the uniform `fitshc: ` stderr prefix
/// (stdout stays clean for scripts).
fn err(out: Out, ctx: &str) -> String {
    assert_eq!(
        out.code, 1,
        "{ctx}: expected the directed exit 1, got {}.\nstdout: {}\nstderr: {}",
        out.code, out.stdout, out.stderr
    );
    assert!(
        !out.stdout.contains("Generated:"),
        "{ctx}: a failed burn must not print Generated lines: {}",
        out.stdout
    );
    assert!(
        out.stderr.starts_with("fitshc: "),
        "{ctx}: stderr must carry the uniform `fitshc: ` prefix: {}",
        out.stderr
    );
    out.stderr
}

fn write_src(sc: &Scratch, name: &str, text: &str) -> PathBuf {
    let p = sc.path().join(name);
    fs::write(&p, text).unwrap_or_else(|e| panic!("write {}: {e}", p.display()));
    p
}

/// A mechanical variant of a committed fixture (the differential law's
/// "same source, different binding defaults" face). Every anchor MUST be
/// present — a silent no-op replacement would fake the differential.
fn variant(sc: &Scratch, fixture: &str, subs: &[(&str, &str)], out_name: &str) -> PathBuf {
    let text = fs::read_to_string(fixtures().join(fixture))
        .unwrap_or_else(|e| panic!("read fixture {fixture}: {e}"));
    let mut s = text;
    for (from, to) in subs {
        assert!(
            s.contains(from),
            "variant anchor '{from}' not found in {fixture} — the replacement would no-op"
        );
        s = s.replace(from, to);
    }
    write_src(sc, out_name, &s)
}

fn sha256_file(p: &Path) -> String {
    let bytes = fs::read(p).unwrap_or_else(|e| panic!("read {}: {e}", p.display()));
    hex::encode(vm::calc::sha256_bytes(&bytes))
}

/// `<scratch>/target/<flavor>/<name>` — the artifact the burn law writes.
fn artifact(sc: &Scratch, flavor: &str, name: &str) -> PathBuf {
    artifact_under(&sc.0, flavor, name)
}

/// Same face under an explicit root (a second scratch's target, or a
/// non-default target dir).
fn artifact_under(root: &Path, flavor: &str, name: &str) -> PathBuf {
    root.join("target").join(flavor).join(name)
}

fn assert_artifact_absent(sc: &Scratch, flavor: &str, name: &str, ctx: &str) {
    assert!(
        !artifact(sc, flavor, name).exists(),
        "{ctx}: {name} must not ship"
    );
}

/// Parse `<unit>@<instance>.burn.json` next to the artifact.
fn record(sc: &Scratch, flavor: &str, spec: &str) -> Value {
    let text = fs::read_to_string(artifact(sc, flavor, &format!("{spec}.burn.json")))
        .unwrap_or_else(|e| panic!("read the {spec} burn record: {e}"));
    serde_json::from_str(&text).unwrap_or_else(|e| panic!("parse the {spec} burn record: {e}"))
}

/// The one-stop differential: burn `base` with `burn_subs`' bindings applied
/// through the CLI, then `fitshc build` the same source with the bindings
/// baked inline — the two artifacts must be byte-identical (plan H4.8).
#[allow(clippy::too_many_arguments)]
fn differential(
    sc: &Scratch,
    tag: &str,
    fixture: &str,
    unit_spec: &str,
    burn_args: &[&str],
    build_subs: &[(&str, &str)],
    artifact_stem: &str,
    debug: bool,
) {
    let flavor = if debug { "debug" } else { "release" };
    let src = sc.fixture(fixture);
    let mut bargs = vec![
        "burn".to_string(),
        src.display().to_string(),
        "--unit".to_string(),
        unit_spec.to_string(),
    ];
    if debug {
        bargs.push("--debug".to_string());
    }
    for a in burn_args {
        bargs.push((*a).to_string());
    }
    bargs.push("--target".to_string());
    bargs.push(sc.path().join("target").display().to_string());
    let args: Vec<&str> = bargs.iter().map(|s| s.as_str()).collect();
    ok(run(sc.path(), &args), &format!("{tag}: the burn"));

    let var = variant(sc, fixture, build_subs, &format!("{tag}-variant.fitsh"));
    let mut vargs = vec!["build".to_string(), var.display().to_string()];
    if debug {
        vargs.push("--debug".to_string());
    }
    vargs.push("--target".to_string());
    vargs.push(sc.path().join("target").display().to_string());
    let vargs: Vec<&str> = vargs.iter().map(|s| s.as_str()).collect();
    ok(run(sc.path(), &vargs), &format!("{tag}: the variant build"));

    let burned = fs::read(artifact(sc, flavor, &format!("{unit_spec}.code")))
        .unwrap_or_else(|e| panic!("{tag}: read the burned artifact: {e}"));
    let plain = fs::read(artifact(sc, flavor, &format!("{artifact_stem}.code")))
        .unwrap_or_else(|e| panic!("{tag}: read the variant artifact: {e}"));
    assert_eq!(
        burned, plain,
        "{tag}: the burn law — burned artifact must equal the same-bindings \
         recompile byte for byte"
    );
}

// ---------------------------------------------------------------------------
// A — basic path (plan H4.1)
// ---------------------------------------------------------------------------

/// The task-12 face through the CLI: ONLY `<instance>.code` + the record
/// land — no contractmap, no build.json, no lockscript side products.
#[test]
fn a_burn_writes_only_the_instance_artifacts() {
    let sc = Scratch::new("a-only");
    let src = sc.fixture("ctrl_u64.fitsh");
    let out = ok(
        run(
            sc.path(),
            &[
                "burn",
                src.to_str().unwrap(),
                "--unit",
                "C@prod",
                "--const",
                "X=5",
                "--addr",
                &format!("Callee={ADDR_C1}"),
                "--target",
                sc.path().join("target").to_str().unwrap(),
            ],
        ),
        "burn C@prod",
    );
    assert!(out.stdout.contains("Burn: 'C@prod'"), "{}", out.stdout);
    assert!(
        artifact(&sc, "release", "C@prod.code").exists(),
        "the instance .code must exist"
    );
    assert!(
        artifact(&sc, "release", "C@prod.burn.json").exists(),
        "the instance record must exist"
    );
    // The plan's explicit negative: burn never produces a contractmap.json —
    // and no build.json either (the record is the .burn.json instance face).
    assert_artifact_absent(&sc, "release", "C@prod.contractmap.json", "burn C@prod");
    assert_artifact_absent(&sc, "release", "C@prod.build.json", "burn C@prod");
    assert_artifact_absent(&sc, "release", "C@prod.lockscript", "burn C@prod");
    let set: Vec<String> = fs::read_dir(artifact_dir_sc(&sc, "release"))
        .expect("release dir")
        .map(|e| e.expect("entry").file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(
        set.len(),
        2,
        "the release dir carries exactly the instance pair, got {set:?}"
    );
}

/// Build the variant in a FRESH scratch (no fitsh.toml / state.json in
/// sight) and return the release artifact bytes. The chain tests need this:
/// a variant build inside the burn scratch would inherit its fitsh.toml
/// layer (build applies [const] — an X=12 variant would compile as X=9) and
/// fake the winner. The reference stays exactly "the same source with the
/// bindings baked inline".
fn variant_bytes_fresh(tag: &str, fixture: &str, subs: &[(&str, &str)], stem: &str) -> Vec<u8> {
    let scv = Scratch::new(tag);
    let var = variant(&scv, fixture, subs, &format!("{tag}-variant.fitsh"));
    ok(
        run(
            scv.path(),
            &[
                "build",
                var.to_str().unwrap(),
                "--target",
                scv.path().join("target").to_str().unwrap(),
            ],
        ),
        &format!("{tag}: the fresh variant build"),
    );
    fs::read(artifact(&scv, "release", &format!("{stem}.code"))).expect("fresh variant bytes")
}

fn artifact_dir_sc(sc: &Scratch, flavor: &str) -> PathBuf {
    sc.path().join("target").join(flavor)
}

/// The lockscript lane: `.lockscript` + the unit-named AND address-named
/// manifests (c9.md D7), and still no contractmap.
#[test]
fn a_lockscript_instance_writes_lockscript_and_both_manifests() {
    let sc = Scratch::new("a-lks");
    let src = sc.fixture("lks_multi.fitsh");
    ok(
        run(
            sc.path(),
            &[
                "burn",
                src.to_str().unwrap(),
                "--unit",
                "mkl@p2",
                "--const",
                "K=9",
                "--addr",
                &format!("Dep={ADDR_C1}"),
                "--target",
                sc.path().join("target").to_str().unwrap(),
            ],
        ),
        "lockscript burn",
    );
    assert!(
        artifact(&sc, "release", "mkl@p2.lockscript").exists(),
        "the instance .lockscript must exist"
    );
    assert_artifact_absent(&sc, "release", "mkl@p2.contractmap.json", "lockscript burn");
    let doc: Value = serde_json::from_str(
        &fs::read_to_string(artifact(&sc, "release", "mkl@p2.lockscript.json"))
            .expect("the unit-named manifest"),
    )
    .expect("manifest JSON");
    let addr = doc["address"]
        .as_str()
        .expect("manifest address")
        .to_string();
    assert!(
        artifact(&sc, "release", &format!("{addr}.lockscript.json")).exists(),
        "the address-named manifest archive must exist too"
    );
}

/// No bindings at all: the artifact is the pristine template (the inline
/// address slot keeps its source default) and equals the plain build.
#[test]
fn a_no_binding_burn_serves_the_pristine_template() {
    let sc = Scratch::new("a-pristine");
    let src = sc.fixture("cast.fitsh"); // inline Callee slot, no name-only slot
    ok(
        run(
            sc.path(),
            &[
                "burn",
                src.to_str().unwrap(),
                "--unit",
                "CS@plain",
                "--target",
                sc.path().join("target").to_str().unwrap(),
            ],
        ),
        "binding-less burn",
    );
    let burned = fs::read(artifact(&sc, "release", "CS@plain.code")).expect("burned");
    let target2 = sc.path().join("target2");
    let vargs = [
        "build",
        src.to_str().unwrap(),
        "--target",
        target2.to_str().unwrap(),
    ];
    ok(run(sc.path(), &vargs), "the plain build");
    let plain = fs::read(target2.join("release").join("CS.code")).expect("plain");
    assert_eq!(
        burned, plain,
        "burn(template, ∅) == build — the pristine template face"
    );
    let rec = record(&sc, "release", "CS@plain");
    assert_eq!(
        rec["bindings"].as_array().map(Vec::is_empty),
        Some(true),
        "the no-binding record carries no bindings: {rec}"
    );
}

/// `--debug` lands under `<target>/debug/` and never touches release/.
#[test]
fn a_debug_flavor_lands_under_debug_and_release_untouched() {
    let sc = Scratch::new("a-debug");
    let src = sc.fixture("ctrl_u64.fitsh");
    ok(
        run(
            sc.path(),
            &[
                "burn",
                src.to_str().unwrap(),
                "--unit",
                "C@d",
                "--debug",
                "--const",
                "X=7",
                "--addr",
                &format!("Callee={ADDR_C1}"),
                "--target",
                sc.path().join("target").to_str().unwrap(),
            ],
        ),
        "debug burn",
    );
    assert!(
        artifact(&sc, "debug", "C@d.code").exists(),
        "the debug flavor artifact lands under target/debug/"
    );
    assert!(
        !artifact_dir_sc(&sc, "release").exists(),
        "the release dir must not be created by a --debug burn"
    );
}

/// The instance label is a FILE name: strict charset, path-safe floor
/// (c9.md D7(a)) — every bad spec is a directed pre-compile refusal.
#[test]
fn a_instance_spec_charset_is_directed() {
    let sc = Scratch::new("a-spec");
    let src = sc.fixture("ctrl_u64.fitsh");
    for bad in [
        "C@../evil",
        "C@a/b",
        "C@.hid",
        "C@x\\y",
        "C@a@b",
        "C@",
        "@inst",
        "C@sp ace",
    ] {
        let out = run(
            sc.path(),
            &[
                "burn",
                src.to_str().unwrap(),
                "--unit",
                bad,
                "--target",
                sc.path().join("target").to_str().unwrap(),
            ],
        );
        let e = err(out, &format!("spec '{bad}'"));
        assert!(
            e.contains("Unit@instance")
                || e.contains("path separators")
                || e.contains("must not start with")
                || e.contains("charset")
                || e.contains("non-empty"),
            "spec '{bad}': the refusal must name the spec law: {e}"
        );
        assert_artifact_absent(
            &sc,
            "release",
            &format!("{}.code", bad.replace('/', "_")),
            bad,
        );
    }
    assert!(
        !artifact_dir_sc(&sc, "release").exists(),
        "no artifact directory may be created by refused specs"
    );
}

/// A unit name that compiles but selects nothing, a missing file and a
/// directory-as-file are directed errors, never panics.
#[test]
fn a_unit_not_found_and_missing_file_are_directed() {
    let sc = Scratch::new("a-sel");
    let src = sc.fixture("ctrl_u64.fitsh");
    let tgt = sc.path().join("target").to_str().unwrap().to_string();
    let e = err(
        run(
            sc.path(),
            &[
                "burn",
                src.to_str().unwrap(),
                "--unit",
                "Ghost@x",
                "--target",
                &tgt,
            ],
        ),
        "unknown unit",
    );
    assert!(e.contains("unit 'Ghost' not found"), "{e}");
    let e = err(
        run(
            sc.path(),
            &["burn", "no-such.fitsh", "--unit", "C@x", "--target", &tgt],
        ),
        "missing file",
    );
    assert!(e.contains("no-such.fitsh"), "{e}");
    let e = err(
        run(sc.path(), &["burn", ".", "--unit", "C@x", "--target", &tgt]),
        "directory as file",
    );
    assert!(!e.is_empty(), "the directory face must answer something");
}

/// Usage-law negatives: bare `burn`, a spec without `@`, a double-@ spec,
/// an unknown flag, an extra positional.
#[test]
fn a_burn_usage_errors_are_directed() {
    let sc = Scratch::new("a-usage");
    let src = sc.fixture("ctrl_u64.fitsh");
    let tgt = sc.path().join("target").to_str().unwrap().to_string();
    let e = err(run(sc.path(), &["burn"]), "bare burn");
    assert!(e.contains("--unit"), "{e}");
    for spec in ["C", "C@a@b"] {
        let e = err(
            run(
                sc.path(),
                &[
                    "burn",
                    src.to_str().unwrap(),
                    "--unit",
                    spec,
                    "--target",
                    &tgt,
                ],
            ),
            spec,
        );
        assert!(e.contains("Unit@instance"), "{spec}: {e}");
    }
    let e = err(
        run(
            sc.path(),
            &[
                "burn",
                src.to_str().unwrap(),
                "--unit",
                "C@x",
                "--bogus",
                "--target",
                &tgt,
            ],
        ),
        "unknown flag",
    );
    assert!(e.contains("unknown flag '--bogus'"), "{e}");
    let e = err(
        run(
            sc.path(),
            &[
                "burn",
                src.to_str().unwrap(),
                "other.fitsh",
                "--unit",
                "C@x",
                "--target",
                &tgt,
            ],
        ),
        "extra positional",
    );
    assert!(e.contains("unexpected argument"), "{e}");
}

// ---------------------------------------------------------------------------
// B — binding-source priority chain (plan H4.2, CLI-reachable layers)
// ---------------------------------------------------------------------------

/// The toml seed: `[const]` and `[addr]` alone bind both slots — the bytes
/// equal the same-values variant build.
#[test]
fn b_toml_layer_binds_value_and_address_slots() {
    let sc = Scratch::new("b-toml");
    let src = sc.fixture("ctrl_u64.fitsh");
    write_src(
        &sc,
        "fitsh.toml",
        &format!("[const]\nX = 9\n[addr]\nCallee = \"{ADDR_C2}\"\n"),
    );
    ok(
        run(
            sc.path(),
            &[
                "burn",
                src.to_str().unwrap(),
                "--unit",
                "C@toml",
                "--target",
                sc.path().join("target").to_str().unwrap(),
            ],
        ),
        "toml-layer burn",
    );
    let plain = variant_bytes_fresh(
        "b-toml-v",
        "ctrl_u64.fitsh",
        &[
            ("const X: u64 = 200", "const X: u64 = 9"),
            ("library [Callee]", &format!("library [Callee: {ADDR_C2}]")),
        ],
        "C",
    );
    let burned = fs::read(artifact(&sc, "release", "C@toml.code")).expect("burned");
    assert_eq!(burned, plain, "the toml layer rides the chain");
}

/// The state layer sits above fitsh.toml: conflicting X and Callee, state
/// wins without any CLI binding.
#[test]
fn b_state_layer_overrides_fitsh_toml() {
    let sc = Scratch::new("b-state");
    let src = sc.fixture("ctrl_u64.fitsh");
    write_src(
        &sc,
        "fitsh.toml",
        &format!("[const]\nX = 9\n[addr]\nCallee = \"{ADDR_C2}\"\n"),
    );
    write_src(
        &sc,
        "state.json",
        &format!(
            r#"{{"height": 1, "author": "{ADDR_ACCOUNT}", "balances": {{}},
"const": {{"X": 12}}, "addr": {{"Callee": "{ADDR_C3}"}}}}"#
        ),
    );
    ok(
        run(
            sc.path(),
            &[
                "burn",
                src.to_str().unwrap(),
                "--unit",
                "C@st",
                "--state",
                "state.json",
                "--target",
                sc.path().join("target").to_str().unwrap(),
            ],
        ),
        "state-layer burn",
    );
    let plain = variant_bytes_fresh(
        "b-state-v",
        "ctrl_u64.fitsh",
        &[
            ("const X: u64 = 200", "const X: u64 = 12"),
            ("library [Callee]", &format!("library [Callee: {ADDR_C3}]")),
        ],
        "C",
    );
    let burned = fs::read(artifact(&sc, "release", "C@st.code")).expect("burned");
    assert_eq!(burned, plain, "the state layer must beat fitsh.toml");
}

/// The CLI layer sits above the state layer: all three layers conflict,
/// `--const/--addr` win.
#[test]
fn b_cli_layer_overrides_state_and_toml() {
    let sc = Scratch::new("b-cli");
    let src = sc.fixture("ctrl_u64.fitsh");
    write_src(
        &sc,
        "fitsh.toml",
        &format!("[const]\nX = 9\n[addr]\nCallee = \"{ADDR_C2}\"\n"),
    );
    write_src(
        &sc,
        "state.json",
        &format!(
            r#"{{"height": 1, "author": "{ADDR_ACCOUNT}", "balances": {{}},
"const": {{"X": 12}}, "addr": {{"Callee": "{ADDR_C3}"}}}}"#
        ),
    );
    ok(
        run(
            sc.path(),
            &[
                "burn",
                src.to_str().unwrap(),
                "--unit",
                "C@cli",
                "--state",
                "state.json",
                "--const",
                "X=5",
                "--addr",
                &format!("Callee={ADDR_C1}"),
                "--target",
                sc.path().join("target").to_str().unwrap(),
            ],
        ),
        "CLI-layer burn",
    );
    let plain = variant_bytes_fresh(
        "b-cli-v",
        "ctrl_u64.fitsh",
        &[
            ("const X: u64 = 200", "const X: u64 = 5"),
            ("library [Callee]", &format!("library [Callee: {ADDR_C1}]")),
        ],
        "C",
    );
    let burned = fs::read(artifact(&sc, "release", "C@cli.code")).expect("burned");
    assert_eq!(burned, plain, "the CLI layer must beat state and toml");
}

/// c9.md D2: the address-specific road (`--addr`) beats the value road
/// (`--const Name=<addr>`) when both name the same slot.
#[test]
fn b_address_road_wins_over_the_value_road() {
    let sc = Scratch::new("b-road");
    let src = sc.fixture("ctrl_u64.fitsh");
    ok(
        run(
            sc.path(),
            &[
                "burn",
                src.to_str().unwrap(),
                "--unit",
                "C@road",
                "--const",
                "X=5",
                "--const",
                &format!("Callee={ADDR_C2}"),
                "--addr",
                &format!("Callee={ADDR_C3}"),
                "--target",
                sc.path().join("target").to_str().unwrap(),
            ],
        ),
        "road-conflict burn",
    );
    let plain = variant_bytes_fresh(
        "b-road-v",
        "ctrl_u64.fitsh",
        &[
            ("const X: u64 = 200", "const X: u64 = 5"),
            ("library [Callee]", &format!("library [Callee: {ADDR_C3}]")),
        ],
        "C",
    );
    let burned = fs::read(artifact(&sc, "release", "C@road.code")).expect("burned");
    assert_eq!(burned, plain, "the address road must beat the value road");
}

/// The address-specific road's own layering: `[addr]` (toml) beats a CLI
/// `--const` address value, while a CLI `--addr` would beat the toml — the
/// D2 order is total, not "CLI wins everything".
#[test]
fn b_toml_addr_road_beats_the_cli_value_road() {
    let sc = Scratch::new("b-tomlroad");
    let src = sc.fixture("ctrl_u64.fitsh");
    write_src(
        &sc,
        "fitsh.toml",
        &format!("[addr]\nCallee = \"{ADDR_C2}\"\n"),
    );
    ok(
        run(
            sc.path(),
            &[
                "burn",
                src.to_str().unwrap(),
                "--unit",
                "C@tr",
                "--const",
                "X=5",
                "--const",
                &format!("Callee={ADDR_C1}"),
                "--target",
                sc.path().join("target").to_str().unwrap(),
            ],
        ),
        "toml-addr vs cli-const burn",
    );
    let plain = variant_bytes_fresh(
        "b-tomlroad-v",
        "ctrl_u64.fitsh",
        &[
            ("const X: u64 = 200", "const X: u64 = 5"),
            ("library [Callee]", &format!("library [Callee: {ADDR_C2}]")),
        ],
        "C",
    );
    let burned = fs::read(artifact(&sc, "release", "C@tr.code")).expect("burned");
    assert_eq!(
        burned, plain,
        "the toml [addr] road must beat the CLI --const value road"
    );
}

/// Repeating the same `--const` flag: the last one wins (the upsert law).
#[test]
fn b_repeated_cli_flag_last_one_wins() {
    let sc = Scratch::new("b-repeat");
    let src = sc.fixture("ctrl_u64.fitsh");
    ok(
        run(
            sc.path(),
            &[
                "burn",
                src.to_str().unwrap(),
                "--unit",
                "C@rep",
                "--const",
                "X=1",
                "--const",
                "X=7",
                "--addr",
                &format!("Callee={ADDR_C1}"),
                "--target",
                sc.path().join("target").to_str().unwrap(),
            ],
        ),
        "repeated-flag burn",
    );
    let plain = variant_bytes_fresh(
        "b-repeat-v",
        "ctrl_u64.fitsh",
        &[
            ("const X: u64 = 200", "const X: u64 = 7"),
            ("library [Callee]", &format!("library [Callee: {ADDR_C1}]")),
        ],
        "C",
    );
    let burned = fs::read(artifact(&sc, "release", "C@rep.code")).expect("burned");
    assert_eq!(burned, plain, "the last --const flag must win");
}

/// The state const's Address value is a first-class address binding (c9.md
/// D2): `"const": {"Callee": "<contract addr>"}` binds the bare slot through
/// the value road.
#[test]
fn b_state_const_address_value_binds_the_bare_slot() {
    let sc = Scratch::new("b-stateaddr");
    let src = sc.fixture("ctrl_u64.fitsh");
    write_src(
        &sc,
        "state.json",
        &format!(
            r#"{{"height": 1, "author": "{ADDR_ACCOUNT}", "balances": {{}},
"const": {{"X": 5, "Callee": "{ADDR_C2}"}}}}"#
        ),
    );
    ok(
        run(
            sc.path(),
            &[
                "burn",
                src.to_str().unwrap(),
                "--unit",
                "C@sa",
                "--state",
                "state.json",
                "--target",
                sc.path().join("target").to_str().unwrap(),
            ],
        ),
        "state-address burn",
    );
    let var = variant(
        &sc,
        "ctrl_u64.fitsh",
        &[
            ("const X: u64 = 200", "const X: u64 = 5"),
            ("library [Callee]", &format!("library [Callee: {ADDR_C2}]")),
        ],
        "b-stateaddr-variant.fitsh",
    );
    ok(
        run(
            sc.path(),
            &[
                "build",
                var.to_str().unwrap(),
                "--target",
                sc.path().join("target").to_str().unwrap(),
            ],
        ),
        "state-addr variant build",
    );
    let burned = fs::read(artifact(&sc, "release", "C@sa.code")).expect("burned");
    let plain = fs::read(artifact(&sc, "release", "C.code")).expect("plain");
    assert_eq!(
        burned, plain,
        "the state const's address value must bind the bare slot"
    );
}

/// A name-only address slot with no binding anywhere: the unified gate
/// refuses with the directed text and NOTHING ships.
#[test]
fn b_unbound_name_only_slot_refuses_with_no_artifact() {
    let sc = Scratch::new("b-unbound");
    let src = sc.fixture("ctrl_u64.fitsh");
    let e = err(
        run(
            sc.path(),
            &[
                "burn",
                src.to_str().unwrap(),
                "--unit",
                "C@bad",
                "--const",
                "X=5",
                "--target",
                sc.path().join("target").to_str().unwrap(),
            ],
        ),
        "unbound slot",
    );
    assert!(
        e.contains("unbound address slot(s) [Callee]"),
        "the refusal must name the slot: {e}"
    );
    assert!(
        e.contains("--addr Name=addr"),
        "the refusal must carry the fix hint: {e}"
    );
    assert_artifact_absent(&sc, "release", "C@bad.code", "unbound slot");
    assert_artifact_absent(&sc, "release", "C@bad.burn.json", "unbound slot");
}

/// A chain name that hits no slot of this unit warns (another unit's
/// business) while the rest of the chain still burns; the miss is not
/// recorded as a binding.
#[test]
fn b_chain_name_missing_the_unit_warns_but_others_burn() {
    let sc = Scratch::new("b-miss");
    let src = sc.fixture("ctrl_u64.fitsh");
    let out = ok(
        run(
            sc.path(),
            &[
                "burn",
                src.to_str().unwrap(),
                "--unit",
                "C@miss",
                "--const",
                "X=5",
                "--const",
                "Q=1",
                "--addr",
                &format!("Callee={ADDR_C1}"),
                "--target",
                sc.path().join("target").to_str().unwrap(),
            ],
        ),
        "missing-name burn",
    );
    assert!(
        out.stderr.contains("'Q' names no slot of this unit"),
        "the unmatched binding must warn: {}",
        out.stderr
    );
    let var = variant(
        &sc,
        "ctrl_u64.fitsh",
        &[
            ("const X: u64 = 200", "const X: u64 = 5"),
            ("library [Callee]", &format!("library [Callee: {ADDR_C1}]")),
        ],
        "b-miss-variant.fitsh",
    );
    ok(
        run(
            sc.path(),
            &[
                "build",
                var.to_str().unwrap(),
                "--target",
                sc.path().join("target").to_str().unwrap(),
            ],
        ),
        "miss variant build",
    );
    let burned = fs::read(artifact(&sc, "release", "C@miss.code")).expect("burned");
    let plain = fs::read(artifact(&sc, "release", "C.code")).expect("plain");
    assert_eq!(burned, plain, "the hit bindings must burn despite the miss");
    let rec = record(&sc, "release", "C@miss");
    let names: Vec<&str> = rec["bindings"]
        .as_array()
        .expect("bindings")
        .iter()
        .map(|b| b["name"].as_str().expect("name"))
        .collect();
    assert!(
        !names.contains(&"Q"),
        "a binding that hit no slot must not be recorded: {rec}"
    );
}

// ---------------------------------------------------------------------------
// C — value-slot encoding bands & width gate (plan H4.3)
// ---------------------------------------------------------------------------

/// Band 0–3 (the shortest push_num encoding) diffs like every other band.
#[test]
fn c_band_0_to_3_burns_and_diffs() {
    let sc = Scratch::new("c-band0");
    differential(
        &sc,
        "c-band0",
        "ctrl_u64.fitsh",
        "C@b0",
        &["--const", "X=2", "--addr", &format!("Callee={ADDR_C1}")],
        &[
            ("const X: u64 = 200", "const X: u64 = 2"),
            ("library [Callee]", &format!("library [Callee: {ADDR_C1}]")),
        ],
        "C",
        false,
    );
}

/// Band 4–255.
#[test]
fn c_band_4_to_255_burns_and_diffs() {
    let sc = Scratch::new("c-band4");
    differential(
        &sc,
        "c-band4",
        "ctrl_u64.fitsh",
        "C@b4",
        &["--const", "X=130", "--addr", &format!("Callee={ADDR_C1}")],
        &[
            ("const X: u64 = 200", "const X: u64 = 130"),
            ("library [Callee]", &format!("library [Callee: {ADDR_C1}]")),
        ],
        "C",
        false,
    );
}

/// Band 256–65535.
#[test]
fn c_band_256_to_65535_burns_and_diffs() {
    let sc = Scratch::new("c-band256");
    differential(
        &sc,
        "c-band256",
        "ctrl_u64.fitsh",
        "C@b256",
        &["--const", "X=45000", "--addr", &format!("Callee={ADDR_C1}")],
        &[
            ("const X: u64 = 200", "const X: u64 = 45000"),
            ("library [Callee]", &format!("library [Callee: {ADDR_C1}]")),
        ],
        "C",
        false,
    );
}

/// Above 65535 (the wide push encoding, growing regions).
#[test]
fn c_band_above_65535_burns_and_diffs() {
    let sc = Scratch::new("c-bandbig");
    differential(
        &sc,
        "c-bandbig",
        "ctrl_u64.fitsh",
        "C@big",
        &[
            "--const",
            "X=700000",
            "--addr",
            &format!("Callee={ADDR_C1}"),
        ],
        &[
            ("const X: u64 = 200", "const X: u64 = 700000"),
            ("library [Callee]", &format!("library [Callee: {ADDR_C1}]")),
        ],
        "C",
        false,
    );
}

/// The type maximum: u64::MAX is a legal binding for a u64 slot.
#[test]
fn c_type_max_u64_burns_and_diffs() {
    let sc = Scratch::new("c-u64max");
    differential(
        &sc,
        "c-u64max",
        "ctrl_u64.fitsh",
        "C@max",
        &[
            "--const",
            "X=18446744073709551615",
            "--addr",
            &format!("Callee={ADDR_C1}"),
        ],
        &[
            ("const X: u64 = 200", "const X: u64 = 18446744073709551615"),
            ("library [Callee]", &format!("library [Callee: {ADDR_C1}]")),
        ],
        "C",
        false,
    );
}

/// Every width slot at ITS type maximum in one burn (u8/u16/u64/u128).
#[test]
fn c_width_slots_at_their_maxima() {
    let sc = Scratch::new("c-widths");
    differential(
        &sc,
        "c-widths",
        "widths.fitsh",
        "W@max",
        &[
            "--const",
            "U8=255",
            "--const",
            "U16=65535",
            "--const",
            "U64=18446744073709551615",
            "--const",
            "U128=340282366920938463463374607431768211455",
        ],
        &[
            ("const U8: u8 = 7", "const U8: u8 = 255"),
            ("const U16: u16 = 300", "const U16: u16 = 65535"),
            (
                "const U64: u64 = 200",
                "const U64: u64 = 18446744073709551615",
            ),
            (
                "const U128: u128 = 65536",
                "const U128: u128 = 340282366920938463463374607431768211455",
            ),
        ],
        "W",
        false,
    );
}

/// The open family gate: bool and bytes slots burn through the value road
/// (NON_SCALAR_FAMILY_GATE_OPEN, c9.md task-7 flip).
#[test]
fn c_bool_and_bytes_slots_burn() {
    let sc = Scratch::new("c-family");
    differential(
        &sc,
        "c-family",
        "widths.fitsh",
        "W@fam",
        &["--const", "FLAG=false", "--const", "TAG=0xdead"],
        &[
            ("const FLAG: bool = true", "const FLAG: bool = false"),
            ("const TAG: bytes = 0xab12", "const TAG: bytes = 0xdead"),
        ],
        "W",
        false,
    );
}

/// The declared-width gate: a value above the slot's own width is a HARD
/// error (Compat → Invalid, c9.md D3) — no fallback, no artifact.
#[test]
fn c_over_declared_width_is_a_hard_error() {
    let sc = Scratch::new("c-width");
    let src = sc.fixture("widths.fitsh");
    let e = err(
        run(
            sc.path(),
            &[
                "burn",
                src.to_str().unwrap(),
                "--unit",
                "W@w",
                "--const",
                "U8=300",
                "--target",
                sc.path().join("target").to_str().unwrap(),
            ],
        ),
        "width overflow",
    );
    assert!(e.contains("invalid binding"), "{e}");
    assert!(
        e.contains("overflows u8"),
        "the refusal names the width: {e}"
    );
    assert_artifact_absent(&sc, "release", "W@w.code", "width overflow");
}

/// The as-cast face (plan H4.3's retired "`as T` range gate"): a value that
/// truncates at the `as u8` site BURNS AS WRITTEN (c9.md D2 option c) —
/// bytes equal the variant, record says burned.
#[test]
fn c_as_cast_truncation_burns_as_written() {
    let sc = Scratch::new("c-cast");
    let src = sc.fixture("cast.fitsh");
    ok(
        run(
            sc.path(),
            &[
                "burn",
                src.to_str().unwrap(),
                "--unit",
                "CS@cut",
                "--const",
                "X=300",
                "--target",
                sc.path().join("target").to_str().unwrap(),
            ],
        ),
        "cast burn",
    );
    let rec = record(&sc, "release", "CS@cut");
    assert_eq!(
        rec["recompiled"].as_bool(),
        Some(false),
        "a truncating binding burns (the retired gate would have marked a recompile): {rec}"
    );
    let var = variant(
        &sc,
        "cast.fitsh",
        &[("const X: u64 = 200", "const X: u64 = 300")],
        "c-cast-variant.fitsh",
    );
    ok(
        run(
            sc.path(),
            &[
                "build",
                var.to_str().unwrap(),
                "--target",
                sc.path().join("target").to_str().unwrap(),
            ],
        ),
        "cast variant build",
    );
    let burned = fs::read(artifact(&sc, "release", "CS@cut.code")).expect("burned");
    let plain = fs::read(artifact(&sc, "release", "CS.code")).expect("plain");
    assert_eq!(
        burned, plain,
        "the truncating burn must equal the variant build"
    );
}

// ---------------------------------------------------------------------------
// D — address slots (plan H4.4)
// ---------------------------------------------------------------------------

/// An inline-default slot needs no binding; the burn serves the template.
#[test]
fn d_inline_default_needs_no_binding() {
    let sc = Scratch::new("d-inline");
    let src = sc.fixture("cast.fitsh"); // only address slot is inline
    ok(
        run(
            sc.path(),
            &[
                "burn",
                src.to_str().unwrap(),
                "--unit",
                "CS@inl",
                "--const",
                "X=7",
                "--target",
                sc.path().join("target").to_str().unwrap(),
            ],
        ),
        "inline burn",
    );
    assert!(artifact(&sc, "release", "CS@inl.code").exists());
}

/// The multi-leaf libs rebuild: one Dep binding patches BOTH leaves; the
/// burned script equals the variant rebuild (merkle address + proofs).
#[test]
fn d_multi_leaf_lib_rebuild_diffs_the_variant() {
    let sc = Scratch::new("d-lks");
    let src = sc.fixture("lks_multi.fitsh");
    ok(
        run(
            sc.path(),
            &[
                "burn",
                src.to_str().unwrap(),
                "--unit",
                "mkl@p",
                "--const",
                "K=9",
                "--addr",
                &format!("Dep={ADDR_C1}"),
                "--target",
                sc.path().join("target").to_str().unwrap(),
            ],
        ),
        "multi-leaf burn",
    );
    let var = variant(
        &sc,
        "lks_multi.fitsh",
        &[
            ("const K: u16 = 300", "const K: u16 = 9"),
            ("library [Dep]", &format!("library [Dep: {ADDR_C1}]")),
        ],
        "d-lks-variant.fitsh",
    );
    ok(
        run(
            sc.path(),
            &[
                "build",
                var.to_str().unwrap(),
                "--target",
                sc.path().join("target").to_str().unwrap(),
            ],
        ),
        "lks variant build",
    );
    let burned = fs::read(artifact(&sc, "release", "mkl@p.lockscript")).expect("burned");
    let plain = fs::read(artifact(&sc, "release", "mkl.lockscript")).expect("plain");
    assert_eq!(
        burned, plain,
        "the multi-leaf libs rebuild must equal the variant script"
    );
    // The manifest address equals the variant script's address (the merkle
    // rebuilt identically). The build's manifest rides the unit stem or the
    // script address — scan for whichever face the build wrote.
    let man: Value = serde_json::from_str(
        &fs::read_to_string(artifact(&sc, "release", "mkl@p.lockscript.json")).expect("manifest"),
    )
    .expect("manifest json");
    let rel_dir = artifact_dir_sc(&sc, "release");
    let var_man: Value = fs::read_dir(&rel_dir)
        .expect("release dir")
        .filter_map(|e| {
            let p = e.ok()?.path();
            let name = p.file_name()?.to_string_lossy().into_owned();
            if name.ends_with(".lockscript.json") && !name.starts_with("mkl@p") {
                serde_json::from_str(&fs::read_to_string(&p).ok()?).ok()
            } else {
                None
            }
        })
        .next()
        .expect("the variant build's manifest");
    assert_eq!(
        man["address"], var_man["address"],
        "the burned script address must equal the variant rebuild's"
    );
}

/// The c9.md D1 cross-table face: one binding rewrites the SAME name in both
/// the library and the inherit table exactly like the recompile.
#[test]
fn d_same_name_library_and_inherit_one_binding_rewrites_both() {
    let sc = Scratch::new("d-libinh");
    differential(
        &sc,
        "d-libinh",
        "libinh.fitsh",
        "LI@x",
        &["--addr", &format!("Dup={ADDR_C1}")],
        &[
            ("library [Dup]", &format!("library [Dup: {ADDR_C1}]")),
            ("inherit [Dup]", &format!("inherit [Dup: {ADDR_C1}]")),
        ],
        "LI",
        false,
    );
    // The variant must carry BOTH inline tables — a one-table variant would
    // fake the cross-table differential.
    let var_text =
        fs::read_to_string(sc.path().join("d-libinh-variant.fitsh")).expect("variant text");
    assert!(
        var_text.contains(&format!("library [Dup: {ADDR_C1}]"))
            && var_text.contains(&format!("inherit [Dup: {ADDR_C1}]")),
        "the variant must inline both tables"
    );
}

/// An inline slot still takes a binding — the override beats the source
/// default (parse-face precedence).
#[test]
fn d_inline_slot_takes_the_binding_over_the_source_default() {
    let sc = Scratch::new("d-inlover");
    differential(
        &sc,
        "d-inlover",
        "addrslots.fitsh",
        "AS@over",
        &[
            "--const",
            "X=5",
            "--addr",
            &format!("Inl={ADDR_C4}"),
            "--addr",
            &format!("Bare={ADDR_C2}"),
            "--addr",
            &format!("D1={ADDR_C3}"),
            "--addr",
            &format!("D2={ADDR_C1}"),
        ],
        &[
            ("const X: u64 = 200", "const X: u64 = 5"),
            (
                "library [Inl: emqjNS9PscqdBpMtnC3Jfuc4mvZUPYTPS]",
                &format!("library [Inl: {ADDR_C4}]"),
            ),
            ("library [Bare]", &format!("library [Bare: {ADDR_C2}]")),
            ("library [D1]", &format!("library [D1: {ADDR_C3}]")),
            ("library [D2]", &format!("library [D2: {ADDR_C1}]")),
        ],
        "AS",
        false,
    );
}

/// Two slots resolved to the SAME address: the duplicate law is a HARD error
/// (Compat → Invalid), no artifact ships.
#[test]
fn d_duplicate_resolved_addresses_are_a_hard_error() {
    let sc = Scratch::new("d-dup");
    let src = sc.fixture("addrslots.fitsh");
    let e = err(
        run(
            sc.path(),
            &[
                "burn",
                src.to_str().unwrap(),
                "--unit",
                "AS@dup",
                "--const",
                "X=5",
                "--addr",
                &format!("Bare={ADDR_C4}"),
                "--addr",
                &format!("D1={ADDR_C1}"),
                "--addr",
                &format!("D2={ADDR_C1}"),
                "--target",
                sc.path().join("target").to_str().unwrap(),
            ],
        ),
        "duplicate addresses",
    );
    assert!(
        e.contains("invalid binding") && e.contains("appears twice"),
        "the duplicate must be named: {e}"
    );
    assert_artifact_absent(&sc, "release", "AS@dup.code", "duplicate addresses");
}

/// A non-contract address arriving through the VALUE road (`--const`) is a
/// hard error naming the slot (c9.md D2/D3 road unification).
#[test]
fn d_non_contract_address_via_value_road_is_a_hard_error() {
    let sc = Scratch::new("d-noncontract");
    let src = sc.fixture("addrslots.fitsh");
    let e = err(
        run(
            sc.path(),
            &[
                "burn",
                src.to_str().unwrap(),
                "--unit",
                "AS@nc",
                "--const",
                "X=5",
                "--addr",
                &format!("Bare={ADDR_C4}"),
                "--addr",
                &format!("D2={ADDR_C2}"),
                "--const",
                &format!("D1={ADDR_ACCOUNT}"),
                "--target",
                sc.path().join("target").to_str().unwrap(),
            ],
        ),
        "non-contract via value road",
    );
    assert!(
        e.contains("invalid binding") && e.contains("not CONTRACT"),
        "the non-contract refusal must name the law: {e}"
    );
    assert_artifact_absent(&sc, "release", "AS@nc.code", "non-contract address");
}

/// The CLI `--addr` flag rejects a non-contract address at PARSE time, before
/// anything compiles.
#[test]
fn d_cli_addr_flag_rejects_non_contract_at_parse() {
    let sc = Scratch::new("d-parse");
    let src = sc.fixture("addrslots.fitsh");
    let e = err(
        run(
            sc.path(),
            &[
                "burn",
                src.to_str().unwrap(),
                "--unit",
                "AS@pc",
                "--addr",
                &format!("Bare={ADDR_ACCOUNT}"),
                "--target",
                sc.path().join("target").to_str().unwrap(),
            ],
        ),
        "--addr parse law",
    );
    assert!(
        e.contains("must be CONTRACT type"),
        "the parse-level refusal must name the contract-type law: {e}"
    );
    assert_artifact_absent(&sc, "release", "AS@pc.code", "parse refusal");
}

// ---------------------------------------------------------------------------
// E — non-burnable recompile fallback + --require-burn (plan H4.5)
// ---------------------------------------------------------------------------

/// The fallback marks itself everywhere: stderr warning, stdout FULL
/// RECOMPILE, record `recompiled: true` + reason — and the bytes still equal
/// the variant build (the differential law holds on the fallback face too).
#[test]
fn e_untyped_const_takes_the_recompile_fallback() {
    let sc = Scratch::new("e-untyped");
    let src = sc.fixture("nonburn.fitsh");
    let out = ok(
        run(
            sc.path(),
            &[
                "burn",
                src.to_str().unwrap(),
                "--unit",
                "NB@u",
                "--const",
                "UNTYPED=9",
                "--target",
                sc.path().join("target").to_str().unwrap(),
            ],
        ),
        "untyped fallback burn",
    );
    assert!(
        out.stdout.contains("FULL RECOMPILE"),
        "the stdout must mark the fallback: {}",
        out.stdout
    );
    assert!(
        out.stderr.contains("did not burn") && out.stderr.contains("NoTypeAnnotation"),
        "the stderr warning must carry the reason: {}",
        out.stderr
    );
    let rec = record(&sc, "release", "NB@u");
    assert_eq!(rec["recompiled"].as_bool(), Some(true), "{rec}");
    assert!(
        rec["reason"]
            .as_str()
            .map(|r| r.contains("NoTypeAnnotation"))
            .unwrap_or(false),
        "the reason rides the persisted record: {rec}"
    );
    let var = variant(
        &sc,
        "nonburn.fitsh",
        &[("const UNTYPED = 200", "const UNTYPED = 9")],
        "e-untyped-variant.fitsh",
    );
    ok(
        run(
            sc.path(),
            &[
                "build",
                var.to_str().unwrap(),
                "--target",
                sc.path().join("target").to_str().unwrap(),
            ],
        ),
        "untyped variant build",
    );
    let burned = fs::read(artifact(&sc, "release", "NB@u.code")).expect("burned");
    let plain = fs::read(artifact(&sc, "release", "NB.code")).expect("plain");
    assert_eq!(burned, plain, "the fallback must equal the variant build");
}

/// The definition-dependency gate: binding the fold source recompiles (the
/// burned face would leave DERIVED at the stale fold).
#[test]
fn e_definition_dependent_source_recompiles() {
    let sc = Scratch::new("e-dep");
    let src = sc.fixture("nonburn.fitsh");
    let out = ok(
        run(
            sc.path(),
            &[
                "burn",
                src.to_str().unwrap(),
                "--unit",
                "NB@dep",
                "--const",
                "BASE=50",
                "--target",
                sc.path().join("target").to_str().unwrap(),
            ],
        ),
        "definition-dependent burn",
    );
    assert!(
        out.stderr.contains("DefinitionDependent"),
        "the stderr must carry the dependency reason: {}",
        out.stderr
    );
    let rec = record(&sc, "release", "NB@dep");
    assert_eq!(rec["recompiled"].as_bool(), Some(true), "{rec}");
    let var = variant(
        &sc,
        "nonburn.fitsh",
        &[("const BASE: u64 = 100", "const BASE: u64 = 50")],
        "e-dep-variant.fitsh",
    );
    ok(
        run(
            sc.path(),
            &[
                "build",
                var.to_str().unwrap(),
                "--target",
                sc.path().join("target").to_str().unwrap(),
            ],
        ),
        "dep variant build",
    );
    let burned = fs::read(artifact(&sc, "release", "NB@dep.code")).expect("burned");
    let plain = fs::read(artifact(&sc, "release", "NB.code")).expect("plain");
    assert_eq!(
        burned, plain,
        "the recompile must fold BASE=50 into DERIVED"
    );
}

/// A reference inside an `ircode` body makes the slot non-burnable
/// (RefInNonBurnableFunction) — the CLI falls back and marks it.
#[test]
fn e_ircode_reference_blocks_the_burn() {
    let sc = Scratch::new("e-ircode");
    let src = sc.fixture("nonburn.fitsh");
    let out = ok(
        run(
            sc.path(),
            &[
                "burn",
                src.to_str().unwrap(),
                "--unit",
                "NB@ir",
                "--const",
                "W8=3",
                "--target",
                sc.path().join("target").to_str().unwrap(),
            ],
        ),
        "ircode-reference burn",
    );
    assert!(out.stdout.contains("FULL RECOMPILE"), "{}", out.stdout);
    let rec = record(&sc, "release", "NB@ir");
    assert_eq!(rec["recompiled"].as_bool(), Some(true), "{rec}");
    assert!(
        rec["reason"]
            .as_str()
            .map(|r| r.contains("RefInNonBurnableFunction"))
            .unwrap_or(false),
        "{rec}"
    );
}

/// The immediate-operand face (D-WA-5, real since C8): the bytes are baked
/// into the instruction, so the slot refuses — recompile fallback.
#[test]
fn e_immediate_operand_reference_blocks_the_burn() {
    let sc = Scratch::new("e-imm");
    let src = sc.fixture("nonburn.fitsh");
    let out = ok(
        run(
            sc.path(),
            &[
                "burn",
                src.to_str().unwrap(),
                "--unit",
                "NB@imm",
                "--const",
                "IMM=5",
                "--target",
                sc.path().join("target").to_str().unwrap(),
            ],
        ),
        "immediate burn",
    );
    assert!(out.stdout.contains("FULL RECOMPILE"), "{}", out.stdout);
    assert!(
        out.stderr.contains("RefInNonBurnableFunction"),
        "{}",
        out.stderr
    );
}

/// A zero-hit chain (the slot set is fully inline) serves the PRISTINE
/// template with a REAL record — hashes filled, output == template
/// (fsr/c9d: the empty-hash placeholder used to panic the printer).
#[test]
fn e_zero_hit_serves_pristine_template_with_real_record() {
    let sc = Scratch::new("e-zero");
    let src = sc.fixture("cast.fitsh");
    ok(
        run(
            sc.path(),
            &[
                "burn",
                src.to_str().unwrap(),
                "--unit",
                "CS@zero",
                "--const",
                "Q=1",
                "--target",
                sc.path().join("target").to_str().unwrap(),
            ],
        ),
        "zero-hit burn",
    );
    let burned = fs::read(artifact(&sc, "release", "CS@zero.code")).expect("burned");
    let rec = record(&sc, "release", "CS@zero");
    assert_eq!(
        rec["bindings"].as_array().map(Vec::is_empty),
        Some(true),
        "a zero-hit record lists no bindings: {rec}"
    );
    assert_eq!(
        rec["output_sha256"], rec["template_sha256"],
        "the artifact IS the template: {rec}"
    );
    assert_eq!(
        rec["output_sha256"].as_str(),
        Some(hex::encode(vm::calc::sha256_bytes(&burned)).as_str()),
        "the output hash is real"
    );
}

/// `--require-burn` (alias `--no-fallback`): the fallback, the zero-hit face
/// and unmatched bindings are all refusals — no artifact ships; the happy
/// path still burns under the flag.
#[test]
fn e_require_burn_refuses_fallback_zero_hit_and_unmatched() {
    let sc = Scratch::new("e-rb");
    let tgt = sc.path().join("target").to_str().unwrap().to_string();
    // 1. The fallback face (untyped slot).
    let src_n = sc.fixture("nonburn.fitsh");
    let e = err(
        run(
            sc.path(),
            &[
                "burn",
                src_n.to_str().unwrap(),
                "--unit",
                "NB@fb",
                "--const",
                "UNTYPED=9",
                "--require-burn",
                "--target",
                &tgt,
            ],
        ),
        "require-burn vs fallback",
    );
    assert!(
        e.contains("--require-burn") && e.contains("did not burn"),
        "{e}"
    );
    assert_artifact_absent(&sc, "release", "NB@fb.code", "require-burn fallback");
    // 2. The unmatched-binding face (a name that hits no slot).
    let src_c = sc.fixture("cast.fitsh");
    let e = err(
        run(
            sc.path(),
            &[
                "burn",
                src_c.to_str().unwrap(),
                "--unit",
                "CS@miss",
                "--const",
                "Q=1",
                "--require-burn",
                "--target",
                &tgt,
            ],
        ),
        "require-burn vs zero-hit",
    );
    assert!(e.contains("hit no slot"), "{e}");
    assert_artifact_absent(&sc, "release", "CS@miss.code", "require-burn zero-hit");
    // 3. The unmatched-address face.
    let e = err(
        run(
            sc.path(),
            &[
                "burn",
                src_c.to_str().unwrap(),
                "--unit",
                "CS@ghost",
                "--addr",
                &format!("Ghost={ADDR_C1}"),
                "--require-burn",
                "--target",
                &tgt,
            ],
        ),
        "require-burn vs unmatched",
    );
    assert!(e.contains("hit no slot"), "{e}");
    // 4. The value-less-const face: the placeholder fallback is refused.
    let src_v = sc.fixture("vless.fitsh");
    let e = err(
        run(
            sc.path(),
            &[
                "burn",
                src_v.to_str().unwrap(),
                "--unit",
                "VL@vp",
                "--require-burn",
                "--target",
                &tgt,
            ],
        ),
        "require-burn vs unbound placeholder",
    );
    assert!(e.contains("--require-burn"), "{e}");
    assert_artifact_absent(&sc, "release", "VL@vp.code", "require-burn placeholder");
    // 5. The happy path still burns under the flag.
    let out = ok(
        run(
            sc.path(),
            &[
                "burn",
                src_c.to_str().unwrap(),
                "--unit",
                "CS@ok",
                "--const",
                "X=5",
                "--require-burn",
                "--target",
                &tgt,
            ],
        ),
        "require-burn happy path",
    );
    assert!(
        !out.stdout.contains("FULL RECOMPILE"),
        "the happy path burns: {}",
        out.stdout
    );
    assert!(artifact(&sc, "release", "CS@ok.code").exists());
    // 6. The alias spelling parses the same way.
    ok(
        run(
            sc.path(),
            &[
                "burn",
                src_c.to_str().unwrap(),
                "--unit",
                "CS@alias",
                "--const",
                "X=6",
                "--no-fallback",
                "--target",
                &tgt,
            ],
        ),
        "--no-fallback alias",
    );
    assert!(artifact(&sc, "release", "CS@alias.code").exists());
}

/// A value-less const with NO binding anywhere: the template pass serves
/// placeholders, the fallback recompile answers the directed error — no
/// artifact ships (the build law: never a placeholder instance).
#[test]
fn e_value_less_const_unbound_is_a_directed_error() {
    let sc = Scratch::new("e-vless");
    let src = sc.fixture("vless.fitsh");
    let e = err(
        run(
            sc.path(),
            &[
                "burn",
                src.to_str().unwrap(),
                "--unit",
                "VL@x",
                "--target",
                sc.path().join("target").to_str().unwrap(),
            ],
        ),
        "value-less unbound",
    );
    assert!(
        e.contains("no override provides one"),
        "the strict recompile's directed error must surface: {e}"
    );
    assert_artifact_absent(&sc, "release", "VL@x.code", "value-less unbound");
}

/// The same value-less const WITH a binding burns normally (the placeholder
/// gate only fires on the uncovered face).
#[test]
fn e_value_less_const_bound_burns_normally() {
    let sc = Scratch::new("e-vlessok");
    differential(
        &sc,
        "e-vlessok",
        "vless.fitsh",
        "VL@ok",
        &["--const", "X=5"],
        &[("const X: u64", "const X: u64 = 5")],
        "VL",
        false,
    );
    // The variant replaced "const X: u64" — anchor-check it didn't mangle the
    // type annotation into "const X: u64 = 5 = 5" style nonsense.
    let var_text = fs::read_to_string(sc.path().join("e-vlessok-variant.fitsh")).expect("text");
    assert!(
        var_text.contains("const X: u64 = 5"),
        "the variant must carry the default: {var_text}"
    );
}

/// The kernel-data face (c9.md D5): a value-less const feeding
/// `rv64im ... = CONST` is a DIRECTED template error — binds to it would
/// bake into the kernel container, which burn can never reach.
#[test]
fn e_value_less_kernel_data_const_is_directed() {
    let sc = Scratch::new("e-kdata");
    let src = sc.fixture("kdata.fitsh");
    let e = err(
        run(
            sc.path(),
            &[
                "burn",
                src.to_str().unwrap(),
                "--unit",
                "KD@k",
                "--target",
                sc.path().join("target").to_str().unwrap(),
            ],
        ),
        "kernel-data const",
    );
    assert!(e.contains("KDATA"), "the refusal must name the const: {e}");
    assert_artifact_absent(&sc, "release", "KD@k.code", "kernel-data const");
}

// ---------------------------------------------------------------------------
// F — `.code` deploy source + bindings (plan H4.6)
// ---------------------------------------------------------------------------

/// A `.code` artifact is not FitSH source: handing it to `burn` (bindings or
/// not) is a directed failure — no burn logic exists for deploy artifacts,
/// and no instance lands.
#[test]
fn f_code_artifact_as_source_is_directed() {
    let sc = Scratch::new("f-code");
    let src = sc.fixture("cast.fitsh"); // inline address slot — the strict build compiles it bare
    let tgt = sc.path().join("target").to_str().unwrap().to_string();
    // Produce a real .code artifact first.
    ok(
        run(
            sc.path(),
            &["build", src.to_str().unwrap(), "--target", &tgt],
        ),
        "the seed build",
    );
    let code = artifact(&sc, "release", "CS.code");
    // A fresh target dir for the attempted burn.
    let tgt2 = sc.path().join("target2");
    let e = err(
        run(
            sc.path(),
            &[
                "burn",
                code.to_str().unwrap(),
                "--unit",
                "C@deployed",
                "--const",
                "X=5",
                "--addr",
                &format!("Callee={ADDR_C1}"),
                "--target",
                tgt2.to_str().unwrap(),
            ],
        ),
        ".code as source",
    );
    assert!(
        e.contains("CS.code"),
        "the failure must name the offending file: {e}"
    );
    assert!(
        !tgt2.join("release").exists() || {
            let mut any = false;
            if let Ok(rd) = fs::read_dir(tgt2.join("release")) {
                any = rd.count() > 0;
            }
            !any
        },
        "no artifact may ship from a .code deploy source"
    );
}

/// Binary garbage as source: directed error under the 2s hard cap
/// (CONVENTIONS §2.9 — a hang here is a defect, never a skip).
#[test]
fn f_binary_garbage_source_is_directed() {
    let sc = Scratch::new("f-garbage");
    let p = sc.path().join("garbage.fitsh");
    fs::write(&p, [0xff, 0x00, 0xde, 0xad, 0xbe, 0xef, 0x00, 0x01]).expect("garbage");
    let out = run_capped(
        sc.path(),
        &[
            "burn",
            p.to_str().unwrap(),
            "--unit",
            "G@x",
            "--const",
            "X=1",
            "--target",
            sc.path().join("target").to_str().unwrap(),
        ],
    );
    assert_ne!(
        out.code, 0,
        "garbage must not compile: {} {}",
        out.stdout, out.stderr
    );
    assert!(
        out.stderr.starts_with("fitshc: "),
        "the garbage refusal carries the uniform prefix: {}",
        out.stderr
    );
}

/// A directory and an empty file as source: directed errors under the cap.
#[test]
fn f_directory_and_empty_file_are_directed() {
    let sc = Scratch::new("f-dir");
    fs::create_dir_all(sc.path().join("adir")).expect("dir");
    let out = run_capped(
        sc.path(),
        &[
            "burn",
            "adir",
            "--unit",
            "D@x",
            "--target",
            sc.path().join("target").to_str().unwrap(),
        ],
    );
    assert_ne!(out.code, 0, "a directory is not a source: {}", out.stderr);
    let empty = sc.path().join("empty.fitsh");
    fs::write(&empty, "").expect("empty");
    let out = run_capped(
        sc.path(),
        &[
            "burn",
            empty.to_str().unwrap(),
            "--unit",
            "E@x",
            "--target",
            sc.path().join("target").to_str().unwrap(),
        ],
    );
    assert_ne!(out.code, 0, "an empty file emits nothing: {}", out.stderr);
    assert!(
        out.stderr.contains("no contract or lockscript"),
        "the empty-file face answers the emit law: {}",
        out.stderr
    );
}

// ---------------------------------------------------------------------------
// G — record face (plan H4.7)
// ---------------------------------------------------------------------------

/// The four hashes + resolved bindings, all REAL: output == sha256(artifact),
/// source == sha256(source file), template/relocation are 64-hex and stable,
/// bindings sorted by name.
#[test]
fn g_record_carries_the_four_hashes_and_bindings() {
    let sc = Scratch::new("g-rec");
    let src = sc.fixture("ctrl_u64.fitsh");
    ok(
        run(
            sc.path(),
            &[
                "burn",
                src.to_str().unwrap(),
                "--unit",
                "C@rec",
                "--const",
                "X=5",
                "--addr",
                &format!("Callee={ADDR_C1}"),
                "--target",
                sc.path().join("target").to_str().unwrap(),
            ],
        ),
        "record burn",
    );
    let burned = fs::read(artifact(&sc, "release", "C@rec.code")).expect("burned");
    let rec = record(&sc, "release", "C@rec");
    assert_eq!(rec["unit"].as_str(), Some("C@rec"), "{rec}");
    assert_eq!(
        rec["output_sha256"].as_str(),
        Some(hex::encode(vm::calc::sha256_bytes(&burned)).as_str()),
        "the output hash is the artifact's: {rec}"
    );
    assert_eq!(
        rec["source_sha256"].as_str(),
        Some(sha256_file(&src).as_str()),
        "the source hash is the source file's: {rec}"
    );
    for field in ["template_sha256", "relocation_sha256"] {
        let h = rec[field]
            .as_str()
            .unwrap_or_else(|| panic!("{field} missing"));
        assert_eq!(h.len(), 64, "{field} must be a full sha256 hex: {h}");
    }
    let bs = rec["bindings"].as_array().expect("bindings");
    let names: Vec<&str> = bs
        .iter()
        .map(|b| b["name"].as_str().expect("name"))
        .collect();
    let mut sorted = names.clone();
    sorted.sort_unstable();
    assert_eq!(names, sorted, "the record is sorted by name: {names:?}");
    assert!(
        names.contains(&"X") && names.contains(&"Callee"),
        "both resolved bindings are recorded: {rec}"
    );
    assert_eq!(rec["recompiled"].as_bool(), Some(false), "{rec}");
    assert!(
        rec["fitshc"]
            .as_str()
            .map(|s| !s.is_empty())
            .unwrap_or(false),
        "the record carries the compiler version: {rec}"
    );
}

/// The stdout lock line renders the record: `# burn <spec> <tpl8> <rel8>
/// <out8> burned` — the 8-hex slices match the persisted hashes.
#[test]
fn g_stdout_prints_the_burn_record_lock_line() {
    let sc = Scratch::new("g-lock");
    let src = sc.fixture("ctrl_u64.fitsh");
    let out = ok(
        run(
            sc.path(),
            &[
                "burn",
                src.to_str().unwrap(),
                "--unit",
                "C@lock",
                "--const",
                "X=5",
                "--addr",
                &format!("Callee={ADDR_C1}"),
                "--target",
                sc.path().join("target").to_str().unwrap(),
            ],
        ),
        "lock-line burn",
    );
    let rec = record(&sc, "release", "C@lock");
    let short = |v: &Value, f: &str| -> String { v[f].as_str().expect(f)[..8].to_string() };
    let expect = format!(
        "# burn C@lock {} {} {} burned",
        short(&rec, "template_sha256"),
        short(&rec, "relocation_sha256"),
        short(&rec, "output_sha256"),
    );
    assert!(
        out.stdout.contains(&format!("Burn record: {expect}")),
        "stdout must carry the lock line:\nexpect: {expect}\ngot: {}",
        out.stdout
    );
    assert!(
        out.stdout.contains("Bindings: Callee=") && out.stdout.contains("X=5"),
        "the bindings line renders both values: {}",
        out.stdout
    );
}

/// Only addresses ride the record — a passphrase-form state addr is skipped
/// by the chain (not an anchor) and its secret never appears anywhere.
#[test]
fn g_state_passphrase_form_is_skipped_and_never_recorded() {
    let sc = Scratch::new("g-pass");
    let src = sc.fixture("ctrl_u64.fitsh");
    write_src(
        &sc,
        "state.json",
        r#"{"height": 1, "author": "1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9", "balances": {},
"addr": { "Callee": { "pass": "h4-world-secret-pass" } }}"#,
    );
    let out = run(
        sc.path(),
        &[
            "burn",
            src.to_str().unwrap(),
            "--unit",
            "C@pass",
            "--state",
            "state.json",
            "--const",
            "X=5",
            "--target",
            sc.path().join("target").to_str().unwrap(),
        ],
    );
    // The pass form is not an anchor: the bare slot stays unbound → refusal.
    let e = err(out, "pass-form addr");
    assert!(
        e.contains("unbound address slot(s) [Callee]"),
        "a passphrase form must not count as an anchor: {e}"
    );
    assert!(
        !e.contains("h4-world-secret-pass"),
        "the passphrase must never leak into any output: {e}"
    );
    assert_artifact_absent(&sc, "release", "C@pass.code", "pass-form addr");
    assert_artifact_absent(&sc, "release", "C@pass.burn.json", "pass-form addr");
}

/// The fallback record: `recompiled: true` with a non-empty reason — the
/// audit face survives the transient stderr warning.
#[test]
fn g_fallback_record_marks_recompiled_with_reason() {
    let sc = Scratch::new("g-fbrec");
    let src = sc.fixture("nonburn.fitsh");
    ok(
        run(
            sc.path(),
            &[
                "burn",
                src.to_str().unwrap(),
                "--unit",
                "NB@rec",
                "--const",
                "UNTYPED=4",
                "--target",
                sc.path().join("target").to_str().unwrap(),
            ],
        ),
        "fallback record burn",
    );
    let rec = record(&sc, "release", "NB@rec");
    assert_eq!(rec["recompiled"].as_bool(), Some(true), "{rec}");
    let reason = rec["reason"].as_str().unwrap_or_default();
    assert!(!reason.is_empty(), "the reason must ride the record: {rec}");
    assert!(
        reason.contains("UNTYPED"),
        "the reason names the offending binding: {rec}"
    );
    // And the requested binding is RECORDED even though it did not burn
    // (c9.md D6: the record must be able to reproduce the artifact).
    let names: Vec<&str> = rec["bindings"]
        .as_array()
        .expect("bindings")
        .iter()
        .map(|b| b["name"].as_str().expect("name"))
        .collect();
    assert!(
        names.contains(&"UNTYPED"),
        "the fallback record carries the requested binding: {rec}"
    );
}

/// The test.update reuse law (c9.md D-WB-8): a deployment bound through the
/// chain (state const X=5) keeps answering 5 after the update to a source
/// whose default is 9 — the runtime reuses the recorded bindings.
#[test]
fn g_update_track_reuses_the_recorded_bindings() {
    let sc = Scratch::new("g-update");
    sc.update_project();
    // Bless first (the scratch lock is ours to write), then the observed run.
    ok(
        run(
            sc.path(),
            &["test", "ub.test.fitsh", "--state", "state.json", "--bless"],
        ),
        "update-reuse bless",
    );
    let out = ok(
        run(
            sc.path(),
            &["test", "ub.test.fitsh", "--state", "state.json", "--locked"],
        ),
        "update-reuse locked run",
    );
    assert!(
        out.stdout
            .contains("root_update_reuses_recorded_bindings ... ok"),
        "the update must reuse the recorded binding (get() == 5, not the v2 default 9): {}",
        out.stdout
    );
}

// ---------------------------------------------------------------------------
// H — differential: burn == same-bindings recompile (plan H4.8)
// ---------------------------------------------------------------------------

/// Shrink (200 → 5), release flavor.
#[test]
fn h_shrink_release_diffs_byte_identical() {
    let sc = Scratch::new("h-shr");
    differential(
        &sc,
        "h-shr",
        "ctrl_u64.fitsh",
        "C@shr",
        &["--const", "X=5", "--addr", &format!("Callee={ADDR_C1}")],
        &[
            ("const X: u64 = 200", "const X: u64 = 5"),
            ("library [Callee]", &format!("library [Callee: {ADDR_C1}]")),
        ],
        "C",
        false,
    );
}

/// Grow (200 → 100000), release flavor — the region grows, the jump
/// displacements move.
#[test]
fn h_grow_release_diffs_byte_identical() {
    let sc = Scratch::new("h-grw");
    differential(
        &sc,
        "h-grw",
        "ctrl_u64.fitsh",
        "C@grw",
        &[
            "--const",
            "X=100000",
            "--addr",
            &format!("Callee={ADDR_C1}"),
        ],
        &[
            ("const X: u64 = 200", "const X: u64 = 100000"),
            ("library [Callee]", &format!("library [Callee: {ADDR_C1}]")),
        ],
        "C",
        false,
    );
}

/// Equal encoded width (200 → 301), release flavor — the operands-only face.
#[test]
fn h_equal_width_release_diffs_byte_identical() {
    let sc = Scratch::new("h-eq");
    differential(
        &sc,
        "h-eq",
        "ctrl_u64.fitsh",
        "C@eq",
        &["--const", "X=301", "--addr", &format!("Callee={ADDR_C1}")],
        &[
            ("const X: u64 = 200", "const X: u64 = 301"),
            ("library [Callee]", &format!("library [Callee: {ADDR_C1}]")),
        ],
        "C",
        false,
    );
}

/// Shrink, debug flavor.
#[test]
fn h_shrink_debug_diffs_byte_identical() {
    let sc = Scratch::new("h-shrd");
    differential(
        &sc,
        "h-shrd",
        "ctrl_u64.fitsh",
        "C@shrd",
        &["--const", "X=5", "--addr", &format!("Callee={ADDR_C1}")],
        &[
            ("const X: u64 = 200", "const X: u64 = 5"),
            ("library [Callee]", &format!("library [Callee: {ADDR_C1}]")),
        ],
        "C",
        true,
    );
}

/// Grow, debug flavor.
#[test]
fn h_grow_debug_diffs_byte_identical() {
    let sc = Scratch::new("h-grwd");
    differential(
        &sc,
        "h-grwd",
        "ctrl_u64.fitsh",
        "C@grwd",
        &[
            "--const",
            "X=100000",
            "--addr",
            &format!("Callee={ADDR_C1}"),
        ],
        &[
            ("const X: u64 = 200", "const X: u64 = 100000"),
            ("library [Callee]", &format!("library [Callee: {ADDR_C1}]")),
        ],
        "C",
        true,
    );
}

/// Equal width, debug flavor.
#[test]
fn h_equal_width_debug_diffs_byte_identical() {
    let sc = Scratch::new("h-eqd");
    differential(
        &sc,
        "h-eqd",
        "ctrl_u64.fitsh",
        "C@eqd",
        &["--const", "X=301", "--addr", &format!("Callee={ADDR_C1}")],
        &[
            ("const X: u64 = 200", "const X: u64 = 301"),
            ("library [Callee]", &format!("library [Callee: {ADDR_C1}]")),
        ],
        "C",
        true,
    );
}

// ---------------------------------------------------------------------------
// I — idempotence & isolation (plan H4.9)
// ---------------------------------------------------------------------------

/// The same template burned twice (same bindings, two instance labels) is
/// byte-identical — burn always starts from the template.
#[test]
fn i_same_template_burned_twice_is_byte_identical() {
    let sc = Scratch::new("i-twice");
    let src = sc.fixture("ctrl_u64.fitsh");
    let tgt = sc.path().join("target").to_str().unwrap().to_string();
    for spec in ["C@r1", "C@r2"] {
        ok(
            run(
                sc.path(),
                &[
                    "burn",
                    src.to_str().unwrap(),
                    "--unit",
                    spec,
                    "--const",
                    "X=9",
                    "--addr",
                    &format!("Callee={ADDR_C1}"),
                    "--target",
                    &tgt,
                ],
            ),
            spec,
        );
    }
    let a = fs::read(artifact(&sc, "release", "C@r1.code")).expect("r1");
    let b = fs::read(artifact(&sc, "release", "C@r2.code")).expect("r2");
    assert_eq!(a, b, "two burns of the same template+bindings must agree");
    // The records agree everywhere except the unit label.
    let ra = record(&sc, "release", "C@r1");
    let rb = record(&sc, "release", "C@r2");
    for field in [
        "template_sha256",
        "relocation_sha256",
        "source_sha256",
        "output_sha256",
        "recompiled",
        "reason",
        "bindings",
    ] {
        assert_eq!(
            ra[field], rb[field],
            "field {field} must agree between two identical burns"
        );
    }
    assert_ne!(ra["unit"], rb["unit"], "only the label differs");
}

/// Re-burning the SAME instance with different bindings must not stack:
/// each artifact equals its own variant exactly (no residue of the earlier
/// burn, no corruption).
#[test]
fn i_reburn_same_instance_starts_from_template_not_stacked() {
    let sc = Scratch::new("i-reburn");
    let src = sc.fixture("ctrl_u64.fitsh");
    let tgt = sc.path().join("target").to_str().unwrap().to_string();
    ok(
        run(
            sc.path(),
            &[
                "burn",
                src.to_str().unwrap(),
                "--unit",
                "C@again",
                "--const",
                "X=5",
                "--addr",
                &format!("Callee={ADDR_C1}"),
                "--target",
                &tgt,
            ],
        ),
        "first burn",
    );
    let v5 = fs::read(artifact(&sc, "release", "C@again.code")).expect("v5 bytes");
    ok(
        run(
            sc.path(),
            &[
                "burn",
                src.to_str().unwrap(),
                "--unit",
                "C@again",
                "--const",
                "X=7",
                "--addr",
                &format!("Callee={ADDR_C1}"),
                "--target",
                &tgt,
            ],
        ),
        "second burn",
    );
    // The second burn must equal the X=7 variant exactly.
    let var = variant(
        &sc,
        "ctrl_u64.fitsh",
        &[
            ("const X: u64 = 200", "const X: u64 = 7"),
            ("library [Callee]", &format!("library [Callee: {ADDR_C1}]")),
        ],
        "i-reburn-variant.fitsh",
    );
    ok(
        run(
            sc.path(),
            &[
                "build",
                var.to_str().unwrap(),
                "--target",
                sc.path().join("target").to_str().unwrap(),
            ],
        ),
        "variant7 build",
    );
    let now = fs::read(artifact(&sc, "release", "C@again.code")).expect("reburn");
    let v7 = fs::read(artifact(&sc, "release", "C.code")).expect("v7 bytes");
    assert_eq!(now, v7, "the re-burn must serve the X=7 instance exactly");
    assert_ne!(now, v5, "and must not keep any X=5 residue");
}

/// Different instances of one source keep each other isolated: burning i2
/// never touches i1's artifact or record.
#[test]
fn i_parallel_instances_do_not_pollute_each_other() {
    let sc = Scratch::new("i-iso");
    let src = sc.fixture("ctrl_u64.fitsh");
    let tgt = sc.path().join("target").to_str().unwrap().to_string();
    ok(
        run(
            sc.path(),
            &[
                "burn",
                src.to_str().unwrap(),
                "--unit",
                "C@i1",
                "--const",
                "X=5",
                "--addr",
                &format!("Callee={ADDR_C1}"),
                "--target",
                &tgt,
            ],
        ),
        "i1 burn",
    );
    let i1_before = fs::read(artifact(&sc, "release", "C@i1.code")).expect("i1");
    let rec_before = record(&sc, "release", "C@i1");
    ok(
        run(
            sc.path(),
            &[
                "burn",
                src.to_str().unwrap(),
                "--unit",
                "C@i2",
                "--const",
                "X=7",
                "--addr",
                &format!("Callee={ADDR_C1}"),
                "--target",
                &tgt,
            ],
        ),
        "i2 burn",
    );
    let i1_after = fs::read(artifact(&sc, "release", "C@i1.code")).expect("i1 after");
    assert_eq!(i1_before, i1_after, "i1's artifact must not move");
    assert_eq!(
        record(&sc, "release", "C@i1"),
        rec_before,
        "i1's record must not move"
    );
    let rec2 = record(&sc, "release", "C@i2");
    assert_ne!(
        rec2["output_sha256"], rec_before["output_sha256"],
        "i2 carries its own output hash"
    );
}

// ---------------------------------------------------------------------------
// J — sequential same-source multi-instance isolation (plan H4.10; the
// brief's ruling: no true parallelism on this loaded machine)
// ---------------------------------------------------------------------------

/// Four instances burned back-to-back from one source, each with distinct
/// bindings: every artifact equals ITS variant and nothing cross-contaminates.
#[test]
fn j_sequential_same_source_four_instances_land_their_own_bytes() {
    let sc = Scratch::new("j-four");
    let src = sc.fixture("ctrl_u64.fitsh");
    let tgt = sc.path().join("target").to_str().unwrap().to_string();
    let vals = ["2", "130", "45000", "700000"];
    for (i, v) in vals.iter().enumerate() {
        ok(
            run(
                sc.path(),
                &[
                    "burn",
                    src.to_str().unwrap(),
                    "--unit",
                    &format!("C@j{i}"),
                    "--const",
                    &format!("X={v}"),
                    "--addr",
                    &format!("Callee={ADDR_C1}"),
                    "--target",
                    &tgt,
                ],
            ),
            &format!("j{i} burn"),
        );
    }
    for (i, v) in vals.iter().enumerate() {
        let var = variant(
            &sc,
            "ctrl_u64.fitsh",
            &[
                ("const X: u64 = 200", &format!("const X: u64 = {v}")),
                ("library [Callee]", &format!("library [Callee: {ADDR_C1}]")),
            ],
            &format!("j{i}-variant.fitsh"),
        );
        // Each variant builds into its own target so the reference bytes
        // survive the next build's C.code overwrite.
        let vt = sc.path().join(format!("vt{i}"));
        ok(
            run(
                sc.path(),
                &[
                    "build",
                    var.to_str().unwrap(),
                    "--target",
                    vt.to_str().unwrap(),
                ],
            ),
            &format!("j{i} variant build"),
        );
        let expect = fs::read(vt.join("release").join("C.code")).expect("variant bytes");
        let got = fs::read(artifact(&sc, "release", &format!("C@j{i}.code"))).expect("burned");
        assert_eq!(got, expect, "instance j{i} must equal its X={v} variant");
    }
}

/// Six rapid burns through one target directory leave exactly the expected
/// file set — no temp residue, no half-written artifacts (H4.10's lock face,
/// sequential form).
#[test]
fn j_target_dir_stays_clean_across_six_burns() {
    let sc = Scratch::new("j-clean");
    let src = sc.fixture("ctrl_u64.fitsh");
    let tgt = sc.path().join("target").to_str().unwrap().to_string();
    for i in 0..6 {
        ok(
            run(
                sc.path(),
                &[
                    "burn",
                    src.to_str().unwrap(),
                    "--unit",
                    &format!("C@k{i}"),
                    "--const",
                    &format!("X={}", 10 + i),
                    "--addr",
                    &format!("Callee={ADDR_C1}"),
                    "--target",
                    &tgt,
                ],
            ),
            &format!("k{i} burn"),
        );
    }
    let mut names: Vec<String> = fs::read_dir(artifact_dir_sc(&sc, "release"))
        .expect("release dir")
        .map(|e| e.expect("entry").file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    let expect: Vec<String> = (0..6)
        .flat_map(|i| [format!("C@k{i}.code"), format!("C@k{i}.burn.json")])
        .collect::<Vec<_>>();
    let mut expect_sorted = expect.clone();
    expect_sorted.sort();
    assert_eq!(
        names, expect_sorted,
        "the release dir carries exactly the six instance pairs — no residue: {names:?}"
    );
}

// ---------------------------------------------------------------------------
// N — negative/diag extras (exit-code & output contracts)
// ---------------------------------------------------------------------------

/// A source with no units answers the emit law, not a panic.
#[test]
fn n_source_without_units_is_directed() {
    let sc = Scratch::new("n-nounits");
    let p = write_src(&sc, "empty2.fitsh", "pragma fitsh 1.0.0\n");
    let e = err(
        run(
            sc.path(),
            &[
                "burn",
                p.to_str().unwrap(),
                "--unit",
                "N@x",
                "--target",
                sc.path().join("target").to_str().unwrap(),
            ],
        ),
        "no units",
    );
    assert!(e.contains("no contract or lockscript"), "{e}");
}

/// `--target` pointing INTO an existing file: the publish face answers a
/// directed error, not a panic.
#[test]
fn n_target_under_a_file_is_directed() {
    let sc = Scratch::new("n-tgtfile");
    let src = sc.fixture("ctrl_u64.fitsh");
    let blocker = write_src(&sc, "blocker.txt", "not a directory\n");
    let e = err(
        run(
            sc.path(),
            &[
                "burn",
                src.to_str().unwrap(),
                "--unit",
                "C@blk",
                "--const",
                "X=5",
                "--addr",
                &format!("Callee={ADDR_C1}"),
                "--target",
                blocker.to_str().unwrap(),
            ],
        ),
        "target under a file",
    );
    assert!(!e.is_empty(), "the publish failure must answer something");
    assert!(
        !out_has_panic_word(&e),
        "a directed error must not be a Rust panic: {e}"
    );
}

fn out_has_panic_word(text: &str) -> bool {
    text.contains("panicked at") || text.contains("RUST_BACKTRACE")
}
