//! Exercise scoped trials with the sealed mainnet engine and wire fixtures.

use std::sync::{Arc, Barrier};
use std::thread;
use std::time::Instant;

use base::corestate::{balance_key, CoreStateRead};
use base::types::TxProtocol;
use chain::{Chain, NetworkTx, TrialOutcome};
use engine::genesis::{META_ENGINE_IDENTITY, META_GENESIS_FLAG};
use engine::memstore::MemStorage;
use engine::overlay::SnapshotReader;
use engine::storage::{CommitMeta, Storage};
use engine::{Engine, EngineConfig};
use field::{Address, Amount, Balance, Encode};
use fixtures::tx::{STD_TX_MAIN_ADDRESS_HEX, STD_TX_TIMESTAMP, STD_TX_VECTORS};
use mainnet::{Mainnet, MainnetChain, MainnetHooks};
use sys::Bytes;

const NOW: u64 = STD_TX_TIMESTAMP;
type LiveMainnet = Chain<MainnetChain>;

fn funded_mainnet() -> (LiveMainnet, Arc<dyn Storage>, Address) {
    // Give the signed fixture account funds in a private copy of genesis.
    // The Chain, Engine, transaction bytes, and block fixture use mainnet rules.
    let sender = Address::from(
        fixtures::hex_decode(STD_TX_MAIN_ADDRESS_HEX)
            .as_slice()
            .try_into()
            .expect("21-byte fixture address"),
    );
    let template_store = MemStorage::new();
    let template = Engine::open(Mainnet, template_store.clone()).unwrap();
    let mut rows = Mainnet.genesis_state_rows().unwrap();
    rows.push((
        balance_key(&sender).to_vec(),
        Balance::hac(Amount::mei(1)).encode(),
    ));
    let marker = CommitMeta {
        height: 0,
        hash: template.identity().1,
        marker: b"genesis".to_vec(),
    };
    let metadata = [META_ENGINE_IDENTITY, META_GENESIS_FLAG]
        .into_iter()
        .map(|key| {
            (
                key.to_vec(),
                template_store.read_meta(key).unwrap().unwrap(),
            )
        })
        .collect();
    let storage = MemStorage::new();
    storage.initialize(rows, marker, metadata).unwrap();
    let engine = Engine::open(Mainnet, storage.clone()).unwrap();
    let hooks = MainnetHooks::live(engine.mint_params());
    (
        LiveMainnet::open(
            engine,
            mainnet::MainnetRules::new(),
            hooks,
            base::consensus::LongestHeightForkChoice,
        )
        .unwrap(),
        storage,
        sender,
    )
}

fn transaction(chain: &LiveMainnet) -> NetworkTx<MainnetChain> {
    chain
        .codec()
        .decode_tx(Bytes::from_vec(fixtures::hex_decode(
            STD_TX_VECTORS[1].signed_hex,
        )))
        .unwrap()
}

fn author() -> Option<Address> {
    Some(Mainnet.genesis().unwrap().block().txs[0].tx().main())
}

#[test]
fn mainnet_trial_executes_signed_wire_and_keeps_durable_state_unchanged() {
    let (mut chain, storage, sender) = funded_mainnet();
    let chain_reader = chain.reader();
    let tx = transaction(&chain);
    assert_eq!(tx.transaction().tx().main(), sender);
    let initial_checkpoint = storage.checkpoint();
    let initial_head = chain_reader.head_position().unwrap();
    let tx_id = tx.id();
    let accepted = chain_reader
        .with_head_trial(author(), NOW, |trial| trial.try_tx(&tx))
        .unwrap();
    assert!(
        matches!(accepted.result, TrialOutcome::Applied(_)),
        "{accepted:?}"
    );
    assert_eq!(accepted.position(), initial_head);
    assert_eq!(storage.checkpoint(), initial_checkpoint);
    assert!(chain_reader
        .confirmed_transactions(&[tx_id])
        .unwrap()
        .result
        .is_empty());
    let snapshot = SnapshotReader::new(
        storage.durable_snapshot(),
        mainnet::params::address_policy().context(),
    );
    assert_eq!(
        CoreStateRead::wrap(&snapshot).balance_hac(&sender).unwrap(),
        Amount::mei(1)
    );

    let block = Bytes::from_vec(fixtures::hex_decode(
        include_str!("../fixtures/mainnet-1.hex").trim(),
    ));
    chain.submit_and_checkpoint(block, NOW).unwrap();
    let position = chain_reader.head_position().unwrap();
    assert_eq!(position.parent.height, 1);
    assert!(position.head_epoch > initial_head.head_epoch);
    let at_next_head = chain_reader
        .with_head_trial(author(), NOW, |trial| trial.try_tx(&tx))
        .unwrap();
    assert!(
        matches!(at_next_head.result, TrialOutcome::Applied(_)),
        "{at_next_head:?}"
    );
    assert_eq!(at_next_head.position(), position);
    assert!(chain_reader
        .confirmed_transactions(&[tx_id])
        .unwrap()
        .result
        .is_empty());
}

#[test]
#[ignore = "repeatable release-mode mainnet trial throughput"]
fn mainnet_trial_throughput() {
    let (chain, storage, _) = funded_mainnet();
    let reader = Arc::new(chain.reader());
    let tx = Arc::new(transaction(&chain));
    let author = author();
    let before = storage.checkpoint();
    let head = reader.head_position().unwrap();
    const TRIALS: usize = 8192;

    for workers in [1, 2, 4, 8] {
        let barrier = Arc::new(Barrier::new(workers + 1));
        let threads: Vec<_> = (0..workers)
            .map(|_| {
                let barrier = Arc::clone(&barrier);
                let reader = Arc::clone(&reader);
                let tx = Arc::clone(&tx);
                thread::spawn(move || {
                    barrier.wait();
                    for _ in 0..TRIALS / workers {
                        let result = reader
                            .with_head_trial(author, NOW, |trial| trial.try_tx(&tx))
                            .unwrap();
                        assert_eq!(result.position(), head);
                        assert!(matches!(result.result, TrialOutcome::Applied(_)));
                    }
                })
            })
            .collect();
        let started = Instant::now();
        barrier.wait();
        for thread in threads {
            thread.join().unwrap();
        }
        let elapsed = started.elapsed();
        assert_eq!(storage.checkpoint(), before);
        assert!(reader
            .confirmed_transactions(&[tx.id()])
            .unwrap()
            .result
            .is_empty());
        println!(
            "{workers} workers: {TRIALS} mainnet trials in {:.3}s, {:.0} trials/s",
            elapsed.as_secs_f64(),
            TRIALS as f64 / elapsed.as_secs_f64()
        );
    }
}
