use super::*;

/// NTCTL intent_new in contract context: returns a Handle carrying
/// IntentId(1) and stores the intent under the contract owner.
#[test]
fn intent_new_returns_handle_in_contract_context() {
    let body = Arc::new(vec![0x22u8, 0x03, b'a', b'b', b'c', 0x09, 0x15, 0xee]);
    verify::verify_bytecodes(&body).unwrap();
    let mut host = mk_host(StdArc::new(FakeBridge::new(vec![])));
    host.addr = contract_addr();
    let rv = run_contract_function(&mut host, body, None).unwrap();
    let Value::Handle(handle) = &rv else {
        panic!("intent_new must return a Handle, got {rv:?}");
    };
    let intent_id = handle
        .downcast_ref::<vmwire::rt::IntentId>()
        .expect("IntentId payload");
    assert_eq!(intent_id.0, 1, "old intent ids start at 1");
    let owner = ContractAddress::from_addr(contract_addr(), &crate::test_address_policy()).unwrap();
    assert_eq!(
        host.runtime.volatile.intents.kind(&owner, 1).unwrap(),
        Value::Bytes(b"abc".to_vec())
    );
}

/// Pushes + checked arithmetic + RET: u8 + u8 stays u8.
#[test]
fn push_arith_ret() {
    let codes = [0x25u8, 0x26, 0xb0, 0xee]; // P1 P2 ADD RET
    verify::verify_bytecodes(&codes).unwrap();
    let mut host = mk_host(StdArc::new(FakeBridge::new(vec![])));
    let out = run_body(&mut host, arc(&codes), None, EffectMode::Edit).unwrap();
    assert_eq!(out, Value::U8(3));
}

/// Overflow faults; mixing widths widens to the wider operand.
#[test]
fn arith_width_rules() {
    // u8 255 + u8 2 faults.
    let codes = [0x20u8, 0xff, 0x26, 0xb0, 0xee];
    verify::verify_bytecodes(&codes).unwrap();
    let mut host = mk_host(StdArc::new(FakeBridge::new(vec![])));
    let e = run_body(&mut host, arc(&codes), None, EffectMode::Edit).unwrap_err();
    assert_eq!(e.0, ItrErrCode::Arithmetic);
    assert!(
        e.1.contains("arithmetic add check failed with U8(255) and U8(2)"),
        "overflow diagnostic must retain both checked operands: {e:?}"
    );

    // u8 255 + u16 2 -> u16 257 (cast_same_uint_width2 widening).
    let codes = [0x20u8, 0xff, 0x21, 0x00, 0x02, 0xb0, 0xee];
    verify::verify_bytecodes(&codes).unwrap();
    let mut host = mk_host(StdArc::new(FakeBridge::new(vec![])));
    let out = run_body(&mut host, arc(&codes), None, EffectMode::Edit).unwrap();
    assert_eq!(out, Value::U16(257));
}

#[test]
fn inc_dec_overflow_diagnostics_keep_operands() {
    use Bytecode::*;

    let run = |op: Bytecode, start: u8, amount: u8| {
        let codes = [PBUF as u8, 1, start, CU8 as u8, op as u8, amount, RET as u8];
        verify::verify_bytecodes(&codes).unwrap();
        let mut host = mk_host(StdArc::new(FakeBridge::new(vec![])));
        run_body(&mut host, arc(&codes), None, EffectMode::Edit).unwrap_err()
    };

    let overflow = run(INC, u8::MAX, 1);
    assert_eq!(overflow.0, ItrErrCode::Arithmetic);
    assert!(
        overflow.1.contains("checked_add failed for 255 and 1"),
        "{overflow:?}"
    );

    let underflow = run(DEC, 0, 1);
    assert_eq!(underflow.0, ItrErrCode::Arithmetic);
    assert!(
        underflow.1.contains("checked_sub failed for 0 and 1"),
        "{underflow:?}"
    );
}

