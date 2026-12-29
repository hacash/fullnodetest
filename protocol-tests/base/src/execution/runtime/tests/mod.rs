use super::*;
use crate::action::ResolvedTransfer;
use crate::action::{
    AccountOperation, ActOut, ActionConf, ActionDescribe, ActionDispatch, ActionExec, ActionWire,
    AddrOrPtr, NestedActions, RepeatShape, TransferAsset, TransferIntent,
};
use crate::context::TestContext;
use crate::testutil::{contract, dummy_sign, privkey, scriptmh as scriptmh_addr};
use crate::{ExecSession, Gas, TxExtension};
use chain_policy::Cursor;
use field::Encode as _;
use field::{Amount, Json};
use sys::Rerr;

const KIND: u16 = 0xA100;

fn hac(v: u64) -> TransferAsset {
    TransferAsset::Hac(Amount::zhu(v))
}

/// A DemoPay-shaped test action: exec resolves its declared intent via
/// the judgment (mirrors the real DemoPay exec path).
struct PayLike {
    intent: Option<TransferIntent>,
    req: Vec<Address>,
    flags: u64,
}

impl PayLike {
    fn pay(intent: TransferIntent) -> Self {
        PayLike {
            intent: Some(intent),
            req: Vec::new(),
            flags: 0,
        }
    }
}

/// Generate the four-trait impls for a scoped test action type (stands
/// in for what the attribute macro produces per real action type).
macro_rules! impl_paylike {
    ($ty:ident, $name:literal, $kind:expr, $scope:expr, $min_ty:expr) => {
        impl ActionWire for $ty {
            const NAME: &'static str = $name;
        }
        impl field::Encode for $ty {
            fn size(&self) -> usize {
                0
            }
            fn encode_to(&self, _out: &mut Vec<u8>) {}
        }
        impl<C: Copy> field::Decode<C> for $ty {
            fn validate(&self, _ctx: C) -> sys::Ret<()> {
                Ok(())
            }
            fn decode(_buf: &[u8], _ctx: C) -> Ret<(Self, usize)> {
                unreachable!("test action never decodes")
            }
        }
        impl ActionConf for $ty {
            const KIND: u16 = $kind;
            const SCOPE: ActScope = $scope;
            const MIN_TX_TYPE: u8 = $min_ty;
            fn declared_intent(&self) -> Option<TransferIntent> {
                self.intent.clone()
            }
            fn req_sign(&self, _addrs: &[Address]) -> Ret<Vec<Address>> {
                Ok(self.req.clone())
            }
            fn extra9(&self) -> bool {
                Self::KIND == KIND
            }
            fn required_flags(&self) -> u64 {
                self.flags
            }
        }
        impl ActionDescribe for $ty {
            fn description(&self) -> String {
                "test pay-like action".to_string()
            }
            fn schema(&self) -> Option<&'static field::ActionSchema> {
                None
            }
            fn to_json(&self, _out: &mut Json) {}
            fn from_json(_json: &str, _depth: u8, _ctx: chain_policy::DecodeContext) -> Ret<Self> {
                unreachable!("test action never decodes json")
            }
        }
        impl ActionExec for $ty {
            fn execute(&self, ctx: &mut dyn Ledger) -> Ret<ActOut> {
                let Some(intent) = self.declared_intent() else {
                    return Ok(ActOut::none());
                };
                let (from, to) = intent.resolve_endpoints(ctx)?;
                ctx.layer().set(b"transfer", vec![1]);
                Ok(ActOut {
                    gas: 3,
                    ret: Vec::new(),
                    op: Some(AccountOperation::Transfer(ResolvedTransfer {
                        from,
                        to,
                        asset: intent.asset,
                        action_kind: Self::KIND,
                    })),
                })
            }
        }
        impl ActionDispatch for $ty {
            type TxExt = Probe;
            fn dispatch(&self, session: &mut ExecSession<'_, Probe>) -> Ret<ActOut> {
                self.execute(session.ledger_mut())
            }
        }
    };
}

impl_paylike!(PayLike, "pay_like", KIND, ActScope::CALL, 1);

/// TOP-scope variant (scope is a per-type const, like the real list).
struct TopAction {
    intent: Option<TransferIntent>,
    req: Vec<Address>,
    flags: u64,
}
impl_paylike!(TopAction, "top_action", 0xA102, ActScope::TOP, 1);

/// CALL_ONLY-scope variant.
struct CallOnlyAction {
    intent: Option<TransferIntent>,
    req: Vec<Address>,
    flags: u64,
}
impl_paylike!(
    CallOnlyAction,
    "call_only_action",
    0xA103,
    ActScope::CALL_ONLY,
    1
);

fn top<A: ActionDispatch<TxExt = Probe>>(ctx: &mut TestContext, action: &A) -> Ret<ActOut> {
    top_with_probe(ctx, &mut Probe::default(), action)
}

fn top_with_probe<A: ActionDispatch<TxExt = Probe>>(
    ctx: &mut TestContext,
    probe: &mut Probe,
    action: &A,
) -> Ret<ActOut> {
    let addrs = ctx.env.tx.addrs.clone();
    crate::action_runtime::top(&mut ctx.session_with(probe), action, &addrs)
}

#[derive(Default)]
struct Probe {
    transfers: Vec<ResolvedTransfer>,
    charged: Vec<i64>,
}

impl TxExtension for Probe {
    fn on_account_op(
        &mut self,
        ledger: &mut dyn Ledger,
        gas: Gas<'_>,
        op: &AccountOperation,
    ) -> Rerr {
        assert_eq!(ledger.exec_from(), ExecFrom::Top);
        assert_eq!(ledger.layer().get(b"transfer")?, Some(vec![1]));
        let AccountOperation::Transfer(t) = op;
        self.transfers.push(t.clone());
        self.charged.push(gas.used());
        Ok(())
    }
    fn begin_scope(&mut self) -> Rerr {
        Ok(())
    }
    fn end_scope(&mut self, _: Result<(), sys::ErrorKind>) -> Rerr {
        Ok(())
    }
    fn after_actions(&mut self, _: &mut dyn Ledger, _: Gas<'_>) -> Rerr {
        Ok(())
    }
}

fn intent(from: Option<Address>, to: Option<Address>, amount: u64) -> TransferIntent {
    TransferIntent {
        from: from.map(AddrOrPtr::Addr),
        to: to.map(AddrOrPtr::Addr),
        asset: hac(amount),
    }
}

mod admission;
mod hooks;
