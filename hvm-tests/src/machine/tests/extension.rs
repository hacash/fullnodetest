//! Transaction behavior at the extension boundary, including errors before entry.
use super::*;
use base::action::TransferAsset;
use base::{AccountOperation, ResolvedTransfer, TxExtension};
use vmwire::contract::{ContractDeploy, ContractMainCall, ContractUpdate, P2SHScriptProve};

fn transfer(from: Address, to: Address) -> ResolvedTransfer {
    ResolvedTransfer {
        from,
        to,
        asset: TransferAsset::Hac(Amount::zhu(1)),
        action_kind: 1,
    }
}

#[test]
fn scriptmh_authorize_and_contract_only_receive() {
    use HookSide::*;
    let key = main_addr();
    let mut script = [0u8; Address::SIZE];
    script[0] = 5u8;
    let script = Address::from(script);
    let contract = caddr_bytes(1);
    let plan = |from, to| {
        hook_plan(&transfer(from, to), &crate::test_address_policy())
            .unwrap()
            .collect::<Vec<_>>()
    };
    assert_eq!(plan(script, key), [Authorize]);
    assert_eq!(plan(script, contract), [Authorize, Receive]);
    assert_eq!(plan(contract, contract), [Authorize, Receive]);
    assert_eq!(plan(key, contract), [Receive]);
    assert!(plan(key, script).is_empty());
}

#[test]
fn unknown_payer_is_rejected_before_entry_or_receipt() {
    let expected = sys::errf!("no payment authorizer for address version 2");
    let mut bytes = [0; Address::SIZE];
    bytes[0] = 2;
    let op = AccountOperation::Transfer(transfer(Address::from(bytes), caddr_bytes(1)));
    let mut ctx = sync_ctx();
    let mut tx = HvmTx::new(test_config());
    let (ledger, gas) = ctx.split();
    assert_eq!(tx.on_account_op(ledger, gas, &op).unwrap_err(), expected);
    let err = ctx.session_with(&mut tx).run_ast(|s| {
        let (ledger, gas, ext) = s.split();
        ledger.emit_log("child", b"rollback");
        ext.on_account_op(ledger, gas, &op)
    });
    assert_eq!(err.unwrap_err(), expected);
    assert!(ctx.logs().is_empty());
    assert!(tx.is_cold());
    let (ledger, gas) = ctx.split();
    let err = tx
        .machine()
        .entry(ledger, gas)
        .run_account_op(1, &op, None)
        .unwrap_err();
    assert_eq!(err.0, vmwire::rt::ItrErrCode::ActCallError);
    assert!(err.1.contains(&expected.msg));
    assert_eq!(ctx.gas.used(), 0);
}

#[test]
fn ordinary_transfers_scopes_and_finalization_remain_cold() {
    let mut ctx = sync_ctx();
    ctx.env.tx.ty = 2;
    let mut tx = HvmTx::new(test_config());
    tx.begin_scope().unwrap();
    let (ledger, gas) = ctx.split();
    tx.on_account_op(
        ledger,
        gas,
        &AccountOperation::Transfer(transfer(main_addr(), main_addr())),
    )
    .unwrap();
    tx.end_scope(Err(sys::ErrorKind::Revert)).unwrap();
    let (ledger, gas) = ctx.split();
    tx.after_actions(ledger, gas).unwrap();
    assert!(tx.is_cold());
    assert_eq!(ctx.gas().used(), 0);
    let (ledger, gas) = ctx.split();
    let err = tx
        .on_account_op(
            ledger,
            gas,
            &AccountOperation::Transfer(transfer(caddr_bytes(1), main_addr())),
        )
        .unwrap_err();
    assert_eq!(
        err.msg,
        "current transaction type 2 too low for vm entry, requires at least 3"
    );
    assert!(tx.is_cold());
}

fn proof() -> P2SHScriptProve {
    P2SHScriptProve {
        argvkey: BytesW2::from(b"sig".to_vec()).unwrap(),
        adrlibs: ContractAddrListW1::from(vec![]).unwrap(),
        codeconf: Uint1::from(0u8),
        lockbox: BytesW2::from(vec![0xef]).unwrap(),
        merkels: MerkelStuffs::from(vec![]).unwrap(),
        marks: Fixed2::default(),
    }
}

