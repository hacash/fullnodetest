use super::source_tests::{serial, source_of};
use super::transport::{KIND_EMBEDDED_DEVKIT, cache_note_capture, cache_record_balance};
use super::*;
use crate::wallet::tx::node;
impl SourceRegistry {
    #[cfg(test)]
    pub(crate) fn watch_balance(&self, address: &str, now: u64) -> Result<BalanceReportDto> {
        self.watch_balance_explicit(address, now, false)
    }
}
use crate::wallet::tx::node::{
    BalanceReport as NodeBalanceReport, FeeQuote as NodeFeeQuote, LookupReport as NodeLookup,
    PreflightReport as NodePreflight, SourceId, SourceSnapshot, SourceStamp,
};
use field::Hash;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

const TIMEOUT: Duration = Duration::from_secs(1);
const NOW: u64 = 1_766_300_000;

fn genesis() -> Hash {
    Hash::from([1u8; 32])
}

// --- fake source (the node.rs test pattern, localized) -------------------

struct FakeSource {
    id: AtomicU64,
    generation: AtomicU64,
    chain_id: AtomicU64,
    fail_running: AtomicBool,
    balance: Mutex<Option<(field::Amount, u64)>>,
    balance_error: AtomicBool,
    submit: Mutex<Vec<node::SubmitOutcome>>,
    lookup: Mutex<Vec<node::LookupReport>>,
    floor_purity: AtomicU64,
}

impl FakeSource {
    fn new(id: u64) -> Self {
        Self {
            id: AtomicU64::new(id),
            generation: AtomicU64::new(0),
            chain_id: AtomicU64::new(56_832),
            fail_running: AtomicBool::new(false),
            balance: Mutex::new(Some((field::Amount::mei(2), 7))),
            balance_error: AtomicBool::new(false),
            submit: Mutex::new(Vec::new()),
            lookup: Mutex::new(Vec::new()),
            floor_purity: AtomicU64::new(0),
        }
    }
}

impl node::NodeSource for FakeSource {
    fn id(&self) -> SourceId {
        SourceId(self.id.load(Ordering::SeqCst))
    }

    fn snapshot(&self, _: Duration) -> std::result::Result<SourceSnapshot, node::TxNodeError> {
        if self.fail_running.load(Ordering::SeqCst) {
            return Err(node::TxNodeError::NotRunning);
        }
        let generation = self.generation.fetch_add(1, Ordering::SeqCst) + 1;
        Ok(SourceSnapshot {
            stamp: SourceStamp {
                source_id: self.id(),
                generation,
                chain_id: self.chain_id.load(Ordering::SeqCst) as u32,
                genesis_hash: genesis(),
            },
            tip_height: 7,
            tip_hash: Hash::from([0xaa; 32]),
            tip_time: 1_700_000_000,
            synced: true,
        })
    }

    fn balance(
        &self,
        addr: &field::Address,
        read_time: u64,
        _: Duration,
    ) -> std::result::Result<NodeBalanceReport, node::TxNodeError> {
        if self.balance_error.load(Ordering::SeqCst) {
            return Err(node::TxNodeError::NotRunning);
        }
        let snapshot = node::NodeSource::snapshot(self, TIMEOUT)?;
        let (amount, height) = self
            .balance
            .lock()
            .expect("fake balance")
            .clone()
            .expect("fake balance configured");
        Ok(NodeBalanceReport {
            stamp: snapshot.stamp,
            address: *addr,
            amount,
            covering_height: height,
            read_time,
        })
    }

    fn fee_quote(
        &self,
        signed_size: usize,
        _: Duration,
    ) -> std::result::Result<NodeFeeQuote, node::TxNodeError> {
        let snapshot = node::NodeSource::snapshot(self, TIMEOUT)?;
        Ok(NodeFeeQuote {
            stamp: snapshot.stamp,
            floor_fee_purity: self.floor_purity.load(Ordering::SeqCst),
            unit: "shuo_per_billing_byte",
            applicable_height: 7,
            suggested_fee_purity: None,
            for_size: signed_size,
        })
    }

