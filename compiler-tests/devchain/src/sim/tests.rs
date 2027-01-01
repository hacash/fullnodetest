use super::*;
use crate::{StandardTx, Transaction};
use hvm::diag::{ExitKind, TrapKind};
use hvm::rt::{Bytecode::*, ItrErrCode};
use hvm::tools::ExternalLib;
use vmwire::receipt::VmLog;

fn chain() -> SimChain {
    SimChain::new(SimProfile::for_chain(
        crate::DEV_CHAIN_ID,
        crate::devcons::mint_params(),
        crate::param_table(),
        crate::devcons::DEV_GAS_LIMITS,
        crate::test_address_policy(),
    ))
    .unwrap()
}

fn main_call(codes: Vec<u8>) -> crate::ChainAction {
    crate::ChainAction::ContractMainCall(vmwire::contract::ContractMainCall {
        marks: Default::default(),
        codeconf: Default::default(),
        codes: field::BytesW2::from(codes).unwrap(),
    })
}

fn body(sender: Address, codes: Vec<u8>) -> StandardTx {
    actions(sender, vec![main_call(codes)])
}

fn actions(sender: Address, actions: Vec<crate::ChainAction>) -> StandardTx {
    let mut builder = base::types::TxBuilder::<crate::ChainAction, crate::DevPrelude>::standard(
        3,
        sender,
        Amount::from("1:244").unwrap(),
    )
    .unwrap();
    builder.set_gas_max(99).unwrap();
    for action in actions {
        builder.push_action(action).unwrap();
    }
    let Transaction::Standard(tx) = builder.build() else {
        unreachable!()
    };
    tx
}

#[test]
fn legacy_profile_matches_original_environment() {
    let profile = SimProfile::new(
        crate::param_table(),
        crate::devcons::DEV_GAS_LIMITS,
        hvm_address::VmPolicy::bind_versions(
            chain_policy::ChainPolicy::from_bits(35, chain_policy::Signer::ReservedLow32(0))
                .unwrap(),
            1,
            5,
        )
        .unwrap(),
    );
    let env = profile.env(1, None);
    assert_eq!(env.chain_id, 0);
    assert_eq!(env.mint_params, MintParams::default());
}

#[test]
fn chain_allow_uses_injected_identity_and_rules() {
    use field::{ChainIDList, Uint4};
    use protocol::guard::ChainAllow;
    let mut mint = crate::devcons::mint_params();
    mint.each_block_target_time = 17;
    let profile = SimProfile::for_chain(
        42,
        mint,
        crate::param_table(),
        crate::devcons::DEV_GAS_LIMITS,
        crate::test_address_policy(),
    )
    .with_rules(
        |_| UpgradeFlags(u64::MAX),
        |_| ProtocolRules {
            require_chain_id: true,
            ..Default::default()
        },
    );
    assert_eq!(profile.env(1, None).mint_params, mint);
    let mut sim = SimChain::new(profile).unwrap();
    let signer = Account::create_by("alice").unwrap();
    let sender = Address::from(*signer.address());
    sim.set_balance_hac(&sender, Amount::mei(1_000_000))
        .unwrap();
    let guarded = |id| {
        let ids = ChainIDList::from(vec![Uint4::from(id)]).unwrap();
        actions(
            sender,
            vec![
                crate::ChainAction::ChainAllow(ChainAllow::new(ids)),
                main_call(vec![P0 as u8, RET as u8]),
            ],
        )
    };
    sim.execute_signed(body(sender, vec![P0 as u8, RET as u8]), &signer, &[])
        .expect_error_contains("requires a top-level ChainAllow");
    sim.execute_signed(guarded(0u32), &signer, &[])
        .expect_error_contains("but on chain 42");
    sim.execute_signed(guarded(42u32), &signer, &[])
        .expect_success();
}

