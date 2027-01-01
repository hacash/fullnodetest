//! Compare the RV64 visitor with an independent, exhaustive inventory of
//! source operands. The RV64 visitor follows the expansion of a field
//! operation exactly once, without visiting its source base again.
//! The same corpus also runs through both code generators and engines.

#![cfg(test)]

use super::super::*;
use crate::fitshc::compile_body::compile_body_with_structs_for_tests;
use crate::lang::Tokenizer;
use crate::lang::syntax::Syntax;
use ::rv64::{CalcFnObj, CalcRunLimits};

/* ---------------- corpus ---------------- */

/// The struct corpus source, contract-shaped (the R2 kernel-table path
/// builds the env from exactly this shape).
const S2_CONTRACT: &str = r#"contract C {
  struct Point { x: u64, y: u64 }
  function rv64im k() -> bytes {
    var q = ref Point { x: 1u64, y: 2u64 }
    q.x += 7u64
    q.y = q.x * 2u64
    return q as bytes
  }
}"#;

/// The S2 body proper (no contract wrapper) — the corpus both backends run:
/// creation, compound field assignment, field write, field reads (value +
/// receiver + condition positions), a value-if over field reads, freeze.
const S2_BODY: &str = r#"var q = ref Point { x: 1u64, y: 2u64 }
q.x += 7u64
q.y = q.x * 2u64
var i = 0u64
var s = 0u64
while i < 3 { s += q.x
  i += 1 }
var d = if s > 12 { q.x } else { q.y }
return (q as bytes) ++ (d as bytes)"#;

/// Plain node-type zoo (no structs): while, list + map creation and reads,
/// byte assembly, casts — the rest of the IRNode population.
const PLAIN_BODY: &str = r#"var n = 0u64
var acc = 0u64
var l = [1, 2, 3]
var m = map { 1: 10, 2: 20 }
var buf = 0x0102030405060708090a
while n < 4 {
  acc += l[0] + m[1]
  n += 1
}
var d = if acc > 3 { 7 } else { 9 }
var c = choose(acc > 100, d, 5)
var w = (byte(buf, 0) as u64) * 256 | byte(buf, 1)
var x = buf_cut(buf, 2, 4) ++ buf_right(1, buf)
return (c * 3 + w) as bytes ++ x"#;

fn s2_env() -> crate::lang::syntax::StructEnv {
    let tokens = Tokenizer::new(S2_CONTRACT.as_bytes(), crate::test_address_policy())
        .parse_with_spans()
        .unwrap();
    crate::fitshc::parse_top::kernel_struct_env_for_kernel(
        &tokens.0,
        "k",
        crate::lang::syntax::GuardLevel::L2,
    )
    .unwrap()
}

fn compile_struct(body: &str) -> IRNodeArray {
    compile_struct_env(body, s2_env())
}

fn compile_struct_env(body: &str, env: crate::lang::syntax::StructEnv) -> IRNodeArray {
    let tokens = Tokenizer::new(body.as_bytes(), crate::test_address_policy())
        .parse()
        .unwrap();
    compile_body_with_structs_for_tests(tokens, &env).unwrap().0
}

fn kernel_env(contract: &str, kernel: &str) -> crate::lang::syntax::StructEnv {
    let tokens = Tokenizer::new(contract.as_bytes(), crate::test_address_policy())
        .parse_with_spans()
        .unwrap();
    crate::fitshc::parse_top::kernel_struct_env_for_kernel(
        &tokens.0,
        kernel,
        crate::lang::syntax::GuardLevel::L2,
    )
    .unwrap()
}

fn compile_plain(body: &str) -> IRNodeArray {
    let tokens = Tokenizer::new(body.as_bytes(), crate::test_address_policy())
        .parse()
        .unwrap();
    crate::fitshc::compile_body(
        tokens,
        Vec::new(),
        &[],
        &[],
        false,
        &crate::test_address_policy(),
    )
    .unwrap()
    .0
}

/* ---------------- the contract walk ---------------- */

