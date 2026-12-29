use super::*;

fn reject<T>(result: Ret<T>, message: &str) {
    let error = result.err().expect("invalid call accepted").to_string();
    assert!(error.contains(message), "{message}: {error}");
}

#[test]
fn call_selector_and_body_boundaries() {
    assert_eq!(
        Syntax::parse_fixed_body_token::<4>(&Token::Bytes(vec![1, 2, 3, 4]), "body").unwrap(),
        [1, 2, 3, 4]
    );
    reject(
        Syntax::parse_fixed_body_token::<4>(&Token::Bytes(vec![0; 5]), "body"),
        "body must be 4 bytes",
    );
    let bad = Token::Bytes(vec![0; 3]);
    let wide = Token::Integer(u32::MAX as u128 + 1);
    reject(
        Syntax::parse_raw_selector_token(&bad),
        "signature bytes must be exactly 4 bytes",
    );
    reject(
        Syntax::parse_raw_selector_token(&wide),
        "signature must be function name",
    );
    reject(
        Syntax::parse_fixed_body_token::<4>(&bad, "body"),
        "body must be 4 bytes",
    );
    reject(
        Syntax::parse_fixed_body_token::<4>(&wide, "body"),
        "body must be 4-byte literal",
    );
    assert_eq!(
        Syntax::parse_raw_selector_token(&Token::Integer(u32::MAX.into())).unwrap(),
        [255; 4]
    );
    let mut p = Syntax::new(vec![]);
    reject(
        p.parse_named_selector("deadbeef", CheckTarget::Skip),
        "ambiguous selector",
    );
    reject(p.link_lib("missing"), "no lib binding 'missing'");
    reject(
        Syntax::parse_lib_index_token(&bad),
        "call index must be an integer",
    );
    reject(
        Syntax::parse_lib_index_token(&Token::Integer(256)),
        "call index overflow",
    );
    assert_eq!(
        Syntax::parse_lib_index_token(&Token::Integer(255)).unwrap(),
        255
    );
}

#[test]
fn call_target_syntax_preserves_context() {
    let bad = Token::Bytes(vec![]);
    let mut p = Syntax::new(vec![]);
    reject(Syntax::parse_call_effect_token(&bad, "effect"), "effect");
    reject(p.parse_call_target_head(bad.clone(), "head"), "head");
    reject(
        p.parse_codecall_target_selector(bad.clone(), "code target"),
        "code target",
    );
    reject(
        p.parse_shortcut_lib_selector(bad.clone(), "lib target"),
        "lib target",
    );
    let mut p = Syntax::new(vec![Token::Integer(0)]);
    reject(
        p.parse_identifier_receiver_call_spec("super".into(), KwTy::Colon),
        "call expression after identifier format invalid",
    );
    let mut p = Syntax::new(vec![
        Token::Partition('('),
        Token::Integer(0),
        Token::Partition(')'),
        bad,
    ]);
    reject(
        p.parse_ext_receiver_call_spec("bad separator"),
        "bad separator",
    );
    let mut p = Syntax::new(vec![Token::Integer(1)]);
    reject(
        p.parse_short_local_call_spec(Bytecode::P1, "local", "selector", |_| {
            panic!("bad index passed")
        }),
        "local must use 0::selector",
    );
}

#[test]
fn ir_call_rejects_unrepresentable_instruction_shapes() {
    reject(build_log_irnode(Bytecode::P0, vec![]), "log opcode invalid");
    for (pms, args) in [(0, 6), (1, 2), (2, 2), (3, 0)] {
        let argv = (0..pms + args).map(|_| push_num(1)).collect();
        reject(
            build_ir_func(Bytecode::P1, pms, args, 1, argv, &mut Default::default()),
            &format!("cannot match ir call type: params({pms}), args({args})"),
        );
    }
    for arg in [push_inst(Bytecode::PTRUE), push_num(256)] {
        reject(
            build_ir_func(Bytecode::PU8, 1, 0, 1, vec![arg], &mut Default::default()),
            "must be an immediate u8 literal",
        );
    }
    assert!(
        build_ir_func(
            Bytecode::PU8,
            1,
            0,
            1,
            vec![push_num(255)],
            &mut Default::default()
        )
        .is_ok()
    );
}
#[test]
fn reject_ir_allocation_overflow() {
    let mut p = Syntax::new(Vec::new());
    reject(
        p.track_special_ir_func(
            Bytecode::ALLOC,
            &[push_num(256)],
            &crate::test_address_policy(),
        ),
        "ir func call param error",
    );
}

#[test]
fn reject_incompatible_call_headers() {
    let mut p = Syntax::new(vec![]);
    let schema = std::rc::Rc::new(StructSchema {
        name: "P".into(),
        fields: vec![],
        layout: StructLayout::Fixed {
            size: 0,
            leaves: vec![],
        },
        nested: vec![],
    });
    let mut fp = struct_layout_fingerprint(&schema);
    fp[3] ^= 0xff;
    reject(
        p.check_same_cluster_param(
            1,
            &L1Ty::RefStruct(schema),
            &HeaderParamTy::RefStruct {
                name: "P".into(),
                fingerprint: Some(fp),
            },
        ),
        "different layout fingerprint",
    );
    reject(
        p.check_same_cluster_param(
            1,
            &L1Ty::Scalar(ValueTy::U8),
            &HeaderParamTy::Container(ContainerTypeShape::List(ContainerElemShape::Scalar(
                ValueTy::U8,
            ))),
        ),
        "container types require exact match",
    );
    p.bind_lib("L".into(), 1, None, &crate::test_address_policy())
        .unwrap();
    let mut table = HeaderSigTable::default();
    table.funcs.insert(
        [1; 4],
        FnShapeEntry {
            name: "f".into(),
            shape: FnParamShape::Zero,
            param_tys: vec![],
            ret_ty: Some(HeaderParamTy::Scalar(ValueTy::Bool)),
        },
    );
    p.injected
        .header_checks
        .lib_tables
        .insert("L".into(), table);
    p.structs.ret_l1 = Some(L1Ty::Scalar(ValueTy::U8));
    reject(
        p.check_codecall_return_compat(&CallSpec::Splice {
            lib: 1,
            selector: [1; 4],
        }),
        "codecall target 'f' return type is incompatible",
    );
}
