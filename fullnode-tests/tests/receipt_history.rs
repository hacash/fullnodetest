//! Each fixture line is height, canonical block hash, mainnet block body,
//! and the pre-fix V3 receipt bytes with all producers selected.
use api_service::{
    events::{entries, positions},
    validate_block_receipts, ExactFees,
};
use base::types::{decode_block_prefix, TxProtocol};
use engine::receipts::{ActionPath, BlockReceipts, Event, EventData, Features};
use field::{Amount, Hash};
use fullnode_api::RECEIPT_PROFILE;
use mainnet::{Block, CoinbaseTx, MainnetAction};
use protocol::receipt::{FEE, FEE_CREDIT, FEE_PAID, REWARD_KIND, TEX};
use sys::ToHex;

fn fixture(height: u64) -> (Block, BlockReceipts) {
    let line = include_str!("../fixtures/receipt-history.hex")
        .lines()
        .find(|line| line.starts_with(&format!("{height} ")))
        .unwrap();
    let parts: Vec<_> = line.split_whitespace().collect();
    let bytes = |s: &str| sys::bytes_from_hex(s.as_bytes(), s.len() / 2).unwrap();
    let policy = mainnet::params::address_policy();
    let body = bytes(parts[2]);
    let (block, used) =
        decode_block_prefix::<MainnetAction, CoinbaseTx>(&body, policy.context()).unwrap();
    assert_eq!(used, body.len());
    assert_eq!(block.header.height, height);
    let hash = mainnet::block_hash(height, &block.header.encode_intro());
    assert_eq!(hash.as_ref().to_hex(), parts[1]);
    let wire = bytes(parts[3]);
    let r = BlockReceipts::decode(&wire).unwrap();
    assert_eq!(r.encode(), wire);
    validate_block_receipts(hash, &block.txs, &r, policy.context()).unwrap();
    (block, r)
}

#[test]
fn repeated_mainnet_id_preserves_both_executions_and_block_ordinal() {
    let (b, r) = fixture(63448);
    let id = b.txs[1].id();
    assert_eq!(
        id.as_ref().to_hex(),
        "f22deb27dd2893397c2bc203ddc9bc9034e455fe630d8ee310e8b5ecc6dc5628"
    );
    let selected = positions(&b.txs, id).unwrap();
    assert_eq!(selected, [1, 2]);
    assert_eq!(positions(&b.txs, b.txs[0].id()).unwrap(), [0]);
    assert!(positions(&b.txs, Hash::default()).is_err());
    let rows = entries(&r)
        .enumerate()
        .filter_map(|(ordinal, (pos, _, _))| {
            pos.filter(|p| selected.contains(p)).map(|p| (p, ordinal))
        })
        .collect::<Vec<_>>();
    assert_eq!(rows, [(1, 1), (1, 2), (1, 3), (2, 4), (2, 5), (2, 6)]);
    let fees = ExactFees::default().with_block(&b.txs).unwrap();
    assert_eq!(fees.paid.to_unit_string("mei"), "0.0003");
    assert_eq!(fees.paid, fees.received);
    assert!(fees.legacy_burn.is_zero());
}

#[test]
fn exact_fees_preserve_sub_u238_tails_and_exclude_gas() {
    let (b, _) = fixture(173135);
    let fees = ExactFees::default().with_block(&b.txs).unwrap();
    assert_eq!(fees.paid.to_unit_string("mei"), "0.244555555555535555");
    assert_eq!(fees.paid.to_238_u64().unwrap(), 2445555555);
    let (b, _) = fixture(517205);
    let next = fees.with_block(&b.txs).unwrap();
    assert_eq!(next.legacy_burn.to_unit_string("mei"), "0.00009009009");
    assert_eq!(
        next.paid.sub_exact(&next.received).unwrap(),
        next.legacy_burn
    );
    let (b, r) = fixture(791587);
    assert!(
        entries(&r).any(|(_, _, e)| e.kind == vmwire::receipt::LOG && e.path.as_slice().is_empty())
    );
    let total = next.with_block(&b.txs).unwrap();
    assert_eq!(
        total.paid.sub_exact(&total.received).unwrap(),
        total.legacy_burn
    );
    assert_eq!(fees.paid.to_unit_string("mei"), "0.244555555555535555");
}

