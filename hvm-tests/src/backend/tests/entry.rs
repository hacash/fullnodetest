use super::*;

/// IRNode frame entry: the typed raw path compiles lazily on frame
/// prepare, verifies the generated runtime bytecode, charges the old
/// IR-format fee (`ceil(raw_ir_len / 20)`) against the meter before
/// the first instruction, and reuses the compiled cache on repeat.
#[test]
fn irnode_frame_entry_charges_ir_format_gas() {
    let ctx = &mut TestContext::new(crate::test_address_policy());
    let bridge: StdArc<FakeBridge> = StdArc::new(FakeBridge::new(vec![]));
    // Raw IR: PU8(0), END -> compiled [PU8 0, POP, END].
    let raw: Arc<Vec<u8>> = arc(&[0x20u8, 0x00, 0xef]);
    let compiled: Arc<Vec<u8>> = arc(&[0x20u8, 0x00, 0x42, 0xef]);

    ctx.gas = base::context::GasMeter::new(10_000);
    let before_bc = ctx.gas().used();
    let (ledger, gas) = ctx.split();
    let mut runtime = Runtime::new(&SpaceCap::new(0), crate::test_address_policy());
    let mut entry_bc = VmEntry::fixture(
        ledger,
        gas,
        bridge.as_ref(),
        &mut runtime,
        crate::rt::EntryKind::Main,
    );
    entry_bc.main_call_raw(compiled).unwrap();
    let bc_gas = ctx.gas().used() - before_bc;

    ctx.gas = base::context::GasMeter::new(10_000);
    let before_ir = ctx.gas().used();
    let (ledger, gas) = ctx.split();
    let mut runtime = Runtime::new(&SpaceCap::new(0), crate::test_address_policy());
    let mut entry_ir = VmEntry::fixture(
        ledger,
        gas,
        bridge.as_ref(),
        &mut runtime,
        crate::rt::EntryKind::Main,
    );
    entry_ir
        .main_call_raw_typed(CodeType::IRNode, raw.clone())
        .unwrap();
    let ir_gas = ctx.gas().used() - before_ir;
    assert_eq!(
        ir_gas - bc_gas,
        GasExtra::default().ir_format_bytes(raw.len()),
        "IR format fee is charged at frame entry"
    );

    // Malformed IR raw body fails at frame prepare (CodeOverflow).
    ctx.gas = base::context::GasMeter::new(10_000);
    let (ledger, gas) = ctx.split();
    let mut runtime = Runtime::new(&SpaceCap::new(0), crate::test_address_policy());
    let mut entry_bad = VmEntry::fixture(
        ledger,
        gas,
        bridge.as_ref(),
        &mut runtime,
        crate::rt::EntryKind::Main,
    );
    let e = entry_bad
        .main_call_raw_typed(CodeType::IRNode, arc(&[0x7cu8]))
        .unwrap_err();
    assert_eq!(e.0, ItrErrCode::CodeOverflow);
}

/// P2SH script path accepts IRNode conf, compiles/verifies at admission
/// and charges the IR-format fee at frame entry for the raw length.
#[test]
fn p2sh_script_irnode_compiles_and_charges_format_gas() {
    let ctx = &mut TestContext::new(crate::test_address_policy());
    let bridge: StdArc<FakeBridge> = StdArc::new(FakeBridge::new(vec![]));
    let raw_ir = vec![0x20u8, 0x00, 0xef];
    let compiled = vec![0x20u8, 0x00, 0x42, 0xef];
    let ir_stuff = crate::rt::CodeStuff {
        conf: field::Uint1::from(1u8),
        data: field::BytesW2::from(raw_ir.clone()).unwrap(),
    };
    let bc_stuff = crate::rt::CodeStuff {
        conf: field::Uint1::from(0u8),
        data: field::BytesW2::from(compiled).unwrap(),
    };

    ctx.gas = base::context::GasMeter::new(10_000);
    let before_bc = ctx.gas().used();
    let rv = {
        let (ledger, gas) = ctx.split();
        let mut runtime = Runtime::new(&SpaceCap::new(0), crate::test_address_policy());
        let mut e = VmEntry::fixture(
            ledger,
            gas,
            bridge.as_ref(),
            &mut runtime,
            crate::rt::EntryKind::Main,
        );
        e.p2sh_script(&bc_stuff, None).unwrap()
    };
    assert_eq!(rv, Value::Nil);
    let bc_gas = ctx.gas().used() - before_bc;

    ctx.gas = base::context::GasMeter::new(10_000);
    let before_ir = ctx.gas().used();
    let rv = {
        let (ledger, gas) = ctx.split();
        let mut runtime = Runtime::new(&SpaceCap::new(0), crate::test_address_policy());
        let mut e = VmEntry::fixture(
            ledger,
            gas,
            bridge.as_ref(),
            &mut runtime,
            crate::rt::EntryKind::Main,
        );
        e.p2sh_script(&ir_stuff, None).unwrap()
    };
    assert_eq!(rv, Value::Nil);
    let ir_gas = ctx.gas().used() - before_ir;
    assert_eq!(
        ir_gas - bc_gas,
        GasExtra::default().ir_format_bytes(raw_ir.len())
    );

    // Reserved conf bits still reject through CodeConf::parse.
    let bad = crate::rt::CodeStuff {
        conf: field::Uint1::from(0x09u8),
        data: field::BytesW2::from(vec![0xef]).unwrap(),
    };
    ctx.gas = base::context::GasMeter::new(10_000);
    let (ledger, gas) = ctx.split();
    let mut runtime = Runtime::new(&SpaceCap::new(0), crate::test_address_policy());
    let mut e = VmEntry::fixture(
        ledger,
        gas,
        bridge.as_ref(),
        &mut runtime,
        crate::rt::EntryKind::Main,
    );
    let err = e.p2sh_script(&bad, None).unwrap_err();
    assert_eq!(err.0, ItrErrCode::CodeTypeError);
}

