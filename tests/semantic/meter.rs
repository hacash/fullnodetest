//! Independent diagnostics for the signed transaction already supplied to Chain::block.
//! Drafts are disposable. They expose pre-rollback work even on failed execution,
//! and cannot publish. The actual verdict must still come from strict block execution.
#![allow(dead_code)]
use crate::s::{Chain, NOW, Snap, Tx};
use base::{ExecSession, GasMeter, types::Transaction};
use engine::{ExecutionConfig, TrialOutcome};
use field::Amount;
use hvm::{
    Builtin, HvmConfig, HvmTx,
    diag::{ExitObservation, VmDiagLevel},
    exec::{Executor, LocalCost, Rules, Run, Stop, Work},
    rt::{GasTable, SpaceCap, Value, VmrtErr, VmrtRes},
};
use mainnet::{CoinbaseTx, Mainnet, MainnetAction};
use std::{cell::RefCell, sync::Arc};

#[derive(Debug)]
pub struct Report {
    /// Compute, resource, storage and transaction-only gas.
    pub cost: [i64; 4],
    pub rebate: i64,
    pub error: Option<sys::Error>,
    pub exit: Option<ExitObservation>,
    pub frames: Vec<Frame>,
}

impl Report {
    pub fn used(&self) -> i64 {
        self.cost.iter().sum()
    }
}

/// The index excludes the prelude. Every earlier transaction must be admissible.
pub fn measure(chain: &Chain, parent: &Snap, txs: &[Tx], index: usize) -> Report {
    observe(chain, parent, txs, index, false, None)
}

/// Additionally observe Builtin's frame boundaries before/after host yields.
/// Uses the same production dispatcher, policy, limits and ledger. No action,
/// instruction, or return value is injected into the signed program.
pub fn trace(chain: &Chain, parent: &Snap, txs: &[Tx], index: usize) -> Report {
    observe(chain, parent, txs, index, true, None)
}

/// Separate MODEL experiment. Host policies come from the model and the
/// transaction still goes through the actual chain action handlers. This cannot
/// affect or replace the strict block execution or its ordinary replay.
pub fn model_trace(
    chain: &Chain,
    parent: &Snap,
    tx: &Tx,
    policies: &[hvm::hosts::HostSpec],
) -> Report {
    observe(
        chain,
        parent,
        std::slice::from_ref(tx),
        0,
        true,
        Some(policies),
    )
}

fn observe(
    chain: &Chain,
    parent: &Snap,
    txs: &[Tx],
    index: usize,
    trace: bool,
    policies: Option<&[hvm::hosts::HostSpec]>,
) -> Report {
    let height = parent.bind().height + 1;
    let coinbase = Tx::from_transaction(
        Transaction::Prelude(CoinbaseTx {
            address: chain.miner,
            reward: Amount::mei(mainnet::params::block_reward_number(height).unwrap()),
            ..Default::default()
        }),
        mainnet::params::address_policy().context(),
    )
    .unwrap();
    let mut trial = chain
        .engine
        .begin_candidate_trial(parent.clone(), &coinbase, NOW + height)
        .unwrap();
    for prior in &txs[..index] {
        if let TrialOutcome::Rejected(e) = trial.try_tx(prior).unwrap() {
            panic!(
                "diagnostic prefix ended before transaction {}: {e:?}",
                index + 1
            );
        }
    }
    let tx = &txs[index];
    let Transaction::Standard(body) = tx.tx() else {
        panic!("expected standard transaction")
    };
    // with_draft needs a running budget to open the ledger. Its sandbox meter
    // is deliberately unused. Standard execution creates the real gas escrow.
    trial
        .with_draft(tx, 57, None, |ledger, _, native| {
            let mut traced;
            let ext = if trace {
                FRAMES.with(|v| v.borrow_mut().clear());
                ORDINAL.set(0);
                traced = HvmTx::new(tracing_config(ledger, policies)?);
                &mut traced
            } else {
                native
            };
            let spy = ext.observe();
            ext.set_diag_level(VmDiagLevel::Full);
            let mut meter = GasMeter::unstarted();
            let error = protocol::exec::execute_standard_with_rules(
                body,
                &mut ExecSession::new(ledger, &mut meter, ext),
                Mainnet.tx_rules(),
                Some(index + 1),
            )
            .err();
            let obs = spy.take();
            let g = obs.gas;
            Ok(Report {
                cost: [g.compute, g.resource, g.storage, meter.used() - g.total()],
                rebate: meter.rebated(),
                error,
                exit: obs.exit,
                frames: if trace { FRAMES.take() } else { vec![] },
            })
        })
        .unwrap()
}

