//! Argument types, return types, amount literals and deploy mappings.
//!
//! Driving entries (all public, in-process):
//! - `vm::fitshc::compiler::compile_with_rv64im_flavor_at_opts`;
//! - `vm::fitshc::compiler::compile_with_rv64im_flavor_loaded` (G3's
//!   `--header-check` interaction — the `fitshc build` default posture);
//! - `vm::lang::Tokenizer` (C4's token-level law);
//! - `vm::fitshc::compile` byte faces (C4 amount literals vs hex twins);
//! - `fitshc::testrt_front::prepare_file` (C6's test-track deploy map).
//!
//! Every cell's panic carries the input fragment + the expected semantics;
//! segment counts are asserted so the matrix cannot silently shrink.

use std::path::{Path, PathBuf};
use std::process::Command;

use vm::Token;
use vm::fitshc::compiler::{compile_with_rv64im_flavor_at_opts, compile_with_rv64im_flavor_loaded};
use vm::lang::syntax::GuardLevel;

const PRAGMA: &str = "pragma fitsh 1.0.0";

fn compile_at(level: GuardLevel, src: &str) -> Result<(), String> {
    compile_with_rv64im_flavor_at_opts(
        Some("check_matrix_misc.fitsh"),
        src,
        &[],
        &[],
        &[],
        false,
        &[],
        false,
        level,
        false,
        &[],
        &hacash_params::address_policy(),
    )
    .map(|_| ())
    .map_err(|e| e.to_string())
}

fn must_compile(level: GuardLevel, src: &str, cell: &str) {
    if let Err(e) = compile_at(level, src) {
        panic!("cell [{cell}] must COMPILE; input:\n{src}\nerror: {e}");
    }
}

fn must_err(level: GuardLevel, src: &str, cell: &str, needles: &[&str]) {
    match compile_at(level, src) {
        Ok(_) => panic!("cell [{cell}] must FAIL (needles {needles:?}); input:\n{src}"),
        Err(e) => {
            for n in needles {
                assert!(
                    e.contains(n),
                    "cell [{cell}] error must contain {n:?}; input:\n{src}\nerror: {e}"
                );
            }
        }
    }
}

// ===========================================================================
// literal argument overflow at the framed call boundary
// ===========================================================================

/// k's declared parameter width vs the call argument: `max` fits, `max + 1`
/// overflows (directed error naming the width). u128 has no spellable
/// max+1 — the decimal spelling cannot even tokenize (tokenizer law).
#[test]
fn misc_g8_matrix_argument_widths() {
    let mut ok = 0usize;
    let mut err = 0usize;
    let wrap = |arg: &str| {
        format!(
            "{PRAGMA}\ncontract M {{\n    function k(x: u64) -> u64 {{ return x }}\n    function external run() -> u64 {{ return self.k({arg}) }}\n}}\n"
        )
    };
    // Parameter width sweep via the ARGUMENT's suffix (G8 checks the VALUE
    // against the declared parameter width — the parameter stays u64 here,
    // so the overflow face rides the suffix law instead; the per-width
    // parameter sweep is the next loop). Spellings are strings: the u64
    // overflow value 2^64 itself has no u64 form in Rust.
    for (n, max, over, over_fits_u64) in [
        ("u8", "255", "256", true),
        ("u16", "65535", "65536", true),
        ("u32", "4294967295", "4294967296", true),
        ("u64", "18446744073709551615", "18446744073709551616", false),
    ] {
        // Suffix pins the literal's own width: fitting suffix compiles.
        must_compile(
            GuardLevel::L2,
            &wrap(&format!("{max}{n}")),
            &format!("G8 suffix-fit {n}"),
        );
        ok += 1;
        // The bare literal vs the declared u64 param: within u64 it fits
        // (runtime narrowing); past u64 it is the directed overflow.
        if over_fits_u64 {
            must_compile(
                GuardLevel::L2,
                &wrap(over),
                &format!("G8 bare {over} fits u64"),
            );
            ok += 1;
        } else {
            must_err(
                GuardLevel::L2,
                &wrap(over),
                "G8 bare past-u64 overflows param",
                &["overflows", "'u64'"],
            );
            err += 1;
        }
    }
    // Per-width parameter sweep: k_w(max) fits, k_w(max+1) overflows.
    for (w, max, over) in [
        ("u8", "255", "256"),
        ("u16", "65535", "65536"),
        ("u32", "4294967295", "4294967296"),
    ] {
        let src = |arg: &str| {
            format!(
                "{PRAGMA}\ncontract M {{\n    function k(x: {w}) -> u64 {{ return x as u64 }}\n    function external run() -> u64 {{ return self.k({arg}) }}\n}}\n"
            )
        };
        must_compile(GuardLevel::L2, &src(max), &format!("G8 param {w} max fits"));
        ok += 1;
        must_err(
            GuardLevel::L2,
            &src(over),
            &format!("G8 param {w} max+1 overflows"),
            &["overflows", &format!("'{w}'")],
        );
        err += 1;
    }
    assert_eq!((ok, err), (10, 4), "the G8 width sweep drifted");
    println!("misc_g8_widths: {ok} fitting + {err} overflow cells");
}

