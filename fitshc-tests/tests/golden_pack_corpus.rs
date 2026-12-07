//! IA-FNT-03 (P1): the corpus-side mirror of the main repo's three golden
//! tests — now `golden_pack.rs`, `golden_artifacts.rs` and
//! `locked_not_blessed.rs` in this very directory (GP-TESTMOVE moved the
//! whole FN `fitshc/tests` tree into `fitshc-tests/tests/`, fixtures
//! included). This file predates that move, when it read the golden pack
//! read-only across the repo boundary through `../../fullnode/fitshc`; it
//! is kept as the count-agnostic mirror and now resolves the same fixtures
//! locally at `tests/golden/`.
//! The golden tree is never written: fresh builds and deploys land in a
//! self-deleting temp `--target`, everything else lives in /tmp scratch.
//!
//! Count-independence contract (G3 may still add entries/kernels to the
//! golden pack): no committed count is hard-coded.
//!   * test entries are derived from the directory — every `*.test.fitsh`
//!     with a committed sibling `.lock` (the release-flavor entry carries
//!     only `.release.lock` and is gated by golden_release.rs, not here);
//!   * root counts come from each run's own `--json` document
//!     (`passed == roots.len()`);
//!   * artifact file sets come from the fixture vs fresh directory walks;
//!   * deploy units come from the committed `*.submit.json` stems.
//! Structural overlays pin only append-semantics ("design/Units:Client ride
//! last"), never exact lengths.
//!
//! Failure messages always name the entry / file that drifted.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::Value;

use fitshc::fitshcfg::{
    TomlFlavor, const_scalar_overrides, load_flavored, load_for_entry_flavor, merge_addrs,
    resolve_build_targets,
};
use fitshc::include::expand_includes;
use fitshc::{BuildConfig, compile_fitsh_with_calcs};

/// The golden pack, resolved locally under the carrying package
/// (`<corpus>/fitshc-tests/tests/golden`) — the fixtures moved here from
/// the FN main repo (GP-TESTMOVE), so this mirror and the canonical golden
/// tests compile and run against one coherent tree.
fn golden() -> PathBuf {
    let p = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/golden")
        .canonicalize()
        .expect("corpus golden dir (tests/golden) must exist");
    assert!(
        p.join("fitsh.toml").is_file(),
        "{} is not the golden pack (no fitsh.toml)",
        p.display()
    );
    p
}

/// The corpus workspace root (`<root>/fitshc-tests/tests/golden` ->
/// `<root>`), the documented cwd of the `build --all
/// fitshc-tests/tests/golden` regen recipe.
fn repo_root() -> PathBuf {
    golden()
        .ancestors()
        .nth(3)
        .expect("golden lives at <root>/fitshc-tests/tests/golden")
        .to_path_buf()
}

/// Self-deleting temp directory (no tempfile dev-dependency).
struct Scratch(PathBuf);

