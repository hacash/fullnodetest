//! Mainnet transaction pool wired to the live configured Chain and Engine.
//! Uses a signed archival bid and isolated in-memory state for its bidder
//! and preceding diamond. No running node or mining is needed.

use std::sync::Arc;

use base::corestate::{balance_key, latest_diamond_key};
use base::types::{BlockBuilder, BlockHeader, TxBuilder, TxProtocol, TxSign, TX_TYPE_2};
use engine::genesis::{META_ENGINE_IDENTITY, META_GENESIS_FLAG};
use engine::memstore::MemStorage;
use engine::storage::CommitMeta;
use engine::EngineConfig;
use engine::{Engine, TrialOutcome};
use field::{
    AddrOrPtr, Address, Amount, Balance, DiamondName, DiamondNumber, DiamondSmelt, Encode, Hash,
};
use mainnet::{Mainnet, MainnetAction, MainnetHooks, Prelude, Transaction, TxRef};
use mainnet::{MainnetNode, PoolConfig, HACD_MINT, NORMAL};
use node::network::{NetworkPolicy, PeerCapabilities, SourceId};
use node::transactions::SubmissionMode;
use protocol::transfer::TransferHacTo;
use sys::{Account, Bytes};
use txpool::{PoolRejection, StoreOutcome};

fn setup() -> (Arc<Engine<Mainnet>>, TxRef, Account, MainnetAction) {
    let original_storage = MemStorage::new();
    let original = Engine::open(Mainnet, original_storage.clone()).unwrap();
    // Byte range [164..498) of block 797,000 from the local mainnet archive.
    let raw = Bytes::from_vec(fixtures::hex_decode(
        include_str!("../fixtures/mainnet-diamond-797000-tx1.hex").trim(),
    ));
    let bid = original.decode_tx(raw).unwrap();
    bid.tx()
        .verify_signature(&mainnet::params::address_policy())
        .unwrap();
    let [MainnetAction::HacdMint(mint)] = bid.tx().actions() else {
        panic!("expected the archived diamond bid");
    };
    assert_eq!(mint.d.number.uint(), 139_477);
    let auction = DiamondSmelt {
        diamond: DiamondName::from_readable("WTYUIA").unwrap(),
        number: DiamondNumber::from(mint.d.number.uint() - 1),
        born_hash: mint.d.prev_hash,
        ..DiamondSmelt::default()
    };
    let payer = Account::create_by_password("mainnet pool regression").unwrap();
    let mut rows = Mainnet.genesis_state_rows().unwrap();
    rows.push((latest_diamond_key().to_vec(), auction.encode()));
    for address in [bid.tx().main(), Address::from(*payer.address())] {
        rows.push((
            balance_key(&address).to_vec(),
            Balance::hac(Amount::mei(1000)).encode(),
        ));
    }
    let metadata = [META_ENGINE_IDENTITY, META_GENESIS_FLAG]
        .into_iter()
        .map(|key| {
            (
                key.to_vec(),
                original_storage.read_meta(key).unwrap().unwrap(),
            )
        })
        .collect();
    let seeded = MemStorage::new();
    seeded
        .initialize(
            rows,
            CommitMeta {
                height: 0,
                hash: original.identity().1,
                marker: b"genesis".to_vec(),
            },
            metadata,
        )
        .unwrap();
    let engine = Engine::open(Mainnet, seeded).unwrap();
    let action = bid.tx().actions()[0].clone();
    (engine, bid, payer, action)
}

fn payment(
    payer: &Account,
    main: Address,
    timestamp: u64,
    action: MainnetAction,
    fee: u8,
) -> TxRef {
    let mut builder =
        TxBuilder::standard_by(TX_TYPE_2, main, Amount::mei(fee as u64), timestamp).unwrap();
    builder.push_action(action).unwrap();
    builder
        .fill_sign_account(payer, &mainnet::params::address_policy())
        .unwrap();
    builder
        .finalize(mainnet::params::address_policy().context())
        .unwrap()
}

fn coinbase(address: Address) -> Prelude {
    Prelude {
        address,
        reward: Amount::mei(1),
        ..Prelude::default()
    }
}

#[test]
fn pending_bids_keep_the_strict_transaction_rules() {
    let (engine, bid, payer, _) = setup();
    let parent = engine.durable_snapshot();
    let author = Address::from(*payer.address());
    let now = 2_000_000_000;
    let mut trial = engine
        .begin_trial(Arc::clone(&parent), Some(author), now)
        .unwrap();
    assert_eq!(trial.height(), 1);
    assert!(matches!(trial.try_tx(&bid), Ok(TrialOutcome::Applied(_))));
    assert!(matches!(
        trial.try_tx(&bid),
        Ok(TrialOutcome::Rejected(error)) if error.msg.contains("already exists")
    ));

    let mut raw = bid.bytes().into_vec();
    let last_signature_byte = raw.len() - 3;
    raw[last_signature_byte] ^= 1;
    let bad_signature = engine.decode_tx(Bytes::from_vec(raw)).unwrap();
    let mut fresh = engine
        .begin_trial(Arc::clone(&parent), Some(author), now)
        .unwrap();
    assert!(matches!(
        fresh.try_tx(&bad_signature),
        Ok(TrialOutcome::Rejected(error)) if error.msg.contains("signature")
    ));

    // A real block execution at that same height still rejects the bid.
    let mut block = BlockBuilder::new(BlockHeader {
        height: 1,
        prev_hash: parent.bind().block_hash,
        ..BlockHeader::default()
    });
    block
        .push_transaction(
            TxRef::from_transaction(
                Transaction::Prelude(coinbase(author)),
                mainnet::params::address_policy().context(),
            )
            .unwrap(),
        )
        .unwrap();
    block.push_transaction(bid).unwrap();
    block.update_mrklroot();
    let block = block
        .finalize(
            mainnet::block_hash,
            mainnet::params::address_policy().context(),
        )
        .unwrap();
    assert!(matches!(
        engine.execute_block(Arc::clone(&parent), &block, &engine.cap_strict()),
        Err(error) if error.msg.contains("divisible by 5")
    ));
    assert_eq!(engine.durable_snapshot().id(), parent.id());
}

