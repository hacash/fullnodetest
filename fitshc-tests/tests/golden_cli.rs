//! G2 batch-2 golden CLI gate (`IA-PROGRESS/A5-golden-gap.md` §5 batch 2):
//! one integration suite that drives the REAL binary
//! (`env!("CARGO_BIN_EXE_fitshc")`) across every subcommand surface the
//! golden pack does not cover otherwise.
//!
//! Covers (A5 IDs in brackets):
//!   - `verify` positive/negative branches [IA-GOLD-15]
//!   - the 21 directed-error flags, table-driven [IA-GOLD-17]
//!   - `deploy --debug` half + error branches [IA-GOLD-18]
//!   - `unlock` end-to-end incl. `<address>.lockscript.json` [IA-GOLD-19]
//!   - `call` / `gas` [IA-GOLD-20]
//!   - `gas-report` [IA-GOLD-21]
//!   - `fn` / `show` / `fmt` full-view smoke + fmt invariants [IA-GOLD-22]
//!   - `image` / `run` / `pack` on a rust kernel [IA-GOLD-23]
//!   - test-track CLI: `--json` [IA-GOLD-03], selectors [IA-GOLD-04],
//!     `--junit` [IA-GOLD-05], guard flags [IA-GOLD-06] (T9 D4: the
//!     `--dump-on-fail` half of IA-GOLD-06 is retired with the flag),
//!     `--bless --prune` + corrupt lock [IA-GOLD-07], `--verbose`/`--help`/
//!     exit codes [IA-GOLD-08], assert/require rewrite flags [IA-GOLD-09],
//!     multi-file dir rendering [IA-GOLD-12]
//!   - `--body` / `--addr` CLI forms + header-check fixtures [IA-GOLD-14]
//!
//! Everything is self-contained: fixtures live in self-deleting /tmp
//! scratch dirs (or are copied there from `tests/golden`, which is never
//! written), so the suite produces zero lock-file / golden-target drift.
//!
//! Deviations from the A5 drafts are recorded in
//! `docs.loc/IA-PROGRESS/G2-golden-b2.md` (marked IA-GOLD-xx-deviation /
//! IA-GOLD-xx-BUG); where a draft expectation contradicted observed
//! behavior, the assertion pins the OBSERVED behavior and cites the ID.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::Value;

fn golden() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/golden")
}

/// Self-deleting temp dir (no tempfile dev-dependency).
struct Scratch(PathBuf);