impl Scratch {
    fn new(tag: &str) -> Scratch {
        let base = std::env::temp_dir().join(format!(
            "fitshc-golden-corpus-{tag}-{}-{}",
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
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn run_fitshc(cwd: &Path, args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_fitshc"))
        .current_dir(cwd)
        .args(args)
        .output()
        .expect("spawn the fitshc binary")
}

// ---------------------------------------------------------------------------
// golden_pack.rs — the locked whole-pack gate (CLI form)
// ---------------------------------------------------------------------------

/// Every `*.test.fitsh` in the golden pack that carries a committed
/// debug-flavor lock (`<file>.lock`). The release-only entry carries
/// `<file>.release.lock` and is excluded by this derivation.
fn committed_locked_entries() -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = fs::read_dir(golden())
        .expect("golden dir readable")
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| {
            let name = p.file_name().unwrap().to_string_lossy().into_owned();
            name.ends_with(".test.fitsh") && p.with_file_name(format!("{name}.lock")).is_file()
        })
        .collect();
    out.sort();
    out
}

/// The golden pack is green under `--locked`: every committed debug entry
/// (toml-driven AND standalone) exits 0 with zero lock mismatches, zero
/// failed roots and zero file-level errors. Counts are read from each
/// run's own JSON document, so entries may grow roots or gain siblings
/// without breaking this gate. Port of golden_pack.rs `locked_pack_tests`
/// (there driven through the lib API + manual standalone pushes; here the
/// real binary decides, per the corpus CLI-first convention).
#[test]
fn locked_pack_runs_every_committed_entry_green() {
    let entries = committed_locked_entries();
    assert!(
        !entries.is_empty(),
        "golden pack must carry committed locks: {}",
        golden().display()
    );
    for entry in &entries {
        let name = entry.file_name().unwrap().to_string_lossy().into_owned();
        let out = run_fitshc(
            &golden(),
            &[
                "test",
                entry.to_str().expect("utf-8 entry path"),
                "--state",
                "state.json",
                "--locked",
                "--json",
            ],
        );
        assert!(
            out.status.success(),
            "`test {name} --locked` must exit 0:\nstdout:\n{}\nstderr:\n{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        let doc: Value = serde_json::from_str(&String::from_utf8_lossy(&out.stdout))
            .unwrap_or_else(|e| panic!("{name}: stdout is one JSON document: {e}"));
        let files = doc["files"].as_array().expect("files array");
        assert_eq!(files.len(), 1, "{name}: single-file run");
        let file = &files[0];
        assert_eq!(
            file["file"],
            serde_json::json!(entry.to_str().expect("utf-8 entry path")),
            "{name}: the run reports the entry itself (absolute form echoed)"
        );
        assert_eq!(file["error"], Value::Null, "{name}: no file-level error");
        assert_eq!(
            file["failed"],
            serde_json::json!(0),
            "{name}: every root green: {}",
            serde_json::to_string(file).unwrap()
        );
        assert_eq!(
            file["lock_mismatch"],
            serde_json::json!(0),
            "{name}: zero lock mismatches"
        );
        let roots = file["roots"].as_array().unwrap_or_else(|| {
            panic!(
                "{name}: roots array in {}",
                serde_json::to_string(file).unwrap()
            )
        });
        assert_eq!(
            file["passed"],
            serde_json::json!(roots.len()),
            "{name}: passed equals this run's own root count"
        );
        for root in roots {
            assert_eq!(
                root["ok"],
                serde_json::json!(true),
                "{name}: root {} drifted: {}",
                root["id"],
                root["failure"]
            );
        }
    }
}

// ---------------------------------------------------------------------------
// golden_pack.rs — structural overlays / [src] / include / addr law (lib API)
// ---------------------------------------------------------------------------

/// The debug overlay appends `design.test.fitsh` (last) to the base test
/// files; every resolved entry exists. Port of golden_pack.rs
/// `overlay_debug_appends_design_test`, length-pinned names replaced by
/// membership + append-semantics.
#[test]
fn overlay_debug_appends_design_test() {
    let cfg = load_flavored(&golden(), TomlFlavor::Debug).unwrap();
    let names: Vec<String> = cfg
        .test_files
        .iter()
        .map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
        .collect();
    for want in [
        "contract.test.fitsh",
        "p2sh.test.fitsh",
        "harness.test.fitsh",
    ] {
        assert!(
            names.iter().any(|n| n == want),
            "debug test files must keep the base entry {want}: {names:?}"
        );
    }
    assert_eq!(
        names.last().map(String::as_str),
        Some("design.test.fitsh"),
        "the debug overlay appends design.test.fitsh last: {names:?}"
    );
    // Existence is checked on the RESOLVED entries, not on their
    // file_name rejoined onto the pack root: the struct suites live in
    // the `struct/` subdirectory (M2 unlock), so flattening through
    // file_name() would look for them at the wrong level.
    for p in &cfg.test_files {
        assert!(
            p.is_file(),
            "resolved test entry is missing on disk: {}",
            p.display()
        );
    }
    assert!(
        cfg.overlay_path
            .as_ref()
            .is_some_and(|p| p.ends_with("fitsh.debug.toml")),
        "{:?}",
        cfg.overlay_path
    );
}

/// The release overlay appends the same-file unit `Units:Client`; the
/// rv64im kernel contract Calc rides the base entries. Port of
/// golden_pack.rs `overlay_release_appends_units_client`, exact
/// positions/length replaced by membership + append-semantics.
#[test]
fn overlay_release_appends_units_client() {
    let cfg = load_flavored(&golden(), TomlFlavor::Release).unwrap();
    let labels: Vec<String> = cfg
        .entries
        .iter()
        .map(|t| {
            format!(
                "{}{}",
                t.file.file_stem().unwrap().to_string_lossy(),
                t.unit.as_ref().map(|u| format!(":{u}")).unwrap_or_default()
            )
        })
        .collect();
    for want in ["App", "MultiAddrCtrl", "Calc"] {
        assert!(
            labels.iter().any(|l| l == want),
            "release build entries must cover {want}: {labels:?}"
        );
    }
    assert_eq!(
        labels.last().map(String::as_str),
        Some("Units:Client"),
        "the release overlay appends Units:Client last: {labels:?}"
    );
    assert!(
        cfg.overlay_path
            .as_ref()
            .is_some_and(|p| p.ends_with("fitsh.release.toml")),
        "{:?}",
        cfg.overlay_path
    );
}

fn release_cfg(entry: &Path) -> BuildConfig {
    let toml = load_for_entry_flavor(entry, TomlFlavor::Release).expect("fitsh.toml");
    BuildConfig {
        emit_artifacts: false,
        header_check: true,
        addr_overrides: merge_addrs(std::collections::BTreeMap::new(), &toml.addr),
        const_overrides: const_scalar_overrides(&toml).unwrap(),
        src_map: toml.src.clone(),
        ..Default::default()
    }
}

/// `[src]` maps the LibMath library name into the pack's libs/ directory.
/// Port of golden_pack.rs `src_map_points_libmath_into_libs`.
#[test]
fn src_map_points_libmath_into_libs() {
    let cfg = load_flavored(&golden(), TomlFlavor::Release).unwrap();
    let p = cfg.src.get("LibMath").expect("[src] LibMath");
    assert!(p.ends_with("libs/LibMath.fitsh"), "{}", p.display());
    assert!(p.is_file(), "LibMath source missing: {}", p.display());
}

/// Compile-time include splicing: the include marker is gone, the spliced
/// function is in, and the included file is tracked. Port of golden_pack.rs
/// `include_splices_bump_into_app`.
#[test]
fn include_splices_bump_into_app() {
    let app = golden().join("App.fitsh");
    let src = std::fs::read_to_string(&app).unwrap();
    let (out, files) = expand_includes(&app, &src).unwrap();
    assert!(out.contains("function inline bump"), "{out}");
    assert!(!out.contains("include \"inc/bump.fitsh\""), "{out}");
    assert!(files.iter().any(|p| p.ends_with("inc/bump.fitsh")));
}

/// The App build binds `[addr]` + `[src]` from the toml and resolves clean.
/// Port of golden_pack.rs `build_app_binds_toml_addr_and_src`.
#[test]
fn build_app_binds_toml_addr_and_src() {
    let app = golden().join("App.fitsh");
    let src = std::fs::read_to_string(&app).unwrap();
    let (out, _, _, _, tests) = compile_fitsh_with_calcs(&src, &app, &release_cfg(&app))
        .unwrap_or_else(|e| panic!("build App: {e}"));
    assert_eq!(out.2, "App");
    assert!(tests.unresolved_addrs.is_empty());
}

/// Same-file units: the Units entry emits Helper + Client with Client last.
/// Port of golden_pack.rs `build_units_emits_client_using_in_file_helper`.
#[test]
fn build_units_emits_client_using_in_file_helper() {
    let units = golden().join("Units.fitsh");
    let src = std::fs::read_to_string(&units).unwrap();
    let (_, _, _, _, tests) = compile_fitsh_with_calcs(&src, &units, &release_cfg(&units))
        .unwrap_or_else(|e| panic!("build Units: {e}"));
    let names: Vec<&str> = tests.contracts.iter().map(|(n, _)| n.as_str()).collect();
    assert_eq!(names, ["Helper", "Client"]);
    assert_eq!(tests.units_order.last().unwrap().name(), "Client");
}

/// `build --all` (release) covers the committed build surface — App,
/// MultiAddrCtrl, the kernel contract Calc and the overlay's Units:Client —
/// and every target compiles green against the toml-flavored config. Port
/// of golden_pack.rs `build_all_release_has_app_lockscript_client`; the
/// exact stem list is a membership assertion so added entries survive.
#[test]
fn build_all_release_compiles_the_committed_surface() {
    let pack = golden();
    let targets = resolve_build_targets(Some(&pack), true, None, TomlFlavor::Release).unwrap();
    let labels: Vec<String> = targets
        .iter()
        .map(|t| {
            format!(
                "{}{}",
                t.file.file_stem().unwrap().to_string_lossy(),
                t.unit.as_ref().map(|u| format!(":{u}")).unwrap_or_default()
            )
        })
        .collect();
    for want in ["App", "MultiAddrCtrl", "Calc", "Units:Client"] {
        assert!(
            labels.iter().any(|l| l == want),
            "`build --all` (release) must cover {want}: {labels:?}"
        );
    }
    for t in &targets {
        let src = std::fs::read_to_string(&t.file).unwrap();
        compile_fitsh_with_calcs(&src, &t.file, &release_cfg(&t.file))
            .unwrap_or_else(|e| panic!("build {}: {e}", t.file.display()));
    }
}

/// A missing `[addr]` is a hard error. Port of golden_pack.rs
/// `build_without_addr_is_a_hard_error`.
#[test]
fn build_without_addr_is_a_hard_error() {
    let app = golden().join("App.fitsh");
    let src = std::fs::read_to_string(&app).unwrap();
    let cfg = BuildConfig {
        emit_artifacts: false,
        src_map: load_for_entry_flavor(&app, TomlFlavor::Release)
            .unwrap()
            .src,
        ..Default::default()
    };
    let err = match compile_fitsh_with_calcs(&src, &app, &cfg) {
        Ok(_) => panic!("expected missing [addr]"),
        Err(e) => e,
    };
    assert!(err.contains("no address for"), "{err}");
}

/// IA-GOLD-13 (gold-demo kernel follow-up): every rv64im kernel declared by
/// Calc.fitsh enters the pack — each bodyless `function rv64im <name>`
/// resolves to calc/<name>.rs (resolution order 3), builds through the real
/// rust cross-toolchain and injects a verified HCF1 container. Port of
/// golden_pack.rs `build_calc_binds_the_rust_kernel` in count-agnostic
/// form: the expected kernel set derives from the source declarations.
#[test]
fn build_calc_binds_the_rust_kernel() {
    let p = golden().join("Calc.fitsh");
    let src = std::fs::read_to_string(&p).unwrap();
    let (_, artifacts, _, _, tests) =
        compile_fitsh_with_calcs(&src, &p, &release_cfg(&p)).expect("build Calc");
    // Count-agnostic: the expected kernel set derives from Calc.fitsh's own
    // `function rv64im <name>` declarations — the pack may gain or drop
    // kernels without editing this test.
    let declared: Vec<&str> = src
        .lines()
        .filter_map(|line| {
            let t: Vec<&str> = line.trim().split_whitespace().collect();
            if t.len() >= 3 && t[0] == "function" && t[1] == "rv64im" {
                Some(t[2].split(['(', ':']).next().unwrap())
            } else {
                None
            }
        })
        .collect();
    assert!(
        !declared.is_empty(),
        "Calc.fitsh must declare rv64im kernels"
    );
    assert_eq!(
        artifacts.len(),
        declared.len(),
        "one artifact per rv64im declaration: {declared:?}"
    );
    for name in &declared {
        let k = artifacts
            .iter()
            .find(|a| a.name == *name)
            .unwrap_or_else(|| panic!("kernel {name}: artifact missing"));
        assert_eq!(k.profile_byte, 0, "{name}: // fitshc: profile = rv64im");
        assert_eq!((k.input_max, k.output_max), (1024, 1024), "{name}");
        assert_eq!(k.recipe.as_deref(), Some("rv64im"), "{name}");
        assert!(
            k.rustc_version.is_some(),
            "{name}: built from the sibling calc/{name}.rs"
        );
        assert!(
            k.source
                .as_ref()
                .is_some_and(|s| s.ends_with(&format!("calc/{name}.rs"))),
            "{name}: {:?}",
            k.source
        );
        assert!(k.container_bytes.starts_with(b"HCF1"), "{name}");
        assert!(
            k.image_len > 0 && k.image_len == k.container_bytes.len(),
            "{name}"
        );
        assert!(!k.image_id.is_empty(), "{name}");
    }
    // Distinct declarations resolve to distinct images.
    for (i, a) in artifacts.iter().enumerate() {
        assert!(
            artifacts[..i].iter().all(|b| b.image_id != a.image_id),
            "distinct kernels, distinct ids"
        );
    }
    assert!(tests.contracts.iter().any(|(n, _)| n == "Calc"));
}

// ---------------------------------------------------------------------------
// golden_artifacts.rs — committed fixtures vs a fresh build (CLI form)
// ---------------------------------------------------------------------------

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

/// The committed build products under `golden/target/{release,debug}` are
/// byte-identical to what the real binary regenerates today: file sets
/// equal (`*.tx` excluded), every file byte-equal, `*.submit.json` equal
/// except the wall-clock `tx`/`sign_hash` fields. The deploy units are
/// derived from the committed submit.json stems. Regeneration cwd/args
/// mirror golden/README.md's recipe (`build --all fitshc-tests/tests/golden`
/// from the repo root, deploy from the golden dir). Port of
/// golden_artifacts.rs `golden_artifacts_match_a_fresh_build`, output to a
/// temp `--target` so the golden tree is never written.
#[test]
fn golden_artifacts_match_a_fresh_build() {
    let golden = golden();
    let fixture_target = golden.join("target");
    assert!(
        fixture_target.join("release/App.code").is_file(),
        "golden fixtures missing — regenerate per tests/golden/README.md at {}",
        golden.display()
    );
    assert!(
        !fixture_target.join("App.code").exists(),
        "stale artifact at the old top-level layout; fixtures must live under target/"
    );

    // Deploy units come from the committed submit.json stems (release).
    let mut units: Vec<String> = fs::read_dir(fixture_target.join("release"))
        .expect("committed release dir")
        .filter_map(|e| e.ok().map(|e| e.file_name().to_string_lossy().into_owned()))
        .filter(|n| n.ends_with(".submit.json"))
        .map(|n| n.trim_end_matches(".submit.json").to_string())
        .collect();
    units.sort();
    assert!(
        !units.is_empty(),
        "committed release submit.json units missing under {}",
        fixture_target.display()
    );

    let tmp = Scratch::new("artifacts");
    let target = tmp.path();
    let target_s = target.to_str().unwrap();
    let root = repo_root();

    for extra in [
        vec![
            "build",
            "--all",
            "fitshc-tests/tests/golden",
            "--target",
            target_s,
        ],
        vec![
            "build",
            "--all",
            "fitshc-tests/tests/golden",
            "--debug",
            "--target",
            target_s,
        ],
    ] {
        let out = run_fitshc(&root, &extra);
        assert!(
            out.status.success(),
            "`fitshc {}` failed (cwd {}):\nstdout:\n{}\nstderr:\n{}",
            extra.join(" "),
            root.display(),
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
    }
    for unit in &units {
        let out = run_fitshc(&golden, &["deploy", "--unit", unit, "--target", target_s]);
        assert!(
            out.status.success(),
            "`fitshc deploy --unit {unit}` failed (cwd {}):\nstdout:\n{}\nstderr:\n{}",
            golden.display(),
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
    }

    for flavor in ["release", "debug"] {
        let fixture_dir = fixture_target.join(flavor);
        let fresh_dir = target.join(flavor);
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

// ---------------------------------------------------------------------------
// locked_not_blessed.rs — BTP-T9 not-blessed summary law (CLI form)
// ---------------------------------------------------------------------------

/// `, N not blessed` is a BLESS-only summary suffix (BTP-T9/T7): a plain or
/// `--locked` run writes no lock, so a failed root there must not produce
/// the count — neither in the plain-text summary nor as a JSON key at any
/// level; `--bless` keeps the withheld-root count. Self-contained scratch
/// fixture; the real binary drives the renderers. Port of
/// locked_not_blessed.rs `locked_run_never_reports_not_blessed`.
#[test]
fn locked_run_never_reports_not_blessed() {
    // ---- --locked: red root, no lock file -> mismatch, NO not-blessed ----
    let scratch = Scratch::new("locked");
    write_pick_fixture(scratch.path(), "require 1, false");
    let out = run_fitshc(
        scratch.path(),
        &[
            "test",
            "pick.test.fitsh",
            "--state",
            "state.json",
            "--locked",
        ],
    );
    assert!(!out.status.success(), "the red root must fail the run");
    let stdout = String::from_utf8_lossy(&out.stdout).into_owned();
    assert!(
        stdout.contains("1 failed"),
        "summary counts the failure:\n{stdout}"
    );
    assert!(
        stdout.contains("1 lock mismatch"),
        "summary counts the mismatch:\n{stdout}"
    );
    assert!(
        !stdout.contains("not blessed"),
        "a --locked run must not print `not blessed`:\n{stdout}"
    );

    // ---- the same under --json: the conditional key is absent at both
    // levels (per file and in the totals) ----
    let out = run_fitshc(
        scratch.path(),
        &[
            "test",
            "pick.test.fitsh",
            "--state",
            "state.json",
            "--locked",
            "--json",
        ],
    );
    assert!(!out.status.success());
    let stdout = String::from_utf8_lossy(&out.stdout).into_owned();
    let doc: Value = serde_json::from_str(&stdout).expect("stdout is one JSON document");
    assert!(
        doc.get("not_blessed").is_none(),
        "no top-level key: {stdout}"
    );
    let file = &doc["files"][0];
    assert!(
        file.get("not_blessed").is_none(),
        "no per-file key: {stdout}"
    );
    assert_eq!(file["failed"], serde_json::json!(1));

    // ---- --bless keeps the T7 law: withheld root counted ----
    let blessed = Scratch::new("bless");
    write_pick_fixture(blessed.path(), "require 1, false");
    let out = run_fitshc(
        blessed.path(),
        &[
            "test",
            "pick.test.fitsh",
            "--state",
            "state.json",
            "--bless",
        ],
    );
    assert!(
        !out.status.success(),
        "a bless with a failed root stays red"
    );
    let stdout = String::from_utf8_lossy(&out.stdout).into_owned();
    assert!(
        stdout.contains(", 1 not blessed"),
        "a bless that withheld the failed root says so:\n{stdout}"
    );

    let out = run_fitshc(
        blessed.path(),
        &[
            "test",
            "pick.test.fitsh",
            "--state",
            "state.json",
            "--bless",
            "--json",
        ],
    );
    assert!(!out.status.success());
    let stdout = String::from_utf8_lossy(&out.stdout).into_owned();
    let doc: Value = serde_json::from_str(&stdout).expect("stdout is one JSON document");
    assert_eq!(doc["not_blessed"], serde_json::json!(1), "{stdout}");
    assert_eq!(
        doc["files"][0]["not_blessed"],
        serde_json::json!(1),
        "{stdout}"
    );
}

/// The two-file fixture (state + one section, two roots; `red` fails on
/// purpose) from locked_not_blessed.rs.
fn write_pick_fixture(dir: &Path, red_body: &str) {
    fs::write(
        dir.join("state.json"),
        r#"{
    "height": 100000,
    "author": "1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9",
    "balances": { "alice": { "hac": "100:248" } },
    "storage": {}
}"#,
    )
    .expect("state fixture");
    fs::write(
        dir.join("pick.test.fitsh"),
        format!(
            r#"pragma fitsh 1.0.0
debug pick {{
    lib main = 255
    lib test = 254
    account alice = "t7-alice"

    function green() {{
        test.advance(1)
    }}

    function red() {{
        {red_body}
    }}
}}
"#
        ),
    )
    .expect("test fixture");
}
