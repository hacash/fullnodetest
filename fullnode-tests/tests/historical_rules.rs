//! Signed, strict Mainnet-rule execution on independent in-memory snapshots.
//! Heights select rules only. These are detached execution fixtures, not mined
//! mainnet blocks. No trusted import, publication or network access is used.
use base::{
    corestate::{asset_key, balance_key, CoreStateRead, HacReconciliation},
    types::{BlockBuilder, BlockHeader, Transaction, TxBuilder, TxRef},
};
use engine::{
    memstore::MemStorage,
    state::{ParentBind, StateSnapshot},
    BlockHasher, Engine, TrialOutcome,
};
use field::{
    AddrHac, AddrOrPtr, Address, Amount, AssetSmelt, Balance, BytesW1, BytesW2, ChannelId, Encode,
    Fold64, Hash, Uint1,
};
use mainnet::{CoinbaseTx, Mainnet, MainnetAction as Action};
use protocol::{
    mainnet::{
        asset::AssetCreate,
        channel::{ChannelClose, ChannelOpen},
        state::{channel_key, MintStateRead},
    },
    tex::{TexCell, TexCellExecute, TexCellRepeat},
    transfer::TransferHacTo,
};
use std::sync::Arc;
use sys::Account;
use vmwire::{
    contract::ContractMainCall,
    rt::{Bytecode::*, CodeConf, CodeType},
};

type Snapshot = Arc<dyn StateSnapshot>;
const NOW: u64 = 1_700_000_000;

fn address(a: &Account) -> Address {
    Address::from(*a.address())
}

fn reader(state: &Snapshot) -> engine::overlay::SnapshotReader {
    engine::overlay::SnapshotReader::new(state.clone(), mainnet::params::address_policy().context())
}
fn hac(state: &Snapshot, who: Address) -> Amount {
    CoreStateRead::wrap(&reader(state))
        .balance_hac(&who)
        .unwrap()
}

fn send(to: Address, mei: u64) -> Action {
    Action::TransferHacTo(TransferHacTo::new(AddrOrPtr::Addr(to), Amount::mei(mei)))
}

// Independent schedule, including the tail after the finite reward table.
fn reward(height: u64) -> u64 {
    match height / 100_000 {
        0..=1 => 1,
        2 => 2,
        3 => 3,
        4 => 5,
        5..=15 => 8,
        16..=25 => 5,
        26..=35 => 3,
        36..=45 => 2,
        _ => 1,
    }
}

/// Fork only the local state used to evaluate the next block at a chosen height.
/// Skipped heights produce no rewards, history, receipts or block hooks. This
/// helper belongs exclusively to this detached fixture and cannot publish a tip.
fn detached_parent(state: &Snapshot, next_height: u64) -> sys::Ret<Snapshot> {
    // The header carries a five-byte height. Also reject rewinding a live snapshot.
    if next_height <= state.bind().height || next_height > field::BlockHeight::MAX {
        return Err(sys::err("invalid detached evaluation height"));
    }
    let height = next_height - 1;
    if height == state.bind().height {
        return Ok(state.clone());
    }

    // The engine's child snapshot ID includes the block hash and delta. Distinguish
    // empty forks at different heights even when they share the same base.
    let mut marker = [0u8; 32];
    marker[..8].copy_from_slice(b"detached");
    marker[24..].copy_from_slice(&height.to_be_bytes());
    let mut fork = state.fork();
    fork.stamp_producing_bind(ParentBind {
        height,
        block_hash: Hash::from(marker),
    });
    Ok(fork.freeze()?.0)
}

struct Fixture {
    engine: Arc<Engine<Mainnet>>,
    payer: Account,
    receiver: Account,
    miner: Address,
}

impl Fixture {
    fn new() -> Self {
        Self {
            engine: Engine::open(Mainnet, MemStorage::new()).unwrap(),
            payer: Account::create_by_password("rule payer").unwrap(),
            receiver: Account::create_by_password("rule receiver").unwrap(),
            miner: address(&Account::create_by_password("rule miner").unwrap()),
        }
    }

    fn seed(&self, height: u64) -> Snapshot {
        let mut seed = self.engine.durable_snapshot().fork();
        seed.set(
            &balance_key(&address(&self.payer)),
            Balance::hac(Amount::mei(100)).encode(),
        );
        seed.stamp_producing_bind(ParentBind {
            height: height - 1,
            block_hash: Hash::default(),
        });
        seed.freeze().unwrap().0
    }

    fn signed(&self, kind: u8, actions: Vec<Action>, both: bool, timestamp: u64) -> mainnet::TxRef {
        let policy = mainnet::params::address_policy();
        let mut tx =
            TxBuilder::standard_by(kind, address(&self.payer), Amount::mei(1), timestamp).unwrap();
        if kind == 3 {
            tx.set_gas_max(64).unwrap();
        }
        for action in actions {
            tx.push_action(action).unwrap();
        }
        tx.fill_sign_account(&self.payer, &policy).unwrap();
        if both {
            tx.fill_sign_account(&self.receiver, &policy).unwrap();
        }
        tx.finalize(policy.context()).unwrap()
    }

    fn tx(&self, kind: u8, actions: Vec<Action>) -> mainnet::TxRef {
        self.signed(kind, actions, false, NOW - 1)
    }