/// The old entry gas order: the body runs first; the base is charged at
/// ENTRY END on both faces. A body error keeps its classification when
/// the base still fits; a REVERT dying on the base charge upgrades to
/// the settle fault (old `merge_xret_failure`).
#[test]
fn entry_base_gas_charges_at_entry_end() {
    let ctx = &mut TestContext::new(crate::test_address_policy());
    let bridge: StdArc<FakeBridge> = StdArc::new(FakeBridge::new(vec![]));

    // Body: P1 CU64 RET (charges the opcode tiers only).
    let body: Arc<Vec<u8>> = arc(&[0x25u8, 0x33, 0xee]);
    verify::verify_bytecodes(&body).unwrap();

    // Enough gas for body + base: Ok, and the base is part of the total.
    ctx.gas = base::context::GasMeter::new(10_000);
    let gas_before = ctx.gas().used();
    let (ledger, gas) = ctx.split();
    let mut runtime = Runtime::new(&SpaceCap::new(0), crate::test_address_policy());
    let mut entry = VmEntry::fixture(
        ledger,
        gas,
        bridge.as_ref(),
        &mut runtime,
        crate::rt::EntryKind::Main,
    );
    let rv = entry.run_raw(body.clone(), None, EffectMode::Edit).unwrap();
    assert_eq!(rv, Value::U64(1));
    let ok_total = ctx.gas().used() - gas_before;
    assert!(ok_total > 2, "the entry base rides the total: {}", ok_total);

    // Only the body's gas: the body succeeds but the base charge dies at
    // entry end -> the entry is OutOfGas (old settle face).
    let ctx2 = &mut TestContext::new(crate::test_address_policy());
    ctx2.gas = base::context::GasMeter::new(ok_total - 1);
    let (ledger, gas) = ctx2.split();
    let mut runtime = Runtime::new(&SpaceCap::new(0), crate::test_address_policy());
    let mut entry2 = VmEntry::fixture(
        ledger,
        gas,
        bridge.as_ref(),
        &mut runtime,
        crate::rt::EntryKind::Main,
    );
    let e = entry2.run_raw(body, None, EffectMode::Edit).unwrap_err();
    assert_eq!(e.0, ItrErrCode::OutOfGas, "base at entry end: {}", e.1);
}

