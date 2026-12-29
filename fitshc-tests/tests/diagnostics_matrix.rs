//! Check compiler and CLI diagnostics against invalid inputs and their
//! legal neighbors. Each case is tied to a live source fragment. The TSV
//! inventory also records the exact diagnostic templates and categories.

#[path = "../src/diagnostic_cases.rs"]
mod diagnostic_cases;

use diagnostic_cases::*;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const FIXTURES: &str = "tests/fixtures/diagnostics";
const TIMEOUT: Duration = Duration::from_millis(2000);

struct Scratch(PathBuf);

impl Scratch {
    fn new(tag: &str) -> Scratch {
        let base = std::env::temp_dir().join(format!(
            "diag-matrix-{tag}-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .expect("clock before epoch")
                .as_nanos()
        ));
        fs::create_dir_all(&base).expect("create scratch dir");
        Scratch(base)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn fixtures_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(FIXTURES)
}

fn materialize(dir: &Path, files: FileMap) {
    for (dst, src) in files {
        let from = fixtures_root().join(src);
        let to = dir.join(dst);
        if let Some(parent) = to.parent() {
            fs::create_dir_all(parent).expect("create fixture parent");
        }
        fs::copy(&from, &to).unwrap_or_else(|e| panic!("copy {} -> {}: {e}", from.display(), dst));
    }
}

/// Run the real binary in the scratch dir under the 2 s hard timeout.
/// A timeout is a defect: the case fails with the offending command.
fn run(dir: &Path, args: &[&str]) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_fitshc"))
        .args(["--address-policy", "35:0:1:5"])
        .args(args)
        .current_dir(dir)
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .expect("spawn fitshc");
    let started = Instant::now();
    loop {
        match child.try_wait().expect("poll fitshc") {
            Some(status) => {
                let out = child.wait_with_output().expect("collect fitshc output");
                let _ = status;
                return out;
            }
            None if started.elapsed() >= TIMEOUT => {
                let _ = child.kill();
                let _ = child.wait();
                panic!(
                    "TIMEOUT: `fitshc {}` exceeded the 2 s hard \
                     timeout — suspicious hang entry, file a defect, never skip",
                    args.join(" ")
                );
            }
            None => std::thread::sleep(Duration::from_millis(20)),
        }
    }
}

fn stderr_of(out: &Output) -> String {
    String::from_utf8_lossy(&out.stderr).to_string()
}

fn code_of(out: &Output) -> i32 {
    out.status.code().unwrap_or(-1)
}

fn run_spec(dir: &Path, spec: &Spec) -> Output {
    for f in fs::read_dir(dir).expect("scratch readable") {
        let p = f.expect("scratch entry").path();
        if p.is_dir() {
            let _ = fs::remove_dir_all(&p);
        }
    }
    materialize(dir, spec.files);
    for (dst, content) in spec.pre_files {
        let to = dir.join(dst);
        if let Some(parent) = to.parent() {
            fs::create_dir_all(parent).expect("create raw-file parent");
        }
        fs::write(&to, content).unwrap_or_else(|e| panic!("write raw {dst}: {e}"));
    }
    if let Some(pre) = spec.pre_args {
        let out = run(dir, pre);
        assert_eq!(
            code_of(&out),
            0,
            "pre-command `fitshc {}` must succeed: {}",
            pre.join(" "),
            stderr_of(&out)
        );
    }
    run(dir, spec.args)
}

fn assert_expect(out: &Output, key: &str, expect: &Expect) {
    let code = code_of(out);
    let stderr = stderr_of(out);
    assert_eq!(
        code, expect.exit,
        "[{key}] exit code: stderr was {stderr:?}"
    );
    for sub in expect.contains {
        assert!(
            stderr.contains(sub),
            "[{key}] stderr must contain {sub:?}, got: {stderr:?}"
        );
    }
    if let Some(loc) = expect.loc {
        assert!(
            stderr.contains(loc),
            "[{key}] stderr must anchor at {loc:?}, got: {stderr:?}"
        );
    }
}

fn exercise(case: &Case) {
    // negative face
    let dir = Scratch::new(case.diag_key);
    let out = run_spec(&dir.0, &case.neg);
    assert_expect(&out, case.diag_key, &case.neg_expect);
    // legal near-neighbor: same construction, lawful shape, must stay clean
    let ok_key = format!("{}-ok", case.diag_key);
    let dir = Scratch::new(&ok_key);
    let out = run_spec(&dir.0, &case.ok);
    assert_eq!(
        code_of(&out),
        0,
        "[{}] legal neighbor must exit 0: {}",
        ok_key,
        stderr_of(&out)
    );
    if let Some(forbid) = case.ok_forbid {
        let stderr = stderr_of(&out);
        assert!(
            !stderr.contains(forbid),
            "[{ok_key}] stderr must NOT contain {forbid:?}, got: {stderr:?}"
        );
    }
}