#[test]
fn proof_survives_cold_and_warm_reverts_but_not_a_new_transaction() {
    let mut ctx = sync_ctx();
    let mut tx = HvmTx::new(test_config());
    tx.begin_scope().unwrap();
    let proof = proof();
    let (ledger, gas) = ctx.split();
    crate::prove(&proof, ledger, gas, &mut tx).unwrap();
    assert!(!tx.is_cold());
    tx.machine().runtime.warm.log_bytes_total = 1;
    tx.begin_scope().unwrap();
    tx.machine().runtime.warm.log_bytes_total += 2;
    for _ in 0..2 {
        tx.end_scope(Err(sys::ErrorKind::Revert)).unwrap();
        assert_eq!(tx.machine().runtime.warm.log_bytes_total, 3);
        assert_eq!(tx.machine().runtime.witnesses.len(), 1);
    }
    let (ledger, gas) = ctx.split();
    let error = crate::prove(&proof, ledger, gas, &mut tx).unwrap_err();
    assert!(error.is(sys::codes::ALREADY_REGISTERED));
    let (ledger, gas) = ctx.split();
    crate::prove(&proof, ledger, gas, &mut HvmTx::new(test_config())).unwrap();
}

#[test]
fn marks_rules_match_the_old_modes() {
    let dirty_deploy = ContractDeploy {
        protocol_cost: Amount::zero(),
        nonce: Uint4::from(1),
        construct_argv: BytesW2::default(),
        marks: Fixed4::from([1u8, 0, 0, 0]),
        contract: ContractSto::default(),
    };
    let dirty_update = ContractUpdate {
        address: caddr_bytes(2),
        protocol_cost: Amount::zero(),
        marks: Fixed2::from([1, 0]),
        edit: vmwire::rt::ContractEdit {
            new_revision: Uint2::from(1),
            inherit_add: ContractAddrListW1::from(vec![]).unwrap(),
            inherit_replace_at: vmwire::rt::ContractAddrReplaceAtList::from(vec![]).unwrap(),
            library_add: ContractAddrListW1::from(vec![]).unwrap(),
            library_replace_at: vmwire::rt::ContractAddrReplaceAtList::from(vec![]).unwrap(),
            abstcalls: vmwire::rt::ContractAbstCallList::from(vec![]).unwrap(),
            userfuncs: vmwire::rt::ContractUserFuncList::from(vec![]).unwrap(),
            calcfuncs: vmwire::rt::ContractCalcFuncList::from(vec![]).unwrap(),
        },
    };
    let dirty_call = ContractMainCall {
        marks: Fixed3::from([0u8, 0, 1]),
        codeconf: Uint1::from(0u8),
        codes: BytesW2::from(vec![0xef]).unwrap(),
    };
    let mut dirty_prove = proof();
    dirty_prove.marks = Fixed2::from([0, 1]);
    for mode in [ExecMode::Rebuild, ExecMode::Replay, ExecMode::Sync] {
        let mut ctx = sync_ctx();
        ctx.env.mode = mode;
        // An old transaction exposes the next check when sync skips a marks check.
        ctx.env.tx.ty = 2;
        let mut tx = HvmTx::new(test_config());
        let expected = if mode == ExecMode::Sync {
            "current transaction type 2 too low for vm entry, requires at least 3"
        } else {
            "marks bytes invalid"
        };
        let (ledger, mut gas) = ctx.split();
        assert_eq!(
            crate::deploy(&dirty_deploy, ledger, gas.reborrow(), &mut tx)
                .unwrap_err()
                .msg,
            expected
        );
        assert_eq!(
            crate::update(&dirty_update, ledger, gas.reborrow(), &mut tx)
                .unwrap_err()
                .msg,
            expected
        );
        assert_eq!(
            crate::main_call(&dirty_call, ledger, gas.reborrow(), &mut tx)
                .unwrap_err()
                .msg,
            "marks bytes format invalid"
        );
        assert_eq!(
            crate::prove(&dirty_prove, ledger, gas, &mut tx)
                .unwrap_err()
                .msg,
            "marks bytes format invalid"
        );
        assert!(tx.is_cold());
    }
}

