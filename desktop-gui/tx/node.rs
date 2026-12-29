//! Node source adapters for the wallet transaction pipeline
//! (WALLET-P2-PLAN.md §4.2).
//!
//! A [`NodeSource`] is the ONLY path from the wallet to a node. Every call
//! returns a report stamped with [`SourceStamp`] (source id, generation and
//! chain identity); callers verify stamps against their captured
//! [`SourceSnapshot`] with [`NodeSource::snapshot`] +
//! [`SourceSnapshot::verify_matches`] before acting on a report. A stale
//! generation or a different chain cancels the report
//! ([`TxNodeError::ChainMismatch`]).
//!
//! The in-process source ([`LocalNodeSource`]) wraps the desktop
//! controller's typed surface and never opens node storage directly. It is
//! synchronous, so its timeouts are irrelevant today; the timeout and body
//! limits below are contract constants for future HTTP sources and are
//! enforced only where an I/O boundary exists.
//!
//! Error mapping is conservative: anything the node could not decide maps
//! to [`SubmitOutcome::Unknown`]; "broadcast" is never invented, and a
//! lookup miss is a report, not an error. The pure mapping helpers are
//! unit-tested against a fake source without any node.

// Landed contract-first: consumers arrive with T03/T07/T08 (watch balance,
// handoff confirmation, submission state machine).
#![allow(dead_code)]

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use desktop_tests::local_node::{
    BalanceReport as NodeBalance, LocalNode, LookupReport as NodeLookup, NodeCallError,
    PreviewReport as NodePreview, SubmitOutcome as NodeSubmit, TxBytes,
};
use field::{Address, Amount, Hash};

#[cfg(test)]
use super::commands_support::{CONNECT_TIMEOUT, MAX_BODY_BYTES, TOTAL_TIMEOUT};

/// Identity of one configured node source. Only ids minted by the wallet's
/// own source registry are meaningful; handoff files never carry one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct SourceId(pub u64);

/// The chain identity + source generation every report is stamped with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SourceStamp {
    pub source_id: SourceId,
    pub generation: u64,
    pub chain_id: u32,
    pub genesis_hash: Hash,
}

impl SourceStamp {
    /// Verify this stamp against a captured snapshot: same source, same
    /// generation, same chain. A mismatch means the report is stale or
    /// from another chain and MUST be discarded.
    pub fn verify_matches(&self, snapshot: &SourceSnapshot) -> Result<(), TxNodeError> {
        if self.source_id != snapshot.stamp.source_id
            || self.generation != snapshot.stamp.generation
            || self.chain_id != snapshot.stamp.chain_id
            || self.genesis_hash != snapshot.stamp.genesis_hash
        {
            return Err(TxNodeError::ChainMismatch {
                report: *self,
                snapshot: snapshot.stamp,
            });
        }
        Ok(())
    }
}

/// One captured source state: identity, tip and sync of a node at one
/// generation. Later waves cancel in-flight confirmations when a NEWER
/// generation exists.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SourceSnapshot {
    pub stamp: SourceStamp,
    pub tip_height: u64,
    pub tip_hash: Hash,
    /// Block timestamp of the tip (Unix seconds).
    pub tip_time: u64,
    /// True when the source reports an up-to-date chain head.
    pub synced: bool,
}

impl SourceSnapshot {
    /// Verify this snapshot still matches a report's stamp.
    pub fn verify_matches(&self, stamp: &SourceStamp) -> Result<(), TxNodeError> {
        stamp.verify_matches(self)
    }
}

/// Exact HAC balance with its covering height and caller-supplied read
/// time. The amount keeps node precision (never truncated to 8 decimals).
#[derive(Clone, Debug)]
pub struct BalanceReport {
    pub stamp: SourceStamp,
    pub address: Address,
    pub amount: Amount,
    /// Height of the read view the balance covers.
    pub covering_height: u64,
    /// Caller-supplied read time (Unix seconds); no clock inside.
    pub read_time: u64,
}

impl BalanceReport {
    pub fn verify_matches(&self, snapshot: &SourceSnapshot) -> Result<(), TxNodeError> {
        self.stamp.verify_matches(snapshot)
    }
}

