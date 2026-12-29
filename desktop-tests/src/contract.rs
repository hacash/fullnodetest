//! Node status and capability values shared by the fullnode and its hosts.
//!
//! These are Rust values. Each transport owns its encoding and its mapping
//! for older nodes.

use field::Hash;

/// Identity of the chain actually opened or verified by the adapter.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChainIdentity {
    pub chain_id: u32,
    pub genesis_hash: Hash,
}

/// One validated canonical block at the head of the source's read view.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NodeTip {
    pub height: u64,
    pub hash: Hash,
    /// Block timestamp in seconds since the Unix epoch.
    pub timestamp: u64,
}

/// Operations the source has confirmed it can serve. The default makes no
/// capability claims.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct NodeCapabilities {
    pub block_by_height: bool,
    pub block_by_hash: bool,
    /// HAC balance at the source's canonical tip.
    pub balance_hac: bool,
    /// Asset state beyond HAC as described in the node contract.
    pub address_assets: bool,
    /// Canonical lookup by hash, including historical blocks.
    pub confirmed_transaction: bool,
    pub fee_info: bool,
    pub submit_signed_transaction: bool,
}

/// Read status for an opened node or for a source that has yet to provide a
/// verified chain identity and tip. A tip at height zero denotes genesis.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct NodeSnapshot {
    pub chain: Option<ChainIdentity>,
    pub tip: Option<NodeTip>,
    pub capabilities: NodeCapabilities,
}

/// Lifecycle of a locally managed node instance.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum NodeLifecycle {
    #[default]
    Stopped,
    Starting,
    Running,
    Stopping,
    Failed,
}

/// Reported network synchronization phase. A host uses `None` when it has
/// no phase information.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SyncPhase {
    Offline,
    WaitingForPeers,
    Syncing,
    CaughtUp,
}

/// Status for the local node controller. Lifecycle and network state advance
/// independently. A stopped controller can report a status with no tip.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LocalNodeStatus {
    pub lifecycle: NodeLifecycle,
    pub snapshot: NodeSnapshot,
    pub sync_phase: Option<SyncPhase>,
    pub peers: Option<u32>,
    pub target_height: Option<u64>,
}
