//! Pool ordering and maintenance with the same sealed handles used by the node.

use base::types::{TxBuilder, TX_TYPE_2};
use base::{ProtocolTypes, TxRefOf};
use field::{Address, Amount, Hash};
use txpool::{GroupConfig, MemTxPool, PoolRejection, StoreOutcome, TxGroupId, TxOrdering, TxPool};

struct Types;
impl ProtocolTypes for Types {
    type Action = protocol::PreludeNoAction;
    type Prelude = protocol::DefaultPreludeTx;
}

const A: TxGroupId = TxGroupId(0);
const B: TxGroupId = TxGroupId(1);

fn tx(time: u64, fee: u64) -> TxRefOf<Types> {
    TxBuilder::standard_by(TX_TYPE_2, Address::default(), Amount::zhu(fee), time)
        .unwrap()
        .finalize(
            chain_policy::ChainPolicy::from_bits(1, chain_policy::Signer::Version(0))
                .unwrap()
                .context(),
        )
        .unwrap()
}

fn pool(ordering: TxOrdering, max_transactions: usize, max_bytes: usize) -> MemTxPool<Types> {
    MemTxPool::new(
        [A, B]
            .map(|id| GroupConfig {
                id,
                ordering,
                max_transactions,
                max_bytes,
            })
            .into(),
    )
    .unwrap()
}

fn order(pool: &MemTxPool<Types>, group: TxGroupId) -> Vec<Hash> {
    pool.candidates(group, usize::MAX)
        .unwrap()
        .iter()
        .map(|t| t.hash())
        .collect()
}

#[test]
fn ties_keep_arrival_order_through_replacement_and_eviction() {
    use StoreOutcome::*;
    for ordering in [TxOrdering::Fee, TxOrdering::FeePurity] {
        let pool = pool(ordering, 3, usize::MAX);
        let [low, first, second, raised, last] =
            [tx(1, 1), tx(2, 9), tx(3, 9), tx(1, 9), tx(4, 10)];
        for t in [&low, &first, &second] {
            assert_eq!(pool.insert(A, t.clone()).unwrap(), Stored);
        }
        assert_eq!(pool.insert(A, low.clone()).unwrap(), Duplicate);
        assert!(pool
            .insert(B, raised.clone())
            .unwrap_err()
            .is("txpool_group"));
        assert_eq!(pool.insert(A, raised.clone()).unwrap(), Replaced);
        assert_eq!(
            pool.insert(A, low).unwrap(),
            NotStored(PoolRejection::UnderpricedReplacement)
        );
        let expected = [&first, &second, &raised].map(|t| t.hash());
        assert_eq!(order(&pool, A), expected);
        assert_eq!(
            pool.insert(A, tx(5, 9)).unwrap(),
            NotStored(PoolRejection::Capacity)
        );
        assert_eq!(order(&pool, A), expected);
        assert_eq!(pool.insert(A, last.clone()).unwrap(), Stored);
        assert_eq!(order(&pool, A), [&last, &first, &second].map(|t| t.hash()));
        assert!(pool.get(&raised.id()).unwrap().is_none());
    }
}

#[test]
fn conditional_removal_handles_stale_versions_duplicates_and_multiple_groups() {
    let entries = [tx(1, 1), tx(2, 1), tx(3, 1), tx(4, 1), tx(5, 1)];
    let pool = pool(TxOrdering::Fifo, 3, entries[0].bytes().len() * 3);
    for (i, t) in entries.iter().enumerate() {
        pool.insert(if i < 3 { A } else { B }, t.clone()).unwrap();
    }
    assert_eq!(
        pool.insert(A, tx(6, 2)).unwrap(),
        StoreOutcome::NotStored(PoolRejection::Capacity)
    );
    let [a, b, c, d, e] = entries.each_ref().map(|t| (t.id(), t.hash()));
    let stale = tx(2, 2).hash();
    assert_eq!(
        pool.remove_if_current(&[(b.0, stale), d, a, a, (c.0, stale), c])
            .unwrap(),
        3
    );
    assert_eq!(order(&pool, A), [b.1]);
    assert_eq!(order(&pool, B), [e.1]);
    assert_eq!(pool.remove(&[e.0, a.0, e.0]).unwrap(), 1);
    assert_eq!(pool.remove_if_current(&[b]).unwrap(), 1);
    assert!(pool.is_empty().unwrap());
    for t in &entries[..3] {
        assert_eq!(pool.insert(A, t.clone()).unwrap(), StoreOutcome::Stored);
    }
}

#[test]
fn larger_replacement_skips_its_old_slot_and_checks_the_byte_limit_atomically() {
    use StoreOutcome::*;
    let old = tx(1, 1);
    let higher = tx(2, 511);
    let limit = old.bytes().len() + higher.bytes().len();
    let pool = pool(TxOrdering::Fee, 3, limit);
    pool.insert(A, old.clone()).unwrap();
    pool.insert(A, higher.clone()).unwrap();

    let too_low = tx(1, 256);
    assert!(too_low.bytes().len() > old.bytes().len());
    assert_eq!(
        pool.insert(A, too_low).unwrap(),
        NotStored(PoolRejection::Capacity)
    );
    assert_eq!(order(&pool, A), [higher.hash(), old.hash()]);

    let replacement = tx(1, 512);
    assert_eq!(pool.insert(A, replacement.clone()).unwrap(), Replaced);
    assert_eq!(order(&pool, A), [replacement.hash()]);
    assert!(pool.get(&higher.id()).unwrap().is_none());
    assert_eq!(pool.insert(A, tx(3, 1)).unwrap(), Stored);
}

#[test]
fn batch_removal_keeps_the_priority_list_and_id_pages_in_sync() {
    let pool = pool(TxOrdering::FeePurity, 64, usize::MAX);
    for time in 0..64 {
        pool.insert(A, tx(time, 1 + time % 4)).unwrap();
    }
    let entries = pool.candidates(A, 64).unwrap();
    let mut remove = entries
        .iter()
        .step_by(2)
        .map(|t| (t.id(), t.hash()))
        .collect::<Vec<_>>();
    remove.push(remove[0]);
    remove.push((entries[1].id(), Hash::default()));
    assert_eq!(pool.remove_if_current(&remove).unwrap(), 32);
    let remaining = entries.iter().skip(1).step_by(2).collect::<Vec<_>>();
    assert_eq!(
        order(&pool, A),
        remaining.iter().map(|t| t.hash()).collect::<Vec<_>>()
    );
    let mut ids = remaining.iter().map(|t| t.id()).collect::<Vec<_>>();
    ids.sort();
    let page = pool.page(Some(ids[0]), 64).unwrap();
    assert_eq!(page.iter().map(|t| t.id()).collect::<Vec<_>>(), ids[1..]);
}