fn exercise_row(r: &Row) {
    assert!(
        !r.doc.trim().is_empty(),
        "missing diagnostic description for {}",
        r.key
    );
    let dir = Scratch::new(r.key);
    let spec = Spec {
        files: Box::leak(vec![r.fx].into_boxed_slice()),
        pre_files: &[],
        pre_args: None,
        args: r.args,
    };
    let out = run_spec(&dir.0, &spec);
    assert_expect(
        &out,
        r.key,
        &Expect {
            exit: r.exit,
            contains: r.contains,
            loc: r.loc,
        },
    );
    let ok_key = format!("{}-ok", r.key);
    let dir = Scratch::new(&ok_key);
    let ok_spec = Spec {
        files: Box::leak(vec![r.ok_fx].into_boxed_slice()),
        pre_files: &[],
        pre_args: None,
        args: r.args,
    };
    let out = run_spec(&dir.0, &ok_spec);
    assert_eq!(
        code_of(&out),
        0,
        "[{}] legal neighbor must exit 0: {}",
        ok_key,
        stderr_of(&out)
    );
    let stderr = stderr_of(&out);
    assert!(
        !stderr.contains(r.forbid),
        "[{ok_key}] stderr must NOT contain {:?}, got: {stderr:?}",
        r.forbid
    );
}

#[test]
fn d2_build_family_matrix() {
    for r in D2_BUILD_ROWS {
        exercise_row(r);
    }
}

#[test]
fn d2_kernel_family_matrix() {
    for r in D2_KERNEL_ROWS {
        exercise_row(r);
    }
}

#[test]
fn d2_asm_family_matrix() {
    for r in D2_ASM_ROWS {
        exercise_row(r);
    }
}

#[test]
fn d2_value_family_matrix() {
    for r in D2_VALUE_ROWS {
        exercise_row(r);
    }
}

#[test]
fn d2_walk_family_matrix() {
    for r in D2_WALK_ROWS {
        exercise_row(r);
    }
}

#[test]
fn matrix_points_are_live_source_lines() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fitshc");
    for (key, point) in diagnostic_points() {
        let (file, marker) = point.split_once('@').expect("source path and marker");
        let text = fs::read_to_string(root.join(file))
            .unwrap_or_else(|e| panic!("case {key} at {file}: {e}"));
        let normalized = text.split_whitespace().collect::<Vec<_>>().join(" ");
        assert!(
            !marker.trim().is_empty() && normalized.contains(marker),
            "case {key}: diagnostic missing at {point}"
        );
    }
}

#[test]
fn tsv_case_tokens_match_matrix() {
    let tsv = fs::read_to_string(fixtures_root().join("diagnostics.tsv")).expect("read TSV");
    let by_key: std::collections::HashMap<_, _> = diagnostic_points().collect();
    assert_eq!(
        by_key.len(),
        diagnostic_points().count(),
        "duplicate diagnostic keys"
    );
    let mut ids = std::collections::HashSet::new();
    let mut referenced = 0usize;
    for l in tsv.lines().skip(1) {
        let cols: Vec<&str> = l.split('\t').collect();
        assert_eq!(cols.len(), 6, "invalid diagnostic row {l}");
        assert!(
            cols[5].starts_with('D') && ids.insert(cols[5]),
            "invalid or duplicate site {}",
            cols[5]
        );
        if !cols[3].starts_with("case:") {
            continue;
        }
        let key = cols[3].trim_start_matches("case:");
        let point = by_key
            .get(key)
            .unwrap_or_else(|| panic!("TSV marks {key} as a case but the matrix has no such key"));
        let (file, marker) = point.split_once('@').unwrap();
        let (path, _) = cols[0].rsplit_once(':').expect("path and line number");
        assert_eq!(path, file, "source file for {key}");
        assert!(
            cols[2].contains(marker),
            "template mismatch for {key}: {} vs {marker}",
            cols[2]
        );
        referenced += 1;
    }
    assert!(
        referenced >= 52,
        "TSV should carry case: status for the inventory-pinned points, got {referenced}"
    );
}

#[test]
fn diagnostics_matrix() {
    use std::sync::{Arc, Mutex};
    let captured: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
    let hook_captured = Arc::clone(&captured);
    let prev = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let msg = match info.payload().downcast_ref::<&str>() {
            Some(s) => (*s).to_string(),
            None => match info.payload().downcast_ref::<String>() {
                Some(s) => s.clone(),
                None => "opaque panic".to_string(),
            },
        };
        hook_captured
            .lock()
            .expect("panic capture lock")
            .push(match info.location() {
                Some(loc) => format!("{}:{}: {}", loc.file(), loc.line(), msg),
                None => msg,
            });
    }));
    for c in CASES {
        let before = captured.lock().expect("panic capture lock").len();
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| exercise(c))).ok();
        let after = captured.lock().expect("panic capture lock").len();
        if after > before {
            let mut all = captured.lock().expect("panic capture lock");
            let chunk: Vec<String> = all.drain(before..).collect();
            for line in chunk {
                all.push(format!("[{}] {} — {}", c.diag_key, line, c.doc));
            }
        }
    }
    std::panic::set_hook(prev);
    let failures = captured.lock().expect("panic capture lock").join("\n");
    assert!(failures.is_empty(), "matrix cases failed:\n{}", failures);
}
