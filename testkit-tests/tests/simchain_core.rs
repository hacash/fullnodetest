//! T6a `SimChain` core coverage: the PLAN T6 execution substrate.
//!
//! - deploy + call through real signed type-3 transactions (receipt carries
//!   logs, write set, gas buckets; block author collects the fees)
//! - determinism: the same scenario twice reproduces identical transaction
//!   hashes, state roots and durable state byte-for-byte
//! - increasing timestamps make identical inputs distinct transactions (no
//!   duplicate judgment)
//! - state.json parsing (fields, names vs readable addresses, unknown-field
//!   errors)
//! - `.code` loading through `contract_set_sync_edition` (callable, edition
//!   identical to a real deploy, no Construct)
//! - `advance`: height, lazy rent decay, block-producer reward, and the raw
//!   storage layout cross-check of direct KV writes against a real SNEW
//! - fork isolation: fork writes never touch the parent state
//!
//! Run: cargo test -p testkit --test simchain_core

use std::collections::HashMap;
use std::sync::Arc;

use base::ExecutionServices;
use field::{Address, Amount, Uint1, Uint4};
use protocol::tx_std::StdTransaction;
use sys::Account;
use testkit::sim::context::TestContext;
use testkit::sim::simchain::{
    ContractKvRead, SIM_TIMESTAMP_ORIGIN, SimChain, parse_fitsh_literal, parse_state_json,
};
use testkit::sim::tx::DummyTx;
use vm::action::{
    ContractDeploy, ContractMainCall, contract_deploy_charge_bytes, contract_protocol_cost_min,
};
use vm::fitshc::compiler;
use vm::{Bytecode, ContractAddress, Value, build_call_codes};

// ====================================================================== fixture

/// Storage contract: `entry` SNEWs key 0x01.  `rent_periods` 1000 keeps the
/// storage gas under the mainnet per-tx bucket ceiling; the 30000 variant
/// (maximal periods) needs the unbounded profile and is what a direct env
/// write with "full credit" must reproduce byte-for-byte.
fn sim_contract(rent_periods: u32) -> String {
    format!(
        r#"
pragma fitsh 1.0.0
contract SimStore {{
    function load_u64(key: bytes) -> u64 {{
        var v = storage_load(key)
        if v is nil {{ return 0 }}
        return v
    }}
    function save_u64(key: bytes, val: u64) {{
        var st = storage_stat(key)
        if st is nil {{
            storage_new(key, val, {rent_periods})
        }} else {{
            storage_edit(key, val)
        }}
    }}
    function external entry(n: u64) -> u64 {{
        var old = self.load_u64(0x01)
        self.save_u64(0x01, old + n)
        return old
    }}
}}
"#
    )
}

const STATE_JSON: &str = r#"
{
  "height": 1000,
  "author": "1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9",
  "balances": {
    "alice": { "hac": "1000000:248", "sat": 5 },
    "caller": { "hac": "1000000:248" }
  },
  "storage": {}
}
"#;

fn sim_sto() -> vm::contract::ContractSto {
    sim_sto_with(1000)
}

fn sim_sto_with(rent_periods: u32) -> vm::contract::ContractSto {
    let (contract, _, _) =
        compiler::compile(&sim_contract(rent_periods)).expect("sim contract compiles");
    contract.into_sto()
}

/// scenario chain: state.json at height 1000, alice + caller funded.
fn scenario_chain() -> (SimChain, Account) {
    scenario_with(
        Arc::new(app::standard_registry().unwrap()),
        &hacash_params::MAINNET_PARAMS,
    )
}

fn scenario_with(
    services: Arc<dyn ExecutionServices>,
    params: &'static hacash_params::HacashParams,
) -> (SimChain, Account) {
    let mut chain = SimChain::with_vm_source(services, params).unwrap();
    let alice_addr = chain.register_account("alice", "alice-pass").unwrap();
    let caller_addr = Address::from(*chain.caller().address());
    let names = HashMap::from([
        ("alice".to_string(), alice_addr),
        ("caller".to_string(), caller_addr),
    ]);
    let setup = parse_state_json(STATE_JSON, &names).unwrap();
    chain.apply_state_setup(&setup).unwrap();
    let alice = chain.account("alice").unwrap().clone();
    (chain, alice)
}

fn protocol_cost(services: Arc<dyn ExecutionServices>, sto: &vm::contract::ContractSto) -> Amount {
    let params = services.vm_params().unwrap().clone();
    let mut ctx = TestContext::new(services, Arc::new(DummyTx));
    base::init_block_contract_storage_budget(&mut ctx.layer, &params, 1).unwrap();
    contract_protocol_cost_min(&ctx, contract_deploy_charge_bytes(sto), 10_000).unwrap()
}

/// Deploy `SimStore` by `by` (nonce 1..): returns the calculated address.
fn deploy(chain: &mut SimChain, by: &Account) -> ContractAddress {
    deploy_sto(chain, by, &sim_sto())
}

fn deploy_sto(
    chain: &mut SimChain,
    by: &Account,
    sto: &vm::contract::ContractSto,
) -> ContractAddress {
    let main = Address::from(*by.address());
    let nonce = chain.take_deploy_nonce(&main);
    assert_eq!(nonce, 1, "first deploy of this deployer");
    let caddr = SimChain::contract_address(&main, nonce);
    let mut act = ContractDeploy::new();
    act.nonce = Uint4::from(nonce);
    act.protocol_cost = protocol_cost(chain.services(), sto);
    act.contract = sto.clone();
    let mut tx = StdTransaction::new_by(
        hacash_params::TX_TYPE_3,
        main,
        Amount::from("1:244").unwrap(),
        0,
    );
    tx.gas_max = Uint1::from(99u8);
    tx.push_action_in(Arc::new(act));
    chain.execute_signed(tx, by, &[]).expect_success();
    caddr
}

