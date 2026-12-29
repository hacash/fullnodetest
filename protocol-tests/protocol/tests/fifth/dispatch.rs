use super::transfers::addr;
use base::context::TestContext;
use base::corestate::{balance_key, base_total_key, hac_add};
use base::types::{TransactionView, TxBuilder};
use base::{
    ActOut, ActScope, ActionConf, ActionExec, ActionWire, Dispatcher, ExecFrom, ExecMode, GasMeter,
    Ledger, RepeatShape,
};
use field::{Amount, Decode, Encode, Sign};
use protocol::{exec, facts, DefaultPreludeTx, ProtocolParams};
use std::cell::RefCell;
use sys::Ret;

thread_local! {
    static OBSERVED:RefCell<Vec<(u8,u8)>>=const{RefCell::new(Vec::new())};
}
#[derive(Clone)]
struct Probe(u8);
impl Probe {
    fn shape(&self) -> Option<RepeatShape> {
        match self.0 {
            0 => None,
            n => Some(RepeatShape {
                repeats: n as u32,
                cells: 2,
            }),
        }
    }
    fn trace(&self, edge: u8) {
        OBSERVED.with_borrow_mut(|v| v.push((self.0, edge)))
    }
}
impl Encode for Probe {
    fn size(&self) -> usize {
        3
    }
    fn encode_to(&self, v: &mut Vec<u8>) {
        v.extend_from_slice(&Self::KIND.to_be_bytes());
        v.push(self.0)
    }
}
impl<C: Copy> Decode<C> for Probe {
    fn validate(&self, _ctx: C) -> sys::Ret<()> {
        Ok(())
    }
    fn decode(_: &[u8], _ctx: C) -> Ret<(Self, usize)> {
        unreachable!()
    }
}
impl ActionWire for Probe {
    const NAME: &'static str = "trace";
}
impl ActionConf for Probe {
    const KIND: u16 = 61000;
    const MIN_TX_TYPE: u8 = 1;
    const SCOPE: ActScope = ActScope::TOP;
    fn repeat_expand(&self) -> Option<RepeatShape> {
        self.trace(0);
        self.shape()
    }
    fn extra9(&self) -> bool {
        self.trace(1);
        false
    }
}
impl base::ActionDispatch for Probe {
    type TxExt = ();
    fn dispatch(&self, s: &mut base::ExecSession<'_, ()>) -> Ret<ActOut> {
        self.execute(s.ledger_mut())
    }
}

impl ActionExec for Probe {
    fn execute(&self, _: &mut dyn Ledger) -> Ret<ActOut> {
        self.trace(2);
        Ok(ActOut::none())
    }
}