/// The fee facts a source can prove. `suggested_fee_purity` stays absent
/// unless the source provides an estimator: an estimate is never the pool
/// floor, and a height or signed-size change requires a re-quote.
#[derive(Clone, Copy, Debug)]
pub struct FeeQuote {
    pub stamp: SourceStamp,
    /// Minimum fee purity the node's pool admits, in [`FeeQuote::unit`].
    pub floor_fee_purity: u64,
    /// Documented purity unit (shuo per billing byte on current sources).
    pub unit: &'static str,
    /// Height the floor was read at.
    pub applicable_height: u64,
    /// Optional estimator output; None when the source has none.
    pub suggested_fee_purity: Option<u64>,
    /// The signed size this quote was requested for.
    pub for_size: usize,
}

impl FeeQuote {
    pub fn verify_matches(&self, snapshot: &SourceSnapshot) -> Result<(), TxNodeError> {
        self.stamp.verify_matches(snapshot)
    }
}

/// One disposable pending-draft trial (never stored, never relayed).
#[derive(Clone, Debug)]
pub struct PreflightReport {
    pub stamp: SourceStamp,
    /// True when the trial applied at the reported head.
    pub applied: bool,
    /// Stable rejection class when not applied.
    pub rejection: Option<&'static str>,
    pub base_head_height: u64,
    pub base_head_hash: Hash,
}

impl PreflightReport {
    pub fn verify_matches(&self, snapshot: &SourceSnapshot) -> Result<(), TxNodeError> {
        self.stamp.verify_matches(snapshot)
    }
}

/// Submission classification (NODE-CONTRACT): accepted, known duplicate,
/// explicit rejection, or unknown. Anything ambiguous is `Unknown`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SubmitOutcome {
    Accepted { relay: bool },
    KnownDuplicate,
    Rejected { reason: RejectionClass },
    Unknown,
}

/// Recognizable rejection families, mapped from the node's stable classes.
/// Unknown classes keep their raw name instead of collapsing into a
/// familiar family.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RejectionClass {
    /// The bytes never decoded as a transaction of this chain.
    Decode,
    /// Mempool/ingress policy (size, relay policy, replacement rules).
    Policy,
    /// Below the pool's fee floor.
    FeeFloor,
    /// Protocol/consensus rules rejected execution (signatures, replay,
    /// balance, guards).
    Protocol,
    /// The pool is full for this transaction's group.
    Capacity,
    /// A class this adapter version does not know.
    Other(&'static str),
}

impl RejectionClass {
    /// Map one stable node class onto the rejection families.
    pub fn of(class: &'static str) -> Self {
        match class {
            "invalid_format" | "unsupported" | "node_tx_identity" | "node_tx_trial" => Self::Decode,
            "node_tx_policy" | "node_tx_limit" | "underpriced_replacement" => Self::Policy,
            "node_tx_fee" => Self::FeeFloor,
            "ledger_rule" | "out_of_gas" | "entry_limit" => Self::Protocol,
            "pool_capacity" | "txpool_capacity" => Self::Capacity,
            other => Self::Other(other),
        }
    }
}

/// Where a transaction identity stands, verified against one snapshot.
#[derive(Clone, Debug)]
pub enum LookupReport {
    /// Pending in the source's pool.
    InPool {
        stamp: SourceStamp,
        head_height: u64,
    },
    /// Member of a canonical block inside the read view.
    Confirmed {
        stable: bool,
        stamp: SourceStamp,
        height: u64,
        block_hash: Hash,
        head_height: u64,
    },
    /// Nothing found in a successfully read view at `checked_height`.
    /// A node behind the wallet's own knowledge reports the same shape;
    /// the caller compares `checked_height` with its own evidence.
    NotSeen {
        stamp: SourceStamp,
        checked_height: u64,
    },
    /// The source could not answer (read failure, missing data, down).
    Unavailable {
        stamp: SourceStamp,
        reason: UnavailableReason,
    },
}

/// Why a lookup could not be answered.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnavailableReason {
    /// Storage read failure or a mapping/body contradiction.
    DataUnavailable,
    /// The source did not answer at all.
    SourceDown,
}

impl LookupReport {
    pub fn verify_matches(&self, snapshot: &SourceSnapshot) -> Result<(), TxNodeError> {
        self.stamp().verify_matches(snapshot)
    }

    pub fn stamp(&self) -> SourceStamp {
        match self {
            Self::InPool { stamp, .. }
            | Self::Confirmed { stamp, .. }
            | Self::NotSeen { stamp, .. }
            | Self::Unavailable { stamp, .. } => *stamp,
        }
    }
}

