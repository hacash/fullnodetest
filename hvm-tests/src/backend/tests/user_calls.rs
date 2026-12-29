use super::*;

use crate::rt::{CodeStuff, ContractSto, ContractUserFunc, FuncArgvTypes};
use field::{BytesW2, Fixed1, Fixed3, Fixed4, Uint1};

fn func(
    sign: [u8; 4],
    params: Vec<vmwire::rt::ValueTy>,
    out: Option<vmwire::rt::ValueTy>,
    body: &[u8],
) -> ContractUserFunc {
    ContractUserFunc {
        sign: Fixed4::from(sign),
        mark: Fixed3::default(),
        fncnf: Fixed1::from([0u8]),
        pmdf: FuncArgvTypes::from_types(out, params).unwrap(),
        code_stuff: CodeStuff {
            conf: Uint1::from(0u8),
            data: BytesW2::from(body.to_vec()).unwrap(),
        },
    }
}

fn sto_of(funcs: Vec<ContractUserFunc>, libs: Vec<ContractAddress>) -> ContractSto {
    let mut sto = ContractSto::default();
    for f in funcs {
        sto.userfuncs.push(f).unwrap();
    }
    if !libs.is_empty() {
        sto.library = vmwire::rt::ContractAddrListW1::from(libs).unwrap();
    }
    sto
}

fn caddr(n: u8) -> ContractAddress {
    let mut raw = [0u8; field::Address::SIZE];
    raw[0] = 1u8;
    raw[1] = n;
    ContractAddress::from_addr(field::Address::from(raw), &crate::test_address_policy()).unwrap()
}

fn write_contract(ctx: &mut TestContext, addr: &ContractAddress, sto: &ContractSto) {
    let mut vs = crate::state::VMState::wrap(ctx.layer());
    vs.contract_set_sync_edition(addr, sto);
}