#[test]
fn partial_groups_require_every_member_including_groups_without_events() {
    for group in [
        FEE,
        TEX,
        engine::receipts::AST,
        mainnet::receipt::CHANNEL,
        mainnet::receipt::INSCRIPTION,
    ] {
        let full = Features::from_groups([group]);
        assert_eq!(RECEIPT_PROFILE.names(&full).len(), 1);
        for &s in group {
            assert!(RECEIPT_PROFILE.names(&full.without(s)).is_empty());
        }
    }
    let (b, mut r) = fixture(63448);
    r.features = r.features.without(FEE_CREDIT.selector());
    assert!(r.features.contains(FEE_PAID.selector()));
    assert!(r.validate_selection().is_err());
    r.block_events.clear();
    validate_block_receipts(
        r.block_hash,
        &b.txs,
        &r,
        mainnet::params::address_policy().context(),
    )
    .unwrap();
    assert!(!RECEIPT_PROFILE.names(&r.features).contains(&"fee"));
}

#[test]
fn reject_inconsistent_history_before_filtering_or_returning_logs() {
    let (b, original) = fixture(63448);
    let policy = mainnet::params::address_policy();
    let validate = |r: &BlockReceipts| {
        validate_block_receipts(original.block_hash, &b.txs, r, policy.context())
    };
    let mut bad = original.clone();
    bad.block_hash = Hash::default();
    assert!(validate(&bad).is_err());
    let mut bad = original.clone();
    bad.transactions.push(original.transactions[0].clone());
    assert!(validate(&bad).is_err());
    let mut bad = original.clone();
    bad.features = bad.features.without(REWARD_KIND.selector());
    assert!(validate(&bad).is_err());
    let mut bad = original.clone();
    bad.transactions[0].events = original.block_events.clone().into();
    assert!(validate(&bad).is_err());
    let mut bad = original.clone();
    bad.block_events[0].path = ActionPath::from_slice(&[77]);
    assert!(validate(&bad).is_err());
    let mut bad = original.clone();
    bad.block_events.push(original.block_events[0].clone());
    assert!(validate(&bad).is_err());
    let mut bad = original.clone();
    bad.block_events.clear();
    assert!(validate(&bad).is_err());
    let mut bad = original.clone();
    let EventData::FeeCredit { receiver, .. } =
        EventData::decode(&bad.block_events[0], policy.context()).unwrap()
    else {
        panic!()
    };
    bad.block_events[0] = Event::new(
        Default::default(),
        EventData::FeeCredit {
            receiver,
            amount: Amount::mei(9),
        },
    );
    assert!(validate(&bad).is_err());
    let mut bad = original.clone();
    std::sync::Arc::make_mut(&mut bad.transactions[1].events)[0].path =
        ActionPath::from_slice(&[77]);
    assert!(validate(&bad).is_err());
    let mut bad = original.clone();
    let mut events = bad.transactions[1].events.to_vec();
    events.push(events.last().unwrap().clone());
    bad.transactions[1].events = events.into();
    assert!(validate(&bad).is_err());
    let mut opaque = original.clone();
    let reward = &mut std::sync::Arc::make_mut(&mut opaque.transactions[0].events)[0];
    reward.kind.version = 255;
    reward.data = vec![0xff];
    validate(&opaque).unwrap();
}

#[test]
fn mandatory_settlement_is_checked_only_for_selected_producers() {
    let (block, original) = fixture(63448);
    let policy = mainnet::params::address_policy();
    let validate = |r: &BlockReceipts| {
        validate_block_receipts(original.block_hash, &block.txs, r, policy.context())
    };
    for kind in [REWARD_KIND, FEE_PAID] {
        let mut edited = original.clone();
        for row in &mut edited.transactions {
            row.events = row
                .events
                .iter()
                .filter(|e| e.kind != kind)
                .cloned()
                .collect();
        }
        assert!(validate(&edited).is_err());
        edited.features = edited.features.without(kind.selector());
        validate(&edited).unwrap();
    }
    let mut wrong = original.clone();
    let payer = block.txs[1].tx().main();
    let events = std::sync::Arc::make_mut(&mut wrong.transactions[1].events);
    *events.last_mut().unwrap() = Event::new(
        Default::default(),
        EventData::Fee {
            payer,
            paid: Amount::mei(1),
            received: Amount::mei(1),
        },
    );
    assert!(validate(&wrong).is_err());
    let mut wrong = original.clone();
    let mut events = wrong.transactions[1].events.to_vec();
    events.push(Event::new(
        Default::default(),
        EventData::GasFee {
            payer,
            escrow: Amount::mei(3),
            refund: Amount::mei(2),
            burned: Amount::mei(1),
        },
    ));
    wrong.transactions[1].events = events.into();
    assert!(validate(&wrong).is_err());
    let mut wrong = original.clone();
    wrong.transactions[0].events = vec![Event::new(
        Default::default(),
        EventData::Reward {
            receiver: block.txs[0].tx().main(),
            amount: Amount::mei(9),
        },
    )]
    .into();
    assert!(validate(&wrong).is_err());
}