#[test]
fn diagnostics_keep_spent_gas_but_discard_reverted_failure() {
    use crate::diag::VmDiagLevel;
    let mut ctx = sync_ctx();
    let mut tx = HvmTx::new(test_config());
    tx.set_diag_level(VmDiagLevel::Full);
    let observe = tx.observe();
    let run = |tx: &mut HvmTx, ctx: &mut TestContext, v| {
        let (ledger, gas) = ctx.split();
        let call = ContractMainCall {
            marks: Fixed3::default(),
            codeconf: Uint1::from(0),
            codes: BytesW2::from(vec![
                if v == 0 {
                    Bytecode::PFALSE
                } else {
                    Bytecode::PTRUE
                } as u8,
                Bytecode::RET as u8,
            ])
            .unwrap(),
        };
        crate::main_call(&call, ledger, gas, tx)
    };
    run(&mut tx, &mut ctx, 0).unwrap();
    let accepted = tx.machine().gas_buckets();
    tx.begin_scope().unwrap();
    let err = run(&mut tx, &mut ctx, 2).unwrap_err();
    assert!(err.is_revert());
    let failed = observe.take();
    assert_eq!(failed.failure, Some(err));
    assert!(failed.exit.is_some());
    assert_eq!(failed.gas, tx.machine().gas_buckets());
    assert_eq!(failed.successful_call_gas, accepted);
    assert!(tx.machine().gas_buckets().total() > accepted.total());
    tx.end_scope(Err(sys::ErrorKind::Revert)).unwrap();

    tx.begin_scope().unwrap();
    run(&mut tx, &mut ctx, 2).unwrap_err();
    tx.end_scope(Err(sys::ErrorKind::Revert)).unwrap();
    let restored = observe.take();
    assert!(restored.failure.is_none() && restored.exit.is_none());
    assert_eq!(
        restored.gas,
        tx.machine().gas_buckets().checked_sub(failed.gas).unwrap()
    );
    assert!(restored.gas.total() > 0);
    assert_eq!(restored.successful_call_gas.total(), 0);
    assert_eq!(observe.take().gas.total(), 0);
}

