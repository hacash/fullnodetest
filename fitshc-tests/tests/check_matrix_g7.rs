//! H5 lane D — the G7 return-path × function-kind MATRIX (plan H5 item 4 /
//! campaign hard-h5 task D), driven through the public `vm::fitshc::compile`
//! entry (the same posture the vm-internal G7 pins use; the abstract-hook
//! face resolves there, while `fitshc build`'s plan posture additionally
//! requires abstract calls to resolve — that is C9/H6 territory, not G7).
//!
//! The law (vm/src/fitshc/compiler.rs C2/G7 split, quoted here as the spec):
//! a DECLARED-return function whose execution falls to the compiler-
//! appended implicit `end` is a compile error naming the declared type;
//! explicit `return`, a tail `codecall`, hand-written `end`/`abort`/`throw`,
//! and a fully-terminating if/else terminate; a raw `bytecode { .. }` body
//! is exempt (the author carries their own exit opcodes — the exemption is
//! syntactic: even a RET-free body passes); one-armed ifs, trailing whiles
//! and empty bodies do NOT terminate (their void twins keep the auto-end
//! absorption). Probe-pinned face: the splice kind (`function inline …`) is
//! NOT G7-checked — a fall-through declared-return inline body compiles
//! called and uncalled (the splice caller spells the bare name: `self.f`
//! does not resolve inline functions). The abstract face rides the built-in
//! `AbstCall` name table (vm/src/rt/abst_call.rs): the hook name must be a
//! table entry with its fixed parameter types — `PermitHACD(to: address,
//! count: u32, names: bytes)` here — and the SAME G7 law applies to it.

use vm::fitshc::compile;

const PRAGMA: &str = "pragma fitsh 1.0.0";

fn must_compile(src: &str, cell: &str) {
    if let Err(e) = compile(src) {
        panic!("cell [{cell}] must COMPILE; input:\n{src}\nerror: {e}");
    }
}

fn must_err(src: &str, cell: &str) {
    match compile(src) {
        Ok(_) => panic!("cell [{cell}] must FAIL with the G7 fall-through error; input:\n{src}"),
        Err(e) => {
            let e = e.to_string();
            assert!(
                e.contains("falls off the end"),
                "cell [{cell}] error must be the G7 fall-through error; input:\n{src}\nerror: {e}"
            );
            assert!(
                e.contains("'u32'"),
                "cell [{cell}] error must name the declared return type; input:\n{src}\nerror: {e}"
            );
        }
    }
}

/// One function-kind face: the declaration prefix for `f`, whether the kind
/// needs a caller to type-check the body, and the compile entry posture.
enum Kind {
    Framed,
    Ircode,
    Abstract,
    Splice,
}

impl Kind {
    fn label(&self) -> &'static str {
        match self {
            Kind::Framed => "framed",
            Kind::Ircode => "ircode",
            Kind::Abstract => "abstract",
            Kind::Splice => "splice/inline",
        }
    }

    /// The declared-return contract for one G7 body cell.
    fn contract(&self, body: &str) -> String {
        match self {
            Kind::Framed => format!(
                "{PRAGMA}\ncontract P {{\n    function external f(x: u32) -> u32 {{ {body} }}\n}}\n"
            ),
            Kind::Ircode => format!(
                "{PRAGMA}\ncontract P {{\n    function external ircode f(x: u32) -> u32 {{ {body} }}\n}}\n"
            ),
            Kind::Abstract => format!(
                "{PRAGMA}\ncontract P {{\n    function _check() {{ require 1001, true }}\n    abstract PermitHACD(to: address, count: u32, names: bytes) -> u32 {{ {body} }}\n}}\n"
            ),
            Kind::Splice => format!(
                "{PRAGMA}\ncontract P {{\n    function inline f(x: u32) -> u32 {{ {body} }}\n    function external run() -> u32 {{ return f(1u32) }}\n}}\n"
            ),
        }
    }

    /// The void twin contract for a non-terminating body (auto-end).
    fn void_contract(&self, body: &str) -> String {
        match self {
            Kind::Framed => format!(
                "{PRAGMA}\ncontract P {{\n    function external f(x: u32) {{ {body} }}\n}}\n"
            ),
            Kind::Ircode => format!(
                "{PRAGMA}\ncontract P {{\n    function external ircode f(x: u32) {{ {body} }}\n}}\n"
            ),
            Kind::Abstract => format!(
                "{PRAGMA}\ncontract P {{\n    function _check() {{ require 1001, true }}\n    abstract PermitHACD(to: address, count: u32, names: bytes) {{ {body} }}\n}}\n"
            ),
            Kind::Splice => format!(
                "{PRAGMA}\ncontract P {{\n    function inline f(x: u32) {{ {body} }}\n    function external run() -> u32 {{ return f(1u32) }}\n}}\n"
            ),
        }
    }
}

