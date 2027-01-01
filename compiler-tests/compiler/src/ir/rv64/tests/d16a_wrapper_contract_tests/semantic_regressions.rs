//! Compare each RV64 mode with both the sandbox and explicit wire values.
//! Different RV64 inputs can agree on the same wrong result.
use super::super::helpers::exec_ir_mode;
use super::*;
use crate::ir::{VmIR, encode_body};
use vmwire::rt::ir::parse_ir_body;

const MODES: [Rv64Mode; 3] = [Rv64Mode::Im, Rv64Mode::Imc, Rv64Mode::ImcRemap];

fn lift(bytes: &[u8]) -> IRNodeArray {
    let lifted = VmIR::from(parse_ir_body(bytes).unwrap())
        .lift()
        .into_array()
        .unwrap();
    assert_eq!(encode_body(&lifted).unwrap(), bytes);
    lifted
}

// The sandbox starts empty. A zero-argument kernel may have an explicit
// prelude that discards its nil argument.
fn sandbox_code(body: &IRNodeArray, bytes: &[u8]) -> Vec<u8> {
    let mut code = Vec::new();
    if body
        .iter()
        .take(2)
        .any(|s| s.opcode() == Some(Bytecode::POP))
    {
        code.push(Bytecode::PNIL as u8);
    }
    code.extend(hvm_codegen::convert_ir_to_runtime_bytecode(bytes).unwrap());
    code
}

fn reference(body: &IRNodeArray, expected: &[u8]) -> IRNodeArray {
    let bytes = encode_body(body).unwrap();
    let crate::Value::Bytes(value) =
        crate::test_vm::sandbox(sandbox_code(body, &bytes), None).unwrap()
    else {
        panic!("expected a byte result from HVM");
    };
    assert_eq!(value.as_slice(), expected, "HVM");
    lift(&bytes)
}

