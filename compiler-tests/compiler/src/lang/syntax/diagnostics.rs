#![cfg(test)]

//! Exercise parser failures at the narrowest public or internal entry point.
//! A frontend diagnostic must come from compilation, never fixture tokenization.
use super::*;
use crate::lang::{
    AsmFormat, Tokenizer, assemble_ircode_as, cast_const_node_same_cluster,
    check_const_value_same_cluster, parse_const_literal,
};

pub(super) fn syntax(body: &str, policy: &chain_policy::ChainPolicy) -> Syntax {
    let tokens = Tokenizer::new(body.as_bytes(), policy.clone())
        .parse()
        .expect("valid tokens");
    Syntax::new(tokens)
}

fn contract(body: &str, policy: &chain_policy::ChainPolicy) -> Rerr {
    crate::fitshc::compile_with_warnings(
        &format!("pragma fitsh 1.0.0\ncontract D {{ {body} }}"),
        policy,
    )
    .map(|_| ())
}

pub(super) fn reject<T>(result: Ret<T>, expected: &str) {
    let message = result
        .err()
        .unwrap_or_else(|| panic!("accepted invalid input, expected {expected}"))
        .to_string();
    assert!(
        message.contains(expected),
        "expected {expected:?}, got {message:?}"
    );
}

#[test]
fn reject_bad_constant_domains_and_suffixes() {
    for (ty, bits) in [
        (ValueTy::U8, 8),
        (ValueTy::U16, 16),
        (ValueTy::U32, 32),
        (ValueTy::U64, 64),
    ] {
        let limit = 1u128 << bits;
        check_const_value_same_cluster(&Value::U128(limit - 1), ty, &crate::test_address_policy())
            .unwrap();
        reject(
            check_const_value_same_cluster(&Value::U128(limit), ty, &crate::test_address_policy()),
            &format!("integer {limit} overflows u{bits}"),
        );
    }
    reject(
        check_const_value_same_cluster(
            &Value::Bool(false),
            ValueTy::U8,
            &crate::test_address_policy(),
        ),
        "outside the same-cluster domain",
    );
    reject(
        cast_const_node_same_cluster(
            crate::ir::push_num(1),
            ValueTy::Compo,
            &crate::test_address_policy(),
        ),
        "is not supported",
    );
    reject(
        parse_const_literal(
            Token::IntegerWithSuffix(1, KwTy::Return),
            None,
            &crate::test_address_policy(),
        ),
        "const literal type suffix invalid",
    );
    reject(
        parse_const_literal(Token::Partition(')'), None, &crate::test_address_policy()),
        "const literal must be integer",
    );
}

#[test]
fn reject_oversized_frames_and_depth() {
    let mut p = syntax("1", &crate::test_address_policy());
    p.mode.parse_depth = MAX_PARSE_DEPTH;
    reject(
        p.parse_item(&crate::test_address_policy()),
        "source nests deeper than the parser depth cap",
    );
    assert_eq!(p.mode.parse_depth, MAX_PARSE_DEPTH);
    let mut p = syntax("", &crate::test_address_policy());
    for i in 0..255 {
        assert_eq!(p.alloc_temp_slot().unwrap(), i);
    }
    reject(
        p.alloc_temp_slot(),
        "slot 255 exceeds limit (max slot index 254)",
    );
    reject(p.reserve_slot(1), "slot 1 already bound");
    reject(
        Syntax::build_param_prelude(0, false),
        "at least one param required",
    );
    let names = (0..256).map(|i| format!("arg{i}")).collect::<Vec<_>>();
    reject(
        syntax(
            &format!("param {{ {} }}", names.join(", ")),
            &crate::test_address_policy(),
        )
        .parse(&crate::test_address_policy()),
        "param index overflow",
    );
    let injected: Vec<_> = names.into_iter().map(|n| (n, ValueTy::U8)).collect();
    let (_, map) = syntax("", &crate::test_address_policy())
        .with_params(injected[..255].to_vec(), false)
        .parse(&crate::test_address_policy())
        .unwrap();
    assert_eq!(map.param_prelude_count(), Some(255));
    assert_eq!(map.param_names().unwrap().len(), 255);
    reject(
        syntax("", &crate::test_address_policy())
            .with_params(injected, false)
            .parse(&crate::test_address_policy()),
        "slot 255 exceeds limit (max slot index 254)",
    );
}

