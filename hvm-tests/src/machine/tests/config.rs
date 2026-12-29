use super::*;

#[test]
fn contract_query_uses_configured_key_cap_and_rent() {
    use crate::state::ValueSto;

    let cap = SpaceCap {
        kv_key_size: 2,
        ..SpaceCap::new(0)
    };
    let mut gas = GasExtra::default();
    gas.storege_value_base_size = 100;
    let test_config = HvmConfig::standalone(
        cap.clone(),
        gas,
        GasTable::new(0),
        crate::Builtin,
        crate::test_address_policy(),
    )
    .unwrap();
    let addr = ContractAddress::from_addr(caddr_bytes(7), &crate::test_address_policy()).unwrap();
    let key = Value::Bytes(b"kv".to_vec());
    let data = Value::U8(7);
    let unit = ValueSto::unit_for(&gas, &data).unwrap();
    let slot = ValueSto::new(100, data.clone(), 2 * unit, 5 * unit).unwrap();
    let encoded_key = VMState::skey(
        &addr.to_addr(),
        &key,
        cap.kv_key_size,
        &crate::test_address_policy(),
    )
    .unwrap();
    let mut ctx = sync_ctx();
    let mut state = VMState::wrap(ctx.layer());
    state.ctrtkvdb_set(&encoded_key, &slot);
    state
        .sput(&cap, &addr.to_addr(), key.clone(), data.clone())
        .unwrap();

    let read = |state: &dyn StateRead, kind, key: &Value| {
        query(
            &test_config,
            state,
            103,
            ContractStateQuery {
                addr: &addr,
                kind,
                key,
            },
        )
    };
    let actual = read(ctx.layer(), ContractStateKind::Storage, &key).unwrap();
    assert!(matches!(
        actual,
        ContractStateValue::Storage {
            value: Value::U8(7),
            active: false,
            recoverable: true,
            live_rest: 0,
            recover_rest: 4,
        }
    ));
    let actual = read(ctx.layer(), ContractStateKind::Status, &key).unwrap();
    assert!(matches!(actual, ContractStateValue::Status(Value::U8(7))));
    let actual = read(
        ctx.layer(),
        ContractStateKind::Storage,
        &Value::Bytes(b"na".to_vec()),
    )
    .unwrap();
    assert!(matches!(
        actual,
        ContractStateValue::Storage {
            value: Value::Nil,
            active: false,
            recoverable: false,
            live_rest: 0,
            recover_rest: 0,
        }
    ));
    let long_key = Value::Bytes(b"key".to_vec());
    for kind in [ContractStateKind::Storage, ContractStateKind::Status] {
        let result = read(ctx.layer(), kind, &long_key);
        assert!(matches!(result, Err(e) if e.msg.contains("StorageKeyInvalid")));
    }
    let original = VMState::wrap(ctx.layer())
        .ctrtkvdb(&encoded_key)
        .unwrap()
        .unwrap();
    assert_eq!(original.charge.uint(), 100);
    assert_eq!(original.live_credit.uint() as u64, 2 * unit);
}

#[test]
fn configured_function_cap_applies_to_deploy_execution_and_simulation() {
    let cap = SpaceCap {
        function_size: 1,
        ..SpaceCap::new(0)
    };
    let test_config = config_with_cap(cap);
    let mut vm = test_config.create_vm();
    let mut ctx = priced_ctx();
    let body = vec![Bytecode::P0 as u8, Bytecode::RET as u8];
    let call = ContractMainCallLeg {
        codeconf: 0,
        codes: body.clone(),
    };
    let mut contract = ContractSto::default();
    contract
        .userfuncs
        .push(func([1, 1, 1, 1], vec![], None, &body))
        .unwrap();

    let err = contract_deploy(
        &mut vm,
        &mut ctx,
        deploy_req(3, contract, Amount::zero(), vec![]),
    )
    .unwrap_err();
    assert!(err.msg.contains("CodeTooLong"), "{err:?}");
    let err = execute_main_call(&mut vm, &mut ctx, call.clone()).unwrap_err();
    assert!(err.msg.contains("CodeTooLong"), "{err:?}");
    let (ledger, gas) = ctx.split();
    let result = simulate_main(call, ledger, gas, &mut HvmTx::new(test_config.clone()));
    assert!(matches!(result, Err(e) if e.msg.contains("CodeTooLong")));
}

