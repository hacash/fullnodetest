#![cfg(feature = "execute")]
//! Only the public backend surface is available to this small frame runner.
use base::{context::TestContext, ActOut, ExecMode, Ledger};
use field::{Address, BytesW2, Fixed4, Uint1};
use hvm::{
    exec::Executor,
    gas::GasExtra,
    rt::{
        Bytecode, Bytecode::*, CodeStuff, ContractAddress, ContractSto, ContractUserFunc, GasTable,
        SpaceCap, Value,
    },
    state::VMState,
    HvmConfig,
};

use hvm_test_backend::TestBackend;

fn code(body: &[u8]) -> CodeStuff {
    CodeStuff {
        conf: Uint1::from(0),
        data: BytesW2::from(body.to_vec()).unwrap(),
    }
}

fn edition(op: Bytecode) -> ContractSto {
    let mut sto = ContractSto::default();
    sto.userfuncs
        .push(ContractUserFunc {
            sign: Fixed4::from([1, 2, 3, 4]),
            code_stuff: code(&[op as u8, RET as u8]),
            ..Default::default()
        })
        .unwrap();
    sto
}

// An isolated Host probe. End-to-end transfer tests use a chain's registered Actions.
fn log_action(ledger: &mut dyn Ledger, body: &[u8]) -> sys::Ret<ActOut> {
    assert!(body.is_empty());
    ledger.emit_log("probe", body);
    Ok(ActOut {
        gas: 9,
        ..ActOut::none()
    })
}

#[test]
fn alternate_and_builtin_share_calls_permissions_cache_and_charges() {
    fn trace(
        backend: impl Executor,
    ) -> Vec<(sys::Ret<Value>, hvm::gas::GasBuckets, i64, i64, usize)> {
        let mut raw = [7; Address::SIZE];
        raw[0] = 1u8;
        let addr = ContractAddress::from_addr(Address::from(raw), &test_address_policy()).unwrap();
        let mut ctx = TestContext::new(test_address_policy());
        ctx.env.tx.ty = 3;
        ctx.env.mode = ExecMode::Sync;
        ctx.env.tx.addrs = vec![addr.to_addr()];
        let mut vm = HvmConfig::bind(
            SpaceCap::new(0),
            GasExtra::default(),
            GasTable::new(0),
            hvm::HostTable::bind(&[hvm::hosts::host_specs()[0]], |k| {
                (k == 1).then_some(log_action)
            })
            .unwrap(),
            backend,
            &ctx.params,
            test_address_policy(),
        )
        .unwrap()
        .create_vm();
        VMState::wrap(ctx.layer()).contract_set_sync_edition(&addr, &edition(P1));
        let mut steps = Vec::new();
        let mut run = |ctx: &mut TestContext, body: &[u8]| {
            let (ledger, gas) = ctx.split();
            let result = vm.run_sandbox(ledger, gas, body.to_vec().into(), None);
            steps.push((
                result.clone(),
                vm.gas_buckets(),
                ctx.gas.used(),
                ctx.gas.rebated(),
                ctx.logs().len(),
            ));
            result
        };
        let call = [PNIL as u8, CALLUSEPURE as u8, 0, 1, 2, 3, 4, RET as u8];
        assert_eq!(run(&mut ctx, &call).unwrap(), Value::U8(1));
        assert_eq!(run(&mut ctx, &call).unwrap(), Value::U8(1));
        ctx.begin_ast().unwrap();
        // Same revision and length. Only the edition hash changes.
        VMState::wrap(ctx.layer()).contract_set_sync_edition(&addr, &edition(P2));
        assert_eq!(run(&mut ctx, &call).unwrap(), Value::U8(2));
        ctx.end_ast(false).unwrap();
        assert_eq!(run(&mut ctx, &call).unwrap(), Value::U8(1));
        assert_eq!(
            run(
                &mut ctx,
                &[PNIL as u8, ACTION as u8, 1, P0 as u8, RET as u8]
            )
            .unwrap(),
            Value::U8(0)
        );
        assert_eq!(ctx.logs().len(), 1);
        let mut denied = edition(P1);
        denied.userfuncs = Default::default();
        denied
            .userfuncs
            .push(ContractUserFunc {
                sign: Fixed4::from([1, 2, 3, 4]),
                code_stuff: code(&[PNIL as u8, ACTION as u8, 1, RET as u8]),
                ..Default::default()
            })
            .unwrap();
        VMState::wrap(ctx.layer()).contract_set_sync_edition(&addr, &denied);
        let err = run(&mut ctx, &call).unwrap_err();
        assert_eq!(err.code, hvm::rt::ItrErrCode::ActDisabled.sys_code());
        assert_eq!(ctx.logs().len(), 1);
        assert!(steps[0].2 > steps[1].2 - steps[0].2);
        assert_eq!(steps[0].2, steps[3].2 - steps[2].2);
        steps
    }
    let backend = TestBackend::default();
    let actual = trace(backend.clone());
    assert_eq!(backend.prepared(), 11);
    assert_eq!(backend.prepared(), backend.dropped());
    #[cfg(feature = "builtin")]
    assert_eq!(actual, trace(hvm::Builtin));
    let fallback = TestBackend::new(true).unwrap().without_optimization();
    assert_eq!(trace(fallback.clone()), actual);
    assert_eq!(fallback.prepared(), fallback.fallbacks());
    assert_eq!(fallback.dropped(), fallback.prepared());
    assert!(TestBackend::new(false).is_err());
}

