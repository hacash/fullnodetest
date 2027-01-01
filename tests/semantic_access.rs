//! Full Ext-A and call gate matrices at the 22 frozen execution sites.
#[path = "semantic/ledger/common.rs"]
mod common;
#[path = "semantic/meter.rs"]
mod meter;
#[path = "semantic/support.rs"]
mod s;
#[path = "semantic/ledger/validation.rs"]
mod validation;
use common::*;
use field::{
    AddrOrPtr, Address, Amount, BytesW1, BytesW2, DiamondName, DiamondNameListMax200, Encode,
};
use s::*;
use validation::*;
use vmwire::rt::{
    Bytecode::*, CodeStuff, ContractAbstCall, ContractAbstCallList, ContractAddrListW1,
    ContractAddress, ContractSto, ContractUserFunc, ContractUserFuncList, FuncArgvTypes, Value,
    ValueTy,
};
macro_rules! op{($($b:expr),* $(,)?)=>{vec![$($b as u8),*]}}
const H0: u64 = 900_000;
const LOOKUP: u8 = 90;
const PROBE: u8 = 80;
const VIA: u8 = 81;
#[path = "semantic/access/sites.rs"]
mod sites;
use sites::*;
#[path = "semantic/access/calls.rs"]
mod calls;
#[path = "semantic/access/hosts.rs"]
mod hosts;
#[path = "semantic/access/topology.rs"]
mod topology;
