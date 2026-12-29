use super::*;
fn rejects<T>(res: Ret<T>, fragment: &str) {
    let err = res.err().expect("invalid input accepted").to_string();
    assert!(err.contains(fragment), "expected {fragment:?}, got {err:?}");
}

#[test]
fn malformed_bytecode_lengths() {
    for (op, tail, expected) in [
        (PBUF, &[][..], "truncated PBUF length"),
        (PBUF, &[2, 0], "truncated PBUF payload"),
        (PBUFL, &[0], "truncated PBUFL length"),
        (PBUFL, &[0, 2, 1], "truncated PBUFL payload"),
        (PU16, &[0], "params at"),
    ] {
        let mut bytes = vec![op as u8];
        bytes.extend(tail);
        rejects(decode_bytecode(&bytes), expected);
        rejects(disassemble_bytecode_raw(&bytes), expected);
    }
    // No metadata-invalid variant survives conversion to Bytecode.
    for b in 0..=255u8 {
        match Bytecode::try_from_u8(b) {
            Ok(op) => assert!(op.metadata().valid, "{op:?}"),
            Err(_) => rejects(decode_bytecode(&[b]), "is invalid"),
        }
    }
}

#[test]
fn malformed_assembly_and_indent() {
    rejects(
        assemble_bytecode_raw("nonesuch"),
        "bytecode nonesuch not found",
    );
    rejects(assemble_bytecode_raw("256"), "integer 256 exceeds 255");
    rejects(assemble_bytecode_raw("{"), "raw assembler unexpected token");
    rejects(
        check_top_level_bytecode_indent("A\nB"),
        "form-2 instructions",
    );
    rejects(indent_rows("\tA"), "tab indent");
    rejects(apply_indent_levels(&[(1, 0, "A")], 2), "indent under base");
    rejects(check_asm_indent(" A"), "indent must be 2 spaces");
    rejects(lex_asm("0x123"), "odd-length hex literal");
    rejects(
        assemble_bytecode_asm(".again:\n  end\n.again:\n  nop"),
        "duplicate label .again",
    );
}

#[test]
fn malformed_braces_and_call_targets() {
    for (s, msg) in [
        ("", "expected '{'"),
        ("x", "expected '{'"),
        ("{", "unclosed '{'"),
    ] {
        rejects(
            TokCursor::new(s, &lex_asm(s).unwrap()).brace_inner_src(),
            msg,
        );
    }
    rejects(TokCursor::new("", &[]).expect_lbrace(), "expected '{', got");
    rejects(TokCursor::new("", &[]).expect_rbrace(), "expected '}', got");
    for (s, msg) in [
        ("write", "unknown call effect write"),
        ("0", "expected call effect"),
        ("edit 1", "expected call target"),
        ("edit ext", "expected '(' after ext"),
        ("edit ext(256)", "lib index 256 exceeds 255"),
        ("edit ext()", "expected lib index"),
        ("edit ext(1", "expected ')' after lib index"),
        ("edit foreign", "unknown call target foreign"),
    ] {
        rejects(
            parse_generic_call_body(&mut TokCursor::new(s, &lex_asm(s).unwrap())),
            msg,
        );
    }
}

#[test]
fn malformed_jumps_and_push_buffers() {
    rejects(encode_jump_imm(JMPS, 0, 129), "i8 offset");
    rejects(encode_jump_imm(JMPSL, 0, 32770), "i16 offset");
    rejects(encode_jump_imm(JMPL, 0, 65536), "exceeds u16");
    rejects(encode_jump_imm(PU8, 0, 0), "not a jump opcode");
    rejects(
        parse_asm_operands(&mut TokCursor::new("", &[]), JMPS),
        "expected jump dest",
    );
    for (op, n, msg) in [
        (PBUF, 256, "push_buf payload 256"),
        (PBUFL, 65536, "push_buf_long payload too long"),
    ] {
        let src = format!("0x{}", "01".repeat(n));
        rejects(
            parse_asm_operands(&mut TokCursor::new(&src, &lex_asm(&src).unwrap()), op),
            msg,
        );
    }
}

