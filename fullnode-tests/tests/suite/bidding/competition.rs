//! Independent chains with real signed bids, mint execution and fork choice.
//! Seed the previous diamond so that the minimum-bid gate is active at height 5.

use super::bidder;
use base::consensus::LongestHeightForkChoice;
use base::corestate::{balance_key, latest_diamond_key, CoreStateRead};
use base::types::{BlockBuilder, BlockHeader, Transaction, TxBuilder, TX_TYPE_2};
use chain::AdmissionHooks;
use chain::SubmitOutcome::{AlreadyKnown, Connected, Deferred};
use engine::{memstore::MemStorage, Engine};
use field::{
    Address, Amount, Balance, Decode, DiamondName, DiamondNumber, DiamondSmelt, Encode, Hash,
    Timestamp,
};
use mainnet::{
    params, BlockRef, CoinbaseTx, DerivedEngine, HacashNode, HacdMint, MainnetAction, MainnetHooks,
    MainnetRules, PoolConfig, TxRef,
};
use node::transactions::SubmissionMode;
use protocol::mainnet::state::MintStateRead;
use std::sync::Arc;
use std::time::Instant;
use sys::Account;

type TestNode = HacashNode<DerivedEngine<MainnetAction>>;

fn mint() -> HacdMint {
    // Mainnet block 809420, XTZVEU (#141950). Reuse just the mining proof.
    let bytes = sys::fixed_from_hex::<104>(
        concat!(
            "000458545a564555022a7e00000000000ff3a6cf050bbe5b6280d5614148f8ddb02a",
            "5ae48d830883a88d5b000000055381fe86000e60e1616af85154a6c109f4b01e3ab6",
            "289022e50a7e9a3700acd39ed65a08b40c40cd6dfa3a7b20e1ddb4c1329509b322184528"
        )
        .as_bytes(),
    )
    .unwrap();
    HacdMint::decode(&bytes, params::address_policy().context())
        .unwrap()
        .0
}

fn bid(payer: &Account, fee: u64, timestamp: u64) -> TxRef {
    let policy = params::address_policy();
    let mut b = TxBuilder::standard_by(
        TX_TYPE_2,
        Address::from(*payer.address()),
        Amount::mei(fee),
        timestamp,
    )
    .unwrap();
    b.push_action(MainnetAction::HacdMint(mint())).unwrap();
    b.fill_sign_account(payer, &policy).unwrap();
    b.finalize(policy.context()).unwrap()
}

fn block(height: u64, prev_hash: Hash, bid: Option<TxRef>) -> BlockRef {
    let policy = params::address_policy();
    let mut builder = BlockBuilder::new(BlockHeader {
        height,
        prev_hash,
        timestamp: Timestamp::from(10 + height * 10),
        difficulty: u32::MAX,
        ..Default::default()
    });
    let coinbase = CoinbaseTx {
        address: bidder(77),
        reward: Amount::mei(params::block_reward_number(height).unwrap()),
        ..Default::default()
    };
    builder
        .push_transaction(
            TxRef::from_transaction(Transaction::Prelude(coinbase), policy.context()).unwrap(),
        )
        .unwrap();
    if let Some(tx) = bid {
        builder.push_transaction(tx).unwrap();
    }
    builder.update_mrklroot();
    builder
        .finalize(mainnet::block_hash, policy.context())
        .unwrap()
}

fn open(genesis: BlockRef, payers: [&Account; 2]) -> (TestNode, MainnetHooks) {
    let previous = DiamondSmelt {
        diamond: DiamondName::from(*b"NHMYYM"),
        number: DiamondNumber::from(141949),
        born_height: Default::default(),
        born_hash: mint().d.prev_hash,
        prev_hash: Hash::default(),
        miner_address: bidder(77),
        bid_fee: Amount::mei(1),
        nonce: Default::default(),
        average_bid_burn: Default::default(),
        life_gene: Hash::default(),
    };
    let mut rows = vec![(latest_diamond_key().to_vec(), previous.encode())];
    for payer in payers {
        rows.push((
            balance_key(&Address::from(*payer.address())).to_vec(),
            Balance::hac(Amount::mei(100)).encode(),
        ));
    }
    let config = DerivedEngine::new(123, genesis, rows, MainnetAction::host_fn).unwrap();
    let hooks = MainnetHooks::live(params::mint_params());
    let chain = chain::Chain::open(
        Engine::open(config, MemStorage::new()).unwrap(),
        MainnetRules::new(),
        hooks.clone(),
        LongestHeightForkChoice,
    )
    .unwrap()
    .with_confirmation_window(4);
    let pool = txpool::MemTxPool::new(PoolConfig::new(8, 8).groups().unwrap()).unwrap();
    (
        HacashNode::open(chain, Arc::new(pool), Default::default()).unwrap(),
        hooks,
    )
}