#[test]
fn signed_transactions_preserve_observations_but_only_publish_success() {
    let mut chain = chain();
    let signer = Account::create_by("alice").unwrap();
    let sender = Address::from(*signer.address());
    chain
        .set_balance_hac(&sender, Amount::mei(1_000_000))
        .unwrap();
    let original = chain.state_root();
    let unsigned = chain.execute_standard(body(sender, vec![P0 as u8, RET as u8]));
    assert!(!unsigned.success);
    assert!(unsigned.exit_obs.is_none());
    assert_eq!(unsigned.failure.unwrap().stage, FailureStage::Transaction);
    assert_eq!(chain.state_root(), original);
    let code = vec![
        P0 as u8, P1 as u8, LOG1 as u8, P1 as u8, P0 as u8, REQ as u8, END as u8,
    ];
    let failure = chain.execute_signed(body(sender, code.clone()), &signer, &[]);
    failure.expect_error_contains("require failed");
    assert_eq!(failure.height, 2);
    assert_eq!(failure.failure.unwrap().stage, FailureStage::Vm);
    assert_eq!(
        failure.failure.unwrap().code,
        ItrErrCode::UserAbort.sys_code()
    );
    assert_eq!(chain.state_root(), original);
    assert!(failure.writes.is_empty());
    // A failed transaction reports VM work, but commits no fee or gas debit.
    assert!(failure.gas_buckets.compute > 0);
    assert_eq!(balance_of(&chain, &sender).hacash, Amount::mei(1_000_000));
    assert_eq!(failure.logs.len(), 1);
    assert_eq!(failure.logs[0].topic, vmwire::receipt::LOG_TOPIC);
    let log = VmLog::from_bytes(
        &failure.logs[0].data,
        crate::test_address_policy().context(),
    )
    .unwrap();
    assert_eq!(log.addr, sender);
    assert_eq!(log.data, Value::U8(1));
    let obs = failure.exit_obs.unwrap();
    assert_eq!(obs.kind, ExitKind::Fault);
    assert_eq!(obs.code, ItrErrCode::UserAbort.sys_code());
    assert!(obs.gas.unwrap().total() > 0);
    let trap = obs.trap.unwrap();
    assert_eq!(trap.kind, TrapKind::Require);
    assert_eq!(trap.pc, 5);
    assert_eq!(trap.value, Some(Value::U8(1)));
    assert_eq!(trap.code_id, sys::calculate_hash(code));
    assert_eq!(obs.chain[0].frames[0].pc, 6);
    let soft = chain.execute_signed(body(sender, vec![PTRUE as u8, RET as u8]), &signer, &[]);
    let failure = soft.failure.unwrap();
    assert_eq!(
        (failure.stage, failure.kind),
        (FailureStage::Vm, ExitKind::Fault)
    );
    let obs = soft.exit_obs.unwrap();
    assert_eq!(obs.kind, ExitKind::Revert);
    assert_eq!(obs.returned, Some(Value::Bool(true)));
    assert_eq!(chain.state_root(), original);
    let rejected = chain.execute_signed(body(sender, vec![P1 as u8, RET as u8]), &signer, &[]);
    let obs = rejected.exit_obs.unwrap();
    assert_eq!(obs.kind, ExitKind::Fault);
    assert_eq!(obs.returned, Some(Value::U8(1)));
    assert_eq!(chain.state_root(), original);
    assert!(rejected.gas_buckets.compute > 0);
    assert_eq!(balance_of(&chain, &sender).hacash, Amount::mei(1_000_000));

    let mut good = body(sender, vec![P0 as u8, RET as u8]);
    chain.stamp_and_sign(&mut good, &signer, &[]).unwrap();
    let success = chain.execute_standard(good.clone());
    success.expect_success();
    assert!(success.gas_buckets.compute > 0);
    assert!(success.exit_obs.is_none());
    assert_ne!(chain.state_root(), original);
    let after = chain.state_root();
    assert!(!chain.execute_standard(good).success);
    assert_eq!(chain.state_root(), after);
}

#[test]
fn a_block_settlement_failure_cannot_publish_an_applied_transactions_logs() {
    let mut chain = chain();
    let signer = Account::create_by("invalid-author").unwrap();
    let sender = Address::from(*signer.address());
    chain
        .set_balance_hac(&sender, Amount::mei(1_000_000))
        .unwrap();
    let original = chain.state_root();
    let code = vec![P0 as u8, P1 as u8, LOG1 as u8, END as u8];

    // The transaction succeeds. Crediting the fee to an unsupported author
    // fails only after the transaction and its VM entry have completed.
    chain.author = Address::from([0xff; Address::SIZE]);
    let receipt = chain.execute_signed(body(sender, code.clone()), &signer, &[]);
    assert_eq!(receipt.failure.unwrap().stage, FailureStage::Settlement);
    assert!(receipt.gas_buckets.compute > 0);
    assert_eq!(receipt.height, 1);
    assert!(receipt.logs.is_empty());
    assert!(receipt.writes.is_empty());
    assert!(receipt.exit_obs.is_none());
    assert_eq!(chain.state_root(), original);

    chain.author = holder(2);
    let retry = chain.execute_signed(body(sender, code), &signer, &[]);
    retry.expect_success();
    assert_eq!(retry.logs.len(), 1);
    assert_eq!(retry.height, 2);
}

