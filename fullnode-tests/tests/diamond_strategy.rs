#![cfg(feature = "mining")]

use base::types::{TxBuilder, TxProtocol, TX_TYPE_2};
use field::{Address, Amount, DiamondName, DiamondNumber, Hash};
use mainnet::{params, production::DiamondRound, HacdMint, MainnetAction, TxRef};
use miner::{
    test_support::{quote, select_bid},
    BidConfig,
};
use sys::Account;

const HEIGHT: u64 = 809_923;

fn round(number: u32, parent: u8) -> DiamondRound {
    DiamondRound {
        number: DiamondNumber::from(number),
        prev_hash: Hash::from([parent; 32]),
    }
}

fn address(account: &Account) -> Address {
    Address::from(*account.address())
}

fn reward(label: &str) -> Address {
    address(&Account::create_by_password(label).unwrap())
}

fn config() -> BidConfig {
    BidConfig::new(reward("r1"), None, None, None).unwrap()
}

fn amount(text: &str) -> Amount {
    Amount::from(text).unwrap()
}

fn offer(config: &BidConfig, number: u32, rival: Option<&str>) -> Option<Amount> {
    quote(config, HEIGHT, round(number, 1), rival.map(amount).as_ref()).unwrap()
}

#[test]
fn initial_and_replacement_quotes_respect_both_floors() {
    let config = config();
    assert_eq!(offer(&config, 107_000, None), Some(amount("1")));
    assert_eq!(offer(&config, 107_001, None), Some(amount("8")));
    for (rival, expected) in [
        ("7.9999", "8"),
        ("8", "8.5"),
        ("8.1", "8.6"),
        ("30.8", "31"),
        ("31", "31"),
        ("32", "31"),
    ] {
        assert_eq!(offer(&config, 142_051, Some(rival)), Some(amount(expected)));
    }
    let higher = BidConfig::new(config.reward(), Some(amount("10")), None, None).unwrap();
    assert_eq!(offer(&higher, 142_051, Some("9")), Some(amount("10")));
    assert_eq!(offer(&higher, 142_051, Some("10")), Some(amount("10.5")));
    let too_low = BidConfig::new(config.reward(), None, Some(amount("7")), None).unwrap();
    assert_eq!(offer(&too_low, 142_051, None), None);
}

#[test]
fn compact_steps_and_limits_keep_quotes_above_the_rival_and_within_budget() {
    let tiny = BidConfig::new(reward("r1"), None, None, Some(amount("0.00001"))).unwrap();
    assert_eq!(offer(&tiny, 107_000, Some("1")), Some(amount("1.0001")));
    let config = BidConfig::new(
        reward("r1"),
        Some(amount("8.12345")),
        Some(amount("12.3456")),
        Some(amount("0.00001")),
    )
    .unwrap();
    // Two coefficient bytes can represent 8124, but not 81235.
    assert_eq!(config.minimum(), &amount("8.124"));
    assert_eq!(config.maximum(), &amount("12.345"));
    assert_eq!(
        offer(&config, 142_051, Some("8.124")),
        Some(amount("8.125"))
    );
    assert_eq!(
        offer(&config, 142_051, Some("12.34499")),
        Some(amount("12.345"))
    );
    assert_eq!(
        offer(&config, 142_051, Some("12.345")),
        Some(amount("12.345"))
    );
    assert!(BidConfig::new(
        config.reward(),
        Some(amount("12.3451")),
        Some(amount("12.3456")),
        None
    )
    .is_err());
}

#[test]
fn reward_authorization_defaults_to_one_and_rejects_ambiguous_lists() {
    let config = config();
    let primary = config.reward();
    let second = reward("r2");
    assert_eq!(config.bid_rewards(), &[primary]);
    for invalid in [vec![], vec![second], vec![primary, primary]] {
        assert!(config.clone().with_bid_rewards(invalid).is_err());
    }
    let mut invalid = [0; Address::SIZE];
    invalid[0] = 1;
    assert!(config
        .clone()
        .with_bid_rewards(vec![primary, Address::from(invalid)])
        .is_err());
    let config = config.with_bid_rewards(vec![primary, second]).unwrap();
    assert_eq!(config.bid_rewards(), &[primary, second]);
    assert_eq!(config.reward(), primary);
}

