use crate::contract::FnObj;
use crate::machine::{entry_error, merge_entry_errors, EntryRequest, Runtime, VmEntry};
use crate::math::*;
use std::collections::BTreeMap;
use std::sync::Arc;
use vmwire::rt::{NativeCtl, NativeEnv, NativeFunc};

use crate::rt::{
    AbstCall, Bytecode, CodeType, CompoItem, ContractAddress, ContractSto, EntryKind, ExecCtx,
    FrameBindings, FuncArgvTypes, GasTable, ItrErr, ItrErrCode, SpaceCap, Value, ValueTy,
};
use base::action::ExecFrom;
use base::ledger::Ledger;
use field::Address;
use field::Encode as _;
use sys::Ret;
use vmwire::rt::callsite::EffectMode;
use vmwire::rt::verify;

use crate::gas::GasExtra;
use crate::hosts::{ExtPolicy, ExtSpec, HostFrame, HostTable};
use crate::state::VMState;

use crate::testutil::{FakeBridge, Reply};
use base::context::TestContext;
use std::sync::Arc as StdArc;
use vmwire::rt::CallTarget;

fn arc(bytes: &[u8]) -> Arc<Vec<u8>> {
    Arc::new(bytes.to_vec())
}

struct TestHost {
    ctx: TestContext,
    bridge: StdArc<FakeBridge>,
    cap: SpaceCap,
    gst: GasExtra,
    table: GasTable,
    addr: Address,
    runtime: Runtime,
    height: u64,
    flags: base::upgrade::UpgradeFlags,
}

impl TestHost {
    fn entry(&mut self) -> VmEntry<'_> {
        self.ctx.env.flags = self.flags;
        self.ctx.env.height = self.height;
        let (ledger, gas) = self.ctx.split();
        let mut entry = VmEntry::transaction(
            ledger,
            gas,
            self.bridge.as_ref(),
            &self.cap,
            &self.gst,
            &self.table,
            &mut self.runtime,
            &crate::backend::builtin_drive,
        );
        entry.context_override_for_test(self.addr);
        entry
    }
}

fn run_body(
    host: &mut TestHost,
    codes: Arc<Vec<u8>>,
    param: Option<Value>,
    effect: EffectMode,
) -> vmwire::rt::VmrtRes<Value> {
    let bindings = FrameBindings::root(host.addr, Arc::from([]));
    let exec = ExecCtx::new(EntryKind::Main, effect, 0);
    let fnobj = FnObj::plain(CodeType::Bytecode, codes, 0, None);
    host.entry()
        .run_program(exec, bindings, &fnobj, None, param)
}

fn contract_addr() -> Address {
    let mut raw = [0u8; field::Address::SIZE];
    raw[0] = 1u8;
    raw[1] = 7;
    Address::from(raw)
}

fn mk_host(bridge: StdArc<FakeBridge>) -> TestHost {
    let cap = SpaceCap::new(0);
    TestHost {
        ctx: TestContext::new(crate::test_address_policy()),
        bridge,
        runtime: Runtime::new(&cap, crate::test_address_policy()),
        cap,
        gst: GasExtra::default(),
        table: GasTable::new(0),
        addr: contract_addr(),

        height: 100,
        flags: base::upgrade::UpgradeFlags(0).with(crate::UPGRADE_FITSH_OPCODES),
    }
}

/// Run a raw body under an ABST/contract root bindings (for intent ops
/// that require contract context).
fn run_contract_function(
    host: &mut TestHost,
    codes: Arc<Vec<u8>>,
    param: Option<Value>,
) -> vmwire::rt::VmrtRes<Value> {
    let caddr = ContractAddress::from_addr(host.addr, &crate::test_address_policy()).unwrap();
    let bindings = FrameBindings::contract(caddr, caddr, Arc::from([]));
    let exec = ExecCtx::abst();
    let fnobj = FnObj::plain(CodeType::Bytecode, codes, 0, None);
    host.entry()
        .run_program(exec, bindings, &fnobj, None, param)
}

mod actions;
mod entry;
mod faults;
mod finance;
mod gas;
mod gas_containers;
mod gas_hooks;
mod gas_memory;
mod gas_settlement;
mod gas_storage;
mod instructions;
mod native;
mod user_calls;

fn entry<'a>(
    ctx: &'a mut TestContext,
    bridge: &'a FakeBridge,
    runtime: &'a mut Runtime,
) -> VmEntry<'a> {
    let (ledger, gas) = ctx.split();
    VmEntry::fixture(ledger, gas, bridge, runtime, crate::rt::EntryKind::Main)
}

fn fresh() -> TestContext {
    let mut ctx = TestContext::new(crate::test_address_policy());
    ctx.gas = base::context::GasMeter::new(1_000_000);
    ctx
}
