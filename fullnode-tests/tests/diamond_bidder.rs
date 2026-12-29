#![cfg(feature = "mining")]

use base::consensus::LongestHeightForkChoice;
use base::corestate::balance_key;
use base::types::{TxBuilder, TxProtocol, TX_TYPE_2};
use engine::{genesis, memstore::MemStorage, storage::CommitMeta, Engine, EngineConfig};
use field::{Address, Amount, Balance, DiamondNumber, Encode, Fixed8, Hash};
use mainnet::{
    params, production::DiamondRound, HacdMint, Mainnet, MainnetAction, MainnetHooks, MainnetNode,
    MainnetRules, MainnetTxPool, PoolConfig, TxRef, HACD_MINT,
};
use miner::{BidConfig, DiamondBidder, DiamondMiner};
use node::transactions::SubmissionMode;
use std::sync::Arc;
use sys::Account;
use txpool::StoreOutcome;

// Replay the first mainnet proof (block 35135) at the start of round one.
fn proof() -> HacdMint {
    DiamondRound {
        number: DiamondNumber::from(1),
        prev_hash: Hash::from(params::GENESIS_HASH),
    }
    .mint(
        Address::from(
            sys::fixed_from_hex::<21>(b"000c1aaa4e6007cc58cfb932052ac0ec25ca356183").unwrap(),
        ),
        Fixed8::from(sys::fixed_from_hex::<8>(b"0100000001552c71").unwrap()),
        Hash::default(),
    )
    .unwrap()
}

fn account(name: &str) -> Account {
    Account::create_by_password(name).unwrap()
}
fn address(name: &str) -> Address {
    Address::from(*account(name).address())
}

fn open() -> Arc<MainnetNode> {
    open_with_capacity(16)
}

fn open_with_capacity(capacity: usize) -> Arc<MainnetNode> {
    // Copy the genesis markers into an isolated store with two funded test payers.
    let template = MemStorage::new();
    genesis::init_genesis(&Mainnet, template.as_ref()).unwrap();
    let meta = [genesis::META_ENGINE_IDENTITY, genesis::META_GENESIS_FLAG]
        .into_iter()
        .map(|key| (key.to_vec(), template.read_meta(key).unwrap().unwrap()))
        .collect();
    let mut rows = Mainnet.genesis_state_rows().unwrap();
    for name in ["shared", "rival"] {
        rows.push((
            balance_key(&address(name)).to_vec(),
            Balance::hac(Amount::mei(1000)).encode(),
        ));
    }
    let store = MemStorage::new();
    store
        .initialize(
            rows,
            CommitMeta {
                height: 0,
                hash: Hash::from(params::GENESIS_HASH),
                marker: b"genesis".to_vec(),
            },
            meta,
        )
        .unwrap();
    let chain = mainnet::Chain::open(
        Engine::open(Mainnet, store).unwrap(),
        MainnetRules::new(),
        MainnetHooks::live(params::mint_params()),
        LongestHeightForkChoice,
    )
    .unwrap();
    let pool = MainnetTxPool::new(PoolConfig::new(16, capacity).groups().unwrap()).unwrap();
    Arc::new(MainnetNode::open(chain, Arc::new(pool), Default::default()).unwrap())
}

fn bidder(node: &Arc<MainnetNode>, rewards: Vec<Address>) -> Arc<DiamondBidder> {
    let config = BidConfig::new(rewards[0], Some(Amount::mei(8)), None, None)
        .unwrap()
        .with_bid_rewards(rewards)
        .unwrap();
    Arc::new(DiamondBidder::new(node.clone(), account("shared"), config, None).unwrap())
}

