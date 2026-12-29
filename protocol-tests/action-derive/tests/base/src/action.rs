//! Trait signatures targeted by the generated action implementations.

pub use super::{
    ActOut, ActScope, ExecFrom, NestedActions, RepeatShape, TopRule, TransferAsset, TransferIntent,
};
pub use field::AddrOrPtr;

use super::{Address, Json, Rerr, Ret};
#[cfg(feature = "execute")]
use super::{ExecSession, Ledger};

pub trait ActionWire: field::Encode + field::Decode<field::DecodeContext> + Send + Sync {
    const NAME: &'static str;
    /// depth is the number of container levels already entered. The default
    /// shape ignores it; only the AST containers override.
    fn decode_in(cur: &mut field::Cursor, depth: u8) -> Ret<Self> {
        let _ = depth;
        cur.read::<Self>()
    }
    /// Per-instance name accessor (spec 4.2 table). Real base default:
    /// `Self::NAME`.
    fn name(&self) -> &'static str {
        Self::NAME
    }
}

pub trait ActionConf: ActionWire {
    const KIND: u16;
    const SCOPE: ActScope;
    const MIN_TX_TYPE: u8;
    fn declared_intent(&self) -> Option<TransferIntent> {
        None
    }
    fn req_sign(&self, addrs: &[Address]) -> Ret<Vec<Address>> {
        let _ = addrs;
        Ok(Vec::new())
    }
    fn extra9(&self) -> bool {
        false
    }
    fn required_flags(&self) -> u64 {
        0
    }
    fn nested(&self) -> Option<NestedActions<'_, Self>> {
        None
    }
    /// spec 4.2 per-instance accessors; real base defaults read the consts.
    fn kind(&self) -> u16 {
        Self::KIND
    }
    fn scope(&self) -> ActScope {
        Self::SCOPE
    }
    fn min_tx_type(&self) -> u8 {
        Self::MIN_TX_TYPE
    }
    // ---- spec 4.8 downcast replacements (real base signatures) ----
    fn repeat_expand(&self) -> Option<RepeatShape> {
        None
    }
    fn extra_signers(&self, addrs: &[Address], _policy: &field::AddressPolicy) -> Ret<Vec<Address>> {
        let _ = addrs;
        Ok(Vec::new())
    }
    fn message_bytes(&self) -> Option<&[u8]> {
        None
    }
    fn chain_id_guard(&self, _chain_id: u32) -> Option<Rerr> {
        None
    }
    fn blob_bytes(&self) -> Option<&[u8]> {
        None
    }
}

pub trait ActionDescribe: ActionConf {
    fn description(&self) -> String;
    fn schema(&self) -> Option<&'static field::ActionSchema>;
    fn to_json(&self, out: &mut Json);
    /// depth meaning as in decode_in.
    fn from_json(json: &str, depth: u8, ctx: field::DecodeContext) -> Ret<Self>;
}

#[cfg(feature = "execute")]
pub trait ActionExec: ActionConf {
    fn execute(&self, ctx: &mut dyn Ledger) -> Ret<ActOut>;
}

#[cfg(feature = "execute")]
pub trait ActionDispatch: ActionConf {
    type TxExt: super::TxExtension;
    fn dispatch(&self, session: &mut ExecSession<'_, Self::TxExt>) -> Ret<ActOut>;
}