/// Exercise the registered Ext-A function pointer on the same account operations
/// that the transaction dispatcher supplies. The two paths differ in error
/// wrapping but must stop on the same hook and visit the same contracts.
#[test]
fn permission_order_matches_reentry_for_all_transfer_assets() {
    use AbstCall::*;
    use field::{AssetAmt, DiamondName, DiamondNameListMax200, Fold64, Satoshi};
    fn asset(tag: u8) -> (TransferAsset, AbstCall, AbstCall) {
        match tag {
            1 => (TransferAsset::Hac(Amount::zhu(9)), PermitHAC, PayableHAC),
            2 => (TransferAsset::Sat(Satoshi::from(7)), PermitSAT, PayableSAT),
            3 => (
                TransferAsset::Diamond(
                    DiamondNameListMax200::from(vec![DiamondName::from(*b"WTYUIA")]).unwrap(),
                ),
                PermitHACD,
                PayableHACD,
            ),
            4 => (
                TransferAsset::Asset(AssetAmt {
                    serial: Fold64::from(11).unwrap(),
                    amount: Fold64::from(9).unwrap(),
                }),
                PermitAsset,
                PayableAsset,
            ),
            _ => unreachable!(),
        }
    }
    fn op(tag: u8) -> AccountOperation {
        AccountOperation::Transfer(ResolvedTransfer {
            asset: asset(tag).0,
            ..transfer(caddr_bytes(1), caddr_bytes(2))
        })
    }
    fn host(_: &mut dyn base::Ledger, body: &[u8]) -> sys::Ret<base::ActOut> {
        let &[tag] = body else {
            panic!("one-byte body expected")
        };
        Ok(base::ActOut {
            gas: 0,
            ret: vec![],
            op: Some(op(tag)),
        })
    }
    let shared = HvmConfig::bind(
        SpaceCap::new(0),
        GasExtra::default(),
        GasTable::new(0),
        crate::HostTable::assemble(None, |_| Some(host)).unwrap(),
        crate::Builtin,
        &sync_ctx().params,
        crate::test_address_policy(),
    )
    .unwrap();
    for tag in 1..=4 {
        let (_, permit, payable) = asset(tag);
        for (sender, receiver) in [(11, 12), (0, 12), (1, 12), (0, 1), (0, 0)] {
            for reenter in [false, true] {
                let mut tx = HvmTx::new(shared.clone());
                let mut ctx = sync_ctx();
                for (num, selector, code) in [(1, permit, sender), (2, payable, receiver)] {
                    let mut sto = ContractSto::default();
                    let addr =
                        ContractAddress::from_addr(caddr_bytes(num), &crate::test_address_policy())
                            .unwrap();
                    sto.abstcalls
                        .push(abstfunc(
                            selector.as_u8(),
                            &if code == 1 {
                                vec![Bytecode::PTRUE as u8, Bytecode::RET as u8]
                            } else {
                                vec![Bytecode::PU8 as u8, code, Bytecode::RET as u8]
                            },
                        ))
                        .unwrap();
                    VMState::wrap(ctx.layer()).contract_set_sync_edition(&addr, &sto);
                }
                let (ledger, gas) = ctx.split();
                let result = if reenter {
                    let call = ContractMainCall {
                        marks: Fixed3::default(),
                        codeconf: Uint1::from(0),
                        codes: BytesW2::from(vec![
                            Bytecode::PBUF as u8,
                            1,
                            tag,
                            Bytecode::ACTION as u8,
                            1,
                            Bytecode::END as u8,
                        ])
                        .unwrap(),
                    };
                    crate::main_call(&call, ledger, gas, &mut tx).map(|_| ())
                } else {
                    tx.on_account_op(ledger, gas, &op(tag))
                };
                if sender != 0 || receiver != 0 {
                    let err = result.unwrap_err();
                    let label = if sender != 0 { permit } else { payable };
                    let status = if sender != 0 { sender } else { receiver };
                    assert_eq!(err.is_revert(), status == 1, "{err:?}");
                    assert!(err.msg.contains(&format!("{label:?}")), "{err:?}");
                } else {
                    result.unwrap();
                }
                let warm = &tx.machine().runtime.warm.contracts;
                assert!(
                    warm.contains_key(
                        &ContractAddress::from_addr(caddr_bytes(1), &crate::test_address_policy())
                            .unwrap()
                    )
                );
                assert_eq!(
                    warm.contains_key(
                        &ContractAddress::from_addr(caddr_bytes(2), &crate::test_address_policy())
                            .unwrap()
                    ),
                    sender == 0
                );
                assert_eq!(ctx.exec_from(), ExecFrom::Top);
            }
        }
    }
}

#[test]
fn host_return_requires_exact_catalog_type() {
    fn malformed(_: &mut dyn base::Ledger, body: &[u8]) -> sys::Ret<base::ActOut> {
        assert!(body.is_empty());
        Ok(base::ActOut {
            gas: 0,
            ret: vec![0; 7],
            op: None,
        })
    }
    let mut ctx = sync_ctx();
    let shared = HvmConfig::bind(
        SpaceCap::new(0),
        GasExtra::default(),
        GasTable::new(0),
        crate::HostTable::assemble(None, |_| Some(malformed)).unwrap(),
        crate::Builtin,
        &ctx.params,
        crate::test_address_policy(),
    )
    .unwrap();
    let mut tx = HvmTx::new(shared);
    let (ledger, gas) = ctx.split();
    let call = ContractMainCall {
        marks: Fixed3::default(),
        codeconf: Uint1::from(0),
        codes: BytesW2::from(vec![Bytecode::ACTENV as u8, 1, Bytecode::RET as u8]).unwrap(),
    };
    let error = crate::main_call(&call, ledger, gas, &mut tx).unwrap_err();
    assert_eq!(
        error.code,
        vmwire::rt::ItrErrCode::CastParamFail.sys_code(),
        "{error:?}"
    );
    assert!(error.msg.contains("U64"));
}

