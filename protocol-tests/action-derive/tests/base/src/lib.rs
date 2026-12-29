//! Minimal protocol types and traits used by the generated actions.
//!
//! The integration tests import this crate as `base`. Its public modules
//! mirror the paths emitted for the protocol. The mock narrows transfer
//! payloads and adds a parameter reader and ledger logging for tests.
//! Admission and AST execution use the shared production action runtime.

pub use sys::{Error, ErrorKind, Rerr, Ret};

use sys::codes;

// Field roots the test fixtures name through `base::` (the real base does
// not re-export these; the mock keeps the ergonomic aliases the fixtures
// were written against).
pub use field::{Address, Json};

pub mod action;
mod environment;
pub mod ledger;
pub mod runtime;
mod session;
pub mod tx_view;
mod types;

// Match the public module paths of the protocol while preserving the
// short aliases used by individual tests.
#[cfg(feature = "execute")]
pub use action::ActionExec;
pub use action::{ActionConf, ActionDescribe, ActionWire};
pub use environment::{Env, ExecMode, ExecParams, GasMeter, TxEnv, UpgradeFlags};
pub use ledger::Ledger;
pub use session::{ExecSession, TxExtension};
pub use tx_view::TxView;
pub use types::{
    ActOut, ActScope, AddrOrPtr, ExecFrom, NestedActions, RepeatShape, ScopeKind, TopRule,
    TransferAsset, TransferIntent,
};

pub mod exec_session {
    pub use super::{ExecSession, TxExtension};
}

/// The receipt events consumed by the shared AST runtime.
pub mod receipt {
    pub const AST: &[u8] = &[1];
    pub struct Features;
    impl Features {
        pub fn is_empty(&self) -> bool {
            true
        }
        pub fn any(&self, _: &[u8]) -> bool {
            false
        }
    }

    pub enum CoreEvent {
        AstSelect { count: u32, selected: Vec<u8> },
        AstIf { condition: bool },
    }
}

// Exercise production admission and AST control flow with the mock session.
#[cfg(feature = "execute")]
#[path = "../../../../base/src/action_runtime.rs"]
pub mod action_runtime;

pub use field::{AddressPolicy as ChainPolicy, Cursor};
pub type DecodeContext<'a> = field::DecodeContext;