/// G8's corner faces: the value fails under a suffix too; second-parameter
/// positions are checked; variable narrowing stays a runtime matter; the
/// negative literal form is a SYNTAX rejection.
#[test]
fn misc_g8_corners() {
    // Suffixed value overflow (300u32 into u8).
    must_err(
        GuardLevel::L2,
        &format!(
            "{PRAGMA}\ncontract M {{\n    function k(x: u8) -> u64 {{ return x as u64 }}\n    function external run() -> u64 {{ return self.k(300u32) }}\n}}\n"
        ),
        "G8 suffix 300u32 into u8",
        &["overflows", "'u8'"],
    );
    // Second-parameter position.
    must_err(
        GuardLevel::L2,
        &format!(
            "{PRAGMA}\ncontract M {{\n    function pair(a: u64, b: u16) -> u64 {{ return a + b as u64 }}\n    function external run() -> u64 {{ return self.pair(1, 70000) }}\n}}\n"
        ),
        "G8 second param",
        &["call argument 2", "overflows"],
    );
    // Variable narrowing stays legal.
    must_compile(
        GuardLevel::L2,
        &format!(
            "{PRAGMA}\ncontract M {{\n    function k(x: u8) -> u64 {{ return x as u64 }}\n    function external run(v: u64) -> u64 {{ return self.k(v as u8) }}\n}}\n"
        ),
        "G8 variable narrowing",
    );
    // The negative literal form is a syntax rejection, not a value check.
    must_err(
        GuardLevel::L2,
        &format!(
            "{PRAGMA}\ncontract M {{\n    function k(x: u8) -> u64 {{ return x as u64 }}\n    function external run() -> u64 {{ return self.k(-1) }}\n}}\n"
        ),
        "G8 negative literal arg",
        &["cannot start expression"],
    );
    println!("misc_g8_corners: 4 cells (suffix, position 2, narrowing, negative-syntax)");
}

// ===========================================================================
// builtin slots with a UNIQUE declared type
// ===========================================================================

#[test]
fn misc_g9_matrix_builtin_slots() {
    let mut ok = 0usize;
    let mut err = 0usize;
    let run = |body: &str, ret: &str| {
        format!("{PRAGMA}\ncontract M {{\n    function external f() -> {ret} {{ {body} }}\n}}\n")
    };
    // The bytes-base family: `size`/`byte` slot 1 is uniquely bytes.
    for (label, body, ok_face) in [
        (
            "size literal bytes",
            "var n = size(\"hello\") return n",
            true,
        ),
        ("size uint literal", "var n = size(1u64) return n", false),
        ("size uint param", "var n = size(v) return n", false),
        ("byte bool slot1", "var b = byte(true, 0) return b", false),
        ("byte bytes slot1", "var b = byte(\"xy\", 0) return b", true),
    ] {
        let src = match ok_face && label.contains("param") {
            true => format!(
                "{PRAGMA}\ncontract M {{\n    function external f(v: bytes) -> u64 {{ {body} }}\n}}\n"
            ),
            false => run(body, "u64"),
        };
        let src = if label == "size uint param" {
            format!(
                "{PRAGMA}\ncontract M {{\n    function external f(v: u64) -> u64 {{ {body} }}\n}}\n"
            )
        } else {
            src
        };
        let cell = format!("G9 {label}");
        if ok_face {
            must_compile(GuardLevel::L2, &src, &cell);
            ok += 1;
        } else {
            must_err(GuardLevel::L2, &src, &cell, &["expects 'bytes'"]);
            err += 1;
        }
    }
    // The cut family: the COUNT rides slot 1, the buffer slot 2.
    must_compile(
        GuardLevel::L2,
        &run("return buf_left(1, \"abcdef\")", "bytes"),
        "G9 buf_left count,bytes",
    );
    ok += 1;
    must_err(
        GuardLevel::L2,
        &run("return buf_right(1, 7u8)", "bytes"),
        "G9 buf_right uint buffer",
        &["'buf_right()' argument 2 expects 'bytes'"],
    );
    err += 1;
    // Multi-type slots stay unchecked: length/clone take containers of any
    // shape — no unique slot law.
    must_compile(
        GuardLevel::L2,
        &run(
            "var l = list { 1u64 } var m = map { 1u64: 2u64 } var n = length(l) var c = clone(m) return n",
            "u64",
        ),
        "G9 multi-type slots unchecked",
    );
    ok += 1;
    assert_eq!(
        (ok, err),
        (4, 4),
        "the G9 segment drifted (4 ok + 4 directed)"
    );
    println!("misc_g9: {ok} pass cells + {err} directed-error cells");
}