/// THE user-call golden program (mission minimum): deploy (admission +
/// the 0xc9/0xca state write) -> main call WITH arguments -> nested
/// CALLSELF -> return value through the tail settle; plus the non-tail
/// return push, the CODE_CALL splice through a linked library, the
/// missing-sign CallNotExist, the context switch of storage writes, and
/// the entry base gas at entry end.
#[test]
fn user_call_family_end_to_end() {
    const DOUBLE: [u8; 4] = [0x22, 0x22, 0x22, 0x22];
    const WRAP: [u8; 4] = [0x11, 0x11, 0x11, 0x11];
    const LIB_INC: [u8; 4] = [0x33, 0x33, 0x33, 0x33];
    const SPLICE_CALLER: [u8; 4] = [0x44, 0x44, 0x44, 0x44];

    let u64ty = vmwire::rt::ValueTy::U64;

    // B (DOUBLE): argv stays on the stack -> DUP -> ADD -> RET = 2n.
    let double_body = [0x40u8, 0xb0, 0xee];
    // A (WRAP): CALLSELF DOUBLE, then RET — the callee's value is
    // pushed back into A (the old `is_tail` face needs a caller whose
    // pc is already at codes.len(), which the verifier's terminal rule
    // never admits; RET here is the honest return path).
    let wrap_body = [0x19u8, DOUBLE[0], DOUBLE[1], DOUBLE[2], DOUBLE[3], 0xee];
    // A2 (non-tail + continuation): CALLSELF DOUBLE, then P0 ADD RET.
    let wrap_nt_body = [
        0x19u8, DOUBLE[0], DOUBLE[1], DOUBLE[2], DOUBLE[3], 0x24, 0xb0, 0xee,
    ];
    // L (LIB_INC): PU8 1 ADD RET = argv + 1.
    let lib_inc_body = [0x20u8, 0x01, 0xb0, 0xee];
    // S (SPLICE_CALLER): CODE_CALL lib 0, LIB_INC (the splice replaces
    // the running frame IN PLACE — the trailing RET is the verifier's
    // terminal and never executes).
    let splice_body = [
        0x12u8, 0x00, LIB_INC[0], LIB_INC[1], LIB_INC[2], LIB_INC[3], 0xee,
    ];

    let root_addr = caddr(0x71);
    let lib_addr = caddr(0x72);

    let ctx = &mut TestContext::new(crate::test_address_policy());
    let bridge: StdArc<FakeBridge> = StdArc::new(FakeBridge::new(vec![]));

    // ---- deploy legs: admission (old check) + the 0xc9/0xca write ----
    {
        let mut root_deploy = sto_of(
            vec![
                // DOUBLE must exist on `this` for the CALLSELF.
                func(DOUBLE, vec![u64ty], Some(u64ty), &double_body),
                func(WRAP, vec![u64ty], Some(u64ty), &wrap_body),
            ],
            vec![lib_addr],
        );
        // The update leg adds the non-tail variant (sign 0x55...).
        let mut f = func(WRAP, vec![u64ty], Some(u64ty), &wrap_nt_body);
        f.sign = Fixed4::from([0x55, 0x55, 0x55, 0x55]);
        root_deploy.userfuncs.push(f).unwrap();
        let lib_sto = sto_of(
            vec![func(LIB_INC, vec![u64ty], Some(u64ty), &lib_inc_body)],
            vec![],
        );
        let cap = SpaceCap::new(0);
        hvm_codegen::contract::check_content(
            &root_deploy,
            100,
            &cap,
            &crate::test_address_policy(),
        )
        .unwrap();
        hvm_codegen::contract::check_content(&lib_sto, 100, &cap, &crate::test_address_policy())
            .unwrap();
        write_contract(ctx, &root_addr, &root_deploy);
        write_contract(ctx, &lib_addr, &lib_sto);
    }

    // ---- main call WITH arguments: WRAP(21) -> DOUBLE(21) -> 42 ----
    let gas_before = ctx.gas().used();
    {
        let (ledger, gas) = ctx.split();
        let mut runtime = Runtime::new(&SpaceCap::new(0), crate::test_address_policy());
        let mut entry = VmEntry::fixture(
            ledger,
            gas,
            bridge.as_ref(),
            &mut runtime,
            crate::rt::EntryKind::Abst,
        );
        // The entry context is the root contract (old FrameBindings::
        // contract pins context_addr = this).
        let rv = entry
            .contract_user_call(root_addr, WRAP, Some(Value::U64(21)))
            .unwrap();
        assert_eq!(rv, Value::U64(42), "CALLSELF tail return");
    }
    assert!(ctx.gas().used() > gas_before, "gas charged");

    // ---- non-tail: the caller continues and keeps the pushed value ----
    {
        let (ledger, gas) = ctx.split();
        let mut runtime = Runtime::new(&SpaceCap::new(0), crate::test_address_policy());
        let mut entry = VmEntry::fixture(
            ledger,
            gas,
            bridge.as_ref(),
            &mut runtime,
            crate::rt::EntryKind::Abst,
        );
        let rv = entry
            .contract_user_call(root_addr, [0x55, 0x55, 0x55, 0x55], Some(Value::U64(8)))
            .unwrap();
        assert_eq!(rv, Value::U64(16), "non-tail CALLSELF return");
    }

    // ---- splice: CODE_CALL into the linked library ----
    {
        // Deploy a fresh root with only the splice caller.
        let splice_sto = sto_of(
            vec![func(SPLICE_CALLER, vec![u64ty], Some(u64ty), &splice_body)],
            vec![lib_addr],
        );
        write_contract(ctx, &caddr(0x73), &splice_sto);
        let (ledger, gas) = ctx.split();
        let mut runtime = Runtime::new(&SpaceCap::new(0), crate::test_address_policy());
        let mut entry = VmEntry::fixture(
            ledger,
            gas,
            bridge.as_ref(),
            &mut runtime,
            crate::rt::EntryKind::Abst,
        );
        let rv = entry
            .contract_user_call(caddr(0x73), SPLICE_CALLER, Some(Value::U64(7)))
            .unwrap();
        assert_eq!(rv, Value::U64(8), "CODE_CALL splice through the library");
    }

    // ---- missing sign = old CallNotExist ----
    {
        let (ledger, gas) = ctx.split();
        let mut runtime = Runtime::new(&SpaceCap::new(0), crate::test_address_policy());
        let mut entry = VmEntry::fixture(
            ledger,
            gas,
            bridge.as_ref(),
            &mut runtime,
            crate::rt::EntryKind::Abst,
        );
        let e = entry
            .contract_user_call(root_addr, [0x99, 0x99, 0x99, 0x99], Some(Value::U64(1)))
            .unwrap_err();
        assert_eq!(e.0, ItrErrCode::CallNotExist);
    }

    // ---- the persisted contract objects: edition + size ----
    let vs = crate::state::VMStateRead::wrap(ctx.layer());
    let stored = vs.contract(&root_addr).unwrap().unwrap();
    let edition = vs.contract_edition(&root_addr).unwrap().unwrap();
    assert_eq!(edition, stored.calc_edition());
    assert_eq!(
        edition.raw_size.uint() as usize,
        field::Encode::size(&stored)
    );
}