#[test]
fn nested_locals_and_pending_deadline_match() {
    for (slots, pending) in [(1, false), (2, false), (0, true)] {
        fn trace(
            backend: impl Executor,
            slots: u8,
            pending: bool,
        ) -> (sys::Ret<Value>, i64, hvm::gas::GasBuckets) {
            let mut raw = [7; Address::SIZE];
            raw[0] = 1u8;
            let addr =
                ContractAddress::from_addr(Address::from(raw), &test_address_policy()).unwrap();
            let mut ctx = TestContext::new(test_address_policy());
            ctx.env.tx.ty = 3;
            ctx.env.mode = if pending {
                ExecMode::Pending
            } else {
                ExecMode::Replay
            };
            ctx.env.tx.addrs = vec![addr.to_addr()];
            let mut cap = SpaceCap::new(0);
            cap.local_slot = 2;
            let mut vm = HvmConfig::bind(
                cap,
                GasExtra::default(),
                GasTable::new(0),
                hvm::HostTable::bind(&[hvm::hosts::host_specs()[0]], |_| {
                    Some(|_, _| unreachable!())
                })
                .unwrap(),
                backend,
                &ctx.params,
                test_address_policy(),
            )
            .unwrap()
            .create_vm();
            let mut sto = edition(P1);
            sto.userfuncs.as_mut()[0].code_stuff = code(&[ALLOC as u8, 1, P1 as u8, RET as u8]);
            VMState::wrap(ctx.layer()).contract_set_sync_edition(&addr, &sto);
            let (ledger, gas) = ctx.split();
            let body = if pending {
                vec![P0 as u8, RET as u8]
            } else {
                vec![
                    ALLOC as u8,
                    slots,
                    PNIL as u8,
                    CALLUSEPURE as u8,
                    0,
                    1,
                    2,
                    3,
                    4,
                    RET as u8,
                ]
            };
            let res = hvm::machine::with_sandbox_deadline(std::time::Instant::now(), || {
                vm.run_sandbox(ledger, gas, body.into(), None)
            });
            (res, ctx.gas.used(), vm.gas_buckets())
        }
        let expected = trace(TestBackend::default(), slots, pending);
        #[cfg(feature = "builtin")]
        assert_eq!(trace(hvm::Builtin, slots, pending), expected);
        if pending || slots == 2 {
            let code = if pending {
                hvm::rt::ItrErrCode::ExecutionDeadline
            } else {
                hvm::rt::ItrErrCode::OutOfStack
            };
            assert_eq!(expected.0.unwrap_err().code, code.sys_code());
        } else {
            assert_eq!(expected.0.unwrap(), Value::U8(1));
        }
    }
}

fn sandbox(
    backend: impl Executor,
    body: &[u8],
    budget: i64,
) -> (
    sys::Ret<Value>,
    i64,
    hvm::gas::GasBuckets,
    Option<hvm::diag::ExitObservation>,
) {
    let mut ctx = TestContext::new(test_address_policy());
    ctx.env.mode = ExecMode::Replay;
    ctx.gas = base::context::GasMeter::new(budget);
    let mut vm = HvmConfig::standalone(
        SpaceCap::new(0),
        GasExtra::default(),
        GasTable::new(0),
        backend,
        test_address_policy(),
    )
    .unwrap()
    .create_vm();
    vm.set_diag_level(hvm::diag::VmDiagLevel::Full);
    let (ledger, gas) = ctx.split();
    let res = vm.run_sandbox(ledger, gas, body.into(), None);
    (
        res,
        ctx.gas.used(),
        vm.gas_buckets(),
        vm.take_exit_observation(),
    )
}

