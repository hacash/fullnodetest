//! Reparse in the same declaration environment and compare complete IRCode.
//! The text may choose different names or print compiler-generated blocks.
use super::{BodyDeclarations, Syntax, Tokenizer, format_ir_body, format_ir_body_in};
use crate::ir::{encode_body, lower_body};
use crate::rt::{
    CallSpec, FnParamShape, FnShapeEntry, HeaderCallTable, HeaderParamTy, calc_func_sign,
};

fn syntax(source: &str) -> Syntax {
    let policy = crate::test_address_policy();
    let (tokens, spans) = Tokenizer::new(source.as_bytes(), policy)
        .parse_with_spans()
        .unwrap_or_else(|e| panic!("{source}: {e}"));
    Syntax::new_with_spans(tokens, spans)
}

#[test]
fn statement_boundaries_survive_newlines_and_inline_folding() {
    let policy = crate::test_address_policy();
    for (source, separator) in [
        ("return {var a=1; [a]}[0] as bytes", true),
        ("var x=2 return {var a=x; [a,2]}[0] as bytes", true),
        ("var x=2 return {var a=x; (a+1) as bytes}", true),
        ("var x=2 var y=x; {var z=1 z} return y as bytes", true),
        ("var x=2 var y=x; [1,2] return y as bytes", true),
        ("var x=2 var y=x; (x+1) as bytes return y as bytes", true),
        ("var x $4; [1,2] return x", true),
        ("local_alloc(5); [1] return 1", true),
        ("if true {var z=1}; [1,2] return 2 as bytes", true),
        ("var x=2 while false {x=1}; [1] return x as bytes", true),
        ("{var z=1 z}; [1] return 2 as bytes", true),
        ("var x=2 log(x,x); [1,2] return x as bytes", false),
        (
            "var x=2 var y=x if true {var z=1 z} return y as bytes",
            false,
        ),
        ("var x=2 var y=1; (x+1) as bytes return y as bytes", false),
        ("var x=2 var y=x; x+1 return y as bytes", false),
    ] {
        let (tree, map) = syntax(source).parse(&policy).unwrap();
        let bytes = encode_body(&tree).unwrap();
        let vm = lower_body(&tree).unwrap().into_array().unwrap();
        for text in [
            format_ir_body(&tree, Some(&map), "  ", &policy),
            format_ir_body(&tree, None, "  ", &policy),
            format_ir_body(&vm, None, "  ", &policy),
        ] {
            assert_eq!(text.contains(';'), separator, "{source} -> {text}");
            let (fresh, _) = syntax(&text)
                .parse(&policy)
                .unwrap_or_else(|e| panic!("{source} -> {text}: {e}"));
            assert_eq!(encode_body(&fresh).unwrap(), bytes, "{source} -> {text}");
        }
    }
}

#[test]
fn runtime_arithmetic_and_faults_survive_without_constant_names() {
    let policy = crate::test_address_policy();
    let round_trip = |source: &str| {
        let (tree, map) = syntax(source).parse(&policy).unwrap();
        let bytes = encode_body(&tree).unwrap();
        let vm = lower_body(&tree).unwrap().into_array().unwrap();
        for text in [
            format_ir_body(&tree, Some(&map), "  ", &policy),
            format_ir_body(&tree, None, "  ", &policy),
            format_ir_body(&vm, None, "  ", &policy),
        ] {
            let fresh = syntax(&text)
                .parse(&policy)
                .unwrap_or_else(|e| panic!("{source} -> {text}: {e}"))
                .0;
            assert_eq!(encode_body(&fresh).unwrap(), bytes, "{source} -> {text}");
        }
    };
    for source in [
        "var x=2 return ((x+1)*10+(x+1)) as bytes",
        "var x = 1 bind c=x+1 bind d=c x=2 return (d * 10 + c) as bytes",
        "const A = 3 const B = 3 return A + B",
        "const A = 3 return A + 3",
        "const A = 3u64 return A + 1",
        "const A = 3 return (A as u64) + A",
        "const A = 3 return A << 1u128",
        "const A = 3 return A / 0",
        "const A = 3 return 1 - A",
        "const A = 3 bind twice = A + 1 return twice + twice",
        "const A = 3 var _ir_const_0 = 1 return (A + 1) * _ir_const_0",
        "const A = 3 return A as u64",
        "const A = 3 return 3u64",
        "const A: u8 = 2u16 return A + 1",
        "const A: u64 = 2u16 return A",
        "const A = 5 return 2u8 + A",
        "const A = 5 return A + (1 as u64 as u16)",
        "const A = 0x04 const B = 0x05 return (A as u8) + (B as u8)",
        "const A = 0x040000 return (A as u32) + 1",
        "const A = 256 return A as u8",
        "const A = 65536u128 return A as u16",
        "const A = 0x0100 return (A as u8) + 1",
        "const A = 0xff return A as bool",
        "return 0 as bool",
        "return true as bool",
        "return 65 as bytes",
        "return 0x41 as bytes",
        "return 0x0001 as u16",
        "return 0x00 as u8",
        "return 65536 as u32",
    ] {
        round_trip(source);
    }
    for op in [
        "+", "-", "*", "/", "%", "**", "&", "|", "^", "<<", ">>", "==", "<",
    ] {
        for left in ["3", "3u8", "3u64", "65536", "65536u32", "4294967296u128"] {
            for right in ["1", "1u8", "1u64", "65536"] {
                round_trip(&format!("const A = {left} return A {op} {right}"));
            }
        }
    }
}

