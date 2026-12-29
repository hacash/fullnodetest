//! Golden pack against the current FitSH / fitsh.toml design:
//! name-only inherit/library, `[addr]`/`[src]`, debug/release overlay,
//! compile-time include, `.fi` bodies, same-file units, pack `test`/`build`.

#[path = "support/golden.rs"]
mod golden;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use fitshc::fitshcfg::{
    TomlFlavor, const_scalar_overrides, load_flavored, load_for_entry_flavor, merge_addrs,
    resolve_build_targets, resolve_test_targets,
};
use fitshc::include::expand_includes;
use fitshc::testrt::{GuardConfig, TestRtOptions, run_test_file};
use fitshc::{BuildConfig, compile_fitsh_with_calcs};

fn pack() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/golden")
}

fn cli_test_opts(state: PathBuf, locked: bool) -> TestRtOptions {
    TestRtOptions {
        state: Some(state),
        bless: false,
        locked,
        // strict lock compare — the golden gates must red on any drift,
        // header height included (the committed locks pin height 100000).
        ignore_lock_height: false,
        debug_mode: true,
        guards: GuardConfig::default(),
        selectors: Vec::new(),
        json: false,
        prune: false,
        assert_lines: true,
        require_as_assert: false,
        verbose: false,
        // the golden pack pins the compiler default (L2) explicitly.
        guard_level: vm::lang::syntax::GuardLevel::default(),
        cli: Default::default(),
    }
}

fn release_cfg(entry: &Path) -> BuildConfig {
    let toml = load_for_entry_flavor(entry, TomlFlavor::Release, &hacash_params::address_policy())
        .expect("fitsh.toml");
    BuildConfig {
        header_check: true,
        addr_overrides: merge_addrs(BTreeMap::new(), &toml.addr),
        const_overrides: const_scalar_overrides(&toml, &hacash_params::address_policy()).unwrap(),
        src_map: toml.src.clone(),
        ..Default::default()
    }
}

#[test]
fn overlay_debug_appends_design_test() {
    let cfg = load_flavored(&pack(), TomlFlavor::Debug, &hacash_params::address_policy()).unwrap();
    let names: Vec<String> = cfg
        .test_files
        .iter()
        .map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
        .collect();
    // Count-agnostic (corpus-mirror form): the base entries ride and the
    // debug overlay appends design.test.fitsh last — no committed length.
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
    assert!(
        cfg.overlay_path
            .as_ref()
            .is_some_and(|p| p.ends_with("fitsh.debug.toml"))
    );
}

#[test]
fn overlay_release_appends_units_client() {
    let cfg = load_flavored(
        &pack(),
        TomlFlavor::Release,
        &hacash_params::address_policy(),
    )
    .unwrap();
    // Count-agnostic (corpus-mirror form): membership over labeled entries
    // plus the append law — IA-GOLD-13: Calc.fitsh rides the base entries,
    // the release overlay appends the same-file Units:Client last.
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
        "the release overlay appends the same-file Units:Client last: {labels:?}"
    );
    assert!(
        cfg.overlay_path
            .as_ref()
            .is_some_and(|p| p.ends_with("fitsh.release.toml"))
    );
}

#[test]
fn src_map_points_libmath_into_libs() {
    let cfg = load_flavored(
        &pack(),
        TomlFlavor::Release,
        &hacash_params::address_policy(),
    )
    .unwrap();
    let p = cfg.src.get("LibMath").expect("[src] LibMath");
    assert!(p.ends_with("libs/LibMath.fitsh"), "{}", p.display());
    assert!(p.is_file(), "LibMath source missing: {}", p.display());
}

#[test]
fn include_splices_bump_into_app() {
    let app = pack().join("App.fitsh");
    let src = std::fs::read_to_string(&app).unwrap();
    let (out, files) = expand_includes(&app, &src, &hacash_params::address_policy()).unwrap();
    assert!(out.contains("function inline bump"), "{out}");
    assert!(!out.contains("include \"inc/bump.fitsh\""), "{out}");
    assert!(files.iter().any(|p| p.ends_with("inc/bump.fitsh")));
}

#[test]
fn build_app_binds_toml_addr_and_src() {
    let app = pack().join("App.fitsh");
    let src = std::fs::read_to_string(&app).unwrap();
    let (out, _, _, _, tests) = compile_fitsh_with_calcs(
        &src,
        &app,
        &release_cfg(&app),
        &hacash_params::address_policy(),
    )
    .unwrap_or_else(|e| panic!("build App: {e}"));
    assert_eq!(out.2, "App");
    assert!(tests.unresolved_addrs.is_empty());
}

#[test]
fn build_units_emits_client_using_in_file_helper() {
    let units = pack().join("Units.fitsh");
    let src = std::fs::read_to_string(&units).unwrap();
    let (_, _, _, _, tests) = compile_fitsh_with_calcs(
        &src,
        &units,
        &release_cfg(&units),
        &hacash_params::address_policy(),
    )
    .unwrap_or_else(|e| panic!("build Units: {e}"));
    let names: Vec<&str> = tests.contracts.iter().map(|(n, _)| n.as_str()).collect();
    assert_eq!(names, ["Helper", "Client"]);
    assert_eq!(tests.units_order.last().unwrap().name(), "Client");
}

