//! End-to-end kernel build tests. The toolchain-driven cases (real
//! rust/cargo, stable + `RUSTC_BOOTSTRAP=1` for the build-std recipes, the
//! `riscv64imac-unknown-none-elf` target installed — `rustup target add
//! riscv64imac-unknown-none-elf`, `rustup component add rust-src`) are
//! `#[ignore]`d; the pure CLI/file-behavior cases (fitsh-body kernels,
//! the checked-in prebuilt `.elf` fixture, lib compiles that write nothing)
//! run in every default `cargo test` invocation. Run the ignored half with:
//!
//! ```sh
//! cargo test -p fitshc-tests --test e2e_build -- --ignored --nocapture
//! ```
//!
//! Current laws pinned here (BTP WP1–WP5 sync): the shared kernel cache is
//! retired (every build runs in a private temp dir deleted before returning,
//! so `cache_hit` is always false and `cache_root`/`no_cache` are accepted
//! and ignored); `--no-build` was renamed to `--use-cache` (prebuilt
//! `.hcf1`/`.elf` artifacts win over the sources, which stay the default
//! first choice); `--no-cache`/`--artifacts`/`--out-dir` are hard errors;
//! and the build products live under `<target>/<flavor>/` as
//! `<Unit>.code` + `<Unit>.contractmap.json` + `<Unit>.build.json` +
//! `<kernel>.hcf1` (the old `*.deploy.json` is gone, and lib compiles write
//! nothing to disk).

use std::collections::BTreeMap;
use std::path::PathBuf;

use fitshc::meta::{MemSpec, ProfileName, parse_kernel_meta};
use fitshc::rustbuild::KernelBuildRequest;
use fitshc::{BuildConfig, compile_fitsh_with_calcs, run_container};
use vm::CodeType;
use vm::calc::SpaceCap;

/// Deterministic reference implementation of the test kernel (mirrored in
/// the generated `*.rs` below) so the test can check real execution output.
fn mix64(input: &[u8]) -> u64 {
    let mut h: u64 = 0x9e3779b97f4a7c15;
    for (i, b) in input.iter().enumerate() {
        h ^= (*b as u64).wrapping_mul(0x0100_0000_01b3);
        h = h.rotate_left(13);
        if i % 8 == 7 {
            h ^= h >> 31;
        }
    }
    h
}

fn kernel_source(profile: ProfileName) -> String {
    format!(
        "// fitshc: profile = {}\n\
         // fitshc: input_max = 1024\n\
         // fitshc: output_max = 64\n\n\
         pub fn hash(input: &[u8], out: &mut [u8]) -> usize {{\n\
         \x20   let mut h: u64 = 0x9e3779b97f4a7c15;\n\
         \x20   for (i, b) in input.iter().enumerate() {{\n\
         \x20       h ^= (*b as u64).wrapping_mul(0x0100_0000_01b3);\n\
         \x20       h = h.rotate_left(13);\n\
         \x20       if i % 8 == 7 {{ h ^= h >> 31; }}\n\
         \x20   }}\n\
         \x20   let n = 8.min(out.len());\n\
         \x20   for j in 0..n {{ out[j] = (h >> (j * 8)) as u8; }}\n\
         \x20   n\n\
         }}\n",
        profile.as_str()
    )
}

struct Project {
    dir: PathBuf,
}

