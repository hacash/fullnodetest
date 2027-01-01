//! Narrow local fault injection. Use the same draft, policy, native VM and
//! scheduler as the healthy sibling. Only one dependency fails per run.
use crate::{common::*, s::*};
use base::{
    CoreStateRead, Ledger, TxView,
    action::ExecFrom,
    params::ParamTable,
    state::{StateLayer, StateRead},
    tx_view::{Env, LogEntry},
};
use field::Address;
use sys::{Rerr, Ret};

struct Damaged {
    policy: chain_policy::ChainPolicy,
    key: Vec<u8>,
    reads: std::sync::atomic::AtomicUsize,
}
impl StateRead for Damaged {
    fn decode_context(&self) -> chain_policy::DecodeContext<'_> {
        self.policy.context()
    }
    fn get(&self, key: &[u8]) -> Ret<Option<Vec<u8>>> {
        assert_eq!(key, self.key.as_slice());
        self.reads
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        Err(sys::errc(
            sys::codes::STORAGE_READ_FAILED,
            "local test read",
        ))
    }
}
impl StateLayer for Damaged {
    fn set(&mut self, _: &[u8], _: Vec<u8>) {
        panic!("write before read failure")
    }
    fn del(&mut self, _: &[u8]) {
        panic!("delete before read failure")
    }
}
struct Local<'a> {
    inner: &'a mut dyn Ledger,
    damaged: Damaged,
    read: bool,
    depth: usize,
    attempts: usize,
    events: Vec<base::receipt::Event>,
}
impl TxView for Local<'_> {
    fn env(&self) -> &Env {
        self.inner.env()
    }
    fn params(&self) -> &ParamTable {
        self.inner.params()
    }
    fn exec_from(&self) -> ExecFrom {
        self.inner.exec_from()
    }
    fn logs(&self) -> &[LogEntry] {
        self.inner.logs()
    }
    fn fee_purity_checked(&self) -> Ret<u64> {
        self.inner.fee_purity_checked()
    }
}
impl Ledger for Local<'_> {
    fn layer(&mut self) -> &mut dyn StateLayer {
        if self.depth > 0 && self.read {
            &mut self.damaged
        } else {
            self.inner.layer()
        }
    }
    fn begin_ast(&mut self) -> Rerr {
        self.inner.begin_ast()?;
        self.depth += 1;
        self.attempts += 1;
        Ok(())
    }
    fn end_ast(&mut self, commit: bool) -> Rerr {
        self.inner.end_ast(commit)?;
        self.depth -= 1;
        assert!(!commit, "the chosen condition must fail");
        if self.read {
            Ok(())
        } else {
            Err(sys::Error::fault("local test restore"))
        }
    }
    fn receipt_features(&self) -> base::receipt::Features {
        base::receipt::Features::from_groups([protocol::receipt::GAS_FEE])
    }
    fn record_event(&mut self, rec: base::receipt::Record) {
        self.events
            .push(base::receipt::Event::new(Default::default(), rec));
    }
    fn emit_log(&mut self, topic: &str, data: &[u8]) {
        self.inner.emit_log(topic, data)
    }
    fn set_exec_from(&mut self, f: ExecFrom) {
        self.inner.set_exec_from(f)
    }
    fn check_sign(&mut self, a: &Address) -> Rerr {
        self.inner.check_sign(a)
    }
}
pub fn inject(b: &Book, p: &Snap, tx: &Tx, reading: bool) {
    let base::types::Transaction::Standard(body) = tx.tx() else {
        unreachable!()
    };
    b.chain
        .engine
        .begin_trial(p.clone(), Some(b.mm), NOW)
        .unwrap()
        .with_draft(tx, 72, None, |ledger, _, ext| {
            let mut ctx = Local {
                inner: ledger,
                read: reading,
                depth: 0,
                attempts: 0,
                events: vec![],
                damaged: Damaged {
                    policy: mainnet::params::address_policy(),
                    key: base::corestate::balance_key(&b.bb).to_vec(),
                    reads: 0.into(),
                },
            };
            let mut gas = base::GasMeter::unstarted();
            let spy = ext.observe();
            let error = protocol::exec::execute_standard(
                body,
                &mut base::ExecSession::new(&mut ctx, &mut gas, ext),
            )
            .unwrap_err();
            let vm = spy.take().gas.total();
            note(format!(
                "draft {error:?}, spent {} including {vm} VM",
                gas.used()
            ));
            assert_eq!(ctx.attempts, 1);
            assert_eq!(ctx.depth, 0);
            assert_eq!(gas.used(), 40 + vm);
            assert_eq!(error.is_fatal(), reading);
            assert_eq!(error.kind, sys::ErrorKind::Fault);
            note(if error.is_fatal() {
                "LOCAL-VERDICT ABORT"
            } else {
                "LOCAL-VERDICT REJECT"
            });
            if reading {
                assert_eq!(error.code, 581);
                assert_eq!(vm, 0);
                assert_eq!(ctx.damaged.reads.into_inner(), 1);
            } else {
                assert!(vm > 0);
                assert!(error.msg.contains("local test restore"));
            }
            assert_eq!(
                CoreStateRead::wrap(ledger.layer()).balance_hac(&b.cc)?,
                zhu(0)
            );
            Ok(())
        })
        .unwrap();
    assert_eq!(index(p, tx), None);
}
// The wire has no arbitrary rebate field. Use the real rollback and meter
// around the specified successful call, then discard the outer group.
pub fn rebate(b: &Book, p: &Snap, tx: &Tx, u: &Act, w: &Act) {
    b.chain.engine.begin_trial(p.clone(),Some(b.mm),NOW).unwrap().with_draft(tx,72,None,|ledger,_,ext|{
        let mut gas=base::GasMeter::new(18009);
        let mut session=base::ExecSession::new(ledger,&mut gas,ext);
        base::action_runtime::top(&mut session,u,&[b.aa])?;
        session.gas().rebate(5)?;
        let result:sys::Rerr=session.run_ast(|s|{
            s.run_ast(|s|{
                base::action_runtime::ast(s,w)?;
                s.gas().rebate(4)
            })?;
            s.run_ast(|s|base::action_runtime::ast(s,&interval(H+1,0)).map(|_|()))
        });
        assert!(result.unwrap_err().is_revert());
        session.after_actions()?;
        assert_eq!(gas.rebated(),5);
        note("Payable U registered d, nested W registered e. Closing the failed group retains exactly 5 credits");
        Ok(())
    }).unwrap()
}

