#![cfg(feature = "execute")]

#[allow(dead_code)]
#[path = "../../chain/tests/leaf/mod.rs"]
mod leaf;

use std::sync::{mpsc, Arc};
use std::time::Duration;

use base::consensus::LongestHeightForkChoice;
use chain::{Chain, NetworkTx};
use engine::memstore::MemStorage;
use engine::Engine;
use field::{Address, Hash};
use leaf::{
    leaf_account, transfer_tx, LeafChain, LeafEngineConfig, TestHooks, TestRules, VALIDATION_TIME,
};
use node::network::{
    Broadcast, ExtensionId, ExtensionObject, Network, NetworkChain, NetworkOptions, NetworkPolicy,
    NodeHandler, Notice, PeerCapabilities, SendError, SourceId,
};
use node::transactions::{NodeTransactions, PoolPolicy};
use node::{LocalChain, Node, NodeConfig};
use sys::Ret;
use txpool::{GroupConfig, MemTxPool, TxGroupId, TxOrdering};

const GROUP: TxGroupId = TxGroupId(0);
const EXTENSION: ExtensionId = ExtensionId("counter");

struct Counter(u32);

impl ExtensionObject for Counter {
    fn id(&self) -> ExtensionId {
        EXTENSION
    }

    fn retained_size(&self) -> usize {
        std::mem::size_of::<Self>()
    }
}

type ExtendedChain = LocalChain<LeafChain, Counter>;

struct Config((u32, Hash));

impl NodeConfig for Config {
    type Chain = ExtendedChain;

    fn identity(&self) -> (u32, Hash) {
        self.0
    }

    fn max_tx_bytes(&self) -> usize {
        4096
    }
}

struct Pool;

impl PoolPolicy<LeafChain> for Pool {
    fn group(&self, _: &chain::ChainTx<LeafChain>) -> Ret<TxGroupId> {
        Ok(GROUP)
    }
}

struct Policy {
    transactions: Arc<NodeTransactions<LeafChain, Counter>>,
    handled: mpsc::Sender<(SourceId, u32)>,
}

impl NetworkPolicy<ExtendedChain> for Policy {
    fn submit_tx(&self, chain: &ExtendedChain, tx: &NetworkTx<LeafChain>) -> Ret<bool> {
        self.transactions.submit_tx(chain, tx)
    }

    fn receive_extension(&self, source: SourceId, extension: &Counter) -> Ret<()> {
        self.handled.send((source, extension.0)).unwrap();
        Ok(())
    }
}

struct Transport;

impl Network<ExtendedChain> for Transport {
    fn request(
        &self,
        _: SourceId,
        _: node::network::Query,
    ) -> Result<node::network::Pending<ExtendedChain>, SendError> {
        Err(SendError::Unsupported)
    }
    fn broadcast(&self, _: Broadcast<ExtendedChain>) {}
    fn disconnect(&self, _: SourceId) {}
    fn ban(&self, _: SourceId, _: Duration) {}
    fn send(&self, _: SourceId, _: Arc<Notice<ExtendedChain>>) -> Result<(), SendError> {
        Ok(())
    }
}

mod local_extensions {
    mod memory;
    mod production;
    mod transactions;
}