impl Project {
    fn new(tag: &str) -> Project {
        let dir = std::env::temp_dir().join(format!("fitshc-e2e-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("calc")).unwrap();
        Project { dir }
    }

    fn path(&self, name: &str) -> PathBuf {
        self.dir.join(name)
    }

    fn write(&self, name: &str, content: &str) -> PathBuf {
        let p = self.path(name);
        std::fs::write(&p, content).unwrap();
        p
    }
}

const INPUT: &[u8] = b"hacash rv64im kernel e2e";

fn expected_output() -> Vec<u8> {
    mix64(INPUT).to_le_bytes().to_vec()
}

/// A contract whose native fitsh kernel body is `hash(data) = data`. `fitshc
/// image` packs it into a real `.hcf1` through the fitsh vm — no rust
/// toolchain — which gives the default-gate tests a genuine prebuilt
/// container to steer resolution order with.
const BODY_KERNEL_FITSH: &str = "pragma fitsh 1.0.0\ncontract Demo {\n    function rv64im hash(data: bytes) -> bytes {\n        // fitshc: input_max = 1024\n        // fitshc: output_max = 64\n        return data\n    }\n    function external ping(x: bytes) -> bytes { return x }\n}\n";

/// A contract that merely *declares* the rv64im kernel `hash`: its body must
/// come from a resolved kernel (a `.rs` source, a prebuilt `.hcf1`/`.elf`, or
/// an explicit `--calc` override).
const DECL_ONLY_FITSH: &str =
    "pragma fitsh 1.0.0\ncontract D {\n    function rv64im hash(data: bytes) -> bytes\n}\n";

/// The checked-in prebuilt kernel ELF (real rustbuild product, see
/// `tests/fixtures/prebuilt/README`), copied into a project dir.
fn prebuilt_elf_fixture() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/prebuilt/hash.elf")
}

/// Shared setup for the resolution-order tests: a prebuilt `hash.hcf1`
/// (produced by `fitshc image` on the fitsh-body contract — no toolchain)
/// plus a *poisoned* `hash.rs` sibling whose `// fitshc:` meta fails to parse.
/// Whichever resolution branch picks the `.rs` fails loudly at meta-parse
/// time (before any toolchain would run), turning source-vs-artifact
/// precedence into a plain success/failure fact. Returns the project, the
/// declaring contract path and the prebuilt container bytes.
fn order_project(tag: &str) -> (Project, PathBuf, Vec<u8>) {
    let exe = env!("CARGO_BIN_EXE_fitshc");
    let proj = Project::new(tag);
    proj.write("body.fitsh", BODY_KERNEL_FITSH);
    let out = std::process::Command::new(exe)
        .arg("image")
        .arg(proj.path("body.fitsh"))
        .arg("-o")
        .arg(proj.path("hash.hcf1"))
        .output()
        .expect("run fitshc image");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let hcf1 = std::fs::read(proj.path("hash.hcf1")).unwrap();
    assert!(
        hcf1.starts_with(b"HCF1"),
        "image must pack an HCF1 container"
    );
    proj.write(
        "hash.rs",
        "// fitshc: profile = avx\npub fn hash(input: &[u8], out: &mut [u8]) -> usize { 0 }\n",
    );
    let fitsh = proj.write("demo.fitsh", DECL_ONLY_FITSH);
    (proj, fitsh, hcf1)
}

fn build_and_run(tag: &str, profile: ProfileName, strict: bool) -> (Vec<u8>, bool, u32) {
    let proj = Project::new(tag);
    let src = proj.write("hash.rs", &kernel_source(profile));
    let meta = parse_kernel_meta(&src, &kernel_source(profile)).unwrap();
    let cap = SpaceCap::new(0);
    let built = KernelBuildRequest {
        name: "hash",
        source_path: &src,
        meta: &meta,
        has_input: true,
        cap: &cap,
        strict,
        cache_root: None,
        no_cache: false,
        rustc_pin: None,
        // B10: None = build_at probes the toolchain itself (old behavior).
        versions: None,
    }
    .build()
    .expect("kernel builds");
    assert_eq!(built.container.profile & 0b011, profile.profile_bits());
    let (out, _cycles, _) = run_container(built.container.clone(), INPUT, 1_000_000).unwrap();
    assert_eq!(
        out,
        expected_output(),
        "profile {profile:?} strict={strict}"
    );
    (out, built.cache_hit, built.mem_kib) // cache_hit is a retired constant: false
}

#[test]
#[ignore = "drives the real rust toolchain"]
fn all_profiles_build_verify_and_execute() {
    let _ = build_and_run("p0", ProfileName::Rv64im, false);
    let _ = build_and_run("p0s", ProfileName::Rv64im, true);
}

/// WP1: the shared cache is retired — `cache_root` is accepted and ignored,
/// every request rebuilds in a private temp dir (`cache_hit` is a retired
/// constant: false). Two identical requests must still produce identical
/// bytes (reproducibility), and a metadata change must rebuild into a
/// different image.
#[test]
#[ignore = "drives the real rust toolchain"]
fn same_request_rebuilds_identical_bytes_and_meta_change_invalidates() {
    let proj = Project::new("rebuild");
    let cap = SpaceCap::new(0);
    // A cache root that does not exist: the retired wiring must not even
    // create it.
    let cache = proj.dir.join("no-such-cache-root");

    let source = kernel_source(ProfileName::Rv64im);
    let src = proj.write("hash.rs", &source);
    let meta = parse_kernel_meta(&src, &source).unwrap();
    let build = || {
        KernelBuildRequest {
            name: "hash",
            source_path: &src,
            meta: &meta,
            has_input: true,
            cap: &cap,
            strict: false,
            cache_root: Some(cache.clone()),
            no_cache: false,
            rustc_pin: None,
            // B10: None = build_at probes the toolchain itself.
            versions: None,
        }
        .build()
        .unwrap()
    };
    let first = build();
    assert!(!first.cache_hit, "the shared cache is retired: never a hit");
    let second = build();
    assert!(
        !second.cache_hit,
        "the shared cache is retired: never a hit"
    );
    assert_eq!(first.container_bytes, second.container_bytes);
    assert!(!cache.exists(), "the retired cache root must stay absent");

    // A metadata change must rebuild and produce a different image.
    let changed = source.replace("input_max = 1024", "input_max = 512");
    let src2 = proj.write("hash.rs", &changed);
    let meta2 = parse_kernel_meta(&src2, &changed).unwrap();
    let third = KernelBuildRequest {
        name: "hash",
        source_path: &src2,
        meta: &meta2,
        has_input: true,
        cap: &cap,
        strict: false,
        cache_root: Some(cache.clone()),
        no_cache: false,
        rustc_pin: None,
        versions: None,
    }
    .build()
    .unwrap();
    assert!(!third.cache_hit);
    assert_ne!(first.container_bytes, third.container_bytes);
    assert_eq!(third.container.input_max, 512);
}

/// WP3/WP4: lib compiles keep every artifact in memory (`hcf1_path` /
/// `build_dir` are `None`); the on-disk products are the bin build's, under
/// `<target>/release/`. Zero-arg kernels build and inject like any other.
#[test]
#[ignore = "drives the real rust toolchain"]
fn zero_arg_kernel_and_contract_injection() {
    let exe = env!("CARGO_BIN_EXE_fitshc");
    let proj = Project::new("contract");
    // Zero-arg kernel: no input parameter.
    proj.write(
        "tick.rs",
        "// fitshc: profile = rv64im\npub fn tick(out: &mut [u8]) -> usize {\n    out[0] = 0x2a;\n    1\n}\n",
    );
    // One-arg kernel in the calc/ subdirectory.
    proj.write("calc/hash.rs", &kernel_source(ProfileName::Rv64im));
    let fitsh = proj.write(
        "demo.fitsh",
        r#"pragma fitsh 1.0.0
contract Demo {
    function rv64im hash(data: bytes) -> bytes
    function rv64im tick() -> bytes
    function external fingerprint(x: bytes) -> bytes { return self::hash(x) }
}
"#,
    );
    let source = std::fs::read_to_string(&fitsh).unwrap();
    let cfg = BuildConfig::default();
    let ((contract, _, name), artifacts, _, _, _) =
        compile_fitsh_with_calcs(&source, &fitsh, &cfg).expect("contract compiles");
    assert_eq!(name, "Demo");
    assert_eq!(artifacts.len(), 2);
    let by_name = |n: &str| {
        artifacts
            .iter()
            .find(|a| a.name == n)
            .unwrap_or_else(|| panic!("artifact {n} missing"))
    };
    for n in ["hash", "tick"] {
        let a = by_name(n);
        assert_eq!(a.origin, "rust-source", "{n}");
        // WP3/WP4 sync: the lib compile writes nothing — no side artifacts
        // next to the fitsh, no build dir anywhere (the retired
        // `hcf1_path`/`build_dir` fields are gone from KernelArtifact; the
        // law is pinned by the fs absence check below).
        assert!(a.rustc_version.is_some(), "{n} is a rust-source kernel");
        assert!(a.container_bytes.starts_with(b"HCF1"), "{n}");
    }
    assert!(!proj.path("hash.hcf1").exists());
    assert!(!proj.path("hash.calc.manifest.json").exists());
    assert!(!proj.path("tick.hcf1").exists());

    // The bin build stages the artifacts under <target>/release/; the
    // packed containers are byte-identical to the lib compile's.
    let target = proj.path("out");
    let out = std::process::Command::new(exe)
        .arg("build")
        .arg(&fitsh)
        .arg("--target")
        .arg(&target)
        .output()
        .expect("run fitshc build");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let rel = target.join("release");
    assert_eq!(
        std::fs::read(rel.join("hash.hcf1")).unwrap(),
        by_name("hash").container_bytes
    );
    assert_eq!(
        std::fs::read(rel.join("tick.hcf1")).unwrap(),
        by_name("tick").container_bytes
    );
    assert!(rel.join("Demo.code").is_file());
    assert!(rel.join("Demo.contractmap.json").is_file());
    assert!(rel.join("Demo.build.json").is_file());

    let sto = contract.into_sto();
    for (fname, want) in [("hash", expected_output()), ("tick", vec![0x2a])] {
        let f = sto
            .userfuncs
            .iter()
            .find(|f| f.sign.0 == vm::calc_func_sign(fname))
            .unwrap_or_else(|| panic!("{fname} userfunc"));
        assert_eq!(f.code_stuff.conf.uint(), CodeType::RV64IM as u8);
        let (c, _) = vm::calc::container::CalcContainer::decode(&f.code_stuff.data).unwrap();
        let (out, _, _) = run_container(c, INPUT, 1_000_000).unwrap();
        assert_eq!(out, want, "{fname}");
    }
}

/// WP1: `--use-cache` prefers a bin-built `.hcf1` over the sources; with
/// only the `.rs` left it still compiles from source. Default order (no
/// `--use-cache`) keeps the source first even when a sibling `.hcf1`
/// exists — a stale artifact must never shadow a fresh source — and the
/// rebuild reproduces the bin's bytes exactly.
#[test]
#[ignore = "drives the real rust toolchain"]
fn use_cache_prefers_bin_built_hcf1_then_rebuilds_from_source() {
    let exe = env!("CARGO_BIN_EXE_fitshc");
    let proj = Project::new("usecache");
    proj.write("hash.rs", &kernel_source(ProfileName::Rv64im));
    let fitsh = proj.write("demo.fitsh", DECL_ONLY_FITSH);
    let source = std::fs::read_to_string(&fitsh).unwrap();

    // First build through the real bin: artifacts land under --target.
    let t1 = proj.path("t1");
    let out = std::process::Command::new(exe)
        .arg("build")
        .arg(&fitsh)
        .arg("--target")
        .arg(&t1)
        .output()
        .expect("run fitshc build");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let bin_hcf1 = std::fs::read(t1.join("release/hash.hcf1")).unwrap();

    // Default order: the source wins over the sibling prebuilt artifact —
    // and reproduces the bin product byte for byte.
    std::fs::copy(t1.join("release/hash.hcf1"), proj.path("hash.hcf1")).unwrap();
    let (_, artifacts, _, _, _) =
        compile_fitsh_with_calcs(&source, &fitsh, &BuildConfig::default()).unwrap();
    assert_eq!(artifacts[0].origin, "rust-source");
    assert_eq!(artifacts[0].container_bytes, bin_hcf1);

    // --use-cache: the prebuilt `.hcf1` jumps ahead of the source.
    let cfg_cache = BuildConfig {
        // the retired `use_cache` face; `--prefer-artifacts` (alias
        // `--use-cache`) is the successor law: prebuilt jumps the source.
        prefer_artifacts: true,
        ..BuildConfig::default()
    };
    let (_, artifacts2, _, _, _) = compile_fitsh_with_calcs(&source, &fitsh, &cfg_cache).unwrap();
    assert_eq!(artifacts2[0].origin, "prebuilt-container");
    assert_eq!(artifacts2[0].container_bytes, bin_hcf1);
    assert_eq!(
        artifacts2[0].source.as_deref(),
        Some(proj.path("hash.hcf1").as_path())
    );

    // With only the `.rs` left, --use-cache still compiles from source —
    // and again reproduces the same bytes.
    std::fs::remove_file(proj.path("hash.hcf1")).unwrap();
    let (_, artifacts3, _, _, _) = compile_fitsh_with_calcs(&source, &fitsh, &cfg_cache).unwrap();
    assert_eq!(artifacts3[0].origin, "rust-source");
    assert_eq!(artifacts3[0].container_bytes, bin_hcf1);
}

#[test]
#[ignore = "drives the real rust toolchain"]
fn explicit_mem_kib_is_honored() {
    let proj = Project::new("mem");
    let source = kernel_source(ProfileName::Rv64im).replace(
        "// fitshc: input_max = 1024",
        "// fitshc: mem_kib = 16\n// fitshc: input_max = 1024",
    );
    let src = proj.write("hash.rs", &source);
    let meta = parse_kernel_meta(&src, &source).unwrap();
    assert_eq!(meta.mem_kib, MemSpec::KiB(16));
    let cap = SpaceCap::new(0);
    let built = KernelBuildRequest {
        name: "hash",
        source_path: &src,
        meta: &meta,
        has_input: true,
        cap: &cap,
        strict: false,
        cache_root: None,
        no_cache: false,
        rustc_pin: None,
        versions: None,
    }
    .build()
    .unwrap();
    assert_eq!(built.container.mem_kib, 16);
    let (out, _, _) = run_container(built.container.clone(), INPUT, 1_000_000).unwrap();
    assert_eq!(out, expected_output());
}

/// The CLI surface of `run` and `build` on the WP4 artifact layout: run
/// compiles + executes a `.rs` kernel; build writes the artifact set under
/// `<target>/release/` next to the entry (no `*.deploy.json`, no kernel
/// side files beside the source); the bare positional file form is gone
/// (WP3) and must point at `build` explicitly.
#[test]
#[ignore = "drives the real rust toolchain"]
fn binary_run_and_build_subcommands() {
    let exe = env!("CARGO_BIN_EXE_fitshc");
    let proj = Project::new("bin");
    proj.write("hash.rs", &kernel_source(ProfileName::Rv64im));
    let fitsh = proj.write(
        "demo.fitsh",
        "pragma fitsh 1.0.0\ncontract Demo {\n    function rv64im hash(data: bytes) -> bytes\n    function external fingerprint(x: bytes) -> bytes { return self::hash(x) }\n}\n",
    );

    let out = std::process::Command::new(exe)
        .arg("run")
        .arg(proj.path("hash.rs"))
        .arg("--input")
        .arg(format!("0x{}", hex::encode(INPUT)))
        .output()
        .expect("run fitshc");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    let want = format!("output: 0x{}", hex::encode(expected_output()));
    assert!(stdout.contains(&want), "stdout: {stdout}");
    assert!(stdout.contains("kernel: rust-source"), "stdout: {stdout}");

    let out = std::process::Command::new(exe)
        .arg("build")
        .arg(&fitsh)
        .output()
        .expect("run fitshc build");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("Calc kernel 'hash'"), "stdout: {stdout}");
    assert!(stdout.contains("Generated:"), "stdout: {stdout}");
    let rel = proj.path("target/release");
    assert!(rel.join("Demo.code").is_file(), "stdout: {stdout}");
    assert!(rel.join("Demo.contractmap.json").is_file());
    assert!(rel.join("Demo.build.json").is_file());
    assert!(rel.join("hash.hcf1").is_file());
    // The old layout is gone: no deploy envelope next to the entry, and the
    // lib compile never drops kernel side files beside the source either.
    assert!(!proj.path("demo.deploy.json").exists());
    assert!(!proj.path("demo.contractmap.json").exists());
    assert!(!proj.path("hash.hcf1").exists());