#[test]
fn warm_reward_index_follows_head_rewind_and_stable_publication_without_receipts() -> sys::Ret<()> {
    use api_service::{read_history, HistoryIndex};
    use base::consensus::LongestHeightForkChoice;
    use engine::{memstore::MemStorage, Engine};

    let mut chain = mainnet::Chain::open(
        Engine::open(mainnet::Mainnet, MemStorage::new())?,
        mainnet::MainnetRules::new(),
        mainnet::MainnetHooks::live(mainnet::params::mint_params()),
        LongestHeightForkChoice,
    )?;
    let mut tips = Vec::new();
    for line in include_str!("../fixtures/blocks-1-10.hex").lines().take(4) {
        let block = sys::fixed_from_hex::<131>(line.as_bytes())?;
        chain.submit_block(sys::Bytes::from_slice(&block), 1_700_000_000)?;
        tips.push(chain.select_best()?.block_hash);
    }
    let reader = chain.reader();
    let index = HistoryIndex::new(reader.clone());
    let id = reader.block(Some(1))?.unwrap().block().txs[0].id();
    let hits = |stable| read_history(&reader, stable, |head, _| index.reward_heights(head, &id));
    assert_eq!(hits(false)?, [1, 2, 3, 4]);
    assert!(hits(true)?.is_empty());
    chain.select_head(&tips[0])?;
    assert_eq!(hits(false)?, [1]);
    chain.select_head(&tips[3])?;
    chain.advance_stable(&tips[1])?;
    assert_eq!(hits(true)?, [1, 2]);
    assert_eq!(hits(false)?, [1, 2, 3, 4]);
    chain.select_head(&tips[2])?;
    assert_eq!(hits(false)?, [1, 2, 3]);
    chain.advance_stable(&tips[2])?;
    assert_eq!(hits(true)?, [1, 2, 3]);
    std::thread::scope(|scope| {
        for _ in 0..8 {
            scope.spawn(|| assert_eq!(hits(false).unwrap(), [1, 2, 3]));
        }
    });
    Ok(())
}

#[test]
fn known_vm_versions_and_settlement_burns_are_checked_before_filtering() {
    use engine::receipts::{Record, BURN_LEGACY_FEE_KIND, BURN_REWARD_KIND};
    use field::Encode;
    let (block, original) = fixture(63448);
    let policy = mainnet::params::address_policy();
    let validate = |record: &BlockReceipts| {
        api_service::validate_with_extensions(
            original.block_hash,
            &block.txs,
            record,
            policy.context(),
            Some(hvm_api::check_receipt_event),
        )
    };
    let miner = block.txs[0].tx().main();
    let with_extra = |at: usize, event: Event| {
        let mut r = original.clone();
        let mut events = r.transactions[at].events.to_vec();
        events.push(event);
        r.transactions[at].events = events.into();
        r
    };
    let log = vmwire::receipt::VmLog::new(
        miner,
        vec![vmwire::rt::Value::U8(1), vmwire::rt::Value::U8(2)],
    )
    .unwrap();
    let vm =
        |path: &[u32], kind, data| Event::new(ActionPath::from_slice(path), Record { kind, data });
    let kind = vmwire::receipt::LOG;
    let callback = vm(&[], kind, log.encode());
    validate(&with_extra(1, callback.clone())).unwrap();
    for record in [
        with_extra(0, callback.clone()),
        with_extra(1, vm(&[77], kind, log.encode())),
        with_extra(1, vm(&[], kind, vec![0])),
        with_extra(1, vm(&[], vmwire::receipt::MAIN_CALL_RETURN, vec![])),
    ] {
        assert!(validate(&record).is_err());
    }
    let mut bad = original.clone();
    bad.block_events.push(callback);
    assert!(validate(&bad).is_err());
    let mut future = kind;
    future.version += 1;
    validate(&with_extra(0, vm(&[77], future, vec![0]))).unwrap();
    for (pos, kind) in [
        (0, BURN_LEGACY_FEE_KIND),
        (0, BURN_REWARD_KIND),
        (1, BURN_REWARD_KIND),
        (1, BURN_LEGACY_FEE_KIND),
    ] {
        let burn = Event::new(
            Default::default(),
            EventData::Burn {
                owner: miner,
                asset: base::TransferAsset::Hac(Amount::mei(9)),
                kind,
            },
        );
        assert!(validate(&with_extra(pos, burn)).is_err());
    }
}