    fn block(&self, parent: &Snapshot, tx: &mainnet::TxRef, mei: u64) -> mainnet::BlockRef {
        self.candidate(parent.bind(), Some(tx), mei)
    }

    fn candidate(
        &self,
        parent: ParentBind,
        tx: Option<&mainnet::TxRef>,
        mei: u64,
    ) -> mainnet::BlockRef {
        let policy = mainnet::params::address_policy();
        let mut block = BlockBuilder::new(BlockHeader {
            height: parent.height + 1,
            prev_hash: parent.block_hash,
            timestamp: field::Timestamp::from(NOW),
            ..Default::default()
        });
        block
            .push_transaction(
                TxRef::from_transaction(
                    Transaction::Prelude(CoinbaseTx {
                        address: self.miner,
                        reward: Amount::mei(mei),
                        ..Default::default()
                    }),
                    policy.context(),
                )
                .unwrap(),
            )
            .unwrap();
        if let Some(tx) = tx {
            block.push_transaction(tx.clone()).unwrap();
        }
        block.update_mrklroot();
        let block = block
            .finalize(mainnet::X16rs::HASH, policy.context())
            .unwrap();
        self.engine.decode_block(block.bytes()).unwrap()
    }

    // Check both the pending transaction path and strict block execution on
    // the same parent and wire transaction. Check the transaction index as
    // well as the business state tested by each caller.
    fn check(&self, parent: &Snapshot, tx: &mainnet::TxRef, rejection: Option<&str>) -> Snapshot {
        let height = parent.bind().height + 1;
        let indexed = |state: &Snapshot| {
            CoreStateRead::wrap(&reader(state))
                .tx_exist(&tx.id())
                .unwrap()
                .map(|h| h.uint())
        };
        assert_eq!(indexed(parent), None);
        let mut trial = self
            .engine
            .begin_trial(parent.clone(), Some(self.miner), NOW)
            .unwrap();
        match (trial.try_tx(tx).unwrap(), rejection) {
            (TrialOutcome::Applied(_), None) => (),
            (TrialOutcome::Rejected(e), Some(reason)) => assert!(
                e.msg.contains(reason),
                "trial at {height}: {e:?}, expected {reason}"
            ),
            (TrialOutcome::Applied(_), Some(reason)) => {
                panic!("trial at {height} accepted, expected {reason}")
            }
            (TrialOutcome::Rejected(e), None) => panic!("trial at {height} rejected: {e:?}"),
        }
        if rejection.is_some() {
            // Inspect the rejected draft itself before discarding it. Reading
            // the unchanged parent alone cannot detect failed rollback.
            trial
                .with_draft(tx, 64, None, |ctx, _, _| {
                    let view = ctx.layer();
                    for key in [
                        balance_key(&address(&self.payer)).to_vec(),
                        balance_key(&address(&self.receiver)).to_vec(),
                        HacReconciliation::KEY.to_vec(),
                        MintStateRead::TOTAL_KEY.to_vec(),
                        asset_key(&Fold64::from(1025)?),
                        channel_key(&ChannelId::from([9; 16])).to_vec(),
                    ] {
                        assert_eq!(
                            view.get(&key)?,
                            parent.get(&key)?,
                            "retained write to {key:?}"
                        );
                    }
                    assert_eq!(CoreStateRead::wrap(view).tx_exist(&tx.id())?, None);
                    Ok(())
                })
                .unwrap();
        }
        let block = self.block(parent, tx, reward(height));
        let executed = self
            .engine
            .execute_block(parent.clone(), &block, &self.engine.cap_strict());
        assert_eq!(indexed(parent), None);
        match (executed, rejection) {
            (Ok(out), None) => {
                assert_eq!(indexed(&out.snapshot), Some(height));
                out.snapshot
            }
            (Err(e), Some(reason)) => {
                assert!(
                    e.msg.contains(reason),
                    "block at {height}: {e:?}, expected {reason}"
                );
                parent.clone()
            }
            (Ok(_), Some(reason)) => panic!("block at {height} accepted, expected {reason}"),
            (Err(e), None) => panic!("block at {height} rejected: {e:?}"),
        }
    }
}

#[test]
fn signed_type_one_cutoff_and_type_two_control() {
    let f = Fixture::new();
    let receiver = address(&f.receiver);
    for ty in [1, 2] {
        let tx = f.tx(ty, vec![send(receiver, 7)]);
        for h in [33_033, 33_034] {
            let rejection = (ty == 1 && h == 33_034)
                .then_some("Type 1 transactions have been deprecated after height 33,033");
            let out = f.check(&f.seed(h), &tx, rejection);
            if rejection.is_none() {
                assert_eq!(hac(&out, receiver), Amount::mei(7));
                assert_eq!(hac(&out, address(&f.payer)), Amount::mei(92));
                assert_eq!(hac(&out, f.miner), Amount::mei(2));
            }
        }
    }
}

#[test]
fn self_transfer_checks_funds_only_from_height_200000() {
    let f = Fixture::new();
    let payer = address(&f.payer);
    let same = f.tx(2, vec![send(payer, 101)]);
    let other = f.tx(2, vec![send(address(&f.receiver), 101)]);
    for h in [199_999, 200_000] {
        let parent = f.seed(h);
        let out = f.check(&parent, &same, (h == 200_000).then_some("insufficient"));
        assert_eq!(
            hac(&out, payer),
            Amount::mei(if h == 200_000 { 100 } else { 99 })
        );
        f.check(&parent, &other, Some("insufficient"));
        let funded = f.check(&parent, &f.tx(2, vec![send(payer, 7)]), None);
        assert_eq!(hac(&funded, payer), Amount::mei(99));
    }
}