    // WP3: the bare positional file form is gone; the error must name the
    // replacement.
    let out = std::process::Command::new(exe)
        .arg(&fitsh)
        .output()
        .expect("bare file invocation");
    assert!(!out.status.success(), "the bare file form must be rejected");
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("use `fitshc build"), "stderr: {stderr}");
}

#[test]
#[ignore = "drives the real rust toolchain"]
fn wrong_signature_reports_expected_contract() {
    let proj = Project::new("badsig");
    let src = proj.write(
        "hash.rs",
        "// fitshc: profile = rv64im\npub fn hash(x: u32) -> u32 { x }\n",
    );
    let meta = parse_kernel_meta(&src, "// fitshc: profile = rv64im\n").unwrap();
    let cap = SpaceCap::new(0);
    let err = match (KernelBuildRequest {
        name: "hash",
        source_path: &src,
        meta: &meta,
        has_input: true,
        cap: &cap,
        strict: false,
        cache_root: None,
        no_cache: false,
        rustc_pin: None,
        versions: None,
    })
    .build()
    {
        Ok(_) => panic!("expected signature error"),
        Err(e) => e,
    };
    assert!(
        err.contains("pub fn hash(input: &[u8], out: &mut [u8]) -> usize"),
        "{err}"
    );
    assert!(
        err.contains("mismatched types") || err.contains("expected"),
        "{err}"
    );
}