// ===========================================================================
// scalar return typing, nil nulls, container exact, cross-cluster
// ===========================================================================

#[test]
fn misc_g1_scalar_return_faces() {
    // The headline: -> u64 { return "x" } names both the expected and the
    // got type.
    must_err(
        GuardLevel::L2,
        &format!(
            "{PRAGMA}\ncontract M {{\n    function external f() -> u64 {{ return \"x\" }}\n}}\n"
        ),
        "G1 bytes for u64",
        &["return value expects 'u64'", "got 'bytes'"],
    );
    // Same-cluster narrowing return keeps compiling.
    must_compile(
        GuardLevel::L2,
        &format!(
            "{PRAGMA}\ncontract M {{\n    function external f() -> u64 {{ return 1u8 }}\n}}\n"
        ),
        "G1 same-cluster narrowing",
    );
    println!("misc_g1_scalar: 2 cells");
}

/// `return nil` is the null value of every slot type — compatible at every
/// guard level (4 types × 4 levels = 16 cells).
#[test]
fn misc_g2_nil_return_matrix() {
    let mut cells = 0usize;
    for ty in ["address", "bytes", "bool", "u64"] {
        let src =
            format!("{PRAGMA}\ncontract M {{ function external f() -> {ty} {{ return nil }} }}\n");
        for level in [
            GuardLevel::L0,
            GuardLevel::L1,
            GuardLevel::L2,
            GuardLevel::L3,
        ] {
            must_compile(level, &src, &format!("G2 nil -> {ty} at {level:?}"));
            cells += 1;
        }
    }
    assert_eq!(cells, 16, "the nil matrix must stay 16 cells");
    println!("misc_g2_nil: {cells} nil-compatibility cells");
}

#[test]
fn misc_g2_cross_cluster_return_faces() {
    // Unarmed boundary (L0) still fails the cross-cluster return.
    must_err(
        GuardLevel::L0,
        &format!(
            "{PRAGMA}\ncontract M {{\n    function external f() -> u64 {{ return \"x\" }}\n}}\n"
        ),
        "G2 cross-cluster at L0",
        &["cross-cluster return"],
    );
    // Instance-internal (state-isolated at L2) fails the same way.
    must_err(
        GuardLevel::L2,
        &format!(
            "{PRAGMA}\ncontract M {{\n    function helper() -> u64 {{ return \"x\" }}\n    function external run() -> u64 {{ return self.helper() }}\n}}\n"
        ),
        "G2 instance internal",
        &["cross-cluster return"],
    );
    println!("misc_g2_cross: 2 directed-error cells");
}

#[test]
fn misc_g1_container_and_struct_exact_faces() {
    // Container exact: list<u8> does not satisfy list<u64>.
    must_err(
        GuardLevel::L0,
        &format!(
            "{PRAGMA}\ncontract M {{\n    function external f() -> list<u64> {{\n        var l: list<u8> = list {{ 1u8 }}\n        return l\n    }}\n}}\n"
        ),
        "G1 container exact mismatch",
        &["list<u64>"],
    );
    must_compile(
        GuardLevel::L0,
        &format!(
            "{PRAGMA}\ncontract M {{\n    function external f() -> list<u8> {{\n        var l: list<u8> = list {{ 1u8 }}\n        return l\n    }}\n}}\n"
        ),
        "G1 container exact twin",
    );
    // Nominal struct mismatch: shape-identical structs stay nominal.
    must_err(
        GuardLevel::L0,
        &format!(
            "{PRAGMA}\ncontract M {{\n    struct Point {{ x: u64, y: u64 }}\n    struct Vec2 {{ x: u64, y: u64 }}\n    function external f(q: ref Vec2) -> Point {{ return q }}\n}}\n"
        ),
        "G1 nominal mismatch",
        &["nominal struct mismatch"],
    );
    println!("misc_g1_exact: 3 cells (container err+ok, nominal err)");
}

// ===========================================================================
// framed call-argument checks vs the --header-check master switch
// ===========================================================================

fn compile_loaded(enabled: bool, src: &str) -> Result<(), String> {
    let (tokens, spans) = vm::lang::Tokenizer::new(src.as_bytes(), hacash_params::address_policy())
        .parse_with_spans()
        .map_err(|e| e.to_string())?;
    compile_with_rv64im_flavor_loaded(
        Some("check_matrix_g3.fitsh"),
        src,
        vm::fitshc::LoadedCompile {
            files: Vec::new(),
            file_lines: Vec::new(),
            tokens,
            spans,
            only: None,
            header_checks_enabled: enabled,
        },
        &[],
        &[],
        &[],
        true,
        &[],
        false,
        GuardLevel::L2,
        false,
        &[],
        &hacash_params::address_policy(),
    )
    .map(|_| ())
    .map_err(|e| e.to_string())
}

