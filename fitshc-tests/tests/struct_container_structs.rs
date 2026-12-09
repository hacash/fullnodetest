//! HARDENING H6 lane · plan item H6-2 — value-form structs at CLI level:
//! params / returns / field read-write across the function kinds that can
//! carry them (framed / ircode / inline splice / external / rv64im
//! struct-typed kernel param), nested field chains to depth 8, varlen
//! (bytes) fields, the reference-form surface (`ref P { .. }` construction,
//! dynamic-wire decode, rehydration) and its frozen cross-nominal rejection,
//! the value↔reference conversion error face, address-field eager
//! construction-domain checks, and the 255-byte value-form envelope.
//!
//! Laws probed 2026-12-07 against fullnode `b763451e`
//! (`vm/src/fitshc/struct_value_tests.rs` / `min_cast_tests.rs` are the L0
//! authority; this file pins the same laws through the real binary).
//!
//! Positive side: fixture `tests/fixtures/struct-container/structs_legal.fitsh`.
//! Negative side: one-line sources with pinned directed needles.
//! Plus one byte-twin: `W1 { v: x }` == `x as bytes` (the N=1 wire law) at
//! CLI artifact level.

use std::path::{Path, PathBuf};
use std::process::Command;

const EXE: &str = env!("CARGO_BIN_EXE_fitshc");
const FIXTURE: &str = "tests/fixtures/struct-container/structs_legal.fitsh";

// ---------------------------------------------------------------------------
// harness (same shape as struct_container_containers.rs)
// ---------------------------------------------------------------------------

struct Proj {
    dir: PathBuf,
}

