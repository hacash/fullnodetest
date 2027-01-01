//! Observe intermediate writes before the outer transaction rolls them back.
use super::*;
use base::action::{ActOut, ActionExec, ExecFrom, TransferAsset};
use base::context::TestContext;
use base::corestate::{balance_key, hac_add};
use base::exec_session::ExecSession;
use base::params::ParamTable;
use base::tx_view::{Env, ExecMode, GasMeter, LogEntry, TxView};
use base::types::{TransactionView, TxRef};
use base::Ledger;
use field::{AddrOrList, Uint12};
use protocol::receipt::{self, EventData, Record};
use sys::{Error, Rerr};

impl ActionExec for Probe {
    fn execute(&self, _: &mut dyn Ledger) -> Ret<ActOut> {
        if self.0 == 42 {
            return Err(Error::revert("action failed"));
        }
        Ok(ActOut::none())
    }
}

impl base::ActionDispatch for Probe {
    type TxExt = ();
    fn dispatch(&self, s: &mut ExecSession<'_, ()>) -> Ret<ActOut> {
        self.execute(s.ledger_mut())
    }
}

// Keep TestContext's ledger and gas behavior while observing fee receipts.
struct Recorder {
    ctx: TestContext,
    events: Vec<Record>,
}
impl TxView for Recorder {
    fn env(&self) -> &Env {
        self.ctx.env()
    }
    fn params(&self) -> &ParamTable {
        self.ctx.params()
    }
    fn logs(&self) -> &[LogEntry] {
        self.ctx.logs()
    }
    fn exec_from(&self) -> ExecFrom {
        self.ctx.exec_from()
    }
}
impl Ledger for Recorder {
    fn layer(&mut self) -> &mut dyn StateLayer {
        self.ctx.layer()
    }
    fn begin_ast(&mut self) -> Rerr {
        self.ctx.begin_ast()
    }
    fn end_ast(&mut self, commit: bool) -> Rerr {
        self.ctx.end_ast(commit)
    }
    fn emit_log(&mut self, t: &str, b: &[u8]) {
        self.ctx.emit_log(t, b)
    }
    fn set_exec_from(&mut self, f: ExecFrom) {
        self.ctx.set_exec_from(f)
    }
    fn check_sign(&mut self, a: &Address) -> Rerr {
        self.ctx.check_sign(a)
    }
    fn receipt_features(&self) -> receipt::Features {
        receipt::Features::from_groups([receipt::FEE, receipt::BURN])
    }
    fn record_event(&mut self, e: Record) {
        self.events.push(e)
    }
}

type Sealed = TxRef<Probe, DefaultPreludeTx>;
fn transaction(ty: u8, fee: Amount, kind: u16) -> Sealed {
    let mut builder = TxBuilder::standard(ty, address(1), fee).unwrap();
    builder
        .set_addrlist(AddrOrList::from_list(vec![address(1), address(2), address(1)]).unwrap())
        .unwrap();
    if ty == 3 {
        builder.set_gas_max(99).unwrap();
    }
    builder.push_action(Probe(kind)).unwrap();
    builder
        .finalize(
            chain_policy::ChainPolicy::from_bits(
                fixtures::ADDRESS_VERSIONS,
                chain_policy::Signer::ReservedLow32(0),
            )
            .unwrap()
            .context(),
        )
        .unwrap()
}

impl Recorder {
    fn new(tx: &Sealed, funded: u64) -> Self {
        let mut ctx = TestContext::new(
            chain_policy::ChainPolicy::from_bits(
                fixtures::ADDRESS_VERSIONS,
                chain_policy::Signer::ReservedLow32(0),
            )
            .unwrap(),
        );
        ctx.env.mode = ExecMode::Sync;
        ctx.env.height = 1;
        ctx.env.tx.ty = tx.tx().ty();
        ctx.env.tx.main = address(1);
        ctx.env.tx.fee = tx.tx().fee().clone();
        // Deliberately different. Top-level req_sign must read the transaction.
        ctx.env.tx.addrs = vec![address(8); 4];
        ctx.gas = GasMeter::unstarted();
        ctx.params.put(protocol::ProtocolParams::default()).unwrap();
        if funded != 0 {
            hac_add(ctx.layer(), &address(1), &Amount::zhu(funded)).unwrap();
        }
        Self {
            ctx,
            events: Vec::new(),
        }
    }
    fn run(&mut self, tx: &Sealed) -> Rerr {
        let TransactionView::Standard(view) = tx.transaction_view() else {
            unreachable!()
        };
        let mut meter = GasMeter::unstarted();
        let mut ext = ();
        let mut session = ExecSession::new(self, &mut meter, &mut ext);
        protocol::exec::execute_trusted_standard(view, &mut session)
    }
    fn balance(&mut self) -> Amount {
        CoreState::wrap(self.layer())
            .balance(&address(1))
            .unwrap()
            .unwrap()
            .hacash
    }
}