#[test]
fn interleaved_transactions_and_volatile_rollback() {
    let test_config = test_config();
    use base::TxExtension;
    let mut first = HvmTx::new(test_config.clone());
    let mut second = HvmTx::new(test_config);
    let mut first_ctx = sync_ctx();
    let mut second_ctx = sync_ctx();
    let run = |tx: &mut HvmTx, ctx: &mut TestContext, codes: &[u8]| {
        let (ledger, gas) = ctx.split();
        tx.invoke(ledger, gas, |vm, l, g| {
            vm.execute_main_call(
                l,
                g,
                ContractMainCallLeg {
                    codeconf: 0,
                    codes: codes.to_vec(),
                },
            )
        })
    };
    let put = |v| [0x22, 1, b'g', 0x20, v, 0x70, 0xef];
    let read = &[0x22, 1, b'g', 0x71, 0xee]; // PBUF "g"; GGET; RET
    first.begin_scope().unwrap(); // cold
    first.begin_scope().unwrap(); // cold
    run(&mut first, &mut first_ctx, &put(42)).unwrap();
    run(&mut second, &mut second_ctx, read).unwrap();
    let err = run(&mut first, &mut first_ctx, read).unwrap_err();
    assert!(err.is_revert() && err.msg.contains("code 42"), "{err:?}");
    first.begin_scope().unwrap(); // warm
    run(&mut first, &mut first_ctx, &put(21)).unwrap();
    first.end_scope(Err(sys::ErrorKind::Revert)).unwrap();
    let err = run(&mut first, &mut first_ctx, read).unwrap_err();
    assert!(err.is_revert() && err.msg.contains("code 42"), "{err:?}");
    first.end_scope(Ok(())).unwrap();
    let gas_before_rollback = first_ctx.gas().used();
    first.end_scope(Err(sys::ErrorKind::Revert)).unwrap();
    assert_eq!(gas_before_rollback, first_ctx.gas().used());
    run(&mut first, &mut first_ctx, read).unwrap();
    assert!(first_ctx.gas().used() > second_ctx.gas().used());
}

#[test]
fn mainnet_test_external_preserves_packed_arguments_and_falls_back() {
    let mut ctx = sync_ctx();
    let library =
        ContractAddress::from_addr(caddr_bytes(7), &crate::test_address_policy()).unwrap();
    ctx.env.tx.addrs = vec![library.to_addr()];
    let selector = [1, 2, 3, 4];
    let mut contract = ContractSto::default();
    contract
        .userfuncs
        .push(func(
            selector,
            vec![ValueTy::U8, ValueTy::U8],
            None,
            &[0x20, 11, 0xee], // PU8 11; RET
        ))
        .unwrap();
    VMState::wrap(ctx.layer()).contract_set_sync_edition(&library, &contract);
    // Pack two U8 arguments then CALLUSEPURE library index 0.
    let mut tail = vec![0x20, 1, 0x20, 2, 0x20, 2, 0x6a, 0x17, 0];
    tail.extend_from_slice(&selector);
    let mut non_tail = tail.clone();
    non_tail.push(0xee); // RET
    use crate::tools::ExternalLib;
    struct External {
        slot: u8,
        calls: usize,
    }
    impl ExternalLib for External {
        fn height(&self) -> u64 {
            100
        }
        fn claims(&self, lib: u8) -> bool {
            lib == self.slot
        }
        fn emit_log(&mut self, _: &str, _: &[u8]) {}
        fn external_call(
            &mut self,
            lib: u8,
            sign: [u8; 4],
            effect: u8,
            param: Value,
        ) -> sys::Ret<Value> {
            assert_eq!(lib, 0);
            assert_eq!(sign, [1, 2, 3, 4]);
            assert_eq!((effect, self.height()), (2, 100));
            let Value::Tuple(tuple) = param else {
                panic!("expected packed argv")
            };
            assert_eq!(tuple.as_slice(), &[Value::U8(1), Value::U8(2)]);
            self.calls += 1;
            Ok(Value::Nil)
        }
    }
    fn run<'a>(
        vm: &'a mut Machine,
        ctx: &'a mut TestContext,
        codes: Vec<u8>,
        host: Option<&'a mut dyn ExternalLib>,
    ) -> sys::Rerr {
        let code = vm.prepare_main(ContractMainCallLeg { codeconf: 0, codes })?;
        let (ledger, gas) = ctx.split();
        let mut entry = vm.entry(ledger, gas);
        entry.sandbox = host;
        entry.enter(EntryRequest::Main(code))?;
        Ok(())
    }
    let before = ctx.gas().used();
    let disabled = run(&mut machine(), &mut ctx, non_tail.clone(), None).unwrap_err();
    let on_chain_cost = ctx.gas().used() - before;
    assert!(
        disabled.is_revert() && disabled.msg.contains("code 11"),
        "{disabled:?}"
    );
    let mut external = External {
        slot: 254,
        calls: 0,
    };
    let before = ctx.gas().used();
    let missed = run(
        &mut machine(),
        &mut ctx,
        non_tail.clone(),
        Some(&mut external),
    )
    .unwrap_err();
    assert_eq!(ctx.gas().used() - before, on_chain_cost);
    assert_eq!(missed, disabled);
    assert_eq!(external.calls, 0);
    external.slot = 0;
    let mut claimed = machine();
    let before = ctx.gas().used();
    run(&mut claimed, &mut ctx, non_tail, Some(&mut external)).unwrap();
    let cost = ctx.gas().used() - before;
    assert!(cost < on_chain_cost);
    let before = ctx.gas().used();
    run(&mut claimed, &mut ctx, tail, Some(&mut external)).unwrap();
    assert!(
        ctx.gas().used() - before < cost,
        "tail call has no RET charge"
    );
    assert_eq!(ctx.exec_from(), ExecFrom::Top);
    assert_eq!(external.calls, 2);
}