#[test]
fn fatal_host_decode_keeps_prior_logs_and_discards_the_draft() {
    let mut chain = chain();
    let signer = Account::create_by("fatal-diagnostics").unwrap();
    let sender = Address::from(*signer.address());
    let target = crate::privkey_addr(b"bad-row", &crate::test_address_policy());
    chain
        .set_balance_hac(&sender, Amount::mei(1_000_000))
        .unwrap();
    chain.set_balance_sat(&sender, 123).unwrap();
    chain
        .env_write_block(|draft| {
            draft.set(&base::corestate::balance_key(&target), vec![]);
            Ok(())
        })
        .unwrap();
    let original = chain.state_root();
    let mut code = vec![P0 as u8, P1 as u8, LOG1 as u8, PBUF as u8, 29];
    code.extend_from_slice(target.as_ref());
    code.extend(1u64.to_be_bytes());
    code.extend([ACTION as u8, 10, END as u8]);
    let receipt = chain.execute_signed(body(sender, code), &signer, &[]);
    let failure = receipt.failure.unwrap();
    assert_eq!(failure.stage, FailureStage::Host);
    assert_eq!(failure.kind, ExitKind::Abort);
    assert_eq!(failure.code, ItrErrCode::StateDecodeFailed.sys_code());
    assert_eq!(failure.class, Some(sys::codes::STATE_DECODE_FAILED));
    let host_error = receipt.exit_obs.unwrap().host.unwrap();
    assert_eq!(host_error.kind, 10);
    assert_eq!(host_error.code, failure.code);
    assert_eq!(chain.state_root(), original);
    assert!(receipt.writes.is_empty());
    assert_eq!(receipt.logs.len(), 1);
    assert_eq!(receipt.logs[0].topic, vmwire::receipt::LOG_TOPIC);
    assert_eq!(
        VmLog::from_bytes(
            &receipt.logs[0].data,
            crate::test_address_policy().context()
        )
        .unwrap()
        .data,
        Value::U8(1)
    );
}

#[test]
fn snapshots_outlive_height_advances_and_rejected_fixture_writes() {
    let mut chain = chain();
    let addr = crate::privkey_addr(b"alice", &crate::test_address_policy());
    chain.set_balance_hac(&addr, Amount::mei(10)).unwrap();
    let frozen = chain.read_view();
    let mut fork = chain.fork();
    let receipts = fork.advance(130, Some(addr)).unwrap();
    assert_eq!(receipts.len(), 130);
    assert_eq!(receipts.last().unwrap().height, 130);
    assert_eq!(fork.next_timestamp(), SIM_TIMESTAMP_ORIGIN);
    assert_eq!(chain.height(), 0);
    assert_eq!(
        fork.balance(&addr).unwrap().unwrap().hacash,
        Amount::mei(13010)
    );
    assert_eq!(
        chain.balance(&addr).unwrap().unwrap().hacash,
        Amount::mei(10)
    );
    assert_eq!(
        CoreStateRead::wrap(frozen.as_ref()).balance(&addr).unwrap(),
        chain.balance(&addr).unwrap()
    );
    let root = fork.state_root();
    let invalid = SimStateSetup {
        height: 5,
        balances: vec![(
            addr,
            SimBalanceSetup {
                hac: Some(Amount::mei(7)),
                ..Default::default()
            },
        )],
        storage: vec![(addr, vec![(Value::Nil, Value::Nil)])],
        ..Default::default()
    };
    assert!(fork.apply_state_setup(&invalid).is_err());
    assert_eq!(fork.height(), 130);
    assert_eq!(fork.state_root(), root);
}

#[derive(Default)]
struct Host(Vec<LogEntry>);
impl ExternalLib for Host {
    fn claims(&self, lib: u8) -> bool {
        matches!(lib, 254 | 255)
    }
    fn height(&self) -> u64 {
        40
    }
    fn emit_log(&mut self, topic: &str, data: &[u8]) {
        self.0.push(LogEntry {
            topic: topic.to_owned(),
            data: data.to_vec(),
        });
    }
    fn external_call(
        &mut self,
        lib: u8,
        selector: [u8; 4],
        effect: u8,
        param: Value,
    ) -> Ret<Value> {
        assert_eq!((selector, effect, param), ([1, 2, 3, 4], 2, Value::Nil));
        Ok(Value::U8(lib))
    }
}

#[test]
fn sandbox_libraries_do_not_leak_into_signed_transactions() {
    let mut chain = chain();
    let signer = Account::create_by("sandbox-libs").unwrap();
    let sender = Address::from(*signer.address());
    chain.set_balance_hac(&sender, Amount::mei(100)).unwrap();
    let original = chain.state_root();
    for lib in [254, 255] {
        let codes = vec![PNIL as u8, CALLUSEPURE as u8, lib, 1, 2, 3, 4, RET as u8];
        let (value, _) =
            chain
                .sandbox()
                .run_root(codes.clone().into(), vec![], 1000, &mut Host::default());
        assert_eq!(value.unwrap(), Value::U8(lib));

        let receipt = chain.execute_signed(body(sender, codes), &signer, &[]);
        let failure = receipt.failure.unwrap();
        assert_eq!(failure.stage, FailureStage::Vm);
        assert_eq!(failure.code, ItrErrCode::CallLibIdxOverflow.sys_code());
        assert_eq!(chain.state_root(), original);
    }
}

