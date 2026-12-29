//! Calc contract deployment and transaction admission over the next
//! architecture's typed `MainnetAction` / `TestChain` path.

use field::{Amount, BytesW2, Fixed3, Fixed4, Uint1, Uint4};
use fullnodetest::{
    minter::{self, TestChain, TestRules, Testnet, mainnet},
    wire,
};
use mainnet::MainnetAction;
use vm::fitshc::compiler;
use vmwire::contract::{ContractDeploy, ContractMainCall};
use vmwire::rt::ContractSto;
use vmwire::rt::{CodeConf, CodeType, ContractAddress};

fn echo_code() -> Vec<u8> {
    // lb t0,0(a0); sb t0,0(a2); return one output byte.
    vec![
        0x83, 0x02, 0x05, 0x00, 0x23, 0x00, 0x56, 0x00, 0x13, 0x05, 0x00, 0x00, 0x93, 0x05, 0x10,
        0x00, 0x93, 0x08, 0x00, 0x00, 0x73, 0x00, 0x00, 0x00,
    ]
}

fn container(code: Vec<u8>) -> Vec<u8> {
    rv64::pack_code(
        &rv64::SpaceCap::new(0),
        rv64::CALC_PROFILE_RV64IM,
        8,
        0x1000,
        64,
        64,
        code,
    )
    .unwrap()
    .encode()
    .unwrap()
}

fn contract(name: &str, bytes: Vec<u8>) -> ContractSto {
    let src = format!(
        "pragma fitsh 1.0.0\ncontract Lifecycle {{\n function rv64im {name}(data: bytes) -> bytes\n abstract Change() -> u64 {{ return 0 }}\n abstract Append() -> u64 {{ return 0 }}\n function external entry(data: bytes) -> bytes {{ return self::{name}(data) }}\n}}\n"
    );
    compiler::compile_with_rv64im(&src, &[(name, bytes)], &test_address_policy())
        .unwrap()
        .0
        .into_sto()
}

fn signed_deploy(
    account: &sys::Account,
    nonce: u32,
    sto: ContractSto,
) -> base::types::TxRef<MainnetAction, mainnet::CoinbaseTx> {
    let main = field::Address::from(*account.address());
    let action = ContractDeploy {
        protocol_cost: Amount::mei(1_000_000),
        nonce: Uint4::from(nonce),
        construct_argv: BytesW2::default(),
        marks: Fixed4::default(),
        contract: sto,
    };
    let mut tx =
        wire::Builder::standard_by(3, main, Amount::from("1:244").unwrap(), wire::curtimes())
            .unwrap();
    tx.set_gas_max(99).unwrap();
    tx.push_action(wire::typed(action)).unwrap();
    tx.fill_sign_account(account, &test_address_policy())
        .unwrap();
    tx.finalize(test_address_policy().context()).unwrap()
}

fn signed_entry_call(
    account: &sys::Account,
    target: ContractAddress,
    data: &[u8],
    gas_max: u8,
) -> base::types::TxRef<MainnetAction, mainnet::CoinbaseTx> {
    let sto = contract("echo", container(echo_code()));
    let sign = *sto
        .userfuncs
        .as_list()
        .iter()
        .find(|f| f.fncnf[0] & vmwire::rt::FN_CONF_EXTERNAL != 0)
        .expect("external entry")
        .sign;
    let mut codes = Vec::new();
    if data.len() < 256 {
        codes.extend([vmwire::rt::Bytecode::PBUF as u8, data.len() as u8]);
    } else {
        codes.push(vmwire::rt::Bytecode::PBUFL as u8);
        codes.extend((data.len() as u16).to_be_bytes());
    }
    codes.extend(data);
    codes.extend([vmwire::rt::Bytecode::CALLEXT as u8, 1]);
    codes.extend(sign);
    codes.extend([
        vmwire::rt::Bytecode::PNIL as u8,
        vmwire::rt::Bytecode::RET as u8,
    ]);
    let action = ContractMainCall {
        marks: Fixed3::default(),
        codeconf: Uint1::from(CodeConf::from_type(CodeType::Bytecode).raw()),
        codes: BytesW2::from(codes).unwrap(),
    };
    let main = field::Address::from(*account.address());
    let mut tx =
        wire::Builder::standard_by(3, main, Amount::from("1:244").unwrap(), wire::curtimes())
            .unwrap();
    tx.set_gas_max(gas_max).unwrap();
    tx.set_addrlist(field::AddrOrList::from_list(vec![main, target.to_addr()]).unwrap())
        .unwrap();
    tx.push_action(wire::typed(action)).unwrap();
    tx.fill_sign_account(account, &test_address_policy())
        .unwrap();
    tx.finalize(test_address_policy().context()).unwrap()
}

