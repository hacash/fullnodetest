use super::*;
use crate::testutil::FakeBridge;
use base::context::{GasMeter, TestContext};

use vmwire::rt::verify;

pub(super) struct GasTestContext {
    pub(super) ledger: TestContext,
    pub(super) runtime: Runtime,
}

impl std::ops::Deref for GasTestContext {
    type Target = TestContext;

    fn deref(&self) -> &Self::Target {
        &self.ledger
    }
}

impl std::ops::DerefMut for GasTestContext {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.ledger
    }
}

pub(super) fn fresh_ctx(limit: i64) -> GasTestContext {
    let mut ledger = TestContext::new(crate::test_address_policy());
    ledger.gas = GasMeter::new(limit);
    GasTestContext {
        ledger,
        runtime: Runtime::new(&SpaceCap::new(0), crate::test_address_policy()),
    }
}

pub(super) fn gas_contract_addr() -> Address {
    let mut raw = [0u8; field::Address::SIZE];
    raw[0] = 1u8;
    raw[1] = 7;
    Address::from(raw)
}

#[allow(clippy::too_many_arguments)]
pub(super) fn run_code_with(
    ctx: &mut GasTestContext,
    bridge: &FakeBridge,
    cap: SpaceCap,
    gst: GasExtra,
    table: GasTable,
    codes: &[u8],
    effect: EffectMode,
    context: Option<Address>,
) -> vmwire::rt::VmrtRes<Value> {
    let codes = Arc::new(codes.to_vec());
    verify::verify_bytecodes(&codes).unwrap();
    let (ledger, gas) = ctx.ledger.split();
    let mut entry = VmEntry::transaction(
        ledger,
        gas,
        bridge,
        &cap,
        &gst,
        &table,
        &mut ctx.runtime,
        &crate::backend::builtin_drive,
    );
    if let Some(addr) = context {
        entry.context_override_for_test(addr);
    }
    entry.run_raw(codes, None, effect)
}

#[allow(clippy::too_many_arguments)]
pub(super) fn run_code(
    ctx: &mut GasTestContext,
    bridge: &FakeBridge,
    cap: SpaceCap,
    gst: GasExtra,
    codes: &[u8],
    effect: EffectMode,
    context: Option<Address>,
) -> vmwire::rt::VmrtRes<Value> {
    run_code_with(
        ctx,
        bridge,
        cap,
        gst,
        GasTable::new(0),
        codes,
        effect,
        context,
    )
}

pub(super) fn pbuf(bytes: &[u8]) -> Vec<u8> {
    assert!(bytes.len() <= u8::MAX as usize);
    let mut out = Vec::with_capacity(bytes.len() + 2);
    out.push(0x22);
    out.push(bytes.len() as u8);
    out.extend_from_slice(bytes);
    out
}

pub(super) fn put_slot(ctx: &mut GasTestContext, key: &[u8], value: Value, period: u64) {
    let addr = gas_contract_addr();
    let gst = GasExtra::default();
    let cap = SpaceCap::new(0);
    let mut vs = VMState::wrap(ctx.layer());
    vs.snew(
        &gst,
        &cap,
        100,
        &addr,
        Value::Bytes(key.to_vec()),
        value,
        Value::U64(period),
    )
    .unwrap();
}