    fn preflight(
        &self,
        _: &[u8],
        _: Duration,
    ) -> std::result::Result<NodePreflight, node::TxNodeError> {
        let snapshot = node::NodeSource::snapshot(self, TIMEOUT)?;
        Ok(NodePreflight {
            stamp: snapshot.stamp,
            applied: true,
            rejection: None,
            base_head_height: 7,
            base_head_hash: Hash::from([0xaa; 32]),
        })
    }

    fn submit(
        &self,
        _: &[u8],
        _: Duration,
    ) -> std::result::Result<node::SubmitOutcome, node::TxNodeError> {
        Ok(self
            .submit
            .lock()
            .expect("fake submit")
            .pop()
            .unwrap_or(node::SubmitOutcome::Unknown))
    }

    fn lookup(&self, _: &Hash, _: Duration) -> std::result::Result<NodeLookup, node::TxNodeError> {
        let snapshot = node::NodeSource::snapshot(self, TIMEOUT)?;
        let stamp = snapshot.stamp;
        Ok(self
            .lookup
            .lock()
            .expect("fake lookup")
            .pop()
            .unwrap_or(NodeLookup::NotSeen {
                stamp,
                checked_height: 7,
            }))
    }
}

/// Persistence roundtrip: save mints + selects the embedded source and
/// writes the versioned file; reopening the registry restores the list
/// and the active id.
#[test]
fn registry_persists_selection_and_reloads() {
    let _serial = serial();
    let root = tempfile::tempdir().unwrap();
    let registry = SourceRegistry::new(root.path());
    // §4.2: an untouched registry is EMPTY — nothing is confirmed, no
    // fallback source exists.
    let report = registry.status_report().unwrap();
    assert!(report.sources.is_empty());
    assert_eq!(report.active_id, None);
    assert!(report.snapshot.is_none());

    // Selecting an unknown configured id is rejected before anything is
    // written.
    let config = SourceSaveConfig {
        kind: None,
        url: None,
        locale: None,
        id: Some("7".to_owned()),
        label: None,
    };
    assert!(matches!(registry.save(&config), Err(Error::NotFound)));
    assert!(!root.path().join(SOURCE_REGISTRY_FILE).exists());

    let config = SourceSaveConfig {
        kind: None,
        url: None,
        locale: None,
        id: None,
        label: Some(" 测试节点 ".to_owned()),
    };
    let report = registry.save(&config).unwrap();
    assert_eq!(report.sources.len(), 1);
    let entry = &report.sources[0];
    assert_eq!(entry.kind, KIND_EMBEDDED_DEVKIT);
    assert_eq!(entry.label, "测试节点");
    assert_eq!(report.active_id.as_deref(), Some(entry.id.as_str()));
    // The real devkit node started: a stamped snapshot is present.
    let snapshot = report.snapshot.expect("devkit snapshot");
    assert_eq!(
        snapshot.chain_id,
        crate::wallet::tx::profile::DEVKIT_TEST_CHAIN_ID.to_string()
    );
    assert_eq!(
        snapshot.genesis_hash,
        hex::encode(crate::wallet::tx::profile::DEVKIT_TEST_GENESIS_HASH)
    );
    assert_eq!(snapshot.tip_height, Some(0));
    assert!(snapshot.synced);
    assert!(snapshot.capabilities.contains(&"balance"));
    assert!(snapshot.capabilities.contains(&"fee_quote"));
    assert!(snapshot.capabilities.contains(&"submit"));
    assert!(snapshot.capabilities.contains(&"lookup"));
    assert!(!snapshot.capabilities.contains(&"address_history"));
    assert_eq!(snapshot.source_id, entry.id);

    // Roundtrip: a fresh registry over the same data dir restores the
    // selection (重启仍能选回来源).
    drop(registry);
    let reloaded = SourceRegistry::new(root.path());
    let report = reloaded.status_report().unwrap();
    assert_eq!(report.sources.len(), 1);
    assert_eq!(report.sources[0].label, "测试节点");
    assert_eq!(report.active_id.as_deref(), Some(entry.id.as_str()));
    // The stored file is versioned JSON of the pinned shape.
    let raw = std::fs::read(root.path().join(SOURCE_REGISTRY_FILE)).unwrap();
    let parsed: StoredRegistry = serde_json::from_slice(&raw).unwrap();
    assert_eq!(parsed.version, SOURCE_REGISTRY_VERSION);
    assert_eq!(parsed.sources.len(), 1);
    reloaded.shutdown();
}