#[test]
fn invalid_numeric_and_symbol_operands() {
    let mut end = TokCursor::new("", &[]);
    rejects(parse_u8_operand(&mut end), "expected integer 0-255");
    rejects(parse_u16_operand(&mut end), "expected integer 0-65535");
    rejects(parse_usize_operand(&mut end), "expected integer dest");
    rejects(parse_hex_operand(&mut end), "expected 0x hex bytes");
    rejects(parse_op_symbol(&mut end), "expected operator symbol");
    rejects(lxop_from_symbol("?"), "unknown local_operand symbol");
    rejects(lxlg_from_symbol("?"), "unknown local_logic symbol");
    rejects(
        parse_act_id(&mut end, Bytecode::ACTION),
        "expected action name or id",
    );
    rejects(
        parse_native_id(&mut end, |_| None),
        "expected native name or id",
    );
    macro_rules! cursor {
        ($s:literal) => {
            &mut TokCursor::new($s, &lex_asm($s).unwrap())
        };
    }
    rejects(parse_selector(cursor!("0xab")), "selector must be");
    rejects(
        parse_u16_operand(cursor!("65536")),
        "integer 65536 exceeds 65535",
    );
    rejects(
        parse_usize_operand(cursor!("18446744073709551616")),
        "exceeds usize",
    );
    rejects(
        parse_act_id(cursor!("256"), Bytecode::ACTION),
        "action id 256 exceeds 255",
    );
    rejects(
        parse_native_id(cursor!("256"), |_| None),
        "native id 256 exceeds 255",
    );
    rejects(
        parse_native_id(cursor!("none"), |_| None),
        "unknown native name none",
    );
}

#[test]
fn invalid_symbols_and_source_maps() {
    rejects(KwTy::build("nothing_here"), "unsupported keyword");
    rejects(OpTy::build("???"), "unsupported operator");
    rejects(OpTy::from_bytecode(PBUF), "cannot find OpTy");
    let mut map = SourceMap::default();
    map.register_lib(2, "A".into(), None).unwrap();
    rejects(
        map.register_lib(2, "B".into(), None),
        "lib index 2 already in source map",
    );
    rejects(
        SourceMap::from_json(
            r#"{"funcs":[{"sig":"01","name":"x"}]}"#,
            &crate::test_address_policy(),
        ),
        "function signature length invalid",
    );
    rejects(
        SourceMap::from_json(r#"{"nope":[]}"#, &crate::test_address_policy()),
        "json field nope is unknown",
    );
}

#[test]
fn jumps_use_literal_ir_operands_and_resolvable_assembly_destinations() {
    for op in [JMPS, BRS, JMPSL, BRSL, BRSLN, JMPL, BRL] {
        let width = op.metadata().param as usize;
        if is_burnable_jump(op) {
            let bytes = [op as u8, 0xfe, 0xff];
            for len in 1..bytes.len() {
                assert!(decode_bytecode(&bytes[..len]).is_err());
            }
            assert_eq!(decode_bytecode(&bytes).unwrap()[0].imm, [0xfe, 0xff]);
        }
        let (source, expected) = if width == 1 {
            ("254", vec![254])
        } else {
            ("65279", vec![254, 255])
        };
        let tokens = lex_asm(source).unwrap();
        let mut cur = TokCursor::new(source, &tokens);
        assert_eq!(parse_ir_operands(&mut cur, op).unwrap(), expected);
        assert!(cur.is_empty());

        let tokens = lex_asm(".target").unwrap();
        let cursor = || TokCursor::new(".target", &tokens);
        assert!(parse_ir_operands(&mut cursor(), op).is_err());
        let (imm, jump) = parse_asm_operands(&mut cursor(), op).unwrap();
        assert_eq!(imm, vec![0; width]);
        assert!(matches!(jump, Some(JumpArg::Label(name)) if name == "target"));

        let text = format!("  {} .target\n.target:\n  end", op.metadata().intro);
        let bytes = assemble_bytecode_asm(&text).unwrap();
        assert_eq!(jump_dest_of(op, 1, &bytes[1..1 + width]), Some(1 + width));
    }
}

#[test]
fn generic_call_assembly_round_trips_invoke_fields() {
    for effect in [EffectMode::Edit, EffectMode::View, EffectMode::Pure] {
        for target in [
            CallTarget::This,
            CallTarget::Self_,
            CallTarget::Upper,
            CallTarget::Super,
            CallTarget::Ext(255),
            CallTarget::Use(0),
        ] {
            let body = encode_call_body(target, effect, [0x01, 0x23, 0xab, 0xcd]);
            let source = print_generic_call(&body).unwrap();
            let tokens = lex_asm(&source).unwrap();
            let mut cur = TokCursor::new(&source, &tokens);
            let (imm, jump) = parse_asm_operands(&mut cur, CALL).unwrap();
            assert_eq!(imm, body);
            assert!(jump.is_none() && cur.is_empty());
        }
    }
}

#[test]
fn raw_empty_buffers_retain_prefixes_and_nested_indents_return_to_base() {
    let bytes = [PBUF as u8, 0, PBUFL as u8, 0, 0];
    let raw = disassemble_bytecode_raw(&bytes).unwrap();
    assert_eq!(assemble_bytecode_raw(&raw).unwrap(), bytes);
    check_asm_indent_from_min("  a\n    b\n      c\n  d\n    e\n  f").unwrap();
}