/// Main-call tx calling `entry(n)`; `with_log` appends one LOG1 so receipts
/// carry an observable log entry.
fn call_tx(by: &Account, caddr: &ContractAddress, n: u64, with_log: bool) -> StdTransaction {
    call_tx_gas(by, caddr, n, with_log, 99)
}

/// `gas_max = 0` is the PLAN `--unbounded` form: type-3 initializes no gas
/// escrow at all (needed for the maximal-period SNEW cross-check).
fn call_tx_gas(
    by: &Account,
    caddr: &ContractAddress,
    n: u64,
    with_log: bool,
    gas_max: u8,
) -> StdTransaction {
    let main = Address::from(*by.address());
    let mut codes = build_call_codes("entry", &[Value::U64(n)]).unwrap();
    assert_eq!(codes.last(), Some(&(Bytecode::RET as u8)));
    codes.pop(); // drop trailing RET
    if with_log {
        codes.push(Bytecode::POP as u8); // drop the CALLEXT return value
        codes.push(Bytecode::PBUF as u8);
        codes.push(3);
        codes.extend_from_slice(b"sim");
        codes.push(Bytecode::PU8 as u8);
        codes.push(42);
        codes.push(Bytecode::LOG1 as u8);
    }
    codes.push(Bytecode::PNIL as u8);
    codes.push(Bytecode::RET as u8);
    let act = ContractMainCall::from_bytecode(codes).unwrap();
    let mut tx = StdTransaction::new_by(
        hacash_params::TX_TYPE_3,
        main,
        Amount::from("1:244").unwrap(),
        0,
    );
    tx.gas_max = Uint1::from(gas_max);
    // addrlist: [main, contract] — CALLEXT resolves the target at depth 1.
    tx.addrlist = field::AddrOrList::from_list(vec![main, caddr.to_addr()]).unwrap();
    tx.push_action_in(Arc::new(act));
    tx
}

/// Durable key of one contract KV slot (`0xcd` + plain slot tag + addr + key).
fn kv_slot_key(caddr: &ContractAddress, key: &[u8]) -> Vec<u8> {
    assert!(Address::SIZE + key.len() <= field::Hash::SIZE, "plain slot");
    let mut out = Vec::with_capacity(2 + Address::SIZE + key.len());
    out.push(0xcd);
    out.push(0x00);
    out.extend_from_slice(caddr.as_ref());
    out.extend_from_slice(key);
    out
}

/// Decode (charge_height, live_credit) from raw `ValueSto` bytes.
fn parse_value_sto(raw: &[u8]) -> (u64, u32) {
    assert!(raw.len() >= 13, "value sto too short");
    let mut charge = [0u8; 8];
    charge[3..].copy_from_slice(&raw[0..5]);
    let live = u32::from_be_bytes(raw[5..9].try_into().unwrap());
    (u64::from_be_bytes(charge), live)
}

fn hac_of(chain: &SimChain, addr: &Address) -> u128 {
    chain
        .balance(addr)
        .unwrap()
        .map(|b| b.hacash.to_unit_u128(field::UNIT_238).unwrap())
        .unwrap_or(0)
}

// ====================================================================== tests

/// PLAN "execution base": deploy + call execute like node blocks; the receipt
/// carries the block log, the settled write set and per-bucket gas; the block
/// author receives the transaction fee (`execute_block` fee settlement).
#[test]
fn deploy_and_call_receipt_has_logs_writes_and_gas() {
    let (mut chain, alice) = scenario_chain();
    let author = chain.author();
    let fee_238 = Amount::from("1:244")
        .unwrap()
        .to_unit_u128(field::UNIT_238)
        .unwrap();
    let author_before = hac_of(&chain, &author);
    let alice_before = hac_of(&chain, &Address::from(*alice.address()));

    let caddr = deploy(&mut chain, &alice);
    assert_eq!(chain.height(), 1001, "deploy executes at state height + 1");

    // deploy receipt: fee flows to the state.json author
    assert_eq!(
        hac_of(&chain, &author),
        author_before + fee_238,
        "block author collects the deploy fee"
    );
    assert!(
        hac_of(&chain, &Address::from(*alice.address())) < alice_before,
        "deployer pays fee + protocol cost + gas"
    );

    // the deployed contract is address-calculated and stored
    let stored = chain
        .contract_sto(&caddr)
        .unwrap()
        .expect("contract stored");
    assert_eq!(stored, sim_sto());

    let receipt = chain.execute_signed(call_tx(&alice, &caddr, 7, true), &alice, &[]);
    receipt.expect_success();
    assert_eq!(receipt.height, 1002);
    assert_eq!(
        receipt.timestamp,
        SIM_TIMESTAMP_ORIGIN + 1,
        "second stamped tx"
    );
    assert!(receipt.gas_buckets.total() > 0, "per-bucket gas observed");

    // receipt carries the block log (the LOG1 from the main-call codes)
    assert_eq!(receipt.logs.len(), 1);
    assert_eq!(receipt.logs[0].topic, "vm");
    assert!(!receipt.logs[0].data.is_empty());

    // receipt carries the storage write: the 0x01 slot exists with live credit
    let slot = kv_slot_key(&caddr, &[0x01]);
    let write = receipt
        .writes
        .iter()
        .find(|w| w.key == slot)
        .expect("storage slot in write set");
    let raw = write.value.as_ref().unwrap();
    let (charge, live) = parse_value_sto(raw);
    assert_eq!(charge, 1002, "slot charged at the executing height");
    assert!(live > 0, "SNEW leaves live credit");

    // settled state is observable through the read view
    assert_eq!(
        chain.state_get(&slot).unwrap().as_deref(),
        Some(raw.as_slice())
    );

    // the call fee also reached the author
    assert_eq!(hac_of(&chain, &author), author_before + 2 * fee_238);
}

