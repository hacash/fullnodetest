//! Signed controls for equal revisions, host policy and IR exit diagnostics.
#![allow(dead_code)]
#[path = "semantic/meter.rs"]
mod meter;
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
#[path = "semantic/contracts/edition_control.rs"]
mod edition_control;
#[path = "semantic/contracts/host_control.rs"]
mod host_control;
