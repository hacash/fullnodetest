//! One wire definition shared by this chain's offline wallet and live node.
pub const CHAIN_ID: u32 = 7717;
pub const MARKER_KEY: &[u8] = b"\xf1derived.marker";

#[action_derive::action(kind = 0x0A01, tx_min = 1, scope = TOP)]
pub struct LocalAction {
    pub marker: field::Uint1,
}

#[cfg(feature = "execute")]
impl base::ActionExec for LocalAction {
    fn execute(&self, ctx: &mut dyn base::Ledger) -> sys::Ret<base::ActOut> {
        let marker = vec![self.marker.uint()];
        ctx.layer().set(MARKER_KEY, marker.clone());
        Ok(base::ActOut {
            gas: 1,
            ret: marker,
            op: None,
        })
    }
}
