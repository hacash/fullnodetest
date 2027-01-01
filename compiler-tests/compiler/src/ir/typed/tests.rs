use super::*;
use crate::lang::{Syntax, Tokenizer, format_ir_body, syntax::StructEnv};

fn env() -> StructEnv {
    use StructFieldTy::{Nested, Scalar};
    let field = |name: &str, ty| StructField {
        name: name.into(),
        ty,
    };
    let schemas = struct_schema::resolve_struct_group(
        &[
            (
                "Point".into(),
                vec![
                    field("x", Scalar(ValueTy::U16)),
                    field("y", Scalar(ValueTy::U8)),
                ],
            ),
            ("Rect".into(), vec![field("origin", Nested("Point".into()))]),
            (
                "Tag".into(),
                vec![
                    field("id", Scalar(ValueTy::U8)),
                    field("data", Scalar(ValueTy::Bytes)),
                ],
            ),
        ],
        &Default::default(),
    )
    .unwrap();
    StructEnv {
        schemas,
        ..Default::default()
    }
}

fn bytecode(body: &IRNodeArray) -> Vec<u8> {
    hvm_codegen::codegen(&crate::ir::lower_body(body).unwrap()).unwrap()
}

fn parse(src: &str) -> IRNodeArray {
    parse_mapped(src).0
}

fn parse_mapped(src: &str) -> (IRNodeArray, crate::rt::SourceMap) {
    let (tokens, spans) = Tokenizer::new(src.as_bytes(), crate::test_address_policy())
        .parse_with_spans()
        .unwrap();
    Syntax::new_with_spans(tokens, spans)
        .with_structs(env())
        .parse(&crate::test_address_policy())
        .unwrap_or_else(|e| panic!("{src}: {e}"))
}

#[test]
fn construction_and_cast_remain_semantic_until_lowering() {
    for (src, is_guard) in [
        ("var a = Tag { id: 1, data: 0x12 } return a.id", false),
        ("var a = 0x010112 as Tag return a.id", true),
    ] {
        let body = parse(src);
        let op = body
            .subs
            .iter()
            .filter_map(|n| n.as_param1_single())
            .find(|n| n.inst == Bytecode::PUT)
            .unwrap()
            .subx
            .as_ref();
        let inputs = op.inputs();
        assert_eq!(op.subs(), inputs.len());
        let copy = op.clone();
        let (cache, cloned) = match (op, &copy) {
            (FitIR::Ext(FitExt::Convert(c)), FitIR::Ext(FitExt::Convert(other))) if is_guard => {
                assert_eq!(c.site, GuardSite::Cast);
                assert_eq!(inputs.len(), 1);
                assert!(std::ptr::eq(inputs[0], c.value.as_ref()));
                assert_eq!(c.cache.temps.len(), 3);
                (&c.cache, &other.cache)
            }
            (FitIR::Ext(FitExt::Construct(c)), FitIR::Ext(FitExt::Construct(other)))
                if !is_guard =>
            {
                assert_eq!(c.fields.len(), 2);
                assert_eq!(inputs.len(), c.fields.len());
                for (input, field) in inputs.iter().zip(&c.fields) {
                    assert!(std::ptr::eq(*input, field.as_ref()));
                }
                assert!(c.cache.temps.is_empty());
                (&c.cache, &other.cache)
            }
            _ => panic!("expected a direct construction or cast for {src}"),
        };
        assert!(cache.lowered.get().is_none());
        let text = format_ir_body(&body, None, "  ", &crate::test_address_policy());
        let bytes = bytecode(&body);
        assert_eq!(bytecode(&parse(&text)), bytes, "{text}");
        // HVM consumes a borrowed template. Only an explicit backend view
        // materializes and caches a copy.
        assert!(cache.lowered.get().is_none());
        op.expanded().unwrap();
        assert!(cache.lowered.get().is_some());
        assert!(cloned.lowered.get().is_none());
        assert!(
            !std::ptr::eq(op.expanded().unwrap(), copy.expanded().unwrap()),
            "RV64 occurrence identities must differ"
        );
        assert!(std::ptr::eq(op.expanded().unwrap(), op.expanded().unwrap()));
    }
}

