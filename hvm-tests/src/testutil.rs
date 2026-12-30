//! Host bridge and transfer fixtures for VM unit tests.
/// Contract address helper (contract version byte + body filled with `n`).
/// A deterministic fixed address on the 21-byte `field::Address`; no
/// skeleton constructor is involved.
pub fn contract(n: u8) -> field::Address {
    let mut bytes = [0u8; field::Address::SIZE];
    bytes[0] = 1u8;
    for byte in bytes[1..].iter_mut() {
        *byte = n;
    }
    field::Address::from(bytes)
}

#[cfg(feature = "builtin")]
pub(crate) use hosts::*;

#[cfg(feature = "builtin")]
mod hosts {
    use super::contract;
    use base::ActOut;

    use crate::hosts::{ExtPolicy, ExtSpec, HostFrame, HostTable};
    use base::action::{ExecFrom, ResolvedTransfer, TransferAsset};
    use base::ledger::Ledger;
    use std::collections::HashMap;
    use std::sync::{Arc, Mutex};
    use sys::{codes, errc, Ret};
    use vmwire::rt::{Value, ValueTy};

    /// What the fake bridge answers for a host id.
    #[derive(Clone, Debug)]
    pub enum Reply {
        Failure(sys::Error),
        /// Return this value, no hooks.
        Value(Value),
        /// Return zero and a transfer for in-machine reentry.
        Transfer(ResolvedTransfer),
    }

    /// One recorded bridge call.
    #[derive(Clone, Debug, PartialEq)]
    pub struct CallRecord {
        /// Host id invoked.
        pub id: u8,
        /// Parameter vector exactly as the interpreter passed it.
        pub params: Vec<u8>,
        /// True when `ctx.exec_from()` was Call during the call (the fixed
        /// entry semantics).
        pub exec_from_was_call: bool,
    }

    pub(crate) use crate::hosts::TestBridge;

    /// Scriptable action table and a separate handle to its recorded calls.
    pub struct FakeBridge {
        table: HostTable,
        state: Arc<Mutex<Vec<CallRecord>>>,
    }

    impl std::ops::Deref for FakeBridge {
        type Target = HostTable;
        fn deref(&self) -> &HostTable {
            &self.table
        }
    }

    struct Replies {
        state: Arc<Mutex<Vec<CallRecord>>>,
        replies: HashMap<u8, Reply>,
    }

    impl FakeBridge {
        pub fn new(replies: Vec<(u8, Reply)>) -> Self {
            let state = Arc::new(Mutex::new(Vec::new()));
            let table = HostTable::fixture(Replies {
                state: state.clone(),
                replies: replies.into_iter().collect(),
            });
            Self { table, state }
        }
        pub fn calls(&self) -> Vec<CallRecord> {
            self.state.lock().unwrap().clone()
        }
    }

    impl TestBridge for Replies {
        fn ext_spec(&self, kind: u16) -> Ret<Option<ExtSpec>> {
            Ok(self.replies.contains_key(&(kind as u8)).then_some(ExtSpec {
                policy: ExtPolicy::Any,
                ret: ValueTy::U64,
            }))
        }
        fn ext_call(
            &self,
            ctx: &mut dyn Ledger,
            _: &HostFrame,
            kind: u16,
            body: &[u8],
        ) -> Ret<ActOut> {
            let id = kind as u8;
            self.state.lock().unwrap().push(CallRecord {
                id,
                params: body.to_vec(),
                exec_from_was_call: ctx.exec_from() == ExecFrom::Call,
            });
            let (ret, op) = match self.replies.get(&id) {
                Some(Reply::Failure(error)) => return Err(error.clone()),
                Some(Reply::Value(Value::U64(v))) => (v.to_be_bytes().to_vec(), None),
                Some(Reply::Transfer(t)) => (
                    vec![0; 8],
                    Some(base::AccountOperation::Transfer(t.clone())),
                ),
                _ => return Err(errc(codes::MISSING_REGISTRY_ENTRY, "no test reply")),
            };
            Ok(ActOut { gas: 0, ret, op })
        }
    }

    /// Transfer item helper with an explicit asset (any `TransferAsset`
    /// variant).
    pub fn transfer_asset(from: u8, to: u8, asset: TransferAsset) -> ResolvedTransfer {
        ResolvedTransfer {
            from: contract(from),
            to: {
                let mut addr = [to; 21];
                addr[0] = 0u8;
                field::Address::from(addr)
            },
            asset,
            action_kind: 0,
        }
    }
}