// --- balance cache semantics --------------------------------------------

/// value/zero/stale/unknown transitions plus generation staleness, all
/// against one address (§4.2 balance semantics, V02 logic level).
#[test]
fn balance_cache_transitions_and_generation_staleness() {
    let _serial = serial();
    balance_cache_reset();
    let address = source_of(71);

    // No read yet: unknown, never a silent zero.
    assert_eq!(cached_balance_dto(&address).state, BALANCE_STATE_UNKNOWN);
    assert_eq!(fresh_cached_balance(&address), None);

    // A successful read of a non-zero amount: value, fresh at its own
    // generation.
    let source = FakeSource::new(3);
    let addr =
        field::Address::from_readable(&address, sdk::mainnet_address_policy().context()).unwrap();
    let report = node::NodeSource::balance(&source, &addr, 100, TIMEOUT).unwrap();
    cache_record_balance(&report, 200);
    let dto = cached_balance_dto(&address);
    assert_eq!(dto.state, BALANCE_STATE_VALUE);
    assert_eq!(dto.amount_zhu, "200");
    assert_eq!(dto.height, Some(7));
    assert_eq!(dto.read_at, Some(100));
    assert_eq!(fresh_cached_balance(&address), Some((200, Some(7))));

    // A NEWER capture on the same source expires the entry (generation
    // staleness): the draft path falls back to Unverified.
    let newer = node::NodeSource::snapshot(&source, TIMEOUT).unwrap();
    cache_note_capture(
        &newer.stamp.source_id.0.to_string(),
        newer.stamp.generation,
        newer.tip_height,
    );
    assert_eq!(fresh_cached_balance(&address), None);
    // The UI still sees the last value, now explicitly stale only after
    // a failure; a superseded-but-untouched entry stays `value` in the
    // DTO but never passes the fresh gate.
    assert_eq!(cached_balance_dto(&address).state, BALANCE_STATE_STALE);

    // A failed read keeps the previous value and marks it stale.
    cache_mark_failure(&address);
    let dto = cached_balance_dto(&address);
    assert_eq!(dto.state, BALANCE_STATE_STALE);
    assert_eq!(dto.amount_zhu, "200");
    assert_eq!(fresh_cached_balance(&address), None);

    // Failure with no entry stays unknown (no invented zero).
    cache_mark_failure(&address);
    assert_eq!(cached_balance_dto(&address).state, BALANCE_STATE_STALE);
    balance_cache_reset();
    cache_mark_failure(&address);
    assert_eq!(cached_balance_dto(&address).state, BALANCE_STATE_UNKNOWN);

    // A zero read is reportable (only when covered by a successful read).
    balance_cache_reset();
    let source = FakeSource::new(4);
    source
        .balance
        .lock()
        .expect("fake")
        .replace((field::Amount::zero(), 3));
    let report = node::NodeSource::balance(&source, &addr, 100, TIMEOUT).unwrap();
    cache_record_balance(&report, 0);
    assert_eq!(cached_balance_dto(&address).state, BALANCE_STATE_ZERO);
    assert_eq!(fresh_cached_balance(&address), Some((0, Some(3))));
    balance_cache_reset();
}

/// The fresh gate also requires the SAME source: another source's newer
/// capture must not validate this entry.
#[test]
fn balance_cache_requires_the_same_source() {
    let _serial = serial();
    balance_cache_reset();
    let address = source_of(72);
    let source = FakeSource::new(5);
    let addr =
        field::Address::from_readable(&address, sdk::mainnet_address_policy().context()).unwrap();
    let report = node::NodeSource::balance(&source, &addr, 100, TIMEOUT).unwrap();
    cache_record_balance(&report, 300);
    assert!(fresh_cached_balance(&address).is_some());

    // A capture from a DIFFERENT source id invalidates the entry even at
    // the same generation number (切源竞态).
    let other = FakeSource::new(6);
    let newer = node::NodeSource::snapshot(&other, TIMEOUT).unwrap();
    cache_note_capture(
        &newer.stamp.source_id.0.to_string(),
        newer.stamp.generation,
        9,
    );
    assert_eq!(fresh_cached_balance(&address), None);
    balance_cache_reset();
}