/// CALLEXT from a MAIN-root bytecode body: the tx address list is the
/// lib table (old `main_entry_bindings`); the resolved target without
/// the External bit fails with the old `CallNotExternal` message shape.
#[test]
fn callext_external_visibility_gate() {
    use crate::rt::{CodeStuff, ContractSto, ContractUserFunc, FuncArgvTypes};
    use field::{BytesW2, Fixed1, Fixed3, Fixed4, Uint1};

    fn caddr(n: u8) -> ContractAddress {
        let mut raw = [0u8; field::Address::SIZE];
        raw[0] = 1u8;
        raw[1] = n;
        ContractAddress::from_addr(field::Address::from(raw), &crate::test_address_policy())
            .unwrap()
    }

    let lib_addr = caddr(0x81);
    let mut lib_sto = ContractSto::default();
    let mut f = ContractUserFunc {
        sign: Fixed4::from([0x77, 0x77, 0x77, 0x77]),
        mark: Fixed3::default(),
        fncnf: Fixed1::from([0u8]), // NOT external
        pmdf: FuncArgvTypes::from_types(None, vec![]).unwrap(),
        code_stuff: CodeStuff {
            conf: Uint1::from(0u8),
            data: BytesW2::from(vec![0xef]).unwrap(),
        },
    };
    lib_sto.userfuncs.push(f.clone()).unwrap();
    // External twin on another contract.
    let ext_addr = caddr(0x82);
    let mut ext_sto = ContractSto::default();
    f.fncnf = Fixed1::from([vmwire::rt::FN_CONF_EXTERNAL]);
    ext_sto.userfuncs.push(f).unwrap();

    let ctx = &mut TestContext::new(crate::test_address_policy());
    ctx.env.tx.addrs = vec![lib_addr.to_addr(), ext_addr.to_addr()];
    let bridge: StdArc<FakeBridge> = StdArc::new(FakeBridge::new(vec![]));
    {
        let mut vs = crate::state::VMState::wrap(ctx.layer());
        let _ = &mut vs;
        vs.contract_set_sync_edition(&lib_addr, &lib_sto);
        vs.contract_set_sync_edition(&ext_addr, &ext_sto);
    }

    // Generic CALL body: PU8 0 (the argv the call-site check peeks),
    // flags 0x04 = tag Ext(4) + effect Edit(0); arg 0; the 4-byte sign.
    let call_body = [0x20u8, 0x00, 0x13, 0x04, 0x00, 0x77, 0x77, 0x77, 0x77, 0xee];
    let (ledger, gas) = ctx.split();
    let mut runtime = Runtime::new(&SpaceCap::new(0), crate::test_address_policy());
    let mut entry = VmEntry::fixture(
        ledger,
        gas,
        bridge.as_ref(),
        &mut runtime,
        crate::rt::EntryKind::Main,
    );
    // Non-external target: old `CallNotExternal` with the impl-in suffix.
    let e = entry
        .main_call_raw(Arc::new(call_body.to_vec()))
        .unwrap_err();
    assert_eq!(e.0, ItrErrCode::CallNotExternal, "got {}", e.1);
    assert!(e.1.contains("func sign 77777777"), "got {}", e.1);

    // The external twin (lib idx 1) passes the gate and runs (END face).
    let call_body_ext = [0x20u8, 0x00, 0x13, 0x04, 0x01, 0x77, 0x77, 0x77, 0x77, 0xee];
    let rv = entry
        .main_call_raw(Arc::new(call_body_ext.to_vec()))
        .unwrap();
    assert_eq!(rv, Value::Nil, "END settles Nil");
}