// A test-only action supplies the stipulated meter inputs. It has its own
// wire kind and can only run in a draft, never in a Mainnet block.
use base::{
    ActOut, ActScope, ActionConf, ActionDispatch, ActionWire,
    types::{Transaction, TxBuilder},
};
use field::{Decode, Encode};
#[derive(Clone, Debug)]
struct Charge(u8);
impl Encode for Charge {
    fn size(&self) -> usize {
        3
    }
    fn encode_to(&self, out: &mut Vec<u8>) {
        out.extend(Self::KIND.to_be_bytes());
        out.push(self.0);
    }
}
impl<C: Copy> Decode<C> for Charge {
    fn validate(&self, _: C) -> Ret<()> {
        Ok(())
    }
    fn decode(bytes: &[u8], _: C) -> Ret<(Self, usize)> {
        if bytes.len() < 3 || bytes[..2] != Self::KIND.to_be_bytes() {
            return Err(sys::err("meter probe decode"));
        }
        Ok((Self(bytes[2]), 3))
    }
}
impl ActionWire for Charge {
    const NAME: &'static str = "meter_probe";
}
impl ActionConf for Charge {
    const KIND: u16 = 61002;
    const MIN_TX_TYPE: u8 = 3;
    const SCOPE: ActScope = ActScope::TOP;
}
impl ActionDispatch for Charge {
    type TxExt = ();
    fn dispatch(&self, session: &mut base::ExecSession<'_, ()>) -> Ret<ActOut> {
        session.gas().charge(100)?;
        session.gas().rebate(120)?;
        assert_eq!(session.gas().remaining(), 47);
        session.gas().charge(self.0 as i64)?;
        Ok(ActOut::none())
    }
}
pub fn abstract_budget(b: &Book, p: &Snap, over: bool) {
    let fee = field::Amount::unit238(1_000_000);
    let control = signed(
        3,
        &[&b.a],
        &[],
        fee.clone(),
        1,
        NOW - 1,
        vec![pay(b.aa, zhu(1))],
    );
    let healthy = b.chain.block(p, &[control.clone()]).unwrap();
    assert_eq!(zbal(&healthy, b.aa), 10 * ONE - 10_000);
    for &charge in if over { &[48, 47][..] } else { &[0][..] } {
        let mut t =
            TxBuilder::<Charge, mainnet::CoinbaseTx>::standard_by(3, b.aa, fee.clone(), NOW - 1)
                .unwrap();
        let policy = mainnet::params::address_policy();
        t.set_gas_max(1).unwrap();
        t.push_action(Charge(charge)).unwrap();
        t.fill_sign_account(&b.a, &policy).unwrap();
        let Transaction::Standard(body) = t.build() else {
            unreachable!()
        };
        b.chain.engine.begin_trial(p.clone(),Some(b.mm),NOW).unwrap().with_draft(&control,1,None,|ledger,_,_|{
            let mut meter=base::GasMeter::unstarted();
            let mut local=Local{inner:ledger,depth:0,attempts:0,events:vec![],read:false,
                damaged:Damaged{policy:mainnet::params::address_policy(),key:vec![],reads:0.into()}};
            let r=protocol::exec::execute_standard(&body,&mut base::ExecSession::new(&mut local,&mut meter,&mut ()));
            assert_eq!(meter.rebated(),120);
            if charge!=47{note(if r.is_ok(){"LOCAL-VERDICT ACCEPT"}else{"LOCAL-VERDICT REJECT"});}
            note(format!("meter probe last {charge}, gross {} credits {} remaining {} settled {} outcome {r:?}",meter.used(),meter.rebated(),meter.remaining(),meter.settled()));
            if charge==48{
                assert!(r.unwrap_err().is(sys::codes::OUT_OF_GAS));
                assert_eq!(meter.used(),100);
                assert!(!meter.settled());assert!(local.events.is_empty());
                return Ok(())
            }
            r?;
            let burned=if charge==0{0}else{1_350_000};
            assert!(meter.settled());assert_eq!(meter.used(),100+charge as i64);
            assert_eq!(meter.used_net(),if charge==0{0}else{27});
            let ev=protocol::receipt::EventData::decode(&local.events[0],policy.context())?;
            assert!(matches!(ev,protocol::receipt::EventData::GasFee{escrow,refund,burned:x,..}
                if escrow==field::Amount::unit238(7350000)&&refund==field::Amount::unit238(7350000-burned)&&x==field::Amount::unit238(burned)));
            assert_eq!(CoreStateRead::wrap(local.layer()).balance_hac(&b.aa)?,field::Amount::unit238(100_000_000_000-1_000_000-burned));
            Ok(())
        }).unwrap()
    }
}