/// Height staleness: an entry whose covering height is behind the
/// recorded tip of its generation is not fresh (height not behind
/// current tip).
#[test]
fn balance_cache_requires_a_covering_height() {
    let _serial = serial();
    balance_cache_reset();
    let address = source_of(73);
    let source = FakeSource::new(8);
    let addr =
        field::Address::from_readable(&address, sdk::mainnet_address_policy().context()).unwrap();
    let report = node::NodeSource::balance(&source, &addr, 100, TIMEOUT).unwrap();
    cache_record_balance(&report, 400);
    // Same generation, but a recorded tip beyond the entry's coverage
    // (e.g. a newer head seen without a fresh balance read): not fresh.
    let id = report.stamp.source_id.0.to_string();
    let generation = report.stamp.generation;
    cache_note_capture(&id, generation, 99);
    assert_eq!(fresh_cached_balance(&address), None);
    // And a tip at or below the coverage is fresh again (same generation).
    cache_note_capture(&id, generation, 7);
    assert_eq!(fresh_cached_balance(&address), Some((400, Some(7))));
    balance_cache_reset();
}

/// Integration of the draft seam: with a fresh cached balance the draft
/// is created balanceUnverified=false, and an insufficient fresh balance
/// blocks creation instead of pretending coverage.
#[test]
fn draft_create_uses_the_fresh_cache() {
    let _serial = serial();
    use crate::wallet::tx::profile;
    use crate::wallet::tx::review;

    balance_cache_reset();
    let payer = source_of(74);
    let recipient = source_of(75);
    let accounts = vec![PublicAccount {
        id: payer.clone(),
        address: payer.clone(),
        label: String::new(),
        kind: "watch",
    }];

    // Fresh value of 3 HAC covers 1.25 HAC + 0.001 HAC.
    let source = FakeSource::new(9);
    let report = node::NodeSource::balance(
        &source,
        &field::Address::from_readable(&payer, sdk::mainnet_address_policy().context()).unwrap(),
        100,
        TIMEOUT,
    )
    .unwrap();
    cache_record_balance(&report, 300_000_000);
    let params = DraftParams {
        profile: None,
        fee_payer: None,
        account_id: None,
        address: payer.clone(),
        recipient: recipient.clone(),
        amount_zhu: "125000000".to_owned(),
        fee_zhu: "100000".to_owned(),
        timestamp_sec: Some(NOW),
    };
    let dir = tempfile::tempdir().unwrap();
    let created = draft_create(&accounts, &params, dir.path(), NOW).unwrap();
    assert!(!created.balance_unverified);
    let unsigned = hex::decode(&created.unsigned_hex).unwrap();
    let reviewed =
        review::review_hac_v1(&profile::ChainProfile::devkit_test(), &unsigned, NOW).unwrap();
    assert_eq!(reviewed.recipient().to_readable(), recipient);

    // Unknown balance again: the §4.3 Unverified path.
    balance_cache_reset();
    let created = draft_create(&accounts, &params, dir.path(), NOW).unwrap();
    assert!(created.balance_unverified);

    // Fresh but insufficient: the §3.2 shortfall is an explicit reject.
    let report = node::NodeSource::balance(
        &source,
        &field::Address::from_readable(&payer, sdk::mainnet_address_policy().context()).unwrap(),
        200,
        TIMEOUT,
    )
    .unwrap();
    cache_record_balance(&report, 1_000);
    assert!(matches!(
        draft_create(&accounts, &params, dir.path(), NOW),
        Err(Error::InsufficientBalance)
    ));
    balance_cache_reset();
}

// --- gateway adapter mapping ---------------------------------------------