impl Scratch {
    fn new(tag: &str) -> Scratch {
        let base = std::env::temp_dir().join(format!(
            "fitshc-golden-cli-{tag}-{}-{}",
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

    /// Copy a file from the golden pack (read-only source).
    fn copy_from_golden(&self, rel: &str) -> PathBuf {
        let src = golden().join(rel);
        let dst = self.0.join(rel);
        if let Some(parent) = dst.parent() {
            fs::create_dir_all(parent).expect("create parent");
        }
        fs::copy(&src, &dst).unwrap_or_else(|e| panic!("copy {}: {e}", src.display()));
        dst
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn run_in(dir: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_fitshc"))
        .current_dir(dir)
        .args(args)
        .output()
        .expect("spawn the fitshc binary")
}

fn stdout_of(out: &Output) -> String {
    String::from_utf8_lossy(&out.stdout).into_owned()
}

fn stderr_of(out: &Output) -> String {
    String::from_utf8_lossy(&out.stderr).into_owned()
}

fn assert_err_exit(out: &Output, ctx: &str) -> String {
    assert!(
        !out.status.success(),
        "{ctx}: expected exit 1, got success; stdout: {}",
        stdout_of(out)
    );
    let err = stderr_of(out);
    assert!(
        err.starts_with("fitshc: "),
        "{ctx}: stderr must carry the uniform `fitshc: ` prefix: {err}"
    );
    err
}

/// A green run must exit 0 (the T1 exit law, asserted explicitly once).
#[test]
fn green_and_red_runs_carry_the_t1_exit_codes() {
    // Green: the committed lock matches the committed sources.
    let out = run_in(
        &golden(),
        &["test", "contract.test.fitsh", "--state", "state.json"],
    );
    assert!(
        out.status.success(),
        "green run must exit 0: {}{}",
        stdout_of(&out),
        stderr_of(&out)
    );

    // Red: a fresh scratch with a failing root exits 1.
    let scr = Scratch::new("exit-codes");
    fs::write(
        scr.path().join("state.json"),
        r#"{
    "height": 100000,
    "author": "1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9",
    "balances": { "alice": { "hac": "100:248" } },
    "storage": {}
}"#,
    )
    .expect("state");
    fs::write(
        scr.path().join("red.test.fitsh"),
        r#"pragma fitsh 1.0.0
debug red {
    account alice = "exit-alice"

    function fails() {
        require 1, false
    }
}
"#,
    )
    .expect("fixture");
    let out = run_in(
        scr.path(),
        &["test", "red.test.fitsh", "--state", "state.json"],
    );
    assert_eq!(out.status.code(), Some(1), "red run exits 1");
    let stdout = stdout_of(&out);
    assert!(stdout.contains("red::fails ... FAILED"), "{stdout}");
    assert!(stdout.contains("1 failed"), "{stdout}");
}

// ---------------------------------------------------------------------------
// IA-GOLD-17 — the directed-error flag table (20 rows; golden T7 C11: the
// retired-flag rows now assert the generic unknown-flag error — no rename /
// removal hints anymore). `--no-cache` left the retired set at B1
// (84ae5017): it is a real flag again, pinned by
// `no_cache_flag_forces_a_private_rebuild_into_a_scratch_target` below.
// ---------------------------------------------------------------------------

#[test]
fn directed_flag_errors() {
    // (args, expected stderr fragment). Every fragment is the literal from
    // `CommonArgs::parse` / the dispatch in `bin/fitshc.rs` / `cmd_pack` /
    // `inspect.rs`; each error fires before any artifact is written.
    let golden_dir = golden();
    let cases: &[(&[&str], &str)] = &[
        // Golden T7 C11 — retired build flags carry no hint anymore: each
        // falls to its subcommand's generic unknown-flag error.
        (
            &["build", "App.fitsh", "--fee", "1"],
            "unknown flag '--fee' (try --help)",
        ),
        (
            &["build", "App.fitsh", "--nonce", "1"],
            "unknown flag '--nonce' (try --help)",
        ),
        (
            &["build", "App.fitsh", "--cap", "9"],
            "unknown flag '--cap' (try --help)",
        ),
        (
            &["build", "App.fitsh", "--artifacts"],
            "unknown flag '--artifacts' (try --help)",
        ),
        (
            &["build", "App.fitsh", "--out-dir", "x"],
            "unknown flag '--out-dir' (try --help)",
        ),
        (
            &["build", "App.fitsh", "--no-build"],
            "unknown flag '--no-build' (try --help)",
        ),
        (
            &["build", "App.fitsh", "--assert-lines"],
            "unknown flag '--assert-lines' (try --help)",
        ),
        (
            &["build", "App.fitsh", "--hash"],
            "hash ecalls are not admitted in v1",
        ),
        // subcommand-scoped flags
        (
            &["verify", "App.fitsh", "-o", "x"],
            "-o is not valid for `verify`; pass --code <file>",
        ),
        (
            &["pack", "kernel.elf", "--strict"],
            "--strict is not valid for `pack` (it compiles nothing)",
        ),
        (
            &["image", "kernel.rs", "--in", "9"],
            "--in is not valid for `image`; set `// fitshc: input_max` in the .rs",
        ),
        (
            &["fn", "App.fitsh", "ping", "--offsets"],
            "--offsets applies to `show --as hex`",
        ),
        (
            &["show", "App.fitsh", "--map"],
            "--map is a flag of `fitshc fn`; `show` uses `--as map`",
        ),
        // argument-shape errors
        (
            &["build", "App.fitsh", "--unit"],
            "missing value for --unit",
        ),
        (
            &["build", "App.fitsh", "Client.fitsh"],
            "unexpected argument 'Client.fitsh'",
        ),
        (&["bogus"], "unknown command 'bogus' (try --help)"),
        // T9 D6: the retired sync-upstream subcommand answers the generic
        // unknown-command error (it fires at dispatch, before any work).
        (
            &["sync-upstream", "all"],
            "unknown command 'sync-upstream' (try --help)",
        ),
        (
            &["App.fitsh"],
            "use `fitshc build App.fitsh` (the bare-file form is gone)",
        ),
        (
            &["test", "--bless", "--locked", "contract.test.fitsh"],
            "--bless and --locked are mutually exclusive",
        ),
        (
            &["test", "--prune", "contract.test.fitsh"],
            "--prune only applies to --bless",
        ),
        // (the selector-grammar case is asserted separately below: its
        // file-level error line precedes the `fitshc: ` summary, so the
        // `fitshc: `-prefix check does not apply to it)
    ];
    for (args, fragment) in cases {
        let out = run_in(&golden_dir, args);
        let err = assert_err_exit(&out, &format!("case {args:?}"));
        assert!(
            err.contains(fragment),
            "case {args:?}: stderr missing {fragment:?}:\n{err}"
        );
    }

    // Selector grammar: a bare word is an explicit file-level error, never
    // a silent full run.
    let out = run_in(
        &golden_dir,
        &[
            "test",
            "contract.test.fitsh",
            "--state",
            "state.json",
            "ping_ok",
        ],
    );
    assert_eq!(out.status.code(), Some(1), "a bad selector fails the run");
    let err = stderr_of(&out);
    assert!(err.contains("selector 'ping_ok' is not supported"), "{err}");
    assert!(
        err.contains("fitshc: 1 of 1 test file(s) failed: contract.test.fitsh"),
        "{err}"
    );
}

// B1 (fullnode 84ae5017): `--no-cache` is a real flag again — it forces the
// private rebuild path: with a WARM shared kernel cache the rv64im kernels
// still rebuild from source (no ` [cache]` marker) and the shared cache
// stays byte-untouched. Red line (aud-ftfix ruling 1): the build lands in a
// scratch `--target`; sources are read (read-only) from the golden pack and
// the committed golden artifact tree stays byte-identical — its
// semantic-flags block would drift, and touching committed golden artifacts
// is a bless-grade change forbidden this round.
#[test]
fn no_cache_flag_forces_a_private_rebuild_into_a_scratch_target() {
    let scr = Scratch::new("no-cache");
    let cache = scr.path().join("cache");
    let target_of = |tag: &str| {
        let p = scr.path().join(tag);
        p.to_str().unwrap().to_string()
    };
    let cache_entries = || {
        let mut names: Vec<String> = fs::read_dir(&cache)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    };
    let run = |args: &[&str]| {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_fitshc"));
        cmd.current_dir(golden())
            .args(args)
            .env("FITSHC_CACHE", &cache);
        cmd.output().expect("spawn the fitshc binary")
    };
    // The committed build fixture must survive both runs byte-for-byte.
    let fixture_rel = "target/release/App.build.json";
    let fixture_before = fs::read(golden().join(fixture_rel)).expect("committed fixture");

    // Seed: one plain (cache-on) build. Cold cache → every kernel rebuilds
    // from source (no ` [cache]` marker) and lands in the shared cache.
    let out = run(&["build", "Calc.fitsh", "--target", &target_of("t1")]);
    assert!(out.status.success(), "{}", stderr_of(&out));
    let seed_stdout = stdout_of(&out);
    assert!(
        !seed_stdout.contains(" [cache]"),
        "a cold-cache build must not claim cache hits: {seed_stdout}"
    );
    let seeded = cache_entries();
    assert!(
        seeded.iter().any(|n| n.starts_with("k-")),
        "the seed build must populate the shared kernel cache: {seeded:?}"
    );

    // The law: `--no-cache` on the WARM cache rebuilds privately — no
    // ` [cache]` marker, no shared-cache writes — into the scratch target.
    let out = run(&[
        "build",
        "Calc.fitsh",
        "--no-cache",
        "--target",
        &target_of("t2"),
    ]);
    assert!(out.status.success(), "{}", stderr_of(&out));
    let stdout = stdout_of(&out);
    assert!(!stdout.contains(" [cache]"), "{stdout}");
    assert!(
        stdout.contains("Calc kernel 'double': built from calc/double.rs"),
        "the kernel must rebuild from source: {stdout}"
    );
    assert_eq!(cache_entries(), seeded, "the shared cache stays untouched");
    // Same bytes from both paths (the cache must never change outcomes).
    let code = |tag: &str| fs::read(scr.path().join(tag).join("release/Calc.code")).unwrap();
    assert_eq!(code("t1"), code("t2"), "cache and private builds agree");
    // Red line: the committed golden artifact tree is untouched.
    assert_eq!(
        fs::read(golden().join(fixture_rel)).unwrap(),
        fixture_before,
        "{fixture_rel} must stay byte-identical (bless-grade surface)"
    );
}

// ---------------------------------------------------------------------------
// IA-GOLD-15 — verify command surface
// ---------------------------------------------------------------------------

#[test]
fn verify_positive_paths_and_missing_file() {
    // Contract unit: default --code = <target>/release/<unit>.code (the
    // committed artifact set is the verify baseline).
    let out = run_in(&golden(), &["verify", "App.fitsh"]);
    assert!(out.status.success(), "{}", stderr_of(&out));
    assert!(stdout_of(&out).contains("Verified:"), "{}", stdout_of(&out));

    // Lockscript unit: the `.lockscript` default branch.
    let out = run_in(&golden(), &["verify", "MultiAddrCtrl.fitsh"]);
    assert!(out.status.success(), "{}", stderr_of(&out));
    let stdout = stdout_of(&out);
    assert!(stdout.contains("Verified:"), "{stdout}");
    assert!(
        stdout.contains("MultiAddrCtrl.lockscript"),
        "the lockscript default must be named:\n{stdout}"
    );

    // No file + no [project] main above the cwd: directed error.
    let scr = Scratch::new("verify-nofile");
    let out = run_in(scr.path(), &["verify"]);
    let err = assert_err_exit(&out, "verify without a file");
    assert!(err.contains("verify requires a <file.fitsh>"), "{err}");
}

/// Self-contained verify pack (App + deps copied from golden) used to walk
/// the mismatch / toolchain-note branches without touching golden files.
struct VerifyPack(Scratch);

impl VerifyPack {
    fn new(tag: &str) -> VerifyPack {
        let scr = Scratch::new(tag);
        for rel in ["App.fitsh", "BaseVault.fitsh", "plus_one.fi"] {
            scr.copy_from_golden(rel);
        }
        for rel in ["libs/LibMath.fitsh", "inc/bump.fitsh"] {
            scr.copy_from_golden(rel);
        }
        fs::write(
            scr.path().join("fitsh.toml"),
            format!(
                "[project]\nmain = \"App.fitsh\"\n\n[addr]\nLibMath = \"d6xDeezwCY8JnoVtLDME15NJFKCM3deja\"\nBaseVault = \"ZYrR5xoGyXhaqt7y2fCUkeqNRRjBBUZiV\"\n\n[src]\nLibMath = \"libs/LibMath.fitsh\"\n"
            ),
        )
        .expect("toml");
        VerifyPack(scr)
    }

    fn path(&self) -> &Path {
        self.0.path()
    }
}

#[test]
fn verify_mismatch_names_the_first_differing_section() {
    let vp = VerifyPack::new("verify-mismatch");
    let dir = vp.path();

    // Baseline build into the pack-local target.
    let out = run_in(dir, &["build", "--target", "t"]);
    assert!(out.status.success(), "{}", stderr_of(&out));

    // An appended byte breaks the ContractSto envelope: the .code no longer
    // decodes (the mismatch branch's degenerate shape).
    let code = dir.join("t/release/App.code");
    let mut bytes = fs::read(&code).expect("read the built .code");
    bytes.push(0xFF);
    fs::write(&code, &bytes).expect("append byte");
    let out = run_in(dir, &["verify", "App.fitsh", "--target", "t"]);
    assert_eq!(out.status.code(), Some(1), "a mismatched .code exits 1");
    let stdout = stdout_of(&out);
    assert!(stdout.contains("Mismatch:"), "{stdout}");
    assert!(stdout.contains("does not decode as a contract"), "{stdout}");

    // Rebuild the baseline, then change the SOURCE (inline bump body): the
    // recompile diverges and the first differing section is NAMED.
    let out = run_in(dir, &["build", "--target", "t"]);
    assert!(out.status.success(), "{}", stderr_of(&out));
    let bump = dir.join("inc/bump.fitsh");
    let src = fs::read_to_string(&bump).expect("read bump");
    fs::write(&bump, src.replace("return x + 1", "return x + 2")).expect("edit bump");
    let out = run_in(dir, &["verify", "App.fitsh", "--target", "t"]);
    assert_eq!(out.status.code(), Some(1), "a real divergence exits 1");
    let stdout = stdout_of(&out);
    assert!(stdout.contains("Mismatch:"), "{stdout}");
    assert!(
        stdout.contains("function 'ping' (sign a73aabb1) differs"),
        "the first differing section is named via the source maps:\n{stdout}"
    );
}

#[test]
fn verify_reports_toolchain_drift_as_a_note_bytes_still_decide() {
    let vp = VerifyPack::new("verify-note");
    let dir = vp.path();
    let out = run_in(dir, &["build", "--target", "t"]);
    assert!(out.status.success(), "{}", stderr_of(&out));

    // Tamper with the recorded fitshc version in build.json.
    let build_json = dir.join("t/release/App.build.json");
    let text = fs::read_to_string(&build_json).expect("read build.json");
    let patched = text.replace(
        &format!("\"fitshc\": \"{}\"", env!("CARGO_PKG_VERSION")),
        "\"fitshc\": \"9.9.9-fake\"",
    );
    assert_ne!(text, patched, "build.json must record the fitshc version");
    fs::write(&build_json, patched).expect("patch build.json");

    // Bytes identical -> exit 0, but the drift is surfaced as a Note.
    let out = run_in(dir, &["verify", "App.fitsh", "--target", "t"]);
    assert!(out.status.success(), "{}", stderr_of(&out));
    let stdout = stdout_of(&out);
    assert!(
        stdout.contains("Note: t/release/App.build.json records fitshc 9.9.9-fake; this fitshc is"),
        "{stdout}"
    );
    assert!(stdout.contains("comparing bytes anyway"), "{stdout}");
    assert!(stdout.contains("Verified:"), "{stdout}");
}

// ---------------------------------------------------------------------------
// IA-GOLD-03 — test --json green document shape
// ---------------------------------------------------------------------------

#[test]
fn test_json_green_document_shape() {
    let out = run_in(
        &golden(),
        &[
            "test",
            "contract.test.fitsh",
            "--state",
            "state.json",
            "--json",
        ],
    );
    assert!(out.status.success(), "{}", stderr_of(&out));
    let doc: Value = serde_json::from_str(&stdout_of(&out)).expect("stdout is one JSON document");
    let files = doc["files"].as_array().expect("files array");
    assert_eq!(files.len(), 1, "one file entry");
    let file = &files[0];
    assert_eq!(file["file"], json_str("contract.test.fitsh"));
    assert_eq!(file["error"], Value::Null);
    assert_eq!(file["lock_mismatch"], serde_json::json!(0));
    // The passed count equals the root count of THIS run (batch-1 additions
    // to the entry must not silently break the gate).
    let roots = file["roots"].as_array().expect("roots array");
    assert!(!roots.is_empty(), "the entry has roots");
    assert_eq!(file["passed"], serde_json::json!(roots.len()));
    assert_eq!(file["failed"], serde_json::json!(0));
    for root in roots {
        assert_eq!(root["ok"], serde_json::json!(true), "{root}");
        assert_eq!(root["failure"], json_str(""));
    }
    let ids: Vec<&str> = roots.iter().map(|r| r["id"].as_str().unwrap()).collect();
    assert!(
        ids.contains(&"Contract::ping_ok"),
        "root ids pin the entry's own roots: {ids:?}"
    );
    // Green-run shape: the conditional keys are absent at both levels.
    assert!(file.get("lock").is_none(), "no lock key on a plain run");
    assert!(file.get("not_blessed").is_none(), "no not_blessed key");
    assert!(doc.get("lock").is_none(), "no top-level lock key");
    assert!(doc.get("not_blessed").is_none(), "no top-level not_blessed");
    assert_eq!(doc["passed"], file["passed"]);
    assert_eq!(doc["failed"], serde_json::json!(0));
    assert_eq!(doc["errors"], serde_json::json!(0));
}

fn json_str(s: &str) -> Value {
    serde_json::json!(s)
}

// ---------------------------------------------------------------------------
// IA-GOLD-04 — selectors CLI surface
// ---------------------------------------------------------------------------

#[test]
fn test_selectors_run_exactly_the_named_roots() {
    // Single selector.
    let out = run_in(
        &golden(),
        &[
            "test",
            "contract.test.fitsh",
            "--state",
            "state.json",
            "Contract::ping_ok",
        ],
    );
    assert!(out.status.success(), "{}", stderr_of(&out));
    let stdout = stdout_of(&out);
    assert!(stdout.contains("Contract::ping_ok ... ok"), "{stdout}");
    assert!(stdout.contains("1 passed"), "{stdout}");

    // List selector.
    let out = run_in(
        &golden(),
        &[
            "test",
            "contract.test.fitsh",
            "--state",
            "state.json",
            "[Contract::ping_ok, Contract::inherit_parent]",
        ],
    );
    assert!(out.status.success(), "{}", stderr_of(&out));
    let stdout = stdout_of(&out);
    assert!(stdout.contains("Contract::ping_ok ... ok"), "{stdout}");
    assert!(
        stdout.contains("Contract::inherit_parent ... ok"),
        "{stdout}"
    );
    assert!(stdout.contains("2 passed"), "{stdout}");
    assert!(!stdout.contains("3 passed"), "exactly two roots: {stdout}");
}

// ---------------------------------------------------------------------------
// IA-GOLD-05 — --junit
// ---------------------------------------------------------------------------

#[test]
fn test_junit_writes_one_document_for_the_run() {
    let scr = Scratch::new("junit");
    // The root count comes from the same entry's --json run so the gate
    // survives root additions.
    let out = run_in(
        &golden(),
        &[
            "test",
            "harness.test.fitsh",
            "--state",
            "state.json",
            "--json",
        ],
    );
    assert!(out.status.success(), "{}", stderr_of(&out));
    let doc: Value = serde_json::from_str(&stdout_of(&out)).expect("json document");
    let roots = doc["files"][0]["roots"].as_array().expect("roots");
    let expected_cases = roots.len();

    let xml_path = scr.path().join("r.xml");
    let out = run_in(
        &golden(),
        &[
            "test",
            "harness.test.fitsh",
            "--state",
            "state.json",
            "--junit",
            xml_path.to_str().unwrap(),
        ],
    );
    assert!(out.status.success(), "{}", stderr_of(&out));
    let xml = fs::read_to_string(&xml_path).expect("junit file written");
    assert!(xml.starts_with("<?xml"), "{xml}");
    assert!(xml.contains("<testsuites name=\"fitshc\""), "{xml}");
    assert!(
        xml.contains("<testsuite name=\"harness.test.fitsh\""),
        "{xml}"
    );
    let cases = xml.matches("<testcase ").count();
    assert_eq!(cases, expected_cases, "one <testcase> per root");
    assert!(
        !xml.contains("<failure"),
        "a green run has no failures: {xml}"
    );
    assert!(!xml.contains("<error"), "a green run has no errors: {xml}");
}

// ---------------------------------------------------------------------------
// IA-GOLD-06 — guard flags (T9 D4: the `--dump-on-fail` half of this ID is
// retired together with the flag; the retired form is asserted to fall into
// the generic unknown-flag directed error below)
// ---------------------------------------------------------------------------

/// Green + red fixture (locked_not_blessed.rs shape).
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
    .expect("state");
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
    .expect("fixture");
}

/// T9 D4: `--dump-on-fail` is retired — the flag now falls into the test
/// subcommand's generic unknown-flag directed error (the guard flags above
/// stay; the writer tools/fail_dump.rs is gone with it).
#[test]
fn test_retired_dump_on_fail_is_an_unknown_flag() {
    let scr = Scratch::new("dump-retired");
    write_pick_fixture(scr.path(), "test.advance(2)");
    let out = run_in(
        scr.path(),
        &[
            "test",
            "pick.test.fitsh",
            "--state",
            "state.json",
            "--dump-on-fail",
            "dump",
        ],
    );
    assert_eq!(
        out.status.code(),
        Some(1),
        "the retired flag is a directed error: {}{}",
        stdout_of(&out),
        stderr_of(&out)
    );
    let stderr = stderr_of(&out);
    assert!(
        stderr.contains("unknown flag '--dump-on-fail' for `fitshc test`"),
        "{stderr}"
    );
}

#[test]
fn test_guard_flags_fault_without_truncation() {
    let scr = Scratch::new("guards");
    fs::write(
        scr.path().join("state.json"),
        r#"{
    "height": 100000,
    "author": "1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9",
    "balances": { "alice": { "hac": "100:248" } },
    "storage": {}
}"#,
    )
    .expect("state");
    fs::write(
        scr.path().join("guard.test.fitsh"),
        r#"pragma fitsh 1.0.0
debug guard {
    lib main = 255
    lib test = 254
    account alice = "guard-alice"

    function sender() {
        test.message(0x0102030405)
    }
}
"#,
    )
    .expect("fixture");

    // Default cap (255): green (bless so the plain run below has a lock).
    let out = run_in(
        scr.path(),
        &[
            "test",
            "guard.test.fitsh",
            "--state",
            "state.json",
            "--bless",
        ],
    );
    assert!(out.status.success(), "{}", stdout_of(&out));

    // --message-max 4 with a 5-byte message: the root faults (guard, not
    // truncation) — the CLI twin of
    // `dispatch_cap_and_message_cap_fault_not_truncate`.
    let out = run_in(
        scr.path(),
        &[
            "test",
            "guard.test.fitsh",
            "--state",
            "state.json",
            "--message-max",
            "4",
        ],
    );
    assert_eq!(out.status.code(), Some(1), "the capped root fails");
    let stdout = stdout_of(&out);
    assert!(
        stdout.contains("test.message size 5 exceeds the cap 4 (guard, not truncation)"),
        "{stdout}"
    );

    // --sandbox-gas 1: the orchestration budget exhausts.
    let out = run_in(
        scr.path(),
        &[
            "test",
            "guard.test.fitsh",
            "--state",
            "state.json",
            "--sandbox-gas",
            "1",
        ],
    );
    assert_eq!(out.status.code(), Some(1), "the starved root fails");
    let stdout = stdout_of(&out);
    assert!(
        stdout.contains("sandbox budget exhausted (guard: 1)"),
        "{stdout}"
    );
}

// ---------------------------------------------------------------------------
// IA-GOLD-07 — --bless merge/--prune whole-write + corrupt lock
// ---------------------------------------------------------------------------

#[test]
fn test_bless_merge_prune_and_corrupt_lock() {
    let scr = Scratch::new("bless-prune");
    write_pick_fixture(scr.path(), "require 1, false");
    let lock = |scr: &Scratch| scr.path().join("pick.test.fitsh.lock");
    let count_entries = |scr: &Scratch| {
        fs::read_to_string(lock(scr))
            .expect("lock exists")
            .lines()
            .filter(|l| l.starts_with('['))
            .count()
    };

    // 1. Bless with a failed root: the failed entry is withheld and counted.
    let out = run_in(
        scr.path(),
        &[
            "test",
            "pick.test.fitsh",
            "--state",
            "state.json",
            "--bless",
        ],
    );
    assert_eq!(
        out.status.code(),
        Some(1),
        "a bless with a failure stays red"
    );
    let stdout = stdout_of(&out);
    assert!(stdout.contains(", 1 not blessed"), "{stdout}");
    assert_eq!(count_entries(&scr), 1, "only the green root blessed");

    // 2. Fix the root: the full-run bless writes both roots.
    write_pick_fixture(scr.path(), "test.advance(2)");
    let out = run_in(
        scr.path(),
        &[
            "test",
            "pick.test.fitsh",
            "--state",
            "state.json",
            "--bless",
        ],
    );
    assert!(out.status.success(), "{}", stdout_of(&out));
    assert_eq!(count_entries(&scr), 2, "the fixed root joined the lock");

    // 3. Break the root again: a full-run bless is whole-write MINUS failed
    //    roots — the failed root's OLD entry survives (`, 1 not blessed`),
    //    but there is no selector-scoped merge of entries absent from this
    //
    write_pick_fixture(scr.path(), "require 1, false");
    let out = run_in(
        scr.path(),
        &[
            "test",
            "pick.test.fitsh",
            "--state",
            "state.json",
            "--bless",
        ],
    );
    assert_eq!(out.status.code(), Some(1), "the re-broken root stays red");
    let stdout = stdout_of(&out);
    assert!(stdout.contains(", 1 not blessed"), "{stdout}");
    assert_eq!(
        count_entries(&scr),
        2,
        "the failed root's old entry survives the plain bless"
    );

    // 4. --bless --prune: whole-write — the failed root's old entry is
    //    dropped, the lock holds exactly this run (minus nothing here).
    let out = run_in(
        scr.path(),
        &[
            "test",
            "pick.test.fitsh",
            "--state",
            "state.json",
            "--bless",
            "--prune",
        ],
    );
    assert_eq!(out.status.code(), Some(1), "prune with a failure stays red");
    assert_eq!(count_entries(&scr), 1, "prune dropped the failed old entry");
    let text = fs::read_to_string(lock(&scr)).expect("lock");
    assert!(text.contains("[pick::green]"), "{text}");
    assert!(!text.contains("[pick::red]"), "{text}");

    // 5. A corrupt lock fails the whole bless as a file-level error.
    fs::write(lock(&scr), "garbage not a lock\n").expect("corrupt lock");
    let out = run_in(
        scr.path(),
        &[
            "test",
            "pick.test.fitsh",
            "--state",
            "state.json",
            "--bless",
        ],
    );
    assert_eq!(out.status.code(), Some(1), "a corrupt lock fails the run");
    let stderr = stderr_of(&out);
    assert!(
        stderr.contains("lock file: first line must be '# fitshc test lock v2'"),
        "{stderr}"
    );
}

// ---------------------------------------------------------------------------
// IA-GOLD-08 — --help / --verbose
// ---------------------------------------------------------------------------

#[test]
fn test_help_prints_the_selector_law() {
    let out = run_in(&golden(), &["test", "--help"]);
    assert!(out.status.success(), "{}", stderr_of(&out));
    let stdout = stdout_of(&out);
    assert!(stdout.contains("SELECTORS:"), "{stdout}");
    assert!(stdout.contains("section::root"), "{stdout}");
    assert!(stdout.contains("never a silent full run"), "{stdout}");
}

#[test]
fn test_verbose_prints_live_hook_lines() {
    let scr = Scratch::new("verbose");
    write_pick_fixture(scr.path(), "test.advance(2)");
    // Bless once so the plain/verbose runs compare against a lock (a
    // lockless run exits 1 on the missing lock, noise this test doesn't
    // need).
    let out = run_in(
        scr.path(),
        &[
            "test",
            "pick.test.fitsh",
            "--state",
            "state.json",
            "--bless",
        ],
    );
    assert!(out.status.success(), "{}", stderr_of(&out));

    // Plain run: no live lines.
    let out = run_in(
        scr.path(),
        &["test", "pick.test.fitsh", "--state", "state.json"],
    );
    assert!(out.status.success(), "{}", stderr_of(&out));
    let plain = stdout_of(&out);
    assert!(!plain.contains("[ext]"), "plain runs stay quiet: {plain}");

    // --verbose: the hook envelope prints live.
    let out = run_in(
        scr.path(),
        &[
            "test",
            "pick.test.fitsh",
            "--state",
            "state.json",
            "--verbose",
        ],
    );
    assert!(out.status.success(), "{}", stderr_of(&out));
    let verbose = stdout_of(&out);
    assert!(
        verbose.contains("[ext] #1 test.advance(2) => nil"),
        "{verbose}"
    );
}

// ---------------------------------------------------------------------------
// IA-GOLD-09 — assert/require rewrite CLI branches
// ---------------------------------------------------------------------------

/// A contract whose `require` and `assert` both fail, driven by main-calls,
/// with the receipt text surfaced through a `debug log(..)` (verbose live).
fn write_rewrite_fixture(dir: &Path) {
    fs::write(
        dir.join("state.json"),
        r#"{
    "height": 100000,
    "author": "1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9",
    "balances": { "alice": { "hac": "100:248" } },
    "storage": {}
}"#,
    )
    .expect("state");
    fs::write(
        dir.join("rewrite.test.fitsh"),
        r#"pragma fitsh 1.0.0

contract Sink {
    function external hit() {
        require 7, 1 == 2
    }

    function external blow() {
        assert 1 == 2
    }
}

debug rewrite {
    lib main = 255
    lib test = 254
    account alice = "sink-alice"

    deploy Sink = { by: alice }

    function tx_hit() {
        Sink.hit()
    }

    function tx_blow() {
        Sink.blow()
    }

    function main_hit() {
        test.by(alice)
        test.gas(99)
        var r = main.tx_hit()
        assert !r["ok"]
        debug log("r", r["error"])
    }

    function main_blow() {
        test.by(alice)
        test.gas(99)
        var r = main.tx_blow()
        assert !r["ok"]
        debug log("r", r["error"])
    }
}
"#,
    )
    .expect("fixture");
}

#[test]
fn test_assert_require_rewrite_flags_change_the_receipts() {
    let scr = Scratch::new("rewrite");
    write_rewrite_fixture(scr.path());

    // Default (debug flavor -> assert-as-require-line): both contract-side
    // failures carry the require-line receipt (source line + error value).
    // (`[ext]` live lines ride stdout, the `[testrt] reverted:` notes ride
    // stderr — assert against the combined streams.)
    let out = run_in(
        scr.path(),
        &[
            "test",
            "rewrite.test.fitsh",
            "--state",
            "state.json",
            "--verbose",
            "--bless",
        ],
    );
    assert!(
        out.status.success(),
        "{}{}",
        stdout_of(&out),
        stderr_of(&out)
    );
    let streams = format!("{}{}", stdout_of(&out), stderr_of(&out));
    assert!(
        streams.contains("[testrt] reverted: require failed: 7u8"),
        "require keeps its error value:\n{streams}"
    );
    assert!(
        streams.contains("[testrt] reverted: require failed: 9u8"),
        "the assert at Sink line 9 is rewritten to a require-line receipt:\n{streams}"
    );

    // --no-assert-as-require-line: the contract ASSERT loses its require-line
    // rewrite (plain return), while the contract REQUIRE keeps its own
    // receipt — the two rewrite flags are mirrors over the contract domain
    // (asserts get require-line receipts; requires get stripped by
    // --require-as-assert). The receipt text is lock content (`revert = …`),
    // so the flag flip mismatches the lock from the bless above.
    let out = run_in(
        scr.path(),
        &[
            "test",
            "rewrite.test.fitsh",
            "--state",
            "state.json",
            "--verbose",
            "--no-assert-as-require-line",
        ],
    );
    assert_eq!(
        out.status.code(),
        Some(1),
        "the flag flip changes the receipts, so the blessed lock mismatches"
    );
    let streams = format!("{}{}", stdout_of(&out), stderr_of(&out));
    assert!(
        streams.contains("[testrt] reverted: require failed: 7u8"),
        "the contract require keeps its error value:\n{streams}"
    );
    assert!(
        streams.contains("[testrt] reverted: VM return failed: nil"),
        "the contract assert degrades to a plain return:\n{streams}"
    );
    assert!(streams.contains("1 lock mismatch"), "{streams}");

    // The CLI law: on the debug default the two rewrites exclude each other.
    let out = run_in(
        scr.path(),
        &[
            "test",
            "rewrite.test.fitsh",
            "--state",
            "state.json",
            "--require-as-assert",
        ],
    );
    let err = assert_err_exit(&out, "--require-as-assert on the debug default");
    assert!(
        err.contains("--assert-as-require-line and --require-as-assert are mutually exclusive"),
        "{err}"
    );

    // Explicitly disabling the assert rewrite admits --require-as-assert,
    // which ALSO strips the contract require's receipt — both failures
    // degrade to plain returns now.
    let out = run_in(
        scr.path(),
        &[
            "test",
            "rewrite.test.fitsh",
            "--state",
            "state.json",
            "--verbose",
            "--no-assert-as-require-line",
            "--require-as-assert",
        ],
    );
    assert_eq!(out.status.code(), Some(1), "the lock still mismatches");
    let streams = format!("{}{}", stdout_of(&out), stderr_of(&out));
    assert_eq!(
        streams
            .matches("[testrt] reverted: VM return failed: nil")
            .count(),
        2,
        "both failures degrade to plain returns:\n{streams}"
    );
    // (the lock-mismatch detail legitimately quotes the OLD receipt as the
    // `- revert = …` side; only the live receipt must be free of it)
    assert!(
        !streams.contains("[testrt] reverted: require failed:"),
        "{streams}"
    );
}

// ---------------------------------------------------------------------------
// IA-GOLD-12 — multi-file dir rendering
// ---------------------------------------------------------------------------

#[test]
fn test_dir_form_renders_per_file_headers_and_json_splits_streams() {
    // The expected shape derives from the entry's own --json document (the
    // plain run must agree with it file by file), so entries growing roots
    // (G1: contract 8 -> 12) or new entries joining `[test] files` cannot
    // silently break this gate.
    let out = run_in(&golden(), &["test", ".", "--state", "state.json", "--json"]);
    assert!(out.status.success(), "{}", stderr_of(&out));
    let stderr = stderr_of(&out);
    let doc: Value = serde_json::from_str(&stdout_of(&out)).expect("stdout is one JSON document");
    let files = doc["files"].as_array().expect("files");
    assert!(!files.is_empty(), "the pack resolves [test] files");
    assert_eq!(doc["failed"], serde_json::json!(0));
    assert_eq!(doc["errors"], serde_json::json!(0));

    // JSON totals are the sum of the per-file counts, each file's passed
    // equals its root count.
    let mut expected_summaries: Vec<usize> = Vec::new();
    for f in files {
        let roots = f["roots"].as_array().expect("roots").len();
        assert_eq!(f["passed"], serde_json::json!(roots), "{f}");
        expected_summaries.push(roots);
    }
    let total: usize = expected_summaries.iter().sum();
    assert_eq!(doc["passed"], serde_json::json!(total));
    assert_eq!(
        stderr.matches("======== ").count(),
        files.len(),
        "the file headers ride stderr under --json: {stderr}"
    );

    // Plain: one `======== <file> ========` header per file on stdout and a
    // `--- N passed` summary per file (A5 draft expected a single grand
    // `--- N passed` summary — the actual renderer is per-file;
    // IA-GOLD-12-deviation). The multiset of per-file passed counts must
    // equal the --json document's.
    let out = run_in(&golden(), &["test", ".", "--state", "state.json"]);
    assert!(out.status.success(), "{}", stderr_of(&out));
    let stdout = stdout_of(&out);
    let headers = stdout.matches("======== ").count();
    assert_eq!(headers, files.len(), "one header per [test] file: {stdout}");
    let mut plain_summaries: Vec<usize> = Vec::new();
    for line in stdout.lines() {
        if let Some(rest) = line.strip_prefix("--- ") {
            let n: usize = rest
                .split_whitespace()
                .next()
                .and_then(|n| n.parse().ok())
                .unwrap_or_else(|| panic!("summary line '{line}' in {stdout}"));
            plain_summaries.push(n);
        }
    }
    plain_summaries.sort_unstable();
    expected_summaries.sort_unstable();
    assert_eq!(
        plain_summaries, expected_summaries,
        "plain summaries must match the --json per-file counts:\n{stdout}"
    );
}

// ---------------------------------------------------------------------------
// IA-GOLD-14 — --body / --addr CLI forms + header-check fixtures
// ---------------------------------------------------------------------------

#[test]
fn build_body_override_matches_the_sibling_form_byte_for_byte() {
    let scr = Scratch::new("body");
    for rel in ["App.fitsh", "BaseVault.fitsh", "plus_one.fi"] {
        scr.copy_from_golden(rel);
    }
    for rel in ["libs/LibMath.fitsh", "inc/bump.fitsh"] {
        scr.copy_from_golden(rel);
    }
    fs::write(
        scr.path().join("fitsh.toml"),
        "[project]\nmain = \"App.fitsh\"\n\n[addr]\nLibMath = \"d6xDeezwCY8JnoVtLDME15NJFKCM3deja\"\nBaseVault = \"ZYrR5xoGyXhaqt7y2fCUkeqNRRjBBUZiV\"\n\n[src]\nLibMath = \"libs/LibMath.fitsh\"\n",
    )
    .expect("toml");

    // Baseline: the sibling plus_one.fi form.
    let out = run_in(scr.path(), &["build", "--target", "t-sibling"]);
    assert!(out.status.success(), "{}", stderr_of(&out));
    let sibling_code =
        fs::read(scr.path().join("t-sibling/release/App.code")).expect("sibling .code");

    // Move the body into bodies/extra.fi and reach it via --body (the CLI
    // wins over the absent sibling; the .code must not change).
    fs::create_dir_all(scr.path().join("bodies")).expect("bodies dir");
    fs::rename(
        scr.path().join("plus_one.fi"),
        scr.path().join("bodies/extra.fi"),
    )
    .expect("move body file");
    let out = run_in(
        scr.path(),
        &[
            "build",
            "--target",
            "t-body",
            "--body",
            "plus_one=bodies/extra.fi",
        ],
    );
    assert!(out.status.success(), "{}", stderr_of(&out));
    let body_code = fs::read(scr.path().join("t-body/release/App.code")).expect("body .code");
    assert_eq!(
        sibling_code, body_code,
        "--body plus_one=bodies/extra.fi compiles to the sibling bytes"
    );

    // Neither sibling nor override: the build fails listing the searched path.
    let out = run_in(scr.path(), &["build", "--target", "t-none"]);
    let err = assert_err_exit(&out, "build without any body file");
    assert!(
        err.contains("no body file found for function 'plus_one'"),
        "{err}"
    );
    assert!(err.contains("plus_one.fi"), "{err}");
}

#[test]
fn build_addr_cli_override_is_a_toml_equivalent_or_a_directed_error() {
    // Same address as the toml [addr]: byte-identical .code to the
    // committed artifact.
    let scr = Scratch::new("addr");
    let out = run_in(
        &golden(),
        &[
            "build",
            "App.fitsh",
            "--addr",
            "LibMath=d6xDeezwCY8JnoVtLDME15NJFKCM3deja",
            "--target",
            scr.path().to_str().unwrap(),
        ],
    );
    assert!(out.status.success(), "{}", stderr_of(&out));
    let committed = fs::read(golden().join("target/release/App.code")).expect("committed");
    let rebuilt = fs::read(scr.path().join("release/App.code")).expect("rebuilt");
    assert_eq!(committed, rebuilt, "--addr with the toml value is a no-op");

    // A non-CONTRACT address is a directed error.
    let scr2 = Scratch::new("addr-bad");
    let out = run_in(
        &golden(),
        &[
            "build",
            "App.fitsh",
            "--addr",
            "LibMath=1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9",
            "--target",
            scr2.path().to_str().unwrap(),
        ],
    );
    let err = assert_err_exit(&out, "--addr with a user address");
    assert!(
        err.contains(
            "--addr LibMath: address 1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9 must be CONTRACT type"
        ),
        "{err}"
    );
}

#[test]
fn header_check_mismatch_optin_and_header_path() {
    let scr = Scratch::new("header");
    fs::write(
        scr.path().join("P.fitsh"),
        r#"pragma fitsh 1.0.0

contract P {
    function external av(x: u64) -> u64 { return x }
}
"#,
    )
    .expect("header");
    fs::write(
        scr.path().join("C.fitsh"),
        r#"pragma fitsh 1.0.0

contract C {
    inherit [P]

    function external go() -> u64 {
        return super.av()
    }
}
"#,
    )
    .expect("entry");
    fs::write(
        scr.path().join("fitsh.toml"),
        "[project]\nmain = \"C.fitsh\"\n\n[addr]\nP = \"d6xDeezwCY8JnoVtLDME15NJFKCM3deja\"\n",
    )
    .expect("toml");

    // Golden T7 C2: the feature is opt-in — the default build does NOT
    // check and succeeds.
    let out = run_in(scr.path(), &["build", "--target", "t0"]);
    assert!(out.status.success(), "{}", stderr_of(&out));
    assert!(scr.path().join("t0/release/C.code").is_file());

    // --header-check arms the checks: the signature mismatch (argument
    // count against the header) is a directed error.
    let out = run_in(scr.path(), &["build", "--target", "t1", "--header-check"]);
    let err = assert_err_exit(&out, "header mismatch");
    assert!(
        err.contains(
            "function 'av' on parent contract 'P' declares 1 parameter(s) but is called with 0"
        ),
        "{err}"
    );

    // --header-path: a header outside the pack directory is found there (the
    // same mismatch fires, proving the path was consulted).
    fs::create_dir_all(scr.path().join("hdir")).expect("hdir");
    fs::rename(scr.path().join("P.fitsh"), scr.path().join("hdir/P.fitsh")).expect("move header");
    let out = run_in(
        scr.path(),
        &[
            "build",
            "--target",
            "t3",
            "--header-check",
            "--header-path",
            "hdir",
        ],
    );
    let err = assert_err_exit(&out, "header-path hit");
    assert!(
        err.contains("function 'av' on parent contract 'P' declares 1 parameter(s)"),
        "{err}"
    );

    // And with the call fixed the header-path build goes green.
    let entry = scr.path().join("C.fitsh");
    let src = fs::read_to_string(&entry).expect("entry");
    fs::write(
        &entry,
        src.replace("return super.av()", "return super.av(5)"),
    )
    .expect("fix call");
    let out = run_in(
        scr.path(),
        &[
            "build",
            "--target",
            "t4",
            "--header-check",
            "--header-path",
            "hdir",
        ],
    );
    assert!(out.status.success(), "{}", stderr_of(&out));
}

// ---------------------------------------------------------------------------
// IA-GOLD-18 — deploy --debug half + branch pins
// ---------------------------------------------------------------------------

#[test]
fn deploy_debug_half_writes_debug_flavored_submit() {
    let scr = Scratch::new("deploy");
    let target = scr.path().join("tgt");
    let target_s = target.to_str().unwrap();

    let out = run_in(&golden(), &["build", "--all", "--target", target_s]);
    assert!(out.status.success(), "{}", stderr_of(&out));
    let out = run_in(
        &golden(),
        &["deploy", "--unit", "App", "--target", target_s],
    );
    assert!(out.status.success(), "{}", stderr_of(&out));
    let stdout = stdout_of(&out);
    assert!(stdout.contains("Deploy App:"), "{stdout}");
    assert!(stdout.contains("basis protocol_cost"), "{stdout}");
    let submit: Value = serde_json::from_str(
        &fs::read_to_string(target.join("release/App.submit.json")).expect("submit"),
    )
    .expect("submit json");
    assert_eq!(submit["flavor"], json_str("release"));
    assert_eq!(submit["basis"], json_str("protocol_cost"));
    assert_eq!(submit["by"], json_str("1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9"));
    assert!(target.join("release/App.tx").is_file(), "the .tx lands");

    // The debug half: same flow with --debug.
    let out = run_in(
        &golden(),
        &["build", "--all", "--debug", "--target", target_s],
    );
    assert!(out.status.success(), "{}", stderr_of(&out));
    let out = run_in(
        &golden(),
        &["deploy", "--unit", "App", "--debug", "--target", target_s],
    );
    assert!(out.status.success(), "{}", stderr_of(&out));
    let submit: Value = serde_json::from_str(
        &fs::read_to_string(target.join("debug/App.submit.json")).expect("debug submit"),
    )
    .expect("submit json");
    assert_eq!(submit["flavor"], json_str("debug"));
    assert!(target.join("debug/App.tx").is_file(), "the debug .tx lands");

    // --by CLI overrides the toml [deploy] by.
    let out = run_in(
        &golden(),
        &[
            "deploy",
            "--unit",
            "Client",
            "--by",
            "34DNooty2W53WUyCLWSfiVfvtYHdLyVJeg",
            "--target",
            target_s,
        ],
    );
    assert!(out.status.success(), "{}", stderr_of(&out));
    let submit: Value = serde_json::from_str(
        &fs::read_to_string(target.join("release/Client.submit.json")).expect("client submit"),
    )
    .expect("submit json");
    assert_eq!(
        submit["by"],
        json_str("34DNooty2W53WUyCLWSfiVfvtYHdLyVJeg"),
        "the CLI --by wins over the toml"
    );
}

#[test]
fn deploy_error_branches_are_directed() {
    // No protocol_cost and no [node] api.
    let scr = Scratch::new("deploy-err");
    fs::write(
        scr.path().join("Solo.fitsh"),
        "pragma fitsh 1.0.0\n\ncontract Solo {\n    function external ping(a: u64) -> u64 { return a }\n}\n",
    )
    .expect("solo");
    fs::write(
        scr.path().join("fitsh.toml"),
        "[project]\nmain = \"Solo.fitsh\"\n",
    )
    .expect("toml");
    let out = run_in(scr.path(), &["build", "--target", "t"]);
    assert!(out.status.success(), "{}", stderr_of(&out));
    let out = run_in(scr.path(), &["deploy", "--target", "t"]);
    let err = assert_err_exit(&out, "deploy without pricing");
    assert!(
        err.contains("deploy needs [node] api to quote a storage fee, or [deploy] protocol_cost"),
        "{err}"
    );

    // [deploy] periods alongside protocol_cost prints the ignored warning.
    fs::write(
        scr.path().join("fitsh.toml"),
        "[project]\nmain = \"Solo.fitsh\"\n\n[deploy]\nby = \"1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9\"\nprotocol_cost = \"1:248\"\nperiods = 3\n",
    )
    .expect("toml");
    let out = run_in(scr.path(), &["deploy", "--target", "t"]);
    assert!(out.status.success(), "{}", stderr_of(&out));
    let stdout = stdout_of(&out);
    assert!(
        stdout.contains("Warning: [deploy] periods is ignored because protocol_cost is set"),
        "{stdout}"
    );

    // Malformed construct_argv: directed toml error.
    fs::write(
        scr.path().join("fitsh.toml"),
        "[project]\nmain = \"Solo.fitsh\"\n\n[deploy]\nby = \"1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9\"\nprotocol_cost = \"1:248\"\nconstruct_argv = \"zz12\"\n",
    )
    .expect("toml");
    let out = run_in(scr.path(), &["deploy", "--target", "t"]);
    let err = assert_err_exit(&out, "construct_argv not 0x");
    assert!(err.contains("construct_argv must be 0x-prefixed"), "{err}");

    // Two .code units and no --unit / no toml main: the ambiguity error.
    let amb = Scratch::new("deploy-amb");
    fs::write(amb.path().join("fitsh.toml"), "").expect("empty toml");
    fs::create_dir_all(amb.path().join("target/release")).expect("flavor dir");
    for unit in ["App", "Client"] {
        fs::copy(
            golden().join(format!("target/release/{unit}.code")),
            amb.path().join(format!("target/release/{unit}.code")),
        )
        .expect("copy .code");
    }
    let out = run_in(amb.path(), &["deploy"]);
    let err = assert_err_exit(&out, "deploy ambiguity");
    assert!(err.contains("pass --unit Name ("), "{err}");
    assert!(err.contains("App, Client"), "{err}");
}

// ---------------------------------------------------------------------------
// IA-GOLD-19 — unlock CLI end-to-end
// ---------------------------------------------------------------------------

/// Copy the committed lockscript artifacts (release or debug flavor) into a
/// scratch `<flavor>/` directory used as `--target` — the unlock products
/// never touch the golden tree.
fn unlock_scratch(tag: &str, flavor: &str) -> (Scratch, PathBuf) {
    let scr = Scratch::new(tag);
    let flavor_dir = scr.path().join(flavor);
    fs::create_dir_all(&flavor_dir).expect("flavor dir");
    let files = if flavor == "debug" {
        [
            "MultiAddrCtrl.lockscript",
            "MultiAddrCtrl.lockscript.json",
            "3PBJ6TxGzAzDVpLzP6XHzXa4a6DqFVr7Am.lockscript.json",
        ]
    } else {
        [
            "MultiAddrCtrl.lockscript",
            "MultiAddrCtrl.lockscript.json",
            "36BZwVaSxc4WoH4r59Bd5c6EB5Ri2wbu5a.lockscript.json",
        ]
    };
    for f in files {
        let src = golden().join(format!("target/{flavor}/{f}"));
        fs::copy(&src, flavor_dir.join(f))
            .unwrap_or_else(|e| panic!("copy {}: {e}", src.display()));
    }
    (scr, flavor_dir)
}

fn read_unlock_json(flavor_dir: &Path, unit: &str) -> Value {
    serde_json::from_str(
        &fs::read_to_string(flavor_dir.join(format!("{unit}.unlock.json")))
            .expect("unlock.json written"),
    )
    .expect("unlock json")
}

#[test]
fn unlock_cli_assembles_the_full_chain() {
    let by = "1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9";
    let to = "1EuGe2GU8tDKnHLNfBsgyffx66buK7PP6g";

    // 1. Happy path by leaf NAME + --hac payment.
    let (scr, flavor_dir) = unlock_scratch("unlock", "release");
    let target = scr.path().to_str().unwrap();
    let out = run_in(
        scr.path(),
        &[
            "unlock",
            "--unit",
            "MultiAddrCtrl",
            "--leaf",
            "two_of_three",
            "--by",
            by,
            "--hac",
            &format!("to={to},amount=1:248"),
            "--target",
            target,
        ],
    );
    assert!(out.status.success(), "{}", stderr_of(&out));
    let stdout = stdout_of(&out);
    assert!(
        stdout.contains(
            "Unlock MultiAddrCtrl leaf two_of_three: script 36BZwVaSxc4WoH4r59Bd5c6EB5Ri2wbu5a"
        ),
        "{stdout}"
    );
    let doc = read_unlock_json(&flavor_dir, "MultiAddrCtrl");
    assert_eq!(doc["unit"], json_str("MultiAddrCtrl"));
    assert_eq!(doc["leaf"], json_str("two_of_three"));
    assert_eq!(doc["leaf_index"], serde_json::json!(1));
    assert_eq!(
        doc["address"],
        json_str("36BZwVaSxc4WoH4r59Bd5c6EB5Ri2wbu5a")
    );
    // U9 amount_lit: fee entries render in the unit face ("1hac").
    assert_eq!(doc["fee"], json_str("1hac"));
    assert_eq!(doc["gas_max"], serde_json::json!(8));
    assert_eq!(doc["flavor"], json_str("release"));
    assert!(doc["tx"].as_str().expect("tx hex").len() > 0);
    assert!(
        flavor_dir.join("MultiAddrCtrl.two_of_three.tx").is_file(),
        "the leaf .tx lands"
    );

    // 2. Leaf by INDEX (0 = single_a).
    let out = run_in(
        scr.path(),
        &[
            "unlock",
            "--unit",
            "MultiAddrCtrl",
            "--leaf",
            "0",
            "--by",
            by,
            "--target",
            target,
        ],
    );
    assert!(out.status.success(), "{}", stderr_of(&out));
    assert_eq!(
        read_unlock_json(&flavor_dir, "MultiAddrCtrl")["leaf"],
        json_str("single_a")
    );

    // 3. --address <script addr>: the `<address>.lockscript.json` archive
    //    locates the manifest; the unit name must match it.
    let out = run_in(
        scr.path(),
        &[
            "unlock",
            "--address",
            "36BZwVaSxc4WoH4r59Bd5c6EB5Ri2wbu5a",
            "--unit",
            "MultiAddrCtrl",
            "--leaf",
            "recover",
            "--by",
            by,
            "--target",
            target,
        ],
    );
    assert!(out.status.success(), "{}", stderr_of(&out));
    assert_eq!(
        read_unlock_json(&flavor_dir, "MultiAddrCtrl")["leaf"],
        json_str("recover")
    );

    // 4. --sign: the signer rides with fee; duplicates are a directed error.
    let out = run_in(
        scr.path(),
        &[
            "unlock",
            "--unit",
            "MultiAddrCtrl",
            "--leaf",
            "single_a",
            "--by",
            by,
            "--sign",
            by,
            "--target",
            target,
        ],
    );
    assert!(out.status.success(), "{}", stderr_of(&out));
    let doc = read_unlock_json(&flavor_dir, "MultiAddrCtrl");
    let signers = doc["signers"].as_array().expect("signers array");
    assert_eq!(signers.len(), 1, "{doc}");
    assert_eq!(signers[0]["address"], json_str(by));
    assert!(signers[0]["hash"].is_string(), "{doc}");
    assert_eq!(signers[0]["with_fee"], serde_json::json!(true));
    let out = run_in(
        scr.path(),
        &[
            "unlock",
            "--unit",
            "MultiAddrCtrl",
            "--leaf",
            "single_a",
            "--by",
            by,
            "--sign",
            by,
            "--sign",
            by,
            "--target",
            target,
        ],
    );
    let err = assert_err_exit(&out, "duplicate signer");
    assert!(err.contains("is listed twice"), "{err}");

    // 5. --sat.
    let out = run_in(
        scr.path(),
        &[
            "unlock",
            "--unit",
            "MultiAddrCtrl",
            "--leaf",
            "small_sat",
            "--by",
            by,
            "--sat",
            &format!("to={to},amount=500"),
            "--target",
            target,
        ],
    );
    assert!(out.status.success(), "{}", stderr_of(&out));

    // 6. --asset (amount is a plain integer serial-quantified asset).
    let out = run_in(
        scr.path(),
        &[
            "unlock",
            "--unit",
            "MultiAddrCtrl",
            "--leaf",
            "recover",
            "--by",
            by,
            "--asset",
            &format!("to={to},serial=36,amount=1"),
            "--target",
            target,
        ],
    );
    assert!(out.status.success(), "{}", stderr_of(&out));
    // (A5 draft used amount=1:248 — the actual grammar takes an integer;
    // recorded as IA-GOLD-19-deviation.)
    let out = run_in(
        scr.path(),
        &[
            "unlock",
            "--unit",
            "MultiAddrCtrl",
            "--leaf",
            "recover",
            "--by",
            by,
            "--asset",
            &format!("to={to},serial=36,amount=1:248"),
            "--target",
            target,
        ],
    );
    let err = assert_err_exit(&out, "asset amount grammar");
    assert!(err.contains("asset amount must be an integer"), "{err}");

    // 7. --diamond.
    let out = run_in(
        scr.path(),
        &[
            "unlock",
            "--unit",
            "MultiAddrCtrl",
            "--leaf",
            "single_a",
            "--by",
            by,
            "--diamond",
            &format!("to={to},names=WTYUIA"),
            "--target",
            target,
        ],
    );
    assert!(out.status.success(), "{}", stderr_of(&out));

    // 8. --witness.
    let out = run_in(
        scr.path(),
        &[
            "unlock",
            "--unit",
            "MultiAddrCtrl",
            "--leaf",
            "two_of_three",
            "--by",
            by,
            "--witness",
            "0x0102",
            "--target",
            target,
        ],
    );
    assert!(out.status.success(), "{}", stderr_of(&out));

    // Negative leaves: `anyone` is debug-only (stripped from the release
    // manifest), and a never-declared name is directed too.
    for leaf in ["anyone", "nope"] {
        let out = run_in(
            scr.path(),
            &[
                "unlock",
                "--unit",
                "MultiAddrCtrl",
                "--leaf",
                leaf,
                "--by",
                by,
                "--target",
                target,
            ],
        );
        let err = assert_err_exit(&out, &format!("leaf {leaf}"));
        assert!(
            err.contains(&format!("leaf '{leaf}' not found in")),
            "{err}"
        );
    }
}

#[test]
fn unlock_reads_toml_keys_and_the_debug_anyone_leaf() {
    let by = "1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9";

    // [unlock] leaf/unit/by/fee replace the CLI flags.
    let (scr, flavor_dir) = unlock_scratch("unlock-toml", "release");
    let target = scr.path().to_str().unwrap();
    fs::write(
        scr.path().join("fitsh.toml"),
        &format!("[unlock]\nunit = \"MultiAddrCtrl\"\nleaf = \"recover\"\nby = \"{by}\"\nfee = \"2:248\"\n"),
    )
    .expect("toml");
    let out = run_in(scr.path(), &["unlock", "--target", target]);
    assert!(out.status.success(), "{}", stderr_of(&out));
    let doc = read_unlock_json(&flavor_dir, "MultiAddrCtrl");
    assert_eq!(doc["leaf"], json_str("recover"));
    assert_eq!(doc["fee"], json_str("2:248"));

    // Debug half: the `anyone` leaf only exists in the debug manifest.
    let (scr, flavor_dir) = unlock_scratch("unlock-debug", "debug");
    let target = scr.path().to_str().unwrap();
    let out = run_in(
        scr.path(),
        &[
            "unlock",
            "--unit",
            "MultiAddrCtrl",
            "--leaf",
            "anyone",
            "--by",
            by,
            "--debug",
            "--target",
            target,
        ],
    );
    assert!(out.status.success(), "{}", stderr_of(&out));
    let doc = read_unlock_json(&flavor_dir, "MultiAddrCtrl");
    assert_eq!(doc["leaf"], json_str("anyone"));
    assert_eq!(doc["flavor"], json_str("debug"));
    assert_eq!(
        doc["address"],
        json_str("3PBJ6TxGzAzDVpLzP6XHzXa4a6DqFVr7Am")
    );
}

// ---------------------------------------------------------------------------
// IA-GOLD-20 — call / gas
// ---------------------------------------------------------------------------

/// `call` resolves state.json balance NAMES through the section's account
/// declarations, so the fixture carries a debug section registering `alice`
/// (the A5 draft's bare `call App.fitsh ping --state state.json` cannot
/// resolve the golden state.json — IA-GOLD-20-deviation).
fn write_call_pack(dir: &Path) {
    fs::write(
        dir.join("CallApp.fitsh"),
        r#"pragma fitsh 1.0.0

contract CallApp {
    function external ping(n: u64) -> u64 { return n + 7 }
    function external hit() { require 7, 1 == 2 }
}

debug CallFix {
    account alice = "call-alice"

    deploy CallApp = { by: alice }

    function tx_ping(n: u64) {
        CallApp.ping(n)
    }
}
"#,
    )
    .expect("fixture");
    fs::write(
        dir.join("state.json"),
        r#"{
    "height": 100000,
    "author": "1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9",
    "balances": { "alice": { "hac": "100:248" } },
    "storage": {}
}"#,
    )
    .expect("state");
    fs::write(
        dir.join("fitsh.toml"),
        "[project]\nmain = \"CallApp.fitsh\"\n",
    )
    .expect("toml");
}

