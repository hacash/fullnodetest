//! P2SH acceptance corpus and directed lock mismatches.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::time::{SystemTime, UNIX_EPOCH};

fn p2sh_accept() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/p2sh_accept")
}

/// Self-deleting temp dir (no tempfile dev-dependency) — same pattern as
/// golden_cli.rs.
struct Scratch(PathBuf);

impl Scratch {
    fn new(tag: &str) -> Scratch {
        let base = std::env::temp_dir().join(format!(
            "fitshc-p2sh-gate-{tag}-{}-{}",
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

fn run_in(dir: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_fitshc"))
        .args(["--address-policy", "35:0:1:5"])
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

/// Roots committed in a lock file: `[id]` section lines, `#N` rerun
/// suffixes collapsed to their base id (same derivation as golden_cli.rs
/// `count_lock`, so a future `update#1` second segment stays one root).
fn lock_roots(path: &Path) -> usize {
    let text = fs::read_to_string(path).expect("lock file");
    let mut bases = std::collections::BTreeSet::new();
    for line in text.lines() {
        if let Some(id) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            let base = id.rsplit_once('#').map(|(b, _)| b).unwrap_or(id);
            bases.insert(base.to_string());
        }
    }
    bases.len()
}

/// The green gate: the committed sources and the committed lock agree.
#[test]
fn p2sh_accept_pack_stays_locked() {
    let dir = p2sh_accept();
    let lock = dir.join("madr.test.fitsh.lock");
    let roots = lock_roots(&lock);
    assert!(roots > 0, "committed lock has no roots: {}", lock.display());

    let out = run_in(&dir, &["test", "madr.test.fitsh", "--locked"]);
    assert!(
        out.status.success(),
        "the acceptance pack must replay green under --locked\nstdout: {}\nstderr: {}",
        stdout_of(&out),
        stderr_of(&out)
    );
    let stdout = stdout_of(&out);
    assert!(stdout.contains("0 failed"), "{stdout}");
    assert!(stdout.contains("0 lock mismatch"), "{stdout}");

    // Derived (not static) count: the run must cover exactly the roots the
    // committed lock carries — a new root without re-bless, or a stale
    // entry, breaks this equality before the mismatch law does.
    let summary = stdout
        .lines()
        .find(|l| l.starts_with("--- ") && l.contains(" passed"))
        .expect("per-file summary line");
    let passed: usize = summary
        .trim_start_matches("--- ")
        .split_whitespace()
        .next()
        .and_then(|n| n.parse().ok())
        .expect("passed count in summary");
    assert_eq!(
        passed, roots,
        "passed roots must equal the committed lock roots"
    );
}

#[test]
fn lockscript_address_and_proofs_match_the_committed_source() {
    let dir = p2sh_accept();
    let target = Scratch::new("proofs");
    let out = run_in(
        &dir,
        &[
            "build",
            "MultiAddrCtrl.fitsh",
            "--target",
            target.path().to_str().unwrap(),
        ],
    );
    assert!(out.status.success(), "{}", stderr_of(&out));
    let expected = fs::read_to_string(dir.join("MultiAddrCtrl.lockscript.json")).unwrap();
    let proof: serde_json::Value = serde_json::from_str(&expected).unwrap();
    let address = proof["address"].as_str().unwrap();
    for stem in ["MultiAddrCtrl", address] {
        let path = target
            .path()
            .join("release")
            .join(format!("{stem}.lockscript.json"));
        assert_eq!(fs::read_to_string(path).unwrap(), expected);
    }
}

/// The negative half of the gate: one flipped lock byte must turn the run
/// red with a directed mismatch — proven on a /tmp copy so the committed
/// pack directory is never modified.
#[test]
fn flipped_lock_byte_is_a_directed_mismatch() {
    let dir = p2sh_accept();
    let original_lock = fs::read(dir.join("madr.test.fitsh.lock")).expect("committed lock");
    let scr = Scratch::new("flip");
    for entry in fs::read_dir(&dir).expect("pack dir") {
        let entry = entry.expect("pack dir entry");
        let src = entry.path();
        assert!(src.is_file(), "unexpected non-file in the pack: {src:?}");
        let dst = scr.path().join(entry.file_name());
        fs::copy(&src, &dst).unwrap_or_else(|e| panic!("copy {}: {e}", src.display()));
    }

    // Flip the first lock entry's compute-gas value by +1: the file stays a
    // well-formed lock, but the entry no longer matches the run.
    let lock_copy = scr.path().join("madr.test.fitsh.lock");
    let text = fs::read_to_string(&lock_copy).expect("lock copy");
    assert_eq!(
        text.lines().next(),
        Some("# fitshc test lock"),
        "flip targets an entry line, never the header"
    );
    let mut flipped = false;
    let mutated: String = text
        .lines()
        .map(|l| {
            if flipped || !l.starts_with("gas = compute ") {
                return l.to_string();
            }
            let rest = &l["gas = compute ".len()..];
            let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
            match digits.parse::<u64>() {
                Ok(n) => {
                    flipped = true;
                    format!("gas = compute {}{}", n + 1, &rest[digits.len()..])
                }
                Err(_) => l.to_string(),
            }
        })
        .collect::<Vec<_>>()
        .join("\n");
    assert!(flipped, "lock carries no `gas = compute <n>` entry line");
    fs::write(&lock_copy, mutated).expect("write flipped lock");

    let out = run_in(scr.path(), &["test", "madr.test.fitsh", "--locked"]);
    assert!(
        !out.status.success(),
        "a flipped lock byte must fail the --locked run; stdout: {}",
        stdout_of(&out)
    );
    let combined = format!("{}{}", stdout_of(&out), stderr_of(&out));
    assert!(combined.contains("lock mismatch"), "{combined}");
    assert!(
        combined.contains("1 of 1 test file(s) failed"),
        "{combined}"
    );

    // The gate never writes the committed pack: byte-identical afterwards.
    assert_eq!(
        fs::read(dir.join("madr.test.fitsh.lock")).expect("committed lock re-read"),
        original_lock,
        "the committed lock must stay untouched"
    );
}
