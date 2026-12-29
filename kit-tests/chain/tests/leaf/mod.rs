#![cfg(feature = "execute")]
//! Small chain shared by the chain and node integration tests.
//! The action list below is the wire format. Config selects the engine,
//! probes instrument the consensus path and storage models durable commits.

use std::cell::Cell;
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, RwLock};

use base::action::ActOut;
use base::consensus::{BlockHistory, ForkChoiceKey, LongestHeightForkChoice, MintParams};
use base::ledger::Ledger;
use base::params::ParamTable;
use base::registry::sys_block_hasher;
use base::tx_view::ProtocolRules;
use base::types::{
    calculate_mrklroot, Block, BlockHeader, BlockPkgView, BlockRef, BlockView, Transaction,
    TxBuilder, TxRef,
};
use base::upgrade::UpgradeFlags;
use chain::{
    AdmissionBlock, AdmissionDecision, AdmissionHooks, BlockValidator, Branch, Chain, ChainConfig,
    DeferredBatch,
};
use engine::state::{Checkpoint, FrozenDelta, ParentBind, SnapshotId, StateOverlay, StateSnapshot};
use engine::storage::{CommitMeta, Storage, StorageBatch};
use engine::EngineConfig;
use field::{
    AddrOrPtr, Address, Amount, BytesW1, BytesW2, Decode as _, Encode as _, Fixed16, Hash,
    Timestamp, Uint1,
};
use protocol::guard::{Blob, Message};
use protocol::params::ProtocolParams;
use protocol::prelude::DefaultPreludeTx;
use protocol::transfer::TransferHacTo;
use sys::{Account, Rerr, Ret};

mod actions;
mod builders;
mod config;
mod probes;
mod state;
mod storage;

pub use actions::*;
pub use builders::*;
pub use config::*;
pub use probes::*;
pub use state::*;
pub use storage::*;

protocol::compose_actions! {
    groups: [protocol::action_sets::Transfers, protocol::action_sets::Guards],
    exec_params: protocol::exec::exec_params,
    enum: Action,
    items: {
        ast AstSelect,
        ast AstIf,
        // The NEW second-chain kinds.
        action Note,
        action SkipProbe,
        action StateProbe,
    },
}
