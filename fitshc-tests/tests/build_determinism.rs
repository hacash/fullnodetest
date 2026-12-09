//! HARDENING H3 lane — `fitshc build` determinism (plan §H3 item 4): the
//! same source × the same parameters must build BYTE-IDENTICAL artifacts,
//! and none of the ambient axes — different `--target` directories,
//! different cwd, absolute vs relative invocation paths, different TMPDIR,
//! concurrent sibling builds — may change a byte.
//!
//! Lane note (brief §C): 7 hardening lanes compile concurrently on this
//! machine, so every case here uses tiny kernel-free sources and short
//! runs to avoid load-jitter false drifts. A non-deterministic byte found
//! here is a DEFECT (recorded in the lane log), never a relaxed assertion.
//!
//! The `fitshc build` CLI has NO `--jobs` / CPU-count flag (the 12 build
//! flags of plan §1.1 carry none), so the "different CPU number" face of
//! the plan reduces to ambient parallelism — covered by the concurrent
//! sibling-build case below.
//!
//! Orchestration acceptance runs this file 10×; the lane log records the
//! 3 in-lane rounds as green.

use std::path::{Path, PathBuf};
use std::process::Command;

const EXE: &str = env!("CARGO_BIN_EXE_fitshc");
const FIXTURES: &str = "tests/fixtures/build-surface";

struct Proj {
    dir: PathBuf,
}

