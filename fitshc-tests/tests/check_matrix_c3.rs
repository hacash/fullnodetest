//! Constant-folding checks against independent arithmetic.
//!
//! The law (compiler/src/lang/syntax/expr.rs `fold_uint_literal_result` +
//! `combine_uint_literals`, quoted here as the spec), table-driven with the
//! expected value computed IN THE TEST by u128 checked arithmetic:
//! - both operands untyped → WIDEN: the fold keeps the operands' joined
//!   width as a floor and widens only when the result outgrows it;
//! - at least one operand typed → CAP: the joined operand width caps the
//!   result (the untyped side's natural width lifts the cap), overflow is a
//!   directed compile error ("does not fit '…' / write a wider type");
//! - a value past u128 anywhere is "exceeds u128";
//! - division/modulo by zero and subtraction underflow are compile errors,
//!   dead branches included;
//! - shifts use only the left width. Typed shifts truncate shifted-out
//!   bits and reject counts at or above that width. Untyped data can widen;
//! - the G4 cross-cluster check runs BEFORE the fold.
//!
//! Every OK cell is additionally pinned BYTE-EXACT against its
//! programmatically-derived twin literal (`return R` / `return R as T`), so
//! the fold's width face cannot drift. Every error cell's panic carries the
//! input fragment + the expected semantics. Quadrant counts are asserted.

use vm::fitshc::compiler::compile_with_rv64im_flavor_at_opts;
use vm::lang::syntax::GuardLevel;

const PRAGMA: &str = "pragma fitsh 1.0.0";