/// PLAN determinism: the same scenario twice → identical hashes, state roots
/// and durable entries.  The second call is byte-identical input to the first
/// and still succeeds: the increasing timestamp makes it a different hash, so
/// the duplicate-tx check never fires ("same input yields the same tx hashes; no duplicate rejection").
#[test]
fn deterministic_replay_and_same_input_not_judged_duplicate() {
    fn scenario() -> (
        Vec<(
            field::Hash,
            u64,
            u64,
            bool,
            Vec<(String, Vec<u8>)>,
            Vec<(Vec<u8>, Option<Vec<u8>>)>,
            (i64, i64, i64),
        )>,
        field::Hash,
        usize,
    ) {
        let (mut chain, alice) = scenario_chain();
        let caddr = deploy(&mut chain, &alice);
        let first = chain.execute_signed(call_tx(&alice, &caddr, 7, true), &alice, &[]);
        let second = chain.execute_signed(call_tx(&alice, &caddr, 7, true), &alice, &[]);
        let advance = chain.advance(3, None).unwrap();
        let receipts = std::iter::once(first)
            .chain(std::iter::once(second))
            .chain(advance)
            .map(|r| {
                (
                    r.tx_hash,
                    r.height,
                    r.timestamp,
                    r.success,
                    r.logs
                        .iter()
                        .map(|l| (l.topic.clone(), l.data.clone()))
                        .collect::<Vec<_>>(),
                    r.writes
                        .iter()
                        .map(|w| (w.key.clone(), w.value.clone()))
                        .collect::<Vec<_>>(),
                    (
                        r.gas_buckets.compute,
                        r.gas_buckets.resource,
                        r.gas_buckets.storage,
                    ),
                )
            })
            .collect::<Vec<_>>();
        (receipts, chain.state_root(), chain.disk_entries().len())
    }

    let left = scenario();
    let right = scenario();
    assert_eq!(left.0, right.0, "receipts reproduce exactly");
    assert_eq!(left.1, right.1, "state roots identical");
    assert_eq!(left.2, right.2);

    // the two identical calls succeeded with distinct hashes / timestamps
    let (h1, _, t1, ok1, _, _, _) = &left.0[0];
    let (h2, _, t2, ok2, _, _, _) = &left.0[1];
    assert!(
        *ok1 && *ok2,
        "identical input twice: no duplicate rejection"
    );
    assert_ne!(h1, h2);
    assert_eq!(t2 - t1, 1, "timestamps increase by execution order");
}

