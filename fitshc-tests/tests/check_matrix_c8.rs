//! H5 lane C — the C8 named-constant MATRIX (plan H5 item 3 / campaign
//! hard-h5 task C), table-driven through the public `vm::fitshc` entries.
//!
//! The law (vm/src/fitshc/c8_const_tests.rs + expr.rs `combine_uint_literals`,
//! quoted here as the spec):
//! - use sites KEEP: a constant reference is a read-only variable face
//!   (`IRNodeConstRef`) — never a fold participant; the comparison
//!   width-alignment casts survive; provable runtime faults on constant
//!   pairs are WARNINGS, never errors;
//! - definition sites EVALUATE: the shared C3 math folds the expression,
//!   cross-constant references substitute the earlier constant's value
//!   (a not-yet-declared name is "unknown const"), bytes `++` chains fold
//!   to ONE bytes literal, the declared width range-checks the value, and
//!   a value-less constant must carry a type annotation.
//!
//! Every OK cell is byte-pinned against its programmatically-derived twin;
//! every error/warning cell's panic carries the input fragment + the
//! expected semantics. Quadrant counts are asserted.

use vm::fitshc::compiler::{compile_with_rv64im_flavor_at_opts, compile_with_warnings};
use vm::lang::syntax::GuardLevel;

const PRAGMA: &str = "pragma fitsh 1.0.0";

fn compile_flavor(src: &str) -> Result<vm::contract::ContractSto, String> {
    compile_with_rv64im_flavor_at_opts(
        Some("check_matrix_c8.fitsh"),
        src,
        &[],
        &[],
        &[],
        false,
        &[],
        false,
        GuardLevel::L2,
        false,
        &[],
    )
    .map(|out| out.release.0.into_sto())
    .map_err(|e| e.to_string())
}

fn warnings(src: &str) -> Vec<String> {
    match compile_with_warnings(src) {
        Ok((_, warnings)) => warnings,
        Err(e) => panic!("expected compile success for:\n{src}\nerror: {e}"),
    }
}

fn must_compile(src: &str, cell: &str) {
    if let Err(e) = compile_flavor(src) {
        panic!("cell [{cell}] must COMPILE; input:\n{src}\nerror: {e}");
    }
}

fn must_err(src: &str, cell: &str, needle: &str) {
    match compile_flavor(src) {
        Ok(_) => panic!("cell [{cell}] must FAIL ({needle}); input:\n{src}"),
        Err(e) => assert!(
            e.contains(needle),
            "cell [{cell}] error must contain {needle:?}; input:\n{src}\nerror: {e}"
        ),
    }
}

fn function_code(sto: &vm::contract::ContractSto, cell: &str) -> Vec<u8> {
    sto.userfuncs
        .iter()
        .find(|f| f.sign.0 == vm::calc_func_sign("f"))
        .unwrap_or_else(|| panic!("cell [{cell}]: function f missing"))
        .code_stuff
        .data
        .to_vec()
}

fn count_window(code: &[u8], window: &[u8]) -> usize {
    code.windows(window.len())
        .filter(|w| **w == *window)
        .count()
}

/// Contract with `decls` (const lines) and a `body` for `f`.
fn wrap(decls: &str, body: &str, ret: &str) -> String {
    format!(
        "{PRAGMA}\ncontract A {{\n{decls}\n    function external f() -> {ret} {{ {body} }}\n}}\n"
    )
}

// ---------------------------------------------------------------------------
// SEG1 — the use-site Keep law: `N <op> …` keeps the const's push chain, the
// other operand, and the runtime op; a bare `N` is byte-transparent.
// ---------------------------------------------------------------------------

/// Const values whose folded definition face pushes `PU8 v` (4..=255).
const SMALL_VALS: [u64; 3] = [7, 100, 255];
const ARITH_OPS: [&str; 6] = ["+", "-", "*", "/", "%", "**"];

