use super::*;

#[test]
fn lifecycle_rejections_are_faults_before_transaction_finalization() {
    use Bytecode::{PTRUE, RET};
    use base::TxExtension;

    for selector in [AbstCall::Construct, AbstCall::Append, AbstCall::Deferred] {
        let mut ctx = sync_ctx();
        let mut tx = HvmTx::new(test_config());
        let mut sto = ContractSto::default();
        sto.abstcalls
            .push(abstfunc(selector.as_u8(), &[PTRUE as u8, RET as u8]))
            .unwrap();
        let addr = ContractAddress::calculate(
            &main_addr(),
            &Uint4::from(7),
            &crate::test_address_policy(),
        )
        .unwrap();
        let req = deploy_req(7, sto, Amount::zero(), vec![]);
        let deploy = contract_deploy(tx.machine(), &mut ctx, req);
        let err = match selector {
            AbstCall::Construct => deploy.unwrap_err(),
            AbstCall::Append => {
                deploy.unwrap();
                let mut edit = vmwire::rt::ContractEdit::default();
                edit.new_revision = Uint2::from(1);
                edit.userfuncs
                    .push(func([1; 4], vec![], None, &[0xef]))
                    .unwrap();
                let update = ContractUpdate {
                    marks: Fixed2::default(),
                    protocol_cost: Amount::zero(),
                    address: addr.to_addr(),
                    edit,
                };
                contract_update(tx.machine(), &mut ctx, update).unwrap_err()
            }
            AbstCall::Deferred => {
                deploy.unwrap();
                let registry = &mut tx.machine().runtime.volatile.deferred_registry;
                registry.replace_defer_auth(Some(addr));
                registry.register_current(&addr, None).unwrap();
                registry.replace_defer_auth(None);
                let (ledger, gas) = ctx.split();
                tx.after_actions(ledger, gas).unwrap_err()
            }
            _ => unreachable!(),
        };
        assert!(err.is_fault() && !err.is_fatal(), "{err:?}");
        assert!(
            err.msg
                .contains(&format!("{selector:?} return error code 1")),
            "{err:?}"
        );
    }
}

/// End-to-end deploy leg (fast-sync face): the Construct hook runs under
/// the CONTRACT context (its SPUT lands in the contract's storage
/// namespace), the edition writes, the totals book, and the on-chain
/// record is readable afterwards.
#[test]
fn deploy_leg_runs_construct_and_books_state() {
    let mut ctx = sync_ctx();
    // Construct (selector 0): SPUT "g" = 42, END.
    let construct_body = [0x22u8, 0x01, b'g', 0x20, 0x2a, 0x96, 0xef];
    let mut sto = vmwire::rt::ContractSto::default();
    sto.abstcalls
        .push(abstfunc(AbstCall::Construct.as_u8(), &construct_body))
        .unwrap();
    sto.userfuncs
        .push(func([1, 1, 1, 1], vec![], None, &[0xef]))
        .unwrap();

    let req = deploy_req(7, sto.clone(), Amount::zero(), vec![]);
    let caddr = vmwire::rt::ContractAddress::calculate(
        &main_addr(),
        &Uint4::from(7),
        &crate::test_address_policy(),
    )
    .unwrap();
    contract_deploy(&mut machine(), &mut ctx, req).unwrap();

    // The contract record + edition are on chain.
    let vs = VMState::wrap(ctx.layer());
    let stored = vs.contract(&caddr).unwrap().expect("contract stored");
    assert_eq!(stored, sto);
    let cap = SpaceCap::new(0);
    assert_eq!(
        vs.sget(&cap, &caddr.to_addr(), &Value::Bytes(b"g".to_vec()))
            .unwrap(),
        Value::U8(42),
        "the Construct hook wrote under the contract context"
    );
    // Totals: deploy count 1, zero cost books no burn.
    let total = CoreState::wrap(ctx.layer()).get_base_total().unwrap();
    assert_eq!(total.contracts.deploy_count.uint(), 1);
    assert_eq!(total.contracts.protocol_cost_burn_238.uint(), 0);
    // Zero cost books the count alone (old totals composition): no
    // burn, no charge bytes.
    assert_eq!(total.contracts.charge_bytes_total.uint(), 0);
}

