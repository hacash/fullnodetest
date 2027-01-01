#[cfg(all(test, feature = "syntax"))]
mod tests {
    use super::*;
    use crate::lang::{
        format_ircode_to_lang, format_ircode_to_review, lang_to_ircode, lang_to_irnode,
    };

    #[test]
    fn guard_with_statement_tail_keeps_its_declared_result() {
        let mut guard = IRNodeArray::new_list_expr();
        guard.push(push_inst(P1));
        guard.push(push_stack(DUP));
        guard.push(push_stack(AST));
        let operand = boxed(crate::ir::Convert::new(
            guard.boxed(),
            L1Ty::Scalar(crate::rt::ValueTy::U8),
        ));
        assert!(operand.return_value());
        let mut body = IRNodeArray::new_block();
        body.push(push_single(RET, operand));
        let bytes = [P1 as u8, DUP as u8, AST as u8, RET as u8];
        assert_eq!(
            hvm_codegen::codegen(&lower_body(&body).unwrap()).unwrap(),
            bytes
        );
        assert_eq!(
            convert_ir_to_runtime_bytecode(&encode_body(&body).unwrap()).unwrap(),
            bytes
        );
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
            let vm = VmIR::from(parse_ir_block(&ir, &mut 0).unwrap());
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
                hvm_codegen::codegen(&lower_body(&tree).unwrap()).unwrap(),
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
    fn resolved_local_spellings_belong_only_to_the_parse_map() {
        let policy = crate::test_address_policy();
        let source =
            "var alpha=1 var b=2 var c=3 var d=4 var omega=5 alpha=omega return alpha+omega";
        let renamed = source.replace("alpha", "first").replace("omega", "last");
        let (body, source) = syntax(source).parse(&policy).unwrap();
        let (other, _) = syntax(&renamed).parse(&policy).unwrap();
        assert_eq!(format!("{body:?}"), format!("{other:?}"));
        assert_eq!(
            format!("{:?}", lower_body(&body).unwrap()),
            format!("{:?}", lower_body(&other).unwrap()),
        );
        for labels in [None, Some(&source)] {
            let text = format_ir_body(&body, labels, "  ", &policy);
            for name in ["alpha", "omega"] {
                assert_eq!(text.contains(name), labels.is_some(), "{text}");
            }
            let (again, _) = syntax(&text).parse(&policy).unwrap();
            assert_eq!(encode_body(&again).unwrap(), encode_body(&body).unwrap());
        }
        // A caller lifting an existing VmIR has no parser spelling to strip.
        for slot in [0, 4] {
            let vm: Box<VmIR> = wire::push_local_get(slot, "existing".into());
            let fit: FitIR = vm.lift();
            assert_eq!(format!("{:?}", lower(&fit).unwrap()), format!("{vm:?}"));
        }
    }

    #[test]
    fn external_constants_accept_literal_chains_and_reject_computed_inputs() {
        let policy = crate::test_address_policy();
        let parse = |value| {
            syntax("return K")
                .with_consts(vec![("K".into(), value)])
                .parse(&policy)
        };
        for value in [
            push_num(u128::MAX),
            push_single(CU64, push_num(42)),
            push_bytes(&[]).unwrap(),
            push_bytes(&[42; 256]).unwrap(),
            push_inst(PFALSE),
        ] {
            let expected = literal_bytes(&value).unwrap();
            let (body, source) = parse(value).unwrap();
            let (code, uses) = emit_with_map(&body, &source).unwrap();
            assert_eq!(uses.len(), 1);
            assert_eq!(&code[uses[0].bytes.clone()], &*expected);
        }
        for invalid in [
            push_double(ADD, P1, P2),
            push_local_get(0, String::new()),
            push_single_p1(CTO, ValueTy::Compo as u8, push_num(1)),
        ] {
            assert!(parse(invalid).is_err());
        }
    }

    #[test]
    fn named_constants_share_a_value_but_keep_distinct_origins() {
        let source = "const X = 3 const Y = 3 return X + Y";
        let (body, map) = syntax(source).parse(&crate::test_address_policy()).unwrap();
        for names in [None, Some(&map)] {
            let text = format_ir_body(&body, names, "  ", &crate::test_address_policy());
            if names.is_some() {
                assert!(text.contains("return X + Y"), "{text}");
            }
            assert_eq!(
                map.origins().iter().map(|o| o.node).collect::<Vec<_>>(),
                [3, 4]
            );
            let (reparsed, _) = syntax(&text).parse(&crate::test_address_policy()).unwrap();
            assert_eq!(encode_body(&reparsed).unwrap(), encode_body(&body).unwrap());
            let (_, origins) = emit_with_map(&body, &map).unwrap();
            assert!(matches!(&origins[0].source, Origin::Constant(n) if n.as_ref()=="X"));
            assert!(matches!(&origins[1].source, Origin::Constant(n) if n.as_ref()=="Y"));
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
    fn occurrence_map_is_specific_to_its_value_and_opcode() {
        let policy = crate::test_address_policy();
        let parse = |src: &str| syntax(src).parse(&policy).unwrap();
        let (value, origin) = parse("const X=1 return X");
        let (other, _) = parse("const X=2 return X");
        assert_eq!(origin.origin_tree_len(), Some(3));
        let (bytes, found) = emit_with_map(&value.clone(), &origin).unwrap();
        assert_eq!(&bytes[found[0].bytes.clone()], &[P1 as u8]);
        assert!(emit_with_map(&other, &origin).is_err());
        let (without, empty) = emit_with_map(&other, &SourceMap::default()).unwrap();
        assert!(empty.is_empty());
        assert_eq!(
            without,
            hvm_codegen::codegen(&lower_body(&other).unwrap()).unwrap()
        );

        let (consumer, immediates) = parse("const A=1 const B=2 return heap_read_uint_long(A,B)");
        let (swapped, _) = parse("const A=1 const B=2 return heap_read_uint_long(B,A)");
        let (_, uses) = emit_with_map(&consumer, &immediates).unwrap();
        assert_eq!(uses.len(), 2);
        assert!(matches!(&uses[0].source,Origin::Immediate{name,argument:0} if &**name=="A"));
        assert!(matches!(&uses[1].source,Origin::Immediate{name,argument:1} if &**name=="B"));
        assert!(emit_with_map(&swapped, &immediates).is_err());
        let (single, one) = parse("const A=1 return heap_read_uint_long(A,2)");
        let (other_consumer, _) = parse("const A=1 return heap_read_uint_long(A,3)");
        assert!(emit_with_map(&single, &one).is_ok());
        assert!(emit_with_map(&other_consumer, &one).is_err());
        for (tree, valid) in [(&single, &one), (&value, &origin)] {
            let mut duplicate = valid.clone();
            duplicate.set_origins(
                valid.origin_tree_len().unwrap(),
                vec![valid.origins()[0].clone(); 2],
            );
            assert!(emit_with_map(tree, &duplicate).is_err());
        }

        let (assertion, positions) = syntax("\n\nassert true return 1")
            .with_assert_mode(crate::lang::syntax::AssertMode::TestRoot)
            .parse(&policy)
            .unwrap();
        let (different_code, _) = parse("require 2, true return 1");
        assert!(emit_with_map(&assertion, &positions).is_ok());
        assert!(emit_with_map(&different_code, &positions).is_err());
        // JSON carries only optional display labels, never trusted origins.
        let restored = SourceMap::from_json(&origin.to_json().unwrap(), &policy).unwrap();
        assert!(restored.origins().is_empty());
        assert!(emit_with_map(&value, &restored).unwrap().1.is_empty());
    }

    #[test]
    fn typed_templates_keep_the_original_value_occurrences() {
        for (source, names) in [
            (
                "const X=3 const Y=3 var p=Point { x:X, y:Y } return p.x",
                vec!["X", "Y"],
            ),
            (
                "const V=1 const I=0 var xs:list<Point> = [Point { x:2u16, y:3 }] xs[I].y += V return xs[0].y",
                vec!["V", "I"],
            ),
            (
                "const V=1 const I=0 var xs:list<Point> = [Point { x:2u16, y:3 }] xs[I].y = V return xs[0].y",
                vec!["I", "V"],
            ),
            ("const X=0x010101 var b = X as Tag return b.data", vec!["X"]),
            (
                "const X=1 const Y=0 var a=[1] a[Y]+=X return a[0]",
                vec!["X", "Y"],
            ),
        ] {
            let (body, sources) = parse_struct_body(source);
            let (bytes, emitted) =
                emit_with_map(&body, &sources).unwrap_or_else(|e| panic!("{source} {e}"));
            let actual: Vec<_> = emitted
                .iter()
                .filter_map(|m| {
                    if let Origin::Constant(n) = &m.source {
                        assert!(!m.bytes.is_empty());
                        Some(n.as_ref())
                    } else {
                        None
                    }
                })
                .collect();
            assert_eq!(actual, names, "{source}");
            assert_eq!(
                bytes,
                hvm_codegen::codegen(&lower_body(&body).unwrap()).unwrap()
            );
            assert_eq!(
                bytes,
                convert_ir_to_runtime_bytecode(&encode_body(&body).unwrap()).unwrap()
            );
        }
    }

    fn parse_struct_body(src: &str) -> (IRNodeArray, SourceMap) {
        struct_syntax(src)
            .parse(&crate::test_address_policy())
            .unwrap_or_else(|e| panic!("{src}: {e}"))
    }

    fn struct_syntax(src: &str) -> Syntax {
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
        syntax(src).with_structs(env)
    }

    #[cfg(feature = "compiler")]
    #[test]
    fn field_write_consumes_slot_selection_but_read_keeps_the_immediate() {
        let policy = crate::test_address_policy();
        for (src, expected) in [
            (
                "const K=0 var p=Point { x:2u16, y:3 } local(K).y = 1 return p.y as bytes",
                vec![1],
            ),
            (
                "const K=0 var p=Point { x:2u16, y:3 } local(K).y += 1 return p.y as bytes",
                vec![4],
            ),
            (
                "const K=0 var p=Tag { id:1, data:0x02 } local(K).data = 0x0304 return p.data",
                vec![3, 4],
            ),
        ] {
            let parsed = struct_syntax(src)
                .parse_body(&policy)
                .unwrap_or_else(|e| panic!("{src}: {e}"));
            let (code, map) = emit_with_map(&parsed.irnode, &parsed.source_map).unwrap();
            let (record, _) = parsed.references.finish(&code, map).unwrap();
            assert!(record.erased_refs.contains("K"));
            assert!(record.ref_counts.is_empty());
            assert!(record.imm_retires.is_empty());
            let (normal, _) = parse_struct_body(&src.replace("local(K)", "p"));
            assert_eq!(
                encode_body(&parsed.irnode).unwrap(),
                encode_body(&normal).unwrap(),
                "{src}"
            );
            let crate::Value::Bytes(actual) = crate::test_vm::sandbox(code, None).unwrap() else {
                panic!("expected bytes from {src}")
            };
            assert_eq!(actual, expected, "{src}");
        }
        let read = struct_syntax("const K=0 var p=Point { x:2u16, y:3 } return local(K).y")
            .parse_body(&policy)
            .unwrap();
        let (code, map) = emit_with_map(&read.irnode, &read.source_map).unwrap();
        let (record, _) = read.references.finish(&code, map).unwrap();
        assert_eq!(record.imm_retires["K"], 1);
        assert_eq!(record.ref_counts["K"], 1);
        assert!(record.erased_refs.is_empty());
    }

    #[test]
    fn guard_consumers_preserve_branch_offsets_and_field_locations() {
        let (body, source) = parse_struct_body(
            "var p = Tag { id: 1, data: 0x1122 } if true { return p.data } else { return p.data }",
        );
        let (code, map) = emit_with_map(&body, &source).unwrap();
        // Both arms end with RET. The first one needs no jump over the other.
        assert_eq!(&code[24..27], &[BRSL as u8, 0, 18]);
        assert_eq!(code[44], RET as u8);
        assert_eq!(code[62], RET as u8);
        assert_eq!(
            map.iter().map(|m| m.bytes.clone()).collect::<Vec<_>>(),
            [27..44, 45..62]
        );
        let vm = lower_body(&body).unwrap();
        let items = vm.as_array().unwrap();
        assert!(matches!(*items[0], VmIR::ALLOC(_)));
        // Keeping an expression under RET preserves the branch structure.
        assert!(matches!(*items[2], VmIR::IRIF(_)));
        fn count_exprs(node: &VmIR) -> usize {
            let mut count = usize::from(matches!(node, VmIR::IRLISTR(_)));
            node.for_each_child(|c| count += count_exprs(c));
            count
        }
        assert_eq!(count_exprs(&items[2]), 2);
        assert_eq!(hvm_codegen::codegen(&vm).unwrap(), code);
        assert_eq!(
            convert_ir_to_runtime_bytecode(&encode_body(&body).unwrap()).unwrap(),
            code
        );
    }

    #[test]
    fn guarded_results_survive_block_condition_and_leave_operands() {
        for source in [
            "var p = Tag { id: 1, data: 0x1122 } return { p.data }",
            "var p = Tag { id: 1, data: 0x1122 } return if p.data == p.data { p as bytes } else { p as bytes }",
            "var p = Tag { id: 1, data: 0x1122 } return { if true { ir_leave(1, p.data) } p.data }",
            "var p = if true { Tag { id: 1, data: 0x1122 } } else { Tag { id: 2, data: 0x33 } } return p.data",
            "var p = Tag { id: 1, data: 0x1122 } p.data return p.data",
        ] {
            let (body, origins) = parse_struct_body(source);
            let (code, _) =
                emit_with_map(&body, &origins).unwrap_or_else(|e| panic!("{source}: {e}"));
            let stored = encode_body(&body).unwrap_or_else(|e| panic!("{source}: {e}"));
            assert_eq!(
                convert_ir_to_runtime_bytecode(&stored).unwrap(),
                code,
                "{source}"
            );
            assert_eq!(
                hvm_codegen::codegen(&lower_body(&body).unwrap()).unwrap(),
                code,
                "{source}"
            );
        }
    }

    #[test]
    fn fit_ir_retains_named_fields_and_construction_without_a_map() {
        let parse = parse_struct_body;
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
            let (body, source) = parse(src);
            let text = format_ir_body(&body, None, "  ", &crate::test_address_policy());
            assert!(
                text.contains(path)
                    && text.contains(if path == ".data" { "Tag {" } else { "Point {" }),
                "{text}"
            );
            let (rebuilt, _) = parse(&text);
            assert_eq!(
                hvm_codegen::codegen(&lower_body(&body).unwrap()).unwrap(),
                hvm_codegen::codegen(&lower_body(&rebuilt).unwrap()).unwrap(),
                "{text}"
            );
            let encoded = encode_body(&body).unwrap();
            assert_eq!(encoded, encode_body(&rebuilt).unwrap(), "{text}");
            assert_eq!(
                convert_ir_to_runtime_bytecode(&encoded).unwrap(),
                emit_with_map(&body, &source).unwrap().0,
                "{text}"
            );
        }
    }
    #[test]
    fn nested_empty_inline_sites_share_a_pc_but_have_distinct_preorder_positions() {
        let policy = crate::test_address_policy();
        let declaration = |name: &str, source: &str| {
            let (tokens, spans) = Tokenizer::new(source.as_bytes(), policy.clone())
                .parse_with_spans()
                .unwrap();
            SpliceFn {
                name: name.into(),
                params: vec![],
                ret_ty: None,
                ret_struct: None,
                param_structs: vec![],
                ret_container: None,
                param_containers: vec![],
                is_inline: true,
                tokens,
                spans,
                file: None,
            }
        };
        let (body, sources) = syntax("outer_fn() return 1")
            .with_unit_fns(vec![
                declaration("noop", ""),
                declaration("outer_fn", "noop() noop()"),
            ])
            .parse(&policy)
            .unwrap();
        let (code, mapping) = emit_with_map(&body, &sources).unwrap();
        assert_eq!(code, [P1 as u8, RET as u8]);
        assert_eq!(mapping.len(), 3);
        let sites: Vec<_> = mapping
            .iter()
            .map(|mark| (mark.node, mark.expanded_from, mark.bytes.clone()))
            .collect();
        assert_eq!(
            sites,
            [(1, None, 0..0), (2, Some(1), 0..0), (3, Some(1), 0..0)]
        );
        let (_, assertions) = C9BodyRecord::default().finish(&code, mapping).unwrap();
        assert!(assertions.is_empty());
    }

    #[test]
    fn inline_expands_to_a_block_and_keeps_call_origin() {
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
        };
        let outer = SpliceFn {
            name: "quad".into(),
            tokens: Tokenizer::new(b"return twice(n) + twice(n)", crate::test_address_policy())
                .parse()
                .unwrap(),
            ..fun.clone()
        };
        let (nested, nested_source) = syntax("return quad(2)")
            .with_unit_fns(vec![outer, fun.clone()])
            .parse(&crate::test_address_policy())
            .unwrap();
        let (_, nested_map) = emit_with_map(&nested, &nested_source).unwrap();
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
        let (body, source) = parse("var a = [1, 2] a[0] += twice(3) return a[0]");
        let text = format_ir_body(&body, None, "  ", &crate::test_address_policy());
        assert!(
            text.contains("[0] += ") && !text.contains("twice("),
            "{text}"
        );
        assert_eq!(
            encode_body(&body).unwrap(),
            encode_body(&parse(&text).0).unwrap(),
            "{text}"
        );
        let (code, map) = emit_with_map(&body, &source).unwrap();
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

#[cfg(all(test, feature = "syntax"))]
mod boundary_tests {
    use super::*;
    use crate::lang::{format_ir_body, lang_to_irnode};

    #[test]
    fn lowering_and_emission_preserve_high_level_source() {
        let policy = crate::test_address_policy();
        let src = "const DELTA = 3 var xs = [1, 2] xs[0] += DELTA return xs[0]";
        let (fit, source) = crate::lang::lang_to_irnode_with_sourcemap(src, &policy).unwrap();
        let print = |tree: &IRNodeArray| format_ir_body(tree, None, "  ", &policy);
        let text = print(&fit);
        assert!(text.contains("[0] += 3"), "{text}");
        let named = format_ir_body(&fit, Some(&source), "  ", &policy);
        assert!(named.contains("[0] += DELTA"), "{named}");
        let reparsed = lang_to_irnode(&text, &policy).unwrap();

        let vm: VmIR = lower_body(&fit).unwrap();
        let body = encode_body(&fit).unwrap();
        let code = hvm_codegen::codegen(&vm).unwrap();
        let (mapped, origins) = emit_with_map(&fit, &source).unwrap();
        assert!(origins.iter().any(|m| {
            matches!(&m.source, Origin::Constant(name) if name.as_ref() == "DELTA")
                && !mapped[m.bytes.clone()].is_empty()
        }));
        assert_eq!(mapped, code);
        assert_eq!(convert_ir_to_runtime_bytecode(&body).unwrap(), code);
        assert_eq!(encode_body(&reparsed).unwrap(), body);
        assert_eq!(print(&fit), text);
        assert_eq!(print(&reparsed), text);
    }

    #[test]
    fn explicit_block_and_function_body_have_distinct_wire_formats() {
        let mut fit = IRNodeArray::new_block();
        fit.push(push_single(RET, push_inst(P1)));
        let root = lower(&FitIR::from(fit.clone())).unwrap();
        let wrapped = root.serialize().unwrap();
        assert_eq!(wrapped, [IRBLOCK as u8, 0, 1, RET as u8, P1 as u8]);
        assert_eq!(encode_body(&fit).unwrap(), [RET as u8, P1 as u8]);
        assert_eq!(hvm_codegen::codegen(&root).unwrap(), [P1 as u8, RET as u8]);

        // Only a real block header introduces a target for IRLEAVE.
        let mut exit = IRNodeArray::new_block();
        exit.push(
            FitIR::IRLEAVE {
                depth: 0,
                value: None,
            }
            .boxed(),
        );
        assert!(encode_body(&exit).is_err());
        let block = lower(&FitIR::from(exit)).unwrap();
        assert_eq!(
            block.serialize().unwrap(),
            [IRBLOCK as u8, 0, 1, IRLEAVE as u8, 0]
        );
    }
}

#[test]
fn lifting_preserves_each_spec_vector_and_its_entry() {
    use vmwire::rt::verify::VerifyEntryStack::{Argv, Empty, Shared};
    let mut counters = [0; 4];
    for row in include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fullnodetest/hvm-tests/codegen/tests/vmir_spec.tsv"
    ))
    .lines()
    .skip(1)
    {
        let parts: Vec<_> = row.split('\t').collect();
        let [name, entry, input, expected, _] = parts[..] else {
            panic!("invalid row")
        };
        let entry = match entry {
            "Empty" => Empty,
            "Argv" => Argv,
            "Shared(2)" => Shared(2),
            _ => panic!("{name}"),
        };
        let bytes = hex::decode(input).unwrap();
        let direct = hvm_codegen::convert_ir_to_runtime_bytecode_with_entry(&bytes, entry);
        match expected {
            "unproven" => {
                counters[2] += 1;
                assert!(
                    direct
                        .as_ref()
                        .is_err_and(|e| e.1.contains("unknown stack effect")),
                    "{name}"
                )
            }
            "reject" => {
                counters[1] += 1;
                assert!(direct.is_err(), "{name}")
            }
            _ => {
                counters[0] += 1;
                assert_eq!(
                    direct.as_ref().map(hex::encode).unwrap(),
                    expected,
                    "{name}"
                )
            }
        }
        if let Ok(tree) = vmwire::rt::ir::parse_ir_body(&bytes) {
            counters[3] += 1;
            let vm = crate::ir::VmIR::from(tree);
            let fit: crate::ir::FitIR = vm.lift();
            let body = fit.into_array().unwrap();
            assert_eq!(crate::ir::encode_body(&body).unwrap(), bytes, "{name}");
            let next = crate::ir::lower_body(&body).unwrap();
            assert_eq!(format!("{vm:?}"), format!("{next:?}"), "{name}");
            let memory = hvm_codegen::codegen_body(&next, entry);
            let emitted = emit_mapped(&body, &SourceMap::default(), Some(entry)).map(|(b, _)| b);
            assert_eq!(format!("{direct:?}"), format!("{emitted:?}"), "{name}");
            let traced = hvm_codegen::codegen_body_traced(&next, entry).map(|(v, _)| v);
            assert_eq!(format!("{direct:?}"), format!("{memory:?}"), "{name}");
            assert_eq!(format!("{direct:?}"), format!("{traced:?}"), "{name}");
        } else {
            assert!(direct.is_err())
        }
    }
    assert_eq!(counters, [31, 36, 3, 61]);
}