#[test]
fn receipt_order_and_rounding_of_paid_received_and_burned_amounts() {
    for ty in 1..=3 {
        for kind in [1, 17, 40] {
            let paid = Amount::unit238(19);
            let tx = transaction(ty, paid.clone(), kind);
            let mut r = Recorder::new(&tx, 1_000_000_000);
            EXTRAS.with_borrow_mut(Vec::clear);
            r.run(&tx).unwrap();
            let calls = EXTRAS.with_borrow_mut(std::mem::take);
            // Legacy accounting, TEX observation, burn and receipt. Type 3
            // observes TEX and the post-execution surcharge only.
            assert_eq!(calls, vec![kind; if ty == 3 { 2 } else { 4 }]);
            let mut events = Vec::new();
            let discount = ty < 3 && kind == 17;
            let received = if discount {
                paid.unit_sub(1).unwrap()
            } else {
                paid.clone()
            };
            if discount {
                events.push(EventData::Burn {
                    owner: address(1),
                    asset: TransferAsset::Hac(Amount::from_unit_byte(237, vec![171]).unwrap()),
                    kind: receipt::BURN_LEGACY_FEE_KIND,
                });
            }
            events.push(EventData::Fee {
                payer: address(1),
                paid: paid.clone(),
                received,
            });
            assert_eq!(
                r.events,
                events.into_iter().map(Record::from).collect::<Vec<_>>()
            );
            // Each value is truncated separately. floor(19 - 1.9) is 17.
            assert_eq!(
                protocol::exec::totals_of(&mut r).unwrap(),
                if discount {
                    [19, 1, 17, 0]
                } else {
                    [19, 19, 0, 0]
                }
            );
            assert_eq!(r.balance(), Amount::unit238(100_000_000_000 - 19));
        }
    }
}

#[test]
fn overflow_preserves_exact_prior_writes_and_outer_rollback() {
    let tx = transaction(2, Amount::zhu(2), 17);
    let max = Uint12::from_checked((1u128 << 96) - 1).unwrap();
    for (field, name) in [
        "tx_fee_pay_total_238",
        "tx_fee_got_total_238",
        "legacy_tx_extra9_burn_238",
    ]
    .into_iter()
    .enumerate()
    {
        let mut r = Recorder::new(&tx, 10);
        let mut initial = BaseTotal::default();
        match field {
            0 => initial.tx_fee_pay_total_238 = max,
            1 => initial.tx_fee_got_total_238 = max,
            _ => initial.tx_fee_burn90_238 = max,
        }
        CoreState::wrap(r.layer()).set_base_total(&initial);
        let cp = r.ctx.checkpoint();
        assert_eq!(r.run(&tx), Err(Error::fault(format!("{name} overflow"))));
        assert!(r.events.is_empty());
        let mut expected = initial.clone();
        if field == 2 {
            expected.tx_fee_pay_total_238 = Uint12::from(200);
            expected.tx_fee_got_total_238 = Uint12::from(20);
        }
        assert_eq!(
            r.layer().get(&base_total_key()).unwrap().unwrap(),
            expected.encode()
        );
        assert_eq!(r.balance(), Amount::zhu(if field == 2 { 8 } else { 10 }));
        assert_eq!(
            protocol::exec::tx_height_of(&mut r, &tx.id()).unwrap(),
            Some(1)
        );
        r.ctx.rollback_to(cp).unwrap();
        assert_eq!(
            r.layer().get(&base_total_key()).unwrap().unwrap(),
            initial.encode()
        );
        assert_eq!(r.balance(), Amount::zhu(10));
        assert_eq!(
            protocol::exec::tx_height_of(&mut r, &tx.id()).unwrap(),
            None
        );
    }
}

#[test]
fn insufficient_gas_escrow_faults_before_the_reverting_action() {
    let tx = transaction(3, Amount::zhu(2), 42);
    let mut recorder = Recorder::new(&tx, 1);
    let error = recorder.run(&tx).unwrap_err();
    assert!(
        error.is_fault() && error.msg.contains("insufficient"),
        "{error:?}"
    );
    assert!(recorder.events.is_empty());
    assert_eq!(recorder.balance(), Amount::zhu(1));
}

#[test]
fn failing_action_address_or_final_debit_cannot_emit_fee_or_burn() {
    for kind in [41, 42, 17] {
        let tx = transaction(2, Amount::zhu(2), kind);
        let mut r = Recorder::new(&tx, 1);
        let balance = r.layer().get(&balance_key(&address(1))).unwrap();
        let cp = r.ctx.checkpoint();
        let e = r.run(&tx).unwrap_err();
        match kind {
            41 => assert_eq!(e.msg, "addr ptr index 3 out of range"),
            42 => assert_eq!(e, Error::fault("action failed")),
            _ => assert!(e.is_fault() && e.msg.contains("insufficient")),
        }
        assert!(r.events.is_empty());
        assert_eq!(r.layer().get(&balance_key(&address(1))).unwrap(), balance);
        assert_eq!(
            protocol::exec::totals_of(&mut r).unwrap(),
            [200, if kind == 17 { 20 } else { 200 }, 0, 0]
        );
        r.ctx.rollback_to(cp).unwrap();
        assert_eq!(r.layer().get(&base_total_key()).unwrap(), None);
        assert_eq!(
            protocol::exec::tx_height_of(&mut r, &tx.id()).unwrap(),
            None
        );
    }
}

#[test]
fn fee_conversion_failure_precedes_total_decode_and_action() {
    let fee = Amount::from_unit_byte(238, vec![1; 17]).unwrap();
    let tx = transaction(2, fee.clone(), 42);
    let mut r = Recorder::new(&tx, 10);
    r.layer().set(&base_total_key(), vec![7]);
    EXTRAS.with_borrow_mut(Vec::clear);
    assert_eq!(r.run(&tx).unwrap_err(), fee.to_238_u64().unwrap_err());
    assert!(EXTRAS.with_borrow(Vec::is_empty));
    assert!(r.events.is_empty());
    assert_eq!(r.layer().get(&base_total_key()).unwrap(), Some(vec![7]));
    assert_eq!(
        protocol::exec::tx_height_of(&mut r, &tx.id()).unwrap(),
        Some(1)
    );
}