/// A zero result accepts the main call. Integer 1 faults and true reverts.
#[test]
fn main_call_leg_zero_return_faces() {
    let mut ctx = sync_ctx();
    let mut sto = vmwire::rt::ContractSto::default();
    sto.userfuncs
        .push(func([1, 1, 1, 1], vec![], None, &[0xef]))
        .unwrap();
    let req = deploy_req(1, sto, Amount::zero(), vec![]);
    contract_deploy(&mut machine(), &mut ctx, req).unwrap();

    // The zero return is the accept face (old run_main_entry policy).
    execute_main_call(
        &mut machine(),
        &mut ctx,
        ContractMainCallLeg {
            codeconf: 0,
            codes: vec![0x20, 0x00, 0xee],
        },
    )
    .unwrap();
    // Non-zero return: rejected with the old label.
    let e = execute_main_call(
        &mut machine(),
        &mut ctx,
        ContractMainCallLeg {
            codeconf: 0,
            codes: vec![0x20, 0x01, 0xee],
        },
    )
    .unwrap_err();
    assert!(
        e.msg.contains("main call return error code 1"),
        "got {}",
        e.msg
    );
    assert!(e.is_fault(), "{e:?}");
    let err = execute_main_call(
        &mut machine(),
        &mut ctx,
        ContractMainCallLeg {
            codeconf: 0,
            codes: vec![Bytecode::PTRUE as u8, Bytecode::RET as u8],
        },
    )
    .unwrap_err();
    assert!(err.is_revert(), "{err:?}");
}

/// Admission prepares the IR once. The frame charges the raw length.
#[test]
fn main_call_leg_irnode_compiles_and_charges_format_gas() {
    let (raw_ir, compiled) = ir_gas_vectors();

    let mut ctx = sync_ctx();
    let before = ctx.gas().used();
    execute_main_call(
        &mut machine(),
        &mut ctx,
        ContractMainCallLeg {
            codeconf: 1,
            codes: raw_ir.clone(),
        },
    )
    .unwrap();
    let ir_gas = ctx.gas().used() - before;

    let mut ctx_bc = sync_ctx();
    let before_bc = ctx_bc.gas().used();
    execute_main_call(
        &mut machine(),
        &mut ctx_bc,
        ContractMainCallLeg {
            codeconf: 0,
            codes: compiled,
        },
    )
    .unwrap();
    let bc_gas = ctx_bc.gas().used() - before_bc;

    let fee = GasExtra::default().ir_format_bytes(raw_ir.len());
    assert!(fee > 0);
    assert_eq!(
        ir_gas - bc_gas,
        fee,
        "IR entry must charge exactly the raw-IR format fee"
    );

    // Reject malformed IR during admission, before entering the VM.
    let mut bad_ctx = sync_ctx();
    let before = bad_ctx.gas().used();
    let e = execute_main_call(
        &mut machine(),
        &mut bad_ctx,
        ContractMainCallLeg {
            codeconf: 1,
            codes: vec![0x01],
        },
    )
    .unwrap_err();
    assert_eq!(before, bad_ctx.gas().used());
    assert!(
        e.msg.contains("InstInvalid") && e.msg.contains("bytecode 0x01 is invalid"),
        "got {}",
        e.msg
    );
}