#[test]
fn sandbox_trap_is_not_visible_when_the_step_exhausts_the_budget() {
    let sandbox = chain().sandbox();
    let mut host = Host::default();
    let codes: Arc<[u8]> = Arc::from([ABT as u8]);
    let (failed, obs) = sandbox.run_root(codes.clone(), vec![], 1000, &mut host);
    assert!(failed.is_err());
    assert_eq!(obs.unwrap().trap.unwrap().kind, TrapKind::Abort);
    let (failed, obs) = sandbox.run_root(codes, vec![], 0, &mut host);
    assert!(
        failed
            .unwrap_err()
            .msg
            .contains("sandbox budget exhausted (guard: 0)")
    );
    assert!(obs.unwrap().trap.is_none());
    let (value, obs) = sandbox.run_root(Arc::from([P1 as u8, RET as u8]), vec![], 1000, &mut host);
    assert_eq!(value.unwrap(), Value::U8(1));
    assert!(obs.is_none());
}

#[test]
fn sandbox_deadline_applies_to_both_local_entry_points_only_within_scope() {
    let chain = chain();
    let sandbox = chain.sandbox();
    let mut host = Host::default();
    let code: Arc<[u8]> = Arc::from([P1 as u8, RET as u8]);
    let target = crate::contract_addr(b"deadline", &crate::test_address_policy()).unwrap();
    let expected = ItrErrCode::ExecutionDeadline.sys_code();
    hvm::machine::with_sandbox_deadline(std::time::Instant::now(), || {
        let (failed, obs) = sandbox.run_root(code.clone(), vec![], 1_000, &mut host);
        assert_eq!(failed.unwrap_err().code, expected);
        assert_eq!(obs.unwrap().code, expected);
        assert_eq!(
            chain.run_view(code.clone(), target).unwrap_err().code,
            expected
        );
    });
    let (result, obs) = sandbox.run_root(code.clone(), vec![], 1_000, &mut host);
    assert_eq!(result.unwrap(), Value::U8(1));
    assert!(obs.is_none());
    assert_eq!(chain.run_view(code, target).unwrap(), Value::U8(1));
}

use base::corestate::{BLACKHOLE_ADDR, DIAMOND_STATUS_NORMAL};
use field::{BlockHeight, DiamondName, DiamondNumber, DiamondSmelt, DiamondSto, Fold64, Inscripts};

fn holder(seed: u8) -> Address {
    let mut bytes = [0u8; Address::SIZE];
    bytes[0] = 0u8;
    bytes[1] = seed;
    Address::from(bytes)
}

fn dia(text: &str) -> DiamondName {
    DiamondName::from_readable(text.as_bytes()).unwrap()
}

fn readable(n: &DiamondName) -> String {
    String::from_utf8_lossy(n.as_ref()).into_owned()
}

fn balance_of(chain: &SimChain, addr: &Address) -> field::Balance {
    chain.balance(addr).unwrap().unwrap_or_default()
}

fn owned_names(chain: &SimChain, addr: &Address) -> Vec<String> {
    let view = chain.read_view();
    CoreStateRead::wrap(view.as_ref())
        .diamond_owned(addr)
        .unwrap()
        .map(|form| {
            form.names
                .as_ref()
                .chunks_exact(DiamondName::SIZE)
                .map(|chunk| readable(&DiamondName::from(chunk.try_into().unwrap())))
                .collect()
        })
        .unwrap_or_default()
}

fn sto_of(chain: &SimChain, text: &str) -> Option<DiamondSto> {
    let view = chain.read_view();
    CoreStateRead::wrap(view.as_ref())
        .diamond(&dia(text))
        .unwrap()
}

fn smelt_of(chain: &SimChain, text: &str) -> Option<DiamondSmelt> {
    let view = chain.read_view();
    CoreStateRead::wrap(view.as_ref())
        .diamond_smelt(&dia(text))
        .unwrap()
}

fn seed_diamond_history(chain: &mut SimChain, owner: &Address, text: &str) {
    chain
        .env_write_block(|draft| {
            let mut state = CoreState::wrap(draft);
            state.diamond_set(
                &dia(text),
                &DiamondSto {
                    status: DIAMOND_STATUS_NORMAL,
                    address: *owner,
                    prev_engraved_height: BlockHeight::from(7u64),
                    inscripts: Inscripts::default(),
                },
            );
            state.diamond_smelt_set(
                &dia(text),
                &DiamondSmelt {
                    diamond: dia(text),
                    number: DiamondNumber::from(777u32),
                    born_height: BlockHeight::from(7u64),
                    born_hash: Hash::from([9u8; 32]),
                    prev_hash: Hash::default(),
                    miner_address: *owner,
                    bid_fee: Amount::mei(1),
                    nonce: field::Fixed8::from([1u8; 8]),
                    average_bid_burn: field::Uint2::from(10u16),
                    life_gene: Hash::from([8u8; 32]),
                },
            );
            Ok(())
        })
        .unwrap();
}

