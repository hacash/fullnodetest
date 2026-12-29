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

fn parse(src: &str) -> IRNodeArray {
    let (tokens, spans) = Tokenizer::new(src.as_bytes(), crate::test_address_policy())
        .parse_with_spans()
        .unwrap();
    Syntax::new_with_spans(tokens, spans)
        .with_structs(env())
        .parse(&crate::test_address_policy())
        .unwrap_or_else(|e| panic!("{src}: {e}"))
        .0
}

#[test]
fn construction_and_cast_remain_semantic_until_lowering() {
    for (src, is_guard) in [
        ("var a = Tag { id: 1, data: 0x12 } return a.id", false),
        ("var a = 0x010112 as Tag return a.id", true),
    ] {
        let body = parse(src);
        let op = &body
            .subs
            .iter()
            .filter_map(|n| n.as_param1_single())
            .find(|n| n.inst == Bytecode::PUT)
            .unwrap()
            .subx
            .as_typed()
            .unwrap()
            .node;
        if is_guard {
            assert!(matches!(
                op.operation(),
                TypedOp::Guard(GuardPlan {
                    site: GuardSite::Cast,
                    ..
                })
            ));
            assert_eq!(op.temps.len(), 3);
        } else {
            assert!(matches!(op.operation(),TypedOp::Construct { fields,.. } if fields.len()==2));
            assert!(op.temps.is_empty());
        }
        assert!(op.lowered.get().is_none());
        let copy = op.clone();
        let text = format_ir_body(&body, None, "  ", &crate::test_address_policy());
        let bytes = body.codegen().unwrap();
        assert_eq!(parse(&text).codegen().unwrap(), bytes, "{text}");
        assert!(op.lowered.get().is_some());
        assert!(copy.lowered.get().is_none());
        assert!(
            !std::ptr::eq(op.as_ref(), copy.as_ref()),
            "RV64 occurrence identities must differ"
        );
        assert!(std::ptr::eq(op.as_ref(), op.as_ref()));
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
        let body = parse(src);
        let op = body
            .subs
            .iter()
            .find_map(|n| {
                n.as_typed()
                    .filter(|t| matches!(t.node.operation(), TypedOp::FieldWrite(_)))
            })
            .unwrap();
        assert!(!op.hrtv);
        assert!(op.node.lowered.get().is_none());
        let text = format_ir_body(&body, None, "  ", &crate::test_address_policy());
        assert!(text.contains(needle), "{text}");
        if src.contains("as bytes") {
            assert!(text.contains("as bytes"), "{text}");
        }
        let (bytes, map) = emit_with_map(&body).unwrap();
        assert!(map.iter().any(|m| matches!(m.source, Origin::Field { .. })
            && m.span.is_some()
            && !m.bytes.is_empty()));
        assert_eq!(bytes, parse(&text).codegen().unwrap(), "{text}");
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
fn inline_tail_keeps_expression_until_result_slot_lowering() {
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
            .0
    };
    let body = parse("return pick(5)");
    let call = body
        .subs
        .last()
        .unwrap()
        .as_single()
        .unwrap()
        .subx
        .as_typed()
        .unwrap()
        .node
        .as_splice_body()
        .unwrap();
    assert!(call.result_slot().is_some());
    assert!(call.subs.last().unwrap().hasretval());
    let text = format_ir_body(&body, None, "  ", &crate::test_address_policy());
    assert!(text.contains("pick(5)"), "{text}");
    let (bytes, map) = emit_with_map(&body).unwrap();
    assert_eq!(bytes, parse(&text).codegen().unwrap());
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
    let guards: Vec<_> = body.subs.iter().filter_map(|n| n.as_typed()).collect();
    assert_eq!(guards.len(), 2);
    for (guard, expected) in guards.iter().zip([2..7, 7..15]) {
        assert_eq!(guard.node.temps, expected);
        assert!(guard.node.lowered.get().is_none());
    }
    assert!(!body.codegen().unwrap().is_empty());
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