#[test]
fn c8_matrix_use_sites_keep_the_const_chain() {
    let mut cells = 0usize;
    for v in SMALL_VALS {
        let decls = format!("    const N = {v}");
        for op in ARITH_OPS {
            // const × literal: the const's chain AND the literal survive —
            // the runtime op must still be emitted (a fold would drop it).
            let src = wrap(&decls, &format!("return N {op} 1"), "u64");
            let cell = format!("C8 keep: N {op} 1 (N={v})");
            let sto = match compile_flavor(&src) {
                Ok(s) => s,
                Err(e) => panic!("cell [{cell}] must COMPILE; input:\n{src}\nerror: {e}"),
            };
            let code = function_code(&sto, &cell);
            assert_eq!(
                count_window(&code, &[vm::Bytecode::PU8 as u8, v as u8]),
                1,
                "cell [{cell}] must keep the const's PU8 {v} push; input:\n{src}"
            );
            let op_byte = match op {
                "+" => vm::Bytecode::ADD,
                "-" => vm::Bytecode::SUB,
                "*" => vm::Bytecode::MUL,
                "/" => vm::Bytecode::DIV,
                "%" => vm::Bytecode::MOD,
                "**" => vm::Bytecode::POW,
                _ => unreachable!("{op}"),
            };
            assert_eq!(
                count_window(&code, &[op_byte as u8]),
                1,
                "cell [{cell}] must keep the runtime op (a const pair never folds); input:\n{src}"
            );
            cells += 1;
        }
        // Bare reference: byte-identical to the inlined literal (C8 task 1).
        let src = wrap(&decls, "return N", "u64");
        let cell = format!("C8 bare-ref (N={v})");
        let face = function_code(
            &compile_flavor(&src).unwrap_or_else(|e| panic!("cell [{cell}]: {e}")),
            &cell,
        );
        let twin = function_code(
            &compile_flavor(&wrap("", &format!("return {v}"), "u64"))
                .unwrap_or_else(|e| panic!("cell [{cell}] twin: {e}")),
            &cell,
        );
        assert_eq!(
            face, twin,
            "cell [{cell}] the marker must be byte-transparent"
        );
        cells += 1;
    }
    assert_eq!(
        cells, 21,
        "the Keep-law segment must stay 21 cells (3 vals × 7)"
    );
    println!("c8_use_sites: {cells} Keep-law cells (const×literal ×6, bare ×1, ×3 values)");
}

#[test]
fn c8_matrix_shift_and_comparison_carve_outs() {
    let mut cells = 0usize;
    // Shifts: `N << 1` keeps the runtime shift op (never the C3 folded shift).
    for op in ["<<", ">>"] {
        for v in SMALL_VALS {
            let decls = format!("    const N = {v}");
            let src = wrap(&decls, &format!("return N {op} 1"), "u64");
            let cell = format!("C8 keep-shift: N {op} 1 (N={v})");
            let code = function_code(
                &compile_flavor(&src).unwrap_or_else(|e| panic!("cell [{cell}]: {e}")),
                &cell,
            );
            let shift_byte = if op == "<<" {
                vm::Bytecode::BSHL
            } else {
                vm::Bytecode::BSHR
            };
            assert_eq!(
                count_window(&code, &[shift_byte as u8]),
                1,
                "cell [{cell}] must keep the runtime shift; input:\n{src}"
            );
            cells += 1;
        }
    }
    // Comparisons: `N <op> M` rides the same width-aligned face as the bare
    // literal pair (byte-equal twin), with N=100 (PU8) and M=300 (PU16) so
    // the alignment cast is exercised.
    let decls = "    const N = 100\n    const M = 300";
    for op in ["==", "!=", "<", "<=", ">", ">="] {
        let src = wrap(decls, &format!("var b = N {op} M return b"), "bool");
        let cell = format!("C8 cmp: N {op} M");
        let face = function_code(
            &compile_flavor(&src).unwrap_or_else(|e| panic!("cell [{cell}]: {e}")),
            &cell,
        );
        let twin = function_code(
            &compile_flavor(&wrap("", &format!("var b = 100 {op} 300 return b"), "bool"))
                .unwrap_or_else(|e| panic!("cell [{cell}] twin: {e}")),
            &cell,
        );
        assert_eq!(
            face, twin,
            "cell [{cell}] const comparison must byte-equal the literal pair; input:\n{src}"
        );
        cells += 1;
    }
    assert_eq!(
        cells, 12,
        "the carve-out segment must stay 12 cells (6 shift + 6 cmp)"
    );
    println!("c8_carveouts: {cells} cells (shift keep ×6, comparison alignment ×6)");
}

// ---------------------------------------------------------------------------
// SEG2 — definition-site evaluation: the shared C3 math folds the constant
// expression; a body reference emits EXACTLY the folded face (byte-equal to
// the derived twin). The u128-math oracle is the same one the C3 lane uses.
// ---------------------------------------------------------------------------

