//! HARDENING H6 lane · plan item H6-4 — the kernel (`function rv64im`) and
//! handwritten `bytecode {}` bodies at CLI level. The FOUR `rv64im`
//! resolution chains from the language side: inline fitsh body, prebuilt
//! container discovery (`<name>.hcf1` / `.elf`, `--use-cache` flips the
//! order), explicit `--calc <name>=<path>`, and the `.rs` rust source
//! (pinned on its parse tripwire — no rust toolchain is driven; h3's
//! build_surface.rs owns the chain PRIORITY matrix). The bytecode faces:
//! the G7 fall-off exemption for raw bodies (paired against the framed
//! twin that IS rejected), instruction length validation (truncated
//! immediates), illegal opcodes, empty bodies, untyped-param rejection,
//! and the output_max meta range.
//!
//! Laws probed 2026-12-07 against fullnode `b763451e`
//! (`vm/src/fitshc/kernel.rs` / `parse_func.rs::raw_bytecode_function` are
//! the L0 authorities).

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
            "fitshc-h6d-{}-{}-{}",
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
        if let Some(parent) = p.parent() {
            std::fs::create_dir_all(parent).unwrap();
        }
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
            "build {args:?} failed (expect: legal kernel/bytecode shapes compile)\nstdout: {out}\nstderr: {err}"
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

    /// Pack one kernel container from a single-kernel contract via
    /// `fitshc image` (the toolchain-free prebuilt road).
    fn image(&self, src_name: &str, out_name: &str) -> PathBuf {
        let src = self.dir.join(src_name);
        let out = self.dir.join(out_name);
        let (code, _out, err) =
            self.run(&["image", src.to_str().unwrap(), "-o", out.to_str().unwrap()]);
        assert_eq!(code, Some(0), "image {src_name} failed: {err}");
        out
    }

    fn artifact(&self, unit: &str) -> Vec<u8> {
        std::fs::read(self.dir.join("target/release").join(format!("{unit}.code")))
            .unwrap_or_else(|e| panic!("read {unit}.code: {e}"))
    }
}

// ---------------------------------------------------------------------------
// D-positive · the four chains resolve; bytecode faces compile
// ---------------------------------------------------------------------------

#[test]
fn kernel_resolution_chains_all_resolve() {
    let p = Proj::new("chains");
    p.fixture("kernel_legal.fitsh", "kernel_legal.fitsh");
    p.write(
        "p1.fitsh",
        "pragma fitsh 1.0.0\ncontract KP1 {\n    function rv64im k_pre(data: bytes) -> bytes { return data }\n}\n",
    );
    p.write(
        "p2.fitsh",
        "pragma fitsh 1.0.0\ncontract KP2 {\n    function rv64im k_calc(data: bytes) -> bytes { return data }\n}\n",
    );
    p.image("p1.fitsh", "k_pre.hcf1");
    let calc = p.image("p2.fitsh", "k_calc.hcf1");
    let out = p.ok(&[
        "kernel_legal.fitsh",
        "--use-cache",
        "--calc",
        &format!("k_calc={}", calc.display()),
    ]);
    // Each chain announces its own SOURCE on stdout.
    for (name, road) in [
        ("k_inline", "built from kernel_legal.fitsh"),
        ("k_pre", "k_pre.hcf1"),
        ("k_calc", "k_calc.hcf1"),
    ] {
        let line = out
            .lines()
            .find(|l| l.contains(&format!("Calc kernel '{name}'")))
            .unwrap_or_else(|| panic!("chain {name} missing from build output: {out}"));
        assert!(
            line.contains(road),
            "chain {name} must name its resolution road ({road}): {line}"
        );
    }
    let code = std::fs::read(p.dir.join("target/release/KernelChains.code")).expect("artifact");
    assert!(!code.is_empty());
}

/// The bytecode G7 exemption, paired against its framed twin: a
/// declared-return raw `bytecode` body needs no trailing RET (the opcodes
/// are the author's own), while the framed fall-off IS a directed error.
#[test]
fn g7_bytecode_body_is_exempt_framed_fall_off_is_rejected() {
    let exempt = Proj::new("g7-exempt");
    let src = exempt.write(
        "a.fitsh",
        "pragma fitsh 1.0.0\ncontract B {\n    function bytecode g() -> u64 { 0xef }\n}\n",
    );
    exempt.ok(&[src.to_str().unwrap()]);
    exempt.artifact("B");

    let framed = Proj::new("g7-framed");
    framed.rejects(
        "pragma fitsh 1.0.0\ncontract B {\n    function g() -> u64 { var x = 1 }\n}\n",
        "function declares a return type ('u64') but execution falls off",
        "G7: the framed twin falls off the end and is rejected",
    );
}