#[test]
fn misc_g3_header_check_interaction_matrix() {
    let mut ok = 0usize;
    let mut err = 0usize;
    // ARGUMENT checks run with the switch OFF (the build default).
    let cross_arg = format!(
        "{PRAGMA}\ncontract M {{\n    function f(x: u64) -> u64 {{ return x }}\n    function external run() -> u64 {{ return self.f(true) }}\n}}\n"
    );
    match compile_loaded(false, &cross_arg) {
        Ok(_) => panic!("cell [G3 cross-arg switch-off] must FAIL"),
        Err(e) => assert!(e.contains("cross-cluster"), "G3 cross-arg switch-off: {e}"),
    }
    err += 1;
    // Arity rides the same table.
    let arity = format!(
        "{PRAGMA}\ncontract M {{\n    function f(x: u64, y: u64) -> u64 {{ return x + y }}\n    function external run() -> u64 {{ return self.f(1) }}\n}}\n"
    );
    match compile_loaded(false, &arity) {
        Ok(_) => panic!("cell [G3 arity switch-off] must FAIL"),
        Err(e) => assert!(
            e.contains("declares 2 parameter(s) but is called with 1"),
            "G3 arity switch-off: {e}"
        ),
    }
    err += 1;
    // G8 rides the switch-off table too.
    let overflow = format!(
        "{PRAGMA}\ncontract M {{\n    function k(x: u8) -> u64 {{ return x as u64 }}\n    function external run() -> u64 {{ return self.k(300) }}\n}}\n"
    );
    match compile_loaded(false, &overflow) {
        Ok(_) => panic!("cell [G8 via switch-off] must FAIL"),
        Err(e) => assert!(e.contains("overflows"), "G8 via switch-off: {e}"),
    }
    err += 1;
    // The NAME check keeps its master switch: silent when off, directed on.
    let unknown_name = format!(
        "{PRAGMA}\ncontract M {{\n    function f(x: u64) -> u64 {{ return x }}\n    function external run() -> u64 {{ return self.nosuch(1) }}\n}}\n"
    );
    compile_loaded(false, &unknown_name)
        .unwrap_or_else(|e| panic!("G3 unknown name with switch off must stay silent: {e}"));
    ok += 1;
    match compile_loaded(true, &unknown_name) {
        Ok(_) => panic!("cell [G3 unknown name switch-on] must FAIL"),
        Err(e) => assert!(
            e.contains("not found in this contract"),
            "G3 unknown name switch-on: {e}"
        ),
    }
    err += 1;
    // Correct call with the switch off compiles.
    let correct = format!(
        "{PRAGMA}\ncontract M {{\n    function f(x: u64) -> u64 {{ return x }}\n    function external run() -> u64 {{ return self.f(1) }}\n}}\n"
    );
    compile_loaded(false, &correct)
        .unwrap_or_else(|e| panic!("G3 correct call switch-off must compile: {e}"));
    ok += 1;
    assert_eq!(
        (ok, err),
        (2, 4),
        "the G3 segment drifted (silent unknown-name + correct call pass; cross/arity/overflow/switch-on-name fail)"
    );
    println!("misc_g3: {ok} pass cells + {err} directed-error cells (switch-off posture)");
}

// ===========================================================================
// the amount-literal matrix (token-level + compile byte faces)
// ===========================================================================

fn toks(src: &str) -> Vec<Token> {
    vm::lang::Tokenizer::new(src.as_bytes(), hacash_params::address_policy())
        .parse()
        .unwrap_or_else(|e| panic!("tokenize '{src}': {e}"))
}

fn expect_amount_bytes(src: &str, want_hex: &str, cell: &str) {
    let ts = toks(src);
    assert_eq!(ts.len(), 1, "cell [{cell}]: one token, got {ts:?}");
    assert!(
        matches!(&ts[0], Token::Bytes(b) if hex::encode(b) == want_hex),
        "cell [{cell}]: want Bytes 0x{want_hex}, got {:?}",
        ts[0]
    );
}

fn expect_tokenize_err(src: &str, cell: &str, needles: &[&str]) {
    match vm::lang::Tokenizer::new(src.as_bytes(), hacash_params::address_policy()).parse() {
        Ok(ts) => panic!("cell [{cell}] must fail to tokenize; got {ts:?}"),
        Err(e) => {
            for n in needles {
                assert!(
                    e.to_string().contains(n),
                    "cell [{cell}] error must contain {n:?}; error: {e}"
                );
            }
        }
    }
}

