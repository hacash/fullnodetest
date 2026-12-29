#![forbid(unsafe_code)]

//! The same signed transactions must reach HVM through Engine and SimChain.
use devchain::configured::{DevConfig, mine_transaction, open_chain};
use devchain::sim::simchain::{ContractKvRead, FailureStage, SimChain, SimProfile};
use devchain::{Chain, Transaction, TxRef};
use field::{Amount, Uint4};
use fitshc::txbuild::{Names, StdTransaction, build_call_tx, build_deploy_tx};
use fitshc::vm::{Bytecode, ContractAddress, Value, calc_func_sign};
use hvm::contract_vm::{
    ContractStorageFeeParams, ContractStorageFreeBytes, ContractStorageOperation,
    VmFeePurityParams, contract_protocol_cost_min,
};
use hvm::{ContractStateKind, ContractStateQuery, ContractStateValue};

const CONTRACT: &str = r#"
pragma fitsh 1.0.0
contract RecordHeight {
    function external record() -> u64 {
        var h = block_height()
        storage_new(0x01, h, 1000)
        return h
    }
    function external rollback() -> u64 {
        storage_edit(0x01, block_height())
        assert block_height() == 0
        return 0
    }
}
"#;

fn call(
    names: &Names,
    contract: &ContractAddress,
    function: &str,
    timestamp: u64,
) -> StdTransaction {
    let mut code = vec![Bytecode::PNIL as u8, Bytecode::CALLEXT as u8, 1];
    code.extend_from_slice(&calc_func_sign(function));
    code.extend_from_slice(&[Bytecode::PNIL as u8, Bytecode::RET as u8]);
    build_call_tx(
        names,
        "caller",
        &[],
        99,
        &Amount::from("1:244").unwrap(),
        &[],
        &[],
        &[],
        &[],
        &[],
        code,
        vec![names.addr_of("caller").unwrap(), contract.to_addr()],
        timestamp,
    )
    .unwrap()
}

fn check_height(chain: &Chain, sim: &SimChain, addr: &ContractAddress) {
    let key = Value::Bytes(vec![1]);
    let reader = chain.reader();
    let stored = reader
        .read_canonical(|head, state| {
            hvm::query(
                reader.shared(),
                state,
                head.tip().height + 1,
                ContractStateQuery {
                    addr,
                    key: &key,
                    kind: ContractStateKind::Storage,
                },
            )
        })
        .unwrap();
    assert!(matches!(
        stored,
        ContractStateValue::Storage {
            active: true,
            value: Value::U64(2),
            ..
        }
    ));
    assert!(matches!(
        sim.get_contract_kv(&addr.to_addr(), &key).unwrap(),
        ContractKvRead::Active(Value::U64(2))
    ));
}

#[test]
fn signed_deploy_call_and_rollback_survive_reopen() {
    let names = Names::with_caller(&test_address_policy()).unwrap();
    let payer = names.addr_of("caller").unwrap();
    let mut config = DevConfig::new(test_address_policy()).unwrap();
    let funding = Amount::mei(devchain::PRELUDE_AMOUNT);
    config
        .preset(|rows| base::corestate::hac_add(rows, &payer, &funding))
        .unwrap();
    let dir = tempfile::tempdir().unwrap();
    let open = || {
        let store = db::open(dir.path(), "chain", db::Backend::Redb, false, true).unwrap();
        open_chain(config.clone(), store).unwrap()
    };
    let mut chain = open();
    let profile = SimProfile::for_chain(
        devchain::DEV_CHAIN_ID,
        devchain::devcons::mint_params(),
        devchain::param_table(),
        devchain::devcons::DEV_GAS_LIMITS,
        test_address_policy(),
    );
    let mut sim = SimChain::new(profile).unwrap();
    sim.set_balance_hac(&payer, funding).unwrap();

    let addr = ContractAddress::calculate(&payer, &Uint4::from(1), &test_address_policy()).unwrap();
    let sto = fitsh_compiler::fitshc::compile(CONTRACT, &test_address_policy())
        .unwrap()
        .0
        .into_sto();
    let fee = Amount::from("1:244").unwrap();
    // The dev profile charges full periods and this transaction's fee purity
    // falls below the configured floor. Price its actual billable bytes.
    let params = devchain::param_table();
    let bytes = ContractStorageFreeBytes::read(&params)
        .unwrap()
        .billed_bytes(
            ContractStorageOperation::Deploy,
            hvm::contract::contract_deploy_charge_bytes(&sto),
        );
    let cost = contract_protocol_cost_min(
        params.get::<VmFeePurityParams>().unwrap().floor_at(1),
        bytes,
        params
            .get::<ContractStorageFeeParams>()
            .unwrap()
            .store_perm_periods_max,
    )
    .unwrap();
    let deploy = build_deploy_tx(&names, "caller", 99, &fee, cost, 1, vec![], sto, 1).unwrap();
    for tx in [deploy, call(&names, &addr, "record", 2)] {
        let tx =
            TxRef::from_transaction(Transaction::Standard(tx), test_address_policy().context())
                .unwrap();
        let receipt = sim.execute_tx(tx.clone());
        assert!(receipt.success, "{:?}", receipt.error);
        let (block, result) = mine_transaction(&mut chain, tx).unwrap();
        result.unwrap();
        assert_eq!(block.block().txs.len(), 2);
    }
    check_height(&chain, &sim, &addr);
    chain.save_checkpoint().unwrap();
    drop(chain);
    let mut chain = open();
    assert_eq!(chain.head().unwrap().height, 2);
    check_height(&chain, &sim, &addr);

    // Re-enter the stored contract, write a new value, then fail inside HVM.
    let tx = TxRef::from_transaction(
        Transaction::Standard(call(&names, &addr, "rollback", 3)),
        test_address_policy().context(),
    )
    .unwrap();
    let receipt = sim.execute_tx(tx.clone());
    assert!(!receipt.success);
    let (block, result) = mine_transaction(&mut chain, tx).unwrap();
    let error = result.unwrap_err();
    let failure = receipt.failure.unwrap();
    assert_eq!(failure.stage, FailureStage::Vm);
    assert_eq!(
        receipt.exit_obs.unwrap().trap.unwrap().kind,
        hvm::diag::TrapKind::Assert
    );
    assert_eq!(error.code, vmwire::rt::ItrErrCode::ThrowAbort as u16);
    assert_eq!((error.origin, error.code), (failure.origin, failure.code));
    assert_eq!(block.block().txs.len(), 1);
    check_height(&chain, &sim, &addr);
}