/// P1 (T2/override): an explicit `--calc name=<file>` override beats every
/// auto-discovery branch — here the `.rs` sibling. The poisoned source
/// (meta that fails to parse) proves the override branch was taken before
/// the resolver ever looked at the source. No toolchain involved.
#[test]
fn calc_override_wins_over_rs_source() {
    let (proj, fitsh, hcf1) = order_project("override");
    let hcf1_path = proj.path("hash.hcf1");
    let source = std::fs::read_to_string(&fitsh).unwrap();
    let mut overrides = BTreeMap::new();
    overrides.insert("hash".to_string(), hcf1_path.clone());
    let cfg = BuildConfig {
        overrides,
        ..BuildConfig::default()
    };
    let (_, artifacts, _, _, _) =
        compile_fitsh_with_calcs(&source, &fitsh, &cfg).expect("override build");
    assert_eq!(artifacts[0].origin, "prebuilt-container");
    assert_eq!(artifacts[0].name, "hash");
    assert_eq!(artifacts[0].container_bytes, hcf1);
    assert_eq!(artifacts[0].source.as_deref(), Some(hcf1_path.as_path()));
}

/// WP1: resolution order. Default: the `.rs` source wins over prebuilt
/// `.hcf1`/`.elf` siblings (the poisoned meta proves the source branch was
/// taken). `--use-cache`: the prebuilt artifacts jump ahead of every source
/// form, `.hcf1` before `.elf`. No toolchain involved.
#[test]
fn use_cache_moves_prebuilt_artifacts_ahead_of_sources() {
    let (proj, fitsh, hcf1) = order_project("usecache-order");
    let source = std::fs::read_to_string(&fitsh).unwrap();

    // Default order: sources win — the poisoned `.rs` meta is parsed (and
    // rejected) before any artifact is considered.
    let err = match compile_fitsh_with_calcs(&source, &fitsh, &BuildConfig::default()) {
        Ok(_) => panic!("the poisoned .rs must be selected by the default order"),
        Err(e) => e,
    };
    assert!(err.contains("unknown profile 'avx'"), "{err}");

    // --use-cache: the sibling `.hcf1` wins over the source.
    let cfg_cache = BuildConfig {
        // the retired `use_cache` face; `--prefer-artifacts` (alias
        // `--use-cache`) is the successor law: prebuilt jumps the source.
        prefer_artifacts: true,
        ..BuildConfig::default()
    };
    let (_, artifacts, _, _, _) = compile_fitsh_with_calcs(&source, &fitsh, &cfg_cache).unwrap();
    assert_eq!(artifacts[0].origin, "prebuilt-container");
    assert_eq!(artifacts[0].container_bytes, hcf1);

    // `.hcf1` before `.elf` under --use-cache: drop the container, present
    // the checked-in ELF — the pack fallback takes it.
    std::fs::remove_file(proj.path("hash.hcf1")).unwrap();
    std::fs::copy(prebuilt_elf_fixture(), proj.path("hash.elf")).unwrap();
    let (_, artifacts2, _, _, _) = compile_fitsh_with_calcs(&source, &fitsh, &cfg_cache).unwrap();
    assert_eq!(artifacts2[0].origin, "prebuilt-elf");

    // Default order still prefers the source over the bare `.elf` too.
    let err = match compile_fitsh_with_calcs(&source, &fitsh, &BuildConfig::default()) {
        Ok(_) => panic!("the poisoned .rs must be selected by the default order"),
        Err(e) => e,
    };
    assert!(err.contains("unknown profile 'avx'"), "{err}");
}