#[test]
fn call_and_gas_drive_the_local_chain() {
    let scr = Scratch::new("call");
    write_call_pack(scr.path());

    // call: the fitshc.return topic prints `return <value>` + the gas line.
    let out = run_in(
        scr.path(),
        &[
            "call",
            "CallApp.fitsh",
            "ping",
            "--args",
            "5",
            "--state",
            "state.json",
        ],
    );
    assert!(out.status.success(), "{}", stderr_of(&out));
    let stdout = stdout_of(&out);
    assert!(stdout.contains("return 12"), "{stdout}");
    assert!(stdout.contains("gas: compute "), "{stdout}");

    // gas: the same call with the (total N) segment appended.
    let out = run_in(
        scr.path(),
        &[
            "gas",
            "CallApp.fitsh",
            "ping",
            "--args",
            "5",
            "--state",
            "state.json",
        ],
    );
    assert!(out.status.success(), "{}", stderr_of(&out));
    let stdout = stdout_of(&out);
    assert!(stdout.contains("gas: compute "), "{stdout}");
    assert!(stdout.contains("(total "), "{stdout}");

    // Bare-word positional = the [project] main entry's function.
    let out = run_in(
        scr.path(),
        &["call", "ping", "--args", "5", "--state", "state.json"],
    );
    assert!(out.status.success(), "{}", stderr_of(&out));
    assert!(stdout_of(&out).contains("return 12"), "{}", stdout_of(&out));

    // --message / --blob ride along.
    let out = run_in(
        scr.path(),
        &[
            "call",
            "CallApp.fitsh",
            "ping",
            "--args",
            "5",
            "--state",
            "state.json",
            "--message",
            "0x0102",
            "--blob",
            "0x010203",
        ],
    );
    assert!(out.status.success(), "{}", stderr_of(&out));

    // A reverting target: exit 1 with the require receipt.
    let out = run_in(
        scr.path(),
        &["call", "CallApp.fitsh", "hit", "--state", "state.json"],
    );
    assert_eq!(out.status.code(), Some(1), "a reverted call fails");
    let err = stderr_of(&out);
    assert!(err.contains("call failed: require failed: 7u8"), "{err}");

    // --gas-max and --unbounded exclude each other.
    let out = run_in(
        scr.path(),
        &[
            "call",
            "CallApp.fitsh",
            "ping",
            "--gas-max",
            "9",
            "--unbounded",
            "--state",
            "state.json",
        ],
    );
    let err = assert_err_exit(&out, "gas flags");
    assert!(
        err.contains("--gas-max and --unbounded are mutually exclusive"),
        "{err}"
    );

    // No toml main above the cwd and a bare word: the usage error.
    let bare = Scratch::new("call-bare");
    fs::write(bare.path().join("CallApp.fitsh"), "x").expect("filler");
    let out = run_in(bare.path(), &["call", "ping"]);
    let err = assert_err_exit(&out, "bare word without main");
    assert!(
        err.contains("usage: fitshc call|gas <file.fitsh> <func>"),
        "{err}"
    );
}