#[test]
fn deploy_action_is_admitted_and_mined_by_testchain() {
    // Keep these public architecture types in the test boundary: the suite
    // intentionally exercises the Testnet protocol configuration and rules.
    let _: Option<TestChain> = None;
    let _: Option<Testnet> = None;
    let _: Option<TestRules> = None;
    let account = sys::Account::create_by("123457").unwrap();
    let author = field::Address::from(*account.address());
    let (node, txs) = minter::open_node(author).unwrap();
    let tx = signed_deploy(&account, 1, contract("echo", container(echo_code())));
    txs.submit_transaction(&tx, minter::SubmissionMode::LocalOnly, wire::curtimes())
        .unwrap();
    minter::mine(&node, &txs, author).unwrap();
    assert_eq!(node.reader().head().unwrap().height, 1);
    assert!(node.reader().receipts(1).unwrap().is_some());
    let addr =
        ContractAddress::calculate(&author, &Uint4::from(1u32), &test_address_policy()).unwrap();
    assert_eq!(addr.to_addr().version(), 1u8);

    let call = signed_entry_call(&account, addr, b"hello", 99);
    txs.submit_transaction(&call, minter::SubmissionMode::LocalOnly, wire::curtimes())
        .unwrap();
    minter::mine(&node, &txs, author).unwrap();
    assert_eq!(node.reader().head().unwrap().height, 2);

    let oversized = signed_entry_call(&account, addr, &vec![7; 65], 99);
    let result = txs.preflight(&oversized, wire::curtimes()).unwrap();
    assert!(matches!(result.result, chain::TrialOutcome::Rejected(_)));
    assert_eq!(node.reader().head().unwrap().height, 2);
}

#[test]
fn invalid_calc_container_is_rejected_during_preflight() {
    let account = sys::Account::create_by("123457").unwrap();
    let author = field::Address::from(*account.address());
    let (node, txs) = minter::open_node(author).unwrap();
    let mut sto = contract("echo", container(echo_code()));
    let blob = &mut sto.userfuncs.as_mut()[0].code_stuff.data;
    let mut bytes = blob.as_ref().to_vec();
    bytes[0] = 0xff;
    *blob = BytesW2::from(bytes).unwrap();
    let tx = signed_deploy(&account, 2, sto);
    let result = txs.preflight(&tx, wire::curtimes()).unwrap();
    assert!(matches!(result.result, chain::TrialOutcome::Rejected(_)));
    assert_eq!(node.reader().head().unwrap().height, 0);
}

#[test]
fn rv64_container_is_not_valid_as_main_call_bytecode() {
    let account = sys::Account::create_by("123457").unwrap();
    let author = field::Address::from(*account.address());
    let (node, txs) = minter::open_node(author).unwrap();
    let action = ContractMainCall {
        marks: Fixed3::default(),
        codeconf: Uint1::from(CodeConf::from_type(CodeType::RV64IM).raw()),
        codes: BytesW2::from(container(echo_code())).unwrap(),
    };
    let mut tx =
        wire::Builder::standard_by(3, author, Amount::from("1:244").unwrap(), wire::curtimes())
            .unwrap();
    tx.set_gas_max(99).unwrap();
    tx.push_action(wire::typed(action)).unwrap();
    tx.fill_sign_account(&account, &test_address_policy())
        .unwrap();
    let result = txs
        .preflight(
            &tx.finalize(test_address_policy().context()).unwrap(),
            wire::curtimes(),
        )
        .unwrap();
    match result.result {
        chain::TrialOutcome::Rejected(error) => {
            assert!(error.msg.contains("calc code type"), "{error}")
        }
        chain::TrialOutcome::Applied(_) => {
            panic!("RV64 container was admitted as a main-call payload")
        }
    }
    assert_eq!(node.reader().head().unwrap().height, 0);
}

