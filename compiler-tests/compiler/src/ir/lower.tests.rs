#[cfg(all(test, feature = "syntax"))]
mod tests {
    use super::*;
    use crate::lang::{
        format_ircode_to_lang, format_ircode_to_review, lang_to_ircode, lang_to_irnode,
    };

    #[test]
    fn a_guarded_inline_result_survives_type_erasure() {
        let mut guard = IRNodeArray::new_list();
        guard.push(push_inst(P1));
        guard.push(push_inst(DUP));
        guard.push(push_single_noret(AST, push_empty()));
        let operand = boxed(IRNodeTyped::new(
            true,
            guard.boxed(),
            L1Ty::Scalar(crate::rt::ValueTy::U8),
        ));
        let mut expr = IRNodeArray::new_block_expr();
        expr.push(operand);
        let mut body = IRNodeArray::new_block();
        body.push(push_single_noret(RET, expr.boxed()));
        assert_eq!(
            body.codegen().unwrap(),
            [P1 as u8, DUP as u8, AST as u8, RET as u8]
        );
        assert!(encode_body(&body).is_err());
    }

    #[test]
    fn leave_input_errors() {
        for (src, reason) in [
            ("{ ir_leave() } end", "immediate u8"),
            ("{ ir_leave(256) } end", "immediate u8"),
            ("{ ir_leave(1,2,3) } end", "optional result"),
            ("ir_leave(0) end", "enclosing block"),
        ] {
            let err = lang_to_ircode(src, &crate::test_address_policy())
                .unwrap_err()
                .to_string();
            assert!(err.contains(reason), "{src}: {err}");
        }
        assert!(lang_to_ircode("{ ir_leave(0) } end", &crate::test_address_policy()).is_ok());
    }

    #[test]
    fn canonical_ir_lifts_and_roundtrips_without_source_map() {
        for src in [
            "{ ir_leave(0) } end",
            "{ { ir_leave(1) } } end",
            "return { { ir_leave(1, 42) } 7 }",
            "var xs = [1, 2] xs[0] += 5 return xs[0]",
        ] {
            let ir = lang_to_ircode(src, &crate::test_address_policy())
                .unwrap_or_else(|e| panic!("{src}: {e}"));
            let vm = VmIR::Array(parse_ir_block(&ir, &mut 0).unwrap());
            let fit = vm.lift::<FitExt>();
            assert_eq!(
                lower(&fit).unwrap().serialize().unwrap(),
                vm.serialize().unwrap()
            );
            for text in [
                format_ircode_to_lang(&ir, None, &crate::test_address_policy()).unwrap(),
                format_ircode_to_review(&ir, &crate::test_address_policy()).unwrap(),
            ] {
                assert_eq!(
                    lang_to_ircode(&text, &crate::test_address_policy())
                        .unwrap_or_else(|e| panic!("{text}: {e}")),
                    ir,
                    "{src} -> {text}"
                );
            }
            let tree = lang_to_irnode(src, &crate::test_address_policy()).unwrap();
            assert_eq!(
                tree.codegen().unwrap(),
                convert_ir_to_runtime_bytecode(&ir).unwrap()
            );
        }
    }
}

#[cfg(all(test, feature = "syntax"))]
mod print_tests {
    use super::*;
    use crate::lang::{SpliceFn, Syntax, Tokenizer, format_ir_body, syntax::StructEnv};
    use crate::rt::ValueTy;
    fn syntax(src: &str) -> Syntax {
        let (tokens, spans) = Tokenizer::new(src.as_bytes(), crate::test_address_policy())
            .parse_with_spans()
            .unwrap();
        Syntax::new_with_spans(tokens, spans)
    }

    #[test]
    fn named_constants_keep_distinct_bindings_with_equal_values() {
        let source = "const X = 3 const Y = 3 return X + Y";
        let (body, map) = syntax(source).parse(&crate::test_address_policy()).unwrap();
        for names in [None, Some(&map)] {
            let text = format_ir_body(&body, names, "  ", &crate::test_address_policy());
            assert!(text.contains("return X + Y"), "{text}");
            let (reparsed, _) = syntax(&text).parse(&crate::test_address_policy()).unwrap();
            assert_eq!(encode_body(&reparsed).unwrap(), encode_body(&body).unwrap());
            let (_, origins) = emit_with_map(&body).unwrap();
            assert_eq!(
                origins
                    .iter()
                    .map(|m| m.span.unwrap().col)
                    .collect::<Vec<_>>(),
                vec![32, 36]
            );
        }
    }