// ---------------------------------------------------------------------------
// IA-GOLD-21 — gas-report
// ---------------------------------------------------------------------------

/// Count segments / roots / gas-carrying segments straight from the lock
/// text so the gate tracks the lock file instead of hard-coded totals.
fn count_lock(path: &Path) -> (usize, usize, usize) {
    let text = fs::read_to_string(path).expect("lock file");
    let mut segments = 0usize;
    let mut gas_segs = 0usize;
    let mut bases = std::collections::BTreeSet::new();
    for line in text.lines() {
        if let Some(id) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            segments += 1;
            let base = id.rsplit_once('#').map(|(b, _)| b).unwrap_or(id);
            bases.insert(base.to_string());
        } else if line.starts_with("gas ") {
            gas_segs += 1;
        }
    }
    (segments, bases.len(), gas_segs)
}

#[test]
fn gas_report_aggregates_the_locked_buckets() {
    let lock = golden().join("contract.test.fitsh.lock");
    let (segments, roots, gas_segs) = count_lock(&lock);
    assert!(roots > 0, "the lock carries entries");

    // Text: the header line + one row per root + the TOTAL row.
    let lock_s = lock.to_str().unwrap();
    let out = run_in(&golden(), &["gas-report", lock_s]);
    assert!(out.status.success(), "{}", stderr_of(&out));
    let stdout = stdout_of(&out);
    assert!(
        stdout.contains(&format!(
            "gas report: 1 file(s), {roots} root(s), {segments} segment(s)"
        )),
        "{stdout}"
    );
    assert!(stdout.contains("Contract::ping_ok"), "{stdout}");
    assert!(stdout.contains("TOTAL"), "{stdout}");
    assert!(!stdout.contains("[no gas line]"), "{stdout}");

    // --segments: one row per lock segment (settings-only blocks marked).
    let out = run_in(&golden(), &["gas-report", lock_s, "--segments"]);
    assert!(out.status.success(), "{}", stderr_of(&out));
    let stdout = stdout_of(&out);
    assert!(stdout.contains("segment "), "{stdout}");
    let marked = stdout.matches("[no gas line]").count();
    assert_eq!(
        marked,
        segments - gas_segs,
        "settings-only segments are marked: {stdout}"
    );

    // --json: machine shape with the same counts.
    let out = run_in(&golden(), &["gas-report", lock_s, "--json"]);
    assert!(out.status.success(), "{}", stderr_of(&out));
    let doc: Value = serde_json::from_str(&stdout_of(&out)).expect("json document");
    assert_eq!(
        doc["files"][0]["roots"].as_array().map(Vec::len),
        Some(roots)
    );
    assert_eq!(
        doc["files"][0]["totals"]["total"].as_u64().unwrap() > 0,
        true
    );

    // A directory expands to every test lock file — derived by walking the
    // golden tree with the tool's own naming rule (`*.lock` containing
    // `.test.`), so new entries (G1's sections/release, G3's future Calc)
    // count themselves in.
    let expected_locks = {
        let mut n = 0usize;
        let mut stack = vec![golden()];
        while let Some(dir) = stack.pop() {
            for ent in fs::read_dir(&dir).expect("walk golden") {
                let path = ent.expect("golden entry").path();
                if path.is_dir() {
                    stack.push(path);
                    continue;
                }
                let name = path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("")
                    .to_string();
                if name.ends_with(".lock") && name.contains(".test.") {
                    n += 1;
                }
            }
        }
        n
    };
    assert!(
        expected_locks >= 4,
        "the pack carries test locks: {expected_locks}"
    );
    let out = run_in(&golden(), &["gas-report", ".", "--json"]);
    assert!(out.status.success(), "{}", stderr_of(&out));
    let doc: Value = serde_json::from_str(&stdout_of(&out)).expect("json document");
    assert_eq!(
        doc["files"].as_array().expect("files").len(),
        expected_locks,
        "the dir form finds every test lock file: {doc}"
    );

    // A non-lock file is rejected with the parse error.
    let fitsh = golden().join("App.fitsh");
    let out = run_in(&golden(), &["gas-report", fitsh.to_str().unwrap()]);
    let err = assert_err_exit(&out, "non-lock input");
    assert!(err.contains("not a fitshc lock file"), "{err}");
}