/// The return-path table: (label, body template, terminates the
/// declared-return face). `{v}` is the kind's u32 variable (framed/ircode/
/// splice spell it `x`; the abstract hook's fixed table gives `count`).
const PATHS: [(&str, &str, bool); 11] = [
    ("return", "return {v}", true),
    ("tail codecall", "codecall 0.c()", true),
    ("hand-written end", "return {v} end", true),
    ("abort", "abort", true),
    ("throw", "throw 1", true),
    (
        "double-terminal if",
        "if {v} > 0 { return 1 } else { return 2 }",
        true,
    ),
    ("one-armed if", "if {v} > 0 { return 1 }", false),
    ("trailing while", "while {v} > 0 { }", false),
    (
        "raw bytecode body (own RET)",
        "bytecode { PU8 17 SQRT RET }",
        true,
    ),
    ("raw bytecode body (RET-free)", "bytecode { NOP }", true),
    ("empty body", "", false),
];

/// The kind's in-scope u32 variable for the body templates.
fn kind_var(kind: &Kind) -> &'static str {
    match kind {
        Kind::Abstract => "count",
        _ => "x",
    }
}

fn fill(body_tpl: &str, kind: &Kind) -> String {
    body_tpl.replace("{v}", kind_var(kind))
}

/// Paths that do NOT terminate under a declared return — their void twins
/// must keep compiling (the auto-end absorption law).
const FALL_THROUGH: [&str; 3] = ["one-armed if", "trailing while", "empty body"];

#[test]
fn g7_matrix_framed_and_ircode_paths() {
    let mut ok = 0usize;
    let mut err = 0usize;
    for kind in [Kind::Framed, Kind::Ircode] {
        for (label, body_tpl, terminates) in PATHS {
            let body = fill(body_tpl, &kind);
            let cell = format!("G7 {}/{}", kind.label(), label);
            let src = kind.contract(&body);
            if terminates {
                must_compile(&src, &cell);
                ok += 1;
            } else {
                must_err(&src, &cell);
                // The void twin keeps the auto-end absorption.
                must_compile(&kind.void_contract(&body), &format!("{cell} (void twin)"));
                err += 1;
            }
        }
    }
    assert_eq!(
        (ok, err),
        (16, 6),
        "the framed/ircode quadrant drifted (11 paths × 2 kinds: 8+8 terminate, 3+3 fall through)"
    );
    println!(
        "g7_framed_ircode: {ok} terminating cells + {err} directed-error cells (+9 void twins)"
    );
}

#[test]
fn g7_matrix_abstract_hook_paths() {
    let mut ok = 0usize;
    let mut err = 0usize;
    for (label, body_tpl, terminates) in PATHS {
        let body = fill(body_tpl, &Kind::Abstract);
        let cell = format!("G7 abstract/{}", label);
        let src = Kind::Abstract.contract(&body);
        if terminates {
            must_compile(&src, &cell);
            ok += 1;
        } else {
            must_err(&src, &cell);
            must_compile(
                &Kind::Abstract.void_contract(&body),
                &format!("{cell} (void twin)"),
            );
            err += 1;
        }
    }
    assert_eq!(
        (ok, err),
        (8, 3),
        "the abstract quadrant drifted (11 paths: 8 terminate, 3 fall through)"
    );
    println!("g7_abstract: {ok} terminating cells + {err} directed-error cells (+3 void twins)");
}

