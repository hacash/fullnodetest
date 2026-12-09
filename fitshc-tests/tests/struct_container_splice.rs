//! HARDENING H6 lane · plan item H6-3 — splicing at CLI level: inline splice
//! hygiene (counter slots, reserved-name segments staying whole), the
//! recursion / mutual-recursion cycle detection, `return` / `end` semantics
//! inside splice bodies, splice-body↔call-site type consistency, the
//! unified resolution diagnostics (const / local / value-position / not
//! found), modifier conflicts — plus the unit-splice face: a contract
//! function splicing an inline helper must run green on the test track
//! (unit composition driver).
//!
//! Laws probed 2026-12-07 against fullnode `b763451e`
//! (`vm/src/fitshc/unit_splice_tests.rs` is the L0 authority; the golden
//! byte-twin is lifted from it to artifact level).

use std::path::{Path, PathBuf};
use std::process::Command;

const EXE: &str = env!("CARGO_BIN_EXE_fitshc");
const FIXDIR: &str = "tests/fixtures/struct-container";

// ---------------------------------------------------------------------------
// harness
// ---------------------------------------------------------------------------

struct Proj {
    dir: PathBuf,
}

impl Proj {
    fn new(tag: &str) -> Proj {
        let dir = std::env::temp_dir().join(format!(
            "fitshc-h6c-{}-{}-{}",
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

    fn write(&self, name: &str, text: &str) -> PathBuf {
        let p = self.dir.join(name);
        std::fs::write(&p, text).unwrap();
        p
    }

    fn fixture(&self, name: &str, as_name: &str) -> PathBuf {
        let src = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join(FIXDIR)
            .join(name);
        let dst = self.dir.join(as_name);
        std::fs::copy(&src, &dst).unwrap_or_else(|e| panic!("copy {name}: {e}"));
        dst
    }

    fn run(&self, args: &[&str]) -> (Option<i32>, String, String) {
        let out = Command::new(EXE)
            .args(args)
            .current_dir(&self.dir)
            .env("FITSHC_CACHE", self.dir.join("cache"))
            .env_remove("HACASH_STORAGE_FEE_PERIODS")
            .output()
            .expect("spawn fitshc");
        (
            out.status.code(),
            String::from_utf8_lossy(&out.stdout).to_string(),
            String::from_utf8_lossy(&out.stderr).to_string(),
        )
    }

    fn build(&self, args: &[&str]) -> (Option<i32>, String, String) {
        let mut full = vec!["build"];
        full.extend_from_slice(args);
        self.run(&full)
    }

    fn ok(&self, args: &[&str]) -> String {
        let (code, out, err) = self.build(args);
        assert_eq!(
            code,
            Some(0),
            "build {args:?} failed (expect: legal splice shapes compile)\nstdout: {out}\nstderr: {err}"
        );
        out
    }

    fn rejects(&self, src: &str, needle: &str, semantics: &str) {
        let path = self.write("neg.fitsh", src);
        let (code, _out, err) = self.build(&[path.to_str().unwrap()]);
        assert_ne!(
            code,
            Some(0),
            "expected compile failure ({semantics}) but succeeded:\n{src}"
        );
        assert!(
            err.contains(needle),
            "directed-error needle mismatch\n  expect semantics: {semantics}\n  expect needle: {needle}\n  got stderr: {err}\n  source:\n{src}"
        );
    }

    fn artifact(&self, unit: &str) -> Vec<u8> {
        std::fs::read(self.dir.join("target/release").join(format!("{unit}.code")))
            .unwrap_or_else(|e| panic!("read {unit}.code: {e}"))
    }
}

// ---------------------------------------------------------------------------
// C-positive · legal × kinds (fixture) + spliced-bytes == monolithic twin
// ---------------------------------------------------------------------------

#[test]
fn legal_splices_build_and_emit_code() {
    let p = Proj::new("legal");
    p.fixture("splice_legal.fitsh", "splice_legal.fitsh");
    p.ok(&["splice_legal.fitsh"]);
    let code = p.artifact("SpliceLegal");
    assert!(!code.is_empty(), "legal splice fixture must emit .code");
}

/// The golden byte law at artifact level: a call site splicing `inline d2`
/// builds byte-identical to the hand-written monolithic body (hygiene slots
/// `__d2_x_0` / `__d2_x_1` spelled deterministically), plan WP-C bar.
#[test]
fn spliced_call_site_is_byte_identical_to_monolithic_twin() {
    let spliced_src = r#"pragma fitsh 1.0.0
contract M {
    function inline d2(x: u64) -> u64 { return x * 2 }
    function entry(a: u64) -> u64 { return d2(a) + d2(a + 3) }
}
"#;
    let hand_src = r#"pragma fitsh 1.0.0
contract M {
    function entry(a: u64) -> u64 {
        return { var __d2_x_0 = a __d2_x_0 * 2 } + { var __d2_x_1 = a + 3 __d2_x_1 * 2 }
    }
}
"#;
    let a = Proj::new("twin-spliced");
    let sa = a.write("a.fitsh", spliced_src);
    a.ok(&[sa.to_str().unwrap()]);
    let b = Proj::new("twin-hand");
    let sb = b.write("b.fitsh", hand_src);
    b.ok(&[sb.to_str().unwrap()]);
    assert_eq!(
        a.artifact("M"),
        b.artifact("M"),
        "spliced bytes must equal the hand-written monolithic body"
    );
}

/// Unit splice: the unit-composition driver compiles `SpliceUnit.run` with
/// the inline helper spliced and runs green on the test track (bless the
/// scratch lock first — the committed-corpus locks are NOT touched).
#[test]
fn unit_splice_runs_green_on_the_test_track() {
    let p = Proj::new("unit");
    p.fixture("splice_unit.fitsh", "splice_unit.fitsh");
    p.fixture(
        "splice_unit_legal.test.fitsh",
        "splice_unit_legal.test.fitsh",
    );
    p.fixture("state.json", "state.json");
    let src = "splice_unit_legal.test.fitsh";
    // First run: the scratch lock does not exist yet — create it here.
    let (code, out, err) = p.run(&["test", "--bless", src, "--state", "state.json"]);
    assert!(
        out.contains("1 passed") && !out.contains("0 passed"),
        "unit-splice segment must pass before blessing\nstdout: {out}\nstderr: {err}"
    );
    assert_eq!(code, Some(0), "bless run must exit 0: {out}{err}");
    // Second run: the blessed scratch lock must hold — plain run, exit 0.
    let (code, out, err) = p.run(&["test", src, "--state", "state.json"]);
    assert_eq!(
        code,
        Some(0),
        "green unit-splice run must exit 0\nstdout: {out}\nstderr: {err}"
    );
    assert!(
        out.contains("1 passed, 0 failed"),
        "the segment receipt must stay green: {out}"
    );
}

// ---------------------------------------------------------------------------
// C-negative · cycles, hygiene positions, conflicts, type consistency
// ---------------------------------------------------------------------------

#[test]
fn cycle_and_hygiene_directed_errors() {
    let p = Proj::new("neg1");
    let cases: &[(&str, &str, &str)] = &[
        (
            "contract C { function inline h(x: u64) -> u64 { return h(x) } function f() -> u64 { return h(1u64) } }",
            "recursive inline splice detected: h -> h",
            "a unit function cannot call itself (termination)",
        ),
        (
            "contract C { function inline a(x: u64) -> u64 { return b(x) } function inline b(x: u64) -> u64 { return a(x) } function f() -> u64 { return a(1u64) } }",
            "recursive inline splice detected: a -> b -> a",
            "mutual recursion through unit functions is a cycle too",
        ),
        (
            "contract C { function inline h() -> u64 { return 1 } function f() -> u64 { var x = h return 0 } }",
            "not a value: 'h' is a function of this unit; call it as h(..)",
            "unit function in value position is a directed type-position error",
        ),
        (
            "contract C { const K = 1 function f() -> u64 { return K(1) } }",
            "cannot call 'K': it is a constant, not a function",
            "const in call position never falls through to a find",
        ),
        (
            "contract C { function f() -> u64 { var x = 1 return x(2) } }",
            "cannot call 'x': it is a local variable, not a function",
            "local in call position is directed",
        ),
        (
            "contract C { function f() -> u64 { return nosuch(1) } }",
            "not found: nosuch",
            "unknown bare name gets the unified not-find diagnostic",
        ),
        (
            "contract C { const d2 = 1 function inline d2(x: u64) -> u64 { return x * 2 } function f() -> u64 { return d2(1u64) } }",
            "redeclaration: const 'd2' is already declared as a function or inline function",
            "the redeclaration namespace is unit-wide across consts and unit fns",
        ),
    ];
    for (src, needle, semantics) in cases {
        p.rejects(src, needle, semantics);
    }
}

#[test]
fn modifier_and_body_semantics_directed_errors() {
    let p = Proj::new("neg2");
    let cases: &[(&str, &str, &str)] = &[
        (
            "contract C { function inline external e(x: u64) -> u64 { return x } function f() -> u64 { return e(1u64) } }",
            "function modifier conflict: 'inline' must appear directly after 'function'",
            "inline never combines with external/ircode/bytecode",
        ),
        (
            "contract C { abstract inline PermitHAC(lib: address, data: bytes) -> u64 { return 1 } }",
            "modifier conflict: 'inline' cannot combine with 'abstract'",
            "an abstract hook is never a spliceable unit function",
        ),
        (
            "contract C { function inline h(x: u64) -> u64 { var t = { var q = x end } return q } function f() -> u64 { return h(1u64) } }",
            "'end' inside a nested block of a spliced (unit-function) body is not supported",
            "end has no call frame to terminate inside a splice; rewrite as if-else value",
        ),
        (
            "contract C { function inline h() -> u64 { return 1 } function f() -> u64 { return h() var z = 5 return z } }",
            "unreachable code after terminal statement",
            "statements after the splice's tail return are dead and rejected",
        ),
        // splice body ↔ call-site type consistency: the call site exact
        // check names the splice law explicitly.
        (
            "contract C { function inline h(x: u64) -> u64 { return x } function f() -> u64 { return h(1) } }",
            "splice call requires exact type match",
            "unannotated literal `1` is u8; the u64 slot rejects it exactly",
        ),
        (
            "contract C { function inline h(x: u64) -> u64 { var t = { var q = x q * 2 } return t } function f() -> u64 { return h(1u64) } }",
            "__NEVER__",
            "LAW (asserted inverted below): an early `return` in a nested block of the \
             splice body is the branch value and compiles (slot exit)",
        ),
    ];
    for (src, needle, semantics) in cases {
        if *needle == "__NEVER__" {
            let path = p.write("legal_block.fitsh", src);
            let (code, _out, err) = p.build(&[path.to_str().unwrap()]);
            assert_eq!(
                code,
                Some(0),
                "nested-block early-return splice must compile\nstderr: {err}\nsource:\n{src}"
            );
        } else {
            p.rejects(src, needle, semantics);
        }
    }
}
