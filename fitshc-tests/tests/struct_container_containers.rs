//! HARDENING H6 lane · plan item H6-1 — containers (`list<T>` / `map<K, V>`)
//! at CLI level: exact matching, element-width tiers, nesting (flat element,
//! nested struct fields), empty-container forms, choose/ternary same-type
//! arms, container returns and container params — each across the function
//! kinds that can carry them (framed / ircode / inline splice / external /
//! rv64im kernel subset), plus the negative matrix of directed errors.
//!
//! Laws probed 2026-12-07 against fullnode `b763451e`
//! (`vm/src/fitshc/container_type_tests.rs` is the L0 authority; this file
//! pins the same laws through the real binary, plan layer L1).
//!
//! Positive side: fixture `tests/fixtures/struct-container/containers_legal.fitsh`
//! must build clean and emit `.code`.
//! Negative side: one-line sources, each rejected with the exact directed
//! wording (needle pinned in the failure message with the source snippet and
//! the expected semantics, CONVENTIONS §2.8).

use std::path::{Path, PathBuf};
use std::process::Command;

const EXE: &str = env!("CARGO_BIN_EXE_fitshc");
const FIXTURE: &str = "tests/fixtures/struct-container/containers_legal.fitsh";

// ---------------------------------------------------------------------------
// harness
// ---------------------------------------------------------------------------

struct Proj {
    dir: PathBuf,
}