/// Fake NodeSource -> TxGateway outputs: identity, snapshot fields,
/// balance precision, fee conversion, submit classes and lookup shapes.
#[test]
fn gateway_adapter_maps_sources_onto_the_mirror() {
    let fake = FakeSource::new(12);
    let gateway = GatewayFromSource::new(Arc::new(fake) as Arc<dyn node::NodeSource>);
    assert_eq!(submit::TxGateway::source_id(&gateway), "12");

    let snapshot = submit::TxGateway::snapshot(&gateway).unwrap();
    assert_eq!(snapshot.source_id, "12");
    assert_eq!(snapshot.generation, 1);
    assert_eq!(snapshot.chain_id, 56_832);
    assert_eq!(snapshot.genesis_hash, *genesis().as_array());
    assert_eq!(snapshot.tip_height, 7);
    assert_eq!(snapshot.tip_hash, hex::encode([0xaa; 32]));
    assert!(snapshot.synced);

    // Balance keeps exact zhu precision (2 HAC = 2*248^... mei-scale:
    // Amount::mei(2) is 2 HAC = 200_000_000 zhu).
    let address = source_of(76);
    let balance = submit::TxGateway::balance(&gateway, &address).unwrap();
    assert_eq!(balance.amount_zhu, 200_000_000);
    assert_eq!(balance.state, submit::BalanceState::Value);
    assert_eq!(balance.height, Some(7));

    // Fee floor conversion: purity floor 0 stays Some(0) (no floor).
    let quote = submit::TxGateway::fee_quote(&gateway, 512).unwrap();
    assert_eq!(quote.floor_zhu, Some(0));
    assert_eq!(quote.suggested_zhu, None);
    assert_eq!(quote.unit, "zhu");
    assert_eq!(quote.applicable_height, Some(7));

    // A real purity floor converts with an exact ceil to zhu:
    // 1_000_000 shuo/byte * 512 bytes = 512_000_000 shuo = 5.12 zhu -> 6.
    let fake_raw = FakeSource::new(12);
    fake_raw.floor_purity.store(1_000_000, Ordering::SeqCst);
    let gateway = GatewayFromSource::new(Arc::new(fake_raw) as Arc<dyn node::NodeSource>);
    let quote = submit::TxGateway::fee_quote(&gateway, 512).unwrap();
    assert_eq!(quote.floor_zhu, Some(6));

    // Submit classes pass through; unknown stays unknown.
    let fake_raw = FakeSource::new(12);
    fake_raw
        .submit
        .lock()
        .expect("fake")
        .push(node::SubmitOutcome::Accepted { relay: true });
    let gateway = GatewayFromSource::new(Arc::new(fake_raw) as Arc<dyn node::NodeSource>);
    assert_eq!(
        submit::TxGateway::submit(&gateway, &[1, 2]).unwrap(),
        submit::SubmitOutcome::Accepted {
            relay: Some("embedded".into())
        }
    );

    let fake_raw = FakeSource::new(12);
    fake_raw
        .submit
        .lock()
        .expect("fake")
        .push(node::SubmitOutcome::Rejected {
            reason: node::RejectionClass::FeeFloor,
        });
    let gateway = GatewayFromSource::new(Arc::new(fake_raw) as Arc<dyn node::NodeSource>);
    assert_eq!(
        submit::TxGateway::submit(&gateway, &[1]).unwrap(),
        submit::SubmitOutcome::Rejected {
            reason: "fee_floor".into()
        }
    );

    // Lookup shapes: confirmed carries hex block hash + head height.
    let fake_raw = FakeSource::new(12);
    let captured = node::NodeSource::snapshot(&fake_raw, TIMEOUT).unwrap();
    fake_raw
        .lookup
        .lock()
        .expect("fake")
        .push(NodeLookup::Confirmed {
            stable: false,
            stamp: captured.stamp,
            height: 5,
            block_hash: Hash::from([0xbb; 32]),
            head_height: 7,
        });
    let gateway = GatewayFromSource::new(Arc::new(fake_raw) as Arc<dyn node::NodeSource>);
    assert_eq!(
        submit::TxGateway::lookup(&gateway, &hex::encode([7u8; 32])).unwrap(),
        submit::LookupReport::Confirmed {
            stable: false,
            height: 5,
            block_hash: hex::encode([0xbb; 32]),
            head_height: 7,
        }
    );

    // Preflight maps to the local-only accepted shape.
    let fake_raw = FakeSource::new(12);
    let gateway = GatewayFromSource::new(Arc::new(fake_raw) as Arc<dyn node::NodeSource>);
    let report = submit::TxGateway::preflight(&gateway, &[1]).unwrap();
    assert!(report.local_only);
    assert_eq!(report.outcome, submit::PreflightOutcome::Accepted);
    assert_eq!(report.base_height, Some(7));
}