/// state.json: every documented field parses (names and readable addresses),
/// omitted subfields default to zero, unknown fields are errors.
#[test]
fn state_json_fields_names_and_unknown_fields() {
    let mut probe = SimChain::new().unwrap();
    let alice = probe.register_account("alice", "alice-pass").unwrap();
    let caller = Address::from(*probe.caller().address());
    // a contract address the storage name maps to (peek does not consume)
    let caller_contract = probe.peek_deploy_address(&caller);
    let names = HashMap::from([
        ("alice".to_string(), alice),
        ("caller".to_string(), caller),
        ("AmmBase".to_string(), caller_contract.to_addr()),
    ]);

    let full = r#"{
      "height": 100000,
      "author": "1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9",
      "balances": {
        "alice": { "hac": "100:248", "sat": 7, "diamonds": ["WTYUIA"],
                   "assets": [{ "serial": 1028, "amount": 1000 }] },
        "1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9": { "hac": "1:248" }
      },
      "storage": {
        "AmmBase": [{ "key": "0x01", "value": "10" }]
      }
    }"#;
    let setup = parse_state_json(full, &names).unwrap();
    assert_eq!(setup.height, 100000);
    assert_eq!(
        setup.author,
        Address::from_readable("1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9").unwrap()
    );
    assert_eq!(setup.storage[0].0, caller_contract.to_addr());
    assert_eq!(setup.balances.len(), 2);
    let alice_setup = setup
        .balances
        .iter()
        .find(|(addr, _)| *addr == alice)
        .unwrap();
    assert_eq!(
        alice_setup
            .1
            .hac
            .as_ref()
            .unwrap()
            .to_unit_u128(field::UNIT_238)
            .unwrap(),
        100 * 10u128.pow(10)
    );
    assert_eq!(alice_setup.1.sat, Some(7));
    assert_eq!(alice_setup.1.diamonds, ["WTYUIA".to_string()]);
    assert_eq!(alice_setup.1.assets, [(1028, 1000)]);
    // readable address keys resolve without a name entry
    assert!(
        setup
            .balances
            .iter()
            .any(|(addr, s)| addr == &setup.author && s.hac.is_some())
    );
    // storage: name key, fitsh literals
    assert_eq!(setup.storage.len(), 1);
    assert_eq!(setup.storage[0].0, caller_contract.to_addr());
    assert_eq!(setup.storage[0].1[0].0, Value::Bytes(vec![0x01]));
    assert_eq!(setup.storage[0].1[0].1, Value::U64(10));

    // applied: balances / diamonds / assets / storage land in state
    let mut chain = SimChain::new().unwrap();
    chain.register_account("alice", "alice-pass").unwrap();
    let names2 = HashMap::from([
        ("alice".to_string(), alice),
        ("AmmBase".to_string(), caller_contract.to_addr()),
    ]);
    let setup2 = parse_state_json(full, &names2).unwrap();
    chain.apply_state_setup(&setup2).unwrap();
    assert_eq!(chain.height(), 100000);
    let balance = chain.balance(&alice).unwrap().unwrap();
    assert_eq!(balance.satoshi.to_satoshi().uint(), 7);
    assert_eq!(balance.assets.as_list().len(), 1);
    assert_eq!(balance.diamond.to_diamond().unwrap().uint(), 1);
    assert_eq!(
        balance.hacash.to_unit_u128(field::UNIT_238).unwrap(),
        100 * 10u128.pow(10)
    );
    let slot = kv_slot_key(&caller_contract, &[0x01]);
    assert!(chain.state_get(&slot).unwrap().is_some(), "storage written");

    // omitted subfields default to zero
    let minimal = r#"{ "height": 5, "balances": { "alice": {} } }"#;
    let setup = parse_state_json(minimal, &names).unwrap();
    let entry = &setup.balances[0].1;
    assert_eq!(entry.hac, None);
    assert_eq!(entry.sat, None);
    assert!(entry.diamonds.is_empty());
    assert!(entry.assets.is_empty());

    // unknown fields are errors at every level
    for (label, bad) in [
        ("top-level", r#"{ "height": 1, "foo": 1 }"#),
        (
            "balances",
            r#"{ "balances": { "alice": { "hac": "1:248", "wow": 1 } } }"#,
        ),
        (
            "asset",
            r#"{ "balances": { "alice": { "assets": [{ "serial": 1, "amount": 1, "x": 1 }] } } }"#,
        ),
        (
            "storage entry",
            r#"{ "storage": { "caller": [{ "key": "1", "value": "2", "z": 3 }] } }"#,
        ),
    ] {
        let err = parse_state_json(bad, &names).unwrap_err().to_string();
        assert!(
            err.contains("unknown"),
            "{label} unknown field must be rejected, got: {err}"
        );
    }

    // unresolvable key: neither a registered name nor a readable address
    let err = parse_state_json(r#"{ "balances": { "nobody": {} } }"#, &names)
        .unwrap_err()
        .to_string();
    assert!(
        err.contains("neither a registered name nor a readable address"),
        "{err}"
    );

    // unknown-field errors carry the line (DEFITEST C1 pin)
    let err = parse_state_json("{\n  \"foo\": 1\n}", &names)
        .unwrap_err()
        .to_string();
    assert!(err.contains("line 2"), "line number in: {err}");
    assert!(
        err.contains("asset_metas"),
        "supported list mentions asset_metas: {err}"
    );
}

/// DEFITEST C1: state.json `asset_metas` registers asset metadata whose
/// durable bytes are identical to a real production `AssetCreate` action's
/// (same key `0x11 || fold64(serial)`, same AssetSmelt wire encoding). The
/// genesis-style setup deliberately skips what belongs to a live chain:
/// the protocol fee, the mint-total bookkeeping, and the issuer supply
/// grant (balances come from the `balances` section).
#[test]
fn asset_metas_disk_bytes_match_production_asset_create() {
    use field::{AssetSmelt, BytesW1, Decode, Fold64, UNIT_MEI};
    use mint_core::action::asset::AssetCreate;
    use testkit::sim::simchain::SimStateSetup;

    // The production action only runs above the mainnet issuance gate
    // (alive height 765432) and within the serial pacing window
    // (1025 + (height - 765432)); the genesis-style setup has neither gate.
    let height = 800_000u64;
    let serial = 20_000u64;
    let supply = 1_000_000_000_000_000u64;

    let mut probe = SimChain::new().unwrap();
    probe.register_account("alice", "asset-meta-pass").unwrap();
    let alice = probe.account("alice").unwrap().clone();
    let alice_addr = Address::from(*alice.address());
    let smelt = AssetSmelt {
        serial: Fold64::from(serial).unwrap(),
        supply: Fold64::from(supply).unwrap(),
        decimal: Uint1::from(8u8),
        issuer: alice_addr,
        ticket: BytesW1::from(b"TEST".to_vec()).unwrap(),
        name: BytesW1::from(b"asset 20000".to_vec()).unwrap(),
    };

    // ---- reference: a real signed production AssetCreate transaction
    let mut prod = SimChain::new().unwrap();
    let height_only = SimStateSetup {
        height,
        ..Default::default()
    };
    prod.apply_state_setup(&height_only).unwrap();
    prod.set_balance_hac(&alice_addr, Amount::from("1000000:248").unwrap())
        .unwrap();
    let mut act = AssetCreate::default();
    act.metadata = smelt.clone();
    act.protocol_cost = Amount::small(
        hacash_params::MAINNET_PARAMS
            .mint_rules
            .block_reward_number(height),
        UNIT_MEI,
    );
    let mut tx = StdTransaction::new_by(
        hacash_params::TX_TYPE_3,
        alice_addr,
        Amount::from("1:244").unwrap(),
        0,
    );
    tx.gas_max = Uint1::from(99u8);
    tx.push_action_in(Arc::new(act));
    prod.execute_signed(tx, &alice, &[]).expect_success();

    // ---- genesis-style: state.json asset_metas
    let names = HashMap::from([("alice".to_string(), alice_addr)]);
    let json = format!(
        r#"{{
  "height": {height},
  "asset_metas": {{
    "{serial}": {{ "issuer": "alice", "cap": {supply}, "decimals": 8,
                   "ticket": "TEST", "name": "asset 20000" }}
  }}
}}"#
    );
    let setup = parse_state_json(&json, &names).unwrap();
    let mut genesis = SimChain::new().unwrap();
    genesis.apply_state_setup(&setup).unwrap();

    // Byte-identical metadata record.
    let key = base::numeric_state_key(0x11, &Fold64::from(serial).unwrap());
    let prod_raw = prod.state_get(&key).unwrap().expect("production record");
    let genesis_raw = genesis.state_get(&key).unwrap().expect("genesis record");
    assert_eq!(
        prod_raw, genesis_raw,
        "asset_metas bytes must equal AssetCreate's"
    );
    let (decoded, used) = AssetSmelt::decode(&genesis_raw).unwrap();
    assert_eq!(used, genesis_raw.len());
    assert_eq!(decoded, smelt);

    // The documented divergence: production grants the issuer the whole
    // supply and burns the fee into mint totals; genesis does neither —
    // balances stay in the `balances` section.
    assert!(
        genesis.balance(&alice_addr).unwrap().is_none(),
        "genesis setup grants no automatic issuer balance"
    );
    let prod_bal = prod.balance(&alice_addr).unwrap().unwrap();
    assert_eq!(
        prod_bal.assets.as_list()[0].amount.uint(),
        supply,
        "production grants the issuer the supply"
    );

    // Duplicate registration is an error, like on-chain creation.
    let err = genesis.set_asset_meta(&smelt).unwrap_err().to_string();
    assert!(err.contains("already exists"), "{err}");
}