/// Quad FIN bytecodes consume arguments in source order even though the VM
/// removes them from the operand stack in reverse order.
#[test]
fn quad_fin_dispatch_preserves_source_argument_order() {
    use Bytecode::*;

    let run_quad = |opcode: Bytecode, spec: u8, args: [u64; 4]| {
        let mut codes = Vec::new();
        for value in args {
            codes.extend_from_slice(&[PBUF as u8, 8]);
            codes.extend_from_slice(&value.to_be_bytes());
            codes.push(CU64 as u8);
        }
        codes.extend_from_slice(&[opcode as u8, spec, RET as u8]);
        verify::verify_bytecodes(&codes).unwrap();
        let mut host = mk_host(StdArc::new(FakeBridge::new(vec![])));
        run_body(&mut host, arc(&codes), None, EffectMode::Edit)
    };

    // lerp_exact(10, 30, 1, 2) = 20. Reversing the middle and last
    // operands would underflow instead of returning this value.
    let out = run_quad(FIN4, 20, [10, 30, 1, 2]).unwrap();
    assert_eq!(out, Value::U64(20));

    // The FINP4 comparison also depends on source order: 2*3 <= 4*1 is
    // false, while reversing the operands would compare 2*1 <= 3*4.
    let out = run_quad(FINP4, 1, [2, 3, 4, 1]).unwrap();
    assert_eq!(out, Value::Bool(false));

    // Fault details preserve the original argument order too.
    let err = run_quad(FIN4, 0, [10, 4, 5, 8]).unwrap_err();
    assert!(
        err.1.contains("U64(10), U64(4), U64(5) and U64(8)"),
        "{err:?}"
    );
}

#[test]
fn shifts_preserve_left_width_and_check_the_whole_count() {
    use Bytecode::*;
    let shift = |x, op: Bytecode, count: u128| {
        let mut code = vec![PBUF as u8, 16];
        code.extend(count.to_be_bytes());
        code.extend([CU128 as u8, op as u8, RET as u8]);
        verify::verify_bytecodes(&code).unwrap();
        let mut host = mk_host(StdArc::new(FakeBridge::new(vec![])));
        run_body(&mut host, arc(&code), Some(x), EffectMode::Edit)
    };
    for (x, expected) in [
        (Value::U8(129), Value::U8(2)),
        (Value::U16(0x8001), Value::U16(2)),
        (Value::U32(0x8000_0001), Value::U32(2)),
        (Value::U64(u64::MAX), Value::U64(u64::MAX - 1)),
        (Value::U128(u128::MAX), Value::U128(u128::MAX - 1)),
    ] {
        let width = u128::from(x.ty().uint_bits().unwrap());
        assert_eq!(shift(x.clone(), BSHL, 1).unwrap(), expected);
        let top = shift(x.clone(), BSHR, width - 1).unwrap();
        assert_eq!(top.ty(), x.ty());
        assert_eq!(top.extract_u128().unwrap(), 1);
        for op in [BSHL, BSHR] {
            assert_eq!(shift(x.clone(), op, 0).unwrap(), x.clone());
            for count in [width, (1u128 << 100) + 1] {
                let err = shift(x.clone(), op, count).unwrap_err();
                assert_eq!(err.0, ItrErrCode::Arithmetic);
            }
        }
    }
}

/// MULADD exactness: (x*y)+z with a 256-bit product that must fit u128.
#[test]
fn muladd_and_divup() {
    // P3 P3 P0 MULADD RET -> 9 + 0 = 9
    let codes = [0x27u8, 0x27, 0x24, 0xc2, 0xee];
    verify::verify_bytecodes(&codes).unwrap();
    let mut host = mk_host(StdArc::new(FakeBridge::new(vec![])));
    let out = run_body(&mut host, arc(&codes), None, EffectMode::Edit).unwrap();
    assert_eq!(out, Value::U8(9));

    // P3 P2 DIVUP RET -> ceil(3/2) = 2
    let codes = [0x27u8, 0x26, 0xc4, 0xee];
    verify::verify_bytecodes(&codes).unwrap();
    let mut host = mk_host(StdArc::new(FakeBridge::new(vec![])));
    let out = run_body(&mut host, arc(&codes), None, EffectMode::Edit).unwrap();
    assert_eq!(out, Value::U8(2));
}

