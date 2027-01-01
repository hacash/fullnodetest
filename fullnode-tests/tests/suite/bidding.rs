use base::corestate::CoreState;
use base::state::{LayeredState, MemState};
use field::{Address, Amount, Balance, Hash};
use mainnet::DiamondBidding;
use std::sync::Arc;

const NUMBER: u32 = 12_345;

fn bidder(id: u8) -> Address {
    let mut bytes = [0; Address::SIZE];
    bytes[0] = 0u8;
    bytes[1] = id;
    Address::from(bytes)
}

fn balances(funds: &[(u8, u64)]) -> LayeredState {
    let mut state = LayeredState::new(Arc::new(MemState::new(
        hacash_params::address_policy().context(),
    )));
    for &(id, value) in funds {
        let balance = Balance {
            hacash: Amount::zhu(value),
            ..Balance::default()
        };
        CoreState::wrap(&mut state)
            .balance_set(&bidder(id), &balance)
            .unwrap();
    }
    state
}

#[test]
fn bid_must_precede_the_parent_arrival_by_more_than_ten_seconds() {
    let book = DiamondBidding::<mainnet::MainnetAction>::isolated(1);
    let state = balances(&[(1, 8)]);
    let fee = Amount::zhu(8);
    book.record(
        101,
        Hash::from([1; 32]),
        bidder(1),
        fee.clone(),
        NUMBER,
        100,
    );
    assert_eq!(
        book.highest(105, NUMBER, &state, 0).unwrap(),
        Amount::zero()
    );
    assert_eq!(
        book.highest(105, NUMBER, &state, 110).unwrap(),
        Amount::zero()
    );
    assert_eq!(book.highest(105, NUMBER, &state, 111).unwrap(), fee);
}

#[test]
fn highest_bid_skips_unfunded_bidders_and_keeps_the_best_per_address() {
    let book = DiamondBidding::<mainnet::MainnetAction>::isolated(1);
    let state = balances(&[(1, 7), (2, 6)]);
    book.record(
        101,
        Hash::from([1; 32]),
        bidder(1),
        Amount::zhu(8),
        NUMBER,
        100,
    );
    book.record(
        101,
        Hash::from([2; 32]),
        bidder(2),
        Amount::zhu(6),
        NUMBER,
        101,
    );
    book.record(
        101,
        Hash::from([3; 32]),
        bidder(2),
        Amount::zhu(4),
        NUMBER,
        102,
    );
    assert_eq!(
        book.highest(105, NUMBER, &state, 120).unwrap(),
        Amount::zhu(6)
    );
}

#[test]
fn replaced_bid_is_eligible_through_its_target_height_only_after_removal() {
    let book = DiamondBidding::<mainnet::MainnetAction>::isolated(1);
    let state = balances(&[(1, 10)]);
    let first = Hash::from([1; 32]);
    let second = Hash::from([2; 32]);
    let fee = Amount::zhu(8);
    book.record(101, first, bidder(1), fee.clone(), NUMBER, 100);
    book.record(101, second, bidder(1), fee.clone(), NUMBER, 101);
    // A tie replaces the previous transaction for this address.
    book.remove_tx(NUMBER, first);
    assert_eq!(book.highest(110, NUMBER, &state, 120).unwrap(), fee);
    book.remove_tx(NUMBER, second);
    assert_eq!(book.highest(105, NUMBER, &state, 120).unwrap(), fee);
    assert_eq!(
        book.highest(110, NUMBER, &state, 120).unwrap(),
        Amount::zero()
    );
}

#[test]
fn fast_network_tip_backfills_only_the_first_fresh_parent_receipt() {
    use base::consensus::LongestHeightForkChoice;
    use base::types::BlockView;
    use chain::AdmissionHooks;
    use engine::{memstore::MemStorage, Engine};
    use node::{network::NetworkChain, LocalChain};

    let mint = mainnet::params::mint_params();
    let interval = mint.each_block_target_time;
    for (length, age, expect_stamp) in [
        (4, None, false), // No receipt for local replay or an intermediate range.
        (4, Some(interval + 1), false),
        (4, Some(interval), true),
        (4, Some(0), true),
        (5, Some(0), false), // The same response already includes the child.
    ] {
        let hooks = mainnet::MainnetHooks::live(mint);
        let store = MemStorage::new();
        let open = |admission| {
            mainnet::Chain::open(
                Engine::open(mainnet::Mainnet, store.clone()).unwrap(),
                mainnet::MainnetRules::new(),
                admission,
                LongestHeightForkChoice,
            )
            .unwrap()
        };
        let local = LocalChain::new(open(hooks.clone())).unwrap();
        let blocks: Vec<_> = include_str!("../../fixtures/blocks-1-10.hex")
            .lines()
            .take(length)
            .map(|line| {
                let bytes = sys::fixed_from_hex::<131>(line.as_bytes()).unwrap();
                local
                    .codec()
                    .decode_block(sys::Bytes::from_slice(&bytes))
                    .unwrap()
            })
            .collect();
        let parent = blocks[3].block();
        let time = blocks.last().unwrap().block().header().timestamp.value();
        let received = time + age.unwrap_or_default();
        let now = received + 20;
        if age.is_some() {
            local.sync_fast_network_tip(&blocks, now, received).unwrap();
        } else {
            local
                .sync_network_blocks_with_mode(&blocks, now, true)
                .unwrap();
        }
        let arrival = || hooks.bidding().arrival(&parent.hash());
        if expect_stamp {
            assert_eq!(arrival(), received);
            hooks.accepted_network_tip(parent, time + 1);
            assert_eq!(arrival(), received);

            // Restoring this same checkpoint has no receipt to reconstruct.
            drop(local);
            let restored = open(mainnet::MainnetHooks::live(mint));
            assert_eq!(restored.head().unwrap().block_hash, parent.hash());
            assert!(restored.admission().bidding().arrival_count() == 0);
        } else {
            assert_eq!(arrival(), 0);
        }
    }
}

#[test]
fn arrival_samples_only_the_first_live_parent_and_keeps_fast_receipt_time() {
    let book = DiamondBidding::<mainnet::MainnetAction>::isolated(1);
    let live = Hash::from([1; 32]);
    let fast = Hash::from([2; 32]);
    book.set_clock(|| 111);
    book.record_arrival(104, live, None);
    book.set_clock(|| panic!("unexpected resampling"));
    book.record_arrival(104, live, None);
    book.record_arrival(105, fast, None);
    book.record_arrival(109, fast, Some(125));
    book.record_arrival(109, fast, None);
    assert_eq!(book.arrival(&live), 111);
    assert_eq!(book.arrival(&fast), 125);
}

mod competition;
