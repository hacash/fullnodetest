//! Core behavior of the next architecture's HVM devchain simulator.

use std::collections::HashMap;

use devchain::sim::simchain::{
    SIM_CALLER_NAME, SimChain, SimProfile, parse_fitsh_literal, parse_state_json,
};
use field::{Address, Amount, AssetSmelt, Decode, Fold64};
use hvm::rt::{ContractAddress, Value};
use vm::fitshc::compiler;

fn chain() -> SimChain {
    SimChain::new(SimProfile::new(
        devchain::param_table(),
        [72, 56, 99],
        test_address_policy(),
    ))
    .unwrap()
}

#[test]
fn state_json_installs_balances_and_height() {
    let caller = sys::Account::create_by("fitshc-caller").unwrap();
    let addr = Address::from(*caller.address());
    let names = HashMap::from([("caller".to_owned(), addr)]);
    let setup = r#"{
        "height": 12,
        "author": "caller",
        "balances": { "caller": { "hac": "25:248" } },
        "storage": {}
    }"#;
    let parsed = parse_state_json(setup, &names, test_address_policy().context()).unwrap();
    assert_eq!(parsed.height, 12);
    let mut chain = chain();
    chain.apply_state_setup(&parsed).unwrap();
    assert_eq!(chain.height(), 12);
    assert_eq!(chain.author(), addr);
    assert_eq!(
        chain.balance(&addr).unwrap().unwrap().hacash,
        Amount::from("25:248").unwrap()
    );
}

#[test]
fn state_views_survive_height_advances_and_fork_writes() {
    let mut parent = chain();
    let caller = parent.account(SIM_CALLER_NAME).unwrap().clone();
    let addr = Address::from(*caller.address());
    parent.set_balance_hac(&addr, Amount::mei(10)).unwrap();
    let frozen = parent.read_view();
    let mut fork = parent.fork();
    let receipts = fork.advance(5, Some(addr)).unwrap();
    assert_eq!(receipts.len(), 5);
    assert_eq!(receipts.last().unwrap().height, 5);
    assert!(receipts.iter().all(|r| r.success));
    // The devchain profile pays the block author 100 HAC at these heights.
    assert_eq!(
        fork.balance(&addr).unwrap().unwrap().hacash,
        Amount::mei(510)
    );
    let mut replay = parent.fork();
    let net = replay.advance_net(5, Some(addr)).unwrap();
    assert_eq!(replay.state_root(), fork.state_root());
    for change in net {
        assert_eq!(change.before, parent.state_get(&change.key).unwrap());
        assert_eq!(change.value, fork.state_get(&change.key).unwrap());
    }
    assert_eq!(parent.height(), 0);
    assert_eq!(
        parent.balance(&addr).unwrap().unwrap().hacash,
        Amount::mei(10)
    );
    assert_eq!(
        base::corestate::CoreStateRead::wrap(frozen.as_ref())
            .balance(&addr)
            .unwrap(),
        parent.balance(&addr).unwrap()
    );
    assert_ne!(fork.state_root(), parent.state_root());
}

#[test]
fn direct_contract_storage_roundtrips_values() {
    let mut chain = chain();
    let contract = Address::from([
        1u8, 7, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    ]);
    chain
        .set_contract_kv(&contract, Value::Bytes(vec![1]), Value::U64(42))
        .unwrap();
    let stored = chain
        .get_contract_kv(&contract, &Value::Bytes(vec![1]))
        .unwrap();
    assert_eq!(
        stored,
        devchain::sim::simchain::ContractKvRead::Active(Value::U64(42))
    );
}