fn bits_of(v: u128) -> u8 {
    if v <= u8::MAX as u128 {
        8
    } else if v <= u16::MAX as u128 {
        16
    } else if v <= u32::MAX as u128 {
        32
    } else if v <= u64::MAX as u128 {
        64
    } else {
        128
    }
}

fn ty_name(bits: u8) -> &'static str {
    match bits {
        8 => "u8",
        16 => "u16",
        32 => "u32",
        64 => "u64",
        _ => "u128",
    }
}

fn checked_pow(a: u128, b: u128) -> Option<u128> {
    match (a, b) {
        (_, 0) => Some(1),
        (0, _) => Some(0),
        (1, _) => Some(1),
        (_a, b) if b >= 128 => None, // 2^128 already overflows
        (a, b) => {
            let mut acc: u128 = 1;
            for _ in 0..b {
                acc = acc.checked_mul(a)?;
            }
            Some(acc)
        }
    }
}

/// Definition-site verdict for an untyped integer expression (the widen
/// law's floor face decides the twin's cast).
fn def_expr_verdict(op: &str, a: u128, b: u128) -> Result<u128, &'static str> {
    let value = match op {
        "+" => a.checked_add(b),
        "-" => {
            if a < b {
                return Err("underflows");
            }
            Some(a - b)
        }
        "*" => a.checked_mul(b),
        "/" | "%" => {
            if b == 0 {
                return Err("divides by zero");
            }
            Some(if op == "/" { a / b } else { a % b })
        }
        "**" => checked_pow(a, b),
        "<<" => {
            if a == 0 {
                Some(0)
            } else if b >= 128 || a > (u128::MAX >> b) {
                None
            } else {
                Some(a << b)
            }
        }
        ">>" => Some(if b >= 128 { 0 } else { a >> b }),
        other => unreachable!("def op {other}"),
    };
    value.ok_or("exceeds u128")
}

/// The definition-site twin: the folded face is `emit_uint_literal(v,
/// max(floor, natural))` — the bare literal when natural already sits at
/// the final width, else the explicit cast.
fn def_twin(result: u128, floor_bits: u8) -> String {
    let nat = bits_of(result);
    let final_bits = floor_bits.max(nat);
    if final_bits == nat {
        format!("return {result}")
    } else {
        format!("return {result} as {}", ty_name(final_bits))
    }
}

#[test]
fn c8_matrix_definition_sites_evaluate_with_the_shared_math() {
    const PAIRS: [(u128, u128); 6] = [(2, 3), (300, 50), (255, 1), (6, 7), (1, 10), (65535, 2)];
    let mut ok = 0usize;
    let mut err = 0usize;
    for (a, b) in PAIRS {
        for op in ARITH_OPS {
            let cell = format!("C8 def: const = {a} {op} {b}");
            let src = wrap(&format!("    const B = {a} {op} {b}"), "return B", "u128");
            match def_expr_verdict(op, a, b) {
                Ok(result) => {
                    let floor = bits_of(a).max(bits_of(b));
                    let face = match compile_flavor(&src) {
                        Ok(s) => function_code(&s, &cell),
                        Err(e) => panic!(
                            "cell [{cell}] must COMPILE (fold to {result}); input:\n{src}\nerror: {e}"
                        ),
                    };
                    let twin = function_code(
                        &compile_flavor(&wrap("", &def_twin(result, floor), "u128"))
                            .unwrap_or_else(|e| panic!("cell [{cell}] twin: {e}")),
                        &cell,
                    );
                    assert_eq!(
                        face, twin,
                        "cell [{cell}] must fold at the definition site (to {result}); input:\n{src}"
                    );
                    ok += 1;
                }
                Err(needle) => {
                    match compile_flavor(&src) {
                        Ok(_) => panic!("cell [{cell}] must FAIL ({needle}); input:\n{src}"),
                        Err(e) => assert!(
                            e.contains(needle),
                            "cell [{cell}] error must contain {needle:?}; input:\n{src}\nerror: {e}"
                        ),
                    }
                    err += 1;
                }
            }
        }
    }
    // Shift pairs and the `0 ** 0 = 1` special (`>>` past the width folds
    // to zero — the `<<` twin of that cell exceeds u128 and refuses).
    for (op, a, b, expect) in [
        ("<<", 1u128, 10u128, 1024u128),
        ("<<", 1, 127, 1u128 << 127),
        (">>", 5, 300, 0),
    ] {
        let cell = format!("C8 def shift: {a} {op} {b}");
        let src = wrap(&format!("    const B = {a} {op} {b}"), "return B", "u128");
        let face = match compile_flavor(&src) {
            Ok(s) => function_code(&s, &cell),
            Err(e) => panic!("cell [{cell}] must COMPILE; input:\n{src}\nerror: {e}"),
        };
        let twin = function_code(
            &compile_flavor(&wrap(
                "",
                &def_twin(expect, bits_of(a).max(bits_of(b))),
                "u128",
            ))
            .unwrap_or_else(|e| panic!("cell [{cell}] twin: {e}")),
            &cell,
        );
        assert_eq!(
            face, twin,
            "cell [{cell}] shift definition must fold; input:\n{src}"
        );
        ok += 1;
    }
    {
        let cell = "C8 def: const = 0 ** 0";
        let src = wrap("    const B = 0 ** 0", "return B", "u128");
        let face = match compile_flavor(&src) {
            Ok(s) => function_code(&s, cell),
            Err(e) => panic!("cell [{cell}] must COMPILE; input:\n{src}\nerror: {e}"),
        };
        let twin = function_code(
            &compile_flavor(&wrap("", "return 1", "u128")).unwrap_or_else(|e| panic!("{e}")),
            cell,
        );
        assert_eq!(
            face, twin,
            "cell [{cell}] 0 ** 0 must fold to 1; input:\n{src}"
        );
        ok += 1;
    }
    assert_eq!(
        (ok, err),
        (36, 4),
        "the definition-site segment drifted (6 pairs × 6 ops = 36: 32 ok + 4 err — \
         three minus underflows and 300 ** 50 exceeding u128; +4 OK shift/pow)"
    );
    println!("c8_definition_sites: {ok} fold+byte-pinned, {err} directed-error cells");
}