const WINDOW: [(u64, bool); 4] = [
    (799_999, false),
    (800_000, true),
    (802_499, true),
    (802_500, false),
];

#[test]
fn tex_repeat_window_and_expanded_transfer() {
    let f = Fixture::new();
    let receiver = address(&f.receiver);
    let pay = TexCellExecute::create_signed(
        address(&f.payer),
        vec![TexCell::ZhuPay {
            haczhu: Fold64::from(7).unwrap(),
        }],
        &f.payer,
    )
    .unwrap();
    let get = TexCellExecute::create_signed(
        receiver,
        vec![TexCell::ZhuGet {
            haczhu: Fold64::from(14).unwrap(),
        }],
        &f.receiver,
    )
    .unwrap();
    let repeat = f.tx(
        3,
        vec![
            Action::TexCellRepeat(TexCellRepeat::from_signed(&pay, 2).unwrap()),
            Action::TexCellExecute(get.clone()),
        ],
    );
    let flat = f.tx(
        3,
        vec![
            Action::TexCellExecute(pay.clone()),
            Action::TexCellExecute(pay),
            Action::TexCellExecute(get),
        ],
    );
    for (h, disabled) in WINDOW {
        let parent = f.seed(h);
        let out = f.check(&parent, &flat, None);
        assert_eq!(hac(&out, receiver), Amount::zhu(14));
        let out = f.check(
            &parent,
            &repeat,
            disabled.then_some("refused on [800000, 802500)"),
        );
        assert_eq!(
            hac(&out, receiver),
            if disabled {
                Amount::zero()
            } else {
                Amount::zhu(14)
            }
        );
    }
}

#[test]
fn fitsh_window_checks_each_opcode_independently() {
    let f = Fixture::new();
    macro_rules! code { ($($op:tt)*) => {vec![$($op as u8),*]} }
    for (program, gated) in [
        (
            code![PBUF 1 b'a' P0 PBUF 1 b'b' BUFSET PBUF 1 b'b' EQ AST P0 RET],
            true,
        ),
        (
            code![NEWLIST P1 APPEND P0 P2 ITEMSET P0 ITEMGET P2 EQ AST P0 RET],
            true,
        ),
        (
            code![NEWLIST PBUF 1 b'a' APPEND PBUF 1 b'b' APPEND ITEMCAT PBUF 2 b'a' b'b' EQ AST P0 RET],
            true,
        ),
        (
            code![PBUF 1 b'a' PBUF 1 b'b' CAT PBUF 2 b'a' b'b' EQ AST P0 RET],
            false,
        ),
    ] {
        let tx = f.tx(
            3,
            vec![
                send(address(&f.receiver), 7),
                Action::ContractMainCall(ContractMainCall {
                    marks: Default::default(),
                    codeconf: Uint1::from(CodeConf::from_type(CodeType::Bytecode).raw()),
                    codes: BytesW2::from(program).unwrap(),
                }),
            ],
        );
        for (h, disabled) in WINDOW {
            let reject = disabled && gated;
            let out = f.check(&f.seed(h), &tx, reject.then_some("InstDisabled(222)"));
            assert_eq!(
                hac(&out, address(&f.receiver)),
                if reject {
                    Amount::zero()
                } else {
                    Amount::mei(7)
                }
            );
        }
    }
}

fn asset(issuer: Address, serial: u64, cost: u64) -> AssetCreate {
    AssetCreate {
        metadata: AssetSmelt {
            issuer,
            serial: Fold64::from(serial).unwrap(),
            supply: Fold64::from(1000).unwrap(),
            decimal: Uint1::from(16),
            ticket: BytesW1::from(b"T".to_vec()).unwrap(),
            name: BytesW1::from(b"N".to_vec()).unwrap(),
        },
        protocol_cost: Amount::mei(cost),
    }
}

fn check_issuance(f: &Fixture, out: &Snapshot, issue: &AssetCreate) {
    let view = reader(out);
    let state = MintStateRead::wrap(&view);
    let serial = issue.metadata.serial;
    assert_eq!(
        state.asset(&serial).unwrap().as_ref(),
        Some(&issue.metadata)
    );
    let balance = state.balance(&issue.metadata.issuer).unwrap().unwrap();
    assert_eq!(balance.asset_must(serial).unwrap().amount.uint(), 1000);
    let payer = state.balance(&address(&f.payer)).unwrap().unwrap();
    assert!(payer.asset(serial).is_none());
    assert_eq!(
        payer.hacash,
        Amount::mei(99).sub_exact(&issue.protocol_cost).unwrap()
    );
    let totals = state.get_mint_total().unwrap();
    assert_eq!(totals.created_asset.uint(), 1);
    assert_eq!(
        totals.asset_issue_burn_238.uint(),
        u128::from(issue.protocol_cost.to_238_u64().unwrap())
    );
}