// In-memory lowering preserves RawOnly variants. Their normalized wire
// form uses IRBYTECODE, which exercises a different recognition path.
fn variants(body: IRNodeArray, expected: &[u8]) -> [(&'static str, IRNodeArray); 3] {
    let wire = reference(&body, expected);
    let lifted = crate::ir::lower_body(&body)
        .unwrap()
        .lift()
        .into_array()
        .unwrap();
    assert_eq!(encode_body(&lifted).unwrap(), encode_body(&body).unwrap());
    [("source", body), ("lifted", lifted), ("wire", wire)]
}

fn agrees(name: &str, body: IRNodeArray, expected: &[u8]) {
    for (kind, tree) in &variants(body, expected) {
        for mode in MODES {
            let out = exec_ir_mode(tree, None, mode);
            assert_eq!(out.result.unwrap(), expected, "{name} {kind} {mode:?}");
        }
    }
}

fn rejected(body: &IRNodeArray, diagnostic: &str) {
    for mode in MODES {
        let err = lower_body_mode(body, false, mode, &crate::test_address_policy())
            .err()
            .expect("kernel unexpectedly accepted");
        assert!(err.msg.contains(diagnostic), "{mode:?}: {err}");
    }
}

#[test]
fn value_blocks_keep_stores_read_in_the_same_expression() {
    for (source, expected) in [
        ("return ({ var t = 2u64 t }) as bytes", 2u64),
        ("return ({ var t = 2u64 t + t }) as bytes", 4),
        ("return (3u64 + { var t = 2u64 t + t }) as bytes", 7),
        ("var t = 2u64 return ({ t + t }) as bytes", 4),
        (
            "return ({ var t = 2u64 t + { var u = 3u64 u + u } }) as bytes",
            8,
        ),
        ("var x = 2u64 return ({ x = x + 1u64 x + x }) as bytes", 6),
        (
            "var y = { var x = 2u64 x + x } return ((y + { var x = 3u64 x + x }) as u64) as bytes",
            10,
        ),
        (
            "var i = 0u64 var z = 0u64 while i < 3 { z += { var t = i + 1u64 t + t } i += 1 } return (z as u64) as bytes",
            12,
        ),
    ] {
        agrees(source, compile_plain(source), &expected.to_be_bytes());
    }
}

#[test]
fn binary_compound_and_conditional_paths_observe_distinct_evaluation_order() {
    for (source, expected) in [
        ("var x = 2u64 return (x + { x = 5u64 1u64 }) as bytes", 3u64),
        ("var x = 2u64 x += { x = 5u64 1u64 } return x as bytes", 6),
        (
            "var $64 = 2u64 $64 += { $64 = 5u64 1u64 } return $64 as bytes",
            6,
        ),
        (
            "var x = 2u64 var y = choose(true, { x = 5u64 1u64 }, { x = 8u64 3u64 }) return (x + y) as bytes",
            9,
        ),
        (
            "var x = 2u64 var y = if true { x = 5u64 1u64 } else { x = 8u64 3u64 } return (x + y) as bytes",
            6,
        ),
    ] {
        agrees(source, compile_plain(source), &expected.to_be_bytes());
    }
}

#[test]
fn literal_constant_and_parens_have_the_same_binding_value() {
    for source in [
        "const X = 3 var k = X return (k + 1) as bytes",
        "var k = 3 return (k + 1) as bytes",
        "var k = (3) return (k + 1) as bytes",
    ] {
        agrees(source, compile_plain(source), &[4]);
    }
}

fn inline(helper: &str) -> IRNodeArray {
    use crate::lang::SpliceFn;
    use crate::rt::ValueTy;
    let policy = crate::test_address_policy();
    let tokens = |s: &str| {
        Tokenizer::new(s.as_bytes(), policy.clone())
            .parse()
            .unwrap()
    };
    let decl = SpliceFn {
        name: "twice".into(),
        params: vec![("n".into(), Some(ValueTy::U64))],
        ret_ty: Some(ValueTy::U64),
        ret_struct: None,
        param_structs: vec![None],
        ret_container: None,
        param_containers: vec![None],
        is_inline: true,
        tokens: tokens(helper),
        spans: vec![],
        file: None,
    };
    Syntax::new(tokens("return (3u64 + twice(2u64)) as bytes"))
        .with_unit_fns(vec![decl])
        .parse(&policy)
        .unwrap()
        .0
}

#[test]
fn inline_tail_runs_once_and_preserves_outer_operand() {
    agrees("inline", inline("return n + n"), &7u64.to_be_bytes());
}

#[test]
fn unsupported_early_returns_are_never_silently_ignored() {
    let body = inline("if n == 2 { return 42u64 } return n + n");
    for (_, tree) in &variants(body, &45u64.to_be_bytes()) {
        rejected(tree, "IRLEAVE");
    }
}

#[test]
fn inline_both_arms_return_the_selected_value() {
    // A value-if has no IRLEAVE. All modes must return 3 + 42.
    let body = inline("if n == 2 { return 42u64 } else { return 8u64 }");
    agrees("inline both arms", body, &45u64.to_be_bytes());
}

fn field(bits: u32, row: bool, x: u64, rhs: u64, whole: bool) -> IRNodeArray {
    let contract = format!(
        "contract C {{ struct W {{ x: u{bits}, y: u64 }} function rv64im k() -> bytes {{ return 0x01 }} }}"
    );
    let init = format!("W {{ x: {x}u{bits}, y: 2u64 }}");
    let (bind, receiver) = if row {
        (format!("var ws: list<W> = [{init}]"), "ws[0]")
    } else {
        (format!("var w = {init}"), "w")
    };
    let access = if whole { "" } else { ".x" };
    let body = format!("{bind} {receiver}.x += {rhs}u{bits} return {receiver}{access} as bytes");
    compile_struct_env(&body, kernel_env(&contract, "k"))
}

#[test]
fn compound_field_reads_and_writes_use_declared_widths() {
    for row in [false, true] {
        for bits in [8, 16, 32, 64] {
            let mut expected = vec![0; bits / 8];
            *expected.last_mut().unwrap() = 4;
            agrees(
                &format!("row={row} u{bits}"),
                field(bits as u32, row, 1, 3, false),
                &expected,
            );
        }
        // Carry past the low byte and verify that the adjacent field is intact.
        agrees(
            "u16 carry",
            field(16, row, 511, 2, true),
            &[2, 1, 0, 0, 0, 0, 0, 0, 0, 2],
        );
    }
}

#[test]
fn unsupported_u128_compound_has_a_width_diagnostic() {
    for row in [false, true] {
        let body = field(128, row, 1, 3, false);
        for (_, tree) in &variants(body, &4u128.to_be_bytes()) {
            rejected(tree, "BUFSET");
        }
    }
}

const POINT: &str = "var p = Point { x: 1u64, y: 2u64 } return p as bytes";

#[test]
fn canonical_packlist_in_struct_assembly_matches_source() {
    agrees(
        POINT,
        compile_s1(POINT),
        &[1u64.to_be_bytes(), 2u64.to_be_bytes()].concat(),
    );
    agrees(
        "field read",
        compile_s1("var p = Point { x: 1u64, y: 2u64 } return p.y as bytes"),
        &2u64.to_be_bytes(),
    );
    agrees("value and guard", compile_s1(S1_BODY), S1_EXPECTED);
    agrees("row updates", compile_s4(S4_BODY), S4_EXPECTED);
    agrees(
        "variable length",
        compile_s1("var v = VL { h: 8u64, t: 0x010203 } return v as bytes"),
        &[0, 0, 0, 0, 0, 0, 0, 8, 3, 1, 2, 3],
    );
}

#[test]
fn assembly_fold_must_not_ignore_extra_instructions_in_a_fragment() {
    let raw = encode_body(&compile_s1(POINT)).unwrap();
    for op in [Bytecode::PACKLIST, Bytecode::ITEMCAT] {
        let marker = [0xf0, 0, 1, op as u8];
        let at = raw.windows(marker.len()).position(|w| w == marker).unwrap();
        for payload in [
            [op as u8, 0xfe],
            [0xfe, op as u8],
            [op as u8, 0xed],
            [0xed, op as u8],
        ] {
            let mut changed = raw.clone();
            changed.splice(at..at + 4, [0xf0, 0, 2, payload[0], payload[1]]);
            let tree = lift(&changed);
            for mode in MODES {
                assert!(
                    lower_body_mode(&tree, false, mode, &crate::test_address_policy()).is_err(),
                    "{mode:?} ignored part of {payload:02x?}"
                );
            }
        }
    }
}

#[test]
fn equivalent_cut_length_literals_preserve_the_two_byte_field() {
    use Bytecode::*;
    // The length is a child, followed by two distinct stack fragments.
    // Change only the encoding of the integer 2, never the field cast.
    let marker = [P2 as u8, 0xf0, 0, 1, CUT as u8, 0xf0, 0, 1, CU16 as u8];
    for row in [false, true] {
        let raw = encode_body(&field(16, row, 255, 2, true)).unwrap();
        let at = raw.windows(marker.len()).position(|w| w == marker).unwrap();
        for literal in [&[PU8 as u8, 2][..], &[PU16 as u8, 0, 2]] {
            let mut bytes = raw.clone();
            bytes.splice(at..at + 1, literal.iter().copied());
            let tree = lift(&bytes);
            reference(&tree, &[1, 1, 0, 0, 0, 0, 0, 0, 0, 2]);
            for mode in MODES {
                let out = exec_ir_mode(&tree, None, mode);
                assert_eq!(
                    out.result.unwrap(),
                    [1, 1, 0, 0, 0, 0, 0, 0, 0, 2],
                    "{literal:02x?} {row} {mode:?}"
                );
            }
        }
    }
}

#[test]
fn assignment_operand_blocks_share_the_emitters_register_timeline() {
    use crate::lang::SpliceFn;
    use crate::rt::ValueTy;
    let policy = crate::test_address_policy();
    let tokens = |s: &str| {
        Tokenizer::new(s.as_bytes(), policy.clone())
            .parse()
            .unwrap()
    };
    let env = kernel_env(
        "contract C { struct Pair { left: u8, right: u8 } function rv64im k() -> bytes { return 0x01 } }",
        "k",
    );
    for (body, expected) in [
        (
            "var p=Pair{left:1,right:2} p.left += ident(3) return p.left as bytes",
            4,
        ),
        (
            "var p=Pair{left:1,right:2} p.left = {var t=3 t} return p.left as bytes",
            3,
        ),
        (
            "var p=Pair{left:1,right:2} p.left = {var x=4 var y=3 y} var n=5 p.right = {var t=1 t} return n as bytes",
            5,
        ),
        (
            "var p=Pair{left:1,right:2} p.left = {var y=3 y} var n=5 p.right = {var t=1 t} return n as bytes",
            5,
        ),
        (
            "var p=ref Pair{left:1,right:2} p.left = {var x=4 var y=3 y} var n=5 p.right = {var t=1 t} return n as bytes",
            5,
        ),
        (
            "var p:list<Pair> = [Pair{left:1,right:2}] p[0].left += {var x=4 var y=3 y} var n=5 p[0].right += {var t=1 t} return n as bytes",
            5,
        ),
        (
            "var p=[1,2] p[0]+={var x=4 var y=3 y} var n=5 p[1]+={var t=1 t} return n as bytes",
            5,
        ),
    ] {
        let ident = SpliceFn {
            name: "ident".into(),
            params: vec![("q".into(), Some(ValueTy::U8))],
            ret_ty: Some(ValueTy::U8),
            ret_struct: None,
            param_structs: vec![None],
            ret_container: None,
            param_containers: vec![None],
            is_inline: true,
            tokens: tokens("return q"),
            spans: vec![],
            file: None,
        };
        let tree = Syntax::new(tokens(body))
            .with_structs(env.clone())
            .with_unit_fns(vec![ident])
            .parse(&policy)
            .unwrap()
            .0;
        agrees(body, tree, &[expected]);
    }
}

#[test]
fn explicit_local_types_survive_sparse_and_reused_slots() {
    let policy = crate::test_address_policy();
    let env = kernel_env(
        "contract C { struct Pair { left: u8, right: u8 } function rv64im k() -> bytes { return 0x01 } }",
        "k",
    );
    let parse = |s: &str| {
        let tokens = Tokenizer::new(s.as_bytes(), policy.clone())
            .parse()
            .unwrap();
        Syntax::new(tokens)
            .with_structs(env.clone())
            .parse(&policy)
            .unwrap_or_else(|e| panic!("{s}: {e}"))
    };
    for start in ["var p", "var p $4", "{ var t=1 } var p"] {
        for suffix in ["", "p[0].left = 3", "p[0].left += 3"] {
            let source = format!(
                "{start}: list<Pair> = [Pair{{left:1,right:2}}] {suffix} return p[0].left as bytes"
            );
            let (tree, map) = parse(&source);
            for labels in [None, Some(&map)] {
                let text = crate::lang::format_ir_body(&tree, labels, "  ", &policy);
                let (fresh, _) = parse(&text);
                assert_eq!(
                    encode_body(&fresh).unwrap(),
                    encode_body(&tree).unwrap(),
                    "{source} -> {text}"
                );
            }
        }
    }
}

#[test]
fn receiver_before_rebind_follows_hvm_for_reads_writes_and_aliases() {
    let env = kernel_env(
        "contract C { struct Pair { left: u8, right: u8 } function rv64im k() -> bytes { return 0x01 } }",
        "k",
    );
    // Plain assignment retains the receiver. A compound assignment
    // evaluates the value first. A list alias must observe the write.
    let cases: &[(&str, &[u8])] = &[
        (
            "var p=Pair{left:1,right:2} p.left={p=Pair{left:8,right:7} 3} return p.right as bytes",
            &[2],
        ),
        (
            "var p=Pair{left:1,right:2} p.left+={p=Pair{left:8,right:7} 3} return p.right as bytes",
            &[7],
        ),
        (
            "var p=ref Pair{left:1,right:2} p.left={p=ref Pair{left:3,right:4} 5} return p.left as bytes",
            &[3],
        ),
        ("var p=[1,2] p[0]={p=[3,4] 5} return p[0] as bytes", &[3]),
        (
            "var p=[1,2] var q=p p[0]={p=[3,4] 5} return q[0] as bytes",
            &[5],
        ),
        ("var p=[1,2] return p[{p=[3,4] 0}] as bytes", &[1]),
        ("var p=[1,2] p[{p=[3,4] 0}]=5 return p[0] as bytes", &[3]),
        ("var p=map {0: 1} return p[{p=map {0: 3} 0}] as bytes", &[1]),
        (
            "var p=map {0: 1} p[0]={p=map {0: 3} 5} return p[0] as bytes",
            &[3],
        ),
        ("var p=0x0102 return buf_set(p,0,{p=0x0807 3})", &[3, 2]),
        ("var p=0x0102 return buf_set(p,{p=0x0807 0},3)", &[3, 2]),
        (
            "var p=0x0102 var a=2 return buf_set(p,0,{if a==2 {p=0x0807 3} else {3}})",
            &[3, 2],
        ),
        (
            "var p=[1,2] var a=2 return p[{if a==2 {p=[3,4] 0} else {0}}] as bytes",
            &[1],
        ),
        (
            "var p=[1,2] var a=1 return p[{if a==2 {p=[3,4] 0} else {0}}] as bytes",
            &[1],
        ),
        (
            "var p=[1,2] return p[{p=[3,4] p[{p=[0,0] 0}]-3}] as bytes",
            &[1],
        ),
        (
            "var p=[1,2] var q=p append(p,{p=[3,4] 5}) return q[2] as bytes",
            &[5],
        ),
        (
            "var p=[1,2] var q=p insert(p,0,{p=[3,4] 5}) return q[0] as bytes",
            &[5],
        ),
        (
            "var p=[1,2] var q=p remove(p,{p=[3,4] 0}) return q[0] as bytes",
            &[2],
        ),
        (
            "var p=[1,2] var q=append(p,{p=[3,4] 5}) return q[0] as bytes",
            &[1],
        ),
        (
            "var p=[1,2] var q=item_set(p,0,{p=[3,4] 5}) return q[0] as bytes",
            &[5],
        ),
        (
            "var p=map {0: 1} return has_key(p,{p=map {1: 3} 0}) as bytes",
            &[1],
        ),
        ("var p=[1,2] return has_key(p,{p=[3] 1}) as bytes", &[1]),
    ];
    for &(body, expected) in cases {
        let ir = compile_struct_env(body, env.clone());
        agrees(body, ir, expected);
    }

    // Rebinding to a larger or initialized receiver must not hide a fault
    // against the original object, including a Nil bytes descriptor.
    for (source, fault, exit) in [
        (
            "var p=[1] p[1]={p=[3,4] 5} return p[0] as bytes",
            "CompoNoFindItem",
            85,
        ),
        (
            "var p=[1] return p[{p=[3,4] 1}] as bytes",
            "CompoNoFindItem",
            85,
        ),
        (
            "var p=map {0: 1} return p[{p=map {1: 3} 1}] as bytes",
            "CompoNoFindItem",
            85,
        ),
        (
            "var p=map {0: 1} p[1]={p=map {1: 3} 5} return p[1] as bytes",
            "CompoNoFindItem",
            85,
        ),
        (
            "var p=0x01 return buf_set(p,1,{p=0x0304 5})",
            "StackError",
            42,
        ),
        (
            "var p=0x01 return buf_set(p,{p=0x0304 1},5)",
            "StackError",
            42,
        ),
        (
            "var p $0 return buf_set(p,1,{p=0x0304 5})",
            "BytesHandle",
            91,
        ),
    ] {
        let tree = compile_plain(source);
        let bytes = encode_body(&tree).unwrap();
        let error = crate::test_vm::sandbox(sandbox_code(&tree, &bytes), None).unwrap_err();
        assert!(error.to_string().starts_with(fault), "{source}: {error}");
        let lowered = crate::ir::lower_body(&tree)
            .unwrap()
            .lift()
            .into_array()
            .unwrap();
        for variant in [tree, lowered, lift(&bytes)] {
            for mode in MODES {
                let actual = exec_ir_mode(&variant, None, mode);
                assert!(actual.result.is_err(), "{source}: {mode:?}");
                assert_eq!(actual.exit_code, exit, "{source}: {mode:?}");
            }
        }
    }
}

#[test]
fn nested_bufset_preserves_each_receiver_and_reports_register_exhaustion() {
    // Each patch needs seven registers. One outer offset leaves exactly
    // seven for the inner operation, including when both receivers change.
    for (source, expected) in [
        (
            "var p=0x0102 return buf_set(p,0,buf_set(p,1,3))",
            &[1, 3][..],
        ),
        (
            "var p=0x010203 return buf_set(p,1,{p=0x0807 buf_set(p,0,{p=0x0405 6})})",
            &[1, 6, 7],
        ),
    ] {
        agrees(source, compile_plain(source), expected);
    }

    // A third offset exceeds the existing register budget. The deeper
    // cases also stress consumers unwinding after an unsuccessful push.
    for rebind in [false, true] {
        let mut value = String::from("1");
        for depth in 1..=8 {
            value = if rebind {
                format!("buf_set(p,0,{{p=0x0807 {value}}})")
            } else {
                format!("buf_set(p,0,{value})")
            };
            if depth >= 3 {
                let source = format!("var p=0x0102 return {value}");
                let expected = if rebind { [1, 7] } else { [1, 2] };
                for (_, tree) in variants(compile_plain(&source), &expected) {
                    rejected(&tree, "8-value register pool");
                }
            }
        }
    }
}