/// A different program runner receives the prepared main body and its reentrant
/// callback. HVM still resolves the contract, checks returns and charges entries.
#[test]
fn alternate_backend_keeps_entry_and_rollback_semantics() {
    use crate::hosts::HostTable;
    use Bytecode::*;
    let backend = hvm_test_backend::TestBackend::default();
    fn transfer_action(ledger: &mut dyn base::Ledger, _: &[u8]) -> sys::Ret<base::ActOut> {
        assert_eq!(ledger.exec_from(), ExecFrom::Call);
        ledger.emit_log("alternate", b"permit");
        Ok(base::ActOut {
            gas: 1,
            ret: vec![],
            op: Some(AccountOperation::Transfer(transfer(
                caddr_bytes(1),
                main_addr(),
            ))),
        })
    }
    let mut ctx = sync_ctx();
    let mut sto = ContractSto::default();
    sto.abstcalls
        .push(abstfunc(
            AbstCall::PermitHAC.as_u8(),
            &[P0 as u8, RET as u8],
        ))
        .unwrap();
    let addr = ContractAddress::from_addr(caddr_bytes(1), &crate::test_address_policy()).unwrap();
    VMState::wrap(ctx.layer()).contract_set_sync_edition(&addr, &sto);
    let gst = GasExtra::default();
    let config = HvmConfig::bind(
        SpaceCap::new(0),
        gst,
        GasTable::new(0),
        HostTable::bind(&[crate::hosts::host_specs()[0]], |_| Some(transfer_action)).unwrap(),
        backend.clone(),
        &ctx.params,
        crate::test_address_policy(),
    )
    .unwrap();
    let mut tx = HvmTx::new(config);
    let act = |op| ContractMainCall {
        marks: Fixed3::default(),
        codeconf: Uint1::from(0),
        codes: BytesW2::from(vec![PNIL as u8, ACTION as u8, 1, op as u8, RET as u8]).unwrap(),
    };
    let err = ctx
        .session_with(&mut tx)
        .run_ast(|s| {
            let (ledger, gas, tx) = s.split();
            crate::main_call(&act(PTRUE), ledger, gas, tx)
        })
        .unwrap_err();
    assert!(err.is_revert() && err.msg.contains("main call return error code 1"));
    assert!(ctx.logs().is_empty());
    assert_eq!(ctx.gas.rebated(), 0);
    let cold = ctx.gas.used();
    let (ledger, gas) = ctx.split();
    crate::main_call(&act(P0), ledger, gas, &mut tx).unwrap();
    assert_eq!(ctx.logs().len(), 1);
    assert_eq!(ctx.logs()[0].topic, "alternate");
    assert_eq!(ctx.exec_from(), ExecFrom::Top);
    assert_eq!(ctx.gas.rebated(), 0);
    assert_eq!(backend.prepared(), 4);
    assert_eq!(backend.dropped(), 4);
    let warm = ctx.gas.used() - cold;
    let table = GasTable::new(0);
    let instructions = [PNIL, ACTION, P0, RET, P0, RET]
        .iter()
        .map(|op| table.gas(*op as u8))
        .sum::<i64>();
    assert_eq!(
        warm,
        gst.main_call_base + gst.abst_call_base + instructions + 1
    );
    assert_eq!(
        cold - warm,
        gst.new_contract_load + gst.contract_bytes(sto.calc_edition().raw_size.uint() as usize)
    );
    assert_eq!(tx.machine().gas_buckets().total(), ctx.gas.used());
}

#[test]
fn custom_roles_do_not_authorize_unmapped_senders() {
    use HookSide::*;
    let bits = (1 << 2) | (1 << 7) | (1 << 8) | (1 << 9);
    let a = hvm_address::VmPolicy::bind_versions(
        chain_policy::ChainPolicy::from_bits(bits, chain_policy::Signer::ReservedLow32(7)).unwrap(),
        8,
        9,
    )
    .unwrap();
    let b = hvm_address::VmPolicy::bind_versions(
        chain_policy::ChainPolicy::from_bits(bits, chain_policy::Signer::ReservedLow32(9)).unwrap(),
        7,
        8,
    )
    .unwrap();
    let plan = |from, to, p| {
        hook_plan(
            &transfer(Address::from([from; 21]), Address::from([to; 21])),
            p,
        )
        .map(|i| i.collect::<Vec<_>>())
    };
    assert_eq!(plan(7, 8, &a).unwrap(), [Receive]);
    assert_eq!(plan(7, 8, &b).unwrap(), [Authorize]);
    assert_eq!(plan(9, 8, &a).unwrap(), [Authorize, Receive]);
    assert!(plan(7, 2, &a).unwrap().is_empty());
    assert!(plan(2, 8, &a).is_err());
    assert!(plan(0, 8, &a).is_err());
}