// ---------------------------------------------------------------------------
// IA-GOLD-22 — fn / show / fmt
// ---------------------------------------------------------------------------

#[test]
fn fn_inspection_surface_smoke() {
    // Default report: signature, stats, disassembly, decompilation.
    let out = run_in(&golden(), &["fn", "App.fitsh", "ping"]);
    assert!(out.status.success(), "{}", stderr_of(&out));
    let stdout = stdout_of(&out);
    assert!(stdout.contains("selector:     0x"), "{stdout}");
    assert!(stdout.contains("disassembly (bytecode):"), "{stdout}");
    assert!(stdout.contains("decompiled:"), "{stdout}");

    // --json: machine shape.
    let out = run_in(&golden(), &["fn", "App.fitsh", "ping", "--json"]);
    assert!(out.status.success(), "{}", stderr_of(&out));
    let doc: Value = serde_json::from_str(&stdout_of(&out)).expect("json document");
    assert_eq!(doc["name"], json_str("ping"));
    assert_eq!(doc["encoding"], json_str("bytecode"));
    assert!(doc["selector"].is_string(), "{doc}");
    assert!(doc["asm"].is_string(), "{doc}");

    // --all --json: the size table with status ok.
    let out = run_in(&golden(), &["fn", "App.fitsh", "--all", "--json"]);
    assert!(out.status.success(), "{}", stderr_of(&out));
    let doc: Value = serde_json::from_str(&stdout_of(&out)).expect("json document");
    let funcs = doc["functions"].as_array().expect("functions");
    let names: Vec<&str> = funcs.iter().map(|f| f["name"].as_str().unwrap()).collect();
    assert!(
        names.contains(&"ping") && names.contains(&"plus_one"),
        "{names:?}"
    );
    for f in funcs {
        assert_eq!(f["status"], json_str("ok"), "{f}");
    }

    // Not-found lists the declared functions.
    let out = run_in(&golden(), &["fn", "App.fitsh", "nope"]);
    let err = assert_err_exit(&out, "fn not-found");
    assert!(
        err.contains(
            "function 'nope' not found in App.fitsh; declared functions: ping, add_parent, plus_one"
        ),
        "{err}"
    );

    // --map / --raw / --ir section anchors.
    let out = run_in(&golden(), &["fn", "App.fitsh", "ping", "--map"]);
    assert!(out.status.success(), "{}", stderr_of(&out));
    assert!(stdout_of(&out).contains("pc map:"), "{}", stdout_of(&out));

    let out = run_in(&golden(), &["fn", "App.fitsh", "ping", "--raw"]);
    assert!(out.status.success(), "{}", stderr_of(&out));
    assert!(
        stdout_of(&out).contains("raw disassembly (bytecode):"),
        "{}",
        stdout_of(&out)
    );

    let out = run_in(&golden(), &["fn", "App.fitsh", "ping", "--ir"]);
    assert!(out.status.success(), "{}", stderr_of(&out));
    let stdout = stdout_of(&out);
    assert!(stdout.contains("ir:"), "{stdout}");
    assert!(
        stdout.contains("(bytecode-encoded body: no IR form; use --asm)"),
        "{stdout}"
    );

    // .fi body source: line numbers are the .fi's own.
    let out = run_in(&golden(), &["fn", "plus_one.fi", "plus_one"]);
    assert!(out.status.success(), "{}", stderr_of(&out));
    let stdout = stdout_of(&out);
    assert!(stdout.contains("lines:        1-3"), "{stdout}");
    assert!(stdout.contains("selector:     0xe4f03a58"), "{stdout}");
}