// ---------------------------------------------------------------------------
// SEG3 — cross-constant references: an earlier const's value substitutes in
// and folds; a forward or self reference is the directed unknown-const
// error (sequential evaluation).
// ---------------------------------------------------------------------------

#[test]
fn c8_matrix_cross_constant_references_fold_in_order() {
    let mut cells = 0usize;
    // Depth-1: `const B = N + 1` == 101.
    let cases: [(&str, &str, u128); 4] = [
        ("    const N = 100\n    const B = N + 1", "return B", 101),
        ("    const N = 100\n    const B = N * 2", "return B", 200),
        (
            "    const N = 100\n    const B = N + 1\n    const C = B * 2",
            "return C",
            202,
        ),
        (
            "    const T = \"xy\"\n    const B = 5 + 1\n    const C = B",
            "return C",
            6,
        ),
    ];
    for (decls, body, expect) in cases {
        let cell = format!("C8 cross-const ({expect})");
        let src = wrap(decls, body, "u128");
        let face = match compile_flavor(&src) {
            Ok(s) => function_code(&s, &cell),
            Err(e) => panic!("cell [{cell}] must COMPILE; input:\n{src}\nerror: {e}"),
        };
        let twin = function_code(
            &compile_flavor(&wrap("", &format!("return {expect}"), "u128"))
                .unwrap_or_else(|e| panic!("cell [{cell}] twin: {e}")),
            &cell,
        );
        assert_eq!(
            face, twin,
            "cell [{cell}] must substitute and fold; input:\n{src}"
        );
        cells += 1;
    }
    // Sequential evaluation: forward and self references are unknown consts.
    for (decls, cell) in [
        (
            "    const B = LATER + 1\n    const LATER = 5",
            "C8 forward-ref",
        ),
        ("    const B = B + 1", "C8 self-ref"),
    ] {
        let src = wrap(decls, "return 1", "u64");
        must_err(&src, cell, "unknown const");
        cells += 1;
    }
    assert_eq!(cells, 6, "the cross-const segment must stay 6 cells");
    println!("c8_cross_const: {cells} cells (4 fold-pinned + 2 unknown-const errors)");
}

// ---------------------------------------------------------------------------
// SEG4 — the bytes `++` chain: literals and earlier const names fold to ONE
// bytes literal; a uint operand refuses.
// ---------------------------------------------------------------------------