impl Proj {
    fn new(tag: &str) -> Proj {
        let dir = std::env::temp_dir().join(format!(
            "fitshc-h3d-{}-{}-{}",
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

    /// One `fitshc build` invocation with fully controlled environment.
    fn build_env(
        &self,
        cwd: &Path,
        args: &[String],
        envs: &[(&str, &Path)],
    ) -> (Option<i32>, String, String) {
        let mut cmd = Command::new(EXE);
        cmd.arg("build").args(args).current_dir(cwd);
        cmd.env("FITSHC_CACHE", self.dir.join("cache"))
            .env_remove("HACASH_STORAGE_FEE_PERIODS");
        for (k, v) in envs {
            cmd.env(k, v);
        }
        let out = cmd.output().expect("run fitshc build");
        (
            out.status.code(),
            String::from_utf8_lossy(&out.stdout).to_string(),
            String::from_utf8_lossy(&out.stderr).to_string(),
        )
    }

    fn ok(&self, cwd: &Path, args: &[String], envs: &[(&str, &Path)]) {
        let (code, out, err) = self.build_env(cwd, args, envs);
        assert_eq!(
            code,
            Some(0),
            "build {args:?} failed\nstdout: {out}\nstderr: {err}"
        );
    }

    /// The whole flavor artifact set as sorted (name, bytes) — every product
    /// (.code / .contractmap.json / .build.json / .lockscript / manifests)
    /// in one comparable value, so nothing can drift unobserved.
    fn artifact_set(&self, rel: &str) -> Vec<(String, Vec<u8>)> {
        let root = self.dir.join(rel);
        let mut out: Vec<(String, Vec<u8>)> = std::fs::read_dir(&root)
            .unwrap_or_else(|e| panic!("read_dir {rel}: {e}"))
            .flatten()
            .filter(|e| e.file_type().map(|t| t.is_file()).unwrap_or(false))
            .map(|e| {
                (
                    e.file_name().to_string_lossy().to_string(),
                    std::fs::read(e.path()).unwrap(),
                )
            })
            .collect();
        out.sort_by(|a, b| a.0.cmp(&b.0));
        out
    }
}

fn assert_same_sets(left: &[(String, Vec<u8>)], right: &[(String, Vec<u8>)], what: &str) {
    assert_eq!(
        left.len(),
        right.len(),
        "{what}: artifact count differs: {left:?} vs {right:?}"
    );
    for (l, r) in left.iter().zip(right.iter()) {
        assert_eq!(
            l.0, r.0,
            "{what}: artifact name differs (a product appeared or vanished)"
        );
        assert_eq!(
            l.1, r.1,
            "{what}: artifact {} drifted (NONDETERMINISTIC BYTES — check for \
             absolute paths, timestamps, TMPDIR or map-iteration order leaking \
             into the product; this is a determinism defect)",
            l.0
        );
    }
}

/// Fresh project with the single contract (kernel-free).
fn contract_proj(tag: &str) -> Proj {
    let p = Proj::new(tag);
    p.fixture("single_contract.fitsh", "c.fitsh");
    p
}

/// Same source, same args, two separate project dirs → byte-identical whole
/// artifact sets (the strongest reproducibility face: different temp dirs,
/// different pids, same bytes).
#[test]
fn same_source_two_projects_byte_identical() {
    let a = contract_proj("rep-a");
    let b = contract_proj("rep-b");
    for p in [&a, &b] {
        p.ok(&p.dir, &["c.fitsh".to_string()], &[]);
    }
    assert_same_sets(
        &a.artifact_set("target/release"),
        &b.artifact_set("target/release"),
        "two fresh builds of the same source",
    );
}

/// Rebuilding into the SAME target reproduces every artifact byte for byte
/// (the manifest carries no timestamp, the products no salt — full overwrite
/// is the build's face, and `verify` depends on it).
#[test]
fn rebuild_into_the_same_target_is_byte_identical() {
    let p = contract_proj("rep-same");
    p.ok(&p.dir, &["c.fitsh".to_string()], &[]);
    let first = p.artifact_set("target/release");
    p.ok(&p.dir, &["c.fitsh".to_string()], &[]);
    let second = p.artifact_set("target/release");
    assert_same_sets(&first, &second, "rebuild into the same target");
}

/// A burned build is deterministic too: two `--const` builds ship identical
/// `.code` and identical manifests (same template hash, same record).
#[test]
fn burned_builds_are_deterministic() {
    let a = Proj::new("rep-burn-a");
    a.fixture("consts_burnable.fitsh", "c.fitsh");
    let b = Proj::new("rep-burn-b");
    b.fixture("consts_burnable.fitsh", "c.fitsh");
    for p in [&a, &b] {
        p.ok(
            &p.dir,
            &[
                "c.fitsh".to_string(),
                "--const".to_string(),
                "X=7".to_string(),
            ],
            &[],
        );
    }
    assert_same_sets(
        &a.artifact_set("target/release"),
        &b.artifact_set("target/release"),
        "two burned builds of the same source",
    );
}

/// A lockscript build is deterministic: same source → same merkle address
/// (the address-named manifest is part of the artifact set, so the address
/// itself is pinned by the name comparison).
#[test]
fn lockscript_builds_are_deterministic() {
    let a = Proj::new("rep-lks-a");
    a.fixture("lockscript_plain.fitsh", "lks.fitsh");
    let b = Proj::new("rep-lks-b");
    b.fixture("lockscript_plain.fitsh", "lks.fitsh");
    for p in [&a, &b] {
        p.ok(&p.dir, &["lks.fitsh".to_string()], &[]);
    }
    assert_same_sets(
        &a.artifact_set("target/release"),
        &b.artifact_set("target/release"),
        "two lockscript builds",
    );
}

/// Environment invariance — `--target`: the artifact ROOT is free, the bytes
/// are not shaped by it (no target-path echo anywhere in the products).
#[test]
fn different_target_dirs_do_not_change_bytes() {
    let p = contract_proj("env-target");
    let t1 = p.dir.join("out-one");
    let t2 = p.dir.join("out-two");
    p.ok(
        &p.dir,
        &[
            "c.fitsh".to_string(),
            "--target".to_string(),
            t1.display().to_string(),
        ],
        &[],
    );
    p.ok(
        &p.dir,
        &[
            "c.fitsh".to_string(),
            "--target".to_string(),
            t2.display().to_string(),
        ],
        &[],
    );
    assert_same_sets(
        &p.artifact_set("out-one/release"),
        &p.artifact_set("out-two/release"),
        "two --target roots",
    );
    // And the default root (no --target) agrees with both.
    p.ok(&p.dir, &["c.fitsh".to_string()], &[]);
    assert_same_sets(
        &p.artifact_set("target/release"),
        &p.artifact_set("out-one/release"),
        "default target vs explicit target",
    );
}

/// Environment invariance — cwd and path spelling: building from a
/// subdirectory through a relative path, from the project root through the
/// bare name, and from the project root through the absolute path all
/// produce identical artifact sets (provenance is normalized to the
/// toml-base-relative spelling — audit A1 IA-BUILD-14).
#[test]
fn cwd_and_path_spelling_do_not_change_bytes() {
    let p = contract_proj("env-cwd");
    let deep = p.mkdir("a/b");
    let abs = p.dir.join("c.fitsh");

    p.ok(&p.dir, &["c.fitsh".to_string()], &[]);
    let bare = p.artifact_set("target/release");
    // Note: each build overwrites target/release in place; capture sets
    // between runs.
    p.ok(&deep, &["../../c.fitsh".to_string()], &[]);
    let relative = p.artifact_set("target/release");
    p.ok(&p.dir, &[abs.display().to_string()], &[]);
    let absolute = p.artifact_set("target/release");

    assert_same_sets(&bare, &relative, "bare name vs deep relative path");
    assert_same_sets(&bare, &absolute, "bare name vs absolute path");
}

/// Environment invariance — TMPDIR: the build's private scratch space must
/// not leak into (or be shaped by) the ambient temp dir.
#[test]
fn different_tmpdir_does_not_change_bytes() {
    let a = contract_proj("env-tmp-a");
    let b = contract_proj("env-tmp-b");
    let odd_tmp = std::env::temp_dir().join(format!("fitshc-h3d-tmp-{}", std::process::id()));
    std::fs::create_dir_all(&odd_tmp).unwrap();
    a.ok(&a.dir, &["c.fitsh".to_string()], &[]);
    b.ok(
        &b.dir,
        &["c.fitsh".to_string()],
        &[("TMPDIR", odd_tmp.as_path())],
    );
    assert_same_sets(
        &a.artifact_set("target/release"),
        &b.artifact_set("target/release"),
        "default TMPDIR vs a different TMPDIR",
    );
    // And the odd TMPDIR stayed clean: the private build dir is deleted
    // before the process returns (no leftover scratch).
    let leftovers: Vec<String> = std::fs::read_dir(&odd_tmp)
        .unwrap()
        .flatten()
        .map(|e| e.file_name().to_string_lossy().to_string())
        .collect();
    assert!(
        leftovers.is_empty(),
        "build scratch leaked into TMPDIR: {leftovers:?}"
    );
}

/// Ambient parallelism (the no-`--jobs` face): two builds running
/// CONCURRENTLY to different targets both succeed and agree byte for byte
/// with a serial build (no shared scratch, no cross-contamination).
#[test]
fn concurrent_sibling_builds_agree_with_the_serial_build() {
    let p = contract_proj("env-parallel");
    let t1 = p.dir.join("par-one");
    let t2 = p.dir.join("par-two");
    let mk = |target: &Path| {
        let exe = EXE.to_string();
        let entry = p.dir.join("c.fitsh").display().to_string();
        let target = target.display().to_string();
        let cache = p.dir.join("cache").display().to_string();
        std::thread::spawn(move || {
            Command::new(exe)
                .arg("build")
                .arg(&entry)
                .arg("--target")
                .arg(&target)
                .env("FITSHC_CACHE", cache)
                .env_remove("HACASH_STORAGE_FEE_PERIODS")
                .output()
                .expect("parallel build ran")
        })
    };
    let h1 = mk(&t1);
    let h2 = mk(&t2);
    for h in [h1, h2] {
        let out = h.join().unwrap();
        assert!(
            out.status.success(),
            "parallel build failed: {} {}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
    }
    p.ok(&p.dir, &["c.fitsh".to_string()], &[]);
    assert_same_sets(
        &p.artifact_set("par-one/release"),
        &p.artifact_set("par-two/release"),
        "two concurrent sibling builds",
    );
    assert_same_sets(
        &p.artifact_set("target/release"),
        &p.artifact_set("par-one/release"),
        "serial build vs concurrent builds",
    );
}

/// The lane's determinism gate: THREE full rounds, each in a fresh project,
/// every round byte-identical to the first (brief §C: 3 in-lane rounds; the
/// orchestrator's acceptance runs 10).
#[test]
fn three_rounds_of_determinism() {
    let mut reference: Option<Vec<(String, Vec<u8>)>> = None;
    for round in 0..3 {
        let p = contract_proj(&format!("round-{round}"));
        p.ok(&p.dir, &["c.fitsh".to_string()], &[]);
        let set = p.artifact_set("target/release");
        match &reference {
            None => reference = Some(set),
            Some(r) => assert_same_sets(r, &set, &format!("determinism round {round}")),
        }
    }
}