#[test]
fn misc_c4_matrix_unit_faces() {
    let mut cells = 0usize;
    // Six units × the canonical Amount encoding (1 unit each + shared
    // hac/mei exponent + zero + trailing-zero canonicalization).
    for (face, hex) in [
        ("1hac", "f80101"),
        ("1mei", "f80101"),
        ("1zhu", "f00101"),
        ("1shuo", "e80101"),
        ("1ai", "e00101"),
        ("1miao", "d80101"),
        ("0hac", "0000"),
        ("0miao", "0000"),
        ("10hac", "f90101"),
        ("549mei", "f8020225"),
        ("1_000mei", "fb0101"),
        ("00100hac", "fa0101"),
    ] {
        expect_amount_bytes(face, hex, &format!("C4 unit {face}"));
        cells += 1;
    }
    assert_eq!(cells, 12, "the unit-face segment must stay 12 cells");
    println!("misc_c4_units: {cells} canonical-encoding cells");
}

#[test]
fn misc_c4_matrix_exponent_faces() {
    let mut ok = 0usize;
    let mut err = 0usize;
    // The h<N> boundaries: 0 and 255 legal, 256+ directed.
    for (face, hex) in [
        ("1h0", "000101"),
        ("1h255", "ff0101"),
        ("5h248", "f80105"),
        ("1_000h240", "f30101"),
    ] {
        expect_amount_bytes(face, hex, &format!("C4 exponent {face}"));
        ok += 1;
    }
    for face in ["1h256", "1h999"] {
        expect_tokenize_err(
            face,
            &format!("C4 exponent {face} overflows"),
            &["amount literal", &format!("amount unit invalid")],
        );
        err += 1;
    }
    assert_eq!((ok, err), (4, 2), "the exponent segment drifted");
    println!("misc_c4_exponents: {ok} legal + {err} directed cells (h0/h255 boundaries)");
}

#[test]
fn misc_c4_matrix_case_and_trailing_laws() {
    let mut cells = 0usize;
    // Only lowercase units are faces; identifier-shaped tails defeat it —
    // every violator answers the PLAIN-NUMBER error, never an amount error.
    for src in ["100HAC", "1Mei", "1MIAO", "1hAC", "1h240U8"] {
        expect_tokenize_err(
            src,
            &format!("C4 case {src}"),
            &[&format!("integer type parse failed for '{src}'")],
        );
        let err = vm::lang::Tokenizer::new(src.as_bytes(), hacash_params::address_policy())
            .parse()
            .unwrap_err()
            .to_string();
        assert!(
            !err.contains("amount literal"),
            "cell [C4 case {src}] must not be an amount face: {err}"
        );
        cells += 1;
    }
    for src in ["1hacu8", "1hac_x", "1hac123", "1h2_4", "1h240u8", "1h240x"] {
        expect_tokenize_err(
            src,
            &format!("C4 tail {src}"),
            &["integer type parse failed"],
        );
        cells += 1;
    }
    assert_eq!(cells, 11, "the case/tail segment must stay 11 cells");
    println!("misc_c4_case_tail: {cells} plain-number-error cells");
}

#[test]
fn misc_c4_matrix_mantissa_width_boundary() {
    // The Amount representation range ±1: 305 nines encode, 306 refuse.
    let nines = |n: usize| "9".repeat(n);
    let ok_face = format!("{}h240", nines(305));
    assert!(
        vm::lang::Tokenizer::new(ok_face.as_bytes(), hacash_params::address_policy())
            .parse()
            .is_ok(),
        "305 nines at h240 must encode (the representation boundary)"
    );
    let over_face = format!("{}h240", nines(306));
    expect_tokenize_err(
        &over_face,
        "C4 mantissa 306 nines",
        &["Amount is too wide."],
    );
    println!("misc_c4_mantissa: 2 boundary cells (305 ok / 306 too wide)");
}

#[test]
fn misc_c4_matrix_retired_tight_form() {
    let mut cells = 0usize;
    // Every tight `value:unit` shape — including the former error families
    // (sub-zhu precision, illegal unit, u64 landing, zhu overflow) —
    // answers the retirement error naming BOTH new spellings.
    for src in [
        "100:248",
        "1:240",
        "1_000:248",
        "0:248",
        "549:244",
        "1:239",
        "100:300",
        "1:0",
        "18446744073709551615:240",
        "340282366920938463463374607431768211456:240",
    ] {
        expect_tokenize_err(
            src,
            &format!("C4 retired {src}"),
            &[&format!("amount literal '{src}' is retired"), "hac", "h<N>"],
        );
        cells += 1;
    }
    // The hint spells the exact replacements for the canonical example.
    let err = vm::lang::Tokenizer::new(b"100:248" as &[u8], hacash_params::address_policy())
        .parse()
        .unwrap_err()
        .to_string();
    assert!(err.contains("100hac") && err.contains("100h248"), "{err}");
    cells += 1;
    assert_eq!(cells, 11, "the retirement segment must stay 11 cells");
    println!("misc_c4_retired: {cells} retirement cells");
}