/// A source-side ChainMismatch propagates through the adapter as a
/// rejected response (the engine then answers SourceUnavailable), and a
/// failed source maps to Unavailable.
#[test]
fn gateway_adapter_propagates_chain_mismatch() {
    let fake = FakeSource::new(13);
    let gateway = GatewayFromSource::new(Arc::new(fake) as Arc<dyn node::NodeSource>);
    // Malformed tx_id: rejected before any node call.
    assert!(matches!(
        submit::TxGateway::lookup(&gateway, "nothex"),
        Err(submit::TxNodeError::InvalidResponse(_))
    ));

    let fake_raw = FakeSource::new(13);
    fake_raw.fail_running.store(true, Ordering::SeqCst);
    let gateway = GatewayFromSource::new(Arc::new(fake_raw) as Arc<dyn node::NodeSource>);
    assert!(matches!(
        submit::TxGateway::snapshot(&gateway),
        Err(submit::TxNodeError::Unavailable(_))
    ));

    // ChainMismatch: a custom source whose snapshot reports a stamp
    // contradicting itself is mapped to InvalidResponse("chain_mismatch").
    struct MismatchSource(FakeSource);
    impl node::NodeSource for MismatchSource {
        fn id(&self) -> SourceId {
            self.0.id()
        }
        fn snapshot(&self, _: Duration) -> std::result::Result<SourceSnapshot, node::TxNodeError> {
            Err(node::TxNodeError::ChainMismatch {
                report: SourceStamp {
                    source_id: SourceId(1),
                    generation: 1,
                    chain_id: 1,
                    genesis_hash: genesis(),
                },
                snapshot: SourceStamp {
                    source_id: SourceId(2),
                    generation: 2,
                    chain_id: 2,
                    genesis_hash: Hash::from([2; 32]),
                },
            })
        }
        fn balance(
            &self,
            _: &field::Address,
            _: u64,
            _: Duration,
        ) -> std::result::Result<NodeBalanceReport, node::TxNodeError> {
            Err(node::TxNodeError::ChainMismatch {
                report: SourceStamp {
                    source_id: SourceId(1),
                    generation: 1,
                    chain_id: 1,
                    genesis_hash: genesis(),
                },
                snapshot: SourceStamp {
                    source_id: SourceId(2),
                    generation: 2,
                    chain_id: 2,
                    genesis_hash: Hash::from([2; 32]),
                },
            })
        }
        fn fee_quote(
            &self,
            _: usize,
            _: Duration,
        ) -> std::result::Result<NodeFeeQuote, node::TxNodeError> {
            Err(node::TxNodeError::ChainMismatch {
                report: SourceStamp {
                    source_id: SourceId(1),
                    generation: 1,
                    chain_id: 1,
                    genesis_hash: genesis(),
                },
                snapshot: SourceStamp {
                    source_id: SourceId(2),
                    generation: 2,
                    chain_id: 2,
                    genesis_hash: Hash::from([2; 32]),
                },
            })
        }
        fn preflight(
            &self,
            _: &[u8],
            _: Duration,
        ) -> std::result::Result<NodePreflight, node::TxNodeError> {
            Err(node::TxNodeError::ChainMismatch {
                report: SourceStamp {
                    source_id: SourceId(1),
                    generation: 1,
                    chain_id: 1,
                    genesis_hash: genesis(),
                },
                snapshot: SourceStamp {
                    source_id: SourceId(2),
                    generation: 2,
                    chain_id: 2,
                    genesis_hash: Hash::from([2; 32]),
                },
            })
        }
        fn submit(
            &self,
            _: &[u8],
            _: Duration,
        ) -> std::result::Result<node::SubmitOutcome, node::TxNodeError> {
            Err(node::TxNodeError::ChainMismatch {
                report: SourceStamp {
                    source_id: SourceId(1),
                    generation: 1,
                    chain_id: 1,
                    genesis_hash: genesis(),
                },
                snapshot: SourceStamp {
                    source_id: SourceId(2),
                    generation: 2,
                    chain_id: 2,
                    genesis_hash: Hash::from([2; 32]),
                },
            })
        }
        fn lookup(
            &self,
            _: &Hash,
            _: Duration,
        ) -> std::result::Result<NodeLookup, node::TxNodeError> {
            Err(node::TxNodeError::ChainMismatch {
                report: SourceStamp {
                    source_id: SourceId(1),
                    generation: 1,
                    chain_id: 1,
                    genesis_hash: genesis(),
                },
                snapshot: SourceStamp {
                    source_id: SourceId(2),
                    generation: 2,
                    chain_id: 2,
                    genesis_hash: Hash::from([2; 32]),
                },
            })
        }
    }
    let gateway = GatewayFromSource::new(
        Arc::new(MismatchSource(FakeSource::new(14))) as Arc<dyn node::NodeSource>
    );
    let error = submit::TxGateway::snapshot(&gateway).unwrap_err();
    assert_eq!(
        error,
        submit::TxNodeError::InvalidResponse("chain_mismatch".into())
    );
    assert!(matches!(
        submit::TxGateway::balance(&gateway, "addr"),
        Err(submit::TxNodeError::InvalidResponse(_))
    ));
    assert!(matches!(
        submit::TxGateway::submit(&gateway, &[]),
        Err(submit::TxNodeError::InvalidResponse(_))
    ));
}

