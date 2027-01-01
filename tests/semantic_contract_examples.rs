//! Standalone signed controls from FINANCE.md and LIBRARY.md.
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
#[allow(dead_code)]
#[path = "semantic/contracts/images.rs"]
mod images;
use images::*;
#[allow(dead_code)]
#[path = "semantic/contracts/harness.rs"]
mod harness;
use harness::*;
#[path = "semantic/contracts/finance.rs"]
mod finance;
#[path = "semantic/contracts/library.rs"]
mod library;