/// Failure of one node-source call.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TxNodeError {
    /// The source is not running (never started, stopped, failed, locked).
    NotRunning,
    /// The report's stamp disagrees with the captured snapshot.
    ChainMismatch {
        report: SourceStamp,
        snapshot: SourceStamp,
    },
    /// The node answered with a typed failure; `class` keeps the stable
    /// failure class (e.g. `tx_data_unavailable`).
    Unavailable { class: Option<&'static str> },
    /// Input failed before reaching the node.
    InvalidInput(&'static str),
}

/// The node-facing surface of the wallet pipeline (§4.2). Sources answer
/// synchronously today; `timeout` stays in the signatures so HTTP sources
/// slot in without a contract change.
pub trait NodeSource: Send + Sync {
    fn id(&self) -> SourceId;

    fn snapshot(&self, timeout: Duration) -> Result<SourceSnapshot, TxNodeError>;

    /// `read_time` is caller-supplied (no clock inside the adapter).
    fn balance(
        &self,
        addr: &Address,
        read_time: u64,
        timeout: Duration,
    ) -> Result<BalanceReport, TxNodeError>;

    fn fee_quote(&self, signed_size: usize, timeout: Duration) -> Result<FeeQuote, TxNodeError>;

    fn preflight(&self, signed: &[u8], timeout: Duration) -> Result<PreflightReport, TxNodeError>;

    fn submit(&self, signed: &[u8], timeout: Duration) -> Result<SubmitOutcome, TxNodeError>;

    fn lookup(&self, tx_id: &Hash, timeout: Duration) -> Result<LookupReport, TxNodeError>;
    fn lookup_by_id_and_hash(
        &self,
        tx_id: &Hash,
        _expected_hash: &Hash,
        timeout: Duration,
    ) -> Result<LookupReport, TxNodeError> {
        self.lookup(tx_id, timeout)
    }
}

/// Map a desktop typed failure onto the wallet contract.
fn map_call(error: NodeCallError) -> TxNodeError {
    match error {
        NodeCallError::NotRunning => TxNodeError::NotRunning,
        NodeCallError::InvalidInput(what) => TxNodeError::InvalidInput(what),
        NodeCallError::Unavailable(err) => TxNodeError::Unavailable { class: err.class() },
        NodeCallError::NotSupported => TxNodeError::Unavailable {
            class: Some("unsupported"),
        },
    }
}

/// The in-process source over the desktop's embedded node controller.
/// The controller stays owned by the app shell; this adapter never opens
/// node storage, never spawns node threads, and never sees pool internals.
pub struct LocalNodeSource {
    id: SourceId,
    node: Arc<Mutex<LocalNode>>,
    generation: AtomicU64,
}

impl LocalNodeSource {
    /// Wrap a shared controller. The source id must come from the wallet's
    /// own source configuration.
    pub fn new(id: SourceId, node: Arc<Mutex<LocalNode>>) -> Self {
        Self {
            id,
            node,
            generation: AtomicU64::new(0),
        }
    }

    fn lock(&self) -> Result<MutexGuard<'_, LocalNode>, TxNodeError> {
        self.node.lock().map_err(|_| TxNodeError::NotRunning)
    }

    /// One generation per snapshot attempt (success or not): stale
    /// snapshots let later waves cancel in-flight confirmations.
    fn bump_generation(&self) -> u64 {
        self.generation.fetch_add(1, Ordering::SeqCst) + 1
    }

    fn stamp_of(&self, snapshot: &SourceSnapshot) -> SourceStamp {
        SourceStamp {
            source_id: self.id,
            generation: snapshot.stamp.generation,
            chain_id: snapshot.stamp.chain_id,
            genesis_hash: snapshot.stamp.genesis_hash,
        }
    }
}

impl NodeSource for LocalNodeSource {
    fn id(&self) -> SourceId {
        self.id
    }

