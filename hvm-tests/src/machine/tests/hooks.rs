use super::*;

/// The proof registers the script address, library list, lockbox and witness.
#[test]
fn p2sh_prove_leg_registers_unlock_record() {
    let mut ctx = sync_ctx();
    let libs = ContractAddrListW1::from(vec![
        vmwire::rt::ContractAddress::from_addr(caddr_bytes(4), &crate::test_address_policy())
            .unwrap(),
    ])
    .unwrap();
    let merkels = MerkelStuffs::from(vec![PosiHash {
        posi: Uint1::from(1u8),
        hash: field::Hash::from(sys::calculate_hash(b"sib")),
    }])
    .unwrap();
    // The HAC authorize ABI still supplies five parameters. LENGTH;
    // PU8 5; NEQ; RET accepts exactly that tuple length.
    let lockbox = vec![0x60, 0x20, 5, 0xa3, 0xee];
    let argvkey = b"sig".to_vec();
    let req = P2SHScriptProve {
        marks: Fixed2::default(),
        argvkey: BytesW2::from(argvkey.clone()).unwrap(),
        adrlibs: libs.clone(),
        codeconf: Uint1::from(0),
        lockbox: BytesW2::from(lockbox.clone()).unwrap(),
        merkels: merkels.clone(),
    };
    let mut vm = machine();
    vm.p2sh_script_prove(&req).unwrap();

    let codeconf = CodeConf::parse(0).unwrap();
    let calc = vmwire::rt::calc_scriptmh_from_lockbox(
        &libs,
        codeconf,
        &lockbox,
        &merkels,
        &crate::test_address_policy(),
    )
    .unwrap();
    let unlock = vm
        .runtime
        .witnesses
        .get(&calc.address)
        .expect("unlock registered");
    assert_eq!(unlock.codeconf, 0);
    assert_eq!(unlock.witness, argvkey);
    let stuff = unlock.stuff.as_slice();
    let mut expect_stuff = calc.address.as_bytes().to_vec();
    expect_stuff.extend(libs.encode());
    expect_stuff.extend_from_slice(&lockbox);
    assert_eq!(stuff, expect_stuff.as_slice());
    assert_eq!(vm.runtime.witnesses.len(), 1);
    assert!(machine().runtime.witnesses.is_empty());

    ctx.set_exec_from(ExecFrom::Ast);
    let out = hook_vm(
        &mut vm,
        &mut ctx,
        base::action::ResolvedTransfer {
            from: calc.address,
            to: main_addr(),
            asset: base::action::TransferAsset::Hac(Amount::zhu(1)),
            action_kind: 1,
        },
        HookSide::Authorize,
    )
    .unwrap();
    assert!(out > vm.config.gst.p2sh_call_base as u64);
    assert_eq!(ctx.exec_from(), ExecFrom::Ast);

    for op in [Bytecode::PTRUE, Bytecode::P1] {
        let code = vec![op as u8, Bytecode::RET as u8];
        let owner = vmwire::rt::calc_scriptmh_from_lockbox(
            &libs,
            CodeConf::parse(0).unwrap(),
            &code,
            &merkels,
            &crate::test_address_policy(),
        )
        .unwrap()
        .address;
        let mut script = req.clone();
        script.lockbox = BytesW2::from(code).unwrap();
        vm.p2sh_script_prove(&script).unwrap();
        let err = hook_vm(
            &mut vm,
            &mut ctx,
            base::action::ResolvedTransfer {
                from: owner,
                to: main_addr(),
                asset: base::action::TransferAsset::Hac(Amount::zhu(1)),
                action_kind: 1,
            },
            HookSide::Authorize,
        )
        .unwrap_err();
        assert_eq!(err.is_revert(), op == Bytecode::PTRUE, "{err:?}");
        assert!(err.msg.contains("return error code 1"), "{err:?}");
    }

    // A non-TOP origin rejects (old ExecFrom guard).
    ctx.set_exec_from(ExecFrom::Call);
    let (ledger, gas) = ctx.split();
    let e = crate::prove(&req, ledger, gas, &mut HvmTx::new(test_config())).unwrap_err();
    assert!(e.msg.contains("TOP context"), "got {}", e.msg);
}