#[test]
fn c8_matrix_bytes_concat_chains() {
    let mut cells = 0usize;
    let cases: [(&str, &str, &str); 4] = [
        (
            "    const T = \"xy\"\n    const S = \"ab\" ++ T ++ \"cd\"",
            "return S",
            "\"abxycd\"",
        ),
        ("    const S = \"ab\" ++ \"cd\"", "return S", "\"abcd\""),
        (
            "    const T = \"xy\"\n    const U = \"zw\"\n    const S = T ++ U ++ \"!\"",
            "return S",
            "\"xyzw!\"",
        ),
        (
            "    const N = 5\n    const S = \"ab\" ++ \"cd\" ++ \"ef\"",
            "return S",
            "\"abcdef\"",
        ),
    ];
    for (decls, body, twin_lit) in cases {
        let cell = format!("C8 bytes-chain ({twin_lit})");
        let src = wrap(decls, body, "bytes");
        let face = match compile_flavor(&src) {
            Ok(s) => function_code(&s, &cell),
            Err(e) => panic!("cell [{cell}] must COMPILE; input:\n{src}\nerror: {e}"),
        };
        let twin = function_code(
            &compile_flavor(&wrap("", &format!("return {twin_lit}"), "bytes"))
                .unwrap_or_else(|e| panic!("cell [{cell}] twin: {e}")),
            &cell,
        );
        assert_eq!(
            face, twin,
            "cell [{cell}] chain must fold to one bytes literal; input:\n{src}"
        );
        cells += 1;
    }
    // A uint operand under `++` refuses (the chain's operand law).
    let src = wrap(
        "    const N = 5\n    const S = \"ab\" ++ N",
        "return S",
        "bytes",
    );
    must_err(&src, "C8 bytes-chain uint operand", "++");
    cells += 1;
    assert_eq!(cells, 5, "the bytes-chain segment must stay 5 cells");
    println!("c8_bytes_chains: {cells} cells (4 fold-pinned + 1 uint refusal)");
}

// ---------------------------------------------------------------------------
// SEG5 — the declared-width range check: `const X: uW = V` compiles iff
// V ≤ max(W); past it is the directed "overflows uW".
// ---------------------------------------------------------------------------

#[test]
fn c8_matrix_annotation_value_range() {
    let mut ok = 0usize;
    let mut err = 0usize;
    // (width, max spelling, max+1 spelling) — the overflow face is spelled
    // in decimal (2^128 itself has no u128 value to compute in Rust).
    for (w, max, over) in [
        (8u8, "255", "256"),
        (16, "65535", "65536"),
        (32, "4294967295", "4294967296"),
        (64, "18446744073709551615", "18446744073709551616"),
        (
            128,
            "340282366920938463463374607431768211455",
            "340282366920938463463374607431768211456",
        ),
    ] {
        let n = ty_name(w);
        for (v_spell, verdict) in [("0", true), (max, true), (over, false)] {
            let decls = format!("    const X: {n} = {v_spell}");
            let src = wrap(&decls, "return X", n);
            let cell = format!("C8 range: const X: {n} = {v_spell}");
            if verdict {
                let face = match compile_flavor(&src) {
                    Ok(s) => function_code(&s, &cell),
                    Err(e) => panic!("cell [{cell}] must COMPILE; input:\n{src}\nerror: {e}"),
                };
                // The ref emits exactly the value at its declared width —
                // bare when the natural encoding already sits at the
                // annotation, cast spelled otherwise.
                let v: u128 = v_spell.parse().expect("OK range values fit u128");
                let twin_body = if bits_of(v) == w {
                    format!("return {v}")
                } else {
                    format!("return {v} as {n}")
                };
                let twin = function_code(
                    &compile_flavor(&wrap("", &twin_body, n))
                        .unwrap_or_else(|e| panic!("cell [{cell}] twin: {e}")),
                    &cell,
                );
                assert_eq!(
                    face, twin,
                    "cell [{cell}] must emit the declared-width face; input:\n{src}"
                );
                ok += 1;
            } else {
                // Past u128 the decimal spelling cannot even tokenize; the
                // narrower widths get the annotation's "overflows uW".
                let needle = if w == 128 {
                    "integer type parse failed"
                } else {
                    &format!("overflows {n}")[..]
                };
                match compile_flavor(&src) {
                    Ok(_) => panic!("cell [{cell}] must FAIL; input:\n{src}"),
                    Err(e) => assert!(
                        e.contains(needle),
                        "cell [{cell}] error must contain {needle:?}; input:\n{src}\nerror: {e}"
                    ),
                }
                err += 1;
            }
        }
    }
    assert_eq!(
        (ok, err),
        (10, 5),
        "the range segment must stay 15 cells (5 widths × 3 values)"
    );
    println!("c8_annotation_range: {ok} byte-pinned, {err} directed-error cells");
}