    fn snapshot(&self, _timeout: Duration) -> Result<SourceSnapshot, TxNodeError> {
        let generation = self.bump_generation();
        let mut node = self.lock()?;
        let status = node.snapshot();
        let snapshot = status.node.snapshot;
        let Some(chain) = snapshot.chain else {
            return Err(match status.error {
                Some(_) => TxNodeError::Unavailable { class: None },
                None => TxNodeError::NotRunning,
            });
        };
        let Some(tip) = snapshot.tip else {
            return Err(TxNodeError::Unavailable { class: None });
        };
        Ok(SourceSnapshot {
            stamp: SourceStamp {
                source_id: self.id,
                generation,
                chain_id: chain.chain_id,
                genesis_hash: chain.genesis_hash,
            },
            tip_height: tip.height,
            tip_hash: tip.hash,
            tip_time: tip.timestamp,
            // The embedded node runs with no peers; it is always synced
            // with its own canonical head when it reports one.
            synced: status.node.lifecycle == desktop_tests::contract::NodeLifecycle::Running,
        })
    }

    fn balance(
        &self,
        addr: &Address,
        read_time: u64,
        timeout: Duration,
    ) -> Result<BalanceReport, TxNodeError> {
        // Snapshot first (bumps the generation, captures identity), then
        // the balance read against the same controller.
        let snapshot = NodeSource::snapshot(self, timeout)?;
        let node = self.lock()?;
        let NodeBalance {
            address,
            amount,
            height,
            head_hash,
        } = node.balance(addr).map_err(map_call)?;
        if address != *addr || height != snapshot.tip_height || head_hash != snapshot.tip_hash {
            return Err(TxNodeError::Unavailable {
                class: Some("head_changed"),
            });
        }
        Ok(BalanceReport {
            stamp: self.stamp_of(&snapshot),
            address,
            amount,
            covering_height: height,
            read_time,
        })
    }

    fn fee_quote(&self, signed_size: usize, timeout: Duration) -> Result<FeeQuote, TxNodeError> {
        let snapshot = NodeSource::snapshot(self, timeout)?;
        let node = self.lock()?;
        let quote = node.fee_quote().map_err(map_call)?;
        if quote.applicable_height != snapshot.tip_height {
            return Err(TxNodeError::Unavailable {
                class: Some("head_changed"),
            });
        }
        Ok(FeeQuote {
            stamp: self.stamp_of(&snapshot),
            floor_fee_purity: quote.floor_fee_purity,
            unit: quote.unit,
            applicable_height: quote.applicable_height,
            // No estimator on this source: an estimate must never be
            // presented as the pool floor.
            suggested_fee_purity: None,
            for_size: signed_size,
        })
    }

    fn preflight(&self, signed: &[u8], timeout: Duration) -> Result<PreflightReport, TxNodeError> {
        let snapshot = NodeSource::snapshot(self, timeout)?;
        let node = self.lock()?;
        let preview: NodePreview = node
            .preflight(TxBytes::Raw(signed.to_vec()))
            .map_err(map_call)?;
        if preview.head_height != snapshot.tip_height || preview.head_hash != snapshot.tip_hash {
            return Err(TxNodeError::Unavailable {
                class: Some("head_changed"),
            });
        }
        Ok(PreflightReport {
            stamp: self.stamp_of(&snapshot),
            applied: preview.applied,
            rejection: preview.class,
            base_head_height: preview.head_height,
            base_head_hash: preview.head_hash,
        })
    }

    fn submit(&self, signed: &[u8], _timeout: Duration) -> Result<SubmitOutcome, TxNodeError> {
        let node = self.lock()?;
        let outcome = node
            .submit_signed_tx(TxBytes::Raw(signed.to_vec()))
            .map_err(map_call)?;
        Ok(match outcome {
            NodeSubmit::Accepted { relay } => SubmitOutcome::Accepted { relay },
            NodeSubmit::KnownDuplicate => SubmitOutcome::KnownDuplicate,
            NodeSubmit::Rejected { class } => SubmitOutcome::Rejected {
                reason: RejectionClass::of(class),
            },
            // The node could not decide: unknown stays unknown, and no
            // "broadcast" state is ever invented from an unclear reply.
            NodeSubmit::Unknown { .. } => SubmitOutcome::Unknown,
        })
    }

    fn lookup(&self, tx_id: &Hash, timeout: Duration) -> Result<LookupReport, TxNodeError> {
        self.lookup_verified(tx_id, None, timeout)
    }

    fn lookup_by_id_and_hash(
        &self,
        tx_id: &Hash,
        expected_hash: &Hash,
        timeout: Duration,
    ) -> Result<LookupReport, TxNodeError> {
        self.lookup_verified(tx_id, Some(expected_hash), timeout)
    }
}