#[test]
fn direct_loop_and_raw_faults_use_reached_byte_offsets() {
    use hvm::rt::ItrErrCode;
    let bad = (0..=255)
        .find(|b| Bytecode::try_from_u8(*b).is_err())
        .unwrap();
    let run = |body: &[u8], budget| {
        let backend = TestBackend::default();
        let actual = sandbox(backend.clone(), body, budget);
        assert_eq!(backend.positions(), [(0, 0)]);
        assert_eq!(backend.dropped(), 1);
        #[cfg(feature = "builtin")]
        assert_eq!(actual, sandbox(hvm::Builtin, body, budget));
        actual
    };
    // First BRS takes a back edge. Second BRS consumes false and falls through.
    let loop_body = [
        PFALSE as u8,
        PTRUE as u8,
        BRS as u8,
        254,
        P1 as u8,
        P2 as u8,
        ADD as u8,
        RET as u8,
        bad,
    ];
    assert_eq!(run(&loop_body, 100_000).0.unwrap(), Value::U8(3));
    // The jump lands inside the apparent operand of an unreachable PU8.
    let branch = [PTRUE as u8, BRS as u8, 1, PU8 as u8, P2 as u8, RET as u8];
    assert_eq!(run(&branch, 100_000).0.unwrap(), Value::U8(2));
    assert_eq!(run(&[P1 as u8], 100_000).0.unwrap(), Value::Nil);
    assert_eq!(run(&[END as u8, bad], 100_000).0.unwrap(), Value::Nil);
    for (code, expected, pc) in [
        (vec![NOP as u8, bad], ItrErrCode::InstInvalid, 1),
        (vec![PU8 as u8], ItrErrCode::CodeOverflow, 1),
        (vec![PBUF as u8, 2, 3], ItrErrCode::CodeOverflow, 2),
        (vec![PBUFL as u8, 0, 2, 3], ItrErrCode::CodeOverflow, 3),
    ] {
        let (err, _, _, diag) = run(&code, 100_000);
        assert_eq!(err.unwrap_err().code, expected.sys_code());
        assert_eq!(diag.unwrap().chain[0].frames[0].pc, pc);
    }
    let (err, _, _, _) = run(&[PBUF as u8, 3], 0);
    assert_eq!(err.unwrap_err().code, ItrErrCode::OutOfGas.sys_code());
}

#[test]
fn host_resume_child_splice_and_tail_have_distinct_image_lifetimes() {
    let backend = TestBackend::default();
    let mut ctx = TestContext::new(test_address_policy());
    ctx.env.tx.ty = 3;
    ctx.env.mode = ExecMode::Sync;
    let mut raw = [9; Address::SIZE];
    raw[0] = 1u8;
    let addr = ContractAddress::from_addr(Address::from(raw), &test_address_policy()).unwrap();
    ctx.env.tx.addrs = vec![addr.to_addr()];
    let mut vm = HvmConfig::bind(
        SpaceCap::new(0),
        GasExtra::default(),
        GasTable::new(0),
        hvm::HostTable::bind(&[hvm::hosts::host_specs()[0]], |_| Some(log_action)).unwrap(),
        backend.clone(),
        &ctx.params,
        test_address_policy(),
    )
    .unwrap()
    .create_vm();
    VMState::wrap(ctx.layer()).contract_set_sync_edition(&addr, &edition(P2));
    let mut run = |body: &[u8]| {
        let (ledger, gas) = ctx.split();
        vm.run_sandbox(ledger, gas, body.into(), None).unwrap()
    };
    assert_eq!(
        run(&[
            PNIL as u8,
            ACTION as u8,
            1,
            PNIL as u8,
            ACTION as u8,
            1,
            P1 as u8,
            RET as u8
        ]),
        Value::U8(1)
    );
    let call = [PNIL as u8, CALLUSEPURE as u8, 0, 1, 2, 3, 4];
    assert_eq!(
        run(&[&call[..], &[P1 as u8, ADD as u8, RET as u8]].concat()),
        Value::U8(3)
    );
    assert_eq!(run(&call), Value::U8(2));
    assert_eq!(
        run(&[
            PNIL as u8,
            CODE_CALL as u8,
            0,
            1,
            2,
            3,
            4,
            P0 as u8,
            RET as u8
        ]),
        Value::U8(2)
    );
    assert_eq!(ctx.logs().len(), 2);
    assert_eq!(
        backend.positions(),
        [
            (0, 0),
            (0, 3),
            (0, 6),
            (1, 0),
            (2, 0),
            (1, 7),
            (3, 0),
            (4, 0),
            (5, 0),
            (6, 0)
        ]
    );
    assert_eq!(backend.prepared(), 7);
    assert_eq!(backend.dropped(), 7);
}