/// Keep this exhaustive. A new source operation must state what it evaluates.
fn direct_ir_fields(node: &FitIR) -> Vec<&FitIR> {
    use crate::ir::FitExt;
    use vmwire::rt::ir::IRView;
    match node.view() {
        IRView::Single(n) => vec![&n.subx],
        IRView::Double(n) => vec![&n.subx, &n.suby],
        IRView::Triple(n) => vec![&n.subx, &n.suby, &n.subz],
        IRView::Quad(n) => vec![&n.subx, &n.suby, &n.subz, &n.subw],
        IRView::Quint(n) => vec![&n.suba, &n.subb, &n.subc, &n.subd, &n.sube],
        IRView::Param1Single(n) => vec![&n.subx],
        IRView::Param1Double(n) => vec![&n.subx, &n.suby],
        IRView::Param1Triple(n) => vec![&n.subx, &n.suby, &n.subz],
        IRView::Param1Quad(n) => vec![&n.subx, &n.suby, &n.subz, &n.subw],
        IRView::Param2Single(n) => vec![&n.subx],
        IRView::ParamsSingle(n) => vec![&n.subx],
        IRView::Array(n) => n.iter().map(Box::as_ref).collect(),
        IRView::Leave { value, .. } => value.as_deref().into_iter().collect(),
        IRView::Ext(x) => match x {
            FitExt::LocalUpdate(u) => vec![&u.value],
            FitExt::ItemUpdate(u) => vec![&u.value, &u.receiver, &u.index],
            FitExt::Construct(c) => c.fields.iter().map(Box::as_ref).collect(),
            FitExt::Convert(c) => vec![&c.value],
            FitExt::FieldRead(r) => vec![&r.field.base],
            FitExt::FieldWrite(w) => vec![&w.field.base, &w.value],
            FitExt::FieldUpdate(u) => vec![&u.value, &u.field.base],
        },
        IRView::Bytecodes(_)
        | IRView::Leaf(_)
        | IRView::Param1(_)
        | IRView::Param2(_)
        | IRView::Params(_) => Vec::new(),
    }
}

#[test]
fn d16a_children_cover_ir_operands_on_both_corpora() {
    let trees: Vec<IRNodeArray> = vec![
        compile_struct(S2_BODY),
        compile_plain(PLAIN_BODY),
        compile_plain("var a = [1u64]\na[0] += 2u64\nreturn a[0] as bytes"),
    ];
    let mut visited = 0usize;
    let mut construct_seen = false;
    let mut field_read_seen = false;
    for ir in trees {
        fn go(
            node: &FitIR,
            visited: &mut usize,
            construct_seen: &mut bool,
            field_read_seen: &mut bool,
        ) {
            *visited += 1;
            if node.as_construct().is_some() {
                *construct_seen = true;
            }
            if node.as_field_read().is_some() {
                *field_read_seen = true;
            }
            // content coverage: every IRNode-holding field's print() text
            // must appear in the children() closure of this node
            let mut closure: Vec<String> = Vec::new();
            fn collect(n: &FitIR, out: &mut Vec<String>) {
                out.push(n.print());
                for c in children(n) {
                    collect(c, out);
                }
            }
            collect(node, &mut closure);
            let fields = direct_ir_fields(node);
            if let FitIR::Ext(ext) = node {
                let operands = ext.children();
                assert_eq!(operands.len(), fields.len());
                for (source, actual) in fields.iter().zip(operands) {
                    assert!(std::ptr::eq(*source, actual), "wrong source operand order");
                }
                if let Some(expanded) = ext.expanded() {
                    let visited = children(node);
                    assert_eq!(visited.len(), 1);
                    assert!(std::ptr::eq(visited[0], expanded));
                }
            }
            for f in fields {
                let text = f.print();
                assert!(
                    closure.contains(&text),
                    "D16-a violation at node [{}] (op {}): operand subtree \
                     [{text}] is NOT covered by children()",
                    node.print(),
                    Bytecode::try_from_u8(node.bytecode())
                        .map(|o| format!("{o:?}"))
                        .unwrap_or_else(|_| "?".to_string()),
                );
            }
            for c in children(node) {
                go(c, visited, construct_seen, field_read_seen);
            }
        }
        go(
            &FitIR::from(ir),
            &mut visited,
            &mut construct_seen,
            &mut field_read_seen,
        );
    }
    // Exercise real typed operations as well as ordinary instructions.
    assert!(construct_seen, "corpus contains no Construct");
    assert!(field_read_seen, "corpus contains no FieldRead");
    assert!(visited > 50, "corpus walk visited only {visited} nodes");
}