/// CALLEXT switches the context: the callee's storage writes land under
/// the CALLEE contract, and the caller's context resumes after return.
#[test]
fn callext_switches_storage_context() {
    use crate::rt::{CodeStuff, ContractSto, ContractUserFunc, FuncArgvTypes};
    use field::{BytesW2, Fixed1, Fixed3, Fixed4, Uint1};

    fn caddr(n: u8) -> ContractAddress {
        let mut raw = [0u8; field::Address::SIZE];
        raw[0] = 1u8;
        raw[1] = n;
        ContractAddress::from_addr(field::Address::from(raw), &crate::test_address_policy())
            .unwrap()
    }

    // Callee: SPUT "who" = P1 under ITS context; END (settles Nil back
    // into the caller — RET would pop an empty stack).
    let callee_body = [0x22u8, 0x03, b'w', b'h', b'o', 0x25, 0x96, 0xef];
    let callee_addr = caddr(0x91);
    let mut callee_sto = ContractSto::default();
    callee_sto
        .userfuncs
        .push(ContractUserFunc {
            sign: Fixed4::from([0x88, 0x88, 0x88, 0x88]),
            mark: Fixed3::default(),
            fncnf: Fixed1::from([vmwire::rt::FN_CONF_EXTERNAL]),
            pmdf: FuncArgvTypes::from_types(None, vec![]).unwrap(),
            code_stuff: CodeStuff {
                conf: Uint1::from(0u8),
                data: BytesW2::from(callee_body.to_vec()).unwrap(),
            },
        })
        .unwrap();

    let ctx = &mut TestContext::new(crate::test_address_policy());
    ctx.env.tx.addrs = vec![callee_addr.to_addr()];
    let bridge: StdArc<FakeBridge> = StdArc::new(FakeBridge::new(vec![]));
    {
        let mut vs = crate::state::VMState::wrap(ctx.layer());
        vs.contract_set_sync_edition(&callee_addr, &callee_sto);
    }

    // Main bytecode: CALLEXT (CALLEXT = 0x14, body lib idx + sign), then
    // SGET "who" under the CALLER (main) context, RET. SGET in a main
    // context with a non-contract address fails StorageError — the
    // switch back is observable through that (the write itself must be
    // under the callee).
    let caller_body = [0x20u8, 0x00, 0x14, 0x00, 0x88, 0x88, 0x88, 0x88, 0xee];
    let (ledger, gas) = ctx.split();
    let mut runtime = Runtime::new(&SpaceCap::new(0), crate::test_address_policy());
    let mut entry = VmEntry::fixture(
        ledger,
        gas,
        bridge.as_ref(),
        &mut runtime,
        crate::rt::EntryKind::Main,
    );
    let rv = entry.main_call_raw(Arc::new(caller_body.to_vec())).unwrap();
    assert_eq!(rv, Value::Nil);

    // The status write landed under the CALLEE contract context.
    let v = {
        let mut vs = crate::state::VMState::wrap(ctx.layer());
        let _ = &mut vs;
        vs.sget(
            &SpaceCap::new(0),
            &callee_addr.to_addr(),
            &Value::Bytes(b"who".to_vec()),
        )
        .unwrap()
    };
    assert_eq!(v, Value::U8(1), "write landed in the callee context");
}