/// DEFITEST C1: `asset_metas` issuers resolve through the run's name table
/// (accounts and precomputed deploy addresses), bad values report lines.
#[test]
fn asset_metas_issuers_names_and_error_lines() {
    use field::{Decode, Fold64};

    let mut probe = SimChain::new().unwrap();
    let alice_addr = probe.register_account("alice", "pool-pass").unwrap();
    // The address the next deploy by alice will get (planner-style
    // precomputation — what the CLI's name table carries).
    let pool = probe.peek_deploy_address(&alice_addr).to_addr();
    let names = HashMap::from([
        ("alice".to_string(), alice_addr),
        ("Pool".to_string(), pool),
    ]);

    let json = r#"{
  "asset_metas": {
    "11": { "issuer": "Pool", "cap": "1000000000", "decimals": 8 },
    "1028": { "issuer": "alice", "cap": 1677721600000000, "decimals": 8 }
  }
}"#;
    let setup = parse_state_json(json, &names).unwrap();
    assert_eq!(setup.asset_metas.len(), 2);
    let lp = &setup.asset_metas[0];
    assert_eq!(lp.serial.uint(), 11);
    assert_eq!(
        lp.issuer, pool,
        "contract-name issuer resolves to the deploy address"
    );
    assert_eq!(lp.supply.uint(), 1_000_000_000, "string cap parses");
    assert_eq!(lp.decimal.uint(), 8);
    assert_eq!(lp.ticket.as_ref(), &b"TEST"[..], "default ticket");
    assert_eq!(lp.name.as_ref(), &b"asset 11"[..], "default name");
    assert_eq!(setup.asset_metas[1].issuer, alice_addr);

    // Applied: the record is on disk, the issuer is the future pool address.
    let mut chain = SimChain::new().unwrap();
    chain.apply_state_setup(&setup).unwrap();
    let key = base::numeric_state_key(0x11, &Fold64::from(11).unwrap());
    let raw = chain.state_get(&key).unwrap().expect("lp meta written");
    let (smelt, _) = field::AssetSmelt::decode(&raw).unwrap();
    assert_eq!(smelt.issuer, pool);

    // Bad values carry the offending line (1-based).
    for (needle, line, bad) in [
        (
            "canonical decimal serial",
            3,
            "{\n\n  \"asset_metas\": { \"0128\": {} }\n}",
        ),
        (
            "serial cannot be zero",
            2,
            "{\n  \"asset_metas\": { \"0\": { \"issuer\": \"alice\", \"cap\": 1, \"decimals\": 8 } }\n}",
        ),
        (
            "missing 'issuer'",
            3,
            "{\n  \"asset_metas\": {\n    \"11\": { \"cap\": 5, \"decimals\": 8 }\n  }\n}",
        ),
        (
            "greater than zero",
            4,
            "{\n  \"asset_metas\": {\n    \"11\": { \"issuer\": \"alice\",\n             \"cap\": 0, \"decimals\": 8 }\n  }\n}",
        ),
        (
            "cannot exceed 16",
            4,
            "{\n  \"asset_metas\": {\n    \"11\": { \"issuer\": \"alice\", \"cap\": 5,\n             \"decimals\": 17 }\n  }\n}",
        ),
        (
            "unknown field 'nope'",
            4,
            "{\n  \"asset_metas\": {\n    \"11\": { \"issuer\": \"alice\", \"cap\": 5, \"decimals\": 8,\n             \"nope\": 1 }\n  }\n}",
        ),
        (
            "neither a registered name nor a readable address",
            3,
            "{\n  \"asset_metas\": {\n    \"11\": { \"issuer\": \"ghost\", \"cap\": 5, \"decimals\": 8 }\n  }\n}",
        ),
    ] {
        let err = parse_state_json(bad, &names).unwrap_err().to_string();
        assert!(
            err.contains(needle) && err.contains(&format!("line {line}")),
            "expected '{needle}' with line {line}, got: {err}"
        );
    }
}

/// `.code` loading: `contract_set_sync_edition` write, no deploy transaction,
/// no Construct run — the contract is callable afterwards and its edition
/// matches a real deploy's.
#[test]
fn code_file_load_makes_contract_callable() {
    let sto = sim_sto();
    let code = field::Encode::encode(&sto); // .code file content

    // reference: a real deploy's edition
    let (mut deployed, alice) = scenario_chain();
    let daddr = deploy(&mut deployed, &alice);
    let deployed_edition = vm::VMStateRead::wrap(&deployed.read_view())
        .contract_edition(&daddr)
        .unwrap()
        .expect("deployed edition");

    // fresh chain: load the .code at the same calculated address
    let (mut chain, _) = scenario_chain();
    let caller = chain.caller().clone();
    let caddr = chain.peek_deploy_address(&Address::from(*caller.address()));
    chain.load_contract_code(&caddr, &code).unwrap();

    assert_eq!(chain.contract_sto(&caddr).unwrap().unwrap(), sto);
    let edition = vm::VMStateRead::wrap(&chain.read_view())
        .contract_edition(&caddr)
        .unwrap()
        .expect("loaded edition");
    assert_eq!(
        edition, deployed_edition,
        "calc_edition matches a real deploy"
    );

    // no block was consumed and no Construct ran: first entry call runs at the
    // state height + 1 and starts from empty storage (returns old = 0).
    assert_eq!(chain.height(), 1000, "env write does not mine a block");
    let receipt = chain.execute_signed(call_tx(&caller, &caddr, 5, false), &caller, &[]);
    receipt.expect_success();
    assert_eq!(receipt.height, 1001);

    // trailing garbage in a .code file is rejected
    let mut bad = code.clone();
    bad.push(0xff);
    assert!(chain.load_contract_code(&caddr, &bad).is_err());
}

