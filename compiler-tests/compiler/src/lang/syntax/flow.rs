//! Check expanded FitSH against expected values, not just a second lowering.
use super::{SpliceFn, Syntax};
use crate::{ir, lang::Tokenizer, rt::ValueTy, value::Value};

fn inline(name: &str, params: &[&str], src: &str) -> SpliceFn {
    let (tokens, spans) = Tokenizer::new(src.as_bytes(), crate::test_address_policy())
        .parse_with_spans()
        .unwrap();
    SpliceFn {
        name: name.into(),
        params: params
            .iter()
            .map(|p| ((*p).into(), Some(ValueTy::U8)))
            .collect(),
        ret_ty: Some(ValueTy::U8),
        ret_struct: None,
        param_structs: vec![None; params.len()],
        ret_container: None,
        param_containers: vec![None; params.len()],
        is_inline: true,
        tokens,
        spans,
        file: Some("inline.fitsh".into()),
    }
}

fn syntax(src: &str) -> Syntax {
    let (tokens, spans) = Tokenizer::new(src.as_bytes(), crate::test_address_policy())
        .parse_with_spans()
        .unwrap();
    Syntax::new_with_spans(tokens, spans).with_unit_fns(vec![
        inline("fst", &["a", "b"], "return a"),
        inline("ident", &["q"], "return q"),
        inline("early", &["q"], "if q == 2 { return 9 } return q"),
        inline("both", &["q"], "if q == 2 { return 9 } else { return 8 }"),
        inline(
            "escape",
            &["q"],
            "if q == 1 { if q == 1 { ir_leave(1) } return 9 } else { return 8 } assert false",
        ),
    ])
}

fn compile(src: &str) -> Vec<u8> {
    let policy = crate::test_address_policy();
    let (body, _) = syntax(src)
        .parse(&policy)
        .unwrap_or_else(|e| panic!("{src}: {e}"));
    let encoded = ir::encode_body(&body).unwrap_or_else(|e| panic!("{src}: {e}"));
    let code = crate::convert_ir_to_runtime_bytecode(&encoded).unwrap();
    assert_eq!(
        hvm_codegen::codegen(&ir::lower_body(&body).unwrap()).unwrap(),
        code,
        "{src}"
    );
    code
}

fn run(src: &str) -> Value {
    crate::test_vm::sandbox(compile(src), None).unwrap_or_else(|e| panic!("{src}: {e}"))
}

#[test]
fn inline_later_arguments_do_not_overwrite_an_earlier_value() {
    for src in [
        "return fst(1, 2)",
        "return fst(1, ident(2))",
        "return fst(1, { var t = 2 t })",
        "return fst(1, { var t $1 = 2 t })",
        "var x = 9 return fst(1, ident(2))",
        "return fst(1, early(2))",
        "return fst(1, both(2))",
        "return fst(1, fst(2, 3))",
        "return fst(ident(1), fst(ident(2), ident(3)))",
        "var x = 1 return fst(x, { x = 2 x })",
        "var x = 1 return fst(x, { x = true 2 })",
    ] {
        assert_eq!(run(src), Value::U8(1), "{src}");
    }
    assert_eq!(
        compile("return fst(1, ident(2))"),
        compile("return { var a = 1 var b = { var q = 2 q } a }")
    );
    // Both arguments execute exactly once, in order.
    assert_eq!(
        run("var i = 1 var r = fst({ i += 1 i }, { i += 3 i }) return r * 10 + i"),
        Value::U8(25)
    );
}

#[test]
fn temporary_slots_are_released_together_with_their_block() {
    let src = r#"pragma fitsh 1.0.0
contract C {
    struct Tag { data: bytes }
    function f() -> u8 {
        var a = Tag { data: 0x01 }
        { a.data }
        { a.data }
        var n = 1
        return n
    }
}"#;
    crate::fitshc::compile(src, &crate::test_address_policy()).unwrap();
}

