//! PLAN T8 — fitsh.toml end-to-end tests through the real `fitshc` binary:
//! upward discovery, `[project] main` sparing the file argument, deploy
//! option priority (positional/CLI > fitsh.toml > defaults), section
//! effects, unknown section/key errors with line numbers, and the rustc
//! toolchain pin gate. The contracts carry no rv64im kernels, so no rust
//! toolchain is driven (except the pin-gate tests, which stop at the
//! `rustc --version` probe).

use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;

const EXE: &str = env!("CARGO_BIN_EXE_fitshc");

const SIMPLE: &str = "pragma fitsh 1.0.0\ncontract Simple {\n    function external ping(x: bytes) -> bytes { return x }\n}\n";

struct Proj {
    dir: PathBuf,
}

impl Proj {
    fn new(tag: &str) -> Proj {
        let dir = std::env::temp_dir().join(format!(
            "fitshc-t8-{}-{}-{}",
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

    fn mkdir(&self, rel: &str) -> PathBuf {
        let d = self.dir.join(rel);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn write(&self, rel: &str, text: &str) -> PathBuf {
        let p = self.dir.join(rel);
        if let Some(parent) = p.parent() {
            std::fs::create_dir_all(parent).unwrap();
        }
        std::fs::write(&p, text).unwrap();
        p
    }

    fn fitshc<I: AsRef<str>>(&self, cwd: &Path, args: &[I]) -> (bool, String, String) {
        let out = Command::new(EXE)
            .args(args.iter().map(|a| a.as_ref()))
            .current_dir(cwd)
            .env("FITSHC_CACHE", self.dir.join("cache"))
            .env_remove("HACASH_STORAGE_FEE_PERIODS")
            .output()
            .expect("run fitshc");
        (
            out.status.success(),
            String::from_utf8_lossy(&out.stdout).to_string(),
            String::from_utf8_lossy(&out.stderr).to_string(),
        )
    }

    fn deploy_json(&self, rel: &str) -> Value {
        let p = self.dir.join(rel);
        let text =
            std::fs::read_to_string(&p).unwrap_or_else(|e| panic!("read {}: {e}", p.display()));
        serde_json::from_str(&text).unwrap()
    }
}

/// No fitsh.toml at all vs an *empty* fitsh.toml: every output byte
/// identical. (BTP WP5 sync: the deploy envelope moved to the `deploy`
/// command's submit.json — the build products are the comparability pin.)
#[test]
fn no_toml_and_empty_toml_produce_identical_default_output() {
    let plain = Proj::new("default-plain");
    plain.write("c.fitsh", SIMPLE);
    let (ok, _, err) = plain.fitshc(&plain.dir, &["build", "c.fitsh"]);
    assert!(ok, "{err}");

    let with_empty = Proj::new("default-empty");
    with_empty.write("fitsh.toml", "# nothing configured\n");
    with_empty.write("c.fitsh", SIMPLE);
    let (ok, _, err) = with_empty.fitshc(&with_empty.dir, &["build", "c.fitsh"]);
    assert!(ok, "{err}");
    // The contract artifact is byte-identical; the build record
    // intentionally differs (it digests the toml when one exists).
    assert_eq!(
        std::fs::read(plain.dir.join("target/release/Simple.code")).unwrap(),
        std::fs::read(with_empty.dir.join("target/release/Simple.code")).unwrap(),
        "empty fitsh.toml must not change any output byte"
    );
}

/// Discovery walks upward: `fitshc build` (no file argument) in a deep
/// subdirectory finds the fitsh.toml above and its `[project] main`.
#[test]
fn project_main_from_ancestor_toml_spares_the_file_argument() {
    let proj = Proj::new("upward");
    proj.write("fitsh.toml", "[project]\nmain = \"c.fitsh\"\n");
    proj.write("c.fitsh", SIMPLE);
    let deep = proj.mkdir("a/b/c");
    let (ok, out, err) = proj.fitshc(&deep, &["build"]);
    assert!(ok, "{err}");
    assert!(out.contains("Generated:"), "{out}");
    assert!(proj.dir.join("target/release/Simple.build.json").is_file());

    // The first fitsh.toml upward wins: a nearer one without [project]
    // shadows the root one.
    proj.write("a/b/fitsh.toml", "[deploy]\nnonce = 3\n");
    let (ok, _, err) = proj.fitshc(&deep, &["build"]);
    assert!(!ok, "the nearer toml without main must shadow the root one");
    assert!(err.contains("missing <file.fitsh>"), "{err}");
}

/// No file argument and no [project] main anywhere → the old error.
#[test]
fn missing_entry_without_main_reports_clearly() {
    let proj = Proj::new("nomain");
    proj.write("fitsh.toml", "[toolchain]\nrustc = \"1.0.0\"\n");
    proj.write("c.fitsh", SIMPLE);
    let (ok, _, err) = proj.fitshc(&proj.dir, &["build"]);
    assert!(!ok);
    assert!(err.contains("missing <file.fitsh>"), "{err}");
    assert!(err.contains("[project] main"), "{err}");
}

/// The [deploy] section applies at the `deploy` command (BTP WP5 sync: the
/// build no longer reads it and no deploy.json exists). An offline pin
/// (protocol_cost) lands verbatim with its basis; the periods-estimate path
/// quotes through [node], so offline it is a directed error.
#[test]
fn deploy_section_fields_apply() {
    let proj = Proj::new("section");
    proj.write(
        "fitsh.toml",
        "[project]\nmain = \"c.fitsh\"\n\
         \n[deploy]\nby = \"1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9\"\nfee = \"2:248\"\nnonce = 7\nprotocol_cost = \"1:244\"\n",
    );
    proj.write("c.fitsh", SIMPLE);
    let (ok, _, err) = proj.fitshc(&proj.dir, &["build"]);
    assert!(ok, "{err}");
    let (ok, out, err) = proj.fitshc(&proj.dir, &["deploy", "--unit", "Simple"]);
    assert!(ok, "{out}{err}");
    let doc = proj.deploy_json("target/release/Simple.submit.json");
    assert_eq!(doc["fee"], "2:248");
    assert_eq!(doc["nonce"], 7);
    assert_eq!(doc["protocol_cost"], "1:244");
    assert_eq!(doc["basis"], "protocol_cost");

    // Without a pinned cost the storage fee quotes via [node] — offline the
    // deploy says so (the old offline estimate law is gone with deploy.json).
    let est = Proj::new("section-est");
    est.write(
        "fitsh.toml",
        "[project]\nmain = \"c.fitsh\"\n\n[deploy]\nby = \"1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9\"\nfee = \"2:248\"\nperiods = 1000\n",
    );
    est.write("c.fitsh", SIMPLE);
    let (ok, _, err) = est.fitshc(&est.dir, &["build"]);
    assert!(ok, "{err}");
    let (ok, _, err) = est.fitshc(&est.dir, &["deploy", "--unit", "Simple"]);
    assert!(!ok, "offline estimate must be a directed error");
    assert!(
        err.contains("needs [node] api") && err.contains("protocol_cost"),
        "{err}"
    );
}

/// BTP WP5 sync: `build` lost the deploy envelope inputs — positional
/// fee/nonce and `--periods` are gone; the [deploy] toml feeds `deploy` only.
#[test]
fn build_takes_no_envelope_inputs_anymore() {
    let proj = Proj::new("prio");
    proj.write(
        "fitsh.toml",
        "[project]\nmain = \"c.fitsh\"\n\n[deploy]\nby = \"1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9\"\nfee = \"2:248\"\nnonce = 7\nprotocol_cost = \"1:244\"\n",
    );
    proj.write("c.fitsh", SIMPLE);

    let (ok, _, err) = proj.fitshc(
        &proj.dir,
        &["build", "c.fitsh", "1:248", "1", "--periods", "10000"],
    );
    assert!(
        !ok,
        "positional fee/nonce and --periods are gone from build: {err}"
    );

    let (ok, _, err) = proj.fitshc(&proj.dir, &["build"]);
    assert!(ok, "{err}");
    let (ok, out, err) = proj.fitshc(&proj.dir, &["deploy", "--unit", "Simple"]);
    assert!(ok, "{out}{err}");
    let doc = proj.deploy_json("target/release/Simple.submit.json");
    assert_eq!(doc["fee"], "2:248");
    assert_eq!(doc["nonce"], 7);
    assert_eq!(doc["protocol_cost"], "1:244");
}

/// Unknown sections and unknown keys are errors carrying the line number.
#[test]
fn unknown_section_and_key_fail_with_line_numbers() {
    let proj = Proj::new("unknown");
    proj.write(
        "fitsh.toml",
        "[project]\nmain = \"c.fitsh\"\n\n[deploys]\nfee = \"1:248\"\n",
    );
    proj.write("c.fitsh", SIMPLE);
    let (ok, _, err) = proj.fitshc(&proj.dir, &["build"]);
    assert!(!ok);
    assert!(err.contains("unknown field"), "{err}");
    assert!(err.contains(":4:"), "line number missing: {err}");
    assert!(err.contains("deploys"), "{err}");

    proj.write(
        "fitsh.toml",
        "[project]\nmain = \"c.fitsh\"\n\n[deploy]\nnonce = 1\nmaks = true\n",
    );
    let (ok, _, err) = proj.fitshc(&proj.dir, &["build"]);
    assert!(!ok);
    assert!(err.contains("unknown field"), "{err}");
    assert!(err.contains(":6:"), "line number missing: {err}");
    assert!(err.contains("maks"), "{err}");

    // A bad value type also carries its line (the old offline periods
    // validation went with the build-time deploy envelope — BTP WP5).
    proj.write(
        "fitsh.toml",
        "[project]\nmain = \"c.fitsh\"\n\n[deploy]\nfee = 3\n",
    );
    let (ok, _, err) = proj.fitshc(&proj.dir, &["build"]);
    assert!(!ok);
    assert!(err.contains("expected a string"), "{err}");
    assert!(err.contains(":5:"), "line number missing: {err}");
}

/// [toolchain] rustc gate. The pinned version is derived from the *local*
/// rustc (never hard-coded): a bumped patch pin plus FITSHC_RUSTC pointing
/// at the real (non-proxy) binary yields the full mismatch message with the
/// required version, the actual version and the install command.
#[test]
fn toolchain_rustc_pin_mismatch_reports_all_three_facts() {
    let local = local_rustc_version();
    let bumped = bump_patch(&local);
    let real_bin = real_rustc_binary(&local);

    let proj = Proj::new("pin");
    proj.write(
        "fitsh.toml",
        &format!("[project]\nmain = \"c.fitsh\"\n\n[toolchain]\nrustc = \"{bumped}\"\n"),
    );
    // The contract must request a kernel so the build reaches the toolchain
    // probe (which fails at `rustc --version` before any compilation).
    proj.write(
        "c.fitsh",
        "pragma fitsh 1.0.0\ncontract Simple {\n    function rv64im hash(data: bytes) -> bytes\n    function external ping(x: bytes) -> bytes { return self::hash(x) }\n}\n",
    );
    // The kernel source only needs to resolve; the probe fails first.
    proj.write(
        "hash.rs",
        "pub fn hash(input: &[u8], out: &mut [u8]) -> usize { 0 }",
    );
    let out = Command::new(EXE)
        .arg("build")
        .current_dir(&proj.dir)
        .env("FITSHC_CACHE", proj.dir.join("cache"))
        .env("FITSHC_RUSTC", &real_bin)
        .output()
        .expect("run fitshc");
    assert!(!out.status.success(), "a bumped pin must fail");
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(err.contains(&format!("requires {bumped}")), "{err}");
    assert!(err.contains(&local), "actual version missing: {err}");
    assert!(
        err.contains(&format!("rustup toolchain install {bumped}")),
        "{err}"
    );
}

/// The exact local pin passes the probe (the build itself would drive the
/// full toolchain, so only the probe path is asserted — through the library
/// test in rustbuild.rs).
#[test]
fn toolchain_rustc_pin_accepts_exact_local_version_format() {
    // A pin that is not major.minor.patch is rejected at parse time with
    // the line number.
    let proj = Proj::new("pin-format");
    proj.write(
        "fitsh.toml",
        "[project]\nmain = \"c.fitsh\"\n\n[toolchain]\nrustc = \"1.85\"\n",
    );
    proj.write("c.fitsh", SIMPLE);
    let (ok, _, err) = proj.fitshc(&proj.dir, &["build"]);
    assert!(!ok);
    assert!(err.contains("major.minor.patch"), "{err}");
    assert!(err.contains(":5:"), "line number missing: {err}");
}

/// A deploy block in the source is rejected and points at fitsh.toml.
#[test]
fn source_deploy_block_is_rejected_pointing_at_fitsh_toml() {
    let proj = Proj::new("srcblock");
    proj.write(
        "c.fitsh",
        "pragma fitsh 1.0.0\ncontract Simple {\n    deploy { nonce: 1 }\n    function external ping(x: bytes) -> bytes { return x }\n}\n",
    );
    let (ok, _, err) = proj.fitshc(&proj.dir, &["build", "c.fitsh"]);
    assert!(!ok);
    assert!(
        err.contains("no longer part of the fitsh language"),
        "{err}"
    );
    assert!(err.contains("fitsh.toml"), "{err}");
    assert!(err.contains("[deploy]"), "{err}");
    assert!(err.contains("c.fitsh:3:"), "{err}");
}

// ============================================================================
// PLAN T8 (H-CLI): [project] main spares the file argument on all six
// commands — build / test / call / gas / fn / show. One battery fixture
// (ammpool shape, scaled down: one plain view function, one debug section
// with account/deploy/test, a [test] state), no kernels → no rust toolchain.
// ============================================================================

/// The battery contract: `quote` for call/gas/fn/show, one debug section
/// for `test`. Release builds strip the debug section.
const MAIN_C: &str = "pragma fitsh 1.0.0\n\
     contract Simple {\n\
     \x20   function quote(n: u64) -> u64 {\n\
     \x20       return n * 3\n\
     \x20   }\n\
     }\n\
     \n\
     debug smoke {\n\
     \x20   account alice = \"alice-pass\"\n\
     \x20   deploy Simple = { by: alice, gas_max: 60 }\n\
     \n\
     \x20   function quote_ok() {\n\
     \x20       assert Simple:quote(100) == 300\n\
     \x20   }\n\
     }\n";

/// FIX WP1: plain battery contract for the new-track entry (no debug
/// section — the fused deploy stem compiles it as a pure contract).
const MAIN_PLAIN_C: &str = "pragma fitsh 1.0.0\n\
     contract Simple {\n\
     \x20   function external quote(n: u64) -> u64 {\n\
     \x20       return n * 3\n\
     \x20   }\n\
     }\n";

/// FIX WP1: the new-track battery entry — `[project] main` points at a
/// *.test.fitsh; the contract lives in the sibling `c.fitsh` (the fused
/// deploy stem form). Root = `main.<tx>()` submission + receipt assert;
/// value assertions live in the template body (call-body law).
const MAIN_TEST_FITSH: &str = "pragma fitsh 1.0.0\n\
     \n\
     debug smoke {\n\
     \x20   lib main = 255\n\
     \x20   lib test = 254\n\
     \x20   account alice = \"alice-pass\"\n\
     \x20   deploy Simple = { src: \"c\", by: alice, gas_max: 60 }\n\
     \n\
     \x20   function tx_quote_ok() {\n\
     \x20       var v = Simple.quote(100)\n\
     \x20       assert v == 300\n\
     \x20   }\n\
     \n\
     \x20   function root_quote_ok() {\n\
     \x20       var r = main.tx_quote_ok()\n\
     \x20       assert r[\"ok\"]\n\
     \x20   }\n\
     }\n";

const MAIN_STATE: &str = "{\n\
     \x20 \"height\": 100000,\n\
     \x20 \"author\": \"1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9\",\n\
     \x20 \"balances\": {\n\
     \x20   \"alice\": { \"hac\": \"100:248\" },\n\
     \x20   \"caller\": { \"hac\": \"10:248\" }\n\
     \x20 },\n\
     \x20 \"storage\": {}\n\
     }\n";

/// The battery project: fitsh.toml with [project] main + [test] state.
fn main_proj(tag: &str) -> Proj {
    let p = Proj::new(tag);
    p.write(
        "fitsh.toml",
        "[project]\nmain = \"c.fitsh\"\n\n[test]\nstate = \"state.json\"\n",
    );
    p.write("c.fitsh", MAIN_C);
    p.write("state.json", MAIN_STATE);
    p
}

#[test]
fn no_file_arg_build_uses_project_main() {
    let p = main_proj("m-build");
    let deep = p.mkdir("a/b");
    let (ok, out, err) = p.fitshc(&deep, &["build"]);
    assert!(ok, "{err}");
    assert!(out.contains("Generated:"), "{out}");
    assert!(p.dir.join("target/release/Simple.build.json").is_file());
}

#[test]
fn no_file_arg_test_uses_project_main() {
    // FIX WP1: `fitshc test` runs *.test.fitsh entries only; [project] main
    // discovery still spares the file argument when the main is one.
    // (Selector filtering is WP3 F3.1 — not exercised here.)
    let p = Proj::new("m-test");
    p.write(
        "fitsh.toml",
        "[project]\nmain = \"c.test.fitsh\"\n\n[test]\nstate = \"state.json\"\n",
    );
    p.write("c.fitsh", MAIN_PLAIN_C);
    p.write("c.test.fitsh", MAIN_TEST_FITSH);
    p.write("state.json", MAIN_STATE);
    // First run blesses the lock next to [project] main; the plain run then
    // passes without any file argument.
    let (ok, out, err) = p.fitshc(&p.dir, &["test", "--bless"]);
    assert!(ok, "{err}");
    assert!(out.contains("smoke::root_quote_ok ... ok"), "{out}");
    assert!(out.contains("1 passed, 0 failed"), "{out}");
    assert!(
        p.dir.join("c.test.fitsh.lock").is_file(),
        "lock sits next to main"
    );
    let (ok, out, err) = p.fitshc(&p.dir, &["test"]);
    assert!(ok, "{err}");
    assert!(out.contains("1 passed, 0 failed"), "{out}");

    // A plain .fitsh main never resolves for `test` (the retirement error
    // needs an explicit file argument) — the guidance names the gap.
    let q = Proj::new("m-test-oldtrack");
    q.write("fitsh.toml", "[project]\nmain = \"c.fitsh\"\n");
    q.write("c.fitsh", MAIN_C);
    let (ok, _, err) = q.fitshc(&q.dir, &["test"]);
    assert!(!ok, "expected the guidance error");
    assert!(err.contains("missing <file.test.fitsh>"), "{err}");
    // An explicit non-test file still gets the directed retirement error.
    let (ok, _, err) = q.fitshc(&q.dir, &["test", "c.fitsh"]);
    assert!(!ok, "expected the retirement error");
    assert!(err.contains("old step-DSL track retired"), "{err}");
}

#[test]
fn no_file_arg_call_uses_project_main() {
    let p = main_proj("m-call");
    // Upward discovery from a deep subdirectory: the first positional is
    // the function name, the entry comes from [project] main.
    let deep = p.mkdir("a/b");
    let (ok, out, err) = p.fitshc(
        &deep,
        &["call", "quote", "--args", "100", "--gas-max", "99"],
    );
    assert!(ok, "{err}");
    assert!(out.contains("return 300"), "{out}");
    assert!(out.contains("gas: compute"), "{out}");
}

#[test]
fn no_file_arg_gas_uses_project_main() {
    let p = main_proj("m-gas");
    let (ok, out, err) = p.fitshc(
        &p.dir,
        &["gas", "quote", "--args", "100", "--gas-max", "99"],
    );
    assert!(ok, "{err}");
    assert!(out.contains("gas: compute"), "{out}");
    assert!(out.contains("(total"), "{out}");
}

#[test]
fn no_file_arg_fn_uses_project_main() {
    let p = main_proj("m-fn");
    // `fn quote`: the bare word is the function name of [project] main.
    let (ok, out, err) = p.fitshc(&p.dir, &["fn", "quote", "--stats"]);
    assert!(ok, "{err}");
    assert!(out.contains("function quote(n: u64) -> u64"), "{out}");
    assert!(out.contains("selector:"), "{out}");
    // `fn --all` without any positional at all views the entry.
    let (ok, out, err) = p.fitshc(&p.dir, &["fn", "--all", "--json"]);
    assert!(ok, "{err}");
    assert!(out.contains("\"contract\": \"Simple\""), "{out}");
}

#[test]
fn no_file_arg_show_uses_project_main() {
    let p = main_proj("m-show");
    let (ok, out, err) = p.fitshc(&p.dir, &["show"]);
    assert!(ok, "{err}");
    assert!(out.contains("== quote =="), "{out}");
    // A bare word with a main available names a function of the entry.
    let (ok, out, err) = p.fitshc(&p.dir, &["show", "quote", "--as", "lang"]);
    assert!(ok, "{err}");
    assert!(out.contains("== quote =="), "{out}");
}

/// Without a fitsh.toml (or with one that has no [project] main) the
/// no-file-argument forms report the entry guidance instead of misreading
/// the first positional.
#[test]
fn no_file_arg_without_main_reports_guidance() {
    // No fitsh.toml at all.
    let p = Proj::new("m-nomain-plain");
    p.write("c.fitsh", MAIN_C);
    for (args, needle) in [
        (vec!["build"], "missing <file.fitsh>"),
        (
            vec!["test"],
            "missing <file.test.fitsh> (or a pack directory)",
        ),
        (vec!["call", "quote"], "usage: fitshc call|gas"),
        (vec!["gas", "quote"], "usage: fitshc call|gas"),
        (vec!["fn", "quote"], "expects a .fitsh or .fi source"),
        (vec!["show"], "missing <file> for `show`"),
    ] {
        let (ok, _, err) = p.fitshc(&p.dir, &args);
        assert!(!ok, "expected failure for {args:?}");
        assert!(err.contains(needle), "{args:?}: {err}");
    }

    // A fitsh.toml without [project] main: same guidance, toml consulted.
    let q = Proj::new("m-nomain-toml");
    q.write("fitsh.toml", "[toolchain]\nrustc = \"1.0.0\"\n");
    q.write("c.fitsh", MAIN_C);
    for (args, needle) in [
        (vec!["build"], "missing <file.fitsh> and no [project] main"),
        (vec!["test"], "missing <file.test.fitsh>"),
        (vec!["fn", "--all"], "missing <file.fitsh|file.fi> for `fn`"),
        (vec!["show"], "missing <file> for `show`"),
        // A bare word with no main keeps the old positional reading.
        (vec!["call", "quote"], "usage: fitshc call|gas"),
        (vec!["fn", "quote"], "expects a .fitsh or .fi source"),
    ] {
        let (ok, _, err) = q.fitshc(&q.dir, &args);
        assert!(!ok, "expected failure for {args:?}");
        assert!(err.contains(needle), "{args:?}: {err}");
    }
}

// ---------- helpers ----------

fn local_rustc_version() -> String {
    let out = Command::new("rustc")
        .arg("--version")
        .output()
        .expect("rustc --version");
    let line = String::from_utf8_lossy(&out.stdout).trim().to_string();
    line.split_whitespace()
        .nth(1)
        .unwrap_or_else(|| panic!("no version in {line:?}"))
        .to_string()
}

fn bump_patch(v: &str) -> String {
    let mut parts: Vec<String> = v.split('.').map(str::to_string).collect();
    let patch = parts[2].parse::<u32>().unwrap();
    parts[2] = (patch + 1).to_string();
    parts.join(".")
}

/// The real rustc binary behind the rustup proxy, so RUSTUP_TOOLCHAIN does
/// not reroute it (that is what makes the mismatch observable). Skips the
/// caller when rustup is absent.
fn real_rustc_binary(local: &str) -> PathBuf {
    let out = Command::new("rustup")
        .args(["which", "--toolchain", local, "rustc"])
        .output()
        .expect("rustup which");
    if !out.status.success() {
        panic!("rustup which --toolchain {local} rustc failed");
    }
    PathBuf::from(String::from_utf8_lossy(&out.stdout).trim())
}