/// Deploy/static-analysis path with IRNode function bodies: the static
/// call-target scan compiles IR bodies through the old compiler, a
/// Construct hook stored as IRNode executes, and a loaded IR user
/// function executes through the frame's lazy compiled-bytecode path
/// (IR-format gas charged at frame entry).
#[test]
fn deploy_leg_with_irnode_bodies_compiles_and_runs() {
    let mut ctx = sync_ctx();
    let mut sto = vmwire::rt::ContractSto::default();
    let mut construct = abstfunc(AbstCall::Construct.as_u8(), &[0xef]);
    construct.code_stuff.conf = Uint1::from(1u8);
    sto.abstcalls.push(construct).unwrap();
    // User function raw IR: RET(PU8 42) (prefix-tree order) ->
    // compiled [PU8 42, RET], returns U8(42).
    let mut uf = func([0x21, 0x22, 0x23, 0x24], vec![], None, &[0xee, 0x20, 0x2a]);
    uf.code_stuff.conf = Uint1::from(1u8);
    sto.userfuncs.push(uf).unwrap();

    let req = deploy_req(3, sto, Amount::zero(), vec![]);
    let caddr = vmwire::rt::ContractAddress::calculate(
        &main_addr(),
        &Uint4::from(3),
        &crate::test_address_policy(),
    )
    .unwrap();
    contract_deploy(&mut machine(), &mut ctx, req).unwrap();

    let (ledger, gas) = ctx.split();
    let mut vm = machine();
    let mut entry = vm.abst_entry(ledger, gas, 100).unwrap();
    let rv = entry
        .contract_user_call(caddr, [0x21, 0x22, 0x23, 0x24], None)
        .unwrap();
    assert_eq!(rv, Value::U8(42), "IRNode user function executes");
}

/// The update leg: an additive edit runs the CURRENT contract's Append
/// hook, then saves with revision+1 (old Change/Append selection).
#[test]
fn update_leg_runs_append_hook_and_saves() {
    let mut ctx = sync_ctx();
    let mut cap = SpaceCap::new(0);
    cap.loaded_contract = 1;
    let mut vm = config_with_cap(cap).create_vm();
    // Deploy one user function and an Append hook that returns Nil.
    let mut sto = vmwire::rt::ContractSto::default();
    sto.userfuncs
        .push(func([1, 1, 1, 1], vec![], None, &[0xef]))
        .unwrap();
    let append_body = [0xefu8]; // END: the Nil return is the accept face
    sto.abstcalls
        .push(abstfunc(AbstCall::Append.as_u8(), &append_body))
        .unwrap();
    let addr =
        ContractAddress::calculate(&main_addr(), &Uint4::from(0), &crate::test_address_policy())
            .unwrap()
            .to_addr();
    let req = deploy_req(0, sto.clone(), Amount::zero(), vec![]);
    contract_deploy(&mut vm, &mut ctx, req).unwrap();

    // Additive edit: a NEW-sign userfunc (no lookup change -> Append).
    let mut edit = vmwire::rt::ContractEdit {
        new_revision: Uint2::from(1u16),
        inherit_add: ContractAddrListW1::from(vec![]).unwrap(),
        inherit_replace_at: vmwire::rt::ContractAddrReplaceAtList::from(vec![]).unwrap(),
        library_add: ContractAddrListW1::from(vec![]).unwrap(),
        library_replace_at: vmwire::rt::ContractAddrReplaceAtList::from(vec![]).unwrap(),
        abstcalls: vmwire::rt::ContractAbstCallList::from(vec![]).unwrap(),
        userfuncs: vmwire::rt::ContractUserFuncList::from(vec![func(
            [0xAB, 0xAB, 0xAB, 0xAB],
            vec![],
            None,
            &[0xef],
        )])
        .unwrap(),
        calcfuncs: vmwire::rt::ContractCalcFuncList::from(vec![]).unwrap(),
    };
    edit.userfuncs
        .as_mut()
        .push(func([0xCD, 0xCD, 0xCD, 0xCD], vec![], None, &[0xef]));
    let edit_bytes = edit.size();
    ctx.env.mode = ExecMode::Replay;
    ctx.params
        .put(ContractStorageFreeBytes {
            deploy: u64::MAX,
            update: edit_bytes as u64 - 1,
        })
        .unwrap();
    let error = contract_update(
        &mut vm,
        &mut ctx,
        ContractUpdate {
            marks: Fixed2::default(),
            protocol_cost: Amount::zero(),
            address: addr,
            edit: edit.clone(),
        },
    )
    .unwrap_err();
    assert!(
        error.msg.contains("bytes=1, periods=10000"),
        "{}",
        error.msg
    );
    ctx.params.put_replace(ContractStorageFreeBytes {
        deploy: 0,
        update: edit_bytes as u64,
    });
    contract_update(
        &mut vm,
        &mut ctx,
        ContractUpdate {
            marks: Fixed2::default(),
            protocol_cost: Amount::zero(),
            address: addr,
            edit,
        },
    )
    .unwrap();

    let total = CoreState::wrap(ctx.layer()).get_base_total().unwrap();
    assert_eq!(
        total.contracts.charge_bytes_total.uint(),
        edit_bytes as u128
    );
    let caddr =
        vmwire::rt::ContractAddress::from_addr(addr, &crate::test_address_policy()).unwrap();
    let vs = VMState::wrap(ctx.layer());
    let updated = vs.contract(&caddr).unwrap().expect("still stored");
    assert_eq!(updated.metas.revision.uint(), 1);
    assert_eq!(updated.userfuncs.len(), 3, "the additive edit saved");
    let total = CoreState::wrap(ctx.layer()).get_base_total().unwrap();
    assert_eq!(total.contracts.update_count.uint(), 1);

    // Append warmed the previous edition. Saving the update frees that
    // cache slot so a different contract can load in the same transaction.
    let other = ContractAddress::from_addr(caddr_bytes(10), &crate::test_address_policy()).unwrap();
    let mut receiver = ContractSto::default();
    receiver
        .abstcalls
        .push(abstfunc(AbstCall::PayableHAC.as_u8(), &[0xef]))
        .unwrap();
    VMState::wrap(ctx.layer()).contract_set_sync_edition(&other, &receiver);
    hook_vm(
        &mut vm,
        &mut ctx,
        base::action::ResolvedTransfer {
            from: main_addr(),
            to: other.to_addr(),
            asset: base::action::TransferAsset::Hac(Amount::zhu(1)),
            action_kind: 1,
        },
        HookSide::Receive,
    )
    .unwrap();
}