#[test]
fn reject_bad_bindings_and_assignment_kinds() {
    let mut p = syntax("", &crate::test_address_policy());
    p.bind_macro("bound".into(), push_num(0)).unwrap();
    reject(
        p.save_local("bound", push_num(1)),
        "cannot assign to non-slot symbol 'bound'",
    );
    reject(
        p.assign_local("$0", push_num(1), Token::Integer(0)),
        "assign statement format invalid",
    );
    reject(
        p.bind_lib(
            "L".into(),
            0,
            Some(FieldAddress::default()),
            &crate::test_address_policy(),
        ),
        "not a contract address",
    );
    reject(
        p.parse_container_type_args(KwTy::Return),
        "invalid container type head",
    );
    reject(
        syntax("1", &crate::test_address_policy()).parse_container_type_args(KwTy::List),
        "expected '<'",
    );
    reject(
        p.plan_guard(
            push_num(1),
            L1Ty::Scalar(ValueTy::U8),
            GuardSite::Entry,
            AsDecodeStrength::Full,
            DecodeSource::Known,
        ),
        "internal: guard target must be a struct or typed container",
    );
}

#[test]
fn ir_reader_consumes_every_instruction_or_rejects_the_block() {
    use crate::lang::{disassemble_ircode_asm, disassemble_ircode_raw, format_ircode_to_review};
    // parse_ir_block is a sequence. Extra instructions are part of the body.
    let block = [Bytecode::P0 as u8, Bytecode::P1 as u8];
    let mut seek = 0;
    let ir = parse_ir_block(&block, &mut seek).unwrap();
    assert_eq!(ir.subs.len(), 2);
    assert_eq!(seek, block.len());
    disassemble_ircode_asm(&block).unwrap();
    format_ircode_to_review(&block, &crate::test_address_policy()).unwrap();
    let raw = disassemble_ircode_raw(&block).unwrap();
    assert_eq!(assemble_ircode_as(&raw, AsmFormat::Raw).unwrap(), block);
    let truncated = [Bytecode::P0 as u8, Bytecode::PU8 as u8];
    assert!(assemble_ircode_as("P0 PU8", AsmFormat::Raw).is_err());
    assert!(disassemble_ircode_asm(&truncated).is_err());
    assert!(crate::lang::ir_tree_text(&truncated).is_err());
    assert!(
        crate::lang::format_ircode_to_lang(&truncated, None, &crate::test_address_policy())
            .is_err()
    );
    assert!(crate::lang::ircode_to_lang(&truncated, &crate::test_address_policy()).is_err());
    assert!(format_ircode_to_review(&truncated, &crate::test_address_policy()).is_err());
}

#[test]
fn cursor_diagnostics_preserve_source_file_and_position() {
    let (tokens, spans) = Tokenizer::new(b"\n  return 1", crate::test_address_policy())
        .parse_with_spans()
        .unwrap();
    let p = Syntax::new_with_spans_at(tokens, spans, Some("unit.fitsh".into()));
    assert_eq!(p.err_here("invalid").to_string(), "unit.fitsh:2:3: invalid");
    assert_eq!(
        syntax("return 1", &crate::test_address_policy())
            .err_here("invalid")
            .to_string(),
        "invalid"
    );
}