/// The bare `.elf` fallback (default order, no `--use-cache` needed): with
/// no `.rs` and no `.hcf1` sibling, the checked-in prebuilt kernel ELF is
/// packed with the `ElfDefaults` (an explicit `--mem` must reach the pack)
/// and the container executes like the rust-built kernel. No toolchain.
#[test]
fn bare_elf_fallback_packs_and_runs() {
    let proj = Project::new("elffb");
    let fitsh = proj.write("demo.fitsh", DECL_ONLY_FITSH);
    let source = std::fs::read_to_string(&fitsh).unwrap();
    std::fs::copy(prebuilt_elf_fixture(), proj.path("hash.elf")).unwrap();
    let cfg = BuildConfig {
        elf_defaults: fitshc::resolve::ElfDefaults {
            profile: ProfileName::Rv64im,
            input_max: 1024,
            output_max: 64,
            hash: false,
            mem: MemSpec::KiB(12),
        },
        ..BuildConfig::default()
    };
    let ((contract, ..), artifacts, _, _, _) =
        compile_fitsh_with_calcs(&source, &fitsh, &cfg).expect(".elf fallback build");
    let a = &artifacts[0];
    assert_eq!(a.name, "hash");
    assert_eq!(a.origin, "prebuilt-elf");
    assert_eq!(a.source.as_deref(), Some(proj.path("hash.elf").as_path()));
    assert_eq!(a.mem_kib, 12, "ElfDefaults --mem must reach the .elf pack");
    assert_eq!(a.input_max, 1024);
    assert_eq!(a.output_max, 64);
    let (out, _, _) = run_container(
        vm::calc::container::CalcContainer::decode(&a.container_bytes)
            .unwrap()
            .0,
        INPUT,
        1_000_000,
    )
    .unwrap();
    assert_eq!(out, expected_output());
    let sto = contract.into_sto();
    let f = sto
        .userfuncs
        .iter()
        .find(|f| f.sign.0 == vm::calc_func_sign("hash"))
        .unwrap();
    assert_eq!(f.code_stuff.data.to_vec(), a.container_bytes);
}

/// P1-6 (WP4 layout): a read-only source dir must not be written. The
/// prebuilt `.hcf1` (packed once via `image`, no toolchain) lets
/// `build --use-cache --target <dir>` compile without touching the entry:
/// every artifact lands under the given `--target`, the source dir keeps
/// its exact file set.
#[test]
#[cfg(unix)]
fn use_cache_build_writes_target_artifacts_from_read_only_dir() {
    use std::os::unix::fs::PermissionsExt;
    let exe = env!("CARGO_BIN_EXE_fitshc");
    let base = std::env::temp_dir().join(format!("fitshc-e2e-readonly-{}", std::process::id()));
    let out_dir =
        std::env::temp_dir().join(format!("fitshc-e2e-readonly-out-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let _ = std::fs::remove_dir_all(&out_dir);
    std::fs::create_dir_all(&base).unwrap();
    std::fs::write(base.join("demo.fitsh"), BODY_KERNEL_FITSH).unwrap();
    // Pack the fitsh-body kernel once (writable phase): a genuine prebuilt
    // `.hcf1` next to the entry — no rust toolchain involved.
    let out = std::process::Command::new(exe)
        .arg("image")
        .arg(base.join("demo.fitsh"))
        .arg("-o")
        .arg(base.join("hash.hcf1"))
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let before: Vec<String> = file_names(&base);

    // Read-only source dir + --use-cache + --target elsewhere.
    std::fs::set_permissions(&base, std::fs::Permissions::from_mode(0o555)).unwrap();
    let out = std::process::Command::new(exe)
        .arg("build")
        .arg(base.join("demo.fitsh"))
        .arg("--use-cache")
        .arg("--target")
        .arg(&out_dir)
        .output()
        .unwrap();
    std::fs::set_permissions(&base, std::fs::Permissions::from_mode(0o755)).unwrap();
    let stdout = String::from_utf8_lossy(&out.stdout);
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        out.status.success(),
        "exit={:?} stdout={stdout} stderr={stderr}",
        out.status.code()
    );
    assert!(stdout.contains("Calc kernel 'hash'"), "stdout: {stdout}");
    assert!(stdout.contains("Generated:"), "stdout: {stdout}");
    assert!(
        stdout.contains("prebuilt") || stdout.contains("hash.hcf1"),
        "the kernel line must name the prebuilt source: {stdout}"
    );

    // The artifact set lives under <target>/release/.
    let rel = out_dir.join("release");
    assert!(rel.join("Demo.code").is_file(), "stdout: {stdout}");
    assert!(rel.join("Demo.contractmap.json").is_file());
    assert!(rel.join("Demo.build.json").is_file());
    assert!(rel.join("hash.hcf1").is_file());

    // The source dir kept its exact file set (and sprouted no target/).
    assert!(
        !base.join("target").exists(),
        "read-only dir must stay untouched"
    );
    assert_eq!(
        file_names(&base),
        before,
        "read-only dir must stay untouched"
    );

    // Per-key build.json facts (extra keys from other tooling must not
    // matter): unit, the prefer_artifacts flag (the retired `use_cache`
    // face), the .code digest, the source list.
    let code_bytes = std::fs::read(rel.join("Demo.code")).unwrap();
    let doc: serde_json::Value =
        serde_json::from_slice(&std::fs::read(rel.join("Demo.build.json")).unwrap()).unwrap();
    assert_eq!(doc["unit"], serde_json::json!("Demo"), "{doc}");
    assert_eq!(
        doc["flags"]["prefer_artifacts"],
        serde_json::json!(true),
        "{doc}"
    );
    assert_eq!(
        doc["output"]["sha256"],
        serde_json::json!(hex::encode(vm::calc::sha256_bytes(&code_bytes))),
        "{doc}"
    );
    let sources = doc["sources"].as_array().expect("sources array");
    assert_eq!(sources.len(), 1, "{doc}");
    assert_eq!(sources[0]["path"], serde_json::json!("demo.fitsh"), "{doc}");
    assert_eq!(
        sources[0]["sha256"],
        serde_json::json!(hex::encode(vm::calc::sha256_bytes(
            &std::fs::read(base.join("demo.fitsh")).unwrap()
        ))),
        "{doc}"
    );
}

fn file_names(dir: &std::path::Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .unwrap()
        .flatten()
        .map(|e| e.file_name().to_string_lossy().to_string())
        .collect();
    names.sort();
    names
}

/// P0-1 regression: an *unprovable* bounds check links `core::panicking`,
/// whose prebuilt riscv64imac core carries `.eh_frame`. The linker script
/// must discard it, or the default (stable, non-strict) rv64im recipe fails
/// with `unknown allocated section` / `.text` off CODE_BASE.
#[test]
#[ignore = "drives the real rust toolchain"]
fn panic_path_kernel_builds_on_default_profile() {
    for profile in [ProfileName::Rv64im] {
        let proj = Project::new(&format!("panic-{}", profile.as_str()));
        let source = format!(
            "// fitshc: profile = {}\n\
             pub fn hash(input: &[u8], out: &mut [u8]) -> usize {{\n\
             \x20   // Unprovable index: the bounds check (and its panic path,
             \x20   // and .eh_frame behind it) cannot be optimized away.
             \x20   let idx = (input.first().copied().unwrap_or(0) as usize) % out.len();
             \x20   out[idx] = 1;
             \x20   out[0] = input.len() as u8;
             \x20   1
             }}\n",
            profile.as_str()
        );
        let src = proj.write("hash.rs", &source);
        let meta = parse_kernel_meta(&src, &source).unwrap();
        let cap = SpaceCap::new(0);
        let built = KernelBuildRequest {
            name: "hash",
            source_path: &src,
            meta: &meta,
            has_input: true,
            cap: &cap,
            strict: false,
            cache_root: None,
            no_cache: false,
            rustc_pin: None,
            versions: None,
        }
        .build()
        .unwrap_or_else(|e| panic!("profile {profile:?}: {e}"));
        let (out, _, _) = run_container(built.container.clone(), &[7, 9], 1_000_000).unwrap();
        assert_eq!(out, vec![2], "profile {profile:?}");
    }
}

