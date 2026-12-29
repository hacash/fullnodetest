use super::*;
use base::ActOut;

#[test]
fn runtime_host_admission_and_frame_context() {
    use crate::rt::{CodeStuff, ContractAddrListW1, ContractUserFunc};
    use field::{BytesW2, Fixed1, Fixed3, Fixed4, Uint1};
    use std::sync::Mutex;

    struct RecordingBridge {
        policy: ExtPolicy,
        calls: Arc<Mutex<Vec<(HostFrame, Vec<u8>)>>>,
    }

    impl crate::testutil::TestBridge for RecordingBridge {
        fn ext_spec(&self, kind: u16) -> Ret<Option<ExtSpec>> {
            assert_eq!(kind, 0x003f);
            Ok(Some(ExtSpec {
                policy: self.policy,
                ret: ValueTy::Nil,
            }))
        }

        fn ext_call(
            &self,
            _: &mut dyn Ledger,
            frame: &HostFrame,
            kind: u16,
            body: &[u8],
        ) -> Ret<ActOut> {
            assert_eq!(kind, 0x003f);
            self.calls.lock().unwrap().push((*frame, body.to_vec()));
            Ok(ActOut {
                gas: 17,
                ret: Vec::new(),
                op: None,
            })
        }
    }

    let anchor =
        ContractAddress::from_addr(crate::testutil::contract(41), &crate::test_address_policy())
            .unwrap();
    let owner =
        ContractAddress::from_addr(crate::testutil::contract(42), &crate::test_address_policy())
            .unwrap();
    let sign = [1, 2, 3, 4];
    let wrapper_sign = [5, 6, 7, 8];
    // PBUF (a claimed address), ACTION, END. The body claims the anchor
    // even at the main entry, where there is no current contract.
    let mut host_body = vec![Bytecode::PBUF as u8, Address::SIZE as u8];
    let claim = anchor.to_addr().encode();
    host_body.extend_from_slice(&claim);
    host_body.extend_from_slice(&[Bytecode::ACTION as u8, 0x3f, Bytecode::END as u8]);

    let mut anchor_sto = ContractSto::default();
    anchor_sto.inherit = ContractAddrListW1::from(vec![owner]).unwrap();
    let mut wrapper_body = vec![Bytecode::CALLTHIS as u8];
    wrapper_body.extend_from_slice(&sign);
    wrapper_body.push(Bytecode::END as u8);
    anchor_sto
        .userfuncs
        .push(ContractUserFunc {
            sign: Fixed4::from(wrapper_sign),
            mark: Fixed3::default(),
            fncnf: Fixed1::from([vmwire::rt::FN_CONF_EXTERNAL]),
            pmdf: FuncArgvTypes::from_types(None, vec![]).unwrap(),
            code_stuff: CodeStuff {
                conf: Uint1::from(0u8),
                data: BytesW2::from(wrapper_body).unwrap(),
            },
        })
        .unwrap();
    let mut owner_sto = ContractSto::default();
    owner_sto
        .userfuncs
        .push(ContractUserFunc {
            sign: Fixed4::from(sign),
            mark: Fixed3::default(),
            fncnf: Fixed1::from([vmwire::rt::FN_CONF_EXTERNAL]),
            pmdf: FuncArgvTypes::from_types(None, vec![]).unwrap(),
            code_stuff: CodeStuff {
                conf: Uint1::from(0u8),
                data: BytesW2::from(host_body.clone()).unwrap(),
            },
        })
        .unwrap();

    for (policy, admits_nested_edit, admits_nested_view) in [
        (ExtPolicy::Any, true, true),
        (ExtPolicy::ViewOnly, true, true),
        (ExtPolicy::TopOnly, false, false),
        (ExtPolicy::EditOnly, true, false),
    ] {
        let mut ctx = TestContext::new(crate::test_address_policy());
        ctx.env.tx.addrs = vec![anchor.to_addr()];
        let root_context = ctx.env.tx.main;
        let mut state = VMState::wrap(ctx.layer());
        state.contract_set_sync_edition(&anchor, &anchor_sto);
        state.contract_set_sync_edition(&owner, &owner_sto);
        let recorded = Arc::new(Mutex::new(Vec::new()));
        let bridge = HostTable::fixture(RecordingBridge {
            policy,
            calls: recorded.clone(),
        });
        let (ledger, gas) = ctx.split();
        let mut runtime = Runtime::new(&SpaceCap::new(0), crate::test_address_policy());
        let mut vm = VmEntry::fixture(
            ledger,
            gas,
            &bridge,
            &mut runtime,
            crate::rt::EntryKind::Main,
        );

        assert_eq!(vm.main_call_raw(arc(&host_body)).unwrap(), Value::Nil);
        assert_eq!(
            recorded.lock().unwrap().pop(),
            Some((
                HostFrame {
                    context_addr: root_context,
                    this_contract: None,
                    code_contract: None,
                    exec: ExecCtx::main(),
                },
                claim.clone(),
            ))
        );

        for (effect, allowed) in [
            (EffectMode::Edit, admits_nested_edit),
            (EffectMode::View, admits_nested_view),
            (EffectMode::Pure, false),
        ] {
            let mut caller = vec![Bytecode::P0 as u8, Bytecode::CALL as u8];
            caller.extend(vmwire::rt::callsite::encode_call_body(
                CallTarget::Ext(0),
                effect,
                sign,
            ));
            caller.push(Bytecode::END as u8);
            let result = vm.main_call_raw(Arc::new(caller));
            let mut calls = recorded.lock().unwrap();
            if allowed {
                assert_eq!(result.unwrap(), Value::Nil);
                assert_eq!(
                    calls.pop(),
                    Some((
                        HostFrame {
                            context_addr: anchor.to_addr(),
                            this_contract: Some(anchor),
                            code_contract: Some(owner),
                            exec: ExecCtx::new(EntryKind::Main, effect, 1),
                        },
                        claim.clone(),
                    ))
                );
            } else {
                assert_eq!(result.unwrap_err().0, ItrErrCode::ActDisabled);
            }
            assert!(calls.is_empty(), "{policy:?} in {effect:?}");
        }

        // Enter the anchor, then invoke the inherited host body via
        // CALLTHIS, which preserves the contract context.
        let mut caller = vec![Bytecode::P0 as u8, Bytecode::CALLEXT as u8, 0];
        caller.extend_from_slice(&wrapper_sign);
        caller.push(Bytecode::END as u8);
        let result = vm.main_call_raw(Arc::new(caller));
        let mut calls = recorded.lock().unwrap();
        if admits_nested_edit {
            assert_eq!(result.unwrap(), Value::Nil);
            assert_eq!(
                calls.pop(),
                Some((
                    HostFrame {
                        context_addr: anchor.to_addr(),
                        this_contract: Some(anchor),
                        code_contract: Some(owner),
                        exec: ExecCtx::new(EntryKind::Main, EffectMode::Edit, 2),
                    },
                    claim.clone(),
                ))
            );
        } else {
            assert_eq!(result.unwrap_err().0, ItrErrCode::ActDisabled);
        }
        assert!(calls.is_empty(), "{policy:?} in CALLTHIS");
    }
}