#[test]
fn ternary_arguments_use_the_same_order_as_choose() {
    let accepted = "var x = true var z = true ? { x = 2 1 } : x + 1 return z";
    assert_eq!(run(accepted), Value::U8(1));
    assert_eq!(
        compile(accepted),
        compile("var x = true var z = choose(true, { x = 2 1 }, x + 1) return z")
    );
    for src in [
        "var x = 0 var z = true ? { x = true 1 } : x + 1 return z",
        "var x = 0 var z = choose(true, { x = true 1 }, x + 1) return z",
    ] {
        let err = syntax(src)
            .parse(&crate::test_address_policy())
            .unwrap_err();
        assert!(
            err.to_string().contains("crosses scalar clusters"),
            "{src}: {err}"
        );
    }
}

#[test]
fn explicit_block_exit_keeps_its_target_successor_reachable() {
    for a in [false, true] {
        for b in [false, true] {
            for branch in [
                format!("if {b} {{ ir_leave(1) }}"),
                format!("if {b} {{ {{ ir_leave(2) }} }}"),
                format!("while {b} {{ ir_leave(1) }}"),
            ] {
                let src = format!("if {a} {{ {branch} end }} else {{ end }} return 1");
                assert_eq!(
                    run(&src),
                    if a && b { Value::U8(1) } else { Value::Nil },
                    "{src}"
                );
            }
        }
    }
    let src = "pragma fitsh 1.0.0\ncontract C { function external f(a: bool, b: bool) -> u8 { if a { if b { ir_leave(1) } end } else { end } return 1 } }";
    crate::fitshc::compile(src, &crate::test_address_policy()).unwrap();
    // A nearer target absorbs the leave before the next END.
    let src = "if true { if true { ir_leave(0) } end } else { end } return 1";
    let err = syntax(src)
        .parse(&crate::test_address_policy())
        .unwrap_err();
    assert!(err.to_string().contains("unreachable code"), "{src}: {err}");
}

fn recorded(parser: Syntax) -> ir::C9BodyRecord {
    let parsed = parser.parse_body(&crate::test_address_policy()).unwrap();
    let (code, map) = ir::emit_with_map(&parsed.irnode, &parsed.source_map).unwrap();
    let (record, _) = parsed.references.finish(&code, map).unwrap();
    record
}

#[test]
fn only_the_final_tree_contributes_constant_regions() {
    for (src, count) in [
        ("const K = 3 bind a = K return 1", 0),
        ("const K = 3 bind a = K return a", 1),
        ("const K = 3 bind a = K return a + a", 2),
        ("const K = 3 bind a = K return ident(a) + ident(a)", 2),
        // A changed slot type forces a second pass over the same body.
        (
            "const K = 3 var k = 0 while false { k = true var t = K } return 1",
            1,
        ),
    ] {
        let record = recorded(syntax(src));
        assert_eq!(
            record.ref_counts.get("K").copied().unwrap_or(0),
            count,
            "{src}"
        );
        assert_eq!(record.regions.len(), count, "{src}");
        assert!(record.imm_retires.is_empty());
    }
}

#[test]
fn equal_immediates_keep_operand_identity_on_each_expansion() {
    use crate::rt::Origin;
    let src = "const A = 1 const B = 1 bind pair = heap_read_uint_long(B, A) return pair + pair";
    let parsed = syntax(src)
        .parse_body(&crate::test_address_policy())
        .unwrap();
    let uses: Vec<_> = parsed
        .source_map
        .origins()
        .iter()
        .map(|item| {
            let Origin::Immediate { argument, name } = &item.source else {
                panic!("unexpected origin {:?}", item.source);
            };
            (item.node, *argument, name.as_ref())
        })
        .collect();
    // Numbering starts at the implicit root, then RET, ADD and both uses.
    assert_eq!(uses, [(3, 0, "B"), (3, 1, "A"), (4, 0, "B"), (4, 1, "A")]);
    let record = recorded(syntax(src));
    assert_eq!(record.ref_counts, [("A".into(), 2), ("B".into(), 2)].into());
    assert_eq!(record.imm_retires, record.ref_counts);
    assert!(record.regions.is_empty());
}