fn compile_flavor(src: &str) -> Result<vm::contract::ContractSto, String> {
    compile_with_rv64im_flavor_at_opts(
        Some("check_matrix_c3.fitsh"),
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
        &hacash_params::address_policy(),
    )
    .map(|out| out.release.0.into_sto())
    .map_err(|e| e.to_string())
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

/// Wrap a return-expression body into a single-function contract. The
/// `-> u128` return accepts every uint face so the cell isolates the FOLD
/// decision; both the folded source and its twin share the wrap, so any
/// trailing return-path cast cancels in the byte comparison.
fn wrap_u128(body: &str) -> String {
    format!("{PRAGMA}\ncontract A {{\n    function external f() -> u128 {{ {body} }}\n}}\n")
}

fn dead_wrap(guard_body: &str) -> String {
    format!(
        "{PRAGMA}\ncontract A {{\n    function external f() -> u128 {{\n        if 1 == 0 {{\n            {guard_body}\n        }}\n        return 0\n    }}\n}}\n"
    )
}

// ---------------------------------------------------------------------------
// The expected-semantics model (u128 checked math, mirrors the folder)
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Verdict {
    /// Folds; the u128 value carries the result.
    Ok(u128),
    /// Directed compile error; the string is the assert needle.
    Err(&'static str),
}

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

fn cap_max(bits: u8) -> u128 {
    match bits {
        8 => u8::MAX as u128,
        16 => u16::MAX as u128,
        32 => u32::MAX as u128,
        64 => u64::MAX as u128,
        _ => u128::MAX,
    }
}

/// `a ** b` without floats: b ≥ 128 with a ≥ 2 is a certain u128 overflow;
/// below that, iterate checked_mul (≤127 steps).
fn checked_pow(a: u128, b: u128) -> Option<u128> {
    match (a, b) {
        (_, 0) => Some(1),
        (0, _) => Some(0),
        (1, _) => Some(1),
        (_, b) if b >= 128 => None, // 2^128 already overflows
        (a, b) => {
            let mut acc: u128 = 1;
            for _ in 0..b {
                acc = acc.checked_mul(a)?;
            }
            Some(acc)
        }
    }
}

/// The operand face per `parse_integer_with_suffix_literal` +
/// `literal_suffix_floor`: a suffix is VISIBLE (the operand reads TYPED)
/// iff the emitted node is `CU<w>(child)` whose child is NOT PBUF.
/// Range-wide literals (> u16::MAX) carry their natural cast `CU<nat>(PBUF)`;
/// when the suffix equals that natural width the suffix parse returns the
/// bare natural node — the spelling reads UNTYPED (the inherited G-09 quirk
/// the C3 doc names; e.g. `4294967295u32` is untyped, `255u8` is typed).
/// Returns (produced width bits, visible-typed).
fn operand_face(value: u128, suffix_bits: Option<u8>) -> (u8, bool) {
    let nat = bits_of(value);
    match suffix_bits {
        None => (nat, false),
        Some(w) => {
            if value > u16::MAX as u128 && w == nat {
                (w, false) // CU<w>(PBUF) natural == suffix → invisible
            } else {
                (w, true) // CU<w>(narrower push) → visible typed
            }
        }
    }
}

/// The fold's expected verdict for `a OP b` under the C3 law. The pair is
/// TYPED when either operand face is visible; the cap is the joined
/// produced width; untyped pairs ride the widen law (floor = joined
/// produced width, widened only when the result outgrows it).
fn expect_fold(op: &str, a: u128, b: u128, prod_l: u8, prod_r: u8, typed: bool) -> Verdict {
    let value = match op {
        "+" => a.checked_add(b),
        "-" => {
            if a < b {
                return Verdict::Err("underflows");
            }
            Some(a - b)
        }
        "*" => a.checked_mul(b),
        "/" | "%" => {
            if b == 0 {
                return Verdict::Err("divides by zero");
            }
            Some(if op == "/" { a / b } else { a % b })
        }
        "**" => checked_pow(a, b),
        "<<" | ">>" if typed && b >= u128::from(prod_l) => {
            return Verdict::Err("shift amount");
        }
        "<<" if typed => Some((a << b) & cap_max(prod_l)),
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
        other => unreachable!("fold op {other}"),
    };
    let Some(v) = value else {
        return Verdict::Err("exceeds u128");
    };
    if typed && v > cap_max(prod_l.max(prod_r)) {
        return Verdict::Err("does not fit");
    }
    Verdict::Ok(v)
}

/// The twin body for an OK fold: the bare literal when the result's natural
/// encoding already sits at the final width, else the explicit cast. The
/// final width is the cap itself on the typed face, max(floor, natural) on
/// the untyped widen face.
fn twin_body(result: u128, target_bits: u8, typed: bool) -> String {
    let nat = bits_of(result);
    let final_bits = if typed {
        target_bits
    } else {
        target_bits.max(nat)
    };
    if final_bits == nat {
        format!("return {result}")
    } else {
        format!("return {result} as {}", ty_name(final_bits))
    }
}

/// One matrix cell: compile the folded source, compare against the verdict —
/// byte-exact twin for OK, needles for Err.
fn check_cell(
    op: &str,
    lhs: &str,
    rhs: &str,
    a: u128,
    b: u128,
    face_l: (u8, bool),
    face_r: (u8, bool),
) {
    let cell = format!("C3: ({lhs}) {op} ({rhs})");
    let src = wrap_u128(&format!("return {lhs} {op} {rhs}"));
    let (target, typed) = if matches!(op, "<<" | ">>") {
        face_l
    } else {
        (face_l.0.max(face_r.0), face_l.1 || face_r.1)
    };
    match expect_fold(op, a, b, face_l.0, face_r.0, typed) {
        Verdict::Ok(result) => {
            let folded = match compile_flavor(&src) {
                Ok(sto) => function_code(&sto, &cell),
                Err(e) => panic!(
                    "cell [{cell}] must COMPILE (expect fold to {result}); input:\n{src}\nerror: {e}"
                ),
            };
            let twin_src = wrap_u128(&twin_body(result, target, typed));
            let twin = match compile_flavor(&twin_src) {
                Ok(sto) => function_code(&sto, &cell),
                Err(e) => panic!("cell [{cell}] twin must COMPILE; input:\n{twin_src}\nerror: {e}"),
            };
            assert_eq!(
                folded, twin,
                "cell [{cell}] must be byte-equal to its twin (fold to {result}); input:\n{src}"
            );
        }
        Verdict::Err(needle) => match compile_flavor(&src) {
            Ok(_) => panic!("cell [{cell}] must FAIL ({needle}); input:\n{src}"),
            Err(e) => assert!(
                e.contains(needle),
                "cell [{cell}] error must contain {needle:?}; input:\n{src}\nerror: {e}"
            ),
        },
    }
}

// ---------------------------------------------------------------------------
// The value / width axes
// ---------------------------------------------------------------------------

/// Width-boundary values with their decimal spellings.
const VALS: [(u128, &str); 11] = [
    (0, "0"),
    (1, "1"),
    (255, "255"),
    (256, "256"),
    (65535, "65535"),
    (65536, "65536"),
    (u32::MAX as u128, "4294967295"),
    (u32::MAX as u128 + 1, "4294967296"),
    (u64::MAX as u128, "18446744073709551615"),
    (u64::MAX as u128 + 1, "18446744073709551616"),
    (u128::MAX, "340282366920938463463374607431768211455"),
];

const ARITH_OPS: [&str; 6] = ["+", "-", "*", "/", "%", "**"];

// ---------------------------------------------------------------------------
// SEG1 — the untyped widen face: 11 × 11 × 6 = 726 cells, each byte-pinned
// against its derived twin (or the directed error).
// ---------------------------------------------------------------------------

#[test]
fn c3_matrix_untyped_pairs_widen_and_direct() {
    let mut ok = 0usize;
    let mut err = 0usize;
    for (a, sa) in VALS {
        for (b, sb) in VALS {
            for op in ARITH_OPS {
                match expect_fold(op, a, b, bits_of(a), bits_of(b), false) {
                    Verdict::Ok(_) => ok += 1,
                    Verdict::Err(_) => err += 1,
                }
                check_cell(op, sa, sb, a, b, (bits_of(a), false), (bits_of(b), false));
            }
        }
    }
    assert_eq!(
        ok + err,
        726,
        "the untyped quadrant table drifted (11×11×6 = 726 cells)"
    );
    println!("c3_untyped_matrix: {ok} fold+byte-pinned, {err} directed-error cells");
}

// ---------------------------------------------------------------------------
// SEG2 — the typed cap face: widths × {0,1,max} × 6 ops = 5×3×5×3×6 = 1350
// cells. The cap is max(w1,w2) — the untyped side has none here (both sides
// suffixed), so the cap lifts never; values {0,1,max} keep the cells
// unambiguous.
// ---------------------------------------------------------------------------

#[test]
fn c3_matrix_typed_pairs_cap_at_the_max_width() {
    // Per width: value table {0, 1, max} with spellings (max = the width's
    // ceiling; suffixed faces pin the operand widths themselves).
    let widths: [(u8, &str, Vec<(u128, String)>); 5] = [
        (
            8,
            "u8",
            vec![
                (0, "0".into()),
                (1, "1".into()),
                (u8::MAX as u128, "255".into()),
            ],
        ),
        (
            16,
            "u16",
            vec![
                (0, "0".into()),
                (1, "1".into()),
                (u16::MAX as u128, "65535".into()),
            ],
        ),
        (
            32,
            "u32",
            vec![
                (0, "0".into()),
                (1, "1".into()),
                (u32::MAX as u128, "4294967295".into()),
            ],
        ),
        (
            64,
            "u64",
            vec![
                (0, "0".into()),
                (1, "1".into()),
                (u64::MAX as u128, "18446744073709551615".into()),
            ],
        ),
        (
            128,
            "u128",
            vec![
                (0, "0".into()),
                (1, "1".into()),
                (u128::MAX, "340282366920938463463374607431768211455".into()),
            ],
        ),
    ];
    let mut ok = 0usize;
    let mut err = 0usize;
    for (w1, n1, vals1) in &widths {
        for (va, sa) in vals1 {
            let lhs = format!("{sa}{n1}");
            for (w2, n2, vals2) in &widths {
                for (vb, sb) in vals2 {
                    let rhs = format!("{sb}{n2}");
                    for op in ARITH_OPS {
                        let face_l = operand_face(*va, Some(*w1));
                        let face_r = operand_face(*vb, Some(*w2));
                        match expect_fold(op, *va, *vb, face_l.0, face_r.0, face_l.1 || face_r.1) {
                            Verdict::Ok(_) => ok += 1,
                            Verdict::Err(_) => err += 1,
                        }
                        check_cell(op, &lhs, &rhs, *va, *vb, face_l, face_r);
                    }
                }
            }
        }
    }
    assert_eq!(
        ok + err,
        1350,
        "the typed quadrant table drifted (5×3×5×3×6 = 1350 cells)"
    );
    println!("c3_typed_matrix: {ok} fold+byte-pinned, {err} directed-error cells");
}

// ---------------------------------------------------------------------------
// SEG3 — the shift regimes: untyped bases × untyped shift amounts × {<<,>>}
// = 3 × 11 × 2 = 66 cells (the widen face, incl. the >> -past-width → 0 and
// the << -past-u128 error), byte-pinned.
// ---------------------------------------------------------------------------

#[test]
fn c3_matrix_untyped_shifts_two_regimes() {
    const BASES: [(u128, &str); 3] = [
        (1, "1"),
        (255, "255"),
        (u128::MAX, "340282366920938463463374607431768211455"),
    ];
    const SHIFTS: [(u128, &str); 8] = [
        (0, "0"),
        (1, "1"),
        (7, "7"),
        (8, "8"),
        (127, "127"),
        (128, "128"),
        (300, "300"),
        (u64::MAX as u128, "18446744073709551615"),
    ];
    let mut ok = 0usize;
    let mut err = 0usize;
    for (a, sa) in BASES {
        for (b, sb) in SHIFTS {
            for op in ["<<", ">>"] {
                match expect_fold(op, a, b, bits_of(a), bits_of(b), false) {
                    Verdict::Ok(_) => ok += 1,
                    Verdict::Err(_) => err += 1,
                }
                check_cell(op, sa, sb, a, b, (bits_of(a), false), (bits_of(b), false));
            }
        }
    }
    assert_eq!(
        ok + err,
        48,
        "the untyped shift quadrant table drifted (3×8×2)"
    );
    println!("c3_untyped_shifts: {ok} fold+byte-pinned, {err} directed-error cells");
}

// ---------------------------------------------------------------------------
// SEG4 — typed shifts: the amount must be below the data width, even
// if its own natural width is larger. Byte-pinned where OK.
// ---------------------------------------------------------------------------

#[test]
fn c3_matrix_typed_shifts_check_the_count() {
    let mut ok = 0usize;
    let mut err = 0usize;
    for (bits, n) in [(8u8, "u8"), (16, "u16"), (32, "u32"), (64, "u64")] {
        for s in [(bits - 1) as u16, bits as u16, 300u16] {
            let lhs = format!("1{n}");
            let rhs = format!("{s}");
            let face_l = (bits, true);
            let face_r = (bits_of(s as u128), false);
            match expect_fold("<<", 1, s as u128, face_l.0, face_r.0, true) {
                Verdict::Ok(_) => ok += 1,
                Verdict::Err(_) => err += 1,
            }
            check_cell("<<", &lhs, &rhs, 1, s as u128, face_l, face_r);
        }
    }
    // w=128: `1u128 << 127` fits exactly; `<< 128` has an invalid count.
    let lhs = "1u128";
    check_cell("<<", lhs, "127", 1, 127, (128, true), (8, false));
    ok += 1;
    let src = wrap_u128("return 1u128 << 128");
    match compile_flavor(&src) {
        Ok(_) => panic!("1u128 << 128 must FAIL; input:\n{src}"),
        Err(e) => assert!(e.contains("shift amount 128 must be less than 128"), "{e}"),
    }
    err += 1;
    assert_eq!((ok, err), (5, 9), "the typed shift quadrant drifted");
    println!("c3_typed_shifts: {ok} fold+byte-pinned, {err} directed-error cells");
}

// ---------------------------------------------------------------------------
// SEG5 — dead branches: every directed-error kind still fires when the
// branch cannot execute (`1 == 0` stays a runtime comparison, never folded).
// Plus the OK control: a dead branch carrying a fitting fold compiles.
// ---------------------------------------------------------------------------

#[test]
fn c3_matrix_dead_branches_keep_the_directed_errors() {
    let cases: [(&str, &str); 7] = [
        ("return 1 / 0", "divides by zero"),
        ("return 7 % 0", "divides by zero"),
        ("return 1 - 2", "underflows"),
        (
            "return 340282366920938463463374607431768211455 + 1",
            "exceeds u128",
        ),
        ("return 255u8 + 1u8", "does not fit"),
        ("return 1 << 128", "exceeds u128"),
        ("return 255u8 * 255u8", "does not fit"),
    ];
    for (body, needle) in cases {
        let src = dead_wrap(body);
        let cell = format!("C3 dead-branch: {body}");
        match compile_flavor(&src) {
            Ok(_) => panic!("cell [{cell}] must FAIL even in a dead branch; input:\n{src}"),
            Err(e) => assert!(
                e.contains(needle),
                "cell [{cell}] error must contain {needle:?}; input:\n{src}\nerror: {e}"
            ),
        }
    }
    // OK control: the same dead-branch shape with a fitting fold compiles.
    let ok_src = dead_wrap("return 255u8 + 1u16");
    compile_flavor(&ok_src).unwrap_or_else(|e| panic!("dead-branch OK control must compile: {e}"));
    println!("c3_dead_branches: 7 directed-error + 1 ok cells");
}

// ---------------------------------------------------------------------------
// SEG6 — ordering and specials: G4 runs BEFORE the fold (cross-cluster
// literal pairs answer the G4 law, never a fold misfire); `0 ** 0 = 1`;
// the u128 upper boundary cells.
// ---------------------------------------------------------------------------

#[test]
fn c3_matrix_g4_precedes_the_fold() {
    let mut cells = 0usize;
    for op in ["+", "-", "*", "/", "%", "**", "<<", ">>", "&", "|", "^"] {
        for (lit, name) in [("true", "bool"), ("\"xx\"", "bytes")] {
            let src = wrap_u128(&format!("return 1 {op} {lit}"));
            let cell = format!("C3 order: 1 {op} {name}");
            match compile_flavor(&src) {
                Ok(_) => panic!("cell [{cell}] must FAIL as G4; input:\n{src}"),
                Err(e) => {
                    assert!(
                        e.contains("crosses scalar clusters"),
                        "cell [{cell}] must answer the G4 law before any fold law; input:\n{src}\nerror: {e}"
                    );
                    assert!(
                        !e.contains("exceeds u128") && !e.contains("does not fit"),
                        "cell [{cell}] a fold error must not preempt G4; error: {e}"
                    );
                }
            }
            cells += 1;
        }
    }
    for op in ["==", "!=", "<", "<=", ">", ">="] {
        let src = wrap_u128(&format!("return 1 {op} true"));
        let cell = format!("C3 order: 1 {op} bool");
        match compile_flavor(&src) {
            Ok(_) => panic!("cell [{cell}] must FAIL as G4; input:\n{src}"),
            Err(e) => assert!(
                e.contains("crosses scalar clusters"),
                "cell [{cell}]; input:\n{src}\nerror: {e}"
            ),
        }
        cells += 1;
    }
    assert_eq!(cells, 28, "the ordering sweep must stay 28 cells");
    println!("c3_g4_ordering: {cells} directed-error cells");
}

#[test]
fn c3_matrix_zero_pow_zero_and_u128_boundaries() {
    // `0 ** 0` folds to 1 (byte-equal to the bare 1 twin).
    check_cell("**", "0", "0", 0, 0, (8, false), (8, false));
    // u128 upper boundary: MAX itself compiles; MAX + 0 folds to MAX;
    // MAX + 1 exceeds; the boundary shift cells are SEG4's.
    let max = "340282366920938463463374607431768211455";
    check_cell("+", max, "0", u128::MAX, 0, (128, false), (8, false));
    let src = wrap_u128(&format!("return {max} + 1"));
    match compile_flavor(&src) {
        Ok(_) => panic!("u128::MAX + 1 must FAIL; input:\n{src}"),
        Err(e) => assert!(e.contains("exceeds u128"), "{e}"),
    }
    // The exact upper fit: MAX + 0 twin is the bare MAX literal.
    let fitted = wrap_u128(&format!("return {max} + 0"));
    let twin = wrap_u128(&format!("return {max}"));
    let a = function_code(
        &compile_flavor(&fitted).unwrap_or_else(|e| panic!("{e}")),
        "u128 boundary",
    );
    let b = function_code(
        &compile_flavor(&twin).unwrap_or_else(|e| panic!("{e}")),
        "u128 boundary",
    );
    assert_eq!(a, b, "MAX + 0 must fold to the bare MAX face");
    println!("c3_specials: 4 cells (0**0, MAX+0 twin, MAX+1 err, bare MAX)");
}