#[test]
fn build_all_release_has_app_lockscript_client() {
    let targets = resolve_build_targets(
        Some(&pack()),
        true,
        None,
        TomlFlavor::Release,
        &hacash_params::address_policy(),
    )
    .unwrap();
    let stems: Vec<String> = targets
        .iter()
        .map(|t| {
            format!(
                "{}{}",
                t.file.file_stem().unwrap().to_string_lossy(),
                t.unit.as_ref().map(|u| format!(":{u}")).unwrap_or_default()
            )
        })
        .collect();
    assert_eq!(stems, ["App", "MultiAddrCtrl", "Calc", "Units:Client"]);
    for t in &targets {
        let src = std::fs::read_to_string(&t.file).unwrap();
        compile_fitsh_with_calcs(
            &src,
            &t.file,
            &release_cfg(&t.file),
            &hacash_params::address_policy(),
        )
        .unwrap_or_else(|e| panic!("build {}: {e}", t.file.display()));
    }
}

#[test]
fn build_without_addr_is_a_hard_error() {
    let app = pack().join("App.fitsh");
    let src = std::fs::read_to_string(&app).unwrap();
    let cfg = BuildConfig {
        src_map: load_for_entry_flavor(&app, TomlFlavor::Release, &hacash_params::address_policy())
            .unwrap()
            .src,
        ..Default::default()
    };
    let err = match compile_fitsh_with_calcs(&src, &app, &cfg, &hacash_params::address_policy()) {
        Ok(_) => panic!("expected missing [addr]"),
        Err(e) => e,
    };
    assert!(err.contains("no address for"), "{err}");
}

// IA-GOLD-13: the rv64im kernel half enters the pack. Calc.fitsh declares a
// bodyless `function rv64im double` whose source of truth is calc/double.rs
// (resolution order 3), built through the real rust cross-toolchain and
// injected as a verified HCF1 container; `build --all` emits Calc.* plus the
// `double.hcf1` image next to them.
#[test]
fn build_calc_binds_the_rust_kernel() {
    let p = pack().join("Calc.fitsh");
    let src = std::fs::read_to_string(&p).unwrap();
    let (_, artifacts, _, _, tests) =
        compile_fitsh_with_calcs(&src, &p, &release_cfg(&p), &hacash_params::address_policy())
            .expect("build Calc");
    // Count-agnostic: the expected kernel set derives from Calc.fitsh's own
    // `function rv64im <name>` declarations — the pack may gain or drop
    // kernels without editing this test. One artifact per declaration, each
    // resolved from calc/<name>.rs (resolution order 3), built through the
    // real rust cross-toolchain and injected as a verified HCF1 container.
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
    // The checksum entry exposes CRC32/FNV-1a over one input: pinned by the
    // on-chain lock (crc 0x2639f4cb16881424 for "123456789"); here we only
    // pin that every kernel carries the declared-image shape.
    // The host-side call surface still compiles: twice() forwards into the
    // kernel like any function.
    assert!(tests.contracts.iter().any(|(n, _)| n == "Calc"));
}

#[test]
fn locked_pack_tests() {
    let dir = pack();
    let state = dir.join("state.json");
    let mut files = resolve_test_targets(Some(&dir), &hacash_params::address_policy()).unwrap();
    // Count-agnostic (corpus-mirror form): the toml-driven chain keeps the
    // base entries and the debug overlay appends design.test.fitsh last —
    // no committed length is pinned.
    {
        let names: Vec<String> = files
            .iter()
            .map(|f| f.file_name().unwrap().to_string_lossy().into_owned())
            .collect();
        for want in [
            "contract.test.fitsh",
            "p2sh.test.fitsh",
            "harness.test.fitsh",
        ] {
            assert!(
                names.iter().any(|n| n == want),
                "toml [test] files must keep {want}: {names:?}"
            );
        }
        assert_eq!(
            names.last().map(String::as_str),
            Some("design.test.fitsh"),
            "debug overlay appends design.test.fitsh last: {names:?}"
        );
    }
    // IA-GOLD-10: the section-DSL long-tail entry joins the lock gate as a
    // fifth entry, wired STANDALONE — not through a toml `[test] files`
    // line: both fitsh.toml and fitsh.debug.toml ride the committed
    // target/*/*.build.json `sources` hashes, so any wiring edit drifts
    // the committed build fixtures (their regen belongs to the artifact
    // owners, not the golden-lock batch). release.test.fitsh — the
    // release-flavor-only sixth entry — is gated by golden_release.rs.
    files.push(dir.join("sections.test.fitsh"));
    // This lock pins the Rust kernel image and its deployment cost. Select
    // that compiler only in the child, leaving parallel build tests alone.
    let output = golden::fitshc()
        .current_dir(&dir)
        .args([
            "test",
            "kernel.test.fitsh",
            "--locked",
            "--state",
            "state.json",
            "--json",
        ])
        .output()
        .expect("kernel lock runner");
    assert!(
        output.status.success(),
        "kernel lock failed: {} {}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(report["passed"], 2, "{report}");
    assert_eq!(report["failed"], 0, "{report}");
    assert_eq!(report["lock_mismatch"], 0, "{report}");

    for f in files {
        // Check root failures, lock mismatches and file-level errors.
        let report = run_test_file(
            &f,
            cli_test_opts(state.clone(), true),
            &hacash_params::address_policy(),
        );
        assert!(
            report.ok(),
            "{}: {} passed, {} failed, {} lock mismatch, error {:?}",
            f.display(),
            report.passed,
            report.failed,
            report.lock_mismatches.len(),
            report.error
        );
    }
}