/// `advance`: height increases, the producer receives the block rewards, rent
/// decay is lazy (raw slot untouched until the next read settles it) and a
/// later read charges the decayed credit at the advanced height.
#[test]
fn advance_height_rent_and_producer_reward() {
    let (mut chain, alice) = scenario_chain();
    let bob_addr = chain.register_account("bob", "bob-pass").unwrap();

    let caddr = deploy(&mut chain, &alice); // height 1001
    chain
        .execute_signed(call_tx(&alice, &caddr, 7, false), &alice, &[])
        .expect_success(); // height 1002: SNEW with 30000 periods
    let slot = kv_slot_key(&caddr, &[0x01]);
    let raw = chain.state_get(&slot).unwrap().expect("slot written");
    let (charge0, live0) = parse_value_sto(&raw);
    assert_eq!(charge0, 1002);

    // advance 500 empty blocks produced by bob
    let receipts = chain.advance(500, Some(bob_addr)).unwrap();
    assert_eq!(receipts.len(), 500);
    assert!(receipts.iter().all(|r| r.success));
    assert_eq!(chain.height(), 1502);

    // rent decay is lazy: the settled slot bytes are untouched by advancing
    assert_eq!(chain.state_get(&slot).unwrap().as_deref(), Some(&raw[..]));

    // bob received 500 × the mainnet block reward at heights 1003..=1502
    // (schedule step 0 → 1 HAC per block)
    assert_eq!(
        hac_of(&chain, &bob_addr),
        Amount::mei(500).to_unit_u128(field::UNIT_238).unwrap(),
        "advance by: the producer collects block rewards"
    );

    // a later storage read settles the decay: charged at the new height with
    // live credit reduced by elapsed blocks × unit (1503 - 1002 = 501 blocks,
    // unit = value size 8 + base 20 = 28).
    chain
        .execute_signed(call_tx(&alice, &caddr, 3, false), &alice, &[])
        .expect_success(); // height 1503
    let raw2 = chain.state_get(&slot).unwrap().expect("slot still there");
    let (charge1, live1) = parse_value_sto(&raw2);
    assert_eq!(charge1, 1503);
    let unit = 28u32;
    assert_eq!(
        live0 - live1,
        501 * unit,
        "rent decayed over the advanced blocks"
    );
}

/// The raw contract-KV layout written by `set_contract_kv_with_periods`
/// (state.json `storage` and the `storage` env step) is byte-identical to a
/// real SNEW executed on-chain with the same rent period.  3000 periods keeps
/// the storage gas under the per-tx budget; `set_contract_kv` itself is the
/// maximal-periods ("credit filled to the max") form of the same writer.
#[test]
fn direct_storage_write_matches_real_snew() {
    let sto = sim_sto_with(3000);

    // chain X: deploy + call → real SNEW at height 1002
    let (mut x, alice) = scenario_chain();
    let xaddr = deploy_sto(&mut x, &alice, &sto);
    let xr = x.execute_signed(call_tx(&alice, &xaddr, 7, false), &alice, &[]);
    xr.expect_success();
    let slot = kv_slot_key(&xaddr, &[0x01]);
    let real = x.state_get(&slot).unwrap().expect("real SNEW slot");

    // chain Y: same deploy, advance one block to reach height 1002, then the
    // direct env write at the same height and period count
    let (mut y, alice2) = scenario_chain();
    let yaddr = deploy_sto(&mut y, &alice2, &sto);
    assert_eq!(yaddr, xaddr, "same deployer + nonce → same address");
    y.advance(1, None).unwrap();
    assert_eq!(y.height(), 1002);
    y.set_contract_kv_with_periods(
        &yaddr.to_addr(),
        Value::Bytes(vec![0x01]),
        Value::U64(7),
        3000,
    )
    .unwrap();

    let direct = y.state_get(&slot).unwrap().expect("direct write slot");
    assert_eq!(
        real, direct,
        "direct KV write must equal a real SNEW byte-for-byte"
    );
}

/// T12 read side: `get_contract_kv` reads back exactly what the write side
/// laid down — the real SNEW slot and the direct env write classify
/// identically (`Active(U64(7))`), an unset key reads `Absent`, and a read
/// never mutates the raw slot (the rent decay stays lazy).
#[test]
fn direct_storage_read_matches_real_snew() {
    let sto = sim_sto_with(3000);

    // chain X: deploy + call → real SNEW at height 1002, then the read
    let (mut x, alice) = scenario_chain();
    let xaddr = deploy_sto(&mut x, &alice, &sto);
    let xr = x.execute_signed(call_tx(&alice, &xaddr, 7, false), &alice, &[]);
    xr.expect_success();
    let key = Value::Bytes(vec![0x01]);
    let slot = kv_slot_key(&xaddr, &[0x01]);
    let raw_before = x.state_get(&slot).unwrap().expect("real SNEW slot");
    let read = x.get_contract_kv(&xaddr.to_addr(), &key).unwrap();
    assert_eq!(
        read,
        ContractKvRead::Active(Value::U64(7)),
        "a real SNEW slot reads back the value"
    );
    assert_eq!(
        x.state_get(&slot).unwrap().as_deref(),
        Some(&raw_before[..]),
        "the read must leave the raw slot bytes untouched"
    );

    // chain Y: the direct env write classifies identically
    let (mut y, alice2) = scenario_chain();
    let yaddr = deploy_sto(&mut y, &alice2, &sto);
    y.advance(1, None).unwrap();
    y.set_contract_kv_with_periods(&yaddr.to_addr(), key.clone(), Value::U64(7), 3000)
        .unwrap();
    let ry = y.get_contract_kv(&yaddr.to_addr(), &key).unwrap();
    assert_eq!(ry, read, "direct write and real SNEW read back the same");

    // unset key: Absent (what the contract-side read returns Nil on)
    let absent = x
        .get_contract_kv(&xaddr.to_addr(), &Value::Bytes(vec![0xDD]))
        .unwrap();
    assert_eq!(absent, ContractKvRead::Absent, "unset key reads Absent");
}