/// MULDIV precision beyond u128: (u64::MAX * u64::MAX) / 3 floor in
/// u256, plus the full-width square (2^128-1)^2 = (2^128-2, 1).
#[test]
fn muldiv_u256_precision() {
    // u64::MAX^2 fits u128 (< 2^128), so hi must be 0.
    let full = u64::MAX as u128 * u64::MAX as u128;
    let (hi, lo) = mul_wide_u128(u64::MAX as u128, u64::MAX as u128);
    assert_eq!(hi, 0, "product fits the low word");
    assert_eq!(lo, full);
    let (q, r) = div_u256_by_u128_to_u128(hi, lo, 3).unwrap();
    assert_eq!(full / 3, q);
    assert_eq!(full % 3, r);
    // Full-width case pins the 256-bit decomposition exactly:
    // (2^128-1)^2 = 2^256 - 2^129 + 1 = (2^128-2) << 128 | 1.
    let (hi, lo) = mul_wide_u128(u128::MAX, u128::MAX);
    assert_eq!(hi, u128::MAX - 1);
    assert_eq!(lo, 1);
    let (q, r) = div_u256_by_u128_to_u128(hi, lo, u128::MAX).unwrap();
    assert_eq!(q, u128::MAX, "(n-1)^2 / (n-1) = n-1 with n = 2^128");
    assert_eq!(r, 0);
}

/// Storage through bytecode: SNEW / SLOAD / SDEL with the exact 0xCD
/// slot layout; the values land in the real state layer.
#[test]
fn storage_roundtrip_through_bytecode() {
    let codes = [
        0x22u8, 0x01, b'k', // PBUF "k" (key)
        0x25, 0x33, // P1 CU64 -> U64(1) (value)
        0x25, // P1 (period)
        0x9d, // SNEW
        0x22, 0x01, b'k', // PBUF "k"
        0x99, // SLOAD
        0xee, // RET
    ];
    verify::verify_bytecodes(&codes).unwrap();
    let mut host = mk_host(StdArc::new(FakeBridge::new(vec![])));
    let out = run_body(&mut host, arc(&codes), None, EffectMode::Edit).unwrap();
    assert_eq!(out, Value::U64(1));

    // The slot is in the ledger layer with the tagged key layout.
    let sk = crate::state::VMState::skey(
        &contract_addr(),
        &Value::Bytes(b"k".to_vec()),
        128,
        &crate::test_address_policy(),
    )
    .unwrap();
    let raw = host
        .ctx
        .layer()
        .get(&crate::state::state_key(crate::state::KEY_CONTRACT_KV, &sk))
        .unwrap();
    assert!(raw.is_some(), "slot persisted");
}

/// Status SGET/SPUT through bytecode.
#[test]
fn status_through_bytecode() {
    let codes = [
        0x22u8, 0x01, b's', // key
        0x25, // P1
        0x96, // SPUT
        0x22, 0x01, b's', // key
        0x97, // SGET
        0xee, // RET
    ];
    verify::verify_bytecodes(&codes).unwrap();
    let mut host = mk_host(StdArc::new(FakeBridge::new(vec![])));
    let out = run_body(&mut host, arc(&codes), None, EffectMode::Edit).unwrap();
    assert_eq!(out, Value::U8(1));
}

/// Memory map semantics: MONCE rejects a second put; MGET reads back.
#[test]
fn memory_once_and_get() {
    let codes = [
        0x22u8, 0x01, b'k', 0x25, 0x74, // key P1 MONCE
        0x22, 0x01, b'k', 0x73, 0xee, // key MGET RET
    ];
    verify::verify_bytecodes(&codes).unwrap();
    let mut host = mk_host(StdArc::new(FakeBridge::new(vec![])));
    let out = run_body(&mut host, arc(&codes), None, EffectMode::Edit).unwrap();
    assert_eq!(out, Value::U8(1));

    let codes2 = [
        0x22u8, 0x01, b'k', 0x25, 0x74, 0x22, 0x01, b'k', 0x25, 0x74, 0xee,
    ];
    verify::verify_bytecodes(&codes2).unwrap();
    let mut host = mk_host(StdArc::new(FakeBridge::new(vec![])));
    let e = run_body(&mut host, arc(&codes2), None, EffectMode::Edit).unwrap_err();
    assert_eq!(e.0, ItrErrCode::MemoryKeyExists);
}