#[test]
fn reused_slots_keep_their_physical_numbers_across_blocks() {
    let policy = crate::test_address_policy();
    for source in [
        "var a = 1 var x $4 a += 1 return $4",
        "var x $3 var a=x x=1 return a",
        "var x $3 if true { x=1 } return x",
        "var x $3 if true { x=1 } else { x=2 } return x",
        "var x $0 x+=1 x=3 return x",
        "var x $4=1 x+=1 return x as bytes",
        "var x $1=1 var y $0=2 return local(1) as bytes",
        "var x $1 = { var a=1 a } return local(1) as bytes",
        "var x={var a=1 a} var y=2 return x as bytes",
        "{ var a = 1 a += 2 } { let b = 3 return b }",
        "{ var a = 1 a += 2 } { var a = 3 return a }",
        "{ var x = 3 bind alias = $0 } { var y = 4 return alias }",
        "var x = 4 { var a = 1 a += 2 } { let b = 3 return b + x }",
    ] {
        let (tree, map) = syntax(source).parse(&policy).unwrap();
        for labels in [None, Some(&map)] {
            let text = format_ir_body(&tree, labels, "  ", &policy);
            let fresh = syntax(&text)
                .parse(&policy)
                .unwrap_or_else(|e| panic!("{source} -> {text}: {e}"))
                .0;
            assert_eq!(
                encode_body(&fresh).unwrap(),
                encode_body(&tree).unwrap(),
                "{source} -> {text}"
            );
        }
    }
}

#[test]
fn single_tuple_and_nil_arguments_recompile_under_the_same_header() {
    let policy = crate::test_address_policy();
    let mut signatures = HeaderCallTable::default();
    signatures.enabled = true;
    signatures.own_funcs.insert(
        calc_func_sign("foo"),
        FnShapeEntry {
            name: "foo".into(),
            shape: FnParamShape::Typed(1),
            param_tys: vec![HeaderParamTy::Dynamic],
            ret_ty: None,
        },
    );
    let parse = |source: &str| {
        syntax(source)
            .with_header_checks(signatures.clone())
            .parse(&policy)
    };
    assert!(parse("return self.foo()").is_err());
    assert!(parse("return self.foo(1,2)").is_err());
    for source in [
        "return self.foo(nil)",
        "return self.foo(tuple { 1, 2 })",
        "return self.foo(self.foo(tuple { 1, 2 }))",
    ] {
        let (tree, map) = parse(source).unwrap();
        let plain = format_ir_body_in(
            &tree,
            None,
            "  ",
            &policy,
            Default::default(),
            BodyDeclarations {
                call_arity: Some(&|call| match call {
                    CallSpec::Invoke { selector, .. } if selector == calc_func_sign("foo") => {
                        Some(1)
                    }
                    _ => None,
                }),
                ..Default::default()
            },
        )
        .unwrap();
        for text in [plain, format_ir_body(&tree, Some(&map), "  ", &policy)] {
            let fresh = parse(&text)
                .unwrap_or_else(|e| panic!("{source} -> {text}: {e}"))
                .0;
            assert_eq!(
                encode_body(&fresh).unwrap(),
                encode_body(&tree).unwrap(),
                "{source} -> {text}"
            );
        }
    }
}

