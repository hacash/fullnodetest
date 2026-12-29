use super::{Address, ExecFrom, Rerr, TxView};

/// Mutable ledger half (narrowed to the surface the emitted dispatch and the
/// AST seam touch).
pub trait Ledger: TxView {
    fn receipt_features(&self) -> crate::receipt::Features {
        crate::receipt::Features
    }
    fn record_event(&mut self, _event: crate::receipt::CoreEvent) {}
    fn push_action_path(&mut self, _index: u32) {}
    fn pop_action_path(&mut self) {}
    fn set_exec_from(&mut self, f: ExecFrom);
    /// Signature check for one required signer (mock: accepted or not).
    fn is_signer(&self, addr: &Address) -> bool;
    fn check_sign(&mut self, addr: &Address) -> Rerr;
    /// AST state chunk boundaries.
    fn begin_ast(&mut self) -> Rerr;
    fn end_ast(&mut self, commit: bool) -> Rerr;
    /// Free-form log channel for the tests (real ledger: emit_log).
    fn log(&mut self, entry: String);
}