#[test]
fn erased_values_are_compile_time_dependencies_without_a_patch_region() {
    for parser in [
        syntax("const K = 8 require K, true return 1").with_require_as_assert(true),
        syntax("const K = 8 local_alloc(K) var n = 1 return n"),
    ] {
        let record = recorded(parser);
        assert!(record.erased_refs.contains("K"));
        assert!(record.ref_counts.is_empty());
        assert!(record.imm_retires.is_empty());
        assert!(record.regions.is_empty());
    }
}

#[test]
fn an_empty_inline_may_have_an_empty_instruction_range() {
    let contract = "pragma fitsh 1.0.0\ncontract C { function inline noop() {} function f() -> u8 { noop() return 1 } }";
    crate::fitshc::compile(contract, &crate::test_address_policy()).unwrap();
}

#[test]
fn inline_exit_can_resume_after_an_if_with_a_terminal_tail() {
    assert_eq!(run("escape(2) return 1"), Value::U8(1));
    assert!(crate::test_vm::sandbox(compile("escape(1) return 1"), None).is_err());
}

#[test]
fn cloned_bind_temporaries_do_not_alias_live_slots() {
    for src in [
        "bind m = ident(2) return fst(1,m)",
        "bind m = { var t = 2 t } return fst(1,m)",
        "bind m = ident(2) var t = 1 var p = m return t",
        "bind m = early(2) var t = 1 var p = m return t",
    ] {
        assert_eq!(run(src), Value::U8(1), "{src}");
    }
}

#[test]
fn bind_captures_declarations_but_raw_slots_stay_physical() {
    for src in [
        "{ var x = 3 bind alias = x } return alias",
        "{ var x = 3 bind alias = x } { var y = 4 return alias }",
        "{ var x = 3 bind alias = x } { var x = 4 return alias }",
        "{ var x = 3 bind alias = x bind b = alias } { var x = 4 return b }",
        "{ var x = 3 bind alias = ident(x) } { var y = 4 return alias }",
        "{ var x = 3 bind alias = { x = 8 1 } } { var y = 4 return alias }",
    ] {
        let err = syntax(src)
            .parse(&crate::test_address_policy())
            .unwrap_err();
        assert!(
            err.to_string().contains("outside its scope"),
            "{src}: {err}"
        );
    }
    for (src, expected) in [
        ("{ var x = 3 bind a = $0 } { var y = 4 return a }", 4),
        ("{ const K = 3 bind a = K } return a", 3),
        ("var x = 1 { bind a = x } x = 4 return a", 4),
        ("var x = 1 { bind a = x bind b = a } x = 4 return b", 4),
        ("bind m = ident(2) bind n = m return fst(1,n)", 1),
        ("bind m = { var t = 2 t } var t = 1 return t + m", 3),
        (
            "var x = 1 bind m = { x += 1 x } var a = m var b = m return a * 10 + b",
            23,
        ),
    ] {
        assert_eq!(run(src), Value::U8(expected), "{src}");
    }
}
#[test]
fn result_block_with_a_leave_accepts_a_value_suffix() {
    assert_eq!(run("return { ir_leave(0, 1) 2 } as u16"), Value::U16(1));
    assert_eq!(run("return { ir_leave(0, 1) 2 } is u8"), Value::Bool(true));
}

#[test]
fn reads_keep_the_type_at_their_position_in_the_evaluation_order() {
    for read in [
        "x",
        "$0",
        "local(0)",
        "local(K)",
        "a",
        "{ x }",
        "{ var x2 = x x2 }",
    ] {
        let src = format!("const K = 0 var x = 1 bind a = x return {read} + {{ x = true 1 }}");
        assert_eq!(run(&src), Value::U8(2), "{src}");
        let src = format!("const K = 0 var x = true bind a = x return {read} + {{ x = 1 1 }}");
        let err = syntax(&src)
            .parse(&crate::test_address_policy())
            .unwrap_err();
        assert!(
            err.to_string().contains("crosses scalar clusters"),
            "{src}: {err}"
        );
    }
    for src in [
        "var x = 1 var y = true ? x : { x = true 1 } return y + 1",
        "var x = 1 var y = choose(true, x, { x = true 1 }) return y + 1",
        "var x = true bind y = x x = 1 return y + 1",
        "var x = true bind y = $0 x = 1 return y + 1",
    ] {
        assert_eq!(run(src), Value::U8(2), "{src}");
    }
}

