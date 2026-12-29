#![cfg(feature = "execute")]

#[allow(dead_code)]
mod leaf;

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::time::Duration;

use base::types::{TxBuilder, TX_TYPE_2};
use base::{BlockRefOf, TxRefOf};
use chain::sync::{fast_sync, fast_sync_with_progress, FastBody, FastSyncReport, SyncOptions};
use engine::cap::TrustedLinearSource;
use engine::memstore::MemStorage;
use engine::storage::{BlockDB, DBRead, DBWrite, SplitStorage, StateDB, Storage};
use engine::{codes, Engine};
use field::{Address, Amount, Hash, Uint1};
use leaf::{Action, LeafEngineConfig, StateProbe, STATE_PROBE_KEY};
use sys::{errc, Bytes, Rerr, Ret};

type TestEngine = Arc<Engine<LeafEngineConfig>>;
type TestBlock = BlockRefOf<LeafEngineConfig>;

const OPTIONS: SyncOptions = SyncOptions {
    precheck_workers: 3,
    max_in_flight: 4,
    checkpoint_every: 2,
};

struct ScratchDir(PathBuf);

impl ScratchDir {
    fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let path = std::env::temp_dir().join(format!(
            "chain-fast-sync-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed),
        ));
        std::fs::create_dir(&path).unwrap();
        Self(path)
    }
}

impl Drop for ScratchDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn probe_tx(expected: u8, next: u8, time: u64, sign: bool) -> TxRefOf<LeafEngineConfig> {
    let account = leaf::leaf_account(1);
    let mut builder = TxBuilder::standard_by(
        TX_TYPE_2,
        Address::from(*account.address()),
        Amount::zhu(1),
        time,
    )
    .unwrap();
    builder
        .push_action(Action::StateProbe(StateProbe {
            expected: Uint1::from(expected),
            next: Uint1::from(next),
        }))
        .unwrap();
    if sign {
        builder
            .fill_sign_account(
                &account,
                &chain_policy::ChainPolicy::from_bits(1, chain_policy::Signer::Version(0)).unwrap(),
            )
            .unwrap();
    }
    builder
        .finalize(
            chain_policy::ChainPolicy::from_bits(1, chain_policy::Signer::Version(0))
                .unwrap()
                .context(),
        )
        .unwrap()
}

fn blocks(genesis: Hash, changes: &[(u8, u8)], sign: bool) -> Vec<TestBlock> {
    blocks_with_sparse_probe(genesis, changes.iter().copied().map(Some), sign)
}

fn blocks_with_sparse_probe(
    genesis: Hash,
    changes: impl IntoIterator<Item = Option<(u8, u8)>>,
    sign: bool,
) -> Vec<TestBlock> {
    let mut parent = genesis;
    changes
        .into_iter()
        .enumerate()
        .map(|(index, change)| {
            let height = index as u64 + 1;
            let time = height * 10;
            let txs = change
                .map(|(expected, next)| probe_tx(expected, next, time, sign))
                .into_iter()
                .collect();
            let block = leaf::build_block(
                parent,
                height,
                time,
                leaf::prelude(leaf::leaf_miner_address(), time),
                txs,
            );
            parent = block.hash();
            block
        })
        .collect()
}

fn coverage(engine: &TestEngine, blocks: &[TestBlock]) -> TrustedLinearSource {
    let (chain, genesis) = engine.identity();
    let hashes: Vec<_> = blocks.iter().map(TestBlock::hash).collect();
    let start = blocks[0].block().header.height;
    TrustedLinearSource::covering(chain, genesis, start, hashes.into()).unwrap()
}

fn import(engine: &TestEngine, blocks: &[TestBlock]) -> FastSyncReport {
    let first = blocks[0].block().header.height;
    fast_sync(engine, coverage(engine, blocks), OPTIONS, |height, hash| {
        let block = &blocks[(height - first) as usize];
        assert_eq!(block.hash(), hash);
        Ok(FastBody::Import(block.bytes()))
    })
    .unwrap()
}

fn assert_probe(engine: &TestEngine, value: u8) {
    assert_eq!(
        engine.durable_snapshot().get(STATE_PROBE_KEY).unwrap(),
        Some(vec![value])
    );
}

mod fast_sync {
    mod pipeline;
    mod recovery;
}