#[test]
fn field_place_and_erase_round_trip_with_single_evaluation_order() {
    for (src, needle) in [
        (
            "var p = Point { x: 1, y: 2 } p.x += 3 return p as bytes",
            ".x += ",
        ),
        (
            "var p = ref Point { x: 1, y: 2 } p.y = 3 return p as bytes",
            ".y = ",
        ),
        (
            "var p = ref Rect { origin: Point { x: 1, y: 2 } } p.origin.x *= 2 return p as bytes",
            ".origin.x *= ",
        ),
        (
            "var t = Tag { id: 1, data: 0x01 } t.data = 0x1223 return t.data",
            ".data = ",
        ),
    ] {
        let (body, sources) = parse_mapped(src);
        let op = body
            .subs
            .iter()
            .find(|n| n.as_field_write().is_some() || n.as_field_update().is_some())
            .unwrap();
        assert!(!op.return_value());
        match op.as_ref() {
            FitIR::Ext(FitExt::FieldWrite(w)) => {
                assert!(needle.ends_with(" = "));
                assert!(w.cache.lowered.get().is_none());
            }
            FitIR::Ext(FitExt::FieldUpdate(u)) => {
                assert!(needle.ends_with(" += ") || needle.ends_with(" *= "));
                assert!(u.cache.lowered.get().is_none());
            }
            _ => panic!("missing field operation in {src}"),
        }
        let text = format_ir_body(&body, None, "  ", &crate::test_address_policy());
        assert!(text.contains(needle), "{text}");
        if src.contains("as bytes") {
            assert!(text.contains("as bytes"), "{text}");
        }
        let (bytes, map) = emit_with_map(&body, &sources).unwrap();
        assert!(map.iter().any(|m| matches!(m.source, Origin::Field { .. })
            && m.span.is_some()
            && !m.bytes.is_empty()));
        assert_eq!(bytes, bytecode(&parse(&text)), "{text}");
    }
}

#[test]
fn relation_preserves_pinned_types_and_scalar_boundary_coercions() {
    use TypeRelation::*;
    let ty = L1Ty::Scalar;
    for src in [
        ValueTy::Bool,
        ValueTy::Nil,
        ValueTy::U16,
        ValueTy::U128,
        ValueTy::Address,
        ValueTy::Bytes,
    ] {
        for dst in [
            ValueTy::Bool,
            ValueTy::U8,
            ValueTy::U16,
            ValueTy::Address,
            ValueTy::Bytes,
        ] {
            let expected = if src == dst {
                Exact
            } else if src.can_cast_param_to(dst) {
                Coercible
            } else {
                Incompatible
            };
            assert_eq!(ty(src).relation_to(&ty(dst)), expected);
        }
    }
    let env = env();
    let point = L1Ty::Struct(env.schema("Point").unwrap());
    let reference = L1Ty::RefStruct(env.schema("Point").unwrap());
    assert_eq!(point.relation_to(&reference), Incompatible);
    assert_eq!(point.relation_to(&ty(ValueTy::Bytes)), Coercible);
    assert_eq!(reference.relation_to(&ty(ValueTy::Compo)), Coercible);
    let list = |vt| L1Ty::List(ContainerElemTy::Scalar(vt));
    assert_eq!(
        list(ValueTy::U8).relation_to(&list(ValueTy::U16)),
        Incompatible
    );
    for source in [L1Ty::Unknown, L1Ty::Opaque, L1Ty::Dynamic] {
        assert_eq!(source.relation_to(&list(ValueTy::U8)), Unresolved);
        assert!(!source.exact_eq(&source));
    }
}

#[test]
fn inline_tail_materializes_result_slot_before_lowering() {
    use crate::lang::SpliceFn;
    let fun = SpliceFn {
        name: "pick".into(),
        params: vec![("x".into(), Some(ValueTy::U8))],
        ret_ty: Some(ValueTy::U8),
        ret_struct: None,
        param_structs: vec![None],
        ret_container: None,
        param_containers: vec![None],
        is_inline: true,
        tokens: Tokenizer::new(
            b"while x > 0 { if x == 5 { return 42 } x = x - 1 } return 7",
            crate::test_address_policy(),
        )
        .parse()
        .unwrap(),
        spans: vec![],
        file: None,
    };
    let parse = |src: &str| {
        let (tokens, spans) = Tokenizer::new(src.as_bytes(), crate::test_address_policy())
            .parse_with_spans()
            .unwrap();
        Syntax::new_with_spans(tokens, spans)
            .with_unit_fns(vec![fun.clone()])
            .parse(&crate::test_address_policy())
            .unwrap()
    };
    let (body, sources) = parse("return pick(5)");
    let call = body
        .subs
        .last()
        .unwrap()
        .as_single()
        .unwrap()
        .subx
        .as_convert()
        .unwrap()
        .value
        .as_array()
        .unwrap();
    assert_eq!(call.inst, Bytecode::IRBLOCKR);
    assert_eq!(call[0].opcode(), Some(Bytecode::IRBLOCK));
    let slot = call[1].as_param1().unwrap().para;
    assert_eq!(call[1].opcode(), Some(Bytecode::GET));
    let tail = call[0]
        .as_array()
        .unwrap()
        .last()
        .unwrap()
        .as_param1_single()
        .unwrap();
    assert_eq!(tail.inst, Bytecode::PUT);
    assert_eq!(tail.para, slot);
    assert!(call.subs.last().unwrap().return_value());
    let text = format_ir_body(&body, None, "  ", &crate::test_address_policy());
    assert!(
        !text.contains("pick(") && text.contains("ir_leave("),
        "{text}"
    );
    let (bytes, map) = emit_with_map(&body, &sources).unwrap();
    assert_eq!(bytes, bytecode(&parse(&text).0));
    assert!(
        map.iter().any(
            |m| matches!(&m.source,Origin::Inline(name) if name=="pick") && !m.bytes.is_empty()
        )
    );
}