#[test]
fn identical_lifecycle_transactions_agree_across_testchains() {
    let account = sys::Account::create_by("123457").unwrap();
    let author = field::Address::from(*account.address());
    let (left, left_txs) = minter::open_node(author).unwrap();
    let (right, right_txs) = minter::open_node(author).unwrap();
    let deploy = signed_deploy(&account, 7, contract("echo", container(echo_code())));
    for (node, txs) in [(&left, &left_txs), (&right, &right_txs)] {
        txs.submit_transaction(&deploy, minter::SubmissionMode::LocalOnly, wire::curtimes())
            .unwrap();
        minter::mine(node, txs, author).unwrap();
    }
    let contract =
        ContractAddress::calculate(&author, &Uint4::from(7u32), &test_address_policy()).unwrap();
    let call = signed_entry_call(&account, contract, b"same", 99);
    for (node, txs) in [(&left, &left_txs), (&right, &right_txs)] {
        txs.submit_transaction(&call, minter::SubmissionMode::LocalOnly, wire::curtimes())
            .unwrap();
        minter::mine(node, txs, author).unwrap();
    }
    assert_eq!(
        left.reader().head().unwrap().height,
        right.reader().head().unwrap().height
    );
    let left_balance = left
        .reader()
        .read_canonical(|_, state| base::CoreStateRead::wrap(state).balance(&author))
        .unwrap();
    let right_balance = right
        .reader()
        .read_canonical(|_, state| base::CoreStateRead::wrap(state).balance(&author))
        .unwrap();
    assert_eq!(left_balance, right_balance);

    // Compare the two terminal snapshots directly. A point lookup per key
    // plus the row count detects missing, changed and additional rows.
    let left_reader = left.reader();
    let right_reader = right.reader();
    let lhs = left_reader.stable_blocks().unwrap();
    let rhs = right_reader.stable_blocks().unwrap();
    assert_eq!(lhs.tip().height, 2);
    assert_eq!(rhs.tip().height, 2);
    let mut left_count = 0;
    let mut right_count = 0;
    assert!(lhs.snapshot().visit_ordered(&mut |key, value| {
        left_count += 1;
        assert_eq!(
            rhs.snapshot().get(key).unwrap().as_deref(),
            Some(value),
            "state differs at key {}",
            hex::encode(key)
        );
    }));
    assert!(rhs.snapshot().visit_ordered(&mut |_, _| right_count += 1));
    assert!(left_count > 0);
    assert_eq!(left_count, right_count);
}

#[test]
fn infinite_calc_kernel_exhausts_the_transaction_gas_budget() {
    let account = sys::Account::create_by("123457").unwrap();
    let author = field::Address::from(*account.address());
    let (node, txs) = minter::open_node(author).unwrap();
    let forever = signed_deploy(
        &account,
        8,
        contract("forever", container(vec![0x6f, 0x00, 0x00, 0x00])),
    );
    txs.submit_transaction(
        &forever,
        minter::SubmissionMode::LocalOnly,
        wire::curtimes(),
    )
    .unwrap();
    minter::mine(&node, &txs, author).unwrap();
    let contract =
        ContractAddress::calculate(&author, &Uint4::from(8u32), &test_address_policy()).unwrap();
    let call = signed_entry_call(&account, contract, b"x", 1);
    match txs.preflight(&call, wire::curtimes()).unwrap().result {
        chain::TrialOutcome::Rejected(error) => {
            assert!(error.msg.contains("OutOfGas"), "{error}")
        }
        chain::TrialOutcome::Applied(_) => panic!("self-loop escaped the transaction gas budget"),
    }
    assert_eq!(node.reader().head().unwrap().height, 1);
}

#[test]
fn mixed_contract_deployments_share_one_confirmed_block() {
    let account = sys::Account::create_by("123457").unwrap();
    let author = field::Address::from(*account.address());
    let (node, txs) = minter::open_node(author).unwrap();
    let deployments = [
        signed_deploy(&account, 31, contract("echo", container(echo_code()))),
        signed_deploy(
            &account,
            32,
            contract("trap", container(vec![0x23, 0x30, 0x00, 0x00])),
        ),
        signed_deploy(
            &account,
            33,
            contract("forever", container(vec![0x6f, 0x00, 0x00, 0x00])),
        ),
    ];
    for tx in &deployments {
        txs.submit_transaction(tx, minter::SubmissionMode::LocalOnly, wire::curtimes())
            .unwrap();
    }
    minter::mine(&node, &txs, author).unwrap();
    assert_eq!(node.reader().head().unwrap().height, 1);
    let receipts = node.reader().receipts(1).unwrap().unwrap();
    assert_eq!(
        receipts.transactions.len(),
        4,
        "prelude plus all three deploys"
    );

    for nonce in [31, 32, 33] {
        let contract =
            ContractAddress::calculate(&author, &Uint4::from(nonce), &test_address_policy())
                .unwrap();
        let gas_max = if nonce == 33 { 1 } else { 99 };
        let call = signed_entry_call(&account, contract, b"x", gas_max);
        let result = txs.preflight(&call, wire::curtimes()).unwrap().result;
        if nonce == 31 {
            assert!(matches!(result, chain::TrialOutcome::Applied(_)));
        } else {
            assert!(matches!(result, chain::TrialOutcome::Rejected(_)));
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
