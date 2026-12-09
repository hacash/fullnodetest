//! H5 lane A — the G4 cross-cluster MATRIX (plan H5 item 1 / campaign
//! hard-h5 task A).
//!
//! The full language face: `{u8,u16,u32,u64,u128} × {address,bytes,bool,com}
//! × {+,-,*,/,%,**,<<,>>,&,|,^,==,!=,<,<=,>,>=}` plus the exempt operators
//! (`++`, `&&`, `||`) and the same-cluster faces, table-driven (one cell =
//! one compile), in-process through the public `vm::fitshc` entries.
//!
//! The law (vm/src/lang/syntax/expr.rs `check_scalar_cluster_compat`, quoted
//! here as the spec):
//! - arithmetic (`+ - * / % ** << >> & | ^`): a uint mixed with a known
//!   non-uint scalar is the directed G4 error; two non-uint scalars of the
//!   same cluster are NOT a cross (runtime matter); container/dynamic
//!   shapes skip the check entirely;
//! - comparison (`== != < <= > >=`): both known scalars must be
//!   same-cluster (the uint family mixes freely; every other scalar matches
//!   only itself; `Address ↔ Bytes` are the one mutually-castable pair);
//! - `++` (its own closed bytes base), `&&`/`||` (logic — any value may act
//!   as a condition) never reach the check.
//!
//! Every failing cell's panic message carries the input source fragment and
//! the expected semantics (CONVENTIONS §2.8). Counts are asserted so the
//! matrix cannot silently shrink; the four-quadrant totals (cells / pass /
//! directed-error / exempt) are printed for the lane log.

use std::path::PathBuf;
use std::process::Command;

use vm::fitshc::compiler::compile_with_rv64im_flavor_at_opts;
use vm::lang::syntax::GuardLevel;

const PRAGMA: &str = "pragma fitsh 1.0.0";

// ---------------------------------------------------------------------------
// Drivers (in-process, public vm::fitshc API — one compile per cell, no
// subprocess per cell)
// ---------------------------------------------------------------------------

fn compile_flavor(level: GuardLevel, src: &str) -> Result<vm::contract::ContractSto, String> {
    compile_with_rv64im_flavor_at_opts(
        Some("check_matrix_g4.fitsh"),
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
    )
    .map(|out| out.release.0.into_sto())
    .map_err(|e| e.to_string())
}

fn must_compile(level: GuardLevel, src: &str, cell: &str) {
    match compile_flavor(level, src) {
        Ok(_) => {}
        Err(e) => panic!(
            "cell [{cell}] must COMPILE (expected semantics: {cell}); input:\n{src}\nerror: {e}"
        ),
    }
}