#[test]
fn chain_allow_matches_dev_engine_and_simulator() {
    use base::types::{TX_TYPE_2, TxBuilder};
    use devchain::{ChainAction, DEV_CHAIN_ID, DevPrelude};
    use field::{AddrOrPtr, ChainIDList};
    use protocol::guard::ChainAllow;
    use protocol::transfer::TransferHacTo;

    let names = Names::with_caller(&test_address_policy()).unwrap();
    let payer = names.addr_of("caller").unwrap();
    let funding = Amount::mei(100);
    let policy = hvm_address::VmPolicy::bind_versions(
        chain_policy::ChainPolicy::from_bits(35, chain_policy::Signer::ReservedLow32(0)).unwrap(),
        1,
        5,
    )
    .unwrap();
    let mut config = DevConfig::new(policy.clone()).unwrap();
    config
        .preset(|rows| base::corestate::hac_add(rows, &payer, &funding))
        .unwrap();
    let dir = tempfile::tempdir().unwrap();
    let store = db::open(dir.path(), "guards", db::Backend::Redb, false, true).unwrap();
    let mut chain = open_chain(config, store).unwrap();
    let mut sim = SimChain::new(SimProfile::for_chain(
        DEV_CHAIN_ID,
        devchain::devcons::mint_params(),
        devchain::param_table(),
        devchain::devcons::DEV_GAS_LIMITS,
        policy.clone(),
    ))
    .unwrap();
    sim.set_balance_hac(&payer, funding).unwrap();
    for id in [DEV_CHAIN_ID, 0] {
        let mut tx =
            TxBuilder::<ChainAction, DevPrelude>::standard_by(TX_TYPE_2, payer, Amount::zhu(1), 1)
                .unwrap();
        let ids = ChainIDList::from(vec![Uint4::from(id)]).unwrap();
        tx.push_action(ChainAction::ChainAllow(ChainAllow::new(ids)))
            .unwrap();
        tx.push_action(ChainAction::TransferHacTo(TransferHacTo::new(
            AddrOrPtr::Addr(devchain::dev_producer(&test_address_policy())),
            Amount::zhu(1),
        )))
        .unwrap();
        tx.fill_sign_account(names.account("caller").unwrap(), &test_address_policy())
            .unwrap();
        let tx = TxRef::from_transaction(tx.build(), policy.context()).unwrap();
        let receipt = sim.execute_tx(tx.clone());
        let (_, result) = mine_transaction(&mut chain, tx).unwrap();
        assert_eq!(result.is_ok(), id == DEV_CHAIN_ID, "{result:?}");
        assert_eq!(receipt.success, result.is_ok(), "{:?}", receipt.error);
        if let Err(error) = result {
            receipt.expect_error_contains("but on chain");
            assert!(error.to_string().contains("but on chain"));
        }
    }
}

fn test_address_policy() -> chain_policy::ChainPolicy {
    hvm_address::VmPolicy::bind_versions(
        chain_policy::ChainPolicy::from_bits(35, chain_policy::Signer::ReservedLow32(0)).unwrap(),
        1,
        5,
    )
    .unwrap()
}