// The strategy consumes pool entries. These fixtures exercise selection without
// running proof validation or submitting transactions to a node.
fn bid(payer: &Account, reward: Address, round: DiamondRound, fee: u64, time: u64) -> TxRef {
    let policy = params::address_policy();
    let mut mint = HacdMint::with(DiamondName::from(*b"NHMYYM"), round.number);
    mint.d.address = reward;
    mint.d.prev_hash = round.prev_hash;
    let mut builder =
        TxBuilder::standard_by(TX_TYPE_2, address(payer), Amount::mei(fee), time).unwrap();
    builder.push_action(MainnetAction::HacdMint(mint)).unwrap();
    builder.fill_sign_account(payer, &policy).unwrap();
    builder.finalize(policy.context()).unwrap()
}

#[test]
fn shared_account_keeps_one_authorized_proof_and_reselects_after_removal() {
    let payer = Account::create_by_password("pool payer").unwrap();
    let other = Account::create_by_password("opponent").unwrap();
    let first = reward("r1");
    let second = reward("r2");
    let config = config().with_bid_rewards(vec![first, second]).unwrap();
    let current = round(142_051, 1);
    let a = bid(&payer, first, current, 10, 100);
    let b = bid(&payer, second, current, 11, 101);
    let leader = bid(&other, first, current, 15, 102);
    let unauthorized = bid(&payer, reward("r3"), current, 14, 103);
    let wrong_parent = bid(&payer, first, round(142_051, 2), 13, 104);
    let old_number = bid(&payer, first, round(142_050, 1), 12, 105);
    let mut active = None;
    let mut choose = |entries: &[TxRef]| {
        select_bid(&config, address(&payer), current, entries, &mut active).map(TxRef::id)
    };
    assert_eq!(
        choose(&[
            leader.clone(),
            unauthorized.clone(),
            wrong_parent,
            old_number,
            b.clone(),
            a.clone()
        ]),
        Some(b.id())
    );
    let raised = bid(&payer, second, current, 12, 101);
    assert_eq!(raised.id(), b.id());
    assert_ne!(raised.tx().fee(), b.tx().fee());
    let higher = bid(&payer, first, current, 13, 100);
    assert_eq!(
        choose(&[leader.clone(), higher.clone(), raised]),
        Some(b.id())
    );
    assert_eq!(choose(&[leader.clone(), higher.clone()]), Some(a.id()));
    assert_eq!(choose(&[leader.clone(), unauthorized]), None);
    assert_eq!(choose(&[leader, b.clone()]), Some(b.id()));
    assert_eq!(choose(&[]), None);
    assert_eq!(choose(&[a.clone()]), Some(a.id()));
    assert_eq!(active, Some((current, a.id())));
}

#[test]
fn round_change_resets_selection_and_pool_order_breaks_fee_ties() {
    let payer = Account::create_by_password("pool payer").unwrap();
    let first = reward("r1");
    let second = reward("r2");
    let config = config().with_bid_rewards(vec![first, second]).unwrap();
    let old = round(142_051, 1);
    let new = round(142_051, 2);
    let a = bid(&payer, first, old, 10, 1);
    let b = bid(&payer, second, new, 11, 2);
    let c = bid(&payer, first, new, 11, 3);
    let mut active = Some((old, a.id()));
    let entries = [a, b.clone(), c.clone()];
    assert_eq!(
        select_bid(&config, address(&payer), new, &entries, &mut active)
            .unwrap()
            .id(),
        b.id()
    );
    assert_eq!(active, Some((new, b.id())));
    assert_eq!(
        select_bid(
            &config,
            address(&payer),
            new,
            &[c.clone(), b.clone()],
            &mut active
        )
        .unwrap()
        .id(),
        b.id()
    );
    assert!(select_bid(
        &config,
        address(&payer),
        round(142_052, 2),
        &entries,
        &mut active
    )
    .is_none());
    assert_eq!(active, None);
    assert_eq!(
        select_bid(&config, address(&payer), new, &[c.clone(), b], &mut active)
            .unwrap()
            .id(),
        c.id()
    );
}