#[test]
fn set_assets_upserts_per_serial() {
    let mut chain = chain();
    let a = holder(0x11);
    chain.set_balance_assets(&a, &[(11, 10)]).unwrap();
    chain.set_balance_assets(&a, &[(12, 20)]).unwrap();
    let bal = balance_of(&chain, &a);
    assert_eq!(
        bal.asset(Fold64::from(11).unwrap()).unwrap().amount,
        Fold64::from(10).unwrap(),
        "serial 11 must survive the serial-12 write"
    );
    assert_eq!(
        bal.asset(Fold64::from(12).unwrap()).unwrap().amount,
        Fold64::from(20).unwrap()
    );
}

#[test]
fn set_assets_zero_removes_and_keeps_others() {
    let mut chain = chain();
    let a = holder(0x12);
    chain.set_balance_hac(&a, Amount::mei(5)).unwrap();
    chain.set_balance_assets(&a, &[(11, 10), (12, 20)]).unwrap();
    chain.set_balance_assets(&a, &[(11, 0)]).unwrap();
    let bal = balance_of(&chain, &a);
    assert!(
        bal.asset(Fold64::from(11).unwrap()).is_none(),
        "zero write must remove the serial"
    );
    assert_eq!(
        bal.asset(Fold64::from(12).unwrap()).unwrap().amount,
        Fold64::from(20).unwrap()
    );
    assert_eq!(bal.hacash, Amount::mei(5), "asset writes keep hac");
}

#[test]
fn set_assets_are_per_address() {
    let mut chain = chain();
    let a = holder(0x13);
    let b = holder(0x14);
    chain.set_balance_assets(&a, &[(11, 10)]).unwrap();
    chain.set_balance_assets(&b, &[(11, 99)]).unwrap();
    assert_eq!(
        balance_of(&chain, &a)
            .asset(Fold64::from(11).unwrap())
            .unwrap()
            .amount,
        Fold64::from(10).unwrap()
    );
    assert_eq!(
        balance_of(&chain, &b)
            .asset(Fold64::from(11).unwrap())
            .unwrap()
            .amount,
        Fold64::from(99).unwrap()
    );
}

#[test]
fn state_json_assets_and_setter_agree() {
    let setup = SimStateSetup {
        balances: vec![(
            holder(0x15),
            SimBalanceSetup {
                diamonds: Vec::new(),
                assets: vec![(11, 10), (12, 20)],
                hac: Some(Amount::mei(1)),
                sat: None,
            },
        )],
        ..Default::default()
    };
    let mut via_setup = chain();
    via_setup.apply_state_setup(&setup).unwrap();

    let mut via_setter = chain();
    let a = holder(0x15);
    via_setter.set_balance_hac(&a, Amount::mei(1)).unwrap();
    via_setter
        .set_balance_assets(&a, &[(11, 10), (12, 20)])
        .unwrap();

    let key = base::corestate::balance_key(&a);
    assert_eq!(
        via_setup.state_get(&key).unwrap(),
        via_setter.state_get(&key).unwrap(),
        "state.json balance bytes must equal the setter-produced balance"
    );
}

#[test]
fn set_diamonds_replaces_prior_holdings() {
    let mut chain = chain();
    let a = holder(0x21);
    chain
        .set_balance_diamonds(&a, &["WTYUIA", "MEKBSZ"])
        .unwrap();
    chain.set_balance_diamonds(&a, &["HAVXSN"]).unwrap();
    assert_eq!(owned_names(&chain, &a), vec!["HAVXSN".to_string()]);
    let bal = balance_of(&chain, &a);
    let count = bal.diamond.uint();
    assert_eq!(
        count as usize,
        owned_names(&chain, &a).len(),
        "balance.diamond must equal the owned form length"
    );
}

#[test]
fn set_diamonds_releases_removed_names() {
    let mut chain = chain();
    let a = holder(0x22);
    chain
        .set_balance_diamonds(&a, &["WTYUIA", "MEKBSZ"])
        .unwrap();
    chain.set_balance_diamonds(&a, &["HAVXSN"]).unwrap();
    let wtyuia = sto_of(&chain, "WTYUIA").expect("released diamond keeps its record");
    assert_ne!(
        wtyuia.address, a,
        "the removed diamond must not still point at the old holder"
    );
    assert_eq!(wtyuia.address, BLACKHOLE_ADDR);
    assert_eq!(sto_of(&chain, "HAVXSN").unwrap().address, a);
}