/// Deferred callback lifecycle through the transaction machine: a PermitHAC hook
/// creates an intent and registers `defer(handle)`; the callback survives
/// in the shared transaction volatile state and the deferred phase runs
/// the contract's `AbstCall::Deferred` hook with the saved intent scope
/// (`intent_bound` reports true and is stored).
#[test]
fn deferred_permit_hook_runs_after_phase_with_intent_scope() {
    let mut ctx = sync_ctx();
    let mut sto = vmwire::rt::ContractSto::default();
    // PermitHAC: PBUF "k" -> NTCTL intent_new -> NTCTL defer -> RET.
    let permit_body = [
        0x22u8, 0x01, b'k', // PBUF "k"
        0x09, 0x15, // NTCTL intent_new
        0x09, 0x01, // NTCTL defer
        0xee, // RET
    ];
    sto.abstcalls
        .push(abstfunc(AbstCall::PermitHAC.as_u8(), &permit_body))
        .unwrap();
    // Deferred: PBUF "b" -> PNIL -> NTCTL intent_bound -> SPUT -> PNIL -> RET.
    let deferred_body = [
        0x22u8, 0x01, b'b', // PBUF "b"
        0x28, // PNIL
        0x09, 0x1a, // NTCTL intent_bound (idx 26)
        0x96, // SPUT
        0x28, // PNIL
        0xee, // RET
    ];
    sto.abstcalls
        .push(abstfunc(AbstCall::Deferred.as_u8(), &deferred_body))
        .unwrap();
    let req = deploy_req(9, sto, Amount::zero(), vec![]);
    let caddr = vmwire::rt::ContractAddress::calculate(
        &main_addr(),
        &Uint4::from(9),
        &crate::test_address_policy(),
    )
    .unwrap();
    let mut deploy_tx = HvmTx::new(test_config());
    let (ledger, gas) = ctx.split();
    crate::deploy(&req, ledger, gas, &mut deploy_tx).unwrap();

    use base::{AccountOperation, ResolvedTransfer, TransferAsset, TxExtension};
    let op = AccountOperation::Transfer(ResolvedTransfer {
        from: caddr.to_addr(),
        to: main_addr(),
        asset: TransferAsset::Hac(Amount::zhu(1)),
        action_kind: 1,
    });
    let mut tx = HvmTx::new(test_config());
    let observer = tx.observe();
    // First enter from a cold child, then repeat from a warm child. Each
    // revert drops the callback and intent but retains the load and gas.
    for _ in 0..2 {
        tx.begin_scope().unwrap();
        let (ledger, gas) = ctx.split();
        tx.on_account_op(ledger, gas, &op).unwrap();
        let cost = tx.machine().gas_buckets();
        assert!(cost.total() > 0);
        tx.end_scope(Err(sys::ErrorKind::Revert)).unwrap();
        assert!(tx.machine().runtime.warm.contracts.contains_key(&caddr));
        assert_eq!(tx.machine().gas_buckets(), cost);
        assert!(
            tx.machine()
                .runtime
                .volatile
                .deferred_registry
                .drain_lifo()
                .is_empty()
        );
    }
    let (ledger, gas) = ctx.split();
    tx.on_account_op(ledger, gas, &op).unwrap();
    let cap = SpaceCap::new(0);
    {
        let vs = VMState::wrap(ctx.layer());
        assert_eq!(
            vs.sget(&cap, &caddr.to_addr(), &Value::Bytes(b"b".to_vec()))
                .unwrap(),
            Value::Nil,
            "deferred hook does not run during the action/hook phase"
        );
    }

    let (ledger, gas) = ctx.split();
    let before = observer.take().gas;
    assert_eq!(before, tx.machine().gas_buckets());
    tx.after_actions(ledger, gas).unwrap();
    let deferred = observer.take().gas;
    assert!(deferred.total() > 0);
    assert_eq!(
        before.checked_add(&deferred).unwrap(),
        tx.machine().gas_buckets()
    );
    assert!(
        tx.machine()
            .runtime
            .volatile
            .deferred_registry
            .drain_lifo()
            .is_empty()
    );
    let vs = VMState::wrap(ctx.layer());
    assert_eq!(
        vs.sget(&cap, &caddr.to_addr(), &Value::Bytes(b"b".to_vec()))
            .unwrap(),
        Value::Bool(true),
        "deferred hook ran under the saved intent scope"
    );
}

#[test]
fn authorize_prepared_ir_lockbox_charges_raw_format_fee_per_entry() {
    fn authorize(codeconf: u8, lockbox: Vec<u8>) -> [u64; 2] {
        let mut ctx = sync_ctx();
        let mut vm = machine();
        let adrlibs = ContractAddrListW1::from(vec![]).unwrap();
        let merkels = MerkelStuffs::from(vec![]).unwrap();
        let calc = vmwire::rt::calc_scriptmh_from_lockbox(
            &adrlibs,
            CodeConf::parse(codeconf).unwrap(),
            &lockbox,
            &merkels,
            &crate::test_address_policy(),
        )
        .unwrap();
        let req = P2SHScriptProve {
            marks: Fixed2::default(),
            argvkey: BytesW2::default(),
            adrlibs,
            codeconf: Uint1::from(codeconf),
            lockbox: BytesW2::from(lockbox).unwrap(),
            merkels,
        };
        vm.p2sh_script_prove(&req).unwrap();
        ctx.set_exec_from(ExecFrom::Ast);
        std::array::from_fn(|_| {
            hook_vm(
                &mut vm,
                &mut ctx,
                base::action::ResolvedTransfer {
                    from: calc.address,
                    to: main_addr(),
                    asset: base::action::TransferAsset::Hac(Amount::zhu(1)),
                    action_kind: 1,
                },
                HookSide::Authorize,
            )
            .unwrap()
        })
    }

    let (ir, bytes) = ir_gas_vectors();
    let fee = GasExtra::default().ir_format_bytes(ir.len()) as u64;
    let compiled = authorize(0, bytes);
    assert_eq!(authorize(1, ir), compiled.map(|gas| gas + fee));
}