/// ACTENV pushes the bridge return (view/env shape); ACTION pops the
/// body and does not push.
#[test]
fn host_actions_stack_convention() {
    // PBUF x ACTENV id1 RET: ACTENV takes no body; ret pushed.
    let codes = [0x22u8, 0x02, 0xde, 0xad, 0x07, 0x01, 0xee];
    verify::verify_bytecodes(&codes).unwrap();
    let bridge = StdArc::new(FakeBridge::new(vec![(1, Reply::Value(Value::U64(42)))]));
    let mut host = mk_host(bridge.clone());
    let out = run_body(&mut host, arc(&codes), None, EffectMode::View).unwrap();
    assert_eq!(out, Value::U64(42));
    let calls = bridge.calls();
    assert_eq!(calls.len(), 1);
    assert!(calls[0].params.is_empty(), "ACTENV carries no body");

    // ACTVIEW pops the body.
    let codes = [0x25u8, 0x06, 0x01, 0xee]; // P1 ACTVIEW id1 RET
    verify::verify_bytecodes(&codes).unwrap();
    let bridge = StdArc::new(FakeBridge::new(vec![(1, Reply::Value(Value::U64(7)))]));
    let mut host = mk_host(bridge.clone());
    let out = run_body(&mut host, arc(&codes), None, EffectMode::View).unwrap();
    assert_eq!(out, Value::U64(7));
    assert_eq!(bridge.calls()[0].params, vec![1]);

    // ACTION: pops the body, no push (RET after ACTION returns nil via END).
    let codes = [0x25u8, 0x00, 0x01, 0xef]; // P1 ACTION id1 END
    verify::verify_bytecodes(&codes).unwrap();
    let bridge = StdArc::new(FakeBridge::new(vec![(1, Reply::Value(Value::U64(0)))]));
    let mut host = mk_host(bridge);
    let out = run_body(&mut host, arc(&codes), None, EffectMode::Edit).unwrap();
    assert_eq!(out, Value::Nil, "END settles the Nil face");
}
