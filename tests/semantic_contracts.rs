//! Frozen contract histories on detached Mainnet blocks. Setup executes signed
//! deployments and constructors. Independent probes and diagnostic replays do
//! not contribute to the focal ledger.
#[path = "semantic/meter.rs"]
mod meter;
#[path = "semantic/stability.rs"]
mod stability;
#[path = "semantic/support.rs"]
mod s;
use base::{CoreStateRead, corestate::HacReconciliation};
use field::{Address, Amount, BytesW2, Encode};
use hvm::state::{
    KEY_CONTRACT, KEY_CONTRACT_EDITION, KEY_CONTRACT_STATUS, StatusMap, StatusSto, VMStateRead,
    state_key,
};
use mainnet::MainnetAction as Action;
use s::*;
use sys::Account;
use vmwire::rt::{
    Bytecode::*, CodeConf, CodeStuff, ContractAbstCall, ContractAbstCallList, ContractAddrListW1,
    ContractAddress, ContractEdit, ContractSto, ContractUserFunc, ContractUserFuncList,
    FuncArgvTypes, Value, ValueTy,
};

macro_rules! bc { ($($code:expr),* $(,)?)=>{vec![$($code as u8),*]} }
#[path = "semantic/contracts/images.rs"]
mod images;
use images::*;
#[path = "semantic/contracts/harness.rs"]
mod harness;
use harness::*;
#[path = "semantic/contracts/aliases.rs"]
mod aliases;
#[path = "semantic/contracts/calls.rs"]
mod calls;
#[path = "semantic/contracts/capacity.rs"]
mod capacity;
#[path = "semantic/contracts/caps.rs"]
mod caps;
#[path = "semantic/contracts/claims.rs"]
mod claims;
#[path = "semantic/contracts/code.rs"]
mod code;
#[path = "semantic/contracts/continuity.rs"]
mod continuity;
#[path = "semantic/contracts/edits.rs"]
mod edits;
#[path = "semantic/contracts/entry.rs"]
mod entry;
#[path = "semantic/contracts/environment.rs"]
mod environment;
#[path = "semantic/contracts/evolution.rs"]
mod evolution;
#[path = "semantic/contracts/exits.rs"]
mod exits;
#[path = "semantic/contracts/ir.rs"]
mod ir;
#[path = "semantic/contracts/links.rs"]
mod links;
#[path = "semantic/contracts/numbers.rs"]
mod numbers;
#[path = "semantic/contracts/providers.rs"]
mod providers;
#[path = "semantic/contracts/quota.rs"]
mod quota;
#[path = "semantic/contracts/recall.rs"]
mod recall;
#[path = "semantic/contracts/reenter.rs"]
mod reenter;
#[path = "semantic/contracts/resume.rs"]
mod resume;
#[path = "semantic/contracts/upgrades.rs"]
mod upgrades;
#[path = "semantic/contracts/weave.rs"]
mod weave;

#[path = "semantic/shared.rs"]
mod shared;