/// P0-2 regression: editing a `mod helpers;` dependency must change the
/// built container even though the kernel file itself did not change (the
/// retired cache made this a hit/miss question; the invariant that survives
/// is byte-level: same inputs → same bytes, changed inputs → changed bytes).
#[test]
#[ignore = "drives the real rust toolchain"]
fn helpers_change_changes_the_container_bytes() {
    let proj = Project::new("helpers");
    let cap = SpaceCap::new(0);
    proj.write("helpers.rs", "pub const VALUE: u8 = 1;\n");
    let source = "// fitshc: profile = rv64im\nmod helpers;\npub fn hash(_input: &[u8], out: &mut [u8]) -> usize {\n    out[0] = helpers::VALUE;\n    1\n}\n";
    let src = proj.write("hash.rs", source);
    let meta = parse_kernel_meta(&src, source).unwrap();
    fn request<'a>(
        src: &'a std::path::Path,
        meta: &'a fitshc::meta::KernelMeta,
        cap: &'a SpaceCap,
    ) -> KernelBuildRequest<'a> {
        KernelBuildRequest {
            name: "hash",
            source_path: src,
            meta,
            has_input: true,
            cap,
            strict: false,
            cache_root: None,
            no_cache: false,
            rustc_pin: None,
            versions: None,
        }
    }
    let first = request(&src, &meta, &cap).build().unwrap();
    assert!(!first.cache_hit, "the shared cache is retired: never a hit");
    let (out, _, _) = run_container(first.container, &[0xaa], 1_000_000).unwrap();
    assert_eq!(out, vec![1]);

    // Same kernel file, changed helper → the image must change.
    proj.write("helpers.rs", "pub const VALUE: u8 = 2;\n");
    let second = request(&src, &meta, &cap).build().unwrap();
    assert!(
        !second.cache_hit,
        "the shared cache is retired: never a hit"
    );
    assert_ne!(
        second.container_bytes, first.container_bytes,
        "a dependency change must change the container bytes"
    );
    let (out, _, _) = run_container(second.container.clone(), &[0xaa], 1_000_000).unwrap();
    assert_eq!(out, vec![2]);

    // Unchanged inputs again → the rebuild reproduces the same bytes.
    let third = request(&src, &meta, &cap).build().unwrap();
    assert_eq!(third.container_bytes, second.container_bytes);
}