#[test]
fn asset_activation_serial_growth_and_duplicate_debit_rollback() {
    let f = Fixture::new();
    let issuer = address(&f.receiver);
    for (h, serial, error) in [
        (765_431, 1025, Some("has not yet begun")),
        (765_432, 1024, Some("serial cannot be less than 1025")),
        (765_432, 1025, None),
        (765_432, 1026, Some("asset serial overflow")),
        (765_433, 1026, None),
    ] {
        let issue = asset(issuer, serial, 8);
        let tx = f.tx(2, vec![Action::AssetCreate(issue.clone())]);
        let out = f.check(&f.seed(h), &tx, error);
        if error.is_none() {
            check_issuance(&f, &out, &issue);
            // A different transaction ID reaches the serial check after the burn.
            let retry = f.signed(2, vec![Action::AssetCreate(issue.clone())], false, NOW);
            f.check(
                &out,
                &retry,
                Some(&format!("Asset serial {serial} already exists")),
            );
        }
    }
}

#[test]
fn asset_metadata_limits_and_late_failure() {
    let f = Fixture::new();
    let parent = f.seed(765_432);
    let mut good = asset(address(&f.receiver), 1025, 8);
    good.metadata.ticket = BytesW1::from(vec![b'T'; 10]).unwrap();
    good.metadata.name = BytesW1::from(vec![b'N'; 32]).unwrap();
    for (ticket, name, dec, supply, error) in [
        (vec![b'T'; 11], vec![b'N'], 16, 1000, "ticket length"),
        (vec![b'T'], vec![b'N'; 33], 16, 1000, "name length"),
        (vec![0], vec![b'N'], 16, 1000, "ticket must be ascii2"),
        (vec![b'T'], vec![0], 16, 1000, "name must be ascii2"),
        (vec![b'T'], vec![b'N'], 17, 1000, "decimal cannot exceed 16"),
        (
            vec![b'T'],
            vec![b'N'],
            16,
            0,
            "supply must be greater than zero",
        ),
    ] {
        let mut issue = good.clone();
        issue.metadata.ticket = BytesW1::from(ticket).unwrap();
        issue.metadata.name = BytesW1::from(name).unwrap();
        issue.metadata.decimal = Uint1::from(dec);
        issue.metadata.supply = Fold64::from(supply).unwrap();
        f.check(
            &parent,
            &f.tx(2, vec![Action::AssetCreate(issue)]),
            Some(error),
        );
    }
    let fail = f.tx(
        2,
        vec![
            Action::AssetCreate(good.clone()),
            send(address(&f.receiver), 101),
        ],
    );
    let retry = f.tx(2, vec![Action::AssetCreate(good.clone())]);
    f.check(&parent, &fail, Some("insufficient"));
    let out = f.check(&parent, &retry, None);
    check_issuance(&f, &out, &good);
}

#[test]
fn reward_schedule_and_asset_cost_follow_height() {
    let f = Fixture::new();
    for n in 1..=67 {
        for height in [n * 100_000 - 1, n * 100_000] {
            assert_eq!(
                mainnet::params::block_reward_number(height).unwrap(),
                reward(height)
            );
        }
    }
    assert_eq!(mainnet::params::block_reward_number(u64::MAX).unwrap(), 1);
    for h in [199_999, 200_000, 1_599_999, 1_600_000] {
        let parent = f.seed(h);
        let tx = f.tx(2, vec![send(address(&f.receiver), 7)]);
        let out = f.check(&parent, &tx, None);
        assert_eq!(hac(&out, f.miner), Amount::mei(reward(h) + 1));
        let other_height = if h % 100_000 == 0 { h - 1 } else { h + 1 };
        reject_wrong_reward(&f, h, reward(other_height));
        if h >= 1_599_999 {
            for cost in [5, 8] {
                let issue = asset(address(&f.receiver), 1025, cost);
                let tx = f.tx(2, vec![Action::AssetCreate(issue.clone())]);
                let out = f.check(
                    &parent,
                    &tx,
                    (cost != reward(h)).then_some("Protocol fee must be"),
                );
                if cost == reward(h) {
                    check_issuance(&f, &out, &issue);
                    assert_eq!(hac(&out, f.miner), Amount::mei(reward(h) + 1));
                }
            }
        }
    }
}

#[test]
fn detached_parent_only_advances_within_header_range() {
    let f = Fixture::new();
    let base = f.seed(10);
    for next in [0, 8, 9, 1 << 40, u64::MAX] {
        assert!(detached_parent(&base, next).is_err());
    }
    assert!(Arc::ptr_eq(&detached_parent(&base, 10).unwrap(), &base));
    let first = detached_parent(&base, 11).unwrap();
    let second = detached_parent(&base, 12).unwrap();
    assert_ne!(first.id(), second.id());
    assert_eq!(base.bind().height, 9);
}