#[test]
fn set_diamonds_preserve_history_and_smelt() {
    let mut chain = chain();
    let a = holder(0x23);
    let b = holder(0x24);
    seed_diamond_history(&mut chain, &b, "WTYUIA");
    let smelt_before = smelt_of(&chain, "WTYUIA").unwrap();

    chain.set_balance_diamonds(&a, &["WTYUIA"]).unwrap();
    let sto = sto_of(&chain, "WTYUIA").unwrap();
    assert_eq!(sto.address, a, "assignment must move ownership");
    assert_eq!(
        sto.prev_engraved_height,
        BlockHeight::from(7u64),
        "engraving history must survive the assignment"
    );
    assert_eq!(
        smelt_of(&chain, "WTYUIA"),
        Some(smelt_before.clone()),
        "the smelt record must be untouched"
    );

    chain.set_balance_diamonds(&a, &["MEKBSZ"]).unwrap();
    let sto = sto_of(&chain, "WTYUIA").unwrap();
    assert_eq!(sto.address, BLACKHOLE_ADDR);
    assert_eq!(sto.prev_engraved_height, BlockHeight::from(7u64));
    assert_eq!(smelt_of(&chain, "WTYUIA"), Some(smelt_before));
}

#[test]
fn set_diamonds_keeps_rest_of_balance_and_count() {
    let mut chain = chain();
    let a = holder(0x25);
    chain.set_balance_hac(&a, Amount::mei(3)).unwrap();
    chain.set_balance_sat(&a, 77).unwrap();
    chain.set_balance_assets(&a, &[(11, 10)]).unwrap();
    chain
        .set_balance_diamonds(&a, &["WTYUIA", "MEKBSZ"])
        .unwrap();
    chain.set_balance_diamonds(&a, &["HAVXSN"]).unwrap();
    let bal = balance_of(&chain, &a);
    assert_eq!(bal.hacash, Amount::mei(3));
    assert_eq!(bal.satoshi.to_satoshi().uint(), 77);
    assert_eq!(
        bal.asset(Fold64::from(11).unwrap()).unwrap().amount,
        Fold64::from(10).unwrap()
    );
    let count = bal.diamond.uint();
    assert_eq!(count, 1, "count must follow the replacement form");
    assert_eq!(owned_names(&chain, &a).len(), 1);
}

#[test]
fn set_diamonds_empty_releases_all() {
    let mut chain = chain();
    let a = holder(0x26);
    chain.set_balance_diamonds(&a, &["WTYUIA"]).unwrap();
    chain.set_balance_diamonds(&a, &[]).unwrap();
    assert!(
        owned_names(&chain, &a).is_empty(),
        "owned record must be gone"
    );
    let view = chain.read_view();
    assert!(
        CoreStateRead::wrap(view.as_ref())
            .diamond_owned(&a)
            .unwrap()
            .is_none(),
        "the owned form record itself must be deleted"
    );
    assert_eq!(balance_of(&chain, &a).diamond.uint(), 0);
    assert_eq!(sto_of(&chain, "WTYUIA").unwrap().address, BLACKHOLE_ADDR);
}

#[test]
fn state_json_diamonds_and_setter_agree() {
    let a = holder(0x27);
    let setup = SimStateSetup {
        balances: vec![(
            a,
            SimBalanceSetup {
                diamonds: vec!["WTYUIA".to_string(), "MEKBSZ".to_string()],
                assets: Vec::new(),
                hac: Some(Amount::mei(2)),
                sat: None,
            },
        )],
        ..Default::default()
    };
    let mut chain = chain();
    chain.apply_state_setup(&setup).unwrap();
    chain.set_balance_diamonds(&a, &["HAVXSN"]).unwrap();

    let mut ref_chain = self::chain();
    ref_chain.set_balance_hac(&a, Amount::mei(2)).unwrap();
    ref_chain
        .set_balance_diamonds(&a, &["WTYUIA", "MEKBSZ"])
        .unwrap();
    ref_chain.set_balance_diamonds(&a, &["HAVXSN"]).unwrap();

    let bal_key = base::corestate::balance_key(&a);
    let owned_key = base::corestate::diamond_owned_key(&a);
    assert_eq!(
        chain.state_get(&bal_key).unwrap(),
        ref_chain.state_get(&bal_key).unwrap(),
        "balance bytes must agree across the two paths"
    );
    assert_eq!(
        chain.state_get(&owned_key).unwrap(),
        ref_chain.state_get(&owned_key).unwrap(),
        "owned-form bytes must agree across the two paths"
    );
}