/// The static store analysis (runs in fast-sync too, exactly like old):
/// a CALLSELF to a missing target rejects the deploy.
#[test]
fn deploy_leg_static_call_target_rejected() {
    let mut ctx = sync_ctx();
    let mut sto = vmwire::rt::ContractSto::default();
    let missing = [0xDE, 0xAD, 0xBE, 0xEF];
    let body = [0x19u8, missing[0], missing[1], missing[2], missing[3], 0xee];
    sto.userfuncs
        .push(func([1, 1, 1, 1], vec![], None, &body))
        .unwrap();
    let req = deploy_req(2, sto, Amount::zero(), vec![]);
    let e = contract_deploy(&mut machine(), &mut ctx, req).unwrap_err();
    assert!(
        e.msg.contains("call target function 0xdeadbeef not found"),
        "got {}",
        e.msg
    );
    // Nothing was stored.
    let caddr = vmwire::rt::ContractAddress::calculate(
        &main_addr(),
        &Uint4::from(2),
        &crate::test_address_policy(),
    )
    .unwrap();
    let vs = VMState::wrap(ctx.layer());
    assert!(vs.contract(&caddr).unwrap().is_none());
}

#[test]
fn update_replaces_warm_code_and_library_together_and_rollback_restores_both() {
    use Bytecode::*;
    use vmwire::rt::{ContractAddrReplaceAt, ContractEdit};

    let mut ctx = priced_ctx();
    ctx.env.mode = ExecMode::Replay;
    ctx.params
        .put(ContractStorageFreeBytes {
            deploy: u64::MAX,
            update: u64::MAX,
        })
        .unwrap();
    let addr =
        |n| ContractAddress::from_addr(caddr_bytes(n), &crate::test_address_policy()).unwrap();
    let (target, lib_a, lib_b) = (addr(10), addr(11), addr(12));
    ctx.env.tx.addrs = vec![target.to_addr()];
    let mut vm = machine();
    let leaf = [4, 3, 2, 1];
    let entry = [1, 2, 3, 4];
    let call = |sign: [u8; 4]| {
        let mut body = vec![PNIL as u8, CALLUSEPURE as u8, 0];
        body.extend(sign);
        body
    };
    let wrapper = |delta| {
        let mut body = call(leaf);
        body.extend([PU8 as u8, delta, ADD as u8, RET as u8]);
        func(entry, vec![], Some(ValueTy::U8), &body)
    };
    let mut body = call(entry);
    body.push(RET as u8);
    let read = |vm: &mut Machine, ctx: &mut TestContext| {
        let (ledger, gas) = ctx.split();
        vm.run_sandbox(ledger, gas, body.clone().into(), None)
            .unwrap()
    };
    for (library, number) in [(lib_a, 10), (lib_b, 20)] {
        let mut sto = ContractSto::default();
        sto.userfuncs
            .push(func(
                leaf,
                vec![],
                Some(ValueTy::U8),
                &[PU8 as u8, number, RET as u8],
            ))
            .unwrap();
        VMState::wrap(ctx.layer()).contract_set_sync_edition(&library, &sto);
    }
    let mut original = ContractSto::default();
    original.library.push(lib_a).unwrap();
    original.userfuncs.push(wrapper(1)).unwrap();
    original
        .abstcalls
        .push(abstfunc(AbstCall::Change.as_u8(), &[P0 as u8, RET as u8]))
        .unwrap();
    VMState::wrap(ctx.layer()).contract_set_sync_edition(&target, &original);

    // Warm both records. The next request must use the old Change hook.
    assert_eq!(read(&mut vm, &mut ctx), Value::U8(11));
    let cold = vm.gas_buckets().resource;
    assert_eq!(read(&mut vm, &mut ctx), Value::U8(11));
    let hot = vm.gas_buckets().resource - cold;
    let cp = ctx.checkpoint();
    let snapshot = vm.runtime.snapshot();
    let edit = ContractEdit {
        new_revision: Uint2::from(1),
        inherit_add: Default::default(),
        inherit_replace_at: Default::default(),
        library_add: Default::default(),
        library_replace_at: vmwire::rt::ContractAddrReplaceAtList::from(vec![
            ContractAddrReplaceAt {
                idx: Uint1::from(0),
                addr: lib_b,
            },
        ])
        .unwrap(),
        // The new Change hook rejects subsequent updates.
        abstcalls: vmwire::rt::ContractAbstCallList::from(vec![abstfunc(
            AbstCall::Change.as_u8(),
            &[Bytecode::PTRUE as u8, RET as u8],
        )])
        .unwrap(),
        userfuncs: vmwire::rt::ContractUserFuncList::from(vec![wrapper(2)]).unwrap(),
        calcfuncs: Default::default(),
    };
    let update = |edit| ContractUpdate {
        marks: Fixed2::default(),
        protocol_cost: Amount::zero(),
        address: target.to_addr(),
        edit,
    };
    contract_update(&mut vm, &mut ctx, update(edit.clone())).unwrap();
    assert!(!vm.runtime.warm.contracts.contains_key(&target));
    assert!(vm.runtime.warm.contracts.contains_key(&lib_a));
    let edition = VMState::wrap(ctx.layer())
        .contract_edition(&target)
        .unwrap()
        .unwrap();
    assert_eq!(edition.raw_size, original.calc_edition().raw_size);
    let before = vm.gas_buckets().resource;
    assert_eq!(read(&mut vm, &mut ctx), Value::U8(22));
    assert_eq!(vm.gas_buckets().resource - before, cold);

    let mut rejected = edit;
    rejected.new_revision = Uint2::from(2);
    rejected.userfuncs = vmwire::rt::ContractUserFuncList::from(vec![wrapper(3)]).unwrap();
    let error = contract_update(&mut vm, &mut ctx, update(rejected)).unwrap_err();
    assert!(
        error.is_fault() && error.msg.contains("Change return error code 1"),
        "{error:?}"
    );
    assert_eq!(
        VMState::wrap(ctx.layer())
            .contract_edition(&target)
            .unwrap(),
        Some(edition)
    );
    let before = vm.gas_buckets().resource;
    assert_eq!(read(&mut vm, &mut ctx), Value::U8(22));
    assert_eq!(vm.gas_buckets().resource - before, hot);

    // Warm entries survive the volatile snapshot. The ledger edition is authoritative.
    let gas = vm.gas_buckets();
    ctx.rollback_to(cp).unwrap();
    vm.runtime.restore(snapshot);
    assert_eq!(vm.gas_buckets(), gas);
    assert_eq!(read(&mut vm, &mut ctx), Value::U8(11));
    // Only the target must reload. Its original library remains warm.
    let gst = GasExtra::default();
    let reload = gst.new_contract_load + gst.contract_bytes(edition.raw_size.uint() as usize);
    assert_eq!(vm.gas_buckets().resource - gas.resource, hot + reload);
    assert_eq!(
        VMState::wrap(ctx.layer())
            .contract_edition(&target)
            .unwrap(),
        Some(original.calc_edition())
    );
}