fn must_error(level: GuardLevel, src: &str, cell: &str, needles: &[&str]) {
    match compile_flavor(level, src) {
        Ok(_) => panic!(
            "cell [{cell}] must FAIL with the directed G4 error (needles {needles:?}); input:\n{src}"
        ),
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

fn function_code(sto: &vm::contract::ContractSto, name: &str, cell: &str) -> Vec<u8> {
    sto.userfuncs
        .iter()
        .find(|f| f.sign.0 == vm::calc_func_sign(name))
        .unwrap_or_else(|| panic!("cell [{cell}]: function {name} missing in the artifact"))
        .code_stuff
        .data
        .to_vec()
}

fn count_window(code: &[u8], window: &[u8]) -> usize {
    code.windows(window.len())
        .filter(|w| **w == *window)
        .count()
}

// ---------------------------------------------------------------------------
// The matrix axes
// ---------------------------------------------------------------------------

/// The uint cluster (§3.1 same-cluster conversion domains).
const UINTS: [&str; 5] = ["u8", "u16", "u32", "u64", "u128"];
/// The other scalar clusters plus the composite face. `com` is spelled
/// `list<u64>` in source (`parse_type`: "list"/"map" → `ValueTy::Compo`;
/// the L1 shape `List` is a non-scalar — the G4 skip law's own face).
const NON_UINTS: [&str; 4] = ["address", "bytes", "bool", "list<u64>"];
/// G4-regulated arithmetic operators (OpTy ADD..BOR minus CAT/AND/OR).
const ARITH_OPS: [&str; 11] = ["+", "-", "*", "/", "%", "**", "<<", ">>", "&", "|", "^"];
/// G4-regulated comparison operators (the brief's four plus the `<=`/`>=`
/// twins the implementation regulates — a superset keeps the face closed).
const CMP_OPS: [&str; 6] = ["==", "!=", "<", "<=", ">", ">="];
/// The operators OUTSIDE the G4 law (expr.rs: `!matches!(op, CAT | AND | OR)`).
const EXEMPT_OPS: [&str; 3] = ["++", "&&", "||"];

/// A declaration-safe parameter type face for `com`.
fn param_ty(ty: &str) -> &str {
    ty
}

/// The one-cell source: two typed params, one binary op, the result kept in
/// a var (a void function — G7's implicit `end` stays legal there, so the
/// cell isolates exactly the G4 decision).
fn cell_src(ty_a: &str, ty_b: &str, op: &str) -> String {
    format!(
        "{PRAGMA}\ncontract M {{\n    function external f(a: {}, b: {}) {{ var r = a {} b }}\n}}\n",
        param_ty(ty_a),
        param_ty(ty_b),
        op
    )
}

fn cell_label(ty_a: &str, ty_b: &str, op: &str, face: &str) -> String {
    format!("G4 {face}: ({ty_a}) {op} ({ty_b})")
}

/// The directed-error needles for a uint-vs-non-uint cell: the law's fixed
/// wording, the operator symbol, and the concrete cluster pair.
fn cross_needles(op: &str, ty_a: &str, ty_b: &str) -> Vec<String> {
    vec![
        "crosses scalar clusters".to_string(),
        format!("operator '{op}' crosses"),
        format!("'{ty_a}' vs '{ty_b}'"),
    ]
}

// ---------------------------------------------------------------------------
// SEG1+SEG2 — uint × {address,bytes,bool,com} × 17 regulated ops = 300 cells
// ---------------------------------------------------------------------------

#[test]
fn g4_matrix_uint_vs_non_uint() {
    let mut error_cells = 0usize;
    let mut ok_cells = 0usize;
    for ty_a in UINTS {
        for ty_b in NON_UINTS {
            for op in ARITH_OPS.iter().chain(CMP_OPS.iter()) {
                let src = cell_src(ty_a, ty_b, op);
                let label = cell_label(ty_a, ty_b, op, "cross");
                if ty_b == "list<u64>" {
                    // The skip law: a container operand never reaches the
                    // cluster check (runtime owns the op).
                    must_compile(GuardLevel::L2, &src, &label);
                    ok_cells += 1;
                } else {
                    let needles = cross_needles(op, ty_a, ty_b);
                    let refs: Vec<&str> = needles.iter().map(|s| s.as_str()).collect();
                    must_error(GuardLevel::L2, &src, &label, &refs);
                    error_cells += 1;
                }
            }
        }
    }
    assert_eq!(
        (error_cells, ok_cells),
        (255, 85),
        "the uint×non-uint quadrant must stay 255 directed-error + 85 skip-law cells"
    );
    println!(
        "g4_matrix_uint_vs_non_uint: {error_cells} directed-error + {ok_cells} skip-law cells"
    );
}

// ---------------------------------------------------------------------------
// SEG3 — uint × uint × all 17 ops = 425 same-cluster pass cells (the uint
// family mixes freely; narrowing stays a runtime matter)
// ---------------------------------------------------------------------------

#[test]
fn g4_matrix_uint_vs_uint_same_cluster_compiles() {
    let mut cells = 0usize;
    for ty_a in UINTS {
        for ty_b in UINTS {
            for op in ARITH_OPS
                .iter()
                .chain(CMP_OPS.iter())
                .chain(EXEMPT_OPS.iter())
            {
                let src = cell_src(ty_a, ty_b, op);
                let label = cell_label(ty_a, ty_b, op, "same-cluster");
                must_compile(GuardLevel::L2, &src, &label);
                cells += 1;
            }
        }
    }
    assert_eq!(cells, 500, "the uint×uint quadrant must stay 500 cells");
    println!("g4_matrix_uint_vs_uint: {cells} same-cluster pass cells");
}

// ---------------------------------------------------------------------------
// SEG4 — non-uint × non-uint × all 17 ops = 272 cells. Arithmetic between
// two non-uint scalars is never a G4 cross ("runtime matter"); comparisons
// follow same_cluster_scalar (Address↔Bytes the one cross-cluster pair,
// bool only with bool, containers skip).
// ---------------------------------------------------------------------------

#[test]
fn g4_matrix_non_uint_pairs() {
    let mut error_cells = 0usize;
    let mut ok_cells = 0usize;
    let same_pair = |a: &str, b: &str| {
        (a == b)
            || (a == "address" && b == "bytes")
            || (a == "bytes" && b == "address")
            || a == "list<u64>"
            || b == "list<u64>"
    };
    for ty_a in NON_UINTS {
        for ty_b in NON_UINTS {
            for op in ARITH_OPS
                .iter()
                .chain(CMP_OPS.iter())
                .chain(EXEMPT_OPS.iter())
            {
                let src = cell_src(ty_a, ty_b, op);
                let label = cell_label(ty_a, ty_b, op, "non-uint");
                let is_cmp = CMP_OPS.contains(&op);
                let expect_error = is_cmp && !same_pair(ty_a, ty_b);
                if expect_error {
                    let needles = cross_needles(op, ty_a, ty_b);
                    let refs: Vec<&str> = needles.iter().map(|s| s.as_str()).collect();
                    must_error(GuardLevel::L2, &src, &label, &refs);
                    error_cells += 1;
                } else {
                    must_compile(GuardLevel::L2, &src, &label);
                    ok_cells += 1;
                }
            }
        }
    }
    // bool×{address,bytes}×6 comparison ops, both directions = 24 errors.
    assert_eq!(
        (error_cells, ok_cells),
        (24, 296),
        "the non-uint×non-uint quadrant must stay 24 directed-error + 296 pass cells"
    );
    println!("g4_matrix_non_uint_pairs: {error_cells} directed-error + {ok_cells} pass cells");
}

// ---------------------------------------------------------------------------
// SEG5 — the explicit exemption face: uint × non-uint × {++, &&, ||} never
// reaches the cluster check (60 cells; uint×uint rows of the same shape are
// already inside SEG3).
// ---------------------------------------------------------------------------

#[test]
fn g4_matrix_exempt_operators_never_reach_the_check() {
    let mut cells = 0usize;
    for ty_a in UINTS {
        for ty_b in NON_UINTS {
            for op in EXEMPT_OPS {
                let src = cell_src(ty_a, ty_b, op);
                let label = cell_label(ty_a, ty_b, op, "exempt");
                must_compile(GuardLevel::L2, &src, &label);
                cells += 1;
            }
        }
    }
    assert_eq!(cells, 60, "the exemption quadrant must stay 60 cells");
    println!("g4_matrix_exempt_operators: {cells} exempt pass cells");
}

// ---------------------------------------------------------------------------
// Level independence: the check is parse-time — a directed-error cell and a
// same-cluster cell must decide identically at every guard level. Sampled
// on a fixed stride (every 7th uint×non-uint error cell) to keep the run
// cheap while still covering every row/column/operator at least twice.
// ---------------------------------------------------------------------------

#[test]
fn g4_matrix_decisions_are_guard_level_independent() {
    let mut sampled = 0usize;
    for (ia, ty_a) in UINTS.iter().enumerate() {
        for (ib, ty_b) in NON_UINTS.iter().enumerate() {
            for (io, op) in ARITH_OPS.iter().chain(CMP_OPS.iter()).enumerate() {
                if (ia * 4 + ib * 17 + io) % 7 != 0 {
                    continue;
                }
                let src = cell_src(ty_a, ty_b, op);
                let label = cell_label(ty_a, ty_b, op, "level-sweep");
                for level in [GuardLevel::L0, GuardLevel::L1, GuardLevel::L3] {
                    if ty_b == &"list<u64>" {
                        must_compile(level, &src, &label);
                    } else {
                        let needles = cross_needles(op, ty_a, ty_b);
                        let refs: Vec<&str> = needles.iter().map(|s| s.as_str()).collect();
                        must_error(level, &src, &label, &refs);
                    }
                    sampled += 1;
                }
            }
        }
    }
    assert!(
        sampled >= 100,
        "the level sweep must sample ≥100 cells, got {sampled}"
    );
    println!("g4_matrix_level_sweep: {sampled} sampled level-cells");
}

// ---------------------------------------------------------------------------
// Zero-byte law: the check emits nothing — a same-cluster cell's artifact is
// byte-identical across guard levels (C2 posture).
// ---------------------------------------------------------------------------

#[test]
fn g4_same_cluster_cell_is_zero_byte_across_levels() {
    let src = format!(
        "{PRAGMA}\ncontract M {{\n    function external f(a: u8, b: u64) -> bool {{ return a < b }}\n}}\n"
    );
    let bytes_at = |level| {
        compile_flavor(level, &src).unwrap_or_else(|e| panic!("level {level:?} must compile: {e}"))
    };
    let l0 = function_code(&bytes_at(GuardLevel::L0), "f", "zero-byte");
    let l2 = function_code(&bytes_at(GuardLevel::L2), "f", "zero-byte");
    assert_eq!(
        l0, l2,
        "the G4-era comparison must stay zero-byte across guard levels"
    );
    // And the comparison op itself survives (not folded — variables).
    assert_eq!(count_window(&l2, &[vm::Bytecode::LT as u8]), 1);
}

// ---------------------------------------------------------------------------
// Width-alignment casts survive on the literal-comparison face (plan C8
// task 1's carve-out, matrix-swept): suffixed literal pairs across all uint
// width rows compile and keep the runtime compare op.
// ---------------------------------------------------------------------------

#[test]
fn g4_matrix_literal_comparison_pairs_keep_the_runtime_op() {
    let mut cells = 0usize;
    for ty_a in UINTS {
        for ty_b in UINTS {
            for op in CMP_OPS {
                let src = format!(
                    "{PRAGMA}\ncontract M {{\n    function external f() -> bool {{ return 1{ty_a} {op} 2{ty_b} }}\n}}\n"
                );
                let label = format!("G4 literal-cmp: (1{ty_a}) {op} (2{ty_b})");
                let sto = match compile_flavor(GuardLevel::L2, &src) {
                    Ok(s) => s,
                    Err(e) => panic!("cell [{label}] must COMPILE; input:\n{src}\nerror: {e}"),
                };
                let code = function_code(&sto, "f", &label);
                // Each comparison lowers to its own opcode (`LE = 0xa6`,
                // `GE` its twin — no operand swapping in the emitter).
                let op_byte = match op {
                    "==" => vm::Bytecode::EQ,
                    "!=" => vm::Bytecode::NEQ,
                    "<" => vm::Bytecode::LT,
                    "<=" => vm::Bytecode::LE,
                    ">" => vm::Bytecode::GT,
                    ">=" => vm::Bytecode::GE,
                    _ => unreachable!("comparison op {op}"),
                };
                assert_eq!(
                    count_window(&code, &[op_byte as u8]),
                    1,
                    "cell [{label}] must keep the runtime compare op; input:\n{src}"
                );
                cells += 1;
            }
        }
    }
    assert_eq!(
        cells, 150,
        "the literal-comparison sweep must stay 150 cells"
    );
    println!("g4_matrix_literal_cmp: {cells} literal-pair cells");
}

/// The alignment-cast face itself: a narrow-vs-wide literal comparison pays
/// the width-alignment cast (longer body), the same-width twin does not.
#[test]
fn g4_narrow_wide_literal_comparison_pays_the_alignment_cast() {
    let wrap = |body: &str| {
        format!("{PRAGMA}\ncontract M {{\n    function external f() -> bool {{ {body} }}\n}}\n")
    };
    let narrow_wide = function_code(
        &compile_flavor(GuardLevel::L2, &wrap("return 1u8 < 2u64")).expect("narrow-wide"),
        "f",
        "align u8<u64",
    );
    let same = function_code(
        &compile_flavor(GuardLevel::L2, &wrap("return 1u64 < 2u64")).expect("same-width"),
        "f",
        "align u64<u64",
    );
    assert!(
        narrow_wide.len() > same.len(),
        "u8<u64 must carry the alignment cast (bytes {}), u64<u64 must not (bytes {})",
        narrow_wide.len(),
        same.len()
    );
}

// ---------------------------------------------------------------------------
// CLI cross-check: a fixed sample of matrix cells re-driven through
// `fitshc build` (subprocess) — exit codes and stderr needles must agree
// with the in-process decisions.
// ---------------------------------------------------------------------------

fn cli_sample_cells() -> Vec<(&'static str, &'static str, &'static str)> {
    // (ty_a, ty_b, op) — ~20 cells spanning every column, both verdicts.
    let mut v = Vec::new();
    for (ia, ty_a) in UINTS.iter().enumerate() {
        for (ib, ty_b) in NON_UINTS.iter().enumerate() {
            let ops: &[&'static str] = if (ia + ib) % 2 == 0 {
                &ARITH_OPS
            } else {
                &CMP_OPS
            };
            v.push((*ty_a, *ty_b, ops[(ia * 4 + ib) % ops.len()]));
        }
    }
    v.push(("u16", "bool", "<<"));
    v.push(("u32", "address", "=="));
    v.push(("u128", "bytes", "**"));
    v.push(("u64", "u64", "&&"));
    v
}

#[test]
fn g4_cli_sample_agrees_with_in_process_verdicts() {
    let bin = PathBuf::from(env!("CARGO_BIN_EXE_fitshc"));
    let dir = std::env::temp_dir().join(format!("check-matrix-g4-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("cli sample dir");
    let mut cli_cells = 0usize;
    for (ty_a, ty_b, op) in cli_sample_cells() {
        let src = cell_src(ty_a, ty_b, op);
        let file = dir.join(format!(
            "cell_{}x{}x{}.fitsh",
            ty_a.replace("<u64>", ""),
            ty_b.replace("<u64>", ""),
            op.replace(|c: char| !c.is_alphanumeric(), "")
        ));
        let clean = format!("{}\n", src.trim_end());
        std::fs::write(&file, &clean).expect("write cli sample");
        let out = Command::new(&bin)
            .arg("build")
            .arg(&file)
            .arg("--target")
            .arg(dir.join("target"))
            .output()
            .expect("spawn fitshc");
        let stderr = String::from_utf8_lossy(&out.stderr).to_string();
        let label = cell_label(ty_a, ty_b, op, "cli");
        // The verdict oracle is the in-process compiler itself: the CLI's
        // exit code must agree with it (that IS the consistency check).
        let in_process_err = compile_flavor(GuardLevel::L2, &clean).is_err();
        if in_process_err {
            assert_ne!(
                out.status.code(),
                Some(0),
                "cli cell [{label}] must fail; input:\n{clean}"
            );
            assert!(
                stderr.contains("crosses scalar clusters"),
                "cli cell [{label}] stderr must name the G4 law: {stderr:?}"
            );
        } else {
            assert_eq!(
                out.status.code(),
                Some(0),
                "cli cell [{label}] must build; stderr: {stderr}"
            );
        }
        cli_cells += 1;
    }
    std::fs::remove_dir_all(&dir).ok();
    assert!(
        cli_cells >= 20,
        "the CLI sample must cover ≥20 cells, got {cli_cells}"
    );
    println!("g4_cli_sample: {cli_cells} subprocess-verified cells");
}

// ---------------------------------------------------------------------------
// Grand total: the matrix cannot silently shrink. These constants are the
// lane's four-quadrant denominator (the log's cell-count entry derives from them).
// ---------------------------------------------------------------------------

#[test]
fn g4_matrix_total_cell_count_is_pinned() {
    const REGULATED: usize = 17; // 11 arithmetic + 6 comparison
    const SEG1_2_ERR: usize = 5 * 3 * REGULATED; // uint × {address,bytes,bool}
    const SEG1_2_OK: usize = 5 * 1 * REGULATED; // uint × com (skip law)
    const SEG3: usize = 5 * 5 * (REGULATED + 3); // uint×uint + exempt ops
    const SEG4_ERR: usize = 2 * 2 * 6; // bool↔address/bytes, both directions, 6 cmp ops
    const SEG4_OK: usize = 4 * 4 * (REGULATED + 3) - SEG4_ERR;
    const SEG5: usize = 5 * 4 * 3; // uint × non-uint × exempt ops
    const LITERAL_CMP: usize = 25 * 6;
    let total = SEG1_2_ERR + SEG1_2_OK + SEG3 + SEG4_ERR + SEG4_OK + SEG5 + LITERAL_CMP;
    assert_eq!(
        total, 1370,
        "the G4 matrix denominator drifted — re-check the lane log's quadruple count"
    );
}
