//! The 14 CHAIN checkpoints include values visible only between actions.
//! Read the live ledger at entry changes and AST completion in a second
//! disposable execution. All operations continue to the underlying ledger.
use super::*;
use base::{
    ExecSession, GasMeter, Ledger, TxView,
    action::ExecFrom,
    params::ParamTable,
    state::{StateLayer, StateRead},
    tx_view::{Env, LogEntry},
    types::Transaction,
};
use engine::{ExecutionConfig, TrialOutcome};
use sys::{Rerr, Ret};
use vmwire::rt::{Bytecode::*, SpaceCap};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Point {
    holdings: [u64; 3],
    revision: u64,
    status: [Option<u8>; 4],
}
#[derive(Clone, Copy)]
struct Actors {
    a: ContractAddress,
    b: ContractAddress,
    f: Address,
}
impl Actors {
    fn read(&self, ledger: &dyn StateRead) -> Point {
        let core = CoreStateRead::wrap(ledger);
        let vm = state::VMStateRead::wrap(ledger);
        let holdings = [self.a.to_addr(), self.b.to_addr(), self.f].map(|owner| {
            core.balance_hac(&owner)
                .unwrap()
                .to_zhu_u64_exact()
                .unwrap()
        });
        let revision = vm.contract(&self.b).unwrap().unwrap().metas.revision.uint();
        let status = [
            (self.b, b'k'),
            (self.b, b'd'),
            (self.a, b'p'),
            (self.a, b'd'),
        ]
        .map(|(owner, key)| {
            match vm
                .status_get(&SpaceCap::new(0), &owner, &Value::Bytes(vec![key]))
                .unwrap()
            {
                Value::U8(n) => Some(n),
                Value::Nil => None,
                other => panic!("expected U8 status {other:?}"),
            }
        });
        Point {
            holdings,
            revision: revision.into(),
            status,
        }
    }
}
struct Watch<'a> {
    inner: &'a mut dyn Ledger,
    actors: Actors,
    trace: Vec<(&'static str, Point)>,
}
impl Watch<'_> {
    fn save(&mut self, stage: &'static str) {
        let point = self.actors.read(self.inner.layer());
        if self.trace.last() != Some(&(stage, point.clone())) {
            self.trace.push((stage, point));
        }
    }
}
impl TxView for Watch<'_> {
    fn env(&self) -> &Env {
        self.inner.env()
    }
    fn params(&self) -> &ParamTable {
        self.inner.params()
    }
    fn logs(&self) -> &[LogEntry] {
        self.inner.logs()
    }
    fn exec_from(&self) -> ExecFrom {
        self.inner.exec_from()
    }
    fn fee_purity_checked(&self) -> Ret<u64> {
        self.inner.fee_purity_checked()
    }
}
impl Ledger for Watch<'_> {
    fn layer(&mut self) -> &mut dyn StateLayer {
        self.inner.layer()
    }
    fn begin_ast(&mut self) -> Rerr {
        self.inner.begin_ast()
    }
    fn end_ast(&mut self, commit: bool) -> Rerr {
        self.inner.end_ast(commit)?;
        self.save(if commit { "merge" } else { "restore" });
        Ok(())
    }
    fn emit_log(&mut self, topic: &str, data: &[u8]) {
        self.inner.emit_log(topic, data)
    }
    fn receipt_features(&self) -> base::receipt::Features {
        self.inner.receipt_features()
    }
    fn record_event(&mut self, event: base::receipt::Record) {
        self.inner.record_event(event)
    }
    fn set_exec_from(&mut self, f: ExecFrom) {
        self.inner.set_exec_from(f);
        self.save("entry");
    }
    fn check_sign(&mut self, a: &Address) -> Rerr {
        self.inner.check_sign(a)
    }
    fn check_sign_data(&mut self, a: &Address) -> Rerr {
        self.inner.check_sign_data(a)
    }
}
pub(super) fn capture(
    w: &World,
    start: &Snap,
    update: &Tx,
    payment: &Tx,
    prior: bool,
) -> Vec<(&'static str, Point)> {
    let actors = Actors {
        a: w.c(3),
        b: w.c(4),
        f: w.o,
    };
    let confirmed;
    let parent = if prior {
        confirmed = w.chain.block(start, std::slice::from_ref(update)).unwrap();
        &confirmed
    } else {
        start
    };
    let block = w.chain.candidate(parent, std::slice::from_ref(payment));
    let mut trial = w
        .chain
        .engine
        .begin_candidate_trial(parent.clone(), &block.block().txs[0], NOW)
        .unwrap();
    if !prior {
        assert!(matches!(
            trial.try_tx(update).unwrap(),
            TrialOutcome::Applied(_)
        ));
    }
    let Transaction::Standard(body) = payment.tx() else {
        unreachable!()
    };
    trial
        .with_draft(payment, 99, None, |ledger, _, machine| {
            let mut watch = Watch {
                inner: ledger,
                actors,
                trace: vec![("parent", actors.read(&reader(start)))],
            };
            watch.save("upgrade");
            let mut meter = GasMeter::unstarted();
            let result = protocol::exec::execute_standard_with_rules(
                body,
                &mut ExecSession::new(&mut watch, &mut meter, machine),
                mainnet::Mainnet.tx_rules(),
                Some(if prior { 1 } else { 2 }),
            );
            if let Err(e) = result {
                assert!(e.msg.contains(".Deferred return error code 1"), "{e:?}");
            }
            Ok(watch.trace)
        })
        .unwrap()
}

