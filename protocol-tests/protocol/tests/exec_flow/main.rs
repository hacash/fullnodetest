#![cfg(feature = "execute")]
//! End-to-end execution against the composed protocol action enum.
//! Shared builders below fund a real test ledger and submit signed transactions.

mod admission;
mod alternate;
mod ast;
mod fees;
mod host;
mod tex;
mod wire;

use base::action::ActionConf;
use base::context::TestContext;
use base::runtime::Dispatcher;
use base::tx_view::GasMeter;
use base::types::{StandardTx, TxBuilder, TxProtocol as _, TxSign as _};
use field::{
    AddrOrPtr, Address, Amount, BytesW1, BytesW2, Decode as _, Encode as _, Fold64, Hash, ListW1,
    Uint1, Uint2,
};
use sys::Rerr;

use protocol::action_sets::{Ast, Guards, Tex, Transfers};
use protocol::guard::{Blob, Message, RequiredSigners};
use protocol::prelude::PreludeNoAction;
use protocol::tex::{TexCell, TexCellExecute, TexCellRepeat};
use protocol::transfer::{TransferHacFrom, TransferHacTo};

protocol::compose_actions! {
    groups: [Transfers, Guards, Tex, Ast],
    exec_params: protocol::exec::exec_params,
    enum: Action,
    bindings: ActionBinding,
    host_decode_error: host::decode_error,
    items: {
        action Extra9Probe scope = CALL,
        action CallOnlyProbe scope = CALL_ONLY,
    },
}

// --- test-local actions ------------------------------------------------------

/// Extra9-tier probe (test-local, kind 0x0501): `execute` returns the
/// encoded-size gas and touches no state — the e2e carrier for the x9
/// settlement law (spec 8.4).
#[action_derive::action(kind = 0x0501, tx_min = 1, scope = CALL, extra9 = true)]
pub struct Extra9Probe {
    pub marker: Uint1,
}

#[cfg(feature = "execute")]
impl base::action::ActionExec for Extra9Probe {
    fn execute(&self, _ctx: &mut dyn base::ledger::Ledger) -> sys::Ret<base::action::ActOut> {
        Ok(base::action::ActOut {
            gas: field::Encode::size(self) as u32,
            ret: vec![self.marker.uint()],
            op: None,
        })
    }
}

#[action_derive::action(kind = 0x0701, tx_min = 3, scope = CALL_ONLY)]
pub struct CallOnlyProbe {}
impl base::ActionExec for CallOnlyProbe {
    fn execute(&self, ctx: &mut dyn base::Ledger) -> sys::Ret<base::ActOut> {
        Ok(base::ActOut {
            gas: self.size() as u32,
            ret: ctx.env().height.to_be_bytes().to_vec(),
            op: None,
        })
    }
}

// --- helpers ----------------------------------------------------------------

fn acc(n: u8) -> sys::Account {
    sys::Account::create_by_secret_key_value([n; 32]).unwrap()
}

fn addr_of(a: &sys::Account) -> Address {
    Address::from(*a.address())
}

fn params() -> protocol::params::ProtocolParams {
    protocol::params::ProtocolParams::default()
}

/// A context with the param section injected, height 1, tx type 3, `main`
/// as the tx main and `fund_zhu` zhu credited to it. The meter starts
/// UNSTARTED (the type-3 init starts it; type-1/2 run unstarted).
fn flow_ctx(main: &Address, fund_zhu: u64) -> TestContext {
    let mut ctx = TestContext::new(
        chain_policy::ChainPolicy::from_bits(
            fixtures::ADDRESS_VERSIONS,
            chain_policy::Signer::ReservedLow32(0),
        )
        .unwrap(),
    );
    ctx.env.height = 1;
    ctx.env.tx.ty = 3;
    ctx.env.tx.main = *main;
    let mut table = base::params::ParamTable::new();
    table.put(params()).unwrap();
    ctx.params = table;
    ctx.gas = GasMeter::unstarted();
    if fund_zhu > 0 {
        // E-T3: mainnet legs move the OLD-layout composite balance record.
        base::corestate::hac_add(ctx.layer(), main, &Amount::zhu(fund_zhu)).unwrap();
    }
    ctx
}

fn balance(ctx: &mut TestContext, addr: &Address) -> Amount {
    // E-T3: the hac segment of the composite record (old layout).
    base::corestate::CoreState::wrap(ctx.layer())
        .balance(addr)
        .unwrap()
        .map(|b| b.hacash)
        .unwrap_or_default()
}

fn fund(ctx: &mut TestContext, addr: &Address, zhu: u64) {
    base::corestate::hac_add(ctx.layer(), addr, &Amount::zhu(zhu)).unwrap();
}

/// Build a type-`ty` transaction from `actions`, signed exactly by `signers`
/// (mechanical `fill_sign_account`), with the given fee and gas_max byte.
fn build_tx<A: base::ActionConf + Clone>(
    ty: u8,
    main: &Address,
    fee: Amount,
    gas_max: u8,
    actions: Vec<A>,
    signers: &[&sys::Account],
) -> StandardTx<A> {
    let mut b = TxBuilder::<A, PreludeNoAction>::standard(ty, *main, fee).unwrap();
    for act in actions {
        b.push_action(act).unwrap();
    }
    if gas_max != 0 {
        b.set_gas_max(gas_max).unwrap();
    }
    let mut got_main = false;
    for acc in signers {
        if acc.address() == main.as_bytes() {
            got_main = true;
        }
        b.fill_sign_account(
            acc,
            &chain_policy::ChainPolicy::from_bits(35, chain_policy::Signer::ReservedLow32(0))
                .unwrap(),
        )
        .unwrap();
    }
    assert!(got_main, "the tx main must always sign");
    match b.build() {
        base::types::Transaction::Standard(tx) => tx,
        _ => unreachable!("standard builder yields a standard tx"),
    }
}

/// Run the standard flow.
fn run_flow(tx: &StandardTx<Action>, ctx: &mut TestContext) -> Rerr {
    // The engine derives the tx env slice from the transaction itself (old
    // apply loop): main, the address table (Ptr slots), type and fee.
    ctx.env.tx.main = tx.main();
    ctx.env.tx.addrs = tx.addrs();
    ctx.env.tx.ty = tx.ty();
    ctx.env.tx.fee = tx.fee().clone();
    let mut session = ctx.session();
    protocol::exec::execute_standard(tx, &mut session)
}

fn message(data: &[u8]) -> Action {
    Action::Message(Message {
        data: BytesW1::from(data.to_vec()).unwrap(),
    })
}

fn blob(data: &[u8]) -> Action {
    Action::Blob(Blob {
        data: BytesW2::from(data.to_vec()).unwrap(),
    })
}