    #[test]
    fn fit_ir_retains_named_fields_and_construction_without_a_map() {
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
        let env = StructEnv {
            schemas,
            ..Default::default()
        };
        let parse = |src: &str| {
            syntax(src)
                .with_structs(env.clone())
                .parse(&crate::test_address_policy())
                .unwrap_or_else(|e| panic!("{src}: {e}"))
                .0
        };
        for (src, path) in [
            (
                "var a = Rect { origin: Point { x: 42, y: 2 } } return a.origin.x",
                ".origin.x",
            ),
            (
                "var a = ref Rect { origin: Point { x: 42, y: 2 } } return a.origin.y",
                ".origin.y",
            ),
            ("var a = Tag { id: 2, data: 0x1122 } return a.data", ".data"),
        ] {
            let body = parse(src);
            let text = format_ir_body(&body, None, "  ", &crate::test_address_policy());
            assert!(
                text.contains(path)
                    && text.contains(if path == ".data" { "Tag {" } else { "Point {" }),
                "{text}"
            );
            let rebuilt = parse(&text);
            assert_eq!(
                body.codegen().unwrap(),
                rebuilt.codegen().unwrap(),
                "{text}"
            );
            if path == ".data" {
                // A varlen guard uses the prior stack top. Its FitIR can
                // round-trip, but a standalone wire operand cannot encode it.
                for tree in [&body, &rebuilt] {
                    assert_eq!(encode_body(tree).unwrap_err().0, ItrErrCode::CompileError);
                }
            } else {
                assert_eq!(
                    encode_body(&body).unwrap(),
                    encode_body(&rebuilt).unwrap(),
                    "{text}"
                );
            }
        }
    }
    #[test]
    fn fit_ir_preserves_call_and_compound_before_lowering() {
        let fun = SpliceFn {
            name: "twice".into(),
            params: vec![("n".into(), Some(ValueTy::U8))],
            ret_ty: Some(ValueTy::U8),
            ret_struct: None,
            param_structs: vec![None],
            ret_container: None,
            param_containers: vec![None],
            is_inline: true,
            tokens: Tokenizer::new(b"return n + n", crate::test_address_policy())
                .parse()
                .unwrap(),
            spans: vec![],
            file: None,
        };
        let parse = |src: &str| {
            syntax(src)
                .with_unit_fns(vec![fun.clone()])
                .parse(&crate::test_address_policy())
                .unwrap_or_else(|e| panic!("{src}: {e}"))
                .0
        };
        let outer = SpliceFn {
            name: "quad".into(),
            tokens: Tokenizer::new(b"return twice(n) + twice(n)", crate::test_address_policy())
                .parse()
                .unwrap(),
            ..fun.clone()
        };
        let nested = syntax("return quad(2)")
            .with_unit_fns(vec![outer, fun.clone()])
            .parse(&crate::test_address_policy())
            .unwrap()
            .0;
        let (_, nested_map) = emit_with_map(&nested).unwrap();
        let parent = nested_map
            .iter()
            .find(|m| matches!(&m.source,Origin::Inline(name) if name=="quad"))
            .unwrap();
        assert_eq!(parent.expanded_from, None);
        assert_eq!(
            nested_map
                .iter()
                .filter(|m| m.expanded_from == Some(parent.node)
                    && matches!(&m.source,Origin::Inline(name) if name=="twice"))
                .count(),
            2
        );
        let body = parse("var a = [1, 2] a[0] += twice(3) return a[0]");
        let text = format_ir_body(&body, None, "  ", &crate::test_address_policy());
        assert!(text.contains("[0] += twice(3)"), "{text}");
        assert_eq!(
            encode_body(&body).unwrap(),
            encode_body(&parse(&text)).unwrap(),
            "{text}"
        );
        let (code, map) = emit_with_map(&body).unwrap();
        let call = map
            .iter()
            .find(|m| matches!(&m.source,Origin::Inline(s) if s=="twice"))
            .unwrap();
        assert!(!code[call.bytes.clone()].is_empty());
        let start = "var a = [1, 2] a[0] += ".len() as u32 + 1;
        assert_eq!(
            call.span,
            Some(TokenSpan {
                line: 1,
                col: start,
                start: start - 1,
                end: start + 4,
                file: 0
            })
        );
    }
}