/// P1-3: the build must be hermetic against ambient flag/toolchain env, and
/// survive paths with spaces (cache root and kernel dir).
#[test]
#[ignore = "drives the real rust toolchain"]
fn hermetic_env_and_spaces_in_paths() {
    let exe = env!("CARGO_BIN_EXE_fitshc");
    let base = std::env::temp_dir().join(format!("fitshc-e2e spaces-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let proj_dir = base.join("kernel dir");
    std::fs::create_dir_all(&proj_dir).unwrap();
    let kernel = proj_dir.join("hash.rs");
    std::fs::write(&kernel, kernel_source(ProfileName::Rv64im)).unwrap();

    // (a) ambient RUSTFLAGS / CARGO_ENCODED_RUSTFLAGS must be scrubbed: the
    // bogus +A feature would otherwise break the layout or fail verify.
    let out = std::process::Command::new(exe)
        .arg("run")
        .arg(&kernel)
        .arg("--input")
        .arg(format!("0x{}", hex::encode(INPUT)))
        .env("FITSHC_CACHE", base.join("cache with space"))
        .env("RUSTFLAGS", "-C target-feature=+a")
        .env("CARGO_ENCODED_RUSTFLAGS", "-C\x1ftarget-feature=+a")
        .output()
        .expect("run fitshc");
    assert!(
        out.status.success(),
        "{}\n{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    let want = format!("output: 0x{}", hex::encode(expected_output()));
    assert!(stdout.contains(&want), "stdout: {stdout}");
}

/// P1-5: `fitshc run` on a zero-arg kernel (signature inference), plus the
/// `--no-input` pin and the `--no-build` rename error.
#[test]
#[ignore = "drives the real rust toolchain"]
fn run_handles_zero_arg_kernel() {
    let exe = env!("CARGO_BIN_EXE_fitshc");
    let proj = Project::new("zeroarg");
    proj.write(
        "tick.rs",
        "/// Zero-arg entry; `fn tick()` in a doc comment must be ignored.\n\
         // fn tick(input: &[u8])\n\
         pub fn tick(out: &mut [u8]) -> usize {\n    out[0] = 0x2a;\n    1\n}\n",
    );
    let out = std::process::Command::new(exe)
        .arg("run")
        .arg(proj.path("tick.rs"))
        .output()
        .expect("run fitshc");
    assert!(
        out.status.success(),
        "{}\n{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("output: 0x2a"), "stdout: {stdout}");

    // The two-arg shape is still inferred when `fn narrow(...)` also appears
    // in comments / string literals before the definition.
    proj.write(
        "narrow.rs",
        "// fitshc: profile = rv64im\n\
         const NOTE: &str = \"fn narrow()\";\n\
         /* fn narrow(x: u32) */\n\
         pub fn narrow(_input: &[u8], out: &mut [u8]) -> usize {\n\
         \x20   out[0] = 0x5a;\n\
         \x20   1\n\
         }\n",
    );
    let out = std::process::Command::new(exe)
        .arg("run")
        .arg(proj.path("narrow.rs"))
        .arg("--input")
        .arg("0x01")
        .output()
        .expect("run fitshc");
    assert!(
        out.status.success(),
        "{}\n{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(
        String::from_utf8_lossy(&out.stdout).contains("output: 0x5a"),
        "stdout: {}",
        String::from_utf8_lossy(&out.stdout)
    );

    // WP1: `--no-build` was renamed to `--use-cache` — running with the old
    // flag must fail with the rename message (stderr, `fitshc: ` prefix).
    let out = std::process::Command::new(exe)
        .arg("run")
        .arg(proj.path("tick.rs"))
        .arg("--no-build")
        .output()
        .unwrap();
    assert!(!out.status.success());
    // P2-D03 T3 moved CLI errors to stderr (with the `fitshc: ` prefix).
    // Golden T7 C11: the rename hint is retired — generic unknown flag.
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        stderr.contains("unknown flag '--no-build' (try --help)"),
        "stderr: {stderr}"
    );
}

/// P3: `pack` refuses to overwrite its input; invalid flags error early.
#[test]
fn pack_guards_and_flag_validation() {
    let exe = env!("CARGO_BIN_EXE_fitshc");
    let out = std::process::Command::new(exe)
        .arg("pack")
        .arg("/tmp/definitely-missing.elf")
        .output()
        .unwrap();
    assert!(!out.status.success());

    // -o pointing at the input is rejected before writing anything.
    let dir = std::env::temp_dir().join(format!("fitshc-pack-guard-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let elf = dir.join("kernel.elf");
    std::fs::write(&elf, b"\x7fELFstub").unwrap();
    let out = std::process::Command::new(exe)
        .arg("pack")
        .arg(&elf)
        .arg("-o")
        .arg(&elf)
        .output()
        .unwrap();
    assert!(!out.status.success(), "overwrite must be rejected");
    // P2-D03 T3: CLI errors moved from stdout to stderr (with `fitshc: ` prefix).
    assert!(String::from_utf8_lossy(&out.stderr).contains("overwrite"));

    // Unknown flags and invalid profiles/periods fail at parse.
    for args in [
        vec!["build", "/tmp/none.fitsh", "--turbo"],
        vec!["pack", "/tmp/none.elf", "--strict"],
        vec!["pack", "/tmp/none.elf", "--no-build"],
        vec!["run", "/tmp/none.rs", "--calc", "x=y"],
        vec!["build", "/tmp/none.fitsh", "--profile", "avx"],
        vec!["build", "/tmp/none.fitsh", "--profile", "rv64imc"],
        vec!["pack", "/tmp/none.elf", "--hash"],
        vec!["build", "/tmp/none.fitsh", "--periods", "3"],
    ] {
        let out = std::process::Command::new(exe)
            .args(&args)
            .output()
            .unwrap();
        assert!(!out.status.success(), "accepted invalid args: {args:?}");
        // P2-D03 T3: CLI errors moved to stderr with the `fitshc: ` prefix.
        assert!(
            String::from_utf8_lossy(&out.stderr).starts_with("fitshc:"),
            "args {args:?}"
        );
    }
}

/// WP1: the removed cache/switch flags are hard CLI errors (parse time, no
/// file access, no toolchain) with the uniform `fitshc: ` prefix. Golden
/// T7 C11: the retired flags carry no rename/removal hint anymore — each
/// falls to its subcommand's generic unknown-flag error.
#[test]
fn removed_flags_are_hard_errors_with_the_fitshc_prefix() {
    let exe = env!("CARGO_BIN_EXE_fitshc");
    for (args, needle) in [
        (
            // B1: `--no-cache` is a real flag for build/image/run/burn —
            // `test` still rejects it at parse time, before any file access
            // (the test track's own unknown-flag message).
            vec!["test", "/tmp/none.fitsh", "--no-cache"],
            "unknown flag '--no-cache' for `fitshc test`",
        ),
        (
            vec!["run", "/tmp/none.rs", "--no-build"],
            "unknown flag '--no-build' (try --help)",
        ),
        (
            vec!["build", "/tmp/none.fitsh", "--no-build"],
            "unknown flag '--no-build' (try --help)",
        ),
        (
            vec!["build", "/tmp/none.fitsh", "--out-dir", "x"],
            "unknown flag '--out-dir' (try --help)",
        ),
        (
            vec!["build", "/tmp/none.fitsh", "--no-artifacts"],
            "unknown flag '--no-artifacts' (try --help)",
        ),
        (
            vec!["build", "/tmp/none.fitsh", "--artifacts"],
            "unknown flag '--artifacts' (try --help)",
        ),
        (
            vec!["verify", "/tmp/none.fitsh", "--code", "c", "--out-dir", "o"],
            "unknown flag '--out-dir' (try --help)",
        ),
    ] {
        let out = std::process::Command::new(exe)
            .args(&args)
            .output()
            .unwrap();
        assert!(!out.status.success(), "accepted removed flag: {args:?}");
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert!(
            stderr.starts_with("fitshc:") && stderr.contains(needle),
            "args {args:?}: {stderr}"
        );
    }
}

/// P1: builds must keep working from a relative cwd and through a symlinked
/// directory (the original regressions: a relative `-T` linker-script path,
/// and dep-info path agreement after canonicalization). The shared cache
/// they used to hit is retired — what must hold now is that repeated runs
/// through differently-spelled paths succeed with identical output.
#[test]
#[ignore = "drives the real rust toolchain"]
fn relative_and_symlinked_cwd_paths_build() {
    let exe = env!("CARGO_BIN_EXE_fitshc");
    let proj = Project::new("paths");
    let kernel = proj.write("hash.rs", &kernel_source(ProfileName::Rv64im));
    assert!(kernel.is_absolute());
    let run = |dir: &std::path::Path, arg: &str| {
        std::process::Command::new(exe)
            .arg("run")
            .arg(arg)
            .arg("--input")
            .arg(format!("0x{}", hex::encode(INPUT)))
            .current_dir(dir)
            .output()
            .unwrap()
    };
    let report = |out: &std::process::Output| {
        format!(
            "stdout={} stderr={}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        )
    };
    let output_line = |out: &std::process::Output| {
        let stdout = String::from_utf8_lossy(&out.stdout);
        let want = format!("output: 0x{}", hex::encode(expected_output()));
        assert!(stdout.contains(&want), "{}", report(out));
    };

    // Relative cwd + relative kernel path.
    let first = run(&proj.dir, "hash.rs");
    assert!(first.status.success(), "{}", report(&first));
    output_line(&first);
    let second = run(&proj.dir, "hash.rs");
    assert!(second.status.success(), "{}", report(&second));
    output_line(&second);

    // Symlinked dir: same kernel spelled through a symlinked cwd.
    #[cfg(unix)]
    {
        let link = proj.dir.join("link-dir");
        std::os::unix::fs::symlink(&proj.dir, &link).unwrap();
        let first = run(&link, "hash.rs");
        assert!(first.status.success(), "{}", report(&first));
        output_line(&first);
        let second = run(&link, "hash.rs");
        assert!(second.status.success(), "{}", report(&second));
        output_line(&second);
    }
}

/// WP1: every build runs in a private throwaway temp dir that is deleted
/// before returning, so nothing leaks into TMPDIR and no cache root is ever
/// created (the retired `cache_root` wiring must stay inert).
#[test]
#[ignore = "drives the real rust toolchain"]
fn rust_run_leaves_no_build_dirs_behind() {
    let exe = env!("CARGO_BIN_EXE_fitshc");
    let proj = Project::new("nocache");
    proj.write("hash.rs", &kernel_source(ProfileName::Rv64im));
    let tmp = proj.dir.join("tmp");
    std::fs::create_dir_all(&tmp).unwrap();
    let cache = proj.dir.join("never-cache");
    let out = std::process::Command::new(exe)
        .arg("run")
        .arg(proj.path("hash.rs"))
        .arg("--input")
        .arg(format!("0x{}", hex::encode(INPUT)))
        .env("TMPDIR", &tmp)
        .env("FITSHC_CACHE", &cache)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "stdout={} stderr={}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    let leftovers: Vec<String> = std::fs::read_dir(&tmp)
        .unwrap()
        .flatten()
        .map(|e| e.file_name().to_string_lossy().to_string())
        .filter(|n| n.starts_with("fitshc-build-k-"))
        .collect();
    assert!(leftovers.is_empty(), "leaked build dirs: {leftovers:?}");
    assert!(
        !cache.exists(),
        "the retired cache root must stay absent: {}",
        cache.display()
    );
}

/// `fitshc image` writes the bytes a `function rv64im = 0x` body stores.
#[test]
#[ignore = "drives the real rust toolchain"]
fn image_writes_admitted_function_body() {
    let exe = env!("CARGO_BIN_EXE_fitshc");
    let proj = Project::new("image-ok");
    proj.write("hash.rs", &kernel_source(ProfileName::Rv64im));
    let out_path = proj.path("hash.hcf1");
    let out = std::process::Command::new(exe)
        .arg("image")
        .arg(proj.path("hash.rs"))
        .arg("-o")
        .arg(&out_path)
        .arg("--hex")
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "stdout={} stderr={}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    let hex_line = String::from_utf8_lossy(&out.stdout);
    let hex_line = hex_line.trim();
    assert!(
        hex_line.starts_with("0x4843463101"),
        "container hex must be HCF1 version 1, got {hex_line:.40}"
    );
    let file = std::fs::read(&out_path).unwrap();
    assert_eq!(file.first().copied(), Some(b'H'));
    assert_eq!(file.get(4).copied(), Some(1), "version byte");
    let func = vm::contract::Func::new("hash")
        .unwrap()
        .rv64im_container_bytes(file.clone())
        .expect("image bytes must pass function rv64im admission");
    let sto = vm::contract::Contract::new().func(func).into_sto();
    assert_eq!(
        sto.userfuncs[0].code_stuff.conf.uint() & CodeType::TYPE_MASK,
        CodeType::RV64IM as u8
    );
    assert_eq!(sto.userfuncs[0].code_stuff.data.to_vec(), file);
}