#[test]
fn configured_pool_relays_and_packs_the_right_groups() {
    let (engine, bid, payer, bid_action) = setup();
    let author = Address::from(*payer.address());
    let hooks = MainnetHooks::live(engine.mint_params());
    let chain = mainnet::Chain::open(
        engine.clone(),
        mainnet::MainnetRules::new(),
        hooks,
        base::consensus::LongestHeightForkChoice,
    )
    .unwrap();
    let codec = chain.codec();
    let pool =
        Arc::new(mainnet::MainnetTxPool::new(PoolConfig::new(512, 1).groups().unwrap()).unwrap());
    let mut config = mainnet::MainnetNodeConfig::default();
    config.pool.miner_reward = Some(author);
    let live = MainnetNode::open(chain, pool, config).unwrap();
    let now = 2_000_000_000;

    let archived_bid = codec.bind_tx(bid.clone()).unwrap();
    let accepted = live
        .transactions
        .submit_transaction(archived_bid.transaction(), SubmissionMode::Relay, now)
        .unwrap();
    assert_eq!(accepted.stored, StoreOutcome::Stored);
    assert!(accepted.relay);

    let lower = codec
        .bind_tx(payment(&payer, author, 1, bid_action.clone(), 2))
        .unwrap();
    let missed = live
        .transactions
        .submit_transaction(lower.transaction(), SubmissionMode::Relay, now)
        .unwrap();
    assert_eq!(
        missed.stored,
        StoreOutcome::NotStored(PoolRejection::Capacity)
    );
    assert!(missed.relay);

    let ordinary = codec
        .bind_tx(payment(
            &payer,
            author,
            2,
            MainnetAction::TransferHacTo(TransferHacTo {
                to: AddrOrPtr::Addr(bid.tx().main()),
                hacash: Amount::mei(5),
            }),
            3,
        ))
        .unwrap();
    assert_eq!(
        live.transactions
            .submit_transaction(ordinary.transaction(), SubmissionMode::LocalOnly, now)
            .unwrap()
            .stored,
        StoreOutcome::Stored,
    );
    let pool = live.transactions.pool();
    assert_eq!(
        pool.candidates(HACD_MINT, 1).unwrap()[0].id(),
        archived_bid.id()
    );
    assert_eq!(pool.candidates(NORMAL, 1).unwrap()[0].id(), ordinary.id());

    let sent = live
        .transactions
        .peer_ready(
            SourceId(1),
            &PeerCapabilities {
                accepts_transactions: true,
                ..PeerCapabilities::default()
            },
        )
        .unwrap()
        .unwrap();
    assert_eq!(sent.hash(), archived_bid.hash());
    let prelude = coinbase(author);
    let pack = |height| {
        live.transactions
            .pack(node::transactions::PackOptions {
                groups: mainnet::production::packing_groups(height),
                max_transactions: engine.mint_params().max_block_txs,
                max_bytes: engine.mint_params().max_block_size,
                reserved_transactions: 1,
                reserved_bytes: prelude.size(),
                author: Some(author),
                now,
            })
            .unwrap()
    };
    let before_slot = pack(1);
    assert_eq!(before_slot.transactions.len(), 1);
    assert_eq!(before_slot.transactions[0].id(), ordinary.id());

    let fixtures = std::iter::once(include_str!("../fixtures/mainnet-1.hex").trim())
        .chain(include_str!("../fixtures/mainnet-2-4.hex").lines());
    for body in fixtures {
        live.node
            .submit_block(Bytes::from_vec(fixtures::hex_decode(body)), now)
            .unwrap();
    }

    // Bid admission closes when the next height is a mining slot. A bid
    // already in the pool remains available and takes the first position.
    assert!(matches!(
        live.transactions.submit_transaction(lower.transaction(), SubmissionMode::Relay, now),
        Err(error) if error.msg.contains("bidding closes")
    ));
    let packed = pack(5);
    assert_eq!(packed.head.parent.height, 4);
    assert_eq!(
        packed
            .transactions
            .iter()
            .map(|tx| tx.id())
            .collect::<Vec<Hash>>(),
        [archived_bid.id(), ordinary.id()]
    );
    assert_eq!(pool.candidates(HACD_MINT, 1).unwrap().len(), 1);
    assert_eq!(pool.candidates(NORMAL, 1).unwrap().len(), 1);
}