#[test]
fn same_bid_update_reopens_held_root_and_both_nodes_converge() {
    let high = Account::create_by_password("high bidder").unwrap();
    let low = Account::create_by_password("low bidder").unwrap();
    let mut parent = block(0, Hash::default(), None);
    let (a, ha) = open(parent.clone(), [&high, &low]);
    let (b, hb) = open(parent.clone(), [&high, &low]);
    let send = |n: &TestNode, b: &BlockRef| n.node.submit_block(b.bytes(), 200).unwrap();
    for h in 1..=3 {
        parent = block(h, parent.hash(), None);
        for n in [&a, &b] {
            assert!(matches!(send(n, &parent), Connected(_)));
        }
    }
    // Both submissions started at 100. B entered the bid book one second later.
    ha.bidding().set_clock(|| 100);
    hb.bidding().set_clock(|| 101);
    let high_bid = bid(&high, 50, 31);
    for n in [&a, &b] {
        n.transactions
            .submit_transaction(&high_bid, SubmissionMode::LocalOnly, 100)
            .unwrap();
    }
    parent = block(4, parent.hash(), None);
    for (n, hooks) in [(&a, &ha), (&b, &hb)] {
        hooks.bidding().set_clock(|| 111);
        assert!(matches!(
            n.node.submit_block(parent.bytes(), 110).unwrap(),
            Connected(_)
        ));
        assert_eq!(hooks.bidding().arrival(&parent.hash()), 111);
    }
    let x = block(5, parent.hash(), Some(bid(&low, 26, 32)));
    let y = block(5, parent.hash(), None);
    assert!(matches!(send(&a, &x), Deferred(_)));
    assert!(matches!(send(&b, &x), Connected(_)));
    let deadline = ha.next_deferred_at().unwrap();
    assert!(matches!(send(&a, &x), Deferred(_)));
    assert_eq!(a.pending_replay_count(), 1);
    assert_eq!(ha.next_deferred_at(), Some(deadline));
    for n in [&a, &b] {
        assert!(matches!(send(n, &y), Connected(_)));
    }
    assert_eq!(a.node.reader().head().unwrap().block_hash, y.hash());
    assert_eq!(b.node.reader().head().unwrap().block_hash, x.hash());

    // Y did not mint. An equal bid from the same payer now misses X's cutoff.
    ha.bidding().set_clock(|| 130);
    a.transactions
        .submit_transaction(&bid(&high, 50, 61), SubmissionMode::LocalOnly, 130)
        .unwrap();
    assert!(matches!(send(&a, &x), Connected(_)));
    assert!(matches!(send(&a, &x), AlreadyKnown(_)));
    assert_eq!(a.node.reader().head().unwrap().block_hash, y.hash());
    // Legacy keeps the shadow group. A child of its tip is held once, then
    // on resubmission its parent is no longer the shadow tip.
    let child = block(6, x.hash(), None);
    assert!(matches!(send(&b, &child), Connected(_)));
    assert!(matches!(send(&a, &child), Deferred(_)));
    assert_eq!(a.pending_replay_count(), 2);
    assert_eq!(ha.next_deferred_at(), Some(deadline));
    assert!(matches!(send(&a, &child), Connected(_)));
    assert_eq!(
        a.node.reader().head().unwrap(),
        b.node.reader().head().unwrap()
    );
    let next = block(7, child.hash(), None);
    assert!(matches!(send(&a, &next), Deferred(_)));
    assert!(matches!(send(&b, &next), Connected(_)));
    assert!(a.node.retry_deferred_blocks(200).unwrap().is_none());
    ha.bidding().set_deadline(5, Instant::now());
    let retry = a.node.retry_deferred_blocks(200).unwrap().unwrap();
    assert_eq!(retry.connected, 1);
    assert_eq!(a.pending_replay_count(), 0);
    let mut tip = next;
    for h in 8..=9 {
        tip = block(h, tip.hash(), None);
        for n in [&a, &b] {
            assert!(matches!(send(n, &tip), Connected(_)));
        }
    }
    for n in [&a, &b] {
        assert_eq!(n.node.reader().head().unwrap().block_hash, tip.hash());
        assert_eq!(n.node.reader().stable().unwrap().block_hash, x.hash());
        n.node
            .reader()
            .read_canonical(|_, state| {
                let totals = MintStateRead::wrap(state);
                // Exactly one 26 HAC bid was settled, burning 90% (23.4 HAC).
                let burn = 234_000_000_000;
                assert_eq!(totals.get_hacd_bid_burn_238()?.uint(), burn);
                assert_eq!(totals.get_mint_total()?.hacd_bid_burn_238.uint(), burn);
                let state = CoreStateRead::wrap(state);
                let minted = state.latest_diamond()?.unwrap();
                assert_eq!(minted.born_hash, x.hash());
                let proof = mint().d;
                assert_eq!(minted.diamond, proof.diamond);
                assert_eq!(
                    state.diamond(&proof.diamond)?.unwrap().address,
                    proof.address
                );
                assert_eq!(
                    state.balance_hac(&Address::from(*low.address()))?,
                    Amount::mei(74)
                );
                assert_eq!(
                    state.balance_hac(&Address::from(*high.address()))?,
                    Amount::mei(100)
                );
                Ok(())
            })
            .unwrap();
    }
}
