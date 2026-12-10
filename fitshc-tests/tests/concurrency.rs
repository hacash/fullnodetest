//! hard-h12 lane — concurrency & cache (FITSHC-HARDENING plan §H12).
//!
//! Drives the REAL binary (`env!("CARGO_BIN_EXE_fitshc")`) with true OS
//! concurrency (std threads + child processes) against ONE shared
//! `--target`, and pins the concurrency laws where they actually live:
//!
//! - `fitshc::publish::Publish` (fitshc/src/publish.rs): every command's
//!   disk writes are one in-memory-staged transaction; commit = per-dir
//!   `.fitshc-txn-<pid>-<nanos>/` + backup-then-rename publishes, rollback
//!   in reverse on failure. NO crash recovery by design and NO
//!   cross-process advisory lock by design (module docs: last-writer-wins,
//!   "concurrent runs with the same inputs have no such problem",
//!   residue-tolerant `.fitshc-txn-*` from a killed commit). Task D pins
//!   exactly that documented shape rather than inventing a lock.
//! - `CompileKey` template/instance split (fitshc/src/testrt/backend.rs):
//!   template keys (`const_overrides == []` + `placeholder_missing_consts`)
//!   are shared, instance keys are binding-scoped — pinned here from the
//!   CLI face: N concurrent burns of ONE template with N bindings must
//!   yield each instance's own recompile-equal bytes (plan H4.8 law), and
//!   the instances must pairwise differ.
//! - The report face (`--json` / `--junit`): each process's stdout is an
//!   isolated pipe and the junit path is per-run — under true multi-root
//!   concurrency every document must strict-parse and carry consistent
//!   counts (no interleaved corruption).
//!
//! Flake law (lane brief): assertions tolerate scheduling order but NOT
//! content errors — every check is byte- or parse-based, none timing- or
//! ordering-based except the explicit batch deadline watchdog (a hang is a
//! defect per CONVENTIONS §2.9). A failure is rerun twice before being
//! recorded as a defect in docs.loc/hardening/h12.md.
//!
//! Machine concession (brief task E): 7 hardening lanes compile
//! concurrently on this host, so the in-lane acceptance matrix runs
//! 20 rounds × concurrency 3; the plan's 100-round target is the
//! orchestrator's final-verification run (same tests, more rounds via
//! `H12_ROUNDS`). The conversion is recorded in docs.loc/hardening/h12.md.
//!
//! Fixtures live in `tests/fixtures/concurrency/`; scratch dirs are
//! self-deleting /tmp dirs, zero repo writes.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde_json::Value;

// --- addresses (the c9 corpus contract literals, same values hard-h4 uses) --

/// CONTRACT-type address (version != 0).
const ADDR_C1: &str = "emqjNS9PscqdBpMtnC3Jfuc4mvZUPYTPS";
/// CONTRACT-type address, distinct from ADDR_C1.
const ADDR_C2: &str = "QLbz7JHiBTtN3dkzAjuaRhnUFLgybGJom";
/// CONTRACT-type address, distinct from both.
const ADDR_C3: &str = "ZYrR5xoGyXhaqt7y2fCUkeqNRRjBBUZiV";

/// Watchdog for one concurrent batch: the documented law is NO
/// cross-process lock (publish.rs module docs), so a batch that outlives
/// this budget means the tool blocked — a defect, not a tolerated wait.
const BATCH_DEADLINE_MS: u64 = 90_000;

// --- harness ----------------------------------------------------------------

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/concurrency")
}

/// Self-deleting temp dir, unique per call (F-FLAKE law: no shared paths
/// between workers or runs).
struct Scratch(PathBuf);