#[test]
fn show_views_smoke_across_the_four_families() {
    // Sources: tokens / lang / asm / ir.
    let out = run_in(&golden(), &["show", "App.fitsh", "--as", "tokens"]);
    assert!(out.status.success(), "{}", stderr_of(&out));
    assert!(
        stdout_of(&out).contains("   #  line:col  kind      text"),
        "{}",
        stdout_of(&out)
    );

    let out = run_in(&golden(), &["show", "App.fitsh", "--as", "lang"]);
    assert!(out.status.success(), "{}", stderr_of(&out));
    assert!(
        stdout_of(&out).contains("== ping =="),
        "{}",
        stdout_of(&out)
    );

    let out = run_in(&golden(), &["show", "App.fitsh", "--as", "asm"]);
    assert!(out.status.success(), "{}", stderr_of(&out));
    let stdout = stdout_of(&out);
    assert!(stdout.contains("== ping =="), "{stdout}");
    assert!(stdout.contains("(bytecode)"), "{stdout}");

    let out = run_in(&golden(), &["show", "App.fitsh", "--as", "ir"]);
    assert!(out.status.success(), "{}", stderr_of(&out));
    assert!(
        stdout_of(&out).contains("(bytecode-encoded body: no IR form)"),
        "{}",
        stdout_of(&out)
    );

    // A name filter picks a single function.
    let out = run_in(&golden(), &["show", "App.fitsh", "ping", "--as", "lang"]);
    assert!(out.status.success(), "{}", stderr_of(&out));
    let stdout = stdout_of(&out);
    assert!(stdout.contains("== ping =="), "{stdout}");
    assert!(!stdout.contains("== plus_one =="), "{stdout}");

    // The tokens view takes no name.
    let out = run_in(&golden(), &["show", "App.fitsh", "ping", "--as", "tokens"]);
    let err = assert_err_exit(&out, "tokens with a name");
    assert!(
        err.contains("the `tokens` view shows the whole file"),
        "{err}"
    );

    // Unknown view: the directed error lists the family.
    let out = run_in(&golden(), &["show", "App.fitsh", "--as", "nope"]);
    let err = assert_err_exit(&out, "unknown view");
    assert!(
        err.contains(
            "unknown view 'nope' for this file type; available views: tokens, ir, asm, lang"
        ),
        "{err}"
    );

    // .code family: sizes / abi / sourcemap / hex.
    let code = golden().join("target/release/App.code");
    let code_s = code.to_str().unwrap();
    let out = run_in(&golden(), &["show", code_s, "--as", "sizes"]);
    assert!(out.status.success(), "{}", stderr_of(&out));
    let stdout = stdout_of(&out);
    assert!(stdout.contains("selector   name"), "{stdout}");
    assert!(stdout.contains("ping"), "{stdout}");

    let out = run_in(&golden(), &["show", code_s, "--as", "abi"]);
    assert!(out.status.success(), "{}", stderr_of(&out));
    assert!(
        stdout_of(&out).contains("contract App"),
        "{}",
        stdout_of(&out)
    );

    let out = run_in(&golden(), &["show", code_s, "--as", "sourcemap"]);
    assert!(out.status.success(), "{}", stderr_of(&out));
    assert!(
        stdout_of(&out).contains("source map"),
        "{}",
        stdout_of(&out)
    );

    let out = run_in(&golden(), &["show", code_s, "--as", "hex"]);
    assert!(out.status.success(), "{}", stderr_of(&out));
    let stdout = stdout_of(&out);
    assert!(stdout.contains("# ping (0x"), "{stdout}");
    assert!(stdout.contains("0x"), "{stdout}");

    // Blob family: hexdump via --offsets (the .code hex has no offsets —
    // recorded as IA-GOLD-22-deviation; the blob family carries them).
    let ls = golden().join("target/release/MultiAddrCtrl.lockscript");
    let ls_s = ls.to_str().unwrap();
    let out = run_in(&golden(), &["show", ls_s, "--as", "hex"]);
    assert!(out.status.success(), "{}", stderr_of(&out));
    let stdout = stdout_of(&out);
    assert!(stdout.contains("0x"), "{stdout}");

    let out = run_in(&golden(), &["show", ls_s, "--as", "hex", "--offsets"]);
    assert!(out.status.success(), "{}", stderr_of(&out));
    let stdout = stdout_of(&out);
    assert!(
        stdout.contains("00000000  "),
        "hexdump offset column: {stdout}"
    );
}