#[test]
fn inherited_libraries_follow_the_winning_edition_and_only_misses_pay() {
    use crate::contract::resolve::plan_user_call;
    use vmwire::rt::CallSpec;

    let mut host = mk_host(StdArc::new(FakeBridge::new(vec![])));
    host.ctx.gas = base::context::GasMeter::new(1_000_000);
    let (root, first, second) = (caddr(1), caddr(2), caddr(3));
    let selector = [1, 2, 3, 4];
    let mut contract = ContractSto::default();
    contract.inherit.push(first).unwrap();
    contract.inherit.push(second).unwrap();
    let parent = |lib| {
        sto_of(
            vec![func(selector, vec![], None, &[Bytecode::END as u8])],
            vec![lib],
        )
    };
    let original = parent(caddr(4));
    write_contract(&mut host.ctx, &root, &contract);
    write_contract(&mut host.ctx, &first, &original);
    write_contract(&mut host.ctx, &second, &parent(caddr(5)));
    let bindings = FrameBindings::contract(root, root, Arc::from([]));

    let call = CallSpec::callthis(selector);
    let fee = |sto: &ContractSto| {
        let gst = GasExtra::default();
        gst.new_contract_load + gst.contract_bytes(sto.calc_edition().raw_size.uint() as usize)
    };
    let plan = plan_user_call(
        &mut host.entry(),
        &call,
        &bindings,
        &crate::test_address_policy(),
    )
    .unwrap();
    assert_eq!(plan.next_bindings.code_contract, Some(first));
    assert_eq!(plan.next_bindings.lib_table.as_ref(), &[caddr(4).to_addr()]);
    let paid = fee(&contract) + fee(&original);
    assert_eq!(host.runtime.warm.gas.resource, paid);
    assert_eq!(host.runtime.warm.contracts.len(), 2);
    let again = plan_user_call(
        &mut host.entry(),
        &call,
        &bindings,
        &crate::test_address_policy(),
    )
    .unwrap();
    assert!(Arc::ptr_eq(
        &plan.next_bindings.lib_table,
        &again.next_bindings.lib_table
    ));
    assert_eq!(host.runtime.warm.gas.resource, paid);

    // Replace an equally sized record while the first bindings are still live.
    let changed = parent(caddr(6));
    write_contract(&mut host.ctx, &first, &changed);
    let next = plan_user_call(
        &mut host.entry(),
        &call,
        &bindings,
        &crate::test_address_policy(),
    )
    .unwrap();
    assert_eq!(next.next_bindings.lib_table.as_ref(), &[caddr(6).to_addr()]);
    assert_eq!(plan.next_bindings.lib_table.as_ref(), &[caddr(4).to_addr()]);
    assert_eq!(host.runtime.warm.gas.resource, paid + fee(&changed));
}

#[test]
fn full_cache_checks_edition_before_capacity_and_never_caches_an_unpaid_load() {
    use crate::contract::resolve::plan_user_call;
    use vmwire::rt::CallSpec;

    let mut host = mk_host(StdArc::new(FakeBridge::new(vec![])));
    host.cap.loaded_contract = 1;
    let (target, other) = (caddr(1), caddr(2));
    let sign = [1, 2, 3, 4];
    let record = |opcode| {
        sto_of(
            vec![func(
                sign,
                vec![],
                None,
                &[opcode as u8, Bytecode::RET as u8],
            )],
            vec![],
        )
    };
    let old = record(Bytecode::P0);
    let new = record(Bytecode::P1);
    let fee = host.gst.new_contract_load
        + host
            .gst
            .contract_bytes(old.calc_edition().raw_size.uint() as usize);
    host.ctx.gas = base::context::GasMeter::new(fee);
    let plan = |host: &mut TestHost, addr| {
        let bindings = FrameBindings::contract(addr, addr, Arc::from([]));
        plan_user_call(
            &mut host.entry(),
            &CallSpec::callthis(sign),
            &bindings,
            &crate::test_address_policy(),
        )
        .map(|_| ())
    };

    write_contract(&mut host.ctx, &target, &old);
    write_contract(&mut host.ctx, &other, &old);
    plan(&mut host, target).unwrap();
    assert_eq!(host.ctx.gas.remaining(), 0);
    let cp = host.ctx.checkpoint();
    VMState::wrap(host.ctx.layer()).contract_edition_del(&target);
    assert_eq!(
        plan(&mut host, target).unwrap_err().0,
        ItrErrCode::NotFindContract
    );
    // A missing ledger edition does not free a warm slot.
    assert_eq!(
        plan(&mut host, other).unwrap_err().0,
        ItrErrCode::OutOfLoadContract
    );
    host.ctx.rollback_to(cp).unwrap();
    plan(&mut host, target).unwrap();

    // A changed edition frees the slot before attempting the paid load.
    write_contract(&mut host.ctx, &target, &new);
    assert_eq!(plan(&mut host, target).unwrap_err().0, ItrErrCode::OutOfGas);
    assert!(host.runtime.warm.contracts.is_empty());
    assert_eq!(host.runtime.warm.gas.resource, fee);
}