#[test]
fn explicit_exits_join_slot_types_at_the_target() {
    for inner in [
        "if true { x = 1 ir_leave(1) }",
        "while true { x = 1 ir_leave(1) }",
    ] {
        let src =
            format!("var x = true if true {{ {inner} x = true end }} else {{ end }} return x + 1");
        assert_eq!(run(&src), Value::U8(2), "{src}");
    }
    for src in [
        "var x = 1 if true { if true { x = true ir_leave(1) } x = 1 end } else { end } return x + 1",
        "var x = 1 { x = true ir_leave(0) x = 1 } return x + 1",
    ] {
        let err = syntax(src)
            .parse(&crate::test_address_policy())
            .unwrap_err();
        assert!(
            err.to_string().contains("crosses scalar clusters"),
            "{src}: {err}"
        );
    }
    assert_eq!(run("return true ? { ir_leave(0, 1) 2 } : 3"), Value::U8(1));
    assert_eq!(
        run("return { ir_leave(0, true) false } ? 1 : 2"),
        Value::U8(1)
    );
    assert_eq!(
        run("return { ir_leave(0, true) false } and true"),
        Value::Bool(true)
    );
}

#[test]
fn template_declarations_and_execution_have_distinct_lifetimes() {
    assert_eq!(
        run("bind a = { var x = 1 const K = 2 x + K } return a + a + K"),
        Value::U8(8)
    );
    assert_eq!(
        run("bind a = { var x = 1 lib L = 1 x } return a + a"),
        Value::U8(2)
    );
    let src = "bind a = { var x = 1 bind b = x x } var y = 7 return b";
    let err = syntax(src)
        .parse(&crate::test_address_policy())
        .unwrap_err();
    assert!(
        err.to_string().contains("outside its scope"),
        "{src}: {err}"
    );
}

#[test]
fn inline_argument_diagnostics_point_to_the_relevant_token() {
    let src = "return fst(1, ident(300))";
    let err = syntax(src)
        .parse(&crate::test_address_policy())
        .unwrap_err();
    assert!(
        err.to_string().contains("1:21: inline function 'ident'"),
        "{err}"
    );
    let src = "return fst(1, ident(1 + missing))";
    let err = syntax(src)
        .parse(&crate::test_address_policy())
        .unwrap_err();
    assert!(err.to_string().contains("not found: missing"), "{err}");
    assert!(!err.to_string().starts_with("1:15:"), "{err}");
}

#[test]
fn value_blocks_use_reachable_leave_results_for_typing() {
    for src in [
        "return { ir_leave(0, 1) true } + 1",
        "return { { ir_leave(1, 1) } true } + 1",
        "return { { ir_leave(0) } 1 } + 1",
    ] {
        assert_eq!(run(src), Value::U8(2), "{src}");
    }
    let src = "return { ir_leave(0, true) 1 } + 1";
    let err = syntax(src)
        .parse(&crate::test_address_policy())
        .unwrap_err();
    assert!(err.to_string().contains("crosses scalar clusters"), "{err}");
}