// ---------------------------------------------------------------------------
// D-negative · kernel signature, resolution misses, bytecode validation
// ---------------------------------------------------------------------------

#[test]
fn kernel_signature_directed_errors() {
    let p = Proj::new("ksig");
    let cases: &[(&str, &str, &str)] = &[
        (
            "contract C { function rv64im k(x: u64) -> bytes { return x as bytes } }",
            "type must be bytes or a declared value-form struct, got 'u64'",
            "kernel params ride wire bytes (or a value-form struct name)",
        ),
        (
            "contract C { function rv64im k(a: bytes, b: bytes) -> bytes { return a } }",
            "params must be empty or one bytes",
            "kernels take at most one bytes parameter — the call data",
        ),
        (
            "contract C { function rv64im k(a: bytes -> bytes { return a } }",
            "bracket not closed (missing ')')",
            "unclosed kernel args list is directed",
        ),
        (
            "contract C { function helper() -> u64 { return 1 } function rv64im k(d: bytes) -> bytes { var v = helper() return d } }",
            "not found: helper",
            "kernel bodies cannot call contract functions: inline the callee",
        ),
        (
            "contract C { function rv64im k(d: bytes) -> bytes { // fitshc: output_max = 999999999\n return d } }",
            "output_max must be an integer in [1, 65535]",
            "the body meta is range-checked",
        ),
        // The `.rs` chain is reached and parsed without a toolchain: the
        // poisoned meta header trips a directed parse error.
        (
            "contract C { function rv64im k(d: bytes) -> bytes }",
            "unknown profile 'avx'",
            "LAW (asserted via extra file below): decl-only resolution reaches k.rs and parses its meta",
        ),
    ];
    for (src, needle, semantics) in cases {
        if needle.contains("unknown profile") {
            // special: needs the k.rs file beside the source
            p.write(
                "k.rs",
                "// fitshc: profile = avx\npub fn k(input: &[u8], out: &mut [u8]) -> usize { 0 }\n",
            );
            let path = p.write("negrs.fitsh", src);
            let (code, _out, err) = p.build(&[path.to_str().unwrap()]);
            assert_ne!(code, Some(0), "poisoned .rs chain must fail:\n{src}");
            assert!(
                err.contains("unknown profile 'avx'"),
                ".rs chain tripwire mismatch: {err}"
            );
        } else {
            p.rejects(src, needle, semantics);
        }
    }
    // A decl-only kernel with NO resolution anywhere gets the four-road
    // directed diagnostic.
    p.rejects(
        "contract C { function rv64im lonely(d: bytes) -> bytes }",
        "no kernel found for 'function rv64im lonely'",
        "decl-only kernel without any body chain lists the searched roads",
    );
}

#[test]
fn raw_bytecode_directed_errors() {
    let p = Proj::new("rawbc");
    let cases: &[(&str, &str, &str)] = &[
        (
            "contract C { function bytecode g() { nosuchop } }",
            "bytecode nosuchop not found",
            "unknown mnemonics are directed at the assembler",
        ),
        (
            "contract C { function bytecode g() { 0x21 } }",
            "truncated PU16 params",
            "instruction length validation: a cut-off immediate is directed",
        ),
        (
            "contract C { function bytecode g() { 0x2100 } }",
            "truncated PU16 params",
            "a 16-bit immediate needs all its bytes: still truncated",
        ),
        (
            "contract C { function bytecode g() { } }",
            "raw bytecode function body cannot be empty",
            "empty raw bodies are rejected",
        ),
        (
            "contract C { function bytecode g(x) { 0xef } }",
            "cannot carry one",
            "bytecode bodies take no `param` prelude: annotate the type or drop it",
        ),
    ];
    for (src, needle, semantics) in cases {
        p.rejects(src, needle, semantics);
    }
    // The mnemonic and hex forms of the same valid body assemble equal
    // (both legal — asserted by building both and comparing artifacts).
    let mk = |body: &str| {
        format!("pragma fitsh 1.0.0\ncontract H {{\n    function bytecode g() {{ {body} }}\n}}\n")
    };
    let a = Proj::new("asm-a");
    let sa = a.write("a.fitsh", &mk("CODE_CALL 0 0xe85fde5d"));
    a.ok(&[sa.to_str().unwrap()]);
    let b = Proj::new("asm-b");
    let sb = b.write("b.fitsh", &mk("0x1200e85fde5d"));
    b.ok(&[sb.to_str().unwrap()]);
    assert_eq!(
        a.artifact("H"),
        b.artifact("H"),
        "mnemonic and machine-byte forms must assemble to the same contract"
    );
}