pub(super) fn check(
    w: &World,
    id: &str,
    mut history: Vec<(&'static str, Point)>,
    head: &Snap,
    t: &Report,
) {
    let actors = Actors {
        a: w.c(3),
        b: w.c(4),
        f: w.o,
    };
    history.push(("head", actors.read(&reader(head))));
    let registers: Vec<_> = sites(t, NTCTL as u8)
        .filter(|(f, site)| f.code[site.pc + 1] == 1)
        .map(|(frame, site)| {
            assert_eq!(reply(site), Some(&Value::Nil));
            if frame.sites.iter().any(|s| frame.code[s.pc] == SPUT as u8) {
                "A"
            } else {
                "B"
            }
        })
        .collect();
    assert_eq!(registers, ["A", "B"]);
    let callbacks = sites(t, SPUT as u8)
        .filter(|(_, s)| s.operands.iter().any(|v| v == &Value::Bytes(vec![b'd'])))
        .count();
    assert_eq!(callbacks, if id == "CHAIN-038" { 0 } else { 2 });
    let rows = table(include_str!("../../../semantics/hvm/checkpoints.tsv"));
    assert_eq!(rows.len(), 14);
    let mut pos = 0;
    for r in rows.iter().filter(|r| r[0] == id) {
        let step = num(r[1]);
        let stage = match (id, step) {
            (_, 0) => "parent",
            (_, 1) => "upgrade",
            ("CHAIN-038", 5) => "restore",
            ("CHAIN-038", 6) | (_, 8) => "head",
            (_, 5) => "merge",
            _ => "entry",
        };
        let expected = Point {
            holdings: [num(r[3]) * HAC, num(r[4]) * HAC, num(r[5])],
            revision: num(r[6]),
            status: std::array::from_fn(|i| (r[7 + i] != "∅").then(|| num(r[7 + i]) as u8)),
        };
        let found = history[pos..]
            .iter()
            .position(|(s, p)| *s == stage && *p == expected)
            .unwrap_or_else(|| panic!("missing {stage} at {id}.{step}: {history:?}"));
        pos += found + 1;
        let pending = match (id, step) {
            ("CHAIN-038", _) => &registers[..0],
            (_, 3 | 6) => &registers[..1],
            (_, 4 | 5) => &registers[..2],
            _ => &registers[..0],
        };
        let next = format!(
            "[{}]",
            pending.iter().copied().rev().collect::<Vec<_>>().join(",")
        );
        assert_eq!(r[11], next);
        note(format!(
            "{id}.checkpoint.{step} {stage} {expected:?}, pending {next} inferred from registrations and observed drain"
        ));
    }
}