#[test]
fn caught_ast_revert_charges_the_successful_transaction() {
    let signer = Account::create_by("ast-gas").unwrap();
    let sender = Address::from(*signer.address());
    let run = |op| {
        let mut chain = chain();
        chain
            .set_balance_hac(&sender, Amount::mei(1_000_000))
            .unwrap();
        // Keep the byte length, fee, result and selected action identical.
        // Only the work done by the reverting child changes.
        let mut code = [P2 as u8, P2 as u8, op, POP as u8].repeat(32);
        code.extend([PTRUE as u8, RET as u8]);
        let children = vec![main_call(code), main_call(vec![P0 as u8, RET as u8])];
        let select =
            crate::ChainAction::AstSelect(crate::actions::AstSelect::new(1, 1, children).unwrap());
        let receipt = chain.execute_signed(actions(sender, vec![select]), &signer, &[]);
        receipt.expect_success();
        (
            receipt.gas_buckets.compute,
            balance_of(&chain, &sender).hacash,
        )
    };
    let (light_gas, light_balance) = run(ADD as u8);
    let (heavy_gas, heavy_balance) = run(MUL as u8);
    assert!(heavy_gas > light_gas);
    assert!(heavy_balance < light_balance);
}

#[test]
fn caught_ast_reverts_cannot_supply_another_actions_diagnostic() {
    let mut chain = chain();
    let signer = Account::create_by("rollback-diagnostics").unwrap();
    let sender = Address::from(*signer.address());
    chain
        .set_balance_hac(&sender, Amount::mei(1_000_000))
        .unwrap();
    let child = || main_call(vec![P1 as u8, P2 as u8, LOG1 as u8, PTRUE as u8, RET as u8]);
    let select = |actions| {
        crate::ChainAction::AstSelect(crate::actions::AstSelect::new(1, 1, actions).unwrap())
    };
    // Integer 1 faults before the fallback, unlike Bool(true).
    let plan = select(vec![
        main_call(vec![P1 as u8, RET as u8]),
        main_call(vec![END as u8]),
    ]);
    let result = chain.execute_signed(actions(sender, vec![plan]), &signer, &[]);
    assert!(!result.success);
    let obs = result.exit_obs.unwrap();
    assert_eq!(obs.kind, ExitKind::Fault);
    assert_eq!(obs.returned, Some(Value::U8(1)));
    for warm in [false, true] {
        let mut prefix = vec![];
        if warm {
            prefix.push(main_call(vec![END as u8]));
        }
        let mut plan = prefix.clone();
        plan.push(select(vec![child()]));
        let result = chain.execute_signed(actions(sender, plan), &signer, &[]);
        let failure = result.failure.unwrap();
        assert_eq!(
            (failure.stage, failure.kind, failure.code),
            (FailureStage::Transaction, ExitKind::Fault, 0)
        );
        assert!(result.exit_obs.is_none());
        assert!(result.logs.is_empty());
        for (code, expected) in [
            (
                vec![PU16 as u8, 1, 0, CU8 as u8, RET as u8],
                ItrErrCode::CastFail,
            ),
            (
                vec![P1 as u8, P0 as u8, DIV as u8, RET as u8],
                ItrErrCode::Arithmetic,
            ),
        ] {
            let mut plan = prefix.clone();
            plan.push(select(vec![child(), main_call(code.clone())]));
            let result = chain.execute_signed(actions(sender, plan), &signer, &[]);
            let failure = result.failure.unwrap();
            assert_eq!(
                (failure.stage, failure.kind, failure.code),
                (FailureStage::Vm, ExitKind::Fault, expected.sys_code())
            );
            let obs = result.exit_obs.unwrap();
            assert_eq!(obs.code, expected.sys_code());
            assert_eq!(obs.chain.len(), 1);
            assert_eq!(obs.chain[0].code, expected.sys_code());
            assert_eq!(obs.chain[0].frames[0].code_id, sys::calculate_hash(code));
            assert!(obs.trap.is_none() && obs.host.is_none() && obs.returned.is_none());
            assert!(result.logs.is_empty());
        }
    }
}

#[test]
fn host_diagnostic_preserves_action_kind_and_decode_class() {
    let mut chain = chain();
    let signer = Account::create_by("host-diagnostics").unwrap();
    let sender = Address::from(*signer.address());
    chain
        .set_balance_hac(&sender, Amount::mei(1_000_000))
        .unwrap();
    // TransferSatTo requires a full u64 amount after the address.
    let target = crate::privkey_addr(b"recipient", &crate::test_address_policy());
    let mut code = vec![PBUF as u8, 22];
    code.extend_from_slice(target.as_ref());
    code.extend([5, ACTION as u8, 10, END as u8]);
    let result = chain.execute_signed(body(sender, code), &signer, &[]);
    let failure = result.failure.unwrap();
    assert_eq!(
        (failure.stage, failure.kind, failure.code),
        (
            FailureStage::Host,
            ExitKind::Fault,
            ItrErrCode::ActCallError.sys_code()
        )
    );
    let obs = result.exit_obs.unwrap();
    assert_eq!(obs.code, ItrErrCode::ActCallError.sys_code());
    let host = obs.host.unwrap();
    assert_eq!(host.kind, 10);
    assert_eq!(host.class, Some(sys::codes::INVALID_FORMAT));
    assert_eq!(host.origin, sys::origin::INVALID_FORMAT);
    assert!(!host.revert);
}