#[test]
fn detached_height_matches_transfer_but_omits_200_rewards() {
    let f = Fixture::new();
    let cap = f.engine.cap_strict();
    let base = f.seed(10);
    let mut continuous = base.clone();
    for height in 10..210 {
        let block = f.candidate(continuous.bind(), None, reward(height));
        let out = f.engine.execute_block(continuous, &block, &cap).unwrap();
        continuous = out.snapshot;
        assert_eq!(continuous.bind().height, height);
        assert_eq!(continuous.bind().block_hash, block.hash());
    }
    let detached = detached_parent(&base, 210).unwrap();
    assert_eq!(detached.bind().height, continuous.bind().height);
    assert_ne!(detached.bind().block_hash, continuous.bind().block_hash);
    assert_eq!(hac(&detached, f.miner), Amount::zero());
    assert_eq!(hac(&continuous, f.miner), Amount::mei(200));

    let to = address(&f.receiver);
    let tx = f.tx(2, vec![send(to, 7)]);
    // Isolate the two strict linkage checks: correct hash with a height gap,
    // then adjacent height with a mismatched parent hash.
    let gap = f.candidate(
        ParentBind {
            height: 209,
            ..base.bind()
        },
        Some(&tx),
        reward(210),
    );
    let wrong_hash = f.block(&detached, &tx, reward(210));
    for (parent, block) in [(&base, &gap), (&continuous, &wrong_hash)] {
        let error = f
            .engine
            .execute_block(parent.clone(), block, &cap)
            .err()
            .unwrap();
        assert_eq!(error.class(), Some(sys::codes::INVALID_FORMAT));
        assert!(error.msg.contains("parent bind"), "{error:?}");
        assert_eq!(
            CoreStateRead::wrap(&reader(parent))
                .tx_exist(&tx.id())
                .unwrap(),
            None
        );
    }

    for (parent, miner_mei) in [(&detached, 2), (&continuous, 202)] {
        let out = f.check(parent, &tx, None);
        assert_eq!(out.bind().height, 210);
        assert_eq!(hac(&out, address(&f.payer)), Amount::mei(92));
        assert_eq!(hac(&out, to), Amount::mei(7));
        assert_eq!(hac(&out, f.miner), Amount::mei(miner_mei));
    }
    assert_eq!(base.bind().height, 9);
    assert_eq!(hac(&base, address(&f.payer)), Amount::mei(100));
    assert_eq!(hac(&base, to), Amount::zero());
}

#[test]
fn dual_signed_channel_compounds_at_complete_periods() {
    let f = Fixture::new();
    let left = address(&f.payer);
    let right = address(&f.receiver);
    let id = ChannelId::from([9; 16]);
    let open = |id: ChannelId, addr: Address, mei: u64| {
        f.signed(
            2,
            vec![Action::ChannelOpen(ChannelOpen::new(
                id,
                AddrHac {
                    address: left,
                    amount: Amount::mei(mei),
                },
                AddrHac {
                    address: addr,
                    amount: Amount::zero(),
                },
            ))],
            addr != left,
            NOW - 1,
        )
    };
    let parent = f.seed(10);
    for i in [0, 15] {
        let mut bytes = [9; 16];
        bytes[i] = 0;
        f.check(
            &parent,
            &open(ChannelId::from(bytes), right, 1),
            Some("channel id format failed"),
        );
    }
    f.check(
        &parent,
        &open(id, left, 1),
        Some("left address cannot be equal"),
    );
    f.check(&parent, &open(id, right, 0), Some("both are empty"));
    let opened = f.check(&parent, &open(id, right, 1), None);
    assert_eq!(hac(&opened, left), Amount::mei(98));
    let close = f.signed(
        2,
        vec![Action::ChannelClose(ChannelClose::new(id))],
        true,
        NOW,
    );
    // Advance only the evaluation height, retaining the actual open record.
    for (elapsed, interest_zhu) in [(9999, 0), (10_000, 100_000), (20_000, 200_100)] {
        let target = opened.bind().height + elapsed;
        let parent = detached_parent(&opened, target).unwrap();
        let out = f.check(&parent, &close, None);
        assert_eq!(out.bind().height, target);
        assert_eq!(hac(&out, left), Amount::zhu(9_800_000_000 + interest_zhu));
        assert_eq!(hac(&out, right), Amount::zero());
        let view = reader(&out);
        let state = MintStateRead::wrap(&view);
        let record = state.channel(&id).unwrap().unwrap();
        assert_eq!(record.status, field::CHANNEL_STATUS_AGREEMENT_CLOSED);
        assert_eq!(record.reuse_version.uint(), 1);
        let total = state.get_mint_total().unwrap();
        assert_eq!(total.opening_channel.uint(), 0);
        assert_eq!(total.channel_deposit_238.uint(), 0);
        assert_eq!(total.channel_interest_238.uint(), interest_zhu * 100);
    }
}