/// End-to-end over a REAL embedded devkit node: save starts it, the
/// gateway answers fee/balance through the adapter, and balances flow
/// into the cache (integration level for the §4.2 table).
#[test]
fn registry_with_real_devkit_serves_balance_and_gateway() {
    let _serial = serial();
    balance_cache_reset();
    let root = tempfile::tempdir().unwrap();
    let registry = SourceRegistry::new(root.path());
    let report = registry
        .save(&SourceSaveConfig {
            kind: None,
            url: None,
            locale: None,
            id: None,
            label: Some("devkit-test".to_owned()),
        })
        .unwrap();
    assert!(report.snapshot.is_some());

    // Real fee quote through the installed gateway: the devkit pool
    // floor is 0 purity -> Some(0) zhu.
    let gateway = registry.gateway_for(None).unwrap();
    let quote = submit::TxGateway::fee_quote(gateway.as_ref(), 256).unwrap();
    assert_eq!(quote.floor_zhu, Some(0));
    assert_eq!(quote.unit, "zhu");

    // Real balance read through watch_balance: the devkit producer is
    // funded at genesis, a stranger reads as zero — and only the
    // successful zero is shown (never a silent zero).
    let producer = devchain::dev_producer(&sdk::mainnet_address_policy());
    let producer_text = producer.to_readable();
    let dto = registry.watch_balance(&producer_text, 1_000).unwrap();
    assert_eq!(dto.state, BALANCE_STATE_VALUE);
    assert!(dto.amount_zhu != "0");
    assert_eq!(dto.height, Some(0));
    assert!(fresh_cached_balance(&producer_text).is_some());

    let stranger = crate::wallet::account::public_identity(&[42; 32])
        .unwrap()
        .address;
    let dto = registry.watch_balance(&stranger, 1_100).unwrap();
    assert_eq!(dto.state, BALANCE_STATE_ZERO);
    assert_eq!(dto.amount_zhu, "0");

    // watch_balance updates cache_note_capture via the balance stamps;
    // the second read (generation +1) made the FIRST entry stale for the
    // draft gate.
    assert_eq!(fresh_cached_balance(&producer_text), None);

    // The requested-id gate: the active id passes, unknown ids do not.
    let active = report.active_id.clone().unwrap();
    registry.gateway_for(Some(&active)).unwrap();
    assert!(matches!(
        registry.gateway_for(Some("999")),
        Err(Error::NotFound)
    ));
    assert!(matches!(
        registry.gateway_for(Some("abc")),
        Err(Error::NotFound)
    ));

    // A malformed address is a rejected request, never an invented read.
    assert!(matches!(
        registry.watch_balance("not an address", 1_200),
        Err(Error::InvalidAccount)
    ));

    registry.shutdown();
    balance_cache_reset();
}