#[derive(Debug)]
pub struct Site {
    pub ordinal: usize,
    pub pc: usize,
    pub operands: Vec<Value>,
    /// Absent on a failed host call.
    pub resumed: Option<Vec<Value>>,
}

#[derive(Debug)]
pub struct Frame {
    pub code: Vec<u8>,
    pub initial: Vec<Value>,
    pub sites: Vec<Site>,
    pub returned: Option<Value>,
    pub stopped_pc: usize,
}

// Frame operands can include thread-local VM values. Keep them local to
// this synchronous replay and release them immediately after observation.
thread_local! {
    static ORDINAL: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    static FRAMES: RefCell<Vec<Frame>> = const { RefCell::new(Vec::new()) };
}
struct TraceBuiltin;

impl Executor for TraceBuiltin {
    type Image = usize;

    fn prepare(&self, code: &[u8], rules: &Rules<'_>) -> usize {
        Builtin.prepare(code, rules);
        FRAMES.with_borrow_mut(|v| {
            v.push(Frame {
                code: code.to_vec(),
                initial: Vec::new(),
                sites: Vec::new(),
                returned: None,
                stopped_pc: 0,
            });
            v.len() - 1
        })
    }

    fn resume(
        &self,
        id: &usize,
        work: &mut Work,
        run: &mut Run<'_, impl FnMut(LocalCost) -> VmrtErr>,
    ) -> VmrtRes<Stop> {
        FRAMES.with_borrow_mut(|v| {
            let f = &mut v[*id];
            if let Some(site) = f.sites.last_mut() {
                site.resumed = Some(work.operands().to_vec());
            } else {
                f.initial = work.operands().to_vec();
            }
        });
        let result = Builtin.resume(&(), work, run);
        FRAMES.with_borrow_mut(|v| {
            let f = &mut v[*id];
            f.stopped_pc = work.pc;
            match &result {
                Ok(Stop::Host) => f.sites.push(Site {
                    ordinal: ORDINAL.replace(ORDINAL.get() + 1),
                    pc: work.pc,
                    operands: work.operands().to_vec(),
                    resumed: None,
                }),
                Ok(Stop::Return(value)) => f.returned = Some(value.clone()),
                Err(_) => (),
            }
        });
        result
    }
}

fn tracing_config(
    ledger: &dyn base::Ledger,
    policies: Option<&[hvm::hosts::HostSpec]>,
) -> sys::Ret<Arc<HvmConfig>> {
    let params = ledger.params();
    let proto = params.get_shared::<protocol::params::ProtocolParams>()?;
    let [c, r, s] = mainnet_exec_params::LIMITS.map(|n| proto.decode_gas_budget(n));
    HvmConfig::bind(
        SpaceCap::new(0),
        hvm::gas::GasExtra::new(0, c, r, s),
        GasTable::new(0),
        match policies {
            None => hvm::HostTable::bind_standard(MainnetAction::host_fn)?,
            Some(rows) => hvm::HostTable::bind_interface(
                vmwire::catalog::HostInterface::mainnet(),
                vmwire::catalog::MAINNET,
                rows,
                MainnetAction::host_fn,
            )?,
        },
        TraceBuiltin,
        params,
        ledger.env().address_policy.clone(),
    )
}