fn receipt_chain(
    storage: std::sync::Arc<dyn engine::storage::Storage>,
) -> sys::Ret<mainnet::Chain> {
    mainnet::Chain::open(
        engine::Engine::open(mainnet::Mainnet, storage)?,
        mainnet::MainnetRules::new(),
        mainnet::MainnetHooks::live(mainnet::params::mint_params()),
        base::consensus::LongestHeightForkChoice,
    )
}

fn commit_example(chain: &mut mainnet::Chain, n: usize) -> sys::Ret<()> {
    for line in include_str!("../fixtures/blocks-1-10.hex").lines().take(n) {
        let raw = sys::fixed_from_hex::<131>(line.as_bytes())?;
        chain.submit_block(sys::Bytes::from_slice(&raw), 1_700_000_000)?;
        let selected = chain.select_best()?;
        chain.advance_stable(&selected.block_hash)?;
    }
    Ok(())
}

#[test]
fn history_never_combines_views_of_separate_instances() -> sys::Ret<()> {
    use api_service::{read_history, HistoryIndex};
    let mut left = receipt_chain(engine::memstore::MemStorage::new())?;
    let mut right = receipt_chain(engine::memstore::MemStorage::new())?;
    commit_example(&mut left, 2)?;
    commit_example(&mut right, 2)?;
    let index = HistoryIndex::new(left.reader());
    let r = right.reader();
    let id = r.block(Some(1))?.unwrap().block().txs[0].id();
    assert!(
        read_history(&r, false, |view, _| index.reward_heights(view, &id))
            .unwrap_err()
            .is("history_index_failed")
    );
    assert!(r
        .read_canonical(|head, _| index.exact_fees(head).map(|x| x.paid))
        .unwrap_err()
        .is("history_index_failed"));
    assert_eq!(
        read_history(&left.reader(), true, |view, _| index
            .reward_heights(view, &id))?,
        vec![1, 2]
    );
    Ok(())
}

#[test]
fn pruning_or_rewriting_inside_one_page_requires_a_new_view() -> sys::Ret<()> {
    use api_service::read_history;
    use engine::receipts::ReceiptConfig;
    for stable in [true, false] {
        let store = engine::memstore::MemStorage::with_receipts(Some(ReceiptConfig {
            open_height: 1,
            keep_blocks: 0,
            features: Features::new([REWARD_KIND.selector()]),
        }));
        let mut chain = receipt_chain(store.clone())?;
        commit_example(&mut chain, 3)?;
        let r = chain.reader();
        let err = read_history(&r, stable, |v, _| {
            let one = v.receipts(1)?.unwrap();
            store.delete_events(1, &one.block_hash, REWARD_KIND.selector())?;
            v.receipts(2)
        })
        .unwrap_err();
        assert!(chain::codes::is_read_race(&err));
        read_history(&r, stable, |v, _| {
            assert!(v.receipts(3)?.is_some());
            store.prune_receipts(2)?;
            Ok(())
        })?;
        let err = read_history(&r, stable, |v, _| {
            assert!(v.receipts(2)?.is_some());
            std::thread::scope(|s| s.spawn(|| store.prune_receipts(4)).join().unwrap())?;
            v.receipts(3)
        })
        .unwrap_err();
        assert!(chain::codes::is_read_race(&err));
        assert!(read_history(&r, stable, |v, _| v.receipts(2))?.is_none());
    }
    Ok(())
}

