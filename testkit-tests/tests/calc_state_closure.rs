//! Committed contract state is checked through the next architecture's
//! `ChainReader` query surface after a signed transaction is mined.

use field::{AddrOrList, Amount, BytesW2, Fixed2, Fixed3, Fixed4, Uint1, Uint2, Uint4};
use fullnodetest::{
    minter::{self, mainnet},
    wire,
};
use hvm::{ContractStateKind, ContractStateQuery, ContractStateValue};
use vm::fitshc::compiler;
use vmwire::contract::{ContractDeploy, ContractMainCall, ContractUpdate};
use vmwire::rt::{CodeConf, CodeType, ContractAddress, Value};

fn read_storage(
    reader: &chain::ChainReader<minter::TestChain>,
    addr: &ContractAddress,
    key: &Value,
) -> ContractStateValue {
    reader
        .read_canonical(|head, state| {
            hvm::query(
                reader.shared(),
                state,
                head.tip().height + 1,
                ContractStateQuery {
                    addr,
                    kind: ContractStateKind::Storage,
                    key,
                },
            )
        })
        .unwrap()
}

fn storage_contract() -> vmwire::rt::ContractSto {
    let source = r#"
pragma fitsh 1.0.0
contract Closure {
    abstract Change() -> u64 { return 0 }
    abstract Append() -> u64 { return 0 }
    function external put(key: bytes, val: bytes) -> u32 {
        storage_new(key, val, 80)
        return 0
    }
}
"#;
    compiler::compile(source, &test_address_policy())
        .unwrap()
        .0
        .into_sto()
}

fn enc_i(imm: i32, rs1: u32, f3: u32, rd: u32, op: u32) -> [u8; 4] {
    ((((imm as u32) & 0xfff) << 20) | (rs1 << 15) | (f3 << 12) | (rd << 7) | op).to_le_bytes()
}

fn enc_s(imm: i32, rs2: u32, rs1: u32, f3: u32) -> [u8; 4] {
    let u = imm as u32;
    ((((u >> 5) & 0x7f) << 25) | (rs2 << 20) | (rs1 << 15) | (f3 << 12) | ((u & 0x1f) << 7) | 0x23)
        .to_le_bytes()
}