/// T12 rent boundary: a one-period write stays `Active` one block short of
/// the period end and settles to `Absent` exactly at it (1 period =
/// `SpaceCap::storage_period` = 100 blocks), without the slot bytes ever
/// being rewritten by a read.
#[test]
fn get_contract_kv_settles_the_rent_boundary() {
    let (mut chain, alice) = scenario_chain();
    let caddr = deploy(&mut chain, &alice); // height 1001
    let key = Value::Bytes(vec![0x01]);
    chain
        .set_contract_kv_with_periods(&caddr.to_addr(), key.clone(), Value::U64(7), 1)
        .unwrap(); // written at height 1001, live credit = unit × 100 blocks
    let slot = kv_slot_key(&caddr, &[0x01]);
    let raw = chain.state_get(&slot).unwrap().expect("slot written");

    // 99 blocks elapsed: one block of credit left → Active
    chain.advance(99, None).unwrap();
    assert_eq!(chain.height(), 1100);
    assert_eq!(
        chain.get_contract_kv(&caddr.to_addr(), &key).unwrap(),
        ContractKvRead::Active(Value::U64(7)),
        "one block short of the period end the slot is still live"
    );

    // one more block: the credit burns out exactly → Absent; the raw slot
    // bytes stay where the write left them (reads never write back)
    chain.advance(1, None).unwrap();
    assert_eq!(
        chain.get_contract_kv(&caddr.to_addr(), &key).unwrap(),
        ContractKvRead::Absent,
        "the settled boundary reads Absent"
    );
    assert_eq!(
        chain.state_get(&slot).unwrap().as_deref(),
        Some(&raw[..]),
        "reads never rewrite the slot"
    );
}

// ====================================================================== recoverable slots (T13 nail)

/// The vm's public read-only verdict for one slot, with the same unit base
/// the sim chain configures (`GasExtra::storege_value_base_size` default).
fn verdict_of(chain: &SimChain, caddr: &ContractAddress, key: &Value) -> vm::ContractKvVerdict {
    let view = chain.read_view();
    let cap = vm::calc::SpaceCap::new(chain.height());
    vm::VMStateRead::wrap(&view)
        .contract_kv_verdict(20, &cap, chain.height(), &caddr.to_addr(), key)
        .expect("verdict read succeeds")
}

/// T13 nail (recover classification end to end): the ONLY way a
/// `Recoverable` slot could exist used to be a real SEDIT chain — the raw
/// injector could not set the recover credit, so the classification had no
/// test path.  `SimChain::write_contract_kv_raw(.., live_periods = 0,
/// recover_periods)` injects the recoverable state directly; the read API
/// then reports `Recoverable` and the vm's public verdict raises the exact
/// directed fault a contract `storage.get` faults with
/// (`StorageNotActive`), until the recover credit itself burns out.
#[test]
fn recoverable_slot_faults_storage_not_active_through_the_read_api() {
    let (mut chain, alice) = scenario_chain();
    let caddr = deploy(&mut chain, &alice); // height 1001
    let key = Value::Bytes(vec![0x07]);
    let slot = kv_slot_key(&caddr, &[0x07]);
    let period = vm::calc::SpaceCap::new(chain.height()).storage_period;

    // Inject the recoverable state: zero live credit, 3000 periods of
    // recover credit — on a real chain reachable only through an SEDIT
    // whose live credit burnt out.
    chain
        .write_contract_kv_raw(&caddr.to_addr(), key.clone(), Value::U64(9), 0, 3000)
        .unwrap();

    // The test.storage-facing classification: Recoverable, value intact.
    assert_eq!(
        chain.get_contract_kv(&caddr.to_addr(), &key).unwrap(),
        ContractKvRead::Recoverable(Value::U64(9)),
        "the injected recoverable slot classifies as Recoverable"
    );

    // The vm verdict read: same classification, and `into_sload_result`
    // raises the directed `StorageNotActive` fault the contract-side read
    // faults with.
    let verdict = verdict_of(&chain, &caddr, &key);
    assert_eq!(verdict, vm::ContractKvVerdict::Recoverable(Value::U64(9)));
    let err = verdict.into_sload_result().unwrap_err();
    assert_eq!(err.0, vm::ItrErrCode::StorageNotActive, "{err}");

    // Reads (both faces) never rewrite the raw slot bytes.
    let raw = chain.state_get(&slot).unwrap().expect("slot written");
    let _ = chain.get_contract_kv(&caddr.to_addr(), &key).unwrap();
    let _ = verdict_of(&chain, &caddr, &key);
    assert_eq!(
        chain.state_get(&slot).unwrap().as_deref(),
        Some(&raw[..]),
        "reads never rewrite the slot"
    );

    // The recover credit itself decays: past its period end both credits
    // are burnt and the slot reads Absent — the Nil face a contract read
    // answers `Value::Nil` on.
    chain.advance(3000 * period, None).unwrap();
    assert_eq!(
        chain.get_contract_kv(&caddr.to_addr(), &key).unwrap(),
        ContractKvRead::Absent,
        "the burnt-out recover credit reads Absent"
    );
    assert_eq!(
        verdict_of(&chain, &caddr, &key)
            .into_sload_result()
            .unwrap(),
        Value::Nil
    );
}