// ---------------------------------------------------------------------------
// SEG6 — a value-less constant must carry a type; a typed value-less const
// without an override is the directed no-initial-value error (even unused).
// ---------------------------------------------------------------------------

#[test]
fn c8_matrix_valueless_consts_direct() {
    let mut cells = 0usize;
    let src = wrap("    const N", "return 1", "u64");
    must_err(
        &src,
        "C8 valueless untyped",
        "no default value and no type annotation",
    );
    cells += 1;
    // Unused typed const still refuses without an override (probe-pinned).
    let src = wrap("    const N: u64", "return 1", "u64");
    must_err(&src, "C8 valueless typed unused", "no initial value");
    cells += 1;
    let src = wrap("    const N: u64", "return N", "u64");
    must_err(&src, "C8 valueless typed used", "no initial value");
    cells += 1;
    assert_eq!(cells, 3, "the valueless segment must stay 3 cells");
    println!("c8_valueless: {cells} directed-error cells");
}

// ---------------------------------------------------------------------------
// SEG7 — provable-failure WARNINGS on constant pairs (never errors), the
// silent fitting pair, and the G4 co-existence (cross-cluster const pairs
// stay ERRORS before the Keep branch).
// ---------------------------------------------------------------------------

#[test]
fn c8_matrix_provable_failure_warnings() {
    let mut warn_cells = 0usize;
    let mut silent_cells = 0usize;
    // u64max + 1: the flagship warning.
    let src = wrap(
        "    const M: u64 = 18446744073709551615\n    const ONE = 1",
        "return M + ONE",
        "u64",
    );
    must_compile(&src, "C8 warn: M + ONE");
    let ws = warnings(&src);
    assert!(
        ws.iter().any(|w| w.contains("provably fails at runtime")),
        "C8 warn: M + ONE must warn; got {ws:?}"
    );
    warn_cells += 1;
    // Constant zero divisor.
    let src = wrap("    const D = 0", "var x = 10 / D return x", "u64");
    must_compile(&src, "C8 warn: 10 / D");
    assert!(
        warnings(&src)
            .iter()
            .any(|w| w.contains("division by zero")),
        "C8 warn: 10 / D must warn"
    );
    warn_cells += 1;
    // Constant underflow pair.
    let src = wrap(
        "    const A1 = 1\n    const B1 = 2",
        "return A1 - B1",
        "u64",
    );
    must_compile(&src, "C8 warn: A1 - B1");
    assert!(
        warnings(&src)
            .iter()
            .any(|w| w.contains("provably fails at runtime")),
        "C8 warn: A1 - B1 must warn"
    );
    warn_cells += 1;
    // Fitting pairs stay silent.
    let src = wrap(
        "    const A1 = 6\n    const B1 = 7",
        "return A1 + B1",
        "u64",
    );
    must_compile(&src, "C8 silent: A1 + B1");
    assert!(
        !warnings(&src)
            .iter()
            .any(|w| w.contains("provably fails at runtime")),
        "C8 silent: A1 + B1 must not warn"
    );
    silent_cells += 1;
    let src = wrap(
        "    const A1 = 6\n    const B1 = 7",
        "var x = A1 / B1 return x",
        "u64",
    );
    must_compile(&src, "C8 silent: A1 / B1");
    assert!(
        !warnings(&src)
            .iter()
            .any(|w| w.contains("provably fails at runtime")),
        "C8 silent: A1 / B1 must not warn"
    );
    silent_cells += 1;
    assert_eq!(
        (warn_cells, silent_cells),
        (3, 2),
        "the warning segment drifted"
    );
    println!("c8_warnings: {warn_cells} warning cells + {silent_cells} silent cells");
}

#[test]
fn c8_matrix_g4_precedes_the_keep_branch() {
    let mut cells = 0usize;
    for (body, name) in [
        ("return N + true", "uint+bool"),
        ("return N == \"xx\"", "uint==bytes"),
    ] {
        let src = wrap("    const N = 100", body, "u64");
        let cell = format!("C8 G4: {name}");
        match compile_flavor(&src) {
            Ok(_) => panic!("cell [{cell}] must FAIL as G4; input:\n{src}"),
            Err(e) => assert!(
                e.contains("crosses scalar clusters"),
                "cell [{cell}] must answer the G4 law on a const operand; input:\n{src}\nerror: {e}"
            ),
        }
        cells += 1;
    }
    assert_eq!(cells, 2, "the G4 co-existence segment must stay 2 cells");
    println!("c8_g4_coexist: {cells} directed-error cells");
}
