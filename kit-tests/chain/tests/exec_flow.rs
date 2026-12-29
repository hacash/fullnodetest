#![cfg(feature = "execute")]

//! Block execution, validation, admission, detached drafts and atomicity
//! against the small chain and its generation-based storage double.

mod leaf;

use std::sync::Arc;

use base::consensus::ForkChoiceKey;
use base::tx_view::ExecMode;
use base::types::{Transaction, TxRef};
use chain::{Branch, HistoricalMode};
use engine::cap::{HostReplayCredential, TrustCred};
use engine::receipts::{
    EventData, Features, ReceiptConfig, BURN, DEFAULT_FEATURES, FEE, GAS_FEE, REWARD,
};
use engine::storage::StorageBatch;
use field::{Address, Amount, Hash};
use leaf::{
    balance_at, build_block, build_block_raw, commit_product, genesis_ref, guards_tx, leaf_account,
    leaf_funded_accounts, leaf_hasher, leaf_miner_address, note_tx, prelude, read_at,
    skip_probe_tx, transfer_tx, LeafEngineConfig, TestHistory, TestHooks, TestRules,
    VALIDATION_TIME,
};

fn alice() -> Address {
    leaf_funded_accounts()[0].0
}

fn bob() -> Address {
    leaf_funded_accounts()[1].0
}

fn carol() -> Address {
    // A distinct unfunded RECIPIENT (recipients need no balance).
    Address::from(*leaf_account(3).address())
}

fn miner() -> Address {
    leaf_miner_address()
}

/// Fresh engine + genesis handles for a kit.
fn setup(
    config: LeafEngineConfig,
) -> (
    Arc<engine::Engine<LeafEngineConfig>>,
    Arc<dyn engine::storage::Storage>,
    Arc<dyn base::types::BlockPkgView>,
) {
    let storage = leaf::TestStorage::with_receipts(Some(ReceiptConfig {
        open_height: 1,
        keep_blocks: 0,
        features: Features::from_groups(
            DEFAULT_FEATURES
                .iter()
                .copied()
                .chain([FEE, GAS_FEE, REWARD, BURN]),
        ),
    }));
    let eng = engine::Engine::open(config, Arc::clone(&storage)).expect("engine open");
    let genesis_view = genesis_ref().expect("leaf genesis").as_view();
    (eng, storage, genesis_view)
}

mod exec_flow {
    mod admission;
    mod atomicity;
    mod execution;
    mod validation;
}