/* ---------------- both backend contexts ---------------- */

#[test]
fn named_and_grouped_literals_share_the_canonical_rv64_encoding() {
    let policy = crate::test_address_policy();
    let bare = compile_plain("var k = 3 return (k + 1) as bytes");
    let grouped = compile_plain("var k = (3) return (k + 1) as bytes");
    let named = compile_plain("const X = 3 var k = X return (k + 1) as bytes");
    let lifted = crate::ir::lower_body(&bare)
        .unwrap()
        .lift()
        .into_array()
        .unwrap();
    for mode in [Rv64Mode::Im, Rv64Mode::Imc, Rv64Mode::ImcRemap] {
        let expected = lower_body_mode(&bare, false, mode, &policy).unwrap();
        for tree in [&grouped, &named, &lifted] {
            let actual = lower_body_mode(tree, false, mode, &policy).unwrap();
            assert_eq!(actual.code, expected.code, "{mode:?}");
            assert_eq!(actual.pool, expected.pool, "{mode:?}");
        }
    }
}

/// The expected S2 result: x = 1+7 = 8, y = x*2 = 16, frozen as the list's
/// element bytes (each u64 big-endian — `extract_bytes`), then `++ (d as
/// bytes)` with d = q.x = 8 (s = 3*8 = 24 > 12 takes the then-arm).
const S2_EXPECTED: &[u8] = &[
    0, 0, 0, 0, 0, 0, 0, 8, // x
    0, 0, 0, 0, 0, 0, 0, 16, // y
    0, 0, 0, 0, 0, 0, 0, 8, // d
];

fn run_rv64(ir: &IRNodeArray) -> Vec<u8> {
    let lo = lower_body_mode(ir, false, Rv64Mode::Im, &crate::test_address_policy()).unwrap();
    let cap = SpaceCap::new(0);
    let container = lo.pack_segments(&cap, 64, 5120, 1280).unwrap();
    let fno = CalcFnObj::build_default(container).unwrap();
    let exec = fno.run(
        &[],
        CalcRunLimits {
            cycles: 50_000_000,
            resource: -1,
            deadline: None,
        },
    );
    match exec.result {
        Ok(out) => out,
        Err(e) => panic!("rv64 kernel aborted: {e:?} exit={}", exec.exit_code),
    }
}

fn run_vm(body: &str) -> Vec<u8> {
    run_vm_env(body, s2_env())
}

fn run_vm_env(body: &str, env: crate::lang::syntax::StructEnv) -> Vec<u8> {
    // The VM context: the struct-aware parser lowers the same body, the
    // wrappers serialize through codegen (transparent), the bytecode
    // interpreter executes the bytes. The consensus Main entry enforces the
    // zero-return policy — a nonzero bytes return reverts with the exact
    // value in the detail (the same face `characterization_exit_tests`
    // pins: "main call return error bytes 0x…"), so the parity observation
    // reads the value back out of the revert text.
    let tokens = Tokenizer::new(body.as_bytes(), crate::test_address_policy())
        .parse()
        .unwrap();
    let ir = Syntax::new(tokens)
        .with_structs(env)
        .parse(&crate::test_address_policy())
        .unwrap()
        .0;
    let buf = hvm_codegen::codegen(&crate::ir::lower_body(&ir).unwrap()).unwrap();
    let err = crate::test_vm::main(buf)
        .expect_err("nonzero bytes return must revert (zero-return policy)")
        .to_string();
    let marker = "bytes 0x";
    let pos = err
        .rfind(marker)
        .unwrap_or_else(|| panic!("revert text carries no bytes value: {err}"));
    let hex = &err[pos + marker.len()..];
    let hex = hex.trim_end_matches(|c: char| !(c.is_ascii_digit() || c.is_ascii_hexdigit()));
    (0..hex.len() / 2)
        .map(|i| u8::from_str_radix(&hex[i * 2..i * 2 + 2], 16).expect("hex byte"))
        .collect()
}