#[test]
fn trusted_dispatch_checks_all_shapes_before_failing_and_preserves_prior_writes() {
    let payer = addr(0, 1);
    let fee = Amount::zhu(2);
    for seq in [
        &[][..],
        &[0],
        &[0, 0],
        &[0, 0, 0, 0],
        &[0, 0, 0, 0, 0],
        &[2],
        &[2, 0, 0],
        &[0, 2, 0],
        &[0, 0, 2],
        &[0, 0, 2, 0],
        &[2, 2],
        &[0, 3, 0],
        &[0, 4, 2],
        &[4, 3],
    ] {
        let mut builder =
            TxBuilder::<Probe, DefaultPreludeTx>::standard(3, payer, fee.clone()).unwrap();
        for &n in seq {
            builder.push_action(Probe(n)).unwrap();
        }
        let tx = builder
            .finalize(
                chain_policy::ChainPolicy::from_bits(
                    fixtures::ADDRESS_VERSIONS,
                    chain_policy::Signer::ReservedLow32(0),
                )
                .unwrap()
                .context(),
            )
            .unwrap();
        let shapes = seq.iter().map(|&n| Probe(n).shape()).collect::<Vec<_>>();
        let present = shapes.iter().any(Option::is_some);
        for (height, max) in [(800_000, 4), (810_000, 4), (810_000, 0)] {
            let params = ProtocolParams {
                tx_actions_max: max,
                tex_repeat_times_max: 3,
                tex_repeat_cells_max: 5,
                tex_repeat_cells_max_per_tx: 7,
                ..Default::default()
            };
            // Reference the full materialized shape sequence, including ordinary actions.
            let expected = facts::check_tex_repeat_window(height, &params, present)
                .and_then(|_| facts::check_tex_repeat_caps(&params, &shapes))
                .and_then(|_| facts::check_tex_repeat_gas(Some(0), &params, 3, present));
            let mut ctx = TestContext::new(
                chain_policy::ChainPolicy::from_bits(
                    fixtures::ADDRESS_VERSIONS,
                    chain_policy::Signer::ReservedLow32(0),
                )
                .unwrap(),
            );
            ctx.env.height = height;
            ctx.env.mode = ExecMode::Sync;
            ctx.env.tx.main = payer;
            ctx.env.tx.ty = 3;
            ctx.env.tx.fee = fee.clone();
            ctx.gas = GasMeter::unstarted();
            ctx.params.put(params).unwrap();
            hac_add(ctx.layer(), &payer, &Amount::zhu(7)).unwrap();
            let before = ctx.layer().get(&balance_key(&payer)).unwrap();
            let cp = ctx.checkpoint();
            OBSERVED.with_borrow_mut(Vec::clear);
            let TransactionView::Standard(view) = tx.transaction_view() else {
                unreachable!()
            };
            let result = exec::execute_trusted_standard(view, &mut ctx.session());
            assert_eq!(result, expected, "seq={seq:?}, height={height}, max={max}");
            let mut trace = seq
                .iter()
                .flat_map(|&n| [(n, 0), (n, 1)])
                .collect::<Vec<_>>();
            if result.is_ok() {
                trace.extend(seq.iter().flat_map(|&n| [(n, 2), (n, 1)]));
            } else {
                assert_eq!(ctx.layer().get(&balance_key(&payer)).unwrap(), before);
            }
            assert_eq!(OBSERVED.with_borrow_mut(std::mem::take), trace);
            assert_eq!(exec::totals_of(&mut ctx).unwrap(), [200, 200, 0, 0]);
            assert_eq!(
                exec::tx_height_of(&mut ctx, &tx.id()).unwrap(),
                Some(height)
            );
            ctx.rollback_to(cp).unwrap();
            assert_eq!(ctx.layer().get(&base_total_key()).unwrap(), None);
            assert_eq!(ctx.layer().get(&balance_key(&payer)).unwrap(), before);
            assert_eq!(exec::tx_height_of(&mut ctx, &tx.id()).unwrap(), None);
        }
    }
}

#[test]
fn single_signer_obeys_the_same_admission_callback_in_sync_and_regular_modes() {
    let (p, c, s) = (addr(0, 1), addr(1, 2), addr(5, 3));
    for mode in [ExecMode::Rebuild, ExecMode::Sync] {
        let mut ctx = TestContext::new(
            chain_policy::ChainPolicy::from_bits(
                fixtures::ADDRESS_VERSIONS,
                chain_policy::Signer::ReservedLow32(0),
            )
            .unwrap(),
        );
        ctx.env.mode = mode;
        ctx.env.tx.ty = 2;
        for signed in [false, true] {
            ctx.sign = signed.then_some(Sign {
                publickey: [0u8; 33].into(),
                signature: [0u8; 64].into(),
            });
            let expected = ctx.check_sign(&p);
            for list in [&[][..], &[p], &[c], &[s], &[p, p], &[c, s], &[s, p, c, p]] {
                let actual = Dispatcher::admit(&mut ctx, ActScope::CALL, 1, 0, list, ExecFrom::Top);
                assert_eq!(
                    actual,
                    if list.contains(&p) {
                        expected.clone()
                    } else {
                        Ok(())
                    }
                );
            }
            let e = Dispatcher::admit(
                &mut ctx,
                ActScope::CALL_ONLY,
                3,
                u64::MAX,
                &[p],
                ExecFrom::Top,
            )
            .unwrap_err();
            assert!(e.msg.contains("does not allow execution"));
        }
    }
}