fn echo_container() -> Vec<u8> {
    let code = enc_i(0, 10, 0, 5, 0x03)
        .into_iter()
        .chain(enc_s(0, 5, 12, 0))
        .chain(enc_i(0, 0, 0, 10, 0x13))
        .chain(enc_i(1, 0, 0, 11, 0x13))
        .chain(enc_i(0, 0, 0, 17, 0x13))
        .chain([0x73, 0, 0, 0])
        .collect();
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

fn calc_storage_contract() -> vmwire::rt::ContractSto {
    let source = r#"
pragma fitsh 1.0.0
contract CalcClosure {
    function rv64im first(data: bytes) -> bytes {
        var b = byte(data, 0)
        return b as bytes
    }
    function rv64im divz(data: bytes) -> bytes {
        var b = byte(data, 0)
        var z = b - b
        var q = b / z
        return q as bytes
    }
    abstract Change() -> u64 { return 0 }
    abstract Append() -> u64 { return 0 }
    function external calc_put(key: bytes, data: bytes) -> u32 {
        var result = self::first(data)
        storage_new(key, result, 80)
        return 0
    }
    function external trap_put(key: bytes, data: bytes) -> u32 {
        var result = self::divz(data)
        storage_new(key, result, 80)
        return 0
    }
}
"#;
    compiler::compile_with_rv64im(
        source,
        &[("first", echo_container()), ("divz", divz_container())],
        &test_address_policy(),
    )
    .unwrap()
    .0
    .into_sto()
}

fn divz_container() -> Vec<u8> {
    // Deliberately access the unmapped low page to exercise CalcTrap.
    let code = enc_s(0, 0, 0, 3)
        .into_iter()
        .chain(enc_i(0, 0, 0, 10, 0x13))
        .chain(enc_i(0, 0, 0, 11, 0x13))
        .chain(enc_i(0, 0, 0, 17, 0x13))
        .chain([0x73, 0, 0, 0])
        .collect();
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
fn signed_call(
    account: &sys::Account,
    target: field::Address,
    sign: vmwire::rt::FnSign,
    key: &[u8],
    val: &[u8],
) -> base::types::TxRef<mainnet::MainnetAction, mainnet::CoinbaseTx> {
    fn push_bytes(codes: &mut Vec<u8>, bytes: &[u8]) {
        if bytes.len() < 256 {
            codes.extend([vmwire::rt::Bytecode::PBUF as u8, bytes.len() as u8]);
        } else {
            codes.push(vmwire::rt::Bytecode::PBUFL as u8);
            codes.extend((bytes.len() as u16).to_be_bytes());
        }
        codes.extend(bytes);
    }
    let mut codes = Vec::new();
    push_bytes(&mut codes, key);
    push_bytes(&mut codes, val);
    codes.extend([
        vmwire::rt::Bytecode::PU8 as u8,
        2,
        vmwire::rt::Bytecode::PACKTUPLE as u8,
        vmwire::rt::Bytecode::CALLEXT as u8,
        1,
    ]);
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
    let mut tx = wire::Builder::standard_by(
        3,
        field::Address::from(*account.address()),
        Amount::from("1:244").unwrap(),
        wire::curtimes(),
    )
    .unwrap();
    tx.set_gas_max(99).unwrap();
    tx.set_addrlist(
        AddrOrList::from_list(vec![field::Address::from(*account.address()), target]).unwrap(),
    )
    .unwrap();
    tx.push_action(wire::typed(action)).unwrap();
    tx.fill_sign_account(account, &test_address_policy())
        .unwrap();
    tx.finalize(test_address_policy().context()).unwrap()
}

#[test]
fn signed_call_closes_through_committed_storage_state() {
    let acct = sys::Account::create_by("123457").unwrap();
    let main = field::Address::from(*acct.address());
    let (node, txs) = minter::open_node(main).unwrap();

    let sto = storage_contract();
    let sign = *sto.userfuncs.as_list()[0].sign;
    let deploy = {
        let action = ContractDeploy {
            protocol_cost: Amount::mei(1_000_000),
            nonce: Uint4::from(9),
            construct_argv: BytesW2::default(),
            marks: Fixed4::default(),
            contract: sto,
        };
        let mut tx =
            wire::Builder::standard_by(3, main, Amount::from("1:244").unwrap(), wire::curtimes())
                .unwrap();
        tx.set_gas_max(99).unwrap();
        tx.push_action(wire::typed(action)).unwrap();
        tx.fill_sign_account(&acct, &test_address_policy()).unwrap();
        tx.finalize(test_address_policy().context()).unwrap()
    };
    txs.submit_transaction(&deploy, minter::SubmissionMode::LocalOnly, wire::curtimes())
        .unwrap();
    minter::mine(&node, &txs, main).unwrap();
    let contract =
        ContractAddress::calculate(&main, &Uint4::from(9u32), &test_address_policy()).unwrap();

    for (key, expected) in [
        (b"normal".as_slice(), vec![0, 1, 127, 255]),
        (b"empty".as_slice(), vec![]),
        (b"max1280".as_slice(), vec![0xab; 1280]),
    ] {
        let call = signed_call(&acct, contract.to_addr(), sign, key, &expected);
        txs.submit_transaction(&call, minter::SubmissionMode::LocalOnly, wire::curtimes())
            .unwrap();
        minter::mine(&node, &txs, main).unwrap();
        let key_value = Value::Bytes(key.to_vec());
        let stored = read_storage(node.reader(), &contract, &key_value);
        match stored {
            ContractStateValue::Storage {
                value: Value::Bytes(bytes),
                active: true,
                ..
            } => {
                assert_eq!(bytes, expected);
            }
            _ => panic!("committed storage value/active flag mismatch for {key:?}"),
        }
    }
}

#[test]
fn rv64_calc_output_is_committed_to_contract_storage() {
    let acct = sys::Account::create_by("123457").unwrap();
    let main = field::Address::from(*acct.address());
    let (node, txs) = minter::open_node(main).unwrap();
    let sto = calc_storage_contract();
    let sign = *sto
        .userfuncs
        .as_list()
        .iter()
        .find(|f| f.fncnf[0] & vmwire::rt::FN_CONF_EXTERNAL != 0)
        .expect("external calc_put function")
        .sign;
    let deploy = ContractDeploy {
        protocol_cost: Amount::mei(1_000_000),
        nonce: Uint4::from(10),
        construct_argv: BytesW2::default(),
        marks: Fixed4::default(),
        contract: sto,
    };
    let mut tx =
        wire::Builder::standard_by(3, main, Amount::from("1:244").unwrap(), wire::curtimes())
            .unwrap();
    tx.set_gas_max(99).unwrap();
    tx.push_action(wire::typed(deploy)).unwrap();
    tx.fill_sign_account(&acct, &test_address_policy()).unwrap();
    txs.submit_transaction(
        &tx.finalize(test_address_policy().context()).unwrap(),
        minter::SubmissionMode::LocalOnly,
        wire::curtimes(),
    )
    .unwrap();
    minter::mine(&node, &txs, main).unwrap();

    let pure_sto = storage_contract();
    let pure_sign = *pure_sto.userfuncs.as_list()[0].sign;
    let pure_deploy = ContractDeploy {
        protocol_cost: Amount::mei(1_000_000),
        nonce: Uint4::from(12),
        construct_argv: BytesW2::default(),
        marks: Fixed4::default(),
        contract: pure_sto,
    };
    let mut pure_tx =
        wire::Builder::standard_by(3, main, Amount::from("1:244").unwrap(), wire::curtimes())
            .unwrap();
    pure_tx.set_gas_max(99).unwrap();
    pure_tx.push_action(wire::typed(pure_deploy)).unwrap();
    pure_tx
        .fill_sign_account(&acct, &test_address_policy())
        .unwrap();
    txs.submit_transaction(
        &pure_tx.finalize(test_address_policy().context()).unwrap(),
        minter::SubmissionMode::LocalOnly,
        wire::curtimes(),
    )
    .unwrap();
    minter::mine(&node, &txs, main).unwrap();
    let pure_contract =
        ContractAddress::calculate(&main, &Uint4::from(12u32), &test_address_policy()).unwrap();
    let pure_call = signed_call(
        &acct,
        pure_contract.to_addr(),
        pure_sign,
        b"calc-output",
        &[0x5a],
    );
    txs.submit_transaction(
        &pure_call,
        minter::SubmissionMode::LocalOnly,
        wire::curtimes(),
    )
    .unwrap();
    minter::mine(&node, &txs, main).unwrap();

    let contract =
        ContractAddress::calculate(&main, &Uint4::from(10u32), &test_address_policy()).unwrap();
    let call = signed_call(
        &acct,
        contract.to_addr(),
        sign,
        b"calc-output",
        &[0x5a, 0x11],
    );
    txs.submit_transaction(&call, minter::SubmissionMode::LocalOnly, wire::curtimes())
        .unwrap();
    minter::mine(&node, &txs, main).unwrap();
    let key = Value::Bytes(b"calc-output".to_vec());
    let stored = read_storage(node.reader(), &contract, &key);
    assert!(
        matches!(stored, ContractStateValue::Storage { value: Value::Bytes(ref b), active: true, .. } if b == &[0x5a])
    );
    let pure_stored = read_storage(node.reader(), &pure_contract, &key);
    assert!(matches!(
        pure_stored,
        ContractStateValue::Storage { value: Value::Bytes(ref b), active: true, .. } if b == &[0x5a]
    ));
}

#[test]
fn calc_trap_rolls_back_storage_call_before_publication() {
    let acct = sys::Account::create_by("123457").unwrap();
    let main = field::Address::from(*acct.address());
    let (node, txs) = minter::open_node(main).unwrap();
    let sto = calc_storage_contract();
    let sign = *sto
        .userfuncs
        .as_list()
        .iter()
        .filter(|f| f.fncnf[0] & vmwire::rt::FN_CONF_EXTERNAL != 0)
        .nth(1)
        .expect("external trap_put function")
        .sign;
    let deploy = ContractDeploy {
        protocol_cost: Amount::mei(1_000_000),
        nonce: Uint4::from(11),
        construct_argv: BytesW2::default(),
        marks: Fixed4::default(),
        contract: sto,
    };
    let mut tx =
        wire::Builder::standard_by(3, main, Amount::from("1:244").unwrap(), wire::curtimes())
            .unwrap();
    tx.set_gas_max(99).unwrap();
    tx.push_action(wire::typed(deploy)).unwrap();
    tx.fill_sign_account(&acct, &test_address_policy()).unwrap();
    txs.submit_transaction(
        &tx.finalize(test_address_policy().context()).unwrap(),
        minter::SubmissionMode::LocalOnly,
        wire::curtimes(),
    )
    .unwrap();
    minter::mine(&node, &txs, main).unwrap();
    let contract =
        ContractAddress::calculate(&main, &Uint4::from(11u32), &test_address_policy()).unwrap();

    let trap = signed_call(&acct, contract.to_addr(), sign, b"trap-key", &[1]);
    let result = txs.preflight(&trap, wire::curtimes()).unwrap();
    assert!(matches!(result.result, chain::TrialOutcome::Rejected(_)));
    assert_eq!(
        node.reader().head().unwrap().height,
        1,
        "a rejected draft is not published"
    );
}

#[test]
fn committed_storage_survives_update_and_new_calc_logic_runs() {
    let acct = sys::Account::create_by("123457").unwrap();
    let main = field::Address::from(*acct.address());
    let (node, txs) = minter::open_node(main).unwrap();
    let original = storage_contract();
    let put_sign = *original.userfuncs.as_list()[0].sign;
    let deploy = ContractDeploy {
        protocol_cost: Amount::mei(1_000_000),
        nonce: Uint4::from(13),
        construct_argv: BytesW2::default(),
        marks: Fixed4::default(),
        contract: original,
    };
    let mut builder =
        wire::Builder::standard_by(3, main, Amount::from("1:244").unwrap(), wire::curtimes())
            .unwrap();
    builder.set_gas_max(99).unwrap();
    builder.push_action(wire::typed(deploy)).unwrap();
    builder
        .fill_sign_account(&acct, &test_address_policy())
        .unwrap();
    txs.submit_transaction(
        &builder.finalize(test_address_policy().context()).unwrap(),
        minter::SubmissionMode::LocalOnly,
        wire::curtimes(),
    )
    .unwrap();
    minter::mine(&node, &txs, main).unwrap();
    let contract =
        ContractAddress::calculate(&main, &Uint4::from(13u32), &test_address_policy()).unwrap();

    let before = signed_call(&acct, contract.to_addr(), put_sign, b"before", &[7, 8]);
    txs.submit_transaction(&before, minter::SubmissionMode::LocalOnly, wire::curtimes())
        .unwrap();
    minter::mine(&node, &txs, main).unwrap();

    let replacement = calc_storage_contract();
    let edit = vmwire::rt::ContractEdit {
        new_revision: Uint2::from(1),
        inherit_add: Default::default(),
        inherit_replace_at: Default::default(),
        library_add: Default::default(),
        library_replace_at: Default::default(),
        abstcalls: replacement.abstcalls.clone(),
        userfuncs: replacement.userfuncs,
        calcfuncs: replacement.calcfuncs,
    };
    let update = ContractUpdate {
        protocol_cost: Amount::mei(1_000_000),
        address: contract.to_addr(),
        marks: Fixed2::default(),
        edit,
    };
    let mut builder =
        wire::Builder::standard_by(3, main, Amount::from("1:244").unwrap(), wire::curtimes())
            .unwrap();
    builder.set_gas_max(99).unwrap();
    builder.push_action(wire::typed(update)).unwrap();
    builder
        .fill_sign_account(&acct, &test_address_policy())
        .unwrap();
    txs.submit_transaction(
        &builder.finalize(test_address_policy().context()).unwrap(),
        minter::SubmissionMode::LocalOnly,
        wire::curtimes(),
    )
    .unwrap();
    minter::mine(&node, &txs, main).unwrap();

    let calc_sign = *calc_storage_contract()
        .userfuncs
        .as_list()
        .iter()
        .filter(|f| f.fncnf[0] & vmwire::rt::FN_CONF_EXTERNAL != 0)
        .next()
        .unwrap()
        .sign;
    let after = signed_call(
        &acct,
        contract.to_addr(),
        calc_sign,
        b"after",
        &[0x66, 0x22],
    );
    txs.submit_transaction(&after, minter::SubmissionMode::LocalOnly, wire::curtimes())
        .unwrap();
    minter::mine(&node, &txs, main).unwrap();

    for (key, expected) in [
        (b"before".as_slice(), vec![7, 8]),
        (b"after".as_slice(), vec![0x66]),
    ] {
        let key = Value::Bytes(key.to_vec());
        let state = read_storage(node.reader(), &contract, &key);
        assert!(
            matches!(state, ContractStateValue::Storage { value: Value::Bytes(ref bytes), active: true, .. } if bytes == &expected)
        );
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