// Each row pins a kind-4 action from its original Hacash block at the
// indicated height and the archived smelt records for n-1 and n. Only the
// proof is reused. The test signs a fresh bid and independently builds a
// block, so its fee, producing hash and cumulative burn can differ.
#[test]
fn diamond_number_windows_use_real_proofs_and_fresh_signed_bids() {
    use base::corestate::latest_diamond_key;
    use field::{Decode, DiamondSmelt};
    use mainnet::{diamond::DiamondRound, HacdMint};
    use protocol::mainnet::state::MintTotal;

    let f = Fixture::new();
    let policy = mainnet::params::address_policy();
    let ctx = policy.context();
    let mut tested = vec![];
    for row in include_str!("fixtures/diamond_windows.tsv").lines().skip(1) {
        let cols: Vec<_> = row.split('\t').collect();
        let n = cols[0].parse::<u32>().unwrap();
        let height = cols[1].parse::<u64>().unwrap();
        let bytes = |s: &str| sys::bytes_from_hex(s.as_bytes(), s.len() / 2).unwrap();
        let raw = bytes(cols[3]);
        let (proof, used) = HacdMint::decode(&raw, ctx).unwrap();
        assert_eq!(proof.encode(), raw);
        assert_eq!(used, if n > 20_000 { 104 } else { 72 });
        let data = &proof.d;
        assert_eq!(data.diamond.to_readable(), cols[2]);
        assert_eq!(data.number.uint(), n);
        if n <= 20_000 {
            assert_eq!(data.custom_message, Hash::default());
        }
        let previous = bytes(cols[4]);
        let prev = DiamondSmelt::decode(&previous, ctx).unwrap().0;
        let historical = DiamondSmelt::decode(&bytes(cols[5]), ctx).unwrap().0;
        assert_eq!(prev.number.uint(), n - 1);
        assert_eq!(prev.born_hash, data.prev_hash);
        assert_eq!(historical.diamond, data.diamond);
        assert_eq!(historical.born_height.uint(), height);
        let round = DiamondRound {
            number: data.number,
            prev_hash: data.prev_hash,
        };
        let (_, medium) = round.hashes(data.address, data.nonce, data.custom_message);
        let gene = |hash: Hash, fee: &Amount| {
            if n <= 40_000 {
                return Hash::from(medium);
            }
            let mut input = medium.to_vec();
            input.extend_from_slice(hash.as_ref());
            if n > 41_000 {
                fee.encode_to(&mut input);
            }
            Hash::from(sys::calculate_hash(input))
        };
        // Pin the expected encoding against a separately recorded real gene.
        assert_eq!(
            gene(historical.born_hash, &historical.bid_fee),
            historical.life_gene
        );
        let mut seed = f.seed(height).fork();
        seed.set(&latest_diamond_key(), previous);
        // The new 0.9 HAC burn lands exactly on twice the number of
        // post-gate bids. Omitting it would lower the average by one.
        let prior = if n >= 40_000 {
            u128::from(n - 30_000) * 20_000_000_000 - 9_000_000_000
        } else {
            0
        };
        seed.set(
            MintStateRead::HACD_BID_BURN_KEY,
            field::Uint12::from(prior).encode(),
        );
        seed.set(
            MintStateRead::TOTAL_KEY,
            MintTotal {
                minted_diamond: prev.number,
                hacd_bid_burn_238: field::Uint12::from(prior),
                ..Default::default()
            }
            .encode(),
        );
        seed.stamp_producing_bind(ParentBind {
            height: height - 1,
            block_hash: Hash::default(),
        });
        let parent = seed.freeze().unwrap().0;
        let tx = f.tx(2, vec![Action::HacdMint(proof.clone())]);
        let out = f.check(&parent, &tx, None);
        let view = reader(&out);
        let state = MintStateRead::wrap(&view);
        let result = state.latest_diamond().unwrap().unwrap();
        assert_eq!(result.number, data.number);
        assert_eq!(result.diamond, data.diamond);
        assert_eq!(result.born_hash, out.bind().block_hash);
        assert_eq!(result.born_height.uint(), height);
        assert_eq!(result.miner_address, data.address);
        assert_eq!(result.bid_fee, Amount::mei(1));
        assert_eq!(
            result.life_gene,
            gene(out.bind().block_hash, &Amount::mei(1))
        );
        assert_eq!(
            state.diamond_smelt(&data.diamond).unwrap(),
            Some(result.clone())
        );
        assert_eq!(state.diamond_name(data.number).unwrap(), Some(data.diamond));
        assert_eq!(
            state.diamond(&data.diamond).unwrap().unwrap().address,
            data.address
        );
        assert_eq!(
            state
                .balance(&data.address)
                .unwrap()
                .unwrap()
                .diamond
                .uint(),
            1
        );
        assert_eq!(hac(&out, address(&f.payer)), Amount::mei(99));
        let burnt = if n > 30_000 { 9_000_000_000u128 } else { 0 };
        let got = if n > 30_000 { 10_000_000 } else { 100_000_000 };
        assert_eq!(
            hac(&out, f.miner),
            Amount::zhu(reward(height) * 100_000_000 + got)
        );
        assert_eq!(state.get_hacd_bid_burn_238().unwrap().uint(), prior + burnt);
        let total = state.get_mint_total().unwrap();
        assert_eq!(total.minted_diamond.uint(), n);
        assert_eq!(total.hacd_bid_burn_238.uint(), prior + burnt);
        assert_eq!(
            result.average_bid_burn.uint(),
            if n > 40_000 { 3 } else { 10 }
        );
        tested.push(n);
    }
    assert_eq!(
        tested,
        [20000, 20001, 30000, 30001, 40000, 40001, 41000, 41001]
    );
}