#[test]
fn fmt_idempotence_and_check_invariants() {
    // The F-FMT engine fixes landed (IA-PROGRESS/F-FMT.md: no-hug
    // inherit/library lists, digit-colon-digit tight, open-after-open hug,
    // `!` prefix tight), resolving the IA-GOLD-22-BUG spacing suspects, and
    // the golden pack was converged onto the fixed renderer
    // (MultiAddrCtrl.fitsh and p2sh.test.fitsh re-formatted; their
    // `MultiAddrCtrl.build.json` source hashes regenerated with the pack —
    // the only artifact drift a source re-format can produce, since
    // .code/.contractmap bytes are fmt-invariant and the locks hold).
    // One file stays dirty BY SPEC DECISION, not by bug:
    //
    //   BaseVault.fitsh — `return LibMath:add1(3)` renders `LibMath: add1`:
    //   the single-colon path is token-identical to the account-field form
    //   `OWNER_A: alice` (which must keep its space), so the formatter
    //   cannot tell them apart; the corpus itself is split (App uses
    //   `LibMath::add1`, BaseVault the single colon). F-FMT leftover L1
    //   (IA-PROGRESS/F-FMT.md) — needs a spec-level ruling.
    //
    // The gate keeps the SUBSET allowlist form (not an equality):
    //
    //   - every golden source that `fmt --check` reports dirty must be on
    //     the explicit allowlist below (a NEW dirty file — from an fmt
    //     engine change or a new fixture — fails here);
    //   - a listed file turning CLEAN stays green; once L1 is ruled the
    //     list converges to empty and can be dropped entirely.
    let dirty_allowlist = [
        // F-FMT L1 (IA-PROGRESS/F-FMT.md): ident:ident path-colon ambiguity.
        "BaseVault.fitsh",
    ];
    let mut dirty: Vec<String> = Vec::new();
    let mut checked = 0usize;
    let mut stack = vec![golden()];
    while let Some(dir) = stack.pop() {
        for ent in fs::read_dir(&dir).expect("walk golden") {
            let path = ent.expect("golden entry").path();
            if path.is_dir() {
                // The committed target/ artifacts are not sources.
                if path.file_name().and_then(|n| n.to_str()) != Some("target") {
                    stack.push(path);
                }
                continue;
            }
            let is_source = path
                .extension()
                .and_then(|e| e.to_str())
                .map(|e| e == "fitsh" || e == "fi")
                .unwrap_or(false);
            if !is_source {
                continue;
            }
            checked += 1;
            let rel = path
                .strip_prefix(&golden())
                .expect("under golden")
                .to_string_lossy()
                .into_owned();
            let out = run_in(&golden(), &["fmt", &rel, "--check"]);
            if out.status.code() == Some(1) {
                assert!(
                    stdout_of(&out).contains("needs formatting"),
                    "{}",
                    stdout_of(&out)
                );
                dirty.push(rel);
            } else {
                assert!(
                    out.status.success(),
                    "fmt --check on {rel} failed oddly: {}{}",
                    stdout_of(&out),
                    stderr_of(&out)
                );
            }
        }
    }
    assert!(
        checked >= 14,
        "the pack carries at least the golden sources: {checked}"
    );
    dirty.sort();
    let off_list: Vec<&String> = dirty
        .iter()
        .filter(|d| !dirty_allowlist.contains(&d.as_str()))
        .collect();
    assert!(
        off_list.is_empty(),
        "files needing formatting but NOT on the IA-GOLD-22-BUG allowlist \
         (extend the list consciously, or fix the new dirt): {off_list:?}"
    );

    // Write path on a /tmp copy: formatted once, idempotent afterwards.
    let scr = Scratch::new("fmt");
    let messy = scr.path().join("Messy.fitsh");
    fs::write(
        &messy,
        "pragma fitsh 1.0.0\n\ncontract    F {\nfunction      external    ping( a:u64 )   ->  u64     {\n        return  a+1\n}\n}\n",
    )
    .expect("messy fixture");
    let out = run_in(scr.path(), &["fmt", "Messy.fitsh"]);
    assert!(out.status.success(), "{}", stderr_of(&out));
    assert!(
        stdout_of(&out).contains("formatted Messy.fitsh"),
        "{}",
        stdout_of(&out)
    );
    let formatted = fs::read_to_string(&messy).expect("formatted");
    assert!(
        formatted.contains("    function external ping(a: u64) -> u64 {"),
        "spacing normalized:\n{formatted}"
    );

    let out = run_in(scr.path(), &["fmt", "Messy.fitsh"]);
    assert!(out.status.success(), "{}", stderr_of(&out));
    assert!(
        stdout_of(&out).contains("Messy.fitsh already formatted"),
        "{}",
        stdout_of(&out)
    );
    assert_eq!(
        fs::read_to_string(&messy).expect("still"),
        formatted,
        "fmt is idempotent"
    );

    // --json carries the changed flag; --check exits 0 on the clean copy.
    let out = run_in(scr.path(), &["fmt", "Messy.fitsh", "--json"]);
    assert!(out.status.success(), "{}", stderr_of(&out));
    let doc: Value = serde_json::from_str(&stdout_of(&out)).expect("json document");
    assert_eq!(doc["changed"], serde_json::json!(false));
    assert_eq!(doc["file"], json_str("Messy.fitsh"));

    let out = run_in(scr.path(), &["fmt", "Messy.fitsh", "--check"]);
    assert!(out.status.success(), "the formatted copy is clean");

    // --tab switches the indentation unit: the copy reformats to tabs and
    // then needs re-formatting again under the 4-space default.
    let out = run_in(scr.path(), &["fmt", "Messy.fitsh", "--tab"]);
    assert!(out.status.success(), "{}", stderr_of(&out));
    let tabbed = fs::read_to_string(&messy).expect("tabbed");
    assert!(tabbed.contains("\tfunction external ping"), "{tabbed}");
    let out = run_in(scr.path(), &["fmt", "Messy.fitsh", "--check"]);
    assert_eq!(
        out.status.code(),
        Some(1),
        "the tabbed copy needs re-formatting"
    );
}