#[test]
fn injected_call_returns_immediately_without_a_child_image() {
    #[derive(Default)]
    struct Injected(usize);
    impl hvm::tools::ExternalLib for Injected {
        fn height(&self) -> u64 {
            10
        }
        fn claims(&self, lib: u8) -> bool {
            lib == 0
        }
        fn external_call(
            &mut self,
            lib: u8,
            selector: [u8; 4],
            effect: u8,
            param: Value,
        ) -> sys::Ret<Value> {
            assert_eq!(
                (lib, selector, effect, param),
                (0, [1, 2, 3, 4], 2, Value::Nil)
            );
            self.0 += 1;
            Ok(Value::U8(2))
        }
        fn emit_log(&mut self, _: &str, _: &[u8]) {
            unreachable!()
        }
    }
    let backend = TestBackend::default();
    let mut vm = HvmConfig::standalone(
        SpaceCap::new(0),
        GasExtra::default(),
        GasTable::new(0),
        backend.clone(),
        test_address_policy(),
    )
    .unwrap()
    .create_vm();
    let mut ctx = TestContext::new(test_address_policy());
    let mut injected = Injected::default();
    let mut call = vec![PNIL as u8, CALLUSEPURE as u8, 0, 1, 2, 3, 4];
    for expected in [2, 3] {
        let (ledger, gas) = ctx.split();
        let out = vm
            .run_sandbox(ledger, gas, call.clone().into(), Some(&mut injected))
            .unwrap();
        assert_eq!(out, Value::U8(expected));
        call.extend([P1 as u8, ADD as u8, RET as u8]);
    }
    assert_eq!(injected.0, 2);
    assert_eq!(backend.positions(), [(0, 0), (1, 0), (1, 7)]);
    assert_eq!(backend.dropped(), 2);
}

#[test]
fn splice_ir_fee_failure_reports_new_site_without_preparing_it() {
    let mut raw = [7; Address::SIZE];
    raw[0] = 1u8;
    let addr = ContractAddress::from_addr(Address::from(raw), &test_address_policy()).unwrap();
    let mut ctx = TestContext::new(test_address_policy());
    ctx.env.tx.ty = 3;
    ctx.env.mode = ExecMode::Sync;
    ctx.env.tx.addrs = vec![addr.to_addr()];
    // PNIL + CODE_CALL cost 17, loading this contract costs 33.
    // The next unit is the IR format fee, before the replacement's first instruction.
    ctx.gas = base::GasMeter::new(50);
    let mut sto = ContractSto::default();
    sto.userfuncs
        .push(ContractUserFunc {
            sign: Fixed4::from([1, 2, 3, 4]),
            code_stuff: CodeStuff {
                conf: Uint1::from(1),
                data: BytesW2::from(vec![0x20, 0x00, 0xef]).unwrap(),
            },
            ..Default::default()
        })
        .unwrap();
    VMState::wrap(ctx.layer()).contract_set_sync_edition(&addr, &sto);
    let backend = TestBackend::default();
    let mut vm = HvmConfig::standalone(
        SpaceCap::new(0),
        GasExtra::default(),
        GasTable::new(0),
        backend.clone(),
        test_address_policy(),
    )
    .unwrap()
    .create_vm();
    vm.set_diag_level(hvm::diag::VmDiagLevel::Full);
    let body = [PNIL as u8, CODE_CALL as u8, 0, 1, 2, 3, 4];
    let (ledger, gas) = ctx.split();
    let error = vm
        .run_sandbox(ledger, gas, body.as_slice().into(), None)
        .unwrap_err();
    assert_eq!(error.code, hvm::rt::ItrErrCode::OutOfGas.sys_code());
    assert_eq!(ctx.gas.used(), 50);
    let observation = vm.take_exit_observation().unwrap();
    let frames = &observation.chain[0].frames;
    assert_eq!(frames.len(), 1);
    assert_eq!(frames[0].pc, 0);
    assert_eq!(frames[0].sign, Some([1, 2, 3, 4]));
    assert_eq!(backend.positions(), [(0, 0)]);
    assert_eq!(backend.prepared(), 1);
    assert_eq!(backend.dropped(), 1);
}

fn test_address_policy() -> chain_policy::ChainPolicy {
    hvm_address::VmPolicy::bind_versions(
        chain_policy::ChainPolicy::from_bits(35, chain_policy::Signer::ReservedLow32(0)).unwrap(),
        1,
        5,
    )
    .unwrap()
}