// Unlike the detached tests above, this local-only node runs the full packing recipe.
// Fund both bidders from block rewards, without altering genesis state.
#[test]
fn fifth_block_packs_one_winning_bid_and_leaves_loser_unspent() {
    use base::consensus::LongestHeightForkChoice;
    use field::{DiamondNumber, Fixed16, Fixed8};
    use mainnet::{production, MainnetHooks, MainnetNode, MainnetRules, MainnetTxPool, PoolConfig};
    use node::{
        production::ProductionOutcome,
        transactions::{PackOptions, SubmissionMode},
    };

    let chain = mainnet::Chain::open(
        Engine::open(Mainnet, MemStorage::new()).unwrap(),
        MainnetRules::new(),
        MainnetHooks::live(mainnet::params::mint_params()),
        LongestHeightForkChoice,
    )
    .unwrap();
    let pool = MainnetTxPool::new(PoolConfig::new(8, 8).groups().unwrap()).unwrap();
    let local = MainnetNode::open(chain, Arc::new(pool), Default::default()).unwrap();
    let policy = mainnet::params::address_policy();
    let [low, high, author] = ["low bidder", "high bidder", "block producer"]
        .map(|name| Account::create_by_password(name).unwrap());
    let mine = |h: u64, to: Address, expected: Option<Hash>| {
        let now = NOW + h;
        let cb: mainnet::TxRef = TxRef::from_transaction(
            Transaction::Prelude(production::coinbase(h, to, Fixed16::DEFAULT).unwrap()),
            policy.context(),
        )
        .unwrap();
        let (header, packed) = local
            .transactions
            .pack_with_prelude(
                PackOptions {
                    groups: production::packing_groups(h),
                    max_transactions: 8,
                    max_bytes: 1024 * 1024,
                    reserved_transactions: 1,
                    reserved_bytes: cb.bytes().len() + 100,
                    author: Some(to),
                    now,
                },
                &cb,
                |head, previous, history| {
                    production::next_header(head.parent, previous, history, now).map(|p| p.0)
                },
            )
            .unwrap();
        assert_eq!(header.height, h);
        assert_eq!(
            packed
                .transactions
                .iter()
                .map(|tx| tx.id())
                .collect::<Vec<_>>(),
            expected.into_iter().collect::<Vec<_>>()
        );
        let mut block = BlockBuilder::new(header);
        block.push_transaction(cb).unwrap();
        for tx in packed.transactions {
            block.push_transaction(tx).unwrap();
        }
        let sealed = local.node.codec().seal_block(block.build()).unwrap();
        let outcome = local
            .node
            .submit_produced_block(packed.head, sealed, now, None)
            .unwrap();
        assert!(
            matches!(outcome, ProductionOutcome::Canonical { .. }),
            "{outcome:?}"
        );
    };
    mine(1, address(&low), None);
    mine(2, address(&high), None);
    mine(3, address(&author), None);

    // The first accepted diamond proof, from Hacash height 35,135.
    let proof = production::DiamondRound {
        number: DiamondNumber::from(1),
        prev_hash: Hash::from(mainnet::params::GENESIS_HASH),
    }
    .mint(
        Address::from(
            sys::fixed_from_hex::<21>(b"000c1aaa4e6007cc58cfb932052ac0ec25ca356183").unwrap(),
        ),
        Fixed8::from(sys::fixed_from_hex::<8>(b"0100000001552c71").unwrap()),
        Hash::default(),
    )
    .unwrap();
    let bid = |account: &Account, fee: u64| {
        let mut tx =
            TxBuilder::standard_by(2, address(account), Amount::zhu(fee), NOW + 3).unwrap();
        tx.push_action(Action::HacdMint(proof.clone())).unwrap();
        tx.fill_sign_account(account, &policy).unwrap();
        let tx = tx.finalize(policy.context()).unwrap();
        let sub = local
            .transactions
            .submit_transaction(&tx, SubmissionMode::LocalOnly, NOW + 3)
            .unwrap();
        assert_eq!(sub.stored, txpool::StoreOutcome::Stored);
        tx.id()
    };
    let losing = bid(&low, 20_000_000);
    let winning = bid(&high, 50_000_000);
    mine(4, address(&author), None);
    mine(5, address(&author), Some(winning));
    local
        .node
        .reader()
        .read_canonical(|head, state| {
            let core = CoreStateRead::wrap(state);
            assert_eq!(head.tip().height, 5);
            assert_eq!(core.tx_exist(&winning)?.unwrap().uint(), 5);
            assert!(core.tx_exist(&losing)?.is_none());
            assert_eq!(core.balance_hac(&address(&low))?, Amount::mei(1));
            assert_eq!(core.balance_hac(&address(&high))?, Amount::zhu(50_000_000));
            assert_eq!(
                core.balance_hac(&address(&author))?,
                Amount::zhu(350_000_000)
            );
            let latest = core.latest_diamond()?.unwrap();
            assert_eq!(latest.diamond, proof.d.diamond);
            assert_eq!(latest.miner_address, proof.d.address);
            assert_eq!(latest.bid_fee, Amount::zhu(50_000_000));
            assert_eq!(core.balance(&proof.d.address)?.unwrap().diamond.uint(), 1);
            Ok(())
        })
        .unwrap();
}