#[test]
fn ir_and_native_signatures_are_total() {
    for i in 0..=u8::MAX {
        if let Ok(op) = Bytecode::try_from_u8(i) {
            let meta = op.metadata();
            assert!(meta.valid);
            assert_eq!(Bytecode::parse_intro(meta.intro), Some(op));
            assert!(matches!(meta.input, 0..=5 | 255), "{op:?}");
        }
        if let Ok(f) = NativeFunc::try_from_u8(i) {
            assert_eq!(NativeFunc::from_name(f.name()), Some((i, f)));
            assert_eq!(NativeFunc::argv_len(i), Some(f.argv_len_of()));
            assert_eq!(NativeFunc::argv_pack(i).unwrap(), f.argv_pack_of());
        }
        if let Ok(c) = NativeCtl::try_from_u8(i) {
            assert_eq!(NativeCtl::from_name(c.name()), Some((i, c)));
            assert_eq!(NativeCtl::argv_len(i), Some(c.argv_len_of()));
        }
    }
    for (name, op) in IrFn::OPCODE_TABLE {
        let (_, inst, _, _, count) = pick_ir_func(&format!("{name:?}")).unwrap();
        assert_eq!(*op, inst);
        assert!(count <= 1, "{name:?}");
    }
}

#[test]
fn reject_unbounded_ir_children() {
    let deep = format!("{}{}", "ir_list { ".repeat(35), "} ".repeat(35));
    reject(
        assemble_ircode_as(&deep, AsmFormat::Asm),
        "IR node over depth",
    );
    let many = format!(
        "ir_list {{ {} }}",
        format!("{} ", Bytecode::P0.metadata().intro).repeat(65536)
    );
    reject(
        assemble_ircode_as(&many, AsmFormat::Asm),
        "too many IR children",
    );
}

#[test]
fn reject_assembler_inputs() {
    for (src, expected) in [
        ("ir_block {} nop", "trailing tokens after ir_block"),
        ("123", "expected instruction, got Some(Integer(123))"),
        ("xx", "bytecode xx not found"),
        ("ir_break", "IRBREAK is only valid inside a while loop body"),
        ("ir_block_expr {}", "empty block expr"),
    ] {
        let result = assemble_ircode_as(src, AsmFormat::Asm);
        reject(result, expected);
    }
}

fn struct_body(body: &str, policy: &chain_policy::ChainPolicy) -> Rerr {
    contract(
        &format!(
            "struct P {{ x: u8, y: bool }}
         struct Q {{ z: u8 }}
         struct V {{ x: u8, b: bytes }}
         struct N {{ p: P }}
         function external f() -> u8 {{ {body} }}"
        ),
        policy,
    )
}

#[test]
fn reject_struct_call_inputs() {
    for (src, expected) in [
        (
            "var p = P { x:1,y:true } return size(p)",
            "'size()' on a struct value: the struct base is closed",
        ),
        (
            "var p = ref P { x:1,y:true } return size(p)",
            "'size()' on a reference-form struct: the struct base is closed",
        ),
        (
            "var p = ref P {x: 1, y: true} return storage_load(p)",
            "'storage_load()' rejects reference-form struct 'ref P': storage only holds scalars",
        ),
    ] {
        reject(struct_body(src, &crate::test_address_policy()), expected);
    }
}