fn bid(node: &MainnetNode, name: &str, fee: u64, time: u64) -> TxRef {
    let policy = params::address_policy();
    let mut b = TxBuilder::standard_by(TX_TYPE_2, address(name), Amount::mei(fee), time).unwrap();
    b.push_action(MainnetAction::HacdMint(proof())).unwrap();
    b.fill_sign_account(&account(name), &policy).unwrap();
    let tx = b.finalize(policy.context()).unwrap();
    let submission = node
        .transactions
        .submit_transaction(&tx, SubmissionMode::LocalOnly, time)
        .unwrap();
    assert_eq!(submission.stored, StoreOutcome::Stored);
    tx
}

#[test]
fn initial_bid_beats_equal_floor_and_removed_proof_can_reenter() {
    let node = open();
    let auto = bidder(&node, vec![proof().d.address]);
    let worker = DiamondMiner::new(auto.clone()).unwrap();
    bid(&node, "rival", 8, 100);
    let first = worker.submit_mint(proof()).unwrap();
    assert_eq!(first.submission.stored, StoreOutcome::Stored);
    assert_eq!(first.tx.tx().fee(), &Amount::coin(85, 247));
    let duplicate = worker.submit_mint(proof()).unwrap();
    assert_eq!(duplicate.submission.stored, StoreOutcome::Duplicate);
    assert_eq!(duplicate.tx.hash(), first.tx.hash());
    assert!(auto.step().unwrap().is_none());
    assert_eq!(
        node.transactions.pool().remove(&[first.tx.id()]).unwrap(),
        1
    );
    bid(&node, "rival", 12, 101);
    let again = worker.submit_mint(proof()).unwrap();
    assert_eq!(again.submission.stored, StoreOutcome::Stored);
    assert_eq!(again.tx.tx().fee(), &Amount::coin(125, 247));
}

#[test]
fn shared_payer_only_raises_one_bid_and_resumes_after_rival_leaves() {
    let node = open();
    let other = address("other reward");
    let local = proof().d.address;
    let auto = bidder(&node, vec![other, local]);
    let remote = DiamondMiner::new(auto.clone()).unwrap();
    assert!(matches!(remote.submit_mint(proof()),Err(e) if e.is("miner_stale_work")));
    let worker = DiamondMiner::new(bidder(&node, vec![local])).unwrap();
    let first = worker.submit_mint(proof()).unwrap().tx;
    assert_eq!(first.tx().fee(), &Amount::mei(8));
    assert!(auto.step().unwrap().is_none());
    let backup = bid(&node, "shared", 10, 100);
    assert!(auto.step().unwrap().is_none());
    bid(&node, "rival", 12, 101);
    let high = bid(&node, "rival", 32, 102);
    assert!(auto.step().unwrap().is_none());
    let pool = node.transactions.pool();
    pool.remove(&[high.id()]).unwrap();
    assert!(bidder(&node, vec![other]).step().unwrap().is_none());
    let raised = auto.step().unwrap().unwrap();
    assert_eq!(raised.submission.stored, StoreOutcome::Replaced);
    assert_eq!(raised.tx.id(), first.id());
    assert_eq!(raised.tx.tx().fee(), &Amount::coin(125, 247));
    assert_eq!(
        pool.get(&backup.id()).unwrap().unwrap().hash(),
        backup.hash()
    );
    assert!(auto.step().unwrap().is_none());
    pool.remove(&[first.id()]).unwrap();
    let next = auto.step().unwrap().unwrap();
    assert_eq!(next.tx.id(), backup.id());
    assert_eq!(next.tx.tx().fee(), &Amount::coin(125, 247));
    assert!(auto.step().unwrap().is_none());
    assert_eq!(pool.count(HACD_MINT).unwrap(), 2);
}