impl Proj {
    fn new(tag: &str) -> Proj {
        let dir = std::env::temp_dir().join(format!(
            "fitshc-h6b-{}-{}-{}",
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

    fn fixture(&self, fixture_rel: &str, name: &str) -> PathBuf {
        let src = Path::new(env!("CARGO_MANIFEST_DIR")).join(fixture_rel);
        let dst = self.dir.join(name);
        std::fs::copy(&src, &dst).unwrap_or_else(|e| panic!("copy {fixture_rel}: {e}"));
        dst
    }

    fn build(&self, args: &[&str]) -> (Option<i32>, String, String) {
        let out = Command::new(EXE)
            .arg("build")
            .args(args)
            .current_dir(&self.dir)
            .env("FITSHC_CACHE", self.dir.join("cache"))
            .env_remove("HACASH_STORAGE_FEE_PERIODS")
            .output()
            .expect("spawn fitshc build");
        (
            out.status.code(),
            String::from_utf8_lossy(&out.stdout).to_string(),
            String::from_utf8_lossy(&out.stderr).to_string(),
        )
    }

    fn ok(&self, args: &[&str]) -> String {
        let (code, out, err) = self.build(args);
        assert_eq!(
            code,
            Some(0),
            "build {args:?} failed (expect: legal struct shapes compile)\nstdout: {out}\nstderr: {err}"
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
// B-positive · legal × every function kind (fixture build)
// ---------------------------------------------------------------------------

#[test]
fn legal_structs_across_function_kinds_build_and_emit_code() {
    let p = Proj::new("legal");
    p.fixture(FIXTURE, "structs_legal.fitsh");
    p.fixture(
        "tests/fixtures/struct-container/ext_point.fi",
        "ext_point.fi",
    );
    let out = p.ok(&["structs_legal.fitsh"]);
    // The struct-typed kernel param rode wire bytes and the kernel built.
    assert!(
        out.contains("Calc kernel 'k_point'"),
        "struct-param kernel must build: {out}"
    );
    let code = p.artifact("StructsLegal");
    assert!(!code.is_empty(), "legal struct fixture must emit .code");
}

/// The N=1 construction wire law at artifact level: `W1 { v: x }` and its
/// hand-written twin `x as bytes` build byte-identical contracts.
#[test]
fn single_field_construction_is_the_cbytes_twin_byte_for_byte() {
    let mk = |body: &str| {
        format!(
            "pragma fitsh 1.0.0\ncontract W {{\n    struct W1 {{ v: u64 }}\n    function g(x: u64) -> bytes {{ {body} }}\n}}\n"
        )
    };
    let a = Proj::new("twin-a");
    let src_a = a.write("a.fitsh", &mk("return W1 { v: x }"));
    a.ok(&[src_a.to_str().unwrap()]);
    let b = Proj::new("twin-b");
    let src_b = b.write("b.fitsh", &mk("return x as bytes"));
    b.ok(&[src_b.to_str().unwrap()]);
    assert_eq!(
        a.artifact("W"),
        b.artifact("W"),
        "N=1 value-form construction must be byte-identical to its CBYTES twin"
    );
}

// ---------------------------------------------------------------------------
// B-negative · directed errors: fields, nominal identity, ref surface
// ---------------------------------------------------------------------------

#[test]
fn field_and_nominal_directed_errors() {
    let p = Proj::new("neg1");
    let cases: &[(&str, &str, &str)] = &[
        (
            "contract C { struct A { x: u64 } function f(a: A) -> u64 { var z = a.z return z } }",
            "no field 'z' on struct 'A'",
            "field reads are schema-checked with the field list in the message",
        ),
        (
            "contract C { struct P { x: u64 } function f(p: P) -> u64 { p.x = \"a\" return 0 } }",
            "field write must match the field's type exactly",
            "fixed-width field write rejects a cross-cluster value",
        ),
        (
            "contract C { struct T { id: u64, name: bytes } function f() -> u64 { var t = T { id: 1, name: \"aa\" } t.name = 1 return 0 } }",
            "field write must match the field's type exactly",
            "varlen field write keeps the exact-type law",
        ),
        (
            "contract C { struct P { x: u64, x: u64 } function f() -> u64 { return 0 } }",
            "declares duplicate field",
            "struct schemas reject duplicate field names",
        ),
        (
            "contract C { struct P { x: u64 } struct P { y: u64 } function f() -> u64 { return 0 } }",
            "duplicate struct",
            "duplicate struct declarations are directed",
        ),
        (
            "contract C { function f(x: ref NoSuch) -> u64 { return 0 } }",
            "`ref NoSuch`: 'NoSuch' is not a declared struct in scope",
            "ref-form signature targets must be declared structs",
        ),
        (
            "contract C { struct P { x: u64 } function f() -> u64 { var r = ref NoSuch { x: 1 } return 0 } }",
            "'NoSuch' is not a declared struct in scope",
            "ref construction never falls back to a map literal",
        ),
        (
            "contract C { struct A { x: u64 } struct B { x: u64 } function f(b: B) -> u64 { var bad: A = b return 0 } }",
            "requires an exact type match",
            "struct assignment is nominal: same-shape B is not A",
        ),
        (
            "contract C { struct A { x: u64 } function f() -> u64 { var bad: A = ref A { x: 1 } return 0 } }",
            "got 'ref A' (value and reference struct forms are distinct)",
            "value slot rejects the reference form outright",
        ),
    ];
    for (src, needle, semantics) in cases {
        p.rejects(src, needle, semantics);
    }
}

// ---------------------------------------------------------------------------
// B-negative · directed errors: value↔ref conversion face
// ---------------------------------------------------------------------------

#[test]
fn value_ref_conversion_directed_errors() {
    let p = Proj::new("neg2");
    let cases: &[(&str, &str, &str)] = &[
        // A value-form struct IS bytes on the wire: `as ref S` (a list-wire
        // decode) from a typed value struct is impossible — the conversion
        // must go through a dynamic wire (`raw as ref Point`) or a direct
        // `ref P { .. }` construction (both pinned legal in the fixture).
        (
            "contract C { struct P { x: u64, y: u64 } function f(p: P) -> u64 { var d = p as ref P return 0 } }",
            "cannot decode value-form struct 'P' directly as `ref P`",
            "value->ref direct conversion is a frozen direction (plan §3.7)",
        ),
        // Frozen ref across nominal bounds: decoding a B as `ref A` names the
        // SOURCE struct in the error.
        (
            "contract C { struct A { x: u64 } struct B { x: u64 } function f(b: B) -> u64 { var r = b as ref A return 0 } }",
            "cannot decode value-form struct 'B' directly as `ref A`",
            "ref decode never crosses the nominal boundary",
        ),
        // The legal decode source for `as ref S` is the dynamic `list` wire.
        (
            "contract C { struct P { x: u64, y: u64 } function f(raw: list) -> u64 { var d = raw as ref P var back = d as P var r = ref P { x: 1, y: 2 } var val = r as P return d.x + back.x + val.y } }",
            "__NEVER__",
            "LAW (asserted inverted below): dynamic decode + rehydration is the legal ref surface",
        ),
    ];
    for (src, needle, semantics) in cases {
        if *needle == "__NEVER__" {
            // compile-check: the legal surface must build clean
            let path = p.write("legal_ref.fitsh", src);
            let (code, _out, err) = p.build(&[path.to_str().unwrap()]);
            assert_eq!(
                code,
                Some(0),
                "the legal dynamic-decode ref surface must compile\nstderr: {err}\nsource:\n{src}"
            );
        } else {
            p.rejects(src, needle, semantics);
        }
    }
}

// ---------------------------------------------------------------------------
// B-negative · directed errors: eager address domain, envelope, ircode face,
// entry-ABI call face
// ---------------------------------------------------------------------------

#[test]
fn eager_address_envelope_and_entry_abi_directed_errors() {
    let p = Proj::new("neg3");
    let cases: &[(&str, &str, &str)] = &[
        // Address fields validate eagerly at construction: a u8 literal is
        // outside the same-cluster construction domain for `address`.
        (
            "contract C { struct P { a: address } function f() -> u64 { var x = P { a: 1 } return 0 } }",
            "outside the same-cluster construction domain for",
            "address fields eager-check their construction domain (hint names `as address`)",
        ),
        // The 255-byte value-form envelope is a static declaration gate.
        (
            "contract C { struct S1 { v: u64 } struct S2 { a: S1, b: S1 } struct S3 { a: S2, b: S2 } struct S4 { a: S3, b: S3 } struct S5 { a: S4, b: S4 } struct S6 { a: S5, b: S5 } function f() -> u64 { return 0 } }",
            "over the 255-byte value-form envelope",
            "fixed-width structs must fit the 255-byte envelope (256B doubling is rejected at decl)",
        ),
        // ircode bodies cannot lower struct construction (PACKLIST has no
        // standalone IRNode); field reads pass (pinned legal in fixture).
        (
            "contract C { struct P { x: u64, y: u64 } function ircode f() -> P { return P { x: 1, y: 2 } } }",
            "not representable as a standalone IRNode",
            "ircode face: struct construction is not representable",
        ),
        // rv64im kernels likewise ride the deploy/call edge, not framed calls.
        (
            "contract C { function rv64im k(data: bytes) -> bytes { // fitshc: output_max = 64\n return data } function f() -> u64 { return k(\"\")[0] } }",
            "not found: k",
            "kernel ABI is not callable by framed bare name",
        ),
    ];
    for (src, needle, semantics) in cases {
        p.rejects(src, needle, semantics);
    }

    // external functions are entry-ABI only: no framed bare-name call. The
    // bodyless decl needs its T2 body file for collection to even reach the
    // call site, so this case writes both files.
    p.write("sig.fi", "function external sig() -> u64 { return 1 }\n");
    p.rejects(
        "contract C { function external sig() -> u64 function f() -> u64 { return sig() } }",
        "not found: sig",
        "external ABI is not callable by framed bare name",
    );
}
