use super::ExecFrom;
pub use super::{Env, ExecMode, ExecParams, GasMeter, TxEnv, UpgradeFlags};

/// Read-only execution environment (the real pinned surface, contract 5:
/// untyped env reads through `env()`).
pub trait TxView: Send {
    fn env(&self) -> &Env;
    /// Pre-batch-2 mock extension: the key-less `exec_params` fallback of
    /// the generated AST entries. Real leaves supply the `exec_params:`
    /// DSL key instead.
    fn exec_params(&self) -> ExecParams;
    fn exec_from(&self) -> ExecFrom;
}