#[test]
fn second_reward_enters_at_floor_and_takes_over_when_first_leaves() {
    let node = open();
    let local = proof().d.address;
    let other = address("other reward");
    let auto = bidder(&node, vec![local, other]);
    let worker = DiamondMiner::new(auto.clone()).unwrap();
    bid(&node, "rival", 12, 100);
    // Model a second miner's pool entry. Only the local proof goes through
    // validation. Remove the synthetic entry before any replacement is signed.
    let mut fixture = proof();
    fixture.d.address = other;
    let policy = params::address_policy();
    let mut b = TxBuilder::standard_by(TX_TYPE_2, address("shared"), Amount::mei(10), 101).unwrap();
    b.push_action(MainnetAction::HacdMint(fixture)).unwrap();
    b.fill_sign_account(&account("shared"), &policy).unwrap();
    let active = b.finalize(policy.context()).unwrap();
    let pool = node.transactions.pool();
    assert_eq!(
        pool.insert(HACD_MINT, active.clone()).unwrap(),
        StoreOutcome::Stored
    );
    let standby = worker.submit_mint(proof()).unwrap();
    assert_eq!(standby.submission.stored, StoreOutcome::Stored);
    assert_eq!(standby.tx.tx().fee(), &Amount::mei(8));
    pool.remove(&[active.id()]).unwrap();
    let raised = auto.step().unwrap().unwrap();
    assert_eq!(raised.tx.id(), standby.tx.id());
    assert_eq!(raised.tx.tx().fee(), &Amount::coin(125, 247));
    let repeated = worker.submit_mint(proof()).unwrap();
    assert_eq!(repeated.submission.stored, StoreOutcome::Duplicate);
    assert_eq!(repeated.tx.hash(), raised.tx.hash());
}

#[test]
fn simultaneous_workers_share_one_initial_offer() {
    let node = open();
    let auto = bidder(&node, vec![proof().d.address]);
    bid(&node, "rival", 8, 100);
    let barrier = std::sync::Barrier::new(2);
    let receipts = std::thread::scope(|scope| {
        [0, 1]
            .map(|_| {
                scope.spawn(|| {
                    let worker = DiamondMiner::new(auto.clone()).unwrap();
                    barrier.wait();
                    // Concurrent reads can return the API's retryable busy response.
                    for _ in 0..100 {
                        match worker.submit_mint(proof()) {
                            Err(e)
                                if e.is("miner_busy")
                                    || e.is("miner_bid_busy")
                                    || chain::codes::is_read_race(&e) =>
                            {
                                std::thread::sleep(std::time::Duration::from_millis(2))
                            }
                            result => return result.unwrap(),
                        }
                    }
                    panic!("bidder remained busy")
                })
            })
            .map(|handle| handle.join().unwrap())
    });
    assert_eq!(receipts[0].tx.hash(), receipts[1].tx.hash());
    assert_eq!(receipts[0].tx.tx().fee(), &Amount::coin(85, 247));
    for outcome in [StoreOutcome::Stored, StoreOutcome::Duplicate] {
        assert_eq!(
            receipts
                .iter()
                .filter(|receipt| receipt.submission.stored == outcome)
                .count(),
            1
        );
    }
    assert_eq!(node.transactions.pool().count(HACD_MINT).unwrap(), 2);
}

#[test]
fn capped_offer_rejected_by_full_pool_can_be_submitted_again() {
    let node = open_with_capacity(1);
    let auto = bidder(&node, vec![proof().d.address]);
    let worker = DiamondMiner::new(auto.clone()).unwrap();
    let rival = bid(&node, "rival", 32, 100);
    let rejected = worker.submit_mint(proof()).unwrap();
    assert_eq!(rejected.tx.tx().fee(), &Amount::mei(31));
    assert_eq!(
        rejected.submission.stored,
        StoreOutcome::NotStored(txpool::PoolRejection::Capacity)
    );
    assert!(node
        .transactions
        .pool()
        .get(&rejected.tx.id())
        .unwrap()
        .is_none());
    let pool = node.transactions.pool();
    pool.remove(&[rival.id()]).unwrap();
    let retry = worker.submit_mint(proof()).unwrap();
    assert_eq!(retry.submission.stored, StoreOutcome::Stored);
    assert_eq!(retry.tx.tx().fee(), &Amount::mei(8));
    assert!(auto.step().unwrap().is_none());
}