#[test]
fn container_walk_reserves_scratch_before_lowering() {
    let mut env = env();
    let tag = ContainerElemTy::Struct(env.schema("Tag").unwrap());
    env.param_l1 = vec![
        L1Ty::List(tag.clone()),
        L1Ty::Map(ContainerElemTy::Scalar(ValueTy::U16), tag),
    ];
    env.framed_entry = true;
    let tokens = Tokenizer::new(b"return 7", crate::test_address_policy())
        .parse()
        .unwrap();
    let body = Syntax::new(tokens)
        .with_structs(env)
        .with_params(
            vec![("xs".into(), ValueTy::Compo), ("ys".into(), ValueTy::Compo)],
            false,
        )
        .parse(&crate::test_address_policy())
        .unwrap()
        .0;
    let guards: Vec<_> = body.subs.iter().filter_map(|n| n.as_convert()).collect();
    assert_eq!(guards.len(), 2);
    for (guard, expected) in guards.iter().zip([2..7, 7..15]) {
        assert_eq!(guard.site, GuardSite::Entry);
        assert_eq!(guard.cache.temps, expected);
        assert!(guard.cache.lowered.get().is_none());
    }
    assert!(!bytecode(&body).is_empty());
}

#[test]
fn varlen_entry_scratch_overflow_reports_a_source_error() {
    let mut env = env();
    env.framed_entry = true;
    let tag = L1Ty::Struct(env.schema("Tag").unwrap());
    env.param_l1 = vec![tag; 86];
    let params = (0..86)
        .map(|i| (format!("item{i}"), ValueTy::Bytes))
        .collect();
    let tokens = Tokenizer::new(b"return 0", crate::test_address_policy())
        .parse()
        .unwrap();
    let Err(err) = Syntax::new(tokens)
        .with_structs(env)
        .with_params(params, false)
        .parse(&crate::test_address_policy())
    else {
        panic!("86 parameters and 172 temporary slots cannot fit");
    };
    assert!(err.to_string().contains("slot 255 exceeds limit"), "{err}");
}

#[test]
fn local_and_item_access_keep_native_opcodes_except_for_updates() {
    use Bytecode::*;
    let src = "var x = 1 var xs = [x] x = 2 xs[0] = x x += 3 xs[0] += x return xs[0]";
    let body = parse(src);
    let ops: Vec<_> = body
        .iter()
        .filter(|n| n.opcode() != Some(ALLOC))
        .map(Box::as_ref)
        .collect();
    let [
        FitIR::PUT(_),
        FitIR::PUT(_),
        FitIR::PUT(_),
        FitIR::ITEMSET(set),
        FitIR::Ext(FitExt::LocalUpdate(local)),
        FitIR::Ext(FitExt::ItemUpdate(item)),
        FitIR::RET(ret),
    ] = ops.as_slice()
    else {
        panic!("unexpected source operations {ops:?}")
    };
    assert!(matches!(set.subz.opcode(), Some(GET0 | GET)));
    assert_eq!(ret.subx.opcode(), Some(ITEMGET));
    assert_eq!(local.op, crate::rt::LxOp::Add);
    assert_eq!(item.op, crate::rt::LxOp::Add);
    assert_eq!(local.slot, 0);
    for (node, fields) in [
        (ops[4], vec![local.value.as_ref()]),
        (
            ops[5],
            vec![
                item.value.as_ref(),
                item.receiver.as_ref(),
                item.index.as_ref(),
            ],
        ),
    ] {
        assert!(!node.return_value());
        let children = node.inputs();
        assert_eq!(node.subs(), children.len());
        assert_eq!(children.len(), fields.len());
        assert!(
            children
                .into_iter()
                .zip(fields)
                .all(|(a, b)| std::ptr::eq(a, b))
        );
    }
    let text = format_ir_body(&body, None, "  ", &crate::test_address_policy());
    assert_eq!(
        encode_body(&body).unwrap(),
        encode_body(&parse(&text)).unwrap(),
        "{text}"
    );
}