#[test]
fn container_data_crosses_sandbox_and_simulation_but_cannot_be_a_main_status() {
    use crate::diag::{ExitKind, VmDiagLevel};
    use vmwire::rt::{Bytecode::*, ItrErrCode};
    for codes in [
        vec![NEWLIST as u8, RET as u8],
        vec![NEWMAP as u8, RET as u8],
        vec![P0 as u8, P0 as u8, P2 as u8, PACKTUPLE as u8, RET as u8],
    ] {
        let mut ctx = sync_ctx();
        let mut vm = machine();
        vm.set_diag_level(VmDiagLevel::Full);
        let (ledger, gas) = ctx.split();
        let raw = vm
            .run_sandbox(ledger, gas, codes.clone().into(), None)
            .unwrap();
        assert!(matches!(raw, Value::Compo(_) | Value::Tuple(_)));
        let call = ContractMainCallLeg { codeconf: 0, codes };
        let (ledger, gas) = ctx.split();
        let simulated =
            simulate_main(call.clone(), ledger, gas, &mut HvmTx::new(test_config())).unwrap();
        assert!(vmwire::rt::value::value_content_eq(&simulated.value, &raw).unwrap());
        let code = ItrErrCode::CastBeFnRetvFail;
        assert_eq!(
            VmEntry::check_vm_return_value(&raw, "hook").unwrap_err().0,
            code
        );
        let err = execute_main_call(&mut vm, &mut ctx, call).unwrap_err();
        assert!(err.is_fault() && !err.is_fatal(), "{err}");
        assert_eq!(err.code, code.sys_code());
        let obs = vm.take_exit_observation().unwrap();
        assert_eq!(obs.kind, ExitKind::Fault);
        assert_eq!(obs.code, code.sys_code());
        assert!(obs.returned.is_none() && obs.gas.is_some());
    }
}

#[test]
fn vm_status_checks_preserve_zero_values_and_reject_non_boolean_codes_as_faults() {
    use vmwire::rt::ItrErrCode;
    for v in [
        Value::Nil,
        Value::Bool(false),
        Value::U8(0),
        Value::U16(0),
        Value::U32(0),
        Value::U64(0),
        Value::U128(0),
        Value::Bytes(vec![]),
        Value::Bytes(vec![0, 0]),
        Value::Address(Address::from([0u8; 21])),
    ] {
        VmEntry::check_vm_return_value(&v, "main").unwrap();
    }
    for v in [
        Value::U8(1),
        Value::U16(1),
        Value::U32(1),
        Value::U64(1),
        Value::U128(u128::MAX),
        Value::Bytes(vec![0, 1]),
        Value::Address(main_addr()),
    ] {
        let err = VmEntry::check_vm_return_value(&v, "main").unwrap_err();
        assert_eq!(err.0, ItrErrCode::CallExitInvalid, "{v:?}");
    }
    assert_eq!(
        VmEntry::check_vm_return_value(&Value::Bool(true), "main")
            .unwrap_err()
            .0,
        ItrErrCode::ActCallRevert
    );
}