/// In-machine hook reentry (old `drive_transfer_inner`): a contract
/// ACTION whose bridge hooks return a PermitHAC item runs the sender's
/// `PermitHAC` function in-machine; a non-zero hook return REVERTS the
/// entry with the old `call {}.{:?} return error {}` message; a zero
/// return lets the entry finish.
#[test]
fn in_machine_permit_hook_runs_and_gates() {
    use crate::rt::{CodeStuff, ContractSto};
    use field::{BytesW2, Fixed1, Fixed2, Uint1};

    let caddr = |n: u8| -> ContractAddress {
        ContractAddress::from_addr(crate::testutil::contract(n), &crate::test_address_policy())
            .unwrap()
    };

    // PermitHAC (sign byte 55) body: REQ false -> the hook faults.
    // `P0 REQ` needs an error value first: PU8 9 (error), P0 (cond), REQ.
    let permit_reject: Arc<Vec<u8>> = arc(&[0x20u8, 9, 0x24, 0xea, 0xee]);
    verify::verify_bytecodes(&permit_reject).unwrap();
    // Accept twin: PTRUE RET (returns true -> zero-return policy treats
    // Bool(true) as NON-zero -> the entry reverts with "code 1"; the
    // accepting hook returns Bool(false)/Nil instead).
    let permit_accept: Arc<Vec<u8>> = arc(&[0x2bu8, 0xee]); // PFALSE RET
    verify::verify_bytecodes(&permit_accept).unwrap();

    fn permit_sto(body: &[u8]) -> ContractSto {
        let mut sto = ContractSto::default();
        let a = crate::rt::ContractAbstCall {
            sign: Fixed1::from([AbstCall::PermitHAC.as_u8()]),
            mark: Fixed2::default(),
            fncnf: Fixed1::default(),
            code_stuff: CodeStuff {
                conf: Uint1::from(0u8),
                data: BytesW2::from(body.to_vec()).unwrap(),
            },
        };
        sto.abstcalls.push(a).unwrap();
        sto
    }

    let from_addr = caddr(0xA1);
    let ctx = &mut TestContext::new(crate::test_address_policy());
    let bridge: StdArc<FakeBridge> = StdArc::new(FakeBridge::new(vec![(
        1u8,
        Reply::Transfer(crate::testutil::transfer_asset(
            0xA1,
            0xB2,
            base::action::TransferAsset::Hac(field::Amount::zhu(5)),
        )),
    )]));
    {
        let sto = permit_sto(&permit_reject);
        let mut vs = crate::state::VMState::wrap(ctx.layer());
        vs.contract_set_sync_edition(&from_addr, &sto);
    }

    // The ACTION body: P1 ACTVIEW id 1 -> hooks fire after the bridge
    // return; the Permit hook reverts the whole entry.
    let act_body: Arc<Vec<u8>> = arc(&[0x25u8, 0x06, 0x01, 0xee]);
    verify::verify_bytecodes(&act_body).unwrap();
    let (ledger, gas) = ctx.split();
    let mut runtime = Runtime::new(&SpaceCap::new(0), crate::test_address_policy());
    let mut entry = VmEntry::fixture(
        ledger,
        gas,
        bridge.as_ref(),
        &mut runtime,
        crate::rt::EntryKind::Abst,
    );
    entry.context_override_for_test(from_addr.to_addr());
    let e = entry
        .run_raw(act_body.clone(), None, EffectMode::Edit)
        .unwrap_err();
    // A require fault INSIDE the hook maps to ActCallError (old
    // `map_native_action_code` non-revert arm).
    assert_eq!(e.0, ItrErrCode::ActCallError, "hook fault: {}", e.1);
    assert!(e.1.contains("require failed"), "old text: {}", e.1);

    // A resolved transfer can fail after the bridge has returned successfully.
    // Preserve its full wire kind and inner trap alongside the outer error.
    let cap = SpaceCap::new(0);
    let mut runtime = Runtime::new(&cap, crate::test_address_policy());
    runtime.diag = Some(Box::default());
    let (ledger, gas) = ctx.split();
    let gst = GasExtra::default();
    let table = GasTable::new(0);
    let mut tx = VmEntry::transaction(
        ledger,
        gas,
        bridge.as_ref(),
        &cap,
        &gst,
        &table,
        &mut runtime,
        &crate::backend::builtin_drive,
    );
    let error = tx.main_call_raw(act_body.clone()).unwrap_err();
    assert_eq!(error.0, ItrErrCode::ActCallError);
    let observation = runtime.diag.as_mut().unwrap().exit.take().unwrap();
    let host = observation.host.unwrap();
    assert_eq!(host.kind, u16::from_be_bytes([Bytecode::ACTVIEW as u8, 1]));
    assert_eq!(host.code, ItrErrCode::UserAbort.sys_code());
    assert_eq!(host.origin, vmwire::rt::VM_OTHER);
    assert!(!host.revert);
    let trap = observation.trap.unwrap();
    assert_eq!(trap.kind, crate::diag::TrapKind::Require);
    assert_eq!(trap.value, Some(Value::U8(9)));
    assert_eq!(trap.depth, 1);
    assert_eq!(observation.code, ItrErrCode::ActCallError.sys_code());
    assert_eq!(observation.chain.len(), 2);
    assert_eq!(observation.chain[0].code, ItrErrCode::UserAbort.sys_code());
    assert_eq!(observation.chain[1].code, observation.code);

    // The zero-return rejection face: a hook that RETURNS a non-zero
    // integer faults with the old `{label} return error {detail}` text.
    let permit_nonzero: Arc<Vec<u8>> = arc(&[0x25u8, 0x30, 0xee]); // P1 CU8 RET = 1
    verify::verify_bytecodes(&permit_nonzero).unwrap();
    let ctx2 = &mut TestContext::new(crate::test_address_policy());
    {
        let sto = permit_sto(&permit_nonzero);
        let mut vs = crate::state::VMState::wrap(ctx2.layer());
        vs.contract_set_sync_edition(&from_addr, &sto);
    }
    let bridge2: StdArc<FakeBridge> = StdArc::new(FakeBridge::new(vec![(
        1u8,
        Reply::Transfer(crate::testutil::transfer_asset(
            0xA1,
            0xB2,
            base::action::TransferAsset::Hac(field::Amount::zhu(5)),
        )),
    )]));
    let (ledger, gas) = ctx2.split();
    let mut runtime = Runtime::new(&SpaceCap::new(0), crate::test_address_policy());
    let mut entry2 = VmEntry::fixture(
        ledger,
        gas,
        bridge2.as_ref(),
        &mut runtime,
        crate::rt::EntryKind::Abst,
    );
    entry2.context_override_for_test(from_addr.to_addr());
    let e = entry2
        .run_raw(act_body.clone(), None, EffectMode::Edit)
        .unwrap_err();
    assert_eq!(e.0, ItrErrCode::ActCallError, "hook rejection: {}", e.1);
    assert!(
        e.1.contains("PermitHAC return error code 1"),
        "old label shape: {}",
        e.1
    );

    // The accepting twin: Bool(false) is a zero return -> the entry ok.
    let ctx3 = &mut TestContext::new(crate::test_address_policy());
    {
        let sto = permit_sto(&permit_accept);
        let mut vs = crate::state::VMState::wrap(ctx3.layer());
        vs.contract_set_sync_edition(&from_addr, &sto);
    }
    let bridge3: StdArc<FakeBridge> = StdArc::new(FakeBridge::new(vec![(
        1u8,
        Reply::Transfer(crate::testutil::transfer_asset(
            0xA1,
            0xB2,
            base::action::TransferAsset::Hac(field::Amount::zhu(5)),
        )),
    )]));
    let (ledger, gas) = ctx3.split();
    let mut runtime = Runtime::new(&SpaceCap::new(0), crate::test_address_policy());
    let mut entry3 = VmEntry::fixture(
        ledger,
        gas,
        bridge3.as_ref(),
        &mut runtime,
        crate::rt::EntryKind::Abst,
    );
    entry3.context_override_for_test(from_addr.to_addr());
    let rv = entry3
        .run_raw(act_body.clone(), None, EffectMode::Edit)
        .unwrap();
    assert_eq!(
        rv,
        Value::U64(0),
        "hook accepted (the bridge ret rides the stack)"
    );
}