#[test]
fn misc_c4_matrix_colon_fallbacks_and_map_ambiguity() {
    let mut cells = 0usize;
    // Spaced forms keep the legacy Integer Colon Integer triple.
    for src in ["100 : 248", "100: 248", "100 :248"] {
        let ts = toks(src);
        assert_eq!(ts.len(), 3, "cell [C4 spaced {src}]: got {ts:?}");
        assert!(
            matches!(
                &ts[..],
                [
                    Token::Integer(_),
                    Token::Keyword(vm::KwTy::Colon),
                    Token::Integer(_)
                ]
            ),
            "cell [C4 spaced {src}]: want Integer Colon Integer, got {ts:?}"
        );
        cells += 1;
    }
    // Boundary fallbacks: suffixed mantissa / dotted / letter tails keep
    // the legacy stream; a hex mantissa rides the Bytes path.
    let ts = toks("100u64:248");
    assert!(matches!(&ts[0], Token::IntegerWithSuffix(_, _)), "{ts:?}");
    cells += 1;
    for src in ["100:248u8", "1:2.5"] {
        let ts = toks(src);
        assert!(
            matches!(
                &ts[..],
                [Token::Integer(_), Token::Keyword(vm::KwTy::Colon), ..]
            ),
            "cell [C4 legacy {src}]: got {ts:?}"
        );
        cells += 1;
    }
    expect_tokenize_err(
        "1:2abc",
        "C4 letter tail",
        &["integer type parse failed for '2abc'"],
    );
    cells += 1;
    let ts = toks("0x1f:248");
    assert!(matches!(&ts[0], Token::Bytes(_)), "{ts:?}");
    cells += 1;
    // Map-literal ambiguity resolution: a SPACED `1: 2` inside a map stays
    // a map literal (compiles); a TIGHT `100:248` inside a map is claimed
    // by the amount law and answers the retirement error.
    must_compile(
        GuardLevel::L2,
        &format!(
            "{PRAGMA}\ncontract M {{\n    function external f() -> u64 {{\n        var m = map {{ 1: 2 }}\n        return 1\n    }}\n}}\n"
        ),
        "C4 map spaced key compiles",
    );
    cells += 1;
    must_err(
        GuardLevel::L2,
        &format!(
            "{PRAGMA}\ncontract M {{\n    function external f() -> u64 {{\n        var m = map {{ 100:248 }}\n        return 1\n    }}\n}}\n"
        ),
        "C4 map tight key retired",
        &["amount literal '100:248' is retired"],
    );
    cells += 1;
    assert_eq!(
        cells, 10,
        "the fallback/ambiguity segment must stay 10 cells"
    );
    println!("misc_c4_colon_map: {cells} cells");
}

/// The compile-time face: an amount literal compiles byte-identically to
/// the hex bytes literal of the same canonical encoding.
#[test]
fn misc_c4_matrix_compile_byte_faces() {
    let sto_of = |body: &str| {
        let src = format!(
            "{PRAGMA}\ncontract M {{\n    function external f() -> bytes {{ {body} }}\n}}\n"
        );
        let out = vm::fitshc::compile(&src, &hacash_params::address_policy())
            .unwrap_or_else(|e| panic!("compile failed for `{body}`: {e}"));
        out.0
            .into_sto()
            .userfuncs
            .iter()
            .find(|f| f.sign.0 == vm::calc_func_sign("f"))
            .expect("f userfunc")
            .code_stuff
            .data
            .to_vec()
    };
    let mut cells = 0usize;
    for (face, hexlit) in [
        ("100hac", "0xfa0101"),
        ("1mei", "0xf80101"),
        ("1zhu", "0xf00101"),
        ("1shuo", "0xe80101"),
        ("1ai", "0xe00101"),
        ("1miao", "0xd80101"),
        ("0hac", "0x0000"),
        ("5h248", "0xf80105"),
        ("1h240", "0xf00101"),
        ("1h0", "0x000101"),
    ] {
        let a = sto_of(&format!("return {face}"));
        let b = sto_of(&format!("return {hexlit}"));
        assert_eq!(
            a, b,
            "cell [C4 compile {face}] must byte-equal its hex twin {hexlit}"
        );
        cells += 1;
    }
    assert_eq!(cells, 10, "the compile-face segment must stay 10 cells");
    println!("misc_c4_compile: {cells} byte-equal cells");
}

// ===========================================================================
// the test-track deploy mapping matrix
// ===========================================================================

fn scratch_dir(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!(
        "check-matrix-c6-{tag}-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("clock")
            .as_nanos()
    ));
    std::fs::create_dir_all(&d).expect("scratch dir");
    d
}