/// Branches: BRSL taken/not-taken paths through a tiny two-arm shape.
#[test]
fn branch_shapes() {
    // P1 P1 GE BRSL +3 ; P3 RET ; P4 RET
    // Offsets count from AFTER the params: pc_after = 6, so +2 -> PNIL.
    let codes = [
        0x25u8, 0x25, 0xa7, // P1 P1 GE -> true
        0xe5, 0x00, 0x02, // BRSL +2
        0x27, 0xee, // not taken: P3 RET
        0x28, 0xee, // taken: PNIL RET
    ];
    verify::verify_bytecodes(&codes).unwrap();
    let mut host = mk_host(StdArc::new(FakeBridge::new(vec![])));
    let out = run_body(&mut host, arc(&codes), None, EffectMode::Edit).unwrap();
    assert_eq!(out, Value::Nil);

    // Not-taken: P0 P1 GT BRSL +2 ; PU8 5 RET ; PNIL RET
    // (offsets count from AFTER the params: target = 5 + t)
    let codes = [
        0x24u8, 0x25, 0xa5, // P0 P1 GT -> false
        0xe5, 0x00, 0x02, // BRSL +2 (not taken)
        0x20, 0x05, // PU8 5
        0xee, // RET -> U8(5)
        0x28, 0xee, // taken path: PNIL RET
    ];
    verify::verify_bytecodes(&codes).unwrap();
    let mut host = mk_host(StdArc::new(FakeBridge::new(vec![])));
    let out = run_body(&mut host, arc(&codes), None, EffectMode::Edit).unwrap();
    assert_eq!(out, Value::U8(5));
}

/// END terminates with the zero-return face and no residual stack use.
#[test]
fn end_terminal() {
    let codes = [0x25u8, 0xef]; // P1 END
    verify::verify_bytecodes(&codes).unwrap();
    let mut host = mk_host(StdArc::new(FakeBridge::new(vec![])));
    let out = run_body(&mut host, arc(&codes), None, EffectMode::Edit).unwrap();
    assert_eq!(out, Value::Nil, "END settles the Nil face");
}

/// Every catalog opcode must reach its instruction family. A single-byte
/// body deliberately lacks operands, so normal stack or decode faults are
/// expected. Only reserved bytes and IR nodes should report InstInvalid.
#[test]
fn instruction_dispatch_matches_the_wire_catalog() {
    let mut host = mk_host(StdArc::new(FakeBridge::new(vec![])));
    for byte in u8::MIN..=u8::MAX {
        let result = run_body(&mut host, arc(&[byte]), None, EffectMode::Edit);
        let invalid = matches!(result, Err(ItrErr(ItrErrCode::InstInvalid, _)));
        let executable = Bytecode::try_from_u8(byte).is_ok_and(|op| !op.is_ir_node());
        assert_eq!(
            invalid, !executable,
            "unexpected dispatch for opcode {byte:#04x}"
        );
    }
}

/// DUP leaves two references to one container. Compare them through the
/// full interpreter, including bytecode validation and step gas settlement.
#[test]
fn duplicated_containers_compare_by_identity_without_blocking() {
    use Bytecode::{DUP, EQ, NEQ, NEWLIST, NEWMAP, RET};

    // Limit the wait in case a comparison tries to lock the same container twice.
    let (done, completed) = std::sync::mpsc::channel();
    let worker = std::thread::spawn(move || {
        for create in [NEWLIST, NEWMAP] {
            for (comparison, expected) in [(EQ, true), (NEQ, false)] {
                let bytes = [create as u8, DUP as u8, comparison as u8, RET as u8];
                verify::verify_bytecodes(&bytes).unwrap();
                let mut host = mk_host(StdArc::new(FakeBridge::new(vec![])));
                let out = run_body(&mut host, arc(&bytes), None, EffectMode::Edit).unwrap();
                assert_eq!(out, Value::Bool(expected));
            }
        }
        done.send(()).unwrap();
    });
    completed
        .recv_timeout(std::time::Duration::from_secs(5))
        .expect("DUP followed by EQ or NEQ did not finish");
    worker.join().unwrap();
}