#[test]
fn d16a_s2_semantics_agree_on_both_backends() {
    let ir = compile_struct(S2_BODY);
    let rv = run_rv64(&ir);
    assert_eq!(rv, S2_EXPECTED, "rv64 backend bytes");
    {
        let vm = run_vm(S2_BODY);
        assert_eq!(vm, S2_EXPECTED, "VM bytecode bytes");
        assert_eq!(rv, vm, "backend parity");
    }
}

#[test]
fn d16a_plain_corpus_still_lowers_and_runs() {
    let ir = compile_plain(PLAIN_BODY);
    // the zoo body lowers + executes (a missed children() arm breaks the
    // plan or the web long before the bytes could matter)
    let out = run_rv64(&ir);
    assert!(!out.is_empty(), "plain corpus produced no output");
}

/// A wrapper parked in every shape-sensitive position the corpus can reach
/// (condition, arms, receiver, index, freeze source) lowers without any
/// "shape unexpected" — the regression face of the audit's p1–p9 class.
#[test]
fn d16a_no_shape_unexpected_anywhere() {
    let ir = compile_struct(S2_BODY);
    if let Err(e) = lower_body_mode(&ir, false, Rv64Mode::Im, &crate::test_address_policy()) {
        let msg = e.to_string();
        assert!(
            !msg.contains("shape unexpected"),
            "wrapper transparency regression: {msg}"
        );
        panic!("struct corpus must lower, got: {msg}");
    }
}

/// Token-shape sanity for the R2 helper the env came from (the contract
/// corpus doubles as its fixture): the kernel's env must resolve Point.
#[test]
fn d16a_env_resolves_declared_struct() {
    let env = s2_env();
    assert!(
        env.schema("Point").is_some(),
        "kernel_struct_env_for_kernel must expose the owning block's Point"
    );
}

/// The R2 library path (parse_func → ParseState::struct_env_for_kernel):
/// compiling the contract with NO injected kernel containers lowers the
/// rv64im body inside the ParseState scope. A pre-C3 compiler dies here
/// with "'Point' is not a declared struct" (the C3 grammar-visibility
/// error); with the wiring the kernel lowers through the rv64 backend and
/// the whole contract compiles.
#[test]
fn d16a_library_path_resolves_struct_table() {
    // success IS the assertion: a pre-C3 compiler rejects the source with
    // "'Point' is not a declared struct" at the kernel body's first struct
    // construct (the C3 grammar-visibility error).
    let (_out, _warnings) = crate::fitshc::compile_with_rv64im_and_warnings(
        S2_CONTRACT,
        &[],
        &crate::test_address_policy(),
    )
    .unwrap_or_else(|e| panic!("library-path struct kernel must compile: {e}"));
}

/* ---------------- S1/S4 twins (D16-a extension) ---------------- *
 * The value-form and value-container bodies run in BOTH
 * backends and must produce byte-identical outputs — the R3 fold's
 * assembly, the bytes-slot field chains, and the FrameBytes
 * container rows (the D11-a bytes law at container scale) all face the
 * interpreter here. */

/// value-form construction (fixed + varlen frame segment), field
/// write, compound, freeze (`as bytes`), decode guard (`as Point`, the
/// A-family at the kernel's default L2 — the C1 total<=255 + C4
/// dispatch + bool normalization series), nested field read.
const S1_CONTRACT: &str = r#"contract C1 {
  struct Point { x: u64, y: u64 }
  struct VL { h: u64, t: bytes }
  function rv64im k() -> bytes {
    var p = Point { x: 1u64, y: 2u64 }
    p.x = 9u64
    p.y += p.x
    var d = (p as bytes) as Point
    var v = VL { h: 8u64, t: 0x010203 }
    return (p as bytes) ++ (d.y as bytes) ++ (v as bytes)
  }
}"#;

const S1_BODY: &str = r#"var p = Point { x: 1u64, y: 2u64 }
p.x = 9u64
p.y += p.x
var d = (p as bytes) as Point
var v = VL { h: 8u64, t: 0x010203 }
return (p as bytes) ++ (d.y as bytes) ++ (v as bytes)"#;