#[test]
fn explicit_local_shape_survives_without_a_runtime_conversion() {
    use crate::ir::{FitAccess, GuardSite, rv64};
    use crate::rt::Bytecode::PUT;
    let policy = crate::test_address_policy();
    let env = pair_env();
    for (head, name) in [("var p", "p"), ("var $0", "$0"), ("let p $0", "p")] {
        let src = format!(
            "{head}: list<Pair> = [Pair {{ left: 1, right: 2 }}] return {name}[0].left as bytes"
        );
        let (body, _) = syntax(&src)
            .with_structs(env.clone())
            .parse(&policy)
            .unwrap_or_else(|e| panic!("{src}: {e}"));
        let mut erased = body.clone();
        let item = erased
            .subs
            .iter_mut()
            .find(|n| n.opcode() == Some(PUT))
            .unwrap();
        let put = item.as_param1_single().unwrap();
        let binding = put.subx.as_convert().unwrap();
        assert_eq!(binding.site(), GuardSite::Local);
        assert_eq!(binding.temporaries(), 0);
        *item = ir::push_single_p1(PUT, put.para, binding.value().clone().boxed());
        assert_eq!(
            ir::encode_body(&body).unwrap(),
            ir::encode_body(&erased).unwrap()
        );
        let bytecode = hvm_codegen::codegen(&ir::lower_body(&body).unwrap()).unwrap();
        assert_eq!(
            bytecode,
            hvm_codegen::codegen(&ir::lower_body(&erased).unwrap()).unwrap()
        );
        assert_eq!(
            crate::test_vm::sandbox(bytecode, None).unwrap(),
            Value::Bytes(vec![1])
        );
        for mode in [
            rv64::Rv64Mode::Im,
            rv64::Rv64Mode::Imc,
            rv64::Rv64Mode::ImcRemap,
        ] {
            let binary = rv64::lower_body_mode(&body, false, mode, &policy).unwrap();
            let reference = rv64::lower_body_mode(&erased, false, mode, &policy).unwrap();
            assert_eq!(binary.code, reference.code, "{src} {mode:?}");
            assert_eq!(binary.pool, reference.pool, "{src} {mode:?}");
        }
    }
}

fn pair_env() -> super::StructEnv {
    use crate::ir::{StructField, StructFieldTy, struct_schema};
    let fields = ["left", "right"]
        .into_iter()
        .map(|name| StructField {
            name: name.into(),
            ty: StructFieldTy::Scalar(ValueTy::U8),
        })
        .collect();
    super::StructEnv {
        schemas: struct_schema::resolve_struct_group(
            &[("Pair".into(), fields)],
            &Default::default(),
        )
        .unwrap(),
        ..Default::default()
    }
}

#[test]
fn inline_parameter_replays_the_element_type_of_a_literal() {
    use crate::ir::{ContainerElemShape, ContainerTypeShape};
    let mut first = inline("first", &["rows"], "return rows[0].left");
    first.params[0].1 = Some(ValueTy::Compo);
    first.param_containers[0] = Some(ContainerTypeShape::List(ContainerElemShape::Struct(
        "Pair".into(),
    )));
    check_pair_replay(
        syntax("return first([Pair { left: 1, right: 2 }]) as bytes").with_unit_fns(vec![first]),
        1,
    );
}

#[test]
fn pinned_shapes_survive_a_round_trip_with_and_without_names() {
    for (src, result) in [
        (
            "var p: map<u8, Pair> = map { 1: Pair {left: 1, right: 2} } return p[1].right as bytes",
            2,
        ),
        (
            "var p: Pair = Pair {left: 1, right: 2} return p.left as bytes",
            1,
        ),
        (
            "var p: ref Pair = ref Pair {left: 1, right: 2} return p.right as bytes",
            2,
        ),
        (
            "var p: list<Pair> = [] p = [Pair {left: 1, right: 2}] return p[0].left as bytes",
            1,
        ),
    ] {
        check_pair_replay(syntax(src), result);
    }
}

fn check_pair_replay(parser: Syntax, result: u8) {
    let policy = crate::test_address_policy();
    let (body, map) = parser.with_structs(pair_env()).parse(&policy).unwrap();
    let expected = ir::encode_body(&body).unwrap();
    for names in [Some(&map), None] {
        let text = crate::lang::format_ir_body(&body, names, "  ", &policy);
        let (actual, _) = syntax(&text)
            .with_structs(pair_env())
            .parse(&policy)
            .unwrap_or_else(|e| panic!("{text}: {e}"));
        assert_eq!(ir::encode_body(&actual).unwrap(), expected, "{text}");
        let code = hvm_codegen::codegen(&ir::lower_body(&actual).unwrap()).unwrap();
        assert_eq!(
            crate::test_vm::sandbox(code, None).unwrap(),
            Value::Bytes(vec![result]),
            "{text}"
        );
    }
}