#[test]
fn injected_parameters_and_constants_are_defined_once_on_replay() {
    use crate::rt::ValueTy;
    let policy = crate::test_address_policy();
    let cases: &[(&[&str], &str)] = &[
        (&[], "return K + 1"),
        (&[], "var x $8 return 2"),
        (&[], "local_alloc(8) return 2"),
        (&["a"], "var x $8 return 2"),
        (&["a"], "local_alloc(8) return 2"),
        (&["a"], "var x $8 var _ir_frame_0 = 4 return a"),
        (&["a"], "return a"),
        (&["a"], "a = 3 return a + K"),
        (&["a", "b"], "var x = a + b return x + K"),
        (&["a", "b", "c"], "b = a return c + b"),
    ];
    for &(names, source) in cases {
        let parse = |s: &str| {
            syntax(s)
                .with_params(
                    names
                        .iter()
                        .map(|&n| (n.to_string(), ValueTy::U8))
                        .collect(),
                    false,
                )
                .with_consts(vec![
                    ("K".into(), crate::ir::push_num(2)),
                    ("_ir_const_0".into(), crate::ir::push_num(5)),
                ])
                .parse(&policy)
        };
        let (tree, map) = parse(source).unwrap();
        for labels in [None, Some(&map)] {
            let text = format_ir_body_in(
                &tree,
                labels,
                "  ",
                &policy,
                Default::default(),
                BodyDeclarations {
                    parameters: Some(names),
                    external_names: &["K", "_ir_const_0"],
                    ..Default::default()
                },
            )
            .unwrap();
            assert!(
                !text.contains("param {") && !text.contains("roll_0()"),
                "{text}"
            );
            assert!(
                !text.contains("const K =") && !text.contains("const _ir_const_0 ="),
                "{text}"
            );
            let (fresh, _) = parse(&text).unwrap_or_else(|e| panic!("{source} -> {text}: {e}"));
            assert_eq!(
                encode_body(&fresh).unwrap(),
                encode_body(&tree).unwrap(),
                "{source} -> {text}"
            );
        }
    }
}

#[test]
fn requested_prelude_removal_rejects_plain_user_assignments() {
    let policy = crate::test_address_policy();
    let (body, map) = syntax("var a = 5 return a").parse(&policy).unwrap();
    for parameters in [&[][..], &["a"][..], &["a", "b"][..]] {
        for labels in [None, Some(&map)] {
            let error = format_ir_body_in(
                &body,
                labels,
                "  ",
                &policy,
                Default::default(),
                BodyDeclarations {
                    parameters: Some(parameters),
                    ..Default::default()
                },
            )
            .unwrap_err();
            assert!(error.to_string().contains("prelude"));
        }
    }
}

#[test]
fn replay_native_assertions_and_requirements_after_source_rewrites_only_once() {
    use super::syntax::AssertMode;
    let policy = crate::test_address_policy();
    for (source, drop_require) in [
        ("const X = 2 require X, true return 0x01", true),
        ("\n\nassert true return 0x09", false),
        ("\n\nassert true require 4, true return 0x09", true),
    ] {
        let (tree, map) = syntax(source)
            .with_assert_mode(AssertMode::TestRoot)
            .with_require_as_assert(drop_require)
            .parse(&policy)
            .unwrap();
        for labels in [None, Some(&map)] {
            let text = format_ir_body(&tree, labels, "  ", &policy);
            let (fresh, _) = syntax(&text)
                .with_assert_mode(AssertMode::Native)
                .with_require_as_assert(false)
                .parse(&policy)
                .unwrap();
            assert_eq!(
                encode_body(&fresh).unwrap(),
                encode_body(&tree).unwrap(),
                "{source} -> {text}"
            );
        }
    }
}

#[test]
fn nested_inline_early_exit_keeps_the_value_block_and_its_result_slot() {
    use super::SpliceFn;
    use crate::rt::ValueTy;
    let policy = crate::test_address_policy();
    let decl = |name: &str, params: &[&str], source: &str| {
        let (tokens, spans) = Tokenizer::new(source.as_bytes(), policy.clone())
            .parse_with_spans()
            .unwrap();
        SpliceFn {
            name: name.into(),
            params: params
                .iter()
                .map(|&x| (x.into(), Some(ValueTy::U8)))
                .collect(),
            ret_ty: Some(ValueTy::U8),
            ret_struct: None,
            param_structs: vec![None; params.len()],
            ret_container: None,
            param_containers: vec![None; params.len()],
            is_inline: true,
            tokens,
            spans,
            file: None,
        }
    };
    for source in [
        "var x=ident(1) var y=2 return x as bytes",
        "return fst(1, fexit(2)) as bytes",
        "return fst(fexit(2), 1) as bytes",
        "return fexit(2) as bytes",
    ] {
        let (tree, map) = syntax(source)
            .with_unit_fns(vec![
                decl("ident", &["q"], "return q"),
                decl("fst", &["a", "b"], "return a"),
                decl("fexit", &["q"], "if q == 2 { return 9 } return q"),
            ])
            .parse(&policy)
            .unwrap();
        for labels in [None, Some(&map)] {
            let text = format_ir_body(&tree, labels, "  ", &policy);
            let (fresh, _) = syntax(&text)
                .parse(&policy)
                .unwrap_or_else(|e| panic!("{source} -> {text}: {e}"));
            assert_eq!(
                encode_body(&fresh).unwrap(),
                encode_body(&tree).unwrap(),
                "{source} -> {text}"
            );
        }
    }
}

#[test]
fn declaration_replay_rejects_a_list_root() {
    let fragment = crate::ir::IRNodeArray::new_list();
    let error = format_ir_body_in(
        &fragment,
        None,
        "  ",
        &crate::test_address_policy(),
        Default::default(),
        BodyDeclarations::default(),
    )
    .unwrap_err();
    assert_eq!(error.to_string(), "expected a function body root");
}