impl Proj {
    /// A fresh scratch project dir: cwd for the build, target root for the
    /// artifacts, private FITSHC_CACHE.
    fn new(tag: &str) -> Proj {
        let dir = std::env::temp_dir().join(format!(
            "fitshc-h6a-{}-{}-{}",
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

    /// Copy a fixture file in as `name`.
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
            "build {args:?} failed (expect: legal container shapes compile)\nstdout: {out}\nstderr: {err}"
        );
        out
    }

    /// One directed-error case: the build must fail and the stderr must
    /// carry `needle`. The panic carries the input snippet + the expected
    /// semantics (CONVENTIONS §2.8).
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

/// Standard negative one-liner: an unannotated contract function body.
fn neg(body: &str) -> String {
    format!("contract C {{ function f() -> u64 {{ {body} }} }}")
}

// ---------------------------------------------------------------------------
// A-positive · legal × every function kind (fixture build)
// ---------------------------------------------------------------------------

#[test]
fn legal_containers_across_function_kinds_build_and_emit_code() {
    let p = Proj::new("legal");
    p.fixture(FIXTURE, "containers_legal.fitsh");
    p.fixture("tests/fixtures/struct-container/ext_swap.fi", "ext_swap.fi");
    let out = p.ok(&["containers_legal.fitsh"]);
    // The kernel line names itself on stdout (the rv64im chain ran).
    assert!(
        out.contains("Calc kernel 'k_pts'"),
        "rv64im kernel must be built and announced: {out}"
    );
    let code = p.artifact("ContainersLegal");
    assert!(
        !code.is_empty(),
        "legal container fixture must emit non-empty .code"
    );
}

// ---------------------------------------------------------------------------
// A-negative · directed errors: grammar of the annotation
// ---------------------------------------------------------------------------

#[test]
fn annotation_grammar_directed_errors() {
    let p = Proj::new("grammar");
    let cases: &[(&str, &str, &str)] = &[
        // (source, needle, expected semantics)
        (
            "contract C { struct S { v: u8 } function f(a: list<list<u8>>) -> u64 { return 0 } }",
            "nested container/tuple type",
            "container element types are flat (plan §3.6 D9): list<list<u8>> rejected",
        ),
        (
            "contract C { function f(a: map<u64, list<u8>>) -> u64 { return 0 } }",
            "nested container",
            "map value slot also flat: map<u64, list<u8>> rejected",
        ),
        (
            &neg("var l: list<map<u64, u64>> = map { } return 0"),
            "nested container",
            "local var annotation position rejects nesting too",
        ),
        (
            "contract C { struct P { x: u64 } function f(a: list<ref P>) -> u64 { return 0 } }",
            "reference-form structs are forbidden inside containers",
            "ref structs have no container element wire (plan §3.6 D9)",
        ),
        (
            "contract C { struct P { x: u64 } function f(a: map<u64, ref P>) -> u64 { return 0 } }",
            "reference-form structs are forbidden inside containers",
            "ref struct in the value slot equally rejected",
        ),
        (
            "contract C { function f(a: map<bool, u64>) -> u64 { return 0 } }",
            "not a valid map key",
            "bool is not a map key scalar (plan §3.6 D9)",
        ),
        (
            "contract C { function f(a: list<nil>) -> u64 { return 0 } }",
            "nil",
            "nil is not a container element type",
        ),
        (
            "contract C { function f(a: list<NoSuch>) -> u64 { return 0 } }",
            "unknown container element type",
            "element must be a scalar or a declared struct",
        ),
        (
            "contract C { function f() -> u64 { var l: list<u64, u64> = list { } return 0 } }",
            "takes exactly one",
            "list<T> arity is exactly one",
        ),
        (
            "contract C { function f() -> u64 { var m: map<u64> = map { } return 0 } }",
            "expected ','",
            "map<K, V> arity is exactly two",
        ),
        (
            "contract C { function f() -> u64 { var l: list<> = list { } return 0 } }",
            "unsupported symbol '<>'",
            "empty angle pair is a tokenizer-level reject",
        ),
        (
            "contract C { function f() -> u64 { var l: list<u64 = list { } return 0 } }",
            "expected '>'",
            "unclosed annotation is directed at the missing '>'",
        ),
        (
            "contract C { function f() -> u64 { var l: list<u64> return 0 } }",
            "must have an initializer",
            "typed container vars need an initializer (no deferred init)",
        ),
        (
            "contract C { function f(x: list) -> bool { return x is list<u64> } }",
            "does not support parameterized container type",
            "`is` takes bare dynamic types only",
        ),
        (
            "contract C { function f(x: ref list<u64>) -> u64 { return 0 } }",
            "exclusive to struct types",
            "`ref` is exclusive to structs (CN22), never to containers",
        ),
        (
            "contract C { function f(a: tuple<u64>) -> u64 { return 0 } }",
            "tuple<T...>",
            "tuple has no <T> generic form",
        ),
        (
            "contract C { function f(a: list<tuple>) -> u64 { return 0 } }",
            "nested container/tuple",
            "tuple is not a flat container element",
        ),
    ];
    for (src, needle, semantics) in cases {
        p.rejects(src, needle, semantics);
    }
}

// ---------------------------------------------------------------------------
// A-negative · directed errors: exact matching (literals, ops, boundaries)
// ---------------------------------------------------------------------------

#[test]
fn exact_match_directed_errors() {
    let p = Proj::new("exact");
    let cases: &[(&str, &str, &str)] = &[
        (
            &neg("var l: list<u64> = list { 1, 2 } return 0"),
            "requires exact type `u64`, got `u8`",
            "list literal elements match exactly, no widening",
        ),
        (
            &neg("var m: map<u64, bytes> = map { 1: \"a\" } return 0"),
            "key #0 requires exact type `u64`, got `u8`",
            "map literal keys match exactly, with the slot index",
        ),
        (
            &neg("var m: map<u64, bytes> = map { 1u64: 2u64 } return 0"),
            "value #0 requires exact type `bytes`, got `u64`",
            "map literal values match exactly",
        ),
        (
            &neg("var l: list<u64> = map { } return 0"),
            "got a `map` literal",
            "list slot rejects a map literal",
        ),
        (
            &neg("var m: map<u64, u64> = list { } return 0"),
            "got a `list` literal",
            "map slot rejects a list literal",
        ),
        (
            "contract C { struct A { x: u64 } struct B { x: u64 } function f() -> u64 { var l: list<A> = list { B { x: 1 } } return 0 } }",
            "requires exact type `A`, got `B`",
            "container elements are nominal: same-shape struct B is not A",
        ),
        (
            "contract C { struct A { x: u64 } function f() -> u64 { var l: list<A> = list { ref A { x: 1 } } return 0 } }",
            "requires exact type `A`, got `ref A`",
            "value/ref forms are distinct nominal types",
        ),
        (
            &neg("var a: list<u8> = list { 1 } var b: list<u64> = a return 0"),
            "no covariance",
            "whole-container assignment has no covariance",
        ),
        (
            &neg("var raw = list { 1u64 } var b: list<u64> = raw return 0"),
            "exact container match required",
            "bare dynamic list cannot satisfy a typed slot without `as`",
        ),
        (
            &neg("var l: list<u64> = list { 1u64 } append(l, 1) return 0"),
            "append() on `list<u64>`: element requires exact type `u64`, got `u8`",
            "append exact element check names the container",
        ),
        (
            &neg("var m: map<u64, u64> = map { } append(m, 1u64) return 0"),
            "`append()` requires a `list`",
            "append is list-only",
        ),
        (
            &neg("var l: list<u64> = list { } insert(l, 0, 1) return 0"),
            "insert() on `list<u64>`: value requires exact type `u64`, got `u8`",
            "insert value exact check",
        ),
        (
            &neg("var l: list<u64> = list { } insert(l, \"k\", 1u64) return 0"),
            "expects an unsigned integer index",
            "list insert index must be uint",
        ),
        (
            &neg("var m: map<u64, bytes> = map { } insert(m, 1, \"a\") return 0"),
            "map key requires exact type `u64`, got `u8`",
            "insert key exact check",
        ),
        (
            &neg("var l: list<u64> = list { 1u64 } l[0] = 2 return 0"),
            "`list<u64>` item assignment requires exact type `u64`, got `u8`",
            "item assignment exact check",
        ),
        (
            &neg("var l: list<u64> = list { 1u64 } l[0] += 1u128 return 0"),
            "widens `u64` with `u128`",
            "compound item arithmetic stays in-width",
        ),
        (
            &neg("var l: list<bytes> = list { \"a\" } l[0] += 1 return 0"),
            "requires a uint element type",
            "`+=` on bytes elements is not arithmetic",
        ),
        (
            &neg("var m: map<u64, u64> = map { } return m[1]"),
            "map key requires exact type `u64`, got `u8`",
            "index-read key exact check",
        ),
        (
            &neg("var m: map<u64, u64> = map { } m[\"k\"] = 1u64 return 0"),
            "map key requires exact type `u64`, got `bytes`",
            "index-assign key exact check",
        ),
        (
            &neg("var m: map<u64, u64> = map { } return has_key(m, 1)"),
            "map key requires exact type `u64`, got `u8`",
            "has_key exact key check",
        ),
        (
            &neg("var m: map<u64, u64> = map { } remove(m, \"k\") return 0"),
            "map key requires exact type `u64`, got `bytes`",
            "remove exact key check",
        ),
        (
            &neg("var l: list<u64> = list { } var k = keys(l) return 0"),
            "`keys()` requires a `map`",
            "keys is map-only",
        ),
        (
            &neg("var m: map<u64, u64> = map { } var x = take_first(m) return 0"),
            "`take_first()` requires a `list`",
            "take_first is list-only",
        ),
        (
            &neg("var a: list<u64> = list { } var b: list<u8> = list { 1 } merge(a, b) return 0"),
            "no covariance",
            "merge needs exact same element type",
        ),
        // splice boundary: the helper's container signature exact-checks the
        // call site (the splice face of the exact law).
        (
            "contract C { function inline h(l: list<u64>) -> u64 { return l[0] } function f() -> u64 { return h(list { 1 }) } }",
            "requires exact type `u64`, got `u8`",
            "splice boundary carries the exact element law to the call site",
        ),
        // external return exact check (compile-time even for bodyless decl).
        (
            "contract C { function external f() -> list<u64> { return list { 1, 2 } } }",
            "requires exact type `u64`, got `u8`",
            "external container return exact check",
        ),
        (
            "contract C { function external f(a: list<u8>) -> list<u64> { return a } }",
            "no covariance",
            "external container return has no covariance",
        ),
    ];
    for (src, needle, semantics) in cases {
        p.rejects(src, needle, semantics);
    }
}

// ---------------------------------------------------------------------------
// A-negative · directed errors: casts and struct-element patch crossing
// ---------------------------------------------------------------------------

#[test]
fn cast_and_patch_directed_errors() {
    let p = Proj::new("cast");
    let cases: &[(&str, &str, &str)] = &[
        (
            "contract C { function f(x: u64) -> u64 { var l = x as list<u64> return 0 } }",
            "cannot cast `u64` to `list<u64>`",
            "impossible cast names both sides",
        ),
        (
            "contract C { struct P { x: u64 } function f(p: P) -> u64 { var l = p as list<u64> return 0 } }",
            "cannot cast `P` to `list<u64>`",
            "struct-to-container cast is impossible",
        ),
        (
            "contract C { function f(l: list<u64>) -> u64 { var m = l as map<u64, u64> return 0 } }",
            "cannot cast `list<u64>` to `map<u64, u64>`",
            "list-to-map retyping is impossible",
        ),
        // container item patch through the struct element keeps the exact
        // field law (container × struct cross).
        (
            "contract C { struct P { x: u64, y: u64 } function f() -> u64 { var pts: list<P> = list { P { x: 1, y: 2 } } pts[0].x = 9 return 0 } }",
            "field write must match the field's type exactly",
            "coll[i].x = v keeps the exact field write law",
        ),
    ];
    for (src, needle, semantics) in cases {
        p.rejects(src, needle, semantics);
    }
    // Nested map in RETURN position: same directed nesting diagnosis, the
    // annotation grammar has no positional exceptions.
    p.rejects(
        "contract C { function f() -> map<u64, map<u64, u64>> { return map { } } }",
        "nested container/tuple type",
        "nested map annotation is diagnosed as nesting (plan §3.6 D9)",
    );
}