// ---------------------------------------------------------------------------
// IA-GOLD-23 — image / run / pack on a rust kernel
// ---------------------------------------------------------------------------

const DOUBLE_RS: &str = r#"// fitshc: profile = rv64im
// fitshc: input_max = 1024
// fitshc: output_max = 1024

pub fn double(input: &[u8], out: &mut [u8]) -> usize {
    let n = input.len().min(out.len() / 2);
    for i in 0..n {
        out[2 * i] = input[i];
        out[2 * i + 1] = input[i];
    }
    2 * n
}
"#;

const NOIN_RS: &str = r#"// fitshc: profile = rv64im
// fitshc: input_max = 16
// fitshc: output_max = 16

pub fn noin(out: &mut [u8]) -> usize {
    if out.len() < 1 {
        return 0;
    }
    out[0] = 7;
    1
}
"#;

#[test]
fn image_and_run_drive_the_rust_kernel_chain() {
    let scr = Scratch::new("kernel");
    let calc = scr.path().join("calc");
    fs::create_dir_all(&calc).expect("calc dir");
    fs::write(calc.join("double.rs"), DOUBLE_RS).expect("double.rs");
    fs::write(scr.path().join("noin.rs"), NOIN_RS).expect("noin.rs");

    // image --hex: the container bytes on stdout (HCF1 magic), the summary
    // on stderr.
    let out = run_in(
        scr.path(),
        &["image", "calc/double.rs", "-o", "double.hcf1", "--hex"],
    );
    assert!(out.status.success(), "{}", stderr_of(&out));
    let stdout = stdout_of(&out);
    assert!(stdout.starts_with("0x48434631"), "HCF1 magic: {stdout}");
    let stderr = stderr_of(&out);
    assert!(
        stderr.contains("image calc/double.rs -> double.hcf1"),
        "{stderr}"
    );

    // run the prebuilt container.
    let out = run_in(scr.path(), &["run", "double.hcf1", "--input", "0x6869"]);
    assert!(out.status.success(), "{}", stderr_of(&out));
    let stdout = stdout_of(&out);
    assert!(stdout.contains("kernel: prebuilt-container"), "{stdout}");
    assert!(stdout.contains("output: 0x68686969"), "{stdout}");
    assert!(stdout.contains("cycles: "), "{stdout}");
    assert!(stdout.contains("resource: "), "{stdout}");

    // run the .rs source: built line + rust-source origin.
    let out = run_in(
        scr.path(),
        &[
            "run",
            "calc/double.rs",
            "--input",
            "0x6869",
            "--cycles",
            "1000",
        ],
    );
    assert!(out.status.success(), "{}", stderr_of(&out));
    let stdout = stdout_of(&out);
    assert!(
        stdout.contains("built calc/double.rs (profile 0x00"),
        "{stdout}"
    );
    assert!(stdout.contains("kernel: rust-source"), "{stdout}");
    assert!(stdout.contains("output: 0x68686969"), "{stdout}");

    // Zero-arg form: --no-input pins the signature shape (the wrapper names
    // the function after the file stem).
    let out = run_in(scr.path(), &["image", "noin.rs", "-o", "noin.hcf1"]);
    assert!(out.status.success(), "{}", stderr_of(&out));
    let out = run_in(
        scr.path(),
        &["image", "noin.rs", "-o", "noin2.hcf1", "--no-input"],
    );
    assert!(out.status.success(), "{}", stderr_of(&out));
    let out = run_in(scr.path(), &["run", "noin.hcf1", "--no-input"]);
    assert!(out.status.success(), "{}", stderr_of(&out));
    assert!(
        stdout_of(&out).contains("output: 0x07"),
        "{}",
        stdout_of(&out)
    );

    // Container views over the freshly built .hcf1.
    let out = run_in(scr.path(), &["show", "double.hcf1", "--as", "header"]);
    assert!(out.status.success(), "{}", stderr_of(&out));
    let stdout = stdout_of(&out);
    assert!(stdout.contains("container double.hcf1"), "{stdout}");
    assert!(stdout.contains("profile: 0x00"), "{stdout}");

    let out = run_in(scr.path(), &["show", "double.hcf1", "--as", "abi"]);
    let err = assert_err_exit(&out, "container view mismatch");
    assert!(
        err.contains("available views: header, sections, memory, image, hex"),
        "{err}"
    );

    // pack: the directed branches (missing file, output==input, --strict);
    // the positive path over the corpus-prebuilt ELF fixture is pinned by
    // pack_positive_path_writes_a_valid_hcf1_container below (G4 final
    // batch, resolves the IA-GOLD-23-deviation "no ELF fixture in the
    // repo" this test was written under).
    let out = run_in(scr.path(), &["pack", "nosuch.elf"]);
    let err = assert_err_exit(&out, "pack without an elf");
    assert!(
        err.contains("read nosuch.elf: No such file or directory"),
        "{err}"
    );

    let out = run_in(scr.path(), &["pack", "same.elf", "-o", "same.elf"]);
    let err = assert_err_exit(&out, "pack output==input");
    assert!(
        err.contains(
            "output path same.elf would overwrite the input ELF; pass -o with a different path"
        ),
        "{err}"
    );

    let out = run_in(scr.path(), &["pack", "kernel.elf", "--strict"]);
    let err = assert_err_exit(&out, "pack --strict");
    assert!(err.contains("--strict is not valid for `pack`"), "{err}");
}

// -------------------------------------------------------------------------
// G4 final batch (IA-PROGRESS/G4-golden-final.md): the positive `pack`
// path, left open by IA-GOLD-23-deviation because no ELF fixture existed
// then. The fixture is the corpus-local prebuilt `hash.elf` — a real
// rustbuild product (riscv64im, 1472 B, sha256 7b6c6cf07ffd1377…,
// regeneration recipe in fixtures/prebuilt/README). (In the FN main repo
// this test used a verbatim `pack.elf` copy of the same bytes; after the
// tests moved into the corpus, the fixture is referenced in place — the
// name `pack.elf` here is already taken by pack_image_run.rs' separate,
// content-sensitive echo kernel.)

/// Header layout of the HCF1 container (vm/src/calc/container.rs
/// `CalcContainer::encode`): magic[0..4], version[4], profile[5], nseg[6],
/// reserved[7], mem_kib u32-be[8..12], input_max u16-be[12..14],
/// output_max u16-be[14..16], entry u32-be[16..20].
#[test]
fn pack_positive_path_writes_a_valid_hcf1_container() {
    let scr = Scratch::new("pack-pos");
    let fixture =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/prebuilt/hash.elf");
    fs::copy(&fixture, scr.path().join("pack.elf"))
        .expect("copy the prebuilt ELF fixture into the scratch");
    assert_eq!(
        fs::metadata(scr.path().join("pack.elf")).unwrap().len(),
        1472,
        "fixture provenance: corpus prebuilt hash.elf, 1472 bytes"
    );

    // --mem auto: minimum-fit admission for this image.
    let out = run_in(
        scr.path(),
        &[
            "pack",
            "pack.elf",
            "--profile",
            "rv64im",
            "--in",
            "1024",
            "--out",
            "1024",
            "--mem",
            "auto",
            "-o",
            "auto.hcf1",
        ],
    );
    assert!(out.status.success(), "{}", stderr_of(&out));
    let stdout = stdout_of(&out);
    assert!(stdout.contains("packed pack.elf -> auto.hcf1"), "{stdout}");
    assert!(
        stdout.contains("profile 0x00, mem 7 KiB, in 1024, out 1024, image 208 B"),
        "{stdout}"
    );
    // The image id is a hash over the whole encoded container: this pin
    // transitively guards the fixture bytes and the deterministic min-fit
    // packing.
    assert!(stdout.contains("id 9ae44f8b55dc4b42"), "{stdout}");

    let bytes = fs::read(scr.path().join("auto.hcf1")).expect("packed container");
    assert_eq!(bytes.len(), 208, "the summary's image size must be exact");
    assert_eq!(&bytes[0..4], b"HCF1", "magic");
    assert_eq!(bytes[4], 1, "container version");
    assert_eq!(bytes[5], 0x00, "rv64im profile byte");
    assert_eq!(bytes[6], 2, "segment count for this ELF");
    assert_eq!(bytes[7], 0, "reserved header byte");
    assert_eq!(
        &bytes[8..12],
        &7u32.to_be_bytes(),
        "--mem auto picks the minimum-fit 7 KiB"
    );
    assert_eq!(&bytes[12..14], &1024u16.to_be_bytes(), "--in region field");
    assert_eq!(&bytes[14..16], &1024u16.to_be_bytes(), "--out region field");
    assert_eq!(&bytes[16..20], &0x1000u32.to_be_bytes(), "entry");

    // Explicit admission: --mem 12 moves ONLY the mem_kib region field —
    // every other header byte, the segment table and the payload stay put.
    let out = run_in(
        scr.path(),
        &[
            "pack",
            "pack.elf",
            "--profile",
            "rv64im",
            "--in",
            "1024",
            "--out",
            "1024",
            "--mem",
            "12",
            "-o",
            "mem12.hcf1",
        ],
    );
    assert!(out.status.success(), "{}", stderr_of(&out));
    let stdout12 = stdout_of(&out);
    assert!(stdout12.contains("mem 12 KiB"), "{stdout12}");
    assert!(stdout12.contains("id 951353b06b7df93d"), "{stdout12}");
    let m12 = fs::read(scr.path().join("mem12.hcf1")).expect("packed container");
    assert_eq!(m12.len(), bytes.len(), "mem only moves a header field");
    assert_eq!(&m12[8..12], &12u32.to_be_bytes(), "mem_kib region field");
    assert_eq!(&m12[0..8], &bytes[0..8], "pre-mem header bytes unchanged");
    assert_eq!(&m12[12..], &bytes[12..], "post-mem bytes unchanged");

    // The packed container executes end-to-end (the corpus hash kernel).
    let out = run_in(scr.path(), &["run", "auto.hcf1", "--input", "0x6869"]);
    assert!(out.status.success(), "{}", stderr_of(&out));
    let stdout = stdout_of(&out);
    assert!(
        stdout.contains("kernel: prebuilt-container (profile 0x00, mem 7 KiB)"),
        "{stdout}"
    );
    assert!(stdout.contains("output: 0x46bc35a0322bdde8"), "{stdout}");
    assert!(stdout.contains("cycles: "), "{stdout}");
}

/// Format-validation surface: truncated ELF bytes are a directed error and
/// nothing is written to the `-o` path.
#[test]
fn pack_rejects_a_truncated_elf_without_writing_output() {
    let scr = Scratch::new("pack-trunc");
    let fixture =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/prebuilt/hash.elf");
    let raw = fs::read(&fixture).expect("fixture");
    fs::write(scr.path().join("trunc.elf"), &raw[..raw.len() / 2]).expect("write truncated elf");

    let out = run_in(
        scr.path(),
        &[
            "pack",
            "trunc.elf",
            "--profile",
            "rv64im",
            "--in",
            "1024",
            "--out",
            "1024",
            "--mem",
            "auto",
            "-o",
            "never.hcf1",
        ],
    );
    let err = assert_err_exit(&out, "truncated elf pack");
    assert!(err.contains("trunc.elf"), "error names the file: {err}");
    assert!(err.contains("calc elf: truncated section header"), "{err}");
    assert!(
        !scr.path().join("never.hcf1").exists(),
        "a failed pack must write zero bytes to the -o path"
    );
}