#[test]
fn loaded_hvm_code_is_visible_to_view_execution() {
    let mut chain = chain();
    let contract = ContractAddress::from_addr(
        Address::from([
            1u8, 8, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        ]),
        &test_address_policy(),
    )
    .unwrap();
    let sto = compiler::compile(
        "pragma fitsh 1.0.0\ncontract Loaded {\n function external entry() -> u64 { return 7 }\n}\n",
    &test_address_policy())
    .unwrap()
    .0
    .into_sto();
    chain.load_contract_sto(&contract, &sto).unwrap();
    assert_eq!(chain.contract_sto(&contract).unwrap(), Some(sto));
}

#[test]
fn fitsh_literal_parser_preserves_value_shapes() {
    assert_eq!(
        parse_fitsh_literal("42", &test_address_policy()).unwrap(),
        Value::U64(42)
    );
    assert_eq!(
        parse_fitsh_literal("0x0102", &test_address_policy()).unwrap(),
        Value::Bytes(vec![1, 2])
    );
    assert_eq!(
        parse_fitsh_literal("18446744073709551616", &test_address_policy()).unwrap(),
        Value::U128(18_446_744_073_709_551_616)
    );
}

#[test]
fn unknown_state_fields_fail_with_line_context() {
    let names = HashMap::new();
    let error = parse_state_json(
        "{\n  \"height\": 1,\n  \"mystery\": 2\n}",
        &names,
        test_address_policy().context(),
    )
    .unwrap_err();
    assert!(error.msg.contains("line 3"), "{error}");
}

#[test]
fn asset_meta_state_setup_resolves_issuers_and_writes_consensus_rows() {
    let mut chain = chain();
    let issuer = chain.register_account("alice", "asset issuer").unwrap();
    let names = HashMap::from([("alice".to_owned(), issuer)]);
    let setup = parse_state_json(
        r#"{"asset_metas":{"11":{"issuer":"alice","cap":"1000000000","decimals":8}}}"#,
        &names,
        test_address_policy().context(),
    )
    .unwrap();
    assert_eq!(setup.asset_metas.len(), 1);
    let meta = &setup.asset_metas[0];
    assert_eq!(meta.issuer, issuer);
    assert_eq!(meta.serial.uint(), 11);
    assert_eq!(meta.supply.uint(), 1_000_000_000);
    assert_eq!(meta.ticket.as_ref(), b"TEST");
    assert_eq!(meta.name.as_ref(), b"asset 11");

    chain.apply_state_setup(&setup).unwrap();
    let key = base::numeric_state_key(0x11, &Fold64::from(11).unwrap());
    let raw = chain.state_get(&key).unwrap().expect("asset metadata row");
    let (stored, used) = AssetSmelt::decode(&raw, test_address_policy().context()).unwrap();
    assert_eq!(used, raw.len());
    assert_eq!(stored, *meta);
}

#[test]
fn contract_storage_reads_observe_rent_expiry_without_rewriting_raw_slots() {
    let mut chain = chain();
    let contract = Address::from([
        1u8, 9, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    ]);
    let key = Value::Bytes(vec![1]);
    chain
        .set_contract_kv_with_periods(&contract, key.clone(), Value::U64(42), 1)
        .unwrap();

    chain.advance(99, None).unwrap();
    let active_root = chain.state_root();
    assert_eq!(
        chain.get_contract_kv(&contract, &key).unwrap(),
        devchain::sim::simchain::ContractKvRead::Active(Value::U64(42))
    );
    assert_eq!(chain.state_root(), active_root, "reads do not mutate state");
    chain.advance(1, None).unwrap();
    let expired_root = chain.state_root();
    assert_eq!(
        chain.get_contract_kv(&contract, &key).unwrap(),
        devchain::sim::simchain::ContractKvRead::Absent
    );
    assert_eq!(chain.state_root(), expired_root, "expiry is lazy");
}

fn test_address_policy() -> chain_policy::ChainPolicy {
    hvm_address::VmPolicy::bind_versions(
        chain_policy::ChainPolicy::from_bits(35, chain_policy::Signer::ReservedLow32(0)).unwrap(),
        1,
        5,
    )
    .unwrap()
}