fn prepare(entry: &Path, state: &str) -> Result<(), String> {
    fitshc::testrt_front::prepare_file(entry, state, &hacash_params::address_policy()).map(|_| ())
}

fn must_prepare_err(entry: &Path, cell: &str, needles: &[&str]) {
    match prepare(entry, "{}") {
        Ok(_) => panic!("cell [{cell}] must FAIL; entry: {}", entry.display()),
        Err(e) => {
            for n in needles {
                assert!(
                    e.contains(n),
                    "cell [{cell}] error must contain {n:?}; error: {e}"
                );
            }
        }
    }
}

fn write_entry(dir: &Path, name: &str, body: &str) -> PathBuf {
    let p = dir.join(name);
    std::fs::write(&p, format!("{PRAGMA}\n{body}")).expect("write entry");
    p
}

/// The parse-level deploy map faces: slot grammar, retired key, duplicate
/// keys, built-in key precedence over case-lookalike bindings.
#[test]
fn misc_c6_matrix_parse_faces() {
    let mut cells = 0usize;
    let dir = scratch_dir("parse");
    for (tag, body, needles) in [
        (
            "gas-retired",
            "debug s { account a = \"p\"\n deploy C = { by: a, gas: 1 } }",
            vec!["map key 'gas' is retired", "write 'gas_max'"],
        ),
        (
            "gas_max-empty",
            "debug s { account a = \"p\"\n deploy C = { by: a, gas_max: , construct: 0x } }",
            vec!["gas_max expects an integer"],
        ),
        (
            "gas_max-bytes",
            "debug s { account a = \"p\"\n deploy C = { by: a, gas_max: 0x } }",
            vec!["gas_max expects an integer"],
        ),
        (
            "gas_max-unknown-const",
            "debug s { account a = \"p\"\n deploy C = { by: a, gas_max: NOPE } }",
            vec!["is not a declared const"],
        ),
        (
            "gas_max-bytes-const",
            "debug s { account a = \"p\"\n const S = \"xx\"\n deploy C = { by: a, gas_max: S } }",
            vec!["expects an integer const"],
        ),
        (
            "dup-by",
            "debug s { account a = \"p\"\n deploy C = { by: a, by: a, gas_max: 1 } }",
            vec!["duplicate map key 'by'"],
        ),
        (
            "dup-gas_max",
            "debug s { account a = \"p\"\n deploy C = { by: a, gas_max: 1, gas_max: 2 } }",
            vec!["duplicate map key 'gas_max'"],
        ),
        (
            "construct-integer",
            "debug s { account a = \"p\"\n deploy C = { by: a, construct: 5 } }",
            vec!["construct expects bytes"],
        ),
        (
            "src-integer",
            "debug s { account a = \"p\"\n deploy C = { src: 5, by: a } }",
            vec!["src expects a source-name string"],
        ),
    ] {
        let entry = write_entry(&dir, &format!("{tag}.test.fitsh"), body);
        must_prepare_err(&entry, &format!("C6 parse {tag}"), &needles);
        cells += 1;
    }
    // Built-in keys win by match order; binding names keep their spelling
    // (`Src` is a binding, not the built-in): the parse passes and the run
    // answers the RESOLUTION error instead of the retired-key error.
    let entry = write_entry(
        &dir,
        "binding-case.test.fitsh",
        "debug s { account a = \"p\"\n deploy C = { by: a, gas_max: 1, Src: 5 } }",
    );
    must_prepare_err(
        &entry,
        "C6 binding Src keeps its spelling",
        &["no same-file contract"],
    );
    cells += 1;
    // Unknown `by` account: directed at the plan level.
    let entry = write_entry(
        &dir,
        "by-unknown.test.fitsh",
        "debug s { account a = \"p\"\n deploy C = { by: nosuch, gas_max: 1 } }",
    );
    must_prepare_err(
        &entry,
        "C6 unknown by account",
        &["unknown account 'nosuch' for deploy"],
    );
    cells += 1;
    std::fs::remove_dir_all(&dir).ok();
    assert_eq!(cells, 11, "the C6 parse segment must stay 11 cells");
    println!("misc_c6_parse: {cells} directed-error cells (incl. case-sensitivity proof)");
}