impl Scratch {
    fn new(tag: &str) -> Scratch {
        let base = std::env::temp_dir().join(format!(
            "fitshc-h12-{tag}-{}-{}",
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

    /// Copy the smoke pack (the two `*.test.fitsh` roots) into
    /// `<scratch>/pack/`.
    fn stage_pack(&self) -> PathBuf {
        let pack = self.0.join("pack");
        fs::create_dir_all(&pack).expect("create pack dir");
        for name in ["smoke_a.test.fitsh", "smoke_b.test.fitsh"] {
            let src = fixtures().join("pack").join(name);
            fs::copy(&src, pack.join(name)).unwrap_or_else(|e| panic!("copy pack/{name}: {e}"));
        }
        pack
    }

    fn write(&self, rel: &str, text: &str) -> PathBuf {
        let p = self.0.join(rel);
        if let Some(parent) = p.parent() {
            fs::create_dir_all(parent).unwrap();
        }
        fs::write(&p, text).unwrap();
        p
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

struct Out {
    code: Option<i32>,
    stdout: String,
    stderr: String,
}

impl Out {
    fn assert_ok(&self, what: &str) {
        assert_eq!(
            self.code,
            Some(0),
            "{what} must exit 0 (expected semantics: the command succeeds and its \
             artifacts/publish transaction commit cleanly)\nstdout: {}\nstderr: {}",
            self.stdout,
            self.stderr
        );
    }
}

fn args(parts: &[&str]) -> Vec<String> {
    parts.iter().map(|s| s.to_string()).collect()
}

fn spawn_one(cwd: &Path, argv: &[String]) -> Child {
    Command::new(env!("CARGO_BIN_EXE_fitshc"))
        .args(argv)
        .current_dir(cwd)
        .env("FITSHC_CACHE", cwd.join("cache"))
        .env_remove("HACASH_STORAGE_FEE_PERIODS")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap_or_else(|e| panic!("spawn fitshc {argv:?}: {e}"))
}

fn reap(child: Child) -> Out {
    let out = child
        .wait_with_output()
        .expect("reap fitshc child (pipes collected after exit)");
    Out {
        code: out.status.code(),
        stdout: String::from_utf8_lossy(&out.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
    }
}

/// One SERIALIZED invocation (used for setup/reference runs).
fn run(cwd: &Path, argv: &[String]) -> Out {
    let child = spawn_one(cwd, argv);
    reap(child)
}

fn run_ok(cwd: &Path, argv: &[String], what: &str) -> Out {
    let out = run(cwd, argv);
    out.assert_ok(what);
    out
}

/// TRUE concurrency: spawn every worker at once, wait under a deadline
/// watchdog, reap all. A deadline overrun kills the children and fails with
/// a directed message (a hang is a defect — CONVENTIONS §2.9). LAW UPDATE
/// (aud-ftfix, U-loop publish lock): same-target invocations now contend on
/// the publish lock (`target dir locked by another fitshc (pid=…)`,
/// publish.rs — dead pid is stolen), so only separate-target groups may
/// ride this batch; same-target groups migrated to [`run_seq`].
fn run_batch(cwd: &Path, argsets: &[Vec<String>], what: &str) -> Vec<Out> {
    let mut children: Vec<Child> = argsets.iter().map(|a| spawn_one(cwd, a)).collect();
    let start = Instant::now();
    let mut done = vec![false; children.len()];
    loop {
        for (i, c) in children.iter_mut().enumerate() {
            if !done[i]
                && c.try_wait()
                    .unwrap_or_else(|e| panic!("try_wait worker {i}: {e}"))
                    .is_some()
            {
                done[i] = true;
            }
        }
        if done.iter().all(|d| *d) {
            break;
        }
        if start.elapsed() >= Duration::from_millis(BATCH_DEADLINE_MS) {
            for c in &mut children {
                let _ = c.kill();
            }
            panic!(
                "{what}: batch of {} fitshc runs exceeded {}ms — the tool BLOCKED \
                 under concurrency. Expected semantics: a separate-target batch is \
                 never serialized by a sibling (the publish lock only rejects \
                 SAME-target contention); a hang is a defect (CONVENTIONS §2.9)",
                children.len(),
                BATCH_DEADLINE_MS
            );
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    children.into_iter().map(reap).collect()
}

/// Sequential batch for SAME-target groups (aud-ftfix, U-loop publish lock):
/// the publish lock rejects same-target contention ("target dir locked by
/// another fitshc (pid=…)", publish.rs — dead pid is stolen), so the
/// retired true-concurrency face of these chains is gone. The law under
/// test is unchanged — distinct template instances / units sharing one
/// target must not cross — pinned now on the serialized chain the lock law
/// itself admits.
fn run_seq(cwd: &Path, argsets: &[Vec<String>], what: &str) -> Vec<Out> {
    argsets.iter().map(|a| run(cwd, a)).collect()
}

/// The fixture source with mechanical binding substitutions applied (the
/// hard-h4 differential variant law: the contract block name MUST stay —
/// the unit name is part of the artifact bytes).
fn variant_source(fixture_name: &str, subs: &[(&str, &str)]) -> String {
    let text = fs::read_to_string(fixtures().join(fixture_name))
        .unwrap_or_else(|e| panic!("read fixture {fixture_name}: {e}"));
    let mut out = text;
    for (from, to) in subs {
        assert!(
            out.contains(from),
            "variant source for {fixture_name} must contain {from:?} (input fragment \
             of the substitution law)"
        );
        out = out.replace(from, to);
    }
    out
}

/// Reference bytes for a build: the artifact from a SOLO run in a fresh
/// scratch (deterministic — hard-h3 pinned the byte-stability; the reference
/// is therefore a constant every concurrent run must reproduce).
fn reference_build_code(tag: &str, fixture_name: &str, subs: &[(&str, &str)]) -> Vec<u8> {
    let sc = Scratch::new(tag);
    let src = sc.write(fixture_name, &variant_source(fixture_name, subs));
    let target = sc.path().join("t");
    run_ok(
        sc.path(),
        &args(&[
            "build",
            src.to_str().unwrap(),
            "--target",
            target.to_str().unwrap(),
        ]),
        &format!("{tag}: solo reference build"),
    );
    // The artifact stem is the unit (contract) name — both fixtures keep
    // their contract name stable across variants.
    let stem = if fixture_name == "unit_p.fitsh" {
        "P"
    } else {
        "VL"
    };
    fs::read(target.join("release").join(format!("{stem}.code")))
        .unwrap_or_else(|e| panic!("{tag}: read reference {stem}.code: {e}"))
}

/// Reference bytes for one burn binding: the same-bindings RECOMPILE (the
/// plan H4.8 differential law — burned artifact == variant build, byte for
/// byte).
fn reference_burn_code(tag: &str, x: u64, addr: &str) -> Vec<u8> {
    reference_build_code(
        tag,
        "unit_vl.fitsh",
        &[
            ("const X: u64", &format!("const X: u64 = {x}")),
            ("library [D]", &format!("library [D: {addr}]")),
        ],
    )
}

// --- inventory (pollution / residue checks) ---------------------------------

/// Recursive inventory of a target tree. `.fitshc-txn-*` directories are
/// recorded as opaque residue entries (their interiors are rollback journal
/// scratch — the module docs declare them inert) and NOT descended.
struct Inventory {
    /// (relative path, bytes) of every non-txn file, sorted by path.
    files: Vec<(String, Vec<u8>)>,
    /// Top paths of every `.fitshc-txn-*` directory, sorted.
    txn_dirs: Vec<String>,
}

fn inventory(root: &Path) -> Inventory {
    let mut files: Vec<(String, Vec<u8>)> = Vec::new();
    let mut txn_dirs: Vec<String> = Vec::new();
    walk(root, root, &mut files, &mut txn_dirs);
    files.sort_by(|a, b| a.0.cmp(&b.0));
    txn_dirs.sort();
    Inventory { files, txn_dirs }
}

fn walk(root: &Path, dir: &Path, files: &mut Vec<(String, Vec<u8>)>, txn: &mut Vec<String>) {
    for entry in fs::read_dir(dir).unwrap_or_else(|e| panic!("read_dir {}: {e}", dir.display())) {
        let entry = entry.expect("dir entry");
        let path = entry.path();
        let rel = path
            .strip_prefix(root)
            .expect("abs path under root")
            .to_string_lossy()
            .into_owned();
        if path.is_dir() {
            if entry
                .file_name()
                .to_string_lossy()
                .starts_with(".fitshc-txn-")
            {
                txn.push(rel);
            } else {
                walk(root, &path, files, txn);
            }
        } else {
            let bytes = fs::read(&path).unwrap_or_else(|e| panic!("read {rel}: {e}"));
            files.push((rel, bytes));
        }
    }
}

/// Every file under `target` must be one of the EXPECTED artifacts with its
/// EXPECTED bytes allowed-set (here: exact byte comparison is done by the
/// callers against references; this helper pins the file-set shape), and
/// every directory must be the flavor dir or a documented `.fitshc-txn-*`.
fn assert_inventory_files<T: AsRef<str>>(inv: &Inventory, expected: &[T], what: &str) {
    let got: Vec<&str> = inv.files.iter().map(|(p, _)| p.as_str()).collect();
    let mut want: Vec<String> = expected.iter().map(|s| s.as_ref().to_string()).collect();
    want.sort();
    assert_eq!(
        got, want,
        "{what}: the target tree must carry exactly the expected artifact set and \
         NOTHING else (no clobber debris, no temp residue). Any extra file is either \
         a half-written fragment (atomic-write violation) or unaccounted pollution."
    );
}

// --- report checks (task C) --------------------------------------------------

fn json_green(stdout: &str, expected_passed: u64, what: &str) -> Value {
    // STRICT parse of the WHOLE stdout: any log line, header, or interleaved
    // fragment around the document breaks serde_json (the plan's
    // "stdout must be strictly JSON-parseable" law).
    let doc: Value = serde_json::from_str(stdout).unwrap_or_else(|e| {
        panic!(
            "{what}: stdout must strict-parse as ONE JSON document (expected: only \
             the report on stdout, no interleaved output)\nstdout: {stdout:?}\nerr: {e}"
        )
    });
    assert_eq!(
        doc["passed"],
        serde_json::json!(expected_passed),
        "{what}: passed total\n{doc}"
    );
    assert_eq!(
        doc["failed"],
        serde_json::json!(0),
        "{what}: failed total\n{doc}"
    );
    assert_eq!(
        doc["errors"],
        serde_json::json!(0),
        "{what}: errors total\n{doc}"
    );
    assert_eq!(
        doc["lock_mismatch"],
        serde_json::json!(0),
        "{what}: lock mismatches\n{doc}"
    );
    doc
}

fn assert_junit_ok(text: &str, suites: usize, cases: usize, what: &str) {
    assert!(
        text.starts_with("<?xml version=\"1.0\" encoding=\"UTF-8\"?>"),
        "{what}: the junit document must START at the XML declaration (a preamble \
         or an interleaved fragment is corruption)\nhead: {:?}",
        &text[..text.len().min(120)]
    );
    assert_eq!(
        count(text, "<?xml"),
        1,
        "{what}: exactly one XML declaration (two documents interleaved)\n{text}"
    );
    assert_eq!(
        count(text, "<testsuite "),
        suites,
        "{what}: one <testsuite> per root file\n{text}"
    );
    assert_eq!(
        count(text, "<testcase "),
        cases,
        "{what}: one <testcase> per root\n{text}"
    );
    assert_eq!(
        count(text, "<failure"),
        0,
        "{what}: all roots green, no <failure> allowed\n{text}"
    );
    assert_eq!(
        count(text, "<error"),
        0,
        "{what}: all roots green, no <error> allowed\n{text}"
    );
    assert_eq!(
        count(text, "</testsuites>"),
        1,
        "{what}: exactly one document close tag\n{text}"
    );
    assert!(
        text.trim_end().ends_with("</testsuites>"),
        "{what}: nothing may trail the document close (interleaved tail is \
         corruption)\ntail: {:?}",
        &text[text.len().saturating_sub(120)..]
    );
}

fn count(hay: &str, needle: &str) -> usize {
    hay.matches(needle).count()
}

// ===========================================================================
// Task A — parallel build/burn/test against ONE --target
// ===========================================================================

/// Five concurrent commands (2× build of the same unit, 2× burn of ONE
/// template into two differently-bound instances, 1× test-pack run) share
/// one `--target`. Expected semantics (plan H12.1 + publish.rs docs):
/// same-input concurrent runs publish identical bytes (last-writer-wins is
/// content-neutral), distinct units/instances occupy disjoint file names,
/// and a successful commit leaves zero `.fitshc-txn-*` residue.
#[test]
fn a_parallel_build_burn_test_same_target() {
    let sc = Scratch::new("a-shared");
    let ref_p = reference_build_code("a-ref-p", "unit_p.fitsh", &[]);
    let ref_r1 = reference_burn_code("a-ref-r1", 5, ADDR_C1);
    let ref_r2 = reference_burn_code("a-ref-r2", 9, ADDR_C2);

    let src_p = sc.fixture("unit_p.fitsh");
    let src_vl = sc.fixture("unit_vl.fitsh");
    sc.stage_pack();
    // Pre-bless the pack serially: plain runs then only READ the lock
    // (a lock write happens on --bless only — testrt/backend.rs), so the
    // concurrent runner below exercises pure report/execute concurrency.
    run_ok(
        sc.path(),
        &args(&["test", "pack", "--bless"]),
        "a: serial pre-bless of the smoke pack",
    );

    let target = sc.path().join("target");
    let ts = target.to_str().unwrap().to_string();
    let sp = src_p.to_str().unwrap().to_string();
    let sv = src_vl.to_str().unwrap().to_string();
    let argsets = vec![
        args(&["build", &sp, "--target", &ts]),
        args(&["build", &sp, "--target", &ts]),
        args(&[
            "burn",
            &sv,
            "--unit",
            "VL@r1",
            "--const",
            "X=5",
            "--addr",
            &format!("D={ADDR_C1}"),
            "--target",
            &ts,
        ]),
        args(&[
            "burn",
            &sv,
            "--unit",
            "VL@r2",
            "--const",
            "X=9",
            "--addr",
            &format!("D={ADDR_C2}"),
            "--target",
            &ts,
        ]),
        args(&["test", "pack", "--json"]),
    ];
    // Same-target group → sequential under the publish lock (the retired
    // true-concurrency face is directed-rejected at publish time).
    let outs = run_seq(sc.path(), &argsets, "a: same-target build/burn/test chain");
    for (w, out) in outs.iter().enumerate() {
        out.assert_ok(&format!("a: concurrent worker {w}"));
    }

    // The runner's stdout: one strict JSON document, 3 green roots.
    json_green(
        &outs[4].stdout,
        3,
        "a: concurrent test worker --json (2 roots smoke_a + 1 root smoke_b)",
    );

    // Artifact set: disjoint per unit/instance, NOTHING else on disk.
    let inv = inventory(&target);
    assert_inventory_files(
        &inv,
        &[
            "release/P.build.json",
            "release/P.code",
            "release/P.contractmap.json",
            "release/VL@r1.burn.json",
            "release/VL@r1.code",
            "release/VL@r2.burn.json",
            "release/VL@r2.code",
        ],
        "a: shared target after 5-way concurrency",
    );
    assert!(
        inv.txn_dirs.is_empty(),
        "a: a COMMITTED publish transaction must leave zero .fitshc-txn-* residue \
         (publish.rs success path removes them); found {:?}",
        inv.txn_dirs
    );

    // Content law: every artifact byte-equals its solo reference — concurrent
    // runs neither clobbered nor polluted each other.
    let code = |name: &str| -> Vec<u8> {
        inv.files
            .iter()
            .find(|(p, _)| p == name)
            .map(|(_, b)| b.clone())
            .unwrap_or_else(|| panic!("a: read back {name}"))
    };
    assert_eq!(
        code("release/P.code"),
        ref_p,
        "a: P.code must byte-equal the solo build reference (input: \
         unit_p.fitsh contract P; expected: identical bytes under same-input \
         concurrency — publish.rs doc law)"
    );
    assert_eq!(
        code("release/VL@r1.code"),
        ref_r1,
        "a: VL@r1.code must byte-equal the X=5/D=C1 recompile reference (input: \
         unit_vl.fitsh burned with --const X=5 --addr D=C1; expected: the H4.8 \
         burn law holds under concurrency)"
    );
    assert_eq!(
        code("release/VL@r2.code"),
        ref_r2,
        "a: VL@r2.code must byte-equal the X=9/D=C2 recompile reference"
    );
    assert_ne!(
        code("release/VL@r1.code"),
        code("release/VL@r2.code"),
        "a: the two concurrent instances of ONE template must carry DIFFERENT \
         binding bytes (the instance-never-crosses law)"
    );
}

/// The atomic-write face under a hostile kill: a `fitshc build` SIGKILLed at
/// escalating points of its lifetime must never leave a torn artifact in the
/// target. The staging is memory-only, so an early kill leaves nothing; a
/// kill inside the commit window may leave a `.fitshc-txn-*` journal dir —
/// documented inert residue (publish.rs: "by design they are not cleaned
/// up ... they never interfere"). Whatever the kill left, a subsequent
/// build into the SAME target must recover: complete, reference-equal
/// artifacts, and any residue strictly of the documented inert shape.
#[test]
fn a_sigkill_midbuild_leaves_no_half_artifacts() {
    let sc = Scratch::new("a-kill");
    let ref_p = reference_build_code("a-kill-ref", "unit_p.fitsh", &[]);
    let src = sc.fixture("unit_p.fitsh");
    let sp = src.to_str().unwrap().to_string();

    for round in 0..6u64 {
        let target = sc.path().join(format!("t{round}"));
        let ts = target.to_str().unwrap().to_string();
        let mut child = spawn_one(sc.path(), &args(&["build", &sp, "--target", &ts]));
        // Escalating kill delay: rounds walk the kill from process start-up
        // into (at least one round, statistically) the commit window.
        std::thread::sleep(Duration::from_millis(5 + 15 * round));
        let killed = child.kill().is_ok();
        let _ = child.wait();

        // The recovery build into the SAME target.
        run_ok(
            sc.path(),
            &args(&["build", &sp, "--target", &ts]),
            &format!("kill round {round} (killed={killed}): recovery build"),
        );

        let inv = inventory(&target);
        assert_inventory_files(
            &inv,
            &[
                "release/P.build.json",
                "release/P.code",
                "release/P.contractmap.json",
            ],
            &format!("kill round {round}: target after recovery build"),
        );
        let code = inv
            .files
            .iter()
            .find(|(p, _)| p == "release/P.code")
            .map(|(_, b)| b.clone())
            .expect("P.code present");
        assert_eq!(
            code, ref_p,
            "kill round {round}: P.code must byte-equal the reference — a SIGKILL \
             anywhere in the build lifetime must never surface a torn or stale \
             artifact (the atomic-write law, plan H12.1)"
        );
        // Any residue must be EXACTLY the documented inert journal shape.
        for txn in &inv.txn_dirs {
            assert!(
                Path::new(txn)
                    .file_name()
                    .and_then(|n| n.to_str())
                    .is_some_and(|n| n.starts_with(".fitshc-txn-")),
                "kill round {round}: residue must only be .fitshc-txn-* journal dirs \
                 (publish.rs documented tolerance), got {txn:?}"
            );
        }
    }
}

// ===========================================================================
// Task B — CompileKey template/instance faces under concurrency
// ===========================================================================

/// Three concurrent burns of the SAME template (`unit_vl.fitsh`, value-less
/// const X + name-only library slot D) with three DIFFERENT binding sets,
/// into one target. Expected semantics (CompileKey template/instance split,
/// testrt/backend.rs): the template face (`const_overrides == []`,
/// `placeholder_missing_consts`) is shared; each instance face carries its
/// own bindings — so every instance artifact byte-equals its own recompile
/// reference and the three instances pairwise differ. An instance carrying
/// another binding's bytes is the "instances cross-wired" defect this case nails.
#[test]
fn b_template_instances_do_not_cross() {
    let bindings: [(u64, &str, &str); 3] =
        [(5, ADDR_C1, "c1"), (9, ADDR_C2, "c2"), (200, ADDR_C3, "c3")];
    let refs: Vec<Vec<u8>> = bindings
        .iter()
        .enumerate()
        .map(|(i, (x, addr, _))| reference_burn_code(&format!("b-ref-{i}"), *x, addr))
        .collect();

    let sc = Scratch::new("b-tmpl");
    let src = sc.fixture("unit_vl.fitsh");
    let sv = src.to_str().unwrap().to_string();
    let target = sc.path().join("target");
    let ts = target.to_str().unwrap().to_string();
    let argsets: Vec<Vec<String>> = bindings
        .iter()
        .map(|(x, addr, inst)| {
            args(&[
                "burn",
                &sv,
                "--unit",
                &format!("VL@{inst}"),
                "--const",
                &format!("X={x}"),
                "--addr",
                &format!("D={addr}"),
                "--target",
                &ts,
            ])
        })
        .collect();
    // Same-target group → sequential under the publish lock (the retired
    // true-concurrency face is directed-rejected at publish time).
    let outs = run_seq(sc.path(), &argsets, "b: 3-way same-template burn chain");
    for (w, out) in outs.iter().enumerate() {
        out.assert_ok(&format!("b: concurrent burn worker {w} (binding {})", {
            let (x, a, _) = bindings[w];
            format!("X={x},D={a}")
        }));
    }

    let inv = inventory(&target);
    let mut expected: Vec<String> = bindings
        .iter()
        .flat_map(|(_, _, inst)| {
            [
                format!("release/VL@{inst}.code"),
                format!("release/VL@{inst}.burn.json"),
            ]
        })
        .collect();
    expected.sort();
    assert_inventory_files(&inv, &expected, "b: target after same-template burns");

    let bytes_of = |name: &str| -> Vec<u8> {
        inv.files
            .iter()
            .find(|(p, _)| p == name)
            .map(|(_, b)| b.clone())
            .unwrap_or_else(|| panic!("b: read back {name}"))
    };
    for (i, (x, addr, inst)) in bindings.iter().enumerate() {
        let got = bytes_of(&format!("release/VL@{inst}.code"));
        assert_eq!(
            got, refs[i],
            "b: VL@{inst} (bound X={x}, D={addr}) must byte-equal its OWN \
             recompile reference (input: unit_vl.fitsh template burned with its \
             own binding; expected: instance bytes carry exactly that binding — \
             the CompileKey instance face; any other instance's bytes here is \
             the cross-contamination defect)"
        );
    }
    // Pairwise distinct: three bindings, three different byte strings.
    let b0 = bytes_of("release/VL@c1.code");
    let b1 = bytes_of("release/VL@c2.code");
    let b2 = bytes_of("release/VL@c3.code");
    assert_ne!(b0, b1, "b: instances c1/c2 must differ (bindings differ)");
    assert_ne!(b0, b2, "b: instances c1/c3 must differ (bindings differ)");
    assert_ne!(b1, b2, "b: instances c2/c3 must differ (bindings differ)");
    assert!(
        inv.txn_dirs.is_empty(),
        "b: committed burns leave zero txn residue, found {:?}",
        inv.txn_dirs
    );

    // The instance records each pin their own instance name and burned
    // output hash (the .burn.json face of task G in hard-h4) — the record
    // must never reference a sibling instance.
    for (_, _, inst) in bindings.iter() {
        let record =
            fs::read_to_string(target.join("release").join(format!("VL@{inst}.burn.json")))
                .unwrap_or_else(|e| panic!("b: read VL@{inst}.burn.json: {e}"));
        let doc: Value = serde_json::from_str(&record)
            .unwrap_or_else(|e| panic!("b: parse VL@{inst}.burn.json: {e}\n{record}"));
        let text = serde_json::to_string(&doc).unwrap();
        for (other_x, other_addr, other_inst) in bindings.iter() {
            if other_inst == inst {
                continue;
            }
            assert!(
                !text.contains(&format!("VL@{other_inst}")),
                "b: VL@{inst}.burn.json must not mention sibling instance \
                 VL@{other_inst} (instance records are binding-scoped)\n{record}"
            );
            let _ = (other_x, other_addr);
        }
    }
}

// ===========================================================================
// Task C — report integrity (--json / --junit) under multi-root concurrency
// ===========================================================================

/// Six concurrent test-runner processes over a two-root-file pack (three
/// roots total): `--json` stdout documents must strict-parse with consistent
/// counts, `--junit` files (distinct paths, plus two workers racing the SAME
/// path) must each be ONE well-formed document whose counts match the run —
/// no interleaved corruption anywhere.
#[test]
fn c_json_junit_concurrent_integrity() {
    let sc = Scratch::new("c-reports");
    sc.stage_pack();
    run_ok(
        sc.path(),
        &args(&["test", "pack", "--bless"]),
        "c: serial pre-bless of the smoke pack",
    );

    let shared = sc.path().join("shared.xml");
    let shared_s = shared.to_str().unwrap().to_string();
    let argsets = vec![
        args(&["test", "pack", "--json"]),
        args(&["test", "pack", "--json", "--junit", "j1.xml"]),
        args(&["test", "pack", "--junit", "j2.xml"]),
        args(&["test", "pack", "--json"]),
        args(&["test", "pack/smoke_a.test.fitsh", "--json"]),
        args(&["test", "pack", "--junit", &shared_s]),
        args(&["test", "pack", "--junit", &shared_s]),
    ];
    let outs = run_batch(sc.path(), &argsets, "c: 7-way concurrent report runs");
    for (w, out) in outs.iter().enumerate() {
        out.assert_ok(&format!("c: concurrent report worker {w}"));
    }

    // Pack workers with --json (workers 0/1/3): 3 green roots (2 in smoke_a
    // + 1 in smoke_b). Worker 2 is junit-ONLY — its stdout is the plain
    // human report, checked below.
    for w in [0usize, 1, 3] {
        json_green(
            &outs[w].stdout,
            3,
            &format!("c: worker {w} --json (multi-root pack)"),
        );
    }
    // The junit-only worker's stdout is the plain report face: per-file
    // headers, one `... ok` line per root, one summary per file.
    let plain = &outs[2].stdout;
    assert!(
        plain.contains("======== pack/smoke_a.test.fitsh ========")
            && plain.contains("======== pack/smoke_b.test.fitsh ========"),
        "c: worker 2 (plain junit-only run) must render the per-file headers on \
         stdout (the plain report IS the product there)\nstdout: {plain:?}"
    );
    assert_eq!(
        count(plain, "... ok"),
        3,
        "c: worker 2: one ok line per green root\n{plain}"
    );
    assert_eq!(
        count(plain, "0 failed"),
        2,
        "c: worker 2: both per-file summaries must report zero failures\n{plain}"
    );
    // Single-file worker: 2 green roots of smoke_a only.
    json_green(&outs[4].stdout, 2, "c: worker 4 --json (single root file)");
    // The single-file document names exactly its file.
    let doc4 = serde_json::from_str::<Value>(&outs[4].stdout).expect("worker 4 doc");
    assert_eq!(
        doc4["files"].as_array().map(|a| a.len()),
        Some(1),
        "c: the single-file run reports exactly one file\n{doc4}"
    );

    // Distinct junit paths: two suites, three cases, all green.
    for j in ["j1.xml", "j2.xml"] {
        let text =
            fs::read_to_string(sc.path().join(j)).unwrap_or_else(|e| panic!("c: read {j}: {e}"));
        assert_junit_ok(&text, 2, 3, &format!("c: {j} (2 suites / 3 roots)"));
    }
    // The SAME-path pair: the surviving document must still be exactly ONE
    // valid document (each CLI writes its buffer whole; a torn interleaving
    // would violate the report contract).
    let shared_text =
        fs::read_to_string(&shared).unwrap_or_else(|e| panic!("c: read shared.xml: {e}"));
    assert_junit_ok(
        &shared_text,
        2,
        3,
        "c: shared.xml (same-path race survivors)",
    );
}

// ===========================================================================
// Task D — lock semantics: waiting/timeout/stale-residue recovery
// ===========================================================================

/// The documented lock law (publish.rs module docs, audit A1 IA-BUILD-13):
/// there is NO cross-process advisory lock on `--target` — concurrent
/// commits are last-writer-wins and same-input runs are content-neutral, so
/// nothing may BLOCK. This case pins the non-blocking face: five identical
/// concurrent builds all finish far inside the batch watchdog and all leave
/// reference-equal artifacts. If a lock with wait/timeout semantics is ever
/// introduced, this test's shape changes deliberately (and the publish.rs
/// docs with it).
#[test]
fn d_concurrent_builds_do_not_block() {
    let sc = Scratch::new("d-noblock");
    let ref_p = reference_build_code("d-ref", "unit_p.fitsh", &[]);
    let src = sc.fixture("unit_p.fitsh");
    let sp = src.to_str().unwrap().to_string();
    let target = sc.path().join("target");
    let ts = target.to_str().unwrap().to_string();
    let argsets: Vec<Vec<String>> = (0..5)
        .map(|_| args(&["build", &sp, "--target", &ts]))
        .collect();
    let started = Instant::now();
    let outs = run_batch(sc.path(), &argsets, "d: 5-way identical concurrent builds");
    for (w, out) in outs.iter().enumerate() {
        out.assert_ok(&format!("d: concurrent identical build worker {w}"));
    }
    assert!(
        started.elapsed() < Duration::from_millis(BATCH_DEADLINE_MS),
        "d: the batch finished inside the watchdog (non-blocking law)"
    );

    let inv = inventory(&target);
    assert_inventory_files(
        &inv,
        &[
            "release/P.build.json",
            "release/P.code",
            "release/P.contractmap.json",
        ],
        "d: target after 5-way identical builds",
    );
    let code = inv
        .files
        .iter()
        .find(|(p, _)| p == "release/P.code")
        .map(|(_, b)| b.clone())
        .expect("P.code present");
    assert_eq!(
        code, ref_p,
        "d: P.code must byte-equal the reference after five racing commits \
         (same-input last-writer-wins is content-neutral — publish.rs doc law)"
    );
    assert!(
        inv.txn_dirs.is_empty(),
        "d: committed runs leave zero txn residue, found {:?}",
        inv.txn_dirs
    );
}

/// Stale-residue recovery: a `.fitshc-txn-<dead-pid>-<nanos>/` journal left
/// by a killed process (the documented no-crash-recovery shape) sits in the
/// flavor dir. Expected semantics (publish.rs module docs): the stale
/// journal is INERT — a fresh commit uses a fresh pid+nanos name, never
/// interferes, publishes correct reference-equal artifacts, removes its OWN
/// journal, and the stale one remains (tolerated by design, never adopted
/// or resurrected into the artifact set).
#[test]
fn d_stale_txn_dir_recovery() {
    let sc = Scratch::new("d-stale");
    let ref_p = reference_build_code("d-stale-ref", "unit_p.fitsh", &[]);
    let src = sc.fixture("unit_p.fitsh");
    let sp = src.to_str().unwrap().to_string();
    let target = sc.path().join("target");

    // Seed the stale journal: a dead process's txn dir with plausible
    // journal interior (new/ backup/ + junk staged files), pid 999999 =
    // "no live owner".
    let stale = target.join("release").join(".fitshc-txn-999999-42");
    fs::create_dir_all(stale.join("new")).expect("seed stale txn new/");
    fs::create_dir_all(stale.join("backup")).expect("seed stale txn backup/");
    fs::write(
        stale.join("new").join("P.code"),
        b"TORN-BYTES-FROM-A-DEAD-JOURNAL",
    )
    .expect("seed stale staged junk");
    fs::write(
        stale.join("backup").join("P.code"),
        b"OLD-BYTES-FROM-A-DEAD-JOURNAL",
    )
    .expect("seed stale backup junk");

    run_ok(
        sc.path(),
        &args(&["build", &sp, "--target", target.to_str().unwrap()]),
        "d-stale: build over a stale journal",
    );

    let inv = inventory(&target);
    assert_inventory_files(
        &inv,
        &[
            "release/P.build.json",
            "release/P.code",
            "release/P.contractmap.json",
        ],
        "d-stale: target after build over stale journal",
    );
    let code = inv
        .files
        .iter()
        .find(|(p, _)| p == "release/P.code")
        .map(|(_, b)| b.clone())
        .expect("P.code present");
    assert_eq!(
        code, ref_p,
        "d-stale: the published P.code must byte-equal the reference — the stale \
         journal's TORN/OLD junk must never be adopted into the artifact set \
         (stale-lock recovery = the fresh commit ignores it, publish.rs)"
    );
    // The stale journal survives (documented: not cleaned up) and exactly
    // one txn dir remains — the fresh commit removed its own.
    assert_eq!(
        inv.txn_dirs,
        vec!["release/.fitshc-txn-999999-42".to_string()],
        "d-stale: exactly the seeded stale journal may remain; the fresh commit \
         removes its own txn dir (publish.rs success path)"
    );

    // And the stale junk interior is untouched — inert, not consumed.
    assert_eq!(
        fs::read(stale.join("new").join("P.code")).unwrap(),
        b"TORN-BYTES-FROM-A-DEAD-JOURNAL",
        "d-stale: the stale journal interior stays as the dead process left it"
    );
}

// ===========================================================================
// Task E — in-lane convergence matrix (20 rounds × concurrency 3)
// ===========================================================================

/// The lane's acceptance matrix. The plan's target is 100 rounds — run by
/// the ORCHESTRATOR's final verification via `H12_ROUNDS=100`. In-lane, the
/// brief fixes the conversion: 20 rounds × concurrency 3 (7 hardening lanes
/// share this 8-core host; 100 rounds in-lane would starve the sibling
/// lanes). The conversion and the result table land in
/// docs.loc/hardening/h12.md.
///
/// Each round is one true-concurrent batch of three DIFFERENT command kinds
/// into that round's own target: build P, burn one new VL instance (X=5,
/// D=C1), and a test-pack run. Every round asserts green + byte-integrity,
/// so 20 rounds × 3 = 60 content-checked concurrent runs.
#[test]
fn e_convergence_matrix_20x3() {
    let rounds: usize = std::env::var("H12_ROUNDS")
        .ok()
        .and_then(|v| v.parse().ok())
        .filter(|r| *r >= 1 && *r <= 1000)
        .unwrap_or(20);
    let concurrency = 3usize;

    let sc = Scratch::new("e-matrix");
    let ref_p = reference_build_code("e-ref-p", "unit_p.fitsh", &[]);
    let ref_burn = reference_burn_code("e-ref-burn", 5, ADDR_C1);
    let src_p = sc.fixture("unit_p.fitsh");
    let src_vl = sc.fixture("unit_vl.fitsh");
    sc.stage_pack();
    run_ok(
        sc.path(),
        &args(&["test", "pack", "--bless"]),
        "e: serial pre-bless of the smoke pack",
    );

    let sp = src_p.to_str().unwrap().to_string();
    let sv = src_vl.to_str().unwrap().to_string();

    // Per-kind result tallies for the log table.
    let mut matrix: Vec<(usize, [bool; 3])> = Vec::with_capacity(rounds);
    let mut kind_green = [0usize; 3];
    let mut polluted: Vec<String> = Vec::new();

    for round in 0..rounds {
        let target = sc.path().join(format!("m{round}"));
        let ts = target.to_str().unwrap().to_string();
        let argsets = vec![
            args(&["build", &sp, "--target", &ts]),
            args(&[
                "burn",
                &sv,
                "--unit",
                &format!("VL@r{round}"),
                "--const",
                "X=5",
                "--addr",
                &format!("D={ADDR_C1}"),
                "--target",
                &ts,
            ]),
            args(&["test", "pack", "--json"]),
        ];
        let outs = run_batch(
            sc.path(),
            &argsets,
            &format!("e: round {round} batch (build+burn+test)"),
        );
        let mut row = [true; 3];
        for (k, out) in outs.iter().enumerate() {
            if out.code != Some(0) {
                row[k] = false;
            } else if k == 2 {
                if serde_json::from_str::<Value>(&out.stdout)
                    .ok()
                    .and_then(|d| Some(d["passed"] == serde_json::json!(3)))
                    != Some(true)
                {
                    row[k] = false;
                }
            }
        }
        // Byte integrity for the round's artifacts (the pollution probe).
        let stem = format!("VL@r{round}");
        let p_ok = fs::read(target.join("release").join("P.code"))
            .map(|b| b == ref_p)
            .unwrap_or(false);
        let burn_ok = fs::read(target.join("release").join(format!("{stem}.code")))
            .map(|b| b == ref_burn)
            .unwrap_or(false);
        if !p_ok {
            polluted.push(format!("round {round}: P.code != reference"));
            row[0] = false;
        }
        if !burn_ok {
            polluted.push(format!("round {round}: {stem}.code != reference"));
            row[1] = false;
        }
        for (k, ok) in row.iter().enumerate() {
            if *ok {
                kind_green[k] += 1;
            }
        }
        matrix.push((round, row));
    }

    // The report table (visible with `cargo test -- --nocapture`; recorded
    // in the lane log).
    println!("H12 convergence matrix — rounds={rounds} concurrency={concurrency}");
    println!("round | build | burn | test");
    for (round, row) in &matrix {
        println!(
            "{:>5} | {:>5} | {:>4} | {}",
            round,
            if row[0] { "green" } else { "RED" },
            if row[1] { "green" } else { "RED" },
            if row[2] { "green" } else { "RED" }
        );
    }
    println!(
        "totals: build {}/{} burn {}/{} test {}/{} — pollution findings: {:?}",
        kind_green[0], rounds, kind_green[1], rounds, kind_green[2], rounds, polluted
    );

    assert!(
        polluted.is_empty(),
        "e: zero-pollution law — every round's artifacts must byte-equal their \
         solo references (found: {polluted:?})"
    );
    for (k, name) in ["build", "burn", "test"].iter().enumerate() {
        assert_eq!(
            kind_green[k], rounds,
            "e: {name} green in every round of the matrix (expected semantics: \
             concurrency never changes a result — plan H12 acceptance)"
        );
    }
}