#[test]
fn physical_slot_types_join_across_explicit_leave() {
    let policy = crate::test_address_policy();
    for (q, result) in [(1u8, 1u8), (2, 9)] {
        let original =
            format!("var p = Pair {{ left: early({q}), right: 2 }} return p.left as bytes");
        check_pair_replay(syntax(&original), result);
        let src = format!(
            "local_alloc(2) $0 = Pair {{ left: ({{ {{ var $0 = {q} if $0 == 2 {{ {{ $1 = 9 ir_leave(2) }} }} $1 = $0 }} $1 }}), right: 2 }} return $0.left as bytes"
        );
        let (body, _) = syntax(&src)
            .with_structs(pair_env())
            .parse(&policy)
            .unwrap_or_else(|e| panic!("{src}: {e}"));
        let code = hvm_codegen::codegen(&ir::lower_body(&body).unwrap()).unwrap();
        assert_eq!(
            crate::test_vm::sandbox(code, None).unwrap(),
            Value::Bytes(vec![result])
        );
    }
}

#[test]
fn shared_return_slot_replays_once_at_the_frame_limit() {
    let policy = crate::test_address_policy();
    // The caller's physical $0 counts effects. An early return reads a
    // typed local that lives in the result slot until the expression ends.
    for (anchor, value, early_count, expected_slots) in [
        ("", "nested(a[0].left)", 4, 5),
        ("", "if q == 2 { $0 += 5 return a[0].left } 7", 6, 3),
        ("var anchor $252 = 4", "a[0].left", 1, 255),
    ] {
        for (q, expected) in [(1, 12), (2, 90 + early_count)] {
            let edge = inline(
                "edge",
                &["q"],
                &format!(
                    "if q == 2 {{ var a: list<Pair> = [Pair {{left: 9, right: 2}}] return {{ $0 += 1 {value} }} }} return {{ $0 += 2 q }}"
                ),
            );
            let nested = inline(
                "nested",
                &["n"],
                "if n == 9 { var b: Pair = Pair {left: 9, right: 1} return { $0 += 3 b.left } } return n",
            );
            let src = format!(
                "var count = 0 {anchor} var p = Pair {{left: edge({q}), right: 2}} return p.left * 10 + count"
            );
            let (body, map) = syntax(&src)
                .with_structs(pair_env())
                .with_unit_fns(vec![edge, nested])
                .parse(&policy)
                .unwrap_or_else(|e| panic!("{src}: {e}"));
            let check = |tree: &ir::IRNodeArray, source: &str| {
                assert_eq!(
                    tree.subs[0].as_param1().unwrap().para,
                    expected_slots,
                    "{source}"
                );
                let code = hvm_codegen::codegen(&ir::lower_body(tree).unwrap()).unwrap();
                let encoded = ir::encode_body(tree).unwrap();
                assert_eq!(
                    crate::convert_ir_to_runtime_bytecode(&encoded).unwrap(),
                    code
                );
                let result =
                    crate::test_vm::sandbox(code, None).unwrap_or_else(|e| panic!("{source}: {e}"));
                assert_eq!(result, Value::U8(expected), "{source}");
            };
            check(&body, &src);
            for names in [Some(&map), None] {
                let text = crate::lang::format_ir_body(&body, names, "  ", &policy);
                let (replayed, _) = syntax(&text)
                    .with_structs(pair_env())
                    .parse(&policy)
                    .unwrap_or_else(|e| panic!("{text}: {e}"));
                check(&replayed, &text);
                // Only the first replay needs to move a write to the common
                // continuation. That printed form should already be stable.
                let canonical = crate::lang::format_ir_body(&replayed, None, "  ", &policy);
                let (again, _) = syntax(&canonical)
                    .with_structs(pair_env())
                    .parse(&policy)
                    .unwrap_or_else(|e| panic!("{canonical}: {e}"));
                assert_eq!(
                    ir::encode_body(&replayed).unwrap(),
                    ir::encode_body(&again).unwrap()
                );
            }
        }
    }
}