/// The resolution faces: the three legal `src` spellings, the subdirectory
/// stem, the bad extension, the not-found enumeration. Success cells ride a
/// funded state + a sibling contract compiled through the planner.
#[test]
fn misc_c6_matrix_resolution_faces() {
    let dir = scratch_dir("resolve");
    let contract = "pragma fitsh 1.0.0\ncontract C { function external f() { } }\n";
    std::fs::create_dir_all(dir.join("sub")).expect("sub dir");
    std::fs::write(dir.join("c.fitsh"), contract).expect("c.fitsh");
    std::fs::write(dir.join("sub/c.fitsh"), contract).expect("sub/c.fitsh");
    // A valid .code container: built once via the fitshc CLI (the artifact
    // bytes are what a `.code` deploy loads raw).
    let build_dir = scratch_dir("resolve-build");
    std::fs::write(build_dir.join("c.fitsh"), contract).expect("build src");
    let out = Command::new(PathBuf::from(env!("CARGO_BIN_EXE_fitshc")))
        .args(["--address-policy", "35:0:1:5"])
        .arg("build")
        .arg(build_dir.join("c.fitsh"))
        .arg("--target")
        .arg(build_dir.join("target"))
        .output()
        .expect("spawn fitshc build");
    assert_eq!(
        out.status.code(),
        Some(0),
        "building the .code fixture: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let code_bytes = std::fs::read(build_dir.join("target").join("release").join("C.code"))
        .expect("C.code artifact");
    std::fs::write(dir.join("e.code"), &code_bytes).expect("e.code");

    const STATE: &str = r#"{
    "height": 100000,
    "author": "1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9",
    "addr": { "Anchor": "1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9" },
    "balances": { "alice": { "hac": "100:248", "sat": 1000 } },
    "storage": {}
}"#;

    let mut ok = 0usize;
    let mut err = 0usize;
    // The three legal spellings + the subdirectory stem.
    for (tag, src_slot) in [
        ("stem", "\"c\""),
        ("exact-fitsh", "\"c.fitsh\""),
        ("exact-code", "\"e.code\""),
        ("subdir-stem", "\"sub/c\""),
    ] {
        let entry = write_entry(
            &dir,
            &format!("ok-{tag}.test.fitsh"),
            &format!(
                "debug s {{\n    account alice = \"h1-alice-pass\"\n    deploy C = {{ src: {src_slot}, by: alice, gas_max: 1 }}\n    function tx_ok() {{ assert true }}\n}}"
            ),
        );
        match prepare(&entry, STATE) {
            Ok(_) => ok += 1,
            Err(e) => panic!("cell [C6 resolve {tag}] must prepare; error: {e}"),
        }
    }
    // The bad extension names itself and the fix.
    let entry = write_entry(
        &dir,
        "bad-ext.test.fitsh",
        "debug s { account a = \"p\"\n deploy C = { src: \"c.txt\", by: a } }",
    );
    must_prepare_err(
        &entry,
        "C6 bad extension",
        &["has extension '.txt'", "write a stem"],
    );
    err += 1;
    // A missing stem lists every searched path.
    let entry = write_entry(
        &dir,
        "missing-stem.test.fitsh",
        "debug s { account a = \"p\"\n deploy C = { src: \"zz\", by: a } }",
    );
    must_prepare_err(
        &entry,
        "C6 missing stem",
        &["no '", "zz.fitsh", "zz.code", "a stem tries"],
    );
    err += 1;
    // No src at all: the fallback enumeration.
    let entry = write_entry(
        &dir,
        "no-src.test.fitsh",
        "debug s { account a = \"p\"\n deploy E = { by: a, gas_max: 1 } }",
    );
    must_prepare_err(
        &entry,
        "C6 no src",
        &["no same-file contract", "E.fitsh", "E.code"],
    );
    err += 1;
    std::fs::remove_dir_all(&dir).ok();
    std::fs::remove_dir_all(&build_dir).ok();
    assert_eq!((ok, err), (4, 3), "the C6 resolution segment drifted");
    println!("misc_c6_resolve: {ok} success cells + {err} directed-error cells");
}

/// Grand total: the misc matrix denominator.
#[test]
fn misc_matrix_total_cell_count_is_pinned() {
    let total = 14 // G8 width sweep (10 ok + 4 err)
        + 4 // G8 corners (1 ok + 3 err)
        + 8 // G9 (4 ok + 4 err)
        + 2 // G1 scalar (1 ok + 1 err)
        + 16 // G2 nil (all ok)
        + 2 // G2 cross-cluster (all err)
        + 3 // G1 exact (2 ok + 1 err)
        + 6 // G3 (2 ok + 4 err)
        + 12 // C4 units (all ok)
        + 6 // C4 exponents (4 ok + 2 err)
        + 11 // C4 case/tail (all err)
        + 2 // C4 mantissa (1 ok + 1 err)
        + 11 // C4 retired (all err)
        + 10 // C4 colon fallbacks + map (8 ok + 2 err)
        + 10 // C4 compile faces (all ok)
        + 11 // C6 parse (all err)
        + 7; // C6 resolve (4 ok + 3 err)
    assert_eq!(
        total, 135,
        "the misc matrix denominator drifted — re-check the lane log's quadruple count"
    );
}