#[test]
fn settlement_replacing_a_host_revert_drops_the_superseded_action() {
    let signer = Account::create_by("host-settlement").unwrap();
    let sender = Address::from(*signer.address());
    let target = crate::privkey_addr(b"recipient", &crate::test_address_policy());
    let mut code = vec![PBUF as u8, 29];
    code.extend_from_slice(target.as_ref());
    code.extend(1u64.to_be_bytes());
    code.extend([ACTION as u8, 10, END as u8]);
    for compute in [1_000, 70] {
        let mut params = crate::param_table();
        let mut rules = (*params
            .get_shared::<protocol::params::ProtocolParams>()
            .unwrap())
        .clone();
        rules.gas_budget_lookup[72] = compute;
        params.put_replace(rules);
        let mut chain = SimChain::new(SimProfile::for_chain(
            crate::DEV_CHAIN_ID,
            crate::devcons::mint_params(),
            params,
            [72, 56, 99],
            crate::test_address_policy(),
        ))
        .unwrap();
        chain
            .set_balance_hac(&sender, Amount::mei(1_000_000))
            .unwrap();
        let original = chain.state_root();
        let receipt = chain.execute_signed(body(sender, code.clone()), &signer, &[]);
        let failure = receipt.failure.unwrap();
        let obs = receipt.exit_obs.unwrap();
        assert_eq!(failure.code, obs.code);
        assert_eq!(chain.state_root(), original);
        if compute == 70 {
            // The action fits but the entry base cannot be settled.
            assert_eq!(failure.stage, FailureStage::Vm);
            assert_eq!(failure.code, ItrErrCode::OutOfGas.sys_code());
            assert!(obs.host.is_none());
            assert!(obs.gas.is_none());
        } else {
            assert_eq!(failure.stage, FailureStage::Host);
            assert_eq!(failure.code, ItrErrCode::ActCallRevert.sys_code());
            let host = obs.host.unwrap();
            assert_eq!(host.kind, 10);
            assert!(host.revert);
            assert!(obs.gas.is_some());
        }
    }
}

#[test]
fn streamed_advance_matches_individual_receipts_across_reward_changes() {
    let mut params = crate::param_table();
    params.put_replace(protocol::params::RewardTable {
        steps: vec![(32, 4), (10, 3), (0, 1)],
    });
    let mut detailed = SimChain::new(SimProfile::for_chain(
        crate::DEV_CHAIN_ID,
        crate::devcons::mint_params(),
        params,
        [72, 56, 99],
        crate::test_address_policy(),
    ))
    .unwrap();
    let mut streamed = detailed.fork();
    let addr = crate::privkey_addr(b"miner", &crate::test_address_policy());
    let receipts = detailed.advance(130, Some(addr)).unwrap();
    let net = streamed.advance_net(130, Some(addr)).unwrap();
    assert_eq!(streamed.disk_entries(), detailed.disk_entries());
    assert_eq!(streamed.height(), 130);
    assert_eq!(net.len(), 1);
    assert_eq!(net[0].before, receipts.first().unwrap().writes[0].before);
    assert_eq!(net[0].value, receipts.last().unwrap().writes[0].value);
    assert_ne!(receipts[8].tx_id, receipts[9].tx_id);
    assert_eq!(
        streamed.balance(&addr).unwrap().unwrap().hacash,
        Amount::mei(9 + 22 * 3 + 99 * 4)
    );
}

#[test]
fn two_chains_can_swap_roles_and_execute_signed_calls() {
    let chain = |a, c| {
        SimChain::new(SimProfile::new(
            crate::param_table(),
            crate::devcons::DEV_GAS_LIMITS,
            hvm_address::VmPolicy::bind_versions(
                chain_policy::ChainPolicy::from_bits(0x380, chain_policy::Signer::ReservedLow32(a))
                    .unwrap(),
                c,
                9,
            )
            .unwrap(),
        ))
        .unwrap()
    };
    let (mut a, mut b) = (chain(7, 8), chain(8, 7));
    let signer = Account::create_by("custom-roles").unwrap();
    let run = |sim: &mut SimChain, account, contract| {
        let sender = sim.register_account("alice", "custom-roles").unwrap();
        assert_eq!(sender.version(), account);
        assert_eq!(
            sim.peek_deploy_address(&sender)
                .unwrap()
                .to_addr()
                .version(),
            contract
        );
        sim.set_balance_hac(&sender, Amount::mei(1_000_000))
            .unwrap();
        sim.execute_signed(body(sender, vec![P0 as u8, RET as u8]), &signer, &[])
            .expect_success();
    };
    run(&mut a, 7, 8);
    run(&mut b, 8, 7);
    run(&mut a, 7, 8);
}