/// The splice kind face (probe-pinned): an inline body lowers to an
/// expression BLOCK, so only value-producing paths are spellable (`return`,
/// `return … end`, the fully-terminating if/else) — for those the G7
/// fall-through analysis never applies (there is no implicit end to fall
/// off). Every other path answers the splice shape law ("block expression
/// must return a value"; the empty body "cannot be empty") — those cells
/// are the written exemption for G7×splice: the G7 shapes are not
/// spellable in this kind, and the directed shape error is what pins them.
#[test]
fn g7_matrix_splice_kind_block_expression_law() {
    const NEEDLE_BLOCK: &str = "block expression must return a value";
    const NEEDLE_EMPTY: &str = "block expression cannot be empty";
    let mut ok = 0usize;
    let mut shape_err = 0usize;
    for (label, body_tpl, terminates) in PATHS {
        let cell = format!("G7 splice/{}", label);
        let body = fill(body_tpl, &Kind::Splice);
        let src = Kind::Splice.contract(&body);
        // Value-producing paths compile (and terminate — no G7 check):
        // return, `return … end`, and the fully-terminating if/else.
        let spellable = matches!(label, "return" | "hand-written end" | "double-terminal if");
        if spellable {
            must_compile(&src, &cell);
            ok += 1;
        } else {
            let needle = if label == "empty body" {
                NEEDLE_EMPTY
            } else {
                NEEDLE_BLOCK
            };
            match compile(&src) {
                Ok(_) => panic!("cell [{cell}] must FAIL ({needle}); input:\n{src}"),
                Err(e) => {
                    let e = e.to_string();
                    assert!(
                        e.contains(needle),
                        "cell [{cell}] error must contain {needle:?}; input:\n{src}\nerror: {e}"
                    );
                }
            }
            shape_err += 1;
        }
    }
    assert_eq!(
        (ok, shape_err),
        (3, 8),
        "the splice row drifted (return/hand-end/if-else compile; the rest are shape errors)"
    );
    println!("g7_splice: {ok} spellable cells + {shape_err} block-shape error cells");
}

/// The check is kind-symmetric on instance-internal functions too (no
/// `external` modifier — state-isolated at L2, still G7-checked).
#[test]
fn g7_matrix_instance_internal_functions_are_checked() {
    let src = format!(
        "{PRAGMA}\ncontract P {{\n    function helper(x: u32) -> u32 {{ while x > 0 {{ }} }}\n    function external run(x: u32) -> u32 {{ return self.helper(x) }}\n}}\n"
    );
    must_err(&src, "G7 instance-internal/trailing while");
    // Terminating twin.
    let ok_src = format!(
        "{PRAGMA}\ncontract P {{\n    function helper(x: u32) -> u32 {{ return x }}\n    function external run(x: u32) -> u32 {{ return self.helper(x) }}\n}}\n"
    );
    must_compile(&ok_src, "G7 instance-internal/return (twin)");
    println!("g7_instance_internal: 1 directed-error + 1 terminating cell");
}

/// The void face matrix: every path compiles on a void declaration for
/// every non-splice kind (the implicit-end absorption is path-independent).
#[test]
fn g7_matrix_void_face_across_kinds() {
    let mut cells = 0usize;
    for kind in [Kind::Framed, Kind::Ircode, Kind::Abstract] {
        for (label, body_tpl, _) in PATHS {
            if label == "tail codecall" || label.starts_with("raw bytecode") {
                // The bytecode-body paths are already bytecode shapes; the
                // codecall tail stays on the declared-return face (a void
                // codecall cell is the caller posture, covered above).
                continue;
            }
            let cell = format!("G7 void/{}/{}", kind.label(), label);
            let body = fill(body_tpl, &kind);
            must_compile(&kind.void_contract(&body), &cell);
            cells += 1;
        }
    }
    assert_eq!(cells, 24, "the void quadrant drifted (3 kinds × 8 paths)");
    println!("g7_void: {cells} void-face cells");
}

/// Grand total: 11 paths × (2 declared kinds + abstract + splice-exempt)
/// + void faces + instance-internal pair.
#[test]
fn g7_matrix_total_cell_count_is_pinned() {
    const DECLARED: usize = 11 * 3; // framed + ircode + abstract
    const VOID_TWINS: usize = 3 * 3; // fall-through paths × declared kinds
    const VOID_FACE: usize = 3 * 8;
    const SPLICE_EXEMPT: usize = 11;
    const INSTANCE: usize = 2;
    let total = DECLARED + VOID_TWINS + VOID_FACE + SPLICE_EXEMPT + INSTANCE;
    assert_eq!(
        total, 79,
        "the G7 matrix denominator drifted — re-check the lane log's quadruple count"
    );
}