#[test]
fn reject_struct_expr_inputs() {
    for (src, expected) in [
        (
            "return 1 is P",
            "'P' is a struct: `is` does not support struct types",
        ),
        (
            "var p = P { x:1 }",
            "struct 'P' construction needs exactly its 2 declared field(s)",
        ),
        (
            "var p = P { x:true,y:true }",
            "field 'x': 'bool' is outside the same-cluster construction domain",
        ),
        (
            "var p = ref P { x:1 }",
            "struct 'P' construction needs exactly its 2 declared field(s)",
        ),
        (
            "var p = N { p: 1 }",
            "field 'p' of struct 'N': the nested struct value",
        ),
        (
            "var p = ref N { p: 1 }",
            "field 'p': expected value-form struct 'P', got 'u8'",
        ),
        (
            "return P { x:1,y:true } as list",
            "cannot cast value-form struct 'P' to `list`: its backing representation is `bytes`",
        ),
        (
            "V { x:1,b:\"\" }.x = 1",
            "field assignment needs a variable receiver",
        ),
        (
            "var p = P { x:1,y:true } return p[0]",
            "a struct value has no index access: the bytes base is closed",
        ),
        (
            "var p = P { x:1,y:true } return p ++ p",
            "a struct value has no `++` concat: the bytes base is closed",
        ),
        (
            "var p = P { x:1,y:true } return p.z",
            "no field 'z' on struct 'P' (fields: x, y)",
        ),
        (
            "var v = V {x:1,b:\"\"} v.x += 1u16",
            "compound field write must keep the field's exact width:",
        ),
        (
            "var p = P { x:1,y:true } p.y += 1",
            "compound assignment needs a uint field: 'bool' fields have no arithmetic",
        ),
        (
            "var p = P { x:1,y:true } return p as ref Q",
            "cannot decode value-form struct 'P' directly as `ref Q`",
        ),
        (
            "var p = P { x:1,y:true } var q = Q {z:1} var n = N { p:q }",
            "field 'p' of struct 'N': nested struct is 'P' but the value is 'Q'",
        ),
        (
            "var v = V {x:1,b:\"\"} v.b += 1",
            "compound assignment on a variable-length (`bytes`) struct field",
        ),
        (
            "var p = ref P { x:1,y:true } return p[0]",
            "a reference-form struct has no index access: the list base is closed",
        ),
        (
            "var p = ref P { x:1,y:true } return p ++ p",
            "a reference-form struct has no `++` concat: the base is closed",
        ),
        (
            "var p = ref P { x:1,y:true } return p.z",
            "no field 'z' on ref struct 'P' (fields: x, y)",
        ),
        (
            "var v = ref V {x:1,b:\"\"} v.x += 1u16",
            "compound field write must keep the field's exact width: u8 += u16 widens to u16",
        ),
        (
            "var v = ref V {x:1,b:\"\"} v.b += 1",
            "compound assignment needs a uint field: 'bytes' fields have no arithmetic",
        ),
        (
            "var p = ref P { x:1,y:true } return p as Q",
            "cannot freeze 'ref P' directly as 'Q': nominal struct mismatch",
        ),
        (
            "var p = ref P { x:1,y:true } var q = Q {z:1} var n = ref N { p:q }",
            "field 'p': expected value-form struct 'P', got 'Q' (nominal struct identity)",
        ),
        (
            "var p = ref P { 1 : 1 }",
            "expected field name in `ref P` construction, got '1'",
        ),
        (
            "var p = P {x: 1,y:true} var n = ref N {p:p} n.p.x += 1u16",
            "compound field write must keep the field's exact width: u8 += u16 widens to u16",
        ),
        (
            "var p = P {x: 1,y:true} var n = ref N {p:p} n.p.y += 1",
            "compound assignment needs a uint field: 'bool' fields have no arithmetic",
        ),
        (
            "var p = P {x: 1,y:true} var l:list<P> = [p] l[0].x += 1u16",
            "compound field write must keep the field's exact width: u8 += u16 widens to u16",
        ),
        (
            "var p = P {x: 1,y:true} var l:list<P> = [p] l[0].y += 1",
            "compound assignment needs a uint field: 'bool' fields have no arithmetic",
        ),
        (
            "var v = V {x:1,b:\"\"} var l:list<V> = [v] l[0].b += 1",
            "compound assignment on a variable-length (`bytes`) struct field is not a numeric",
        ),
        (
            "var p = P { x: self.f(), y:true }",
            "field 'x': the value's type is not known at compile time",
        ),
        (
            "var p = P { x:1,x:1 }",
            "duplicate field 'x' in struct 'P' construction",
        ),
        (
            "var p = ref P { x:1,x:1 }",
            "duplicate field 'x' in `ref P` construction",
        ),
    ] {
        reject(struct_body(src, &crate::test_address_policy()), expected);
    }
}

#[test]
fn reject_struct_stmt_inputs() {
    reject(
        struct_body("var p = P { x: 1, y: true }", &crate::test_address_policy()),
        "function declares a return type ('u8') but execution falls off the end",
    );
}