///
/// credit behaves exactly like a real SNEW slot — Active while live credit
/// remains (the sload value face), Absent once it burns out — and a slot
/// carrying BOTH credits walks the SEDIT lifecycle: Active → Recoverable
/// (the directed `StorageNotActive` face) as the live credit burns out.
#[test]
fn recover_zero_follows_the_live_or_nil_law_and_the_sedit_transition() {
    let (mut chain, alice) = scenario_chain();
    let caddr = deploy(&mut chain, &alice); // height 1001
    let key = Value::Bytes(vec![0x08]);
    let period = vm::calc::SpaceCap::new(chain.height()).storage_period;

    // An all-zero injection is not "active" either: Absent outright.
    chain
        .write_contract_kv_raw(&caddr.to_addr(), key.clone(), Value::U64(1), 0, 0)
        .unwrap();
    assert_eq!(
        chain.get_contract_kv(&caddr.to_addr(), &key).unwrap(),
        ContractKvRead::Absent,
        "no credit at all reads Absent"
    );

    // recover=0, live=2 periods: the sload value face while it lasts.
    chain
        .write_contract_kv_raw(&caddr.to_addr(), key.clone(), Value::U64(5), 2, 0)
        .unwrap();
    assert_eq!(
        chain.get_contract_kv(&caddr.to_addr(), &key).unwrap(),
        ContractKvRead::Active(Value::U64(5))
    );
    assert_eq!(
        verdict_of(&chain, &caddr, &key)
            .into_sload_result()
            .unwrap(),
        Value::U64(5),
        "the sload face of a live recover=0 slot is the value"
    );

    // One block past the live credit end → Absent (burn takes the
    // remainder off the zero recover credit: nothing is left).
    chain.advance(2 * period + 1, None).unwrap();
    assert_eq!(
        chain.get_contract_kv(&caddr.to_addr(), &key).unwrap(),
        ContractKvRead::Absent,
        "the burnt-out recover=0 slot reads Absent"
    );
    assert_eq!(
        verdict_of(&chain, &caddr, &key)
            .into_sload_result()
            .unwrap(),
        Value::Nil
    );

    // live + recover: Active first ...
    chain
        .write_contract_kv_raw(&caddr.to_addr(), key.clone(), Value::U64(6), 1, 3000)
        .unwrap();
    assert_eq!(
        chain.get_contract_kv(&caddr.to_addr(), &key).unwrap(),
        ContractKvRead::Active(Value::U64(6)),
        "live credit outranks recover credit"
    );

    // ... then Recoverable exactly when the live credit burns out (the
    // recover credit is 3000× longer; one burnt period barely dents it).
    chain.advance(period + 1, None).unwrap();
    assert_eq!(
        chain.get_contract_kv(&caddr.to_addr(), &key).unwrap(),
        ContractKvRead::Recoverable(Value::U64(6)),
        "the SEDIT lifecycle: live burnt, recover remains"
    );
    let err = verdict_of(&chain, &caddr, &key)
        .into_sload_result()
        .unwrap_err();
    assert_eq!(err.0, vm::ItrErrCode::StorageNotActive, "{err}");
}

/// Fork isolation (PLAN "isolation and ordering"): each fork is a writable copy; a fork's
/// writes never reach the parent or sibling forks; the fork CONTINUES the
/// parent's height (BUILD-TEST-PLAN T2: the first fork block is the parent's
/// current height + 1 — monotonic history, no rewind); forks of the same base
/// produce identical first-step hashes.
#[test]
fn fork_isolation_and_state_continuation() {
    let (mut base, alice) = scenario_chain();
    let caddr = deploy(&mut base, &alice); // parent now at height 1001
    let root_before = base.state_root();
    let parent_height = base.height();

    let mut fork_a = base.fork();
    let a1 = fork_a.execute_signed(call_tx(&alice, &caddr, 5, false), &alice, &[]);
    a1.expect_success();
    // BUILD-TEST-PLAN T2 pin: a fork extends the parent chain — its first
    // transaction executes at the parent's current height + 1 (the rewind to
    // the state height is gone; height history stays monotonic).
    assert_eq!(
        a1.height,
        parent_height + 1,
        "fork's first step continues after the parent's current height"
    );
    assert_eq!(a1.height, 1002, "deploy at 1001 → fork block at 1002");

    // parent untouched by the fork's writes
    assert_eq!(base.state_root(), root_before);

    // a sibling fork replays identically (same timestamp origin → same hash)
    let mut fork_b = base.fork();
    let b1 = fork_b.execute_signed(call_tx(&alice, &caddr, 5, false), &alice, &[]);
    b1.expect_success();
    assert_eq!(b1.tx_hash, a1.tx_hash);
    assert_eq!(b1.writes, a1.writes);

    // multi-step state continues inside one fork, and is discarded with it
    let a2 = fork_a.execute_signed(call_tx(&alice, &caddr, 5, false), &alice, &[]);
    a2.expect_success();
    assert_eq!(
        a2.height,
        parent_height + 2,
        "steps keep advancing inside the fork"
    );
    assert_ne!(a2.tx_hash, a1.tx_hash);
    assert_eq!(base.state_root(), root_before, "base still frozen");
}

/// `parse_fitsh_literal` (--args / storage literals): integer, 0x-bytes,
/// readable address; junk is rejected.
#[test]
fn fitsh_literal_shapes() {
    assert_eq!(parse_fitsh_literal("42").unwrap(), Value::U64(42));
    assert_eq!(
        parse_fitsh_literal("340282366920938463463374607431768211455").unwrap(),
        Value::U128(u128::MAX)
    );
    assert_eq!(
        parse_fitsh_literal("0x01ff").unwrap(),
        Value::Bytes(vec![0x01, 0xff])
    );
    let addr = Address::from_readable("1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9").unwrap();
    assert_eq!(
        parse_fitsh_literal("1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9").unwrap(),
        Value::Address(addr)
    );
    assert!(parse_fitsh_literal("0xzz").is_err());
    assert!(parse_fitsh_literal("-1").is_err());
    assert!(parse_fitsh_literal("not a literal !").is_err());
}