#[test]
fn host_selection_controls_both_admission_and_execution() {
    use crate::hosts::{assert_bindings, host_specs, ExtPolicy, HostSpec, HostTable};
    use base::{ActOut, Ledger};
    use Bytecode::*;

    fn number(_: &mut dyn Ledger, body: &[u8]) -> sys::Ret<ActOut> {
        assert!(body.is_empty());
        Ok(ActOut {
            ret: 17u64.to_be_bytes().to_vec(),
            ..ActOut::none()
        })
    }
    let cap = SpaceCap::new(0);
    let table = GasTable::new(0);
    let mut ctx = sync_ctx();
    let single = HvmConfig::bind(
        cap.clone(),
        GasExtra::default(),
        table.clone(),
        crate::HostTable::assemble(None, |kind| (kind == 0x701).then_some(number)).unwrap(),
        crate::Builtin,
        &ctx.params,
        crate::test_address_policy(),
    )
    .unwrap();
    assert_eq!(single.host_catalog().len(), 1);
    assert!(single.host_catalog().get_kind(0x701).is_some());
    assert!(single.host_catalog().get_kind(0x601).is_none());
    let code = |id| vec![ACTENV as u8, id, RET as u8];
    let run = |shared: &Arc<HvmConfig>, id| {
        let mut ctx = sync_ctx();
        let (ledger, gas) = ctx.split();
        shared
            .create_vm()
            .run_sandbox(ledger, gas, code(id).into(), None)
    };
    assert_eq!(run(&single, 1).unwrap(), Value::U64(17));
    assert!(run(&single, 2).unwrap_err().msg.contains("not found"));
    let (ledger, gas) = ctx.split();
    let result = crate::simulate_main(
        ContractMainCallLeg {
            codeconf: 0,
            codes: code(2),
        },
        ledger,
        gas,
        &mut HvmTx::new(single),
    );
    assert!(result.err().unwrap().msg.contains("not found"));
    assert_eq!(ctx.gas.used(), 0);

    // An explicit chain ABI can extend the standard catalog or restrict it.
    // Even a resolver willing to handle every kind cannot enable extra rows.
    const CUSTOM: HostSpec = HostSpec {
        kind: 0x7fe,
        name: "ChainHeight",
        policy: ExtPolicy::Any,
        ret: ValueTy::U64,
    };
    const _: () = assert_bindings(&[(0x7fe, "ChainHeight")], &[CUSTOM]);
    let hosts = HostTable::bind(&[CUSTOM], |_| Some(number)).unwrap();
    let custom = HvmConfig::bind(
        cap,
        GasExtra::default(),
        table,
        hosts,
        crate::Builtin,
        &ctx.params,
        crate::test_address_policy(),
    )
    .unwrap();
    assert_eq!(custom.host_catalog().find_kind("ChainHeight"), Some(0x7fe));
    assert_eq!(run(&custom, 0xfe).unwrap(), Value::U64(17));
    assert!(run(&custom, 1).is_err());
    assert!(HostTable::bind(host_specs(), |k| (k == 0x701).then_some(number)).is_err());
    assert!(HostTable::bind(&[CUSTOM, CUSTOM], |_| Some(number)).is_err());
    assert!(HostTable::bind(
        &[HostSpec {
            kind: 0x901,
            ..CUSTOM
        }],
        |_| Some(number)
    )
    .is_err());
}

#[test]
fn machine_requires_complete_roles_and_matching_state() {
    let config = |p| {
        HvmConfig::standalone(
            SpaceCap::new(0),
            GasExtra::default(),
            GasTable::new(0),
            crate::Builtin,
            p,
        )
    };
    assert!(config(
        chain_policy::ChainPolicy::from_bits(35, chain_policy::Signer::Version(0)).unwrap()
    )
    .is_err());
    let other = hvm_address::VmPolicy::bind_versions(
        chain_policy::ChainPolicy::from_bits(35, chain_policy::Signer::ReservedLow32(0)).unwrap(),
        5,
        1,
    )
    .unwrap();
    let vm = config(other).unwrap();
    let mut ctx = sync_ctx();
    assert!(vm.begin_block(ctx.layer(), 1).is_err());
}
