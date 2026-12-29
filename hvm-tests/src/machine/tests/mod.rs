use super::*;
use crate::contract_vm::{
    contract_protocol_cost_min, read_block_contract_storage_snapshot, ContractMainCallLeg,
    ContractStorageFreeBytes, CONTRACT_DEPLOY_CHARGE_OVERHEAD_BYTES,
};
use crate::gas::GasExtra;
use crate::state::VMState;
use base::action::ExecFrom;
use base::context::TestContext;
use base::corestate::hac_add;
use base::corestate::CoreState;
use base::state::StateRead;
use base::tx_view::ExecMode;
use field::Encode as _;
use field::{Address, Amount, BytesW2, Uint1};
use field::{Fixed1, Fixed2, Fixed3, Fixed4, Uint2, Uint4, UNIT_238};
use std::sync::Arc;
use vmwire::contract::{ContractDeploy, ContractUpdate, P2SHScriptProve};
use vmwire::rt::contract::{AbstCall, ContractSto};
use vmwire::rt::{Bytecode, CodeConf, CodeStuff, ContractAddress, GasTable, SpaceCap, Value};
use vmwire::rt::{ContractAddrListW1, MerkelStuffs, PosiHash, ValueTy};

fn main_addr() -> Address {
    let mut bytes = [0u8; Address::SIZE];
    bytes[20] = 1;
    Address::from(bytes)
}

fn caddr_bytes(n: u8) -> Address {
    let mut raw = [0u8; Address::SIZE];
    raw[0] = 1u8;
    raw[1] = n;
    Address::from(raw)
}

fn func(
    sign: [u8; 4],
    params: Vec<ValueTy>,
    out: Option<ValueTy>,
    body: &[u8],
) -> vmwire::rt::ContractUserFunc {
    vmwire::rt::ContractUserFunc {
        sign: Fixed4::from(sign),
        mark: Fixed3::default(),
        fncnf: Fixed1::from([0u8]),
        pmdf: vmwire::rt::FuncArgvTypes::from_types(out, params).unwrap(),
        code_stuff: CodeStuff {
            conf: Uint1::from(0u8),
            data: BytesW2::from(body.to_vec()).unwrap(),
        },
    }
}

fn abstfunc(sel: u8, body: &[u8]) -> vmwire::rt::ContractAbstCall {
    vmwire::rt::ContractAbstCall {
        sign: Fixed1::from([sel]),
        mark: Fixed2::default(),
        fncnf: Fixed1::from([0u8]),
        code_stuff: CodeStuff {
            conf: Uint1::from(0u8),
            data: BytesW2::from(body.to_vec()).unwrap(),
        },
    }
}

fn priced_ctx() -> TestContext {
    use crate::contract_vm::VmFeePurityParams;
    let mut ctx = TestContext::new(crate::test_address_policy());
    ctx.env.tx.main = main_addr();
    ctx.env.tx.ty = base::types::TX_TYPE_3;
    ctx.env.height = 100;
    ctx.params
        .put(VmFeePurityParams {
            initial_floor: 50_000_000_000,
            reductions: Vec::new(),
        })
        .unwrap();
    ctx.params
        .put(crate::contract_vm::ContractStorageFeeParams::disabled())
        .unwrap();
    ctx
}

fn sync_ctx() -> TestContext {
    let mut ctx = priced_ctx();
    ctx.env.mode = ExecMode::Sync;
    ctx
}

fn test_config() -> Arc<HvmConfig> {
    config_with_cap(SpaceCap::new(0))
}

fn config_with_cap(cap: SpaceCap) -> Arc<HvmConfig> {
    HvmConfig::standalone(
        cap,
        GasExtra::default(),
        vmwire::rt::GasTable::new(0),
        crate::Builtin,
        crate::test_address_policy(),
    )
    .unwrap()
}

fn machine() -> Machine {
    test_config().create_vm()
}

fn deploy_req(
    nonce: u32,
    sto: vmwire::rt::ContractSto,
    cost: Amount,
    argv: Vec<u8>,
) -> ContractDeploy {
    ContractDeploy {
        marks: Fixed4::default(),
        protocol_cost: cost,
        nonce: Uint4::from(nonce),
        construct_argv: BytesW2::from(argv).unwrap(),
        contract: sto,
    }
}

mod config;
mod contracts;
mod extension;
mod fees;
mod hooks;

/// Eight pushes fit within the first 20-byte fee unit. The implicit POPs
/// make the executable larger, so the fee must use the original payload.
fn ir_gas_vectors() -> (Vec<u8>, Vec<u8>) {
    let ir = [[0x20, 0x00].repeat(8), vec![0xef]].concat();
    let bytes = [[0x20, 0x00, 0x42].repeat(8), vec![0xef]].concat();
    let gas = GasExtra::default();
    assert_ne!(
        gas.ir_format_bytes(ir.len()),
        gas.ir_format_bytes(bytes.len())
    );
    (ir, bytes)
}

fn contract_deploy(vm: &mut Machine, ctx: &mut TestContext, req: ContractDeploy) -> sys::Rerr {
    let (ledger, gas) = ctx.split();
    let addr = ContractAddress::calculate(
        &ledger.env.tx.main,
        &req.nonce,
        &crate::test_address_policy(),
    )
    .unwrap();
    vm.contract_deploy(ledger, gas, &req, addr)
}
fn contract_update(vm: &mut Machine, ctx: &mut TestContext, req: ContractUpdate) -> sys::Rerr {
    let (ledger, gas) = ctx.split();
    vm.contract_update(ledger, gas, &req)
}
fn execute_main_call(
    vm: &mut Machine,
    ctx: &mut TestContext,
    req: ContractMainCallLeg,
) -> sys::Rerr {
    let (ledger, gas) = ctx.split();
    vm.execute_main_call(ledger, gas, req)
}
fn hook_vm(
    vm: &mut Machine,
    ctx: &mut TestContext,
    transfer: base::ResolvedTransfer,
    side: HookSide,
) -> sys::Ret<u64> {
    let before = ctx.gas().used();
    let (ledger, gas) = ctx.split();
    vm.entry(ledger, gas)
        .run_transfer_hook(&transfer, side, None)?;
    Ok((ctx.gas().used() - before) as u64)
}