#[test]
fn reject_contract_call_inputs() {
    for (src, expected) in [
        (
            "struct P { x: u8 } struct Q { z: u8 } function external g(a:P) -> u8 {return 1} function external f() -> u8 {return self.g(1)}",
            "call argument 1 expects 'P', got 'u8'",
        ),
        (
            "struct P { x: u8 } struct Q { z: u8 } function external g(a:ref P) -> u8 {return 1} function external f() -> u8 {return self.g(1)}",
            "call argument 1 expects 'ref P', got 'u8'",
        ),
        (
            "struct P { x: u8 } struct Q { z: u8 } function external g(a:ref P) -> u8 {return 1} function external f() -> u8 {return self.g(ref Q {z:1})}",
            "call argument 1 expects 'ref P', got 'ref Q'",
        ),
        (
            "function external f() -> u8 {return 1} function external g() -> bool {codecall self.f()}",
            "codecall target format invalid",
        ),
    ] {
        let result = contract(src, &crate::test_address_policy());
        reject(result, expected);
    }
}

#[test]
fn reject_contract_splice_inputs() {
    for (src, expected) in [
        (
            "function inline g() -> u8 { return var a = 1 } function external f() -> u8 {return g()}",
            "return arguments must be expressions with return values",
        ),
        (
            "function inline g() -> u8 { end return 1 } function external f() -> u8 {return g()}",
            "unreachable code after 'end' in spliced function body",
        ),
        (
            "function inline g() -> u8 { var a = 1 } function external f() -> u8 {return g()}",
            "block expression must return a value",
        ),
        (
            "function inline g() -> u8 {  } function external f() -> u8 {return g()}",
            "block expression cannot be empty",
        ),
        (
            "function inline g() -> u8 { return 1 2 } function external f() -> u8 {return g()}",
            "unreachable code after 'return' in spliced function body",
        ),
    ] {
        let result = contract(src, &crate::test_address_policy());
        reject(result, expected);
    }
}

#[test]
fn reject_contract_stmt_inputs() {
    for (src, expected) in [
        (
            "function inline g() -> u8 { if true { return var a = 1 } return 0 } function external f() -> u8 {return g()}",
            "return arguments must be expressions with return values",
        ),
        (
            "function inline g() -> u8 { return if true {return var a = 1} else {1} } function external f() -> u8 {return g()}",
            "return arguments must be expressions with return values",
        ),
        (
            "function inline g() -> u8 { if true {end} return 1 } function external f() -> u8 {return g()}",
            "'end' inside a nested block of a spliced (unit-function) body is not supported:",
        ),
    ] {
        let result = contract(src, &crate::test_address_policy());
        reject(result, expected);
    }
}

#[test]
fn reject_syntax_call_inputs() {
    for (src, expected) in [
        ("lib A = 1 A()", "cannot call 'A': it is a library binding"),
        (
            "bind a = 1 a()",
            "cannot call 'a': it is a `bind` value, not a function",
        ),
        (
            "return block_height(1)",
            "action function 'block_height' argv length must 0 but got 1",
        ),
        (
            "return sha3()",
            "native func 'sha3' requires 1 argument(s) but got 0",
        ),
        ("return call 1", "call effect format invalid"),
        ("return $unknown()", "'$unknown' looks like a macro call"),
        (
            "return context_address(1)",
            "native env 'context_address' takes no arguments but got 1",
        ),
        (
            "return div_exact()",
            "fin func call argv length must 2 but got 0",
        ),
    ] {
        let result =
            syntax(src, &crate::test_address_policy()).parse(&crate::test_address_policy());
        reject(result, expected);
    }
}