// Reward rejection belongs to the consensus validator, before any history
// lookup for difficulty. No synthetic difficulty history is supplied.
fn reject_wrong_reward(f: &Fixture, height: u64, wrong: u64) {
    use base::{consensus::BlockHistory, types::BlockPkgView};
    use chain::BlockValidator;
    use engine::EngineConfig;
    struct NoHistory;
    impl BlockHistory for NoHistory {
        fn stable_height(&self) -> sys::Ret<u64> {
            panic!("unexpected difficulty lookup")
        }
        fn block_at_height(&self, _: u64) -> sys::Ret<Option<Arc<dyn BlockPkgView>>> {
            panic!("unexpected difficulty lookup")
        }
    }
    let parent = f.block(
        &f.seed(height - 1),
        &f.tx(2, vec![send(address(&f.receiver), 1)]),
        reward(height - 1),
    );
    let mut seed = f.seed(height).fork();
    seed.stamp_producing_bind(ParentBind {
        height: height - 1,
        block_hash: parent.hash(),
    });
    let block = f.block(
        &seed.freeze().unwrap().0,
        &f.tx(2, vec![send(address(&f.receiver), 7)]),
        wrong,
    );
    let e = mainnet::MainnetRules::new()
        .validate_against_parent(&block, &parent, &NoHistory, NOW, Mainnet.flags_at(height))
        .unwrap_err();
    assert!(e.msg.contains("block coinbase reward expected"), "{e:?}");
}

#[test]
fn legacy_channel_close_returns_sat_and_applies_interest_attribution() {
    use field::{Satoshi, SatoshiAuto, Uint12, Uint4, Uint8};
    use protocol::mainnet::{channel::channelview::opening_channel, state::MintTotal};
    let f = Fixture::new();
    let id = ChannelId::from([9; 16]);
    let (left, right) = (address(&f.payer), address(&f.receiver));
    let close = f.signed(
        2,
        vec![Action::ChannelClose(ChannelClose::new(id))],
        true,
        NOW,
    );
    for (mode, left_interest, right_interest) in [
        (
            field::CHANNEL_INTEREST_ATTRIBUTION_TYPE_DEFAULT,
            100_000,
            200_000,
        ),
        (
            field::CHANNEL_INTEREST_ATTRIBUTION_TYPE_ALL_TO_LEFT,
            300_000,
            0,
        ),
        (
            field::CHANNEL_INTEREST_ATTRIBUTION_TYPE_ALL_TO_RIGHT,
            0,
            300_000,
        ),
    ] {
        // Open actions today lock HAC only. Use the old persisted form with
        // satoshis on both sides to exercise the close path.
        let mut channel = opening_channel(
            (left, Amount::mei(1)),
            (right, Amount::mei(2)),
            10,
            Uint4::from(3),
        );
        channel.interest_attribution = mode;
        channel.left_bill.balance.satoshi = SatoshiAuto::from_satoshi(&Satoshi::from(7)).unwrap();
        channel.right_bill.balance.satoshi = SatoshiAuto::from_satoshi(&Satoshi::from(11)).unwrap();
        let mut seed = f.seed(10_010).fork();
        seed.set(&channel_key(&id), channel.encode());
        seed.set(
            MintStateRead::TOTAL_KEY,
            MintTotal {
                opening_channel: Uint8::from(1),
                channel_open_total: Uint8::from(1),
                channel_deposit_238: Uint12::from(30_000_000_000),
                channel_deposit_sat: Uint8::from(18),
                ..Default::default()
            }
            .encode(),
        );
        seed.stamp_producing_bind(ParentBind {
            height: 10_009,
            block_hash: Hash::default(),
        });
        let out = f.check(&seed.freeze().unwrap().0, &close, None);
        let view = reader(&out);
        let state = MintStateRead::wrap(&view);
        let l = state.balance(&left).unwrap().unwrap();
        let r = state.balance(&right).unwrap().unwrap();
        assert_eq!(l.hacash, Amount::zhu(10_000_000_000 + left_interest));
        assert_eq!(r.hacash, Amount::zhu(200_000_000 + right_interest));
        assert_eq!((l.satoshi.uint(), r.satoshi.uint()), (7, 11));
        let total = state.get_mint_total().unwrap();
        assert_eq!(total.channel_interest_238.uint(), 30_000_000);
        assert_eq!(total.channel_deposit_sat.uint(), 0);
        assert_eq!(total.channel_deposit_238.uint(), 0);
        let record = state.channel(&id).unwrap().unwrap();
        assert_eq!(record.close_height.uint(), 10_010);
        assert_eq!(record.reuse_version.uint(), 3);
        assert_eq!(record.status, field::CHANNEL_STATUS_AGREEMENT_CLOSED);
    }
}

#[test]
fn ast_requires_type_three_and_the_extra_signer_guard_is_unique() {
    let f = Fixture::new();
    let parent = f.seed(900_000);
    let to = address(&f.receiver);
    let leaf = send(to, 7);
    let select = Action::AstSelect(mainnet::AstSelect {
        exe_min: 1,
        exe_max: 1,
        actions: vec![leaf.clone()],
    });
    let flat = f.check(&parent, &f.tx(2, vec![leaf]), None);
    assert_eq!(hac(&flat, to), Amount::mei(7));
    f.check(
        &parent,
        &f.tx(2, vec![select.clone()]),
        Some("requires tx type >= 3"),
    );
    let guard = Action::RequiredSigners(
        protocol::guard::RequiredSigners::create_by_addrs(vec![to]).unwrap(),
    );
    let signed = |actions| f.signed(3, actions, true, NOW - 1);
    let ok = f.check(&parent, &signed(vec![guard.clone(), select.clone()]), None);
    assert_eq!(hac(&ok, to), Amount::mei(7));
    let duplicate = signed(vec![guard.clone(), guard, select]);
    f.check(&parent, &duplicate, Some("duplicate"));
}