#[test]
fn field_nodes_retain_one_item_receiver_and_source_evaluation_order() {
    let src = "var rows = [Point { x: 1u16, y: 2 }] as list<Point> rows[0].x = 3u16 rows[0].x += 4u16 return rows[0].x";
    let body = parse(src);
    let mut seen = [0; 3];
    for node in body.iter() {
        let node = match node.as_single() {
            Some(ret) if ret.inst == Bytecode::RET => ret.subx.as_ref(),
            _ => node.as_ref(),
        };
        let Some(ext) = node.as_ext() else {
            continue;
        };
        let (field, inputs, cache) = match ext {
            FitExt::FieldRead(r) => {
                seen[0] += 1;
                assert!(node.return_value());
                (&r.field, vec![&r.field.base], &r.cache)
            }
            FitExt::FieldWrite(w) => {
                seen[1] += 1;
                assert!(!node.return_value());
                (&w.field, vec![&w.field.base, &w.value], &w.cache)
            }
            FitExt::FieldUpdate(u) => {
                seen[2] += 1;
                assert_eq!(u.op(), crate::rt::LxOp::Add);
                assert!(!node.return_value());
                (&u.field, vec![&u.value, &u.field.base], &u.cache)
            }
            _ => continue,
        };
        assert_eq!(field.base_kind, FieldBaseKind::ItemGet);
        assert_eq!(field.base.opcode(), Some(Bytecode::ITEMGET));
        assert_eq!(field.path, ["x"]);
        assert_eq!((field.off, field.len), (0, 2));
        let children = node.inputs();
        assert_eq!(node.subs(), children.len());
        assert_eq!(children.len(), inputs.len());
        for (child, operand) in children.iter().zip(inputs) {
            assert!(std::ptr::eq(*child, operand.as_ref()));
        }
        assert!(
            cache.lowered.get().is_none(),
            "semantic visits must stay lazy"
        );
    }
    assert_eq!(seen, [1, 1, 1]);
    let source = format_ir_body(&body, None, "  ", &crate::test_address_policy());
    assert_eq!(bytecode(&body), bytecode(&parse(&source)), "{source}");
    let ir = encode_body(&body).unwrap();
    assert_eq!(
        convert_ir_to_runtime_bytecode(&ir).unwrap(),
        bytecode(&body)
    );
}

#[cfg(feature = "compiler")]
#[test]
fn dynamic_indices_and_values_execute_once_in_assignment_order() {
    // Appending digits to a slot records index (2) and value (1) evaluation.
    // Plain writes evaluate the index first, compound updates the RHS first.
    for (initial, field, operand) in [
        ("var xs = [1]", "", "3"),
        (
            "var xs: list<Point> = [Point { x: 1u16, y: 2 }]",
            ".x",
            "3u16",
        ),
    ] {
        for (assign, mark, stored) in [("=", 21u8, 3u8), ("+=", 12, 4)] {
            let src = format!(
                "var m = 0 {initial} xs[{{ m = m * 10 + 2 0 }}]{field} {assign} {{ m = m * 10 + 1 {operand} }} return (m as bytes) ++ (xs[0]{field} as bytes)"
            );
            let body = parse(&src);
            let code = bytecode(&body);
            assert_eq!(
                convert_ir_to_runtime_bytecode(&encode_body(&body).unwrap()).unwrap(),
                code
            );
            let expected = if field.is_empty() {
                vec![mark, stored]
            } else {
                vec![mark, 0, stored]
            };
            let crate::Value::Bytes(actual) = crate::test_vm::sandbox(code, None).unwrap() else {
                panic!("{src}")
            };
            assert_eq!(actual, expected, "{src}");
        }
    }
}

#[test]
fn explicit_container_casts_survive_source_printing_without_metadata() {
    for (init, cast) in [
        ("ref Point { x: 3u16, y: 2 }", "list"),
        ("[3u16]", "list<u16>"),
        ("map { 0: 3u16 }", "map<u8, u16>"),
    ] {
        let src = format!("var p = {init} return (p as {cast})[0]");
        let body = parse(&src);
        let printed = format_ir_body(&body, None, "  ", &crate::test_address_policy());
        let compact = |text: &str| text.split_whitespace().collect::<String>();
        assert!(
            compact(&printed).contains(&compact(&format!("as {cast}"))),
            "{printed}"
        );
        let ir = encode_body(&body).unwrap();
        assert_eq!(ir, encode_body(&parse(&printed)).unwrap(), "{printed}");
    }
}