#[test]
fn reject_syntax_container_inputs() {
    for (src, expected) in [
        ("var a:", "expected type annotation after ':'"),
        (
            "var a: ref 1",
            "expected a declared struct name after `ref`, got '1'",
        ),
        (
            "var a: list<u8>>",
            "unexpected '>>' closing `list<T>`: nested containers are forbidden",
        ),
        (
            "var a: list<u8,u8>",
            "`list<T>` takes exactly one element type argument",
        ),
        (
            "var a: list<u8",
            "expected '>' to close `list<T>`, got end of input",
        ),
        (
            "var a: list<",
            "unexpected end of input: expected container element type inside `list<T>`",
        ),
        (
            "var a: list<ref P>",
            "`ref P` cannot be used as a container element type in `list<T>`",
        ),
        (
            "var a: list<P>",
            "unknown container element type 'P' in `list<T>`",
        ),
        (
            "var a: list<1>",
            "expected container element type in `list<T>`, got '1'",
        ),
        (
            "var a: list<u8> = map {}",
            "`var a: list<u8>`: expects `list<u8>`, got a `map` literal",
        ),
        (
            "var a: list<u8> = [1u8] a[0] += 1u16",
            "compound assignment on `list<u8>` widens `u8` with `u16` to `u16`",
        ),
        (
            "var a: list<u8> = [1u8] a[0] += true",
            "compound assignment on `list<u8>` requires a known uint RHS, got `bool`",
        ),
        (
            "var a: list<u8> = [1u8] return values(a)",
            "`values()` requires a `map`, got `list<u8>`",
        ),
        (
            "var a: map<u8, u8> = map {} return item_concat(a,a)",
            "`item_concat()` requires a `list`, got `map<u8, u8>`",
        ),
    ] {
        let result =
            syntax(src, &crate::test_address_policy()).parse(&crate::test_address_policy());
        reject(result, expected);
    }
}

#[test]
fn reject_syntax_context_inputs() {
    for (src, expected) in [
        ("return foo!()", "not found: foo"),
        ("return", "does not match next syntax node"),
        (
            "var return = 0",
            "expected var name but got the reserved keyword 'return'",
        ),
        (
            "var a: u8 = true",
            "`var a: u8` requires an exact type match: expected 'u8', got 'bool'",
        ),
        (
            "var a: bool = true a += 1",
            "compound assignment `a += ..` needs a uint target: 'a' is pinned as 'bool'",
        ),
        ("var x = 1 bind x = 2", "symbol 'x' already bound"),
        ("lib A = 0 lib A = 1", "lib 'A' already bound"),
        ("lib A = 1 lib B = 1", "lib index 1 binding already exists"),
        ("return map { ]", "map format invalid"),
        ("return map {", "map format invalid"),
        ("return map {1:", "map format invalid"),
        (
            "return if true {1} else {}",
            "block expression cannot be empty",
        ),
        (
            "return if true {1} else {var a = 1}",
            "block expression must return a value",
        ),
        ("if true 1", "block format invalid"),
        ("return [1}", "list literal format invalid"),
        ("if true {", "block format invalid"),
    ] {
        let result =
            syntax(src, &crate::test_address_policy()).parse(&crate::test_address_policy());
        reject(result, expected);
    }
}

#[test]
fn reject_syntax_cursor_inputs() {
    for (src, expected) in [
        ("param [a]", "param format invalid"),
        ("param 1", "param format invalid"),
        ("return map{1 2}", "map format invalid"),
    ] {
        let result =
            syntax(src, &crate::test_address_policy()).parse(&crate::test_address_policy());
        reject(result, expected);
    }
}

#[test]
fn reject_syntax_expr_inputs() {
    for (src, expected) in [
        ("return ]", "unsupported token ']'"),
        ("return if true { }", "if expression must have else branch"),
        ("const A = 1 A = 2", "assign statement format invalid"),
        ("return 1 << 128", "integer literal expression exceeds u128"),
        ("return 2 ** 128", "integer literal expression exceeds u128"),
        ("return 65536u16", "integer 65536 overflows u16"),
        ("return 4294967296u32", "integer 4294967296 overflows u32"),
        (
            "return 18446744073709551616u64",
            "integer 18446744073709551616 overflows u64",
        ),
        ("return 256 as u8", "integer 256 overflows u8"),
        (
            "return 1 as ref 1",
            "expected a declared struct name after `as ref`, got '1'",
        ),
        (
            "return 1 as ref P",
            "`as ref P`: 'P' is not a declared struct in scope",
        ),
        ("return 1 as z", "<as> expression format invalid"),
        (
            "return 1 is list<u8>",
            "`is` does not support parameterized container type 'list'<...>",
        ),
        (
            "return 1 is ref P",
            "`is` does not support reference-form struct type 'ref P'",
        ),
        ("return 1 is z", "<is> expression format invalid"),
        ("return 1 is 1", "<is> expression format invalid"),
        (
            "return ref map {}",
            "`ref` is exclusive to struct types: 'map' is already a container type",
        ),
        (
            "return ref Z {}",
            "'Z' is not a declared struct in scope: `ref Z { .. }`",
        ),
        ("return Z { x: 1 }", "'Z' is not a declared struct"),
        ("return 1 as list", "<as> expression format invalid"),
        ("return (", "does not match next syntax node"),
    ] {
        let result =
            syntax(src, &crate::test_address_policy()).parse(&crate::test_address_policy());
        reject(result, expected);
    }
}

