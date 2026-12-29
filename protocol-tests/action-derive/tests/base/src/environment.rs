//! Read-only environment, mock execution parameters and gas accounting.

use super::{Address, Rerr};

/// Consensus activation flags (real base shape: `UpgradeFlags(pub u64)`).
#[derive(Clone, Copy, Debug, Default)]
pub struct UpgradeFlags(pub u64);

/// How this execution was reached (real base: Rebuild/Replay/Sync; Sync
/// skips the prepare phase).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum ExecMode {
    #[default]
    Rebuild,
    Replay,
    Sync,
}

/// Per-transaction environment slice (real base shape: ty, main, addrs,
/// fee).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TxEnv {
    pub ty: u8,
    pub main: Address,
    pub addrs: Vec<Address>,
    pub fee: u64,
}

impl Default for TxEnv {
    fn default() -> Self {
        TxEnv {
            ty: 1,
            main: Address::from_bytes([0u8; 21]),
            addrs: Vec::new(),
            fee: 0,
        }
    }
}

/// Full execution environment (real base carries chain_id/height/flags/
/// mint_params/mode/tx; the mock narrows mint_params away and keeps the
/// fields the emitted code and fixtures read).
#[derive(Clone, Debug, Default)]
pub struct Env {
    pub height: u64,
    pub flags: UpgradeFlags,
    /// D10 block-level facts (mirror of the real Env).
    pub block_hash: field::Hash,
    pub block_author: Option<Address>,
    pub tx: TxEnv,
}

/// Execution parameters the container logic reads from the environment.
/// NOTE: the REAL base has no `exec_params()` — leaves pass the
/// `exec_params:` DSL key of `baseline_types!` pointing at their own
/// reader. The mock keeps it only so the key-less fallback emission stays
/// testable.
#[derive(Clone, Copy, Debug)]
pub struct ExecParams {
    /// Charged before every AST child run.
    pub ast_snapshot_try_gas: i64,
    /// Cap the container logic validates the child count against.
    pub tx_actions_max: usize,
}

/// Gas meter stub: total charged so far (real base settles in i64 with the
/// old state machine; the stub only counts).
#[derive(Debug, Default)]
pub struct GasMeter {
    pub charged: u64,
}

impl GasMeter {
    pub fn charge(&mut self, amount: i64) -> Rerr {
        self.charged += amount.max(0) as u64;
        Ok(())
    }
}

impl Env {
    pub fn decode_context(&self) -> field::DecodeContext {
        field::DecodeContext
    }
}