/// p after the write+compound = (9, 11); the decode guard reads y = 11
/// back; the varlen wire = BE(8) ++ len8(0x03) ++ 0x010203 (the D-S18
/// frame segment law).
const S1_EXPECTED: &[u8] = &[
    0, 0, 0, 0, 0, 0, 0, 9, // p.x
    0, 0, 0, 0, 0, 0, 0, 11, // p.y
    0, 0, 0, 0, 0, 0, 0, 11, // d.y (decoded)
    0, 0, 0, 0, 0, 0, 0, 8, // v.h
    3, // v.t len8
    1, 2, 3, // v.t
];

/// container creation from inline fold-root elements (the
/// static_bytes_len oracle), element reads, `coll[i].x = v` patch,
/// `coll[i].x += v` compound, whole-element store, looped field reads.
const S4_CONTRACT: &str = r#"contract C4 {
  struct Point { x: u64, y: u64 }
  function rv64im k() -> bytes {
    var coll: list<Point> = [Point { x: 1u64, y: 2u64 }, Point { x: 3u64, y: 4u64 }]
    coll[0].x = 9u64
    coll[1].x += 5u64
    var a = coll[0]
    var b = coll[1]
    coll[0] = Point { x: 7u64, y: 8u64 }
    var i = 0u64
    var s = 0u64
    while i < 2 { s += coll[i].x + coll[i].y
      i += 1 }
    return (a as bytes) ++ (b as bytes) ++ (coll[0] as bytes) ++ (s as bytes)
  }
}"#;

const S4_BODY: &str = r#"var coll: list<Point> = [Point { x: 1u64, y: 2u64 }, Point { x: 3u64, y: 4u64 }]
coll[0].x = 9u64
coll[1].x += 5u64
var a = coll[0]
var b = coll[1]
coll[0] = Point { x: 7u64, y: 8u64 }
var i = 0u64
var s = 0u64
while i < 2 { s += coll[i].x + coll[i].y
  i += 1 }
return (a as bytes) ++ (b as bytes) ++ (coll[0] as bytes) ++ (s as bytes)"#;

/// a = the patched row (9, 2); b = the compounded row (8, 4); the stored
/// row (7, 8); s = (7+8) + (8+4) = 27.
const S4_EXPECTED: &[u8] = &[
    0, 0, 0, 0, 0, 0, 0, 9, // a.x
    0, 0, 0, 0, 0, 0, 0, 2, // a.y
    0, 0, 0, 0, 0, 0, 0, 8, // b.x
    0, 0, 0, 0, 0, 0, 0, 4, // b.y
    0, 0, 0, 0, 0, 0, 0, 7, // stored row x
    0, 0, 0, 0, 0, 0, 0, 8, // stored row y
    0, 0, 0, 0, 0, 0, 0, 27, // s
];

fn compile_s1(body: &str) -> IRNodeArray {
    compile_struct_env(body, kernel_env(S1_CONTRACT, "k"))
}

fn compile_s4(body: &str) -> IRNodeArray {
    compile_struct_env(body, kernel_env(S4_CONTRACT, "k"))
}

fn run_rv64_env(ir: &IRNodeArray) -> Vec<u8> {
    run_rv64(ir)
}

#[test]
fn d16a_s1_value_semantics_agree_on_both_backends() {
    let ir = compile_s1(S1_BODY);
    let rv = run_rv64_env(&ir);
    assert_eq!(rv, S1_EXPECTED, "rv64 backend bytes");
    {
        let vm = run_vm_env(S1_BODY, kernel_env(S1_CONTRACT, "k"));
        assert_eq!(vm, S1_EXPECTED, "VM bytecode bytes");
        assert_eq!(rv, vm, "backend parity");
    }
}

#[test]
fn d16a_s4_container_semantics_agree_on_both_backends() {
    let ir = compile_s4(S4_BODY);
    let rv = run_rv64_env(&ir);
    assert_eq!(rv, S4_EXPECTED, "rv64 backend bytes");
    {
        let vm = run_vm_env(S4_BODY, kernel_env(S4_CONTRACT, "k"));
        assert_eq!(vm, S4_EXPECTED, "VM bytecode bytes");
        assert_eq!(rv, vm, "backend parity");
    }
}

mod semantic_regressions;