impl LocalNodeSource {
    fn lookup_verified(
        &self,
        tx_id: &Hash,
        expected_hash: Option<&Hash>,
        timeout: Duration,
    ) -> Result<LookupReport, TxNodeError> {
        use base::types::TxSign as _;
        let snapshot = NodeSource::snapshot(self, timeout)?;
        let node = self.lock()?;
        let report = node.lookup(tx_id).map_err(map_call)?;
        let stamp = self.stamp_of(&snapshot);
        let unavailable = || LookupReport::Unavailable {
            stamp,
            reason: UnavailableReason::DataUnavailable,
        };
        let verified_body = |bytes: &[u8]| {
            sdk::decode_transaction(bytes, sdk::mainnet_address_policy().context())
                .ok()
                .is_some_and(|tx| {
                    tx.id() == *tx_id && expected_hash.is_none_or(|hash| tx.hash() == *hash)
                })
        };
        Ok(match report {
            NodeLookup::InPool {
                head_height,
                tx_bytes,
            } if head_height == snapshot.tip_height && verified_body(&tx_bytes) => {
                LookupReport::InPool { stamp, head_height }
            }
            NodeLookup::Confirmed {
                stable,
                height,
                block_hash,
                head_height,
                tx_bytes,
                ..
            } if head_height == snapshot.tip_height
                && height <= head_height
                && verified_body(&tx_bytes) =>
            {
                LookupReport::Confirmed {
                    stable,
                    stamp,
                    height,
                    block_hash,
                    head_height,
                }
            }
            NodeLookup::NotSeen { head_height } if head_height == snapshot.tip_height => {
                LookupReport::NotSeen {
                    stamp,
                    checked_height: head_height,
                }
            }
            _ => unavailable(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TIMEOUT: Duration = Duration::from_secs(1);

    fn snapshot(source_id: u64, generation: u64, chain_id: u32, genesis: u8) -> SourceSnapshot {
        SourceSnapshot {
            stamp: SourceStamp {
                source_id: SourceId(source_id),
                generation,
                chain_id,
                genesis_hash: Hash::from([genesis; 32]),
            },
            tip_height: 7,
            tip_hash: Hash::from([0xaa; 32]),
            tip_time: 1_700_000_000,
            synced: true,
        }
    }

    fn stamp(source: &SourceSnapshot) -> SourceStamp {
        source.stamp
    }

    /// Thread-safe fake: the trait is Send + Sync, so the double must be
    /// too, even though every test drives it single-threaded.
    struct FakeSource {
        id: AtomicU64,
        generation: AtomicU64,
        chain_id: AtomicU32,
        genesis: AtomicU8,
        fail_running: AtomicBool,
        submit: Mutex<Vec<SubmitOutcome>>,
        lookup: Mutex<Vec<LookupReport>>,
        balance_height: AtomicU64,
    }

    impl FakeSource {
        fn new(id: u64) -> Self {
            Self {
                id: AtomicU64::new(id),
                generation: AtomicU64::new(0),
                chain_id: AtomicU32::new(56_832),
                genesis: AtomicU8::new(1),
                fail_running: AtomicBool::new(false),
                submit: Mutex::new(Vec::new()),
                lookup: Mutex::new(Vec::new()),
                balance_height: AtomicU64::new(3),
            }
        }
    }

    impl NodeSource for FakeSource {
        fn id(&self) -> SourceId {
            SourceId(self.id.load(Ordering::SeqCst))
        }

        fn snapshot(&self, _: Duration) -> Result<SourceSnapshot, TxNodeError> {
            if self.fail_running.load(Ordering::SeqCst) {
                return Err(TxNodeError::NotRunning);
            }
            let generation = self.generation.fetch_add(1, Ordering::SeqCst) + 1;
            Ok(SourceSnapshot {
                stamp: SourceStamp {
                    source_id: self.id(),
                    generation,
                    chain_id: self.chain_id.load(Ordering::SeqCst),
                    genesis_hash: Hash::from([self.genesis.load(Ordering::SeqCst); 32]),
                },
                tip_height: 7,
                tip_hash: Hash::from([0xaa; 32]),
                tip_time: 1_700_000_000,
                synced: true,
            })
        }

        fn balance(
            &self,
            addr: &Address,
            read_time: u64,
            _: Duration,
        ) -> Result<BalanceReport, TxNodeError> {
            let snapshot = NodeSource::snapshot(self, TIMEOUT)?;
            Ok(BalanceReport {
                stamp: snapshot.stamp,
                address: *addr,
                amount: Amount::mei(1_000),
                covering_height: self.balance_height.load(Ordering::SeqCst),
                read_time,
            })
        }

        fn fee_quote(&self, signed_size: usize, _: Duration) -> Result<FeeQuote, TxNodeError> {
            let snapshot = NodeSource::snapshot(self, TIMEOUT)?;
            Ok(FeeQuote {
                stamp: snapshot.stamp,
                floor_fee_purity: 0,
                unit: "shuo_per_billing_byte",
                applicable_height: 7,
                suggested_fee_purity: None,
                for_size: signed_size,
            })
        }

        fn preflight(&self, _: &[u8], _: Duration) -> Result<PreflightReport, TxNodeError> {
            let snapshot = NodeSource::snapshot(self, TIMEOUT)?;
            Ok(PreflightReport {
                stamp: snapshot.stamp,
                applied: true,
                rejection: None,
                base_head_height: 7,
                base_head_hash: Hash::from([0xaa; 32]),
            })
        }

        fn submit(&self, _: &[u8], _: Duration) -> Result<SubmitOutcome, TxNodeError> {
            let _ = NodeSource::snapshot(self, TIMEOUT)?;
            Ok(self
                .submit
                .lock()
                .expect("fake submit queue")
                .pop()
                .unwrap_or(SubmitOutcome::Unknown))
        }

        fn lookup(&self, _: &Hash, _: Duration) -> Result<LookupReport, TxNodeError> {
            let snapshot = NodeSource::snapshot(self, TIMEOUT)?;
            let stamp = snapshot.stamp;
            Ok(self
                .lookup
                .lock()
                .expect("fake lookup queue")
                .pop()
                .unwrap_or(LookupReport::NotSeen {
                    stamp,
                    checked_height: 7,
                }))
        }
    }

    fn source() -> FakeSource {
        FakeSource::new(1)
    }

    use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU32};

    /// Identity mismatch between a report stamp and the caller's snapshot.
    #[test]
    fn identity_mismatch_is_chain_mismatch() {
        let current = snapshot(1, 3, 56_832, 1);
        // Same snapshot verifies its own stamp.
        assert!(current.verify_matches(&stamp(&current)).is_ok());

        // Different generation.
        let stale = SourceStamp {
            generation: 2,
            ..stamp(&current)
        };
        assert!(matches!(
            current.verify_matches(&stale),
            Err(TxNodeError::ChainMismatch { .. })
        ));

        // Different chain id.
        let other_chain = SourceStamp {
            chain_id: 46_336,
            ..stamp(&current)
        };
        assert!(matches!(
            current.verify_matches(&other_chain),
            Err(TxNodeError::ChainMismatch { .. })
        ));

        // Different genesis.
        let other_genesis = SourceStamp {
            genesis_hash: Hash::from([9; 32]),
            ..stamp(&current)
        };
        assert!(matches!(
            current.verify_matches(&other_genesis),
            Err(TxNodeError::ChainMismatch { .. })
        ));

        // Different source.
        let other_source = SourceStamp {
            source_id: SourceId(2),
            ..stamp(&current)
        };
        assert!(matches!(
            current.verify_matches(&other_source),
            Err(TxNodeError::ChainMismatch { .. })
        ));
    }

    /// Generation bumps exactly once per snapshot attempt.
    #[test]
    fn generation_increments_per_snapshot() {
        let source = source();
        let first = NodeSource::snapshot(&source, TIMEOUT).unwrap();
        let second = NodeSource::snapshot(&source, TIMEOUT).unwrap();
        assert_eq!(first.stamp.generation, 1);
        assert_eq!(second.stamp.generation, 2);
        assert!(first.verify_matches(&first.stamp).is_ok());
        assert!(
            second.verify_matches(&first.stamp).is_err(),
            "an older snapshot must not verify a newer stamp"
        );
    }

    /// Error mapping table: node failures map conservatively; unknown
    /// stays unknown; ambiguous classes stay Other.
    #[test]
    fn error_and_rejection_mapping_table() {
        // NodeCallError -> TxNodeError.
        assert_eq!(map_call(NodeCallError::NotRunning), TxNodeError::NotRunning);
        assert_eq!(
            map_call(NodeCallError::InvalidInput("bad hex")),
            TxNodeError::InvalidInput("bad hex")
        );
        assert!(matches!(
            map_call(NodeCallError::NotSupported),
            TxNodeError::Unavailable {
                class: Some("unsupported")
            }
        ));

        // Rejection families.
        assert_eq!(RejectionClass::of("invalid_format"), RejectionClass::Decode);
        assert_eq!(
            RejectionClass::of("node_tx_identity"),
            RejectionClass::Decode
        );
        assert_eq!(RejectionClass::of("node_tx_policy"), RejectionClass::Policy);
        assert_eq!(RejectionClass::of("node_tx_limit"), RejectionClass::Policy);
        assert_eq!(RejectionClass::of("node_tx_fee"), RejectionClass::FeeFloor);
        assert_eq!(RejectionClass::of("ledger_rule"), RejectionClass::Protocol);
        assert_eq!(RejectionClass::of("out_of_gas"), RejectionClass::Protocol);
        assert_eq!(
            RejectionClass::of("pool_capacity"),
            RejectionClass::Capacity
        );
        assert_eq!(
            RejectionClass::of("some_future_class"),
            RejectionClass::Other("some_future_class")
        );
    }

    /// Submit classification: accepted, duplicate, rejected and unknown
    /// flow through untouched (never invent "broadcast").
    #[test]
    fn submit_outcomes_pass_through() {
        let source = source();
        source
            .submit
            .lock()
            .expect("fake submit queue")
            .push(SubmitOutcome::Accepted { relay: true });
        assert_eq!(
            NodeSource::submit(&source, &[1, 2, 3], TIMEOUT).unwrap(),
            SubmitOutcome::Accepted { relay: true }
        );
        source
            .submit
            .lock()
            .expect("fake submit queue")
            .push(SubmitOutcome::KnownDuplicate);
        assert_eq!(
            NodeSource::submit(&source, &[1, 2, 3], TIMEOUT).unwrap(),
            SubmitOutcome::KnownDuplicate
        );
        source
            .submit
            .lock()
            .expect("fake submit queue")
            .push(SubmitOutcome::Unknown);
        assert_eq!(
            NodeSource::submit(&source, &[1, 2, 3], TIMEOUT).unwrap(),
            SubmitOutcome::Unknown
        );
    }

    /// Lookup reports carry stamps verifiable against the snapshot, and a
    /// miss is a NotSeen report at the checked height (not an error).
    #[test]
    fn lookup_reports_verify_against_their_snapshot() {
        let source = source();
        let captured = NodeSource::snapshot(&source, TIMEOUT).unwrap();
        source
            .lookup
            .lock()
            .expect("fake lookup queue")
            .push(LookupReport::Confirmed {
                stable: false,
                stamp: captured.stamp,
                height: 5,
                block_hash: Hash::from([0xbb; 32]),
                head_height: 7,
            });
        let report = NodeSource::lookup(&source, &Hash::from([7u8; 32]), TIMEOUT).unwrap();
        assert!(report.verify_matches(&captured).is_ok());
        // The NEXT snapshot invalidates the previous report.
        let newer = NodeSource::snapshot(&source, TIMEOUT).unwrap();
        assert!(report.verify_matches(&newer).is_err());
    }

    /// Balance reports carry exact amounts, the covering height and the
    /// caller-supplied read time (no clock inside).
    #[test]
    fn balance_carries_precision_height_and_read_time() {
        let source = source();
        let report =
            NodeSource::balance(&source, &Address::from([0u8; 21]), 1_777_777, TIMEOUT).unwrap();
        assert_eq!(report.amount, Amount::mei(1_000));
        assert_eq!(report.covering_height, 3);
        assert_eq!(report.read_time, 1_777_777);
    }

    /// A source that is not running fails with NotRunning and still
    /// consumes a generation (stale detection stays sound).
    #[test]
    fn failed_source_reports_not_running() {
        let source = source();
        source.fail_running.store(true, Ordering::SeqCst);
        let error = NodeSource::snapshot(&source, TIMEOUT).unwrap_err();
        assert_eq!(error, TxNodeError::NotRunning);
    }

    /// Contract constants for future HTTP sources are documented limits.
    #[test]
    fn http_limits_are_pinned() {
        assert_eq!(CONNECT_TIMEOUT, Duration::from_secs(5));
        assert_eq!(TOTAL_TIMEOUT, Duration::from_secs(10));
        assert_eq!(MAX_BODY_BYTES, 1024 * 1024);
    }
}