/// XLG/XOP local in-place marks end-to-end. XOP `+=` folds the stack
/// top into local 0 (result stays in the LOCAL); XLG `==` compares the
/// local with the stack top and overwrites the STACK TOP with the
/// boolean.
#[test]
fn xop_xlg_local_marks_program() {
    let bridge = FakeBridge::new(vec![]);
    // XOP: ALLOC 1, PU8 10, PUT 0, PU8 5, XOP Add(local 0) mark 0x00,
    // GET 0, RET -> U8(15).
    let xop_body = vec![
        0x7fu8, 0x01, 0x20, 0x0a, 0x7c, 0x00, 0x20, 0x05, 0x7a, 0x00, 0x7b, 0x00, 0xee,
    ];
    verify::verify_bytecodes(&xop_body).unwrap();
    let rv = entry(
        &mut fresh(),
        &bridge,
        &mut Runtime::new(&SpaceCap::new(0), crate::test_address_policy()),
    )
    .run_raw(Arc::new(xop_body), None, EffectMode::Edit)
    .unwrap();
    assert_eq!(rv, Value::U8(15), "local 0 after XOP +=");

    // XLG: ALLOC 1, PU8 7, PUT 0, PU8 7, XLG Eq(local 0) mark
    // (2<<5)|0 = 0x40, RET -> Bool(true) (the stack top is replaced by
    // the comparison).
    let xlg_body = vec![
        0x7fu8, 0x01, 0x20, 0x07, 0x7c, 0x00, 0x20, 0x07, 0x79, 0x40, 0xee,
    ];
    verify::verify_bytecodes(&xlg_body).unwrap();
    let rv = entry(
        &mut fresh(),
        &bridge,
        &mut Runtime::new(&SpaceCap::new(0), crate::test_address_policy()),
    )
    .run_raw(Arc::new(xlg_body), None, EffectMode::Edit)
    .unwrap();
    assert_eq!(rv, Value::Bool(true), "XLG Eq result on the stack top");

    // XLG Ne on unequal locals: mark (3<<5)|0 = 0x60 -> Bool(true).
    let xlg_ne = vec![
        0x7fu8, 0x01, 0x20, 0x07, 0x7c, 0x00, 0x20, 0x08, 0x79, 0x60, 0xee,
    ];
    verify::verify_bytecodes(&xlg_ne).unwrap();
    let rv = entry(
        &mut fresh(),
        &bridge,
        &mut Runtime::new(&SpaceCap::new(0), crate::test_address_policy()),
    )
    .run_raw(Arc::new(xlg_ne), None, EffectMode::Edit)
    .unwrap();
    assert_eq!(rv, Value::Bool(true), "XLG Ne on 7 vs 8");

    // XOP on a never-stored local faults OutOfStack (the old missing
    // local face).
    let dangling = vec![0x20u8, 0x05, 0x7a, 0x00, 0xee];
    verify::verify_bytecodes(&dangling).unwrap();
    let e = entry(
        &mut fresh(),
        &bridge,
        &mut Runtime::new(&SpaceCap::new(0), crate::test_address_policy()),
    )
    .run_raw(Arc::new(dangling), None, EffectMode::Edit)
    .unwrap_err();
    assert_eq!(e.0, ItrErrCode::OutOfStack, "XOP on empty locals: {:?}", e);
}

#[test]
fn duplicated_handle_tuple_compares_by_identity() {
    use Bytecode::*;
    for (comparison, expected) in [
        (vec![EQ as u8], true),
        (vec![NEQ as u8], false),
        (vec![PUT as u8, 0, XLG as u8, 0x40], true),
        (vec![PUT as u8, 0, XLG as u8, 0x60], false),
    ] {
        // Create an intent handle and duplicate the tuple containing it.
        let mut code = vec![ALLOC as u8, 1, PBUF as u8, 1, b'a', NTCTL as u8, 0x15];
        code.extend([P1 as u8, PACKTUPLE as u8, DUP as u8]);
        code.extend(comparison);
        code.push(RET as u8);
        verify::verify_bytecodes(&code).unwrap();
        let mut host = mk_host(StdArc::new(FakeBridge::new(vec![])));
        host.addr = contract_addr();
        let result = run_contract_function(&mut host, Arc::new(code), None).unwrap();
        assert_eq!(result, Value::Bool(expected));
    }
}
