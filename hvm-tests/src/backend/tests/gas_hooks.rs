use super::gas::*;
use super::*;

fn permit_sto(body: &[u8]) -> ContractSto {
    use crate::rt::CodeStuff;
    use field::{BytesW2, Fixed1, Fixed2, Uint1};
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

fn permit_bridge() -> FakeBridge {
    FakeBridge::new(vec![(
        1u8,
        Reply::Transfer(crate::testutil::transfer_asset(
            0xA1,
            0xB2,
            base::action::TransferAsset::Hac(field::Amount::zhu(5)),
        )),
    )])
}

#[test]
fn hook_reentry_uses_abst_base_and_merges_settle_fault() {
    let from_addr = ContractAddress::from_addr(
        crate::testutil::contract(0xA1),
        &crate::test_address_policy(),
    )
    .unwrap();
    let action_body = [0x25u8, 0x00, 0x01, 0xef]; // P1 ACTION id1 END
    verify::verify_bytecodes(&action_body).unwrap();

    // Accepting hook: main body 50 + main base 48 + hook body 2 +
    // abst base 80 = 180 compute; ACTION body act_bytes(1)=1 resource
    // plus the first contract load (new_contract_load 32 +
    // contract_bytes(raw_size 1) = 33).
    let ctx = &mut fresh_ctx(1_000_000);
    {
        let sto = permit_sto(&[0x2bu8, 0xee]); // PFALSE RET
        let mut vs = VMState::wrap(ctx.layer());
        vs.contract_set_sync_edition(&from_addr, &sto);
    }
    let bridge = permit_bridge();
    let rv = run_code(
        ctx,
        &bridge,
        SpaceCap::new(0),
        GasExtra::default(),
        &action_body,
        EffectMode::Edit,
        None,
    )
    .unwrap();
    assert_eq!(rv, Value::Nil);
    assert_eq!(ctx.runtime.warm.gas.compute, 180, "main 98 + hook 82");
    assert_eq!(
        ctx.runtime.warm.gas.resource, 34,
        "act_bytes 1 + contract load 33"
    );
    assert_eq!(ctx.runtime.warm.gas.storage, 0);

    // Reverting hook (returns true) + main entry base dying on the
    // meter: settle fault primary, revert secondary (old merge_upgrade).
    let ctx2 = &mut fresh_ctx(180);
    ctx2.runtime.diag = Some(Box::default());
    {
        let sto = permit_sto(&[0x24u8, 0xa8, 0xee]); // P0 NOT RET -> true
        let mut vs = VMState::wrap(ctx2.layer());
        vs.contract_set_sync_edition(&from_addr, &sto);
    }
    let bridge2 = permit_bridge();
    let e = run_code(
        ctx2,
        &bridge2,
        SpaceCap::new(0),
        GasExtra::default(),
        &action_body,
        EffectMode::Edit,
        None,
    )
    .unwrap_err();
    assert_eq!(e.0, ItrErrCode::OutOfGas, "{}", e.1);
    assert!(e.1.contains("gas has run out"), "{}", e.1);
    assert!(e.1.contains("ActCallRevert"), "{}", e.1);
    assert!(e.1.contains("PermitHAC return error code 1"), "{}", e.1);
    assert!(e.1.contains("secondary:"), "{}", e.1);
    assert_eq!(ctx2.runtime.warm.gas.compute, 133);
    assert_eq!(ctx2.runtime.warm.gas.resource, 34);
    assert_eq!(ctx2.gas.used(), 167);
    let obs = ctx2.runtime.diag.as_mut().unwrap().exit.take().unwrap();
    assert_eq!(obs.code, ItrErrCode::OutOfGas.sys_code());
    assert_eq!(obs.chain.len(), 1);
    assert_eq!(obs.chain[0].entry, EntryKind::Main);
    assert!(obs.host.is_none() && obs.trap.is_none() && obs.returned.is_none());
}

#[test]
fn a_hook_return_boundary_error_remains_the_innermost_cause() {
    let owner = ContractAddress::from_addr(
        crate::testutil::contract(0xA1),
        &crate::test_address_policy(),
    )
    .unwrap();
    let ctx = &mut fresh_ctx(1_000_000);
    ctx.runtime.diag = Some(Box::default());
    // A function may return an intent handle to another function. The
    // transaction entry boundary rejects it after settling the hook's gas.
    let sto = permit_sto(&[0x22, 3, b'a', b'b', b'c', 0x09, 0x15, 0xee]);
    VMState::wrap(ctx.layer()).contract_set_sync_edition(&owner, &sto);
    let err = run_code(
        ctx,
        &permit_bridge(),
        SpaceCap::new(0),
        GasExtra::default(),
        &[0x25, 0x00, 0x01, 0xef],
        EffectMode::Edit,
        None,
    )
    .unwrap_err();
    assert_eq!(err.0, ItrErrCode::ActCallError);
    let obs = ctx.runtime.diag.as_mut().unwrap().exit.take().unwrap();
    let cause = ItrErrCode::CastBeFnRetvFail.sys_code();
    assert_eq!(obs.host.unwrap().code, cause);
    assert_eq!(obs.chain.len(), 2);
    assert_eq!(obs.chain[0].entry, EntryKind::Abst);
    assert_eq!(obs.chain[0].code, cause);
    assert_eq!(obs.chain[1].code, ItrErrCode::ActCallError.sys_code());
    assert!(obs.returned.is_none() && obs.trap.is_none());
}

#[test]
fn action_step_settlement_supersedes_the_inner_hook_trap() {
    let from_addr = ContractAddress::from_addr(
        crate::testutil::contract(0xA1),
        &crate::test_address_policy(),
    )
    .unwrap();
    // The hook can afford its own base charge. The outer ACTION step cannot.
    let ctx = &mut fresh_ctx(150);
    ctx.runtime.diag = Some(Box::default());
    let sto = permit_sto(&[0x20, 9, 0x24, 0xea, 0xee]); // PU8 9, P0, REQ, RET
    VMState::wrap(ctx.layer()).contract_set_sync_edition(&from_addr, &sto);
    let error = run_code(
        ctx,
        &permit_bridge(),
        SpaceCap::new(0),
        GasExtra::default(),
        &[0x25, 0x00, 0x01, 0xef],
        EffectMode::Edit,
        None,
    )
    .unwrap_err();
    assert_eq!(error.0, ItrErrCode::OutOfGas);
    assert!(ctx.gas.used() > 110);
    let obs = ctx.runtime.diag.as_mut().unwrap().exit.take().unwrap();
    assert_eq!(obs.code, ItrErrCode::OutOfGas.sys_code());
    assert_eq!(obs.chain.len(), 1);
    assert_eq!(obs.chain[0].entry, EntryKind::Main);
    assert!(obs.trap.is_none() && obs.host.is_none());
}

#[test]
fn reentry_guard_runs_before_hook_load_and_restores_origin() {
    let ctx = &mut fresh_ctx(1_000_000);
    ctx.runtime.diag = Some(Box::default());
    ctx.set_exec_from(ExecFrom::Ast);
    let from_addr = ContractAddress::from_addr(
        crate::testutil::contract(0xA1),
        &crate::test_address_policy(),
    )
    .unwrap();
    let permit = permit_sto(&[0xef]);
    VMState::wrap(ctx.layer()).contract_set_sync_edition(&from_addr, &permit);
    let bridge = permit_bridge();
    let mut cap = SpaceCap::new(0);
    cap.reentry_level = 0;
    let (ledger, gas) = ctx.ledger.split();
    let gst = GasExtra::default();
    let table = GasTable::new(0);
    let mut entry = VmEntry::transaction(
        ledger,
        gas,
        &bridge,
        &cap,
        &gst,
        &table,
        &mut ctx.runtime,
        &crate::backend::builtin_drive,
    );
    let error = entry
        .enter(EntryRequest::Main(crate::contract::FnObj::plain(
            CodeType::Bytecode,
            vec![0x25, 0x00, 0x01, 0xef], // P1, ACTION id1, END
            0,
            None,
        )))
        .unwrap_err();
    assert!(
        error.msg.contains("vm re-entry depth 1 exceeded limit 0"),
        "{error:?}"
    );
    assert_eq!(entry.ledger().exec_from(), ExecFrom::Ast);
    assert!(entry.warm().contracts.is_empty());
    let obs = entry.diagnostics().unwrap().exit.take().unwrap();
    assert_eq!(obs.host.unwrap().kind, 1);
    assert_eq!(obs.chain.len(), 2);
    assert_eq!(obs.chain[0].code, ItrErrCode::OutOfCallDepth.sys_code());
    assert_eq!(obs.chain[1].code, ItrErrCode::ActCallError.sys_code());
    let (cost, _) = entry
        .enter(EntryRequest::Abst {
            contract: from_addr,
            selector: AbstCall::PermitHAC,
            scope: None,
            param: Value::Nil,
        })
        .unwrap();
    assert!(cost.resource > 0, "top-level hook loaded the contract");
    assert!(entry.diagnostics().unwrap().exit.is_none());
    assert_eq!(entry.ledger().exec_from(), ExecFrom::Ast);
}

#[test]
fn only_action_propagates_a_host_rejection() {
    use vmwire::rt::Bytecode::*;
    for (inst, expected) in [
        (ACTION, ItrErrCode::ActCallRevert),
        (ACTVIEW, ItrErrCode::ActCallError),
        (ACTENV, ItrErrCode::ActCallError),
    ] {
        let ctx = &mut fresh_ctx(10_000);
        let bridge = FakeBridge::new(vec![(1, Reply::Failure(sys::Error::revert("denied")))]);
        let err = run_code(
            ctx,
            &bridge,
            SpaceCap::new(0),
            GasExtra::default(),
            &[P1 as u8, inst as u8, 1, END as u8],
            EffectMode::Edit,
            None,
        )
        .unwrap_err();
        assert_eq!(bridge.calls().len(), 1);
        assert_eq!(err.0, expected, "{inst:?}: {err}");
    }
}

#[test]
fn action_step_out_of_gas_preserves_fatal_storage_errors_only() {
    use vmwire::rt::{Bytecode::*, ItrErr};
    for (code, expected) in [
        (ItrErrCode::ActCallRevert, ItrErrCode::OutOfGas),
        (ItrErrCode::ActCallError, ItrErrCode::OutOfGas),
        (ItrErrCode::StateReadFailed, ItrErrCode::StateReadFailed),
        (ItrErrCode::StateDecodeFailed, ItrErrCode::StateDecodeFailed),
    ] {
        let ctx = &mut fresh_ctx(2);
        ctx.runtime.diag = Some(Box::default());
        let bridge = FakeBridge::new(vec![(1, Reply::Failure(ItrErr::code(code).into()))]);
        let err = run_code(
            ctx,
            &bridge,
            SpaceCap::new(0),
            GasExtra::default(),
            &[P1 as u8, ACTION as u8, 1, END as u8],
            EffectMode::Edit,
            None,
        )
        .unwrap_err();
        assert_eq!(bridge.calls().len(), 1);
        assert_eq!(err.0, expected, "{code:?}: {err}");
        let obs = ctx.runtime.diag.as_mut().unwrap().exit.take().unwrap();
        assert_eq!(obs.code, expected.sys_code());
        if expected == ItrErrCode::OutOfGas {
            assert!(obs.host.is_none());
        } else {
            assert_eq!(obs.kind, crate::diag::ExitKind::Abort);
            assert_eq!(obs.host.unwrap().code, code.sys_code());
        }
    }
}