#[cfg(feature = "redb")]
#[test]
fn persistent_reward_checkpoint_survives_restart_and_is_rebuildable() -> sys::Ret<()> {
    use api_service::HistoryIndex;
    use std::time::{Duration, Instant};
    let dir = tempfile::tempdir().unwrap();
    let store = fullnode::StoragePlan::persistent(dir.path(), fullnode::Backend::Redb).open()?;
    let version = mainnet::STATE_DB_VERSION;
    for round in 0..3 {
        let mut chain = receipt_chain(store.open(version)?)?;
        if round == 0 {
            commit_example(&mut chain, 10)?;
        }
        let reader = chain.reader();
        let id = reader.block(Some(1))?.unwrap().block().txs[0].id();
        if round == 2 {
            let db = reader.open_history_cache()?.unwrap();
            db.write_sync(&[sys::kv::DBWrite {
                key: b"history.checkpoint.v1",
                value: Some(b"bad checkpoint"),
            }])?;
            db.flush()?;
        }
        let index = HistoryIndex::new(reader.clone());
        let start = Instant::now();
        loop {
            match index.read_history(true, |head, _| index.reward_heights(head, &id)) {
                Ok(h) => {
                    assert_eq!(h, (1..=10).collect::<Vec<_>>());
                    break;
                }
                Err(e)
                    if round != 1
                        && e.is("history_index_building")
                        && start.elapsed() < Duration::from_secs(10) =>
                {
                    std::thread::sleep(Duration::from_millis(5))
                }
                Err(e) => return Err(e),
            }
        }
        assert!(reader
            .read_canonical(|v, _| index.exact_fees(v).map(|fees| fees.paid))?
            .is_zero());
    }
    Ok(())
}

#[path = "receipt_history/worker.rs"]
mod worker;

#[test]
fn stable_reads_retry_only_when_publication_expires_the_requested_receipt() -> sys::Ret<()> {
    use api_service::read_history;
    use engine::{memstore::MemStorage, receipts::ReceiptConfig};
    for keep_blocks in [0, 2] {
        let storage = MemStorage::with_receipts(Some(ReceiptConfig {
            open_height: 1,
            keep_blocks,
            features: Features::from_groups([protocol::receipt::REWARD]),
        }));
        let mut chain = receipt_chain(storage)?;
        commit_example(&mut chain, 2)?;
        let raw = include_str!("../fixtures/blocks-1-10.hex")
            .lines()
            .nth(2)
            .unwrap();
        chain.submit_block(
            sys::Bytes::from_slice(&sys::fixed_from_hex::<131>(raw.as_bytes())?),
            1_700_000_000,
        )?;
        let tip = chain.select_best()?;
        let reader = chain.reader();
        let read = |height| {
            read_history(&reader, true, |v, _| {
                Ok((v.stable, v.receipts(height)?.is_some()))
            })
        };
        let pending = chain.prepare_commit(Some(&tip.block_hash))?;
        assert_eq!(read(1)?, (2, true));
        let written = std::thread::scope(|s| s.spawn(move || pending.write()).join().unwrap());
        assert_eq!(read(2)?, (2, true));
        if keep_blocks == 0 {
            assert_eq!(read(1)?, (2, true));
        } else {
            assert!(read(1).unwrap_err().is(chain::codes::READ_ROOT_CHANGED));
        }
        let old = read_history(&reader, true, |v, _| {
            chain.publish_commit(written)?;
            Ok(v.receipts(1)?.is_some())
        });
        if keep_blocks == 0 {
            assert!(old?)
        } else {
            assert!(old.unwrap_err().is(chain::codes::READ_ROOT_CHANGED));
        }
        assert_eq!(read(1)?, (3, keep_blocks == 0));
        assert_eq!(read(2)?, (3, true));
        chain.prune_receipts(3)?;
        assert_eq!(read(2)?, (3, false));
        assert_eq!(read(3)?, (3, true));
    }
    Ok(())
}

#[test]
fn genesis_prelude_is_locatable_before_and_after_stable_advancement() -> sys::Ret<()> {
    use api_service::HistoryIndex;
    let mut chain = receipt_chain(engine::memstore::MemStorage::new())?;
    let reader = chain.reader();
    let id = reader.block(Some(0))?.unwrap().block().txs[0].id();
    let index = HistoryIndex::new(reader.clone());
    for height in [0, 3] {
        if height > 0 {
            commit_example(&mut chain, height)?;
        }
        for stable in [true, false] {
            index.read_history(stable, |view, _| {
                assert_eq!(index.reward_heights(view, &id)?, [0]);
                assert!(view.receipts(0)?.is_none());
                Ok(())
            })?;
        }
        assert!(reader
            .read_canonical(|v, _| index.exact_fees(v).map(|fees| fees.paid))?
            .is_zero());
    }
    Ok(())
}