#[test]
fn irleave_crosses_loop_and_preserves_the_callers_operand() {
    // return 1 + { while 1 { if 1 { leave 2, 42 } else { break } }; 9 }
    let ir = arc(&[
        0xee, 0xb0, 0x25, 0xf3, 0, 2, 0xf6, 0x25, 0xf2, 0, 1, 0xf4, 0x25, 0xf2, 0, 1, 0xf9, 2,
        0x20, 42, 0xf7, 0x20, 9,
    ]);
    let ctx = &mut TestContext::new(crate::test_address_policy());
    let bridge = FakeBridge::new(vec![]);
    ctx.gas = base::context::GasMeter::new(10_000);
    let (ledger, gas) = ctx.split();
    let mut runtime = Runtime::new(&SpaceCap::new(0), crate::test_address_policy());
    let mut e = VmEntry::fixture(
        ledger,
        gas,
        &bridge,
        &mut runtime,
        crate::rt::EntryKind::Main,
    );
    let result = e
        .run_typed(CodeType::IRNode, ir, None, vmwire::rt::EffectMode::Edit)
        .unwrap();
    assert_eq!(result, Value::U8(43));
}

#[test]
fn irleave_can_bypass_the_last_end_of_an_if_arm() {
    // param { a b } if a { if b { ir_leave(1) } end } else { end } return 1
    let body = arc(&[
        0x7f, 2, 0x69, 0x44, 0x24, 0xf4, 0x80, 0xf2, 0, 2, 0xf4, 0x81, 0xf2, 0, 1, 0xf9, 1, 0xfe,
        0xef, 0xf2, 0, 1, 0xef, 0xee, 0x25,
    ]);
    for a in [false, true] {
        for b in [false, true] {
            let mut host = mk_host(StdArc::new(FakeBridge::new(vec![])));
            let pair = vmwire::rt::TupleItem::new(vec![Value::Bool(a), Value::Bool(b)]).unwrap();
            let result = host
                .entry()
                .run_typed(
                    CodeType::IRNode,
                    body.clone(),
                    Some(Value::Tuple(pair)),
                    EffectMode::Edit,
                )
                .unwrap();
            let expected = if a && b { Value::U8(1) } else { Value::Nil };
            assert_eq!(result, expected, "a={a}, b={b}");
        }
    }
}
