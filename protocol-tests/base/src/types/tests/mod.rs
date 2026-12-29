//! Byte compatibility tests use a small action enum and prelude to avoid a
//! dependency on the higher-level protocol crate. See fixtures for provenance.

mod blocks;
mod fees;
mod signing;
mod transactions;
mod views;

use super::*;
use crate::ActionConf;
use field::{
    AddrOrList, Address, Amount, Decode, Encode, Hash, Reader, Sign, Timestamp, UNIT_SHUO,
};
use sys::{codes, errc, Rerr, Ret};

use crate::action::{resolve_ptr, ActScope, ActionWire};
use crate::registry::sys_block_hasher;
use fixtures::{genesis as fx_genesis, tx as fx_tx, wire_amount as fx_wa};
use fixtures::{hex_decode, hex_encode};
use std::sync::Arc;
use sys::Account;

use super::transaction::sort_addresses;

/// Big-endian array builder for fixed-size test constants.
fn fixed_arr<const N: usize>(bytes: &[u8]) -> [u8; N] {
    let mut out = [0u8; N];
    out.copy_from_slice(bytes);
    out
}

fn scriptmh_addr(n: u8) -> Address {
    let mut raw = [0u8; 21];
    raw[0] = 5;
    raw[1..].copy_from_slice(&[n; 20]);
    Address::from(raw)
}

mod actions;
mod prelude;
use actions::*;
use prelude::TestPreludeTx;