#[test]
fn reject_syntax_stmt_inputs() {
    for (src, expected) in [
        (
            "return var a = 1",
            "return arguments must be expressions with return values",
        ),
        (
            "return break",
            "break statement cannot be used as expression",
        ),
        (
            "return continue",
            "continue statement cannot be used as expression",
        ),
        ("break", "break can only be used inside while loop"),
        ("continue", "continue can only be used inside while loop"),
        ("param {}", "at least one param required"),
        ("param {1}", "param format invalid"),
        (
            "var a: u8",
            "annotated `var` declaration 'a: u8' must have an initializer",
        ),
        ("var a b", "var statement format invalid"),
        (
            "var a = var b = 1",
            "var initializer must be expressions with return values",
        ),
        ("const A: xx = 1", "const statement type invalid"),
        ("lib A = true", "lib statement format invalid"),
        ("lib A = 256", "lib statement link index overflow"),
        ("lib A = 1: 0", "lib statement format invalid"),
        (
            "assert var a = 1",
            "assert arguments must be expressions with return values",
        ),
        (
            "require var a = 1, true",
            "require error value must be an expression with a return value",
        ),
        (
            "require 1, var a = 1",
            "require condition must be an expression with a return value",
        ),
        ("bytecode { 256 }", "bytecode format invalid"),
        ("log 1", "log argv number invalid"),
        (
            "throw var a = 1",
            "throw arguments must be expressions with return values",
        ),
    ] {
        let result =
            syntax(src, &crate::test_address_policy()).parse(&crate::test_address_policy());
        reject(result, expected);
    }
}

#[test]
fn reject_value_struct_leaving_as_reference() {
    let schema = std::rc::Rc::new(StructSchema {
        name: "P".into(),
        fields: vec![],
        layout: StructLayout::Fixed {
            size: 0,
            leaves: vec![],
        },
        nested: vec![],
    });
    let mut p = syntax("", &crate::test_address_policy());
    p.structs.ret_l1 = Some(L1Ty::RefStruct(schema.clone()));
    let value = draft::boxed(draft::Convert::new(push_num(0), L1Ty::Struct(schema)));
    reject(
        p.apply_fn_exit_guard(value),
        "cannot decode value-form struct 'P' directly as `ref P`",
    );
}

#[test]
fn reject_unresolved_splice_argument_schemas() {
    let template = SpliceFn {
        name: "g".into(),
        params: vec![("n".into(), None)],
        ret_ty: None,
        ret_struct: None,
        param_structs: vec![],
        ret_container: None,
        param_containers: vec![],
        is_inline: true,
        tokens: vec![],
        spans: vec![],
        file: None,
    };
    let mut unit = template.clone();
    unit.param_structs
        .push(Some(StructRefShape::Value("Missing".into())));
    reject(
        syntax("g(1)", &crate::test_address_policy())
            .with_unit_fns(vec![unit])
            .parse(&crate::test_address_policy()),
        "references unknown struct 'Missing'",
    );
    let mut unit = template;
    unit.param_containers
        .push(Some(ContainerTypeShape::List(ContainerElemShape::Struct(
            "Missing".into(),
        ))));
    reject(
        syntax("g(1)", &crate::test_address_policy())
            .with_unit_fns(vec![unit])
            .parse(&crate::test_address_policy()),
        "references unknown struct in",
    );
}
