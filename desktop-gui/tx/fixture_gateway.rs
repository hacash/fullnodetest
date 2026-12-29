//! Test-only DevKit lifecycle, harness control and in-process gateway.
//! This module has no role in HTTP source selection or mainnet payments.
use super::*;
use crate::wallet::tx::node;
use desktop_tests::local_node::LocalNode;

// Reuse the application's actual HTTP implementation unchanged.
#[path = "http_transport.rs"]
mod http;

pub(crate) const SPONSORED: bool = true;
pub(super) const KIND_EMBEDDED_DEVKIT: &str = "embedded-devkit";

pub(super) fn entries(stored: &StoredRegistry) -> Vec<SourceEntryDto> {
    let mut rows = http::entries(stored);
    rows.extend(
        stored
            .sources
            .iter()
            .filter(|s| s.kind == KIND_EMBEDDED_DEVKIT)
            .map(|s| SourceEntryDto {
                id: s.id.clone(),
                kind: s.kind.clone(),
                url: None,
                label: s.label.clone(),
                created_at: s.created_at,
            }),
    );
    rows
}

pub(super) fn select(
    stored: &mut StoredRegistry,
    config: &SourceSaveConfig,
) -> Result<StoredSource> {
    if config.url.is_some()
        || config
            .kind
            .as_deref()
            .is_some_and(|k| k != KIND_EMBEDDED_DEVKIT)
    {
        return http::select(stored, config);
    }
    let selected = if let Some(id) = &config.id {
        if config.kind.is_some() {
            return Err(Error::UnsupportedFormat);
        }
        let entry = stored
            .sources
            .iter()
            .find(|s| s.id == *id)
            .ok_or(Error::NotFound)?;
        if entry.kind != KIND_EMBEDDED_DEVKIT {
            return http::select(stored, config);
        }
        entry.clone()
    } else if let Some(entry) = stored
        .sources
        .iter()
        .find(|s| s.kind == KIND_EMBEDDED_DEVKIT)
    {
        entry.clone()
    } else {
        let id = stored
            .sources
            .iter()
            .filter_map(|s| parse_source_id(&s.id).ok())
            .max()
            .unwrap_or(0)
            .checked_add(1)
            .ok_or(Error::IoFailed)?;
        let entry = StoredSource {
            id: id.to_string(),
            kind: KIND_EMBEDDED_DEVKIT.into(),
            url: None,
            label: vault::checked_label(
                config
                    .label
                    .clone()
                    .unwrap_or_else(|| KIND_EMBEDDED_DEVKIT.into()),
            )?,
            created_at: unix_now(),
        };
        stored.sources.push(entry.clone());
        entry
    };
    if selected.url.is_some() {
        return Err(Error::UnsupportedFormat);
    }
    stored.active_id = Some(selected.id.clone());
    Ok(selected)
}

pub(super) enum Connection {
    Http(http::Connection),
    Local(Devkit),
}

pub(super) struct Devkit {
    file: PathBuf,
    controller: Arc<Mutex<LocalNode>>,
    source: Arc<node::LocalNodeSource>,
}

pub(super) fn connect(file: &Path, selected: &StoredSource) -> Result<Connection> {
    if selected.kind != KIND_EMBEDDED_DEVKIT {
        return http::connect(file, selected).map(Connection::Http);
    }
    Devkit::start(file, &selected.id).map(Connection::Local)
}

impl Connection {
    pub(super) fn supports_sponsorship(&self) -> bool {
        match self {
            Self::Local(_) => true,
            Self::Http(http) => http.supports_sponsorship(),
        }
    }

    pub(super) fn status(&self) -> Result<Option<SourceStatusDto>> {
        match self {
            Self::Http(http) => http.status(),
            Self::Local(local) => {
                local.fixture_control()?;
                Ok(capture_source_status(
                    local.source.as_ref(),
                    &local.controller,
                ))
            }
        }
    }

    pub(super) fn read_balance(
        &mut self,
        address: String,
        now: u64,
        explicit: bool,
        observed_account: bool,
    ) -> Result<BalanceReportDto> {
        match self {
            Self::Http(http) => http.read_balance(address, now, explicit, observed_account),
            Self::Local(local) => Devkit::fixture_balance(&local.source, address, now),
        }
    }

    pub(super) fn gateway(
        &self,
        stored: &StoredRegistry,
        requested: Option<&str>,
    ) -> Result<Arc<dyn submit::TxGateway>> {
        match self {
            Self::Http(http) => http.gateway(stored, requested),
            Self::Local(local) => local.fixture_gateway(stored, requested),
        }
    }
}

/// Timeout handed to [`node::NodeSource`] calls. The in-process source is
/// synchronous and ignores it; the constant is the future HTTP contract.
const SOURCE_CALL_TIMEOUT: Duration = TOTAL_TIMEOUT;
/// Upper bound for waiting on the embedded node's startup inside
/// `wallet_source_save`. The devkit assembly is in-process; the a2 fixture
/// tests use a 5 s deadline, so 30 s is a conservative ceiling.
const SOURCE_START_TIMEOUT: Duration = Duration::from_secs(30);

/// Record a successful, covered balance read: the entry carries the report's
/// full stamp, and the covering height doubles as that generation's tip
/// reference (the balance read happens at the node head, so the covering
/// height is not behind it).
pub(super) fn cache_record_balance(report: &node::BalanceReport, amount_zhu: u128) {
    let state = if report.amount.is_zero() {
        BALANCE_STATE_ZERO
    } else {
        BALANCE_STATE_VALUE
    };
    let source_id = report.stamp.source_id.0.to_string();
    let mut cache = cache_lock();
    cache.latest = Some(LatestCapture {
        source_id: source_id.clone(),
        generation: report.stamp.generation,
        tip_height: report.covering_height,
    });
    cache.entries.insert(
        report.address.to_readable(),
        CachedBalance {
            source_id,
            generation: report.stamp.generation,
            height: report.covering_height,
            read_at: report.read_time,
            amount_zhu,
            state,
        },
    );
}

/// Note a generation-bearing capture that is not a balance read (source
/// status refresh). Entries from older generations stop being fresh.
pub(super) fn cache_note_capture(source_id: &str, generation: u64, tip_height: u64) {
    let mut cache = cache_lock();
    let same_source = cache
        .latest
        .as_ref()
        .is_some_and(|latest| latest.source_id == source_id);
    let superseded = same_source
        && cache
            .latest
            .as_ref()
            .is_some_and(|latest| latest.generation > generation);
    if !superseded {
        cache.latest = Some(LatestCapture {
            source_id: source_id.to_owned(),
            generation,
            tip_height,
        });
    }
}

// --- NodeSource -> TxGateway adapter -----------------------------------------

/// Map a pinned [`node::TxNodeError`] onto the local mirror's classes. The
/// wallet `Error` mapping at the IPC seam stays coarse (`Error::
/// SourceUnavailable`), so the classification matters only for evidence
/// notes; `ChainMismatch` is a response that contradicts the captured
/// identity, hence `InvalidResponse`.
fn map_node_error(error: node::TxNodeError) -> submit::TxNodeError {
    match error {
        node::TxNodeError::NotRunning => submit::TxNodeError::Unavailable("not_running".into()),
        node::TxNodeError::ChainMismatch { .. } => {
            submit::TxNodeError::InvalidResponse("chain_mismatch".into())
        }
        node::TxNodeError::Unavailable { class } => {
            submit::TxNodeError::Unavailable(class.unwrap_or("unavailable").into())
        }
        node::TxNodeError::InvalidInput(_) => {
            submit::TxNodeError::InvalidResponse("invalid_input".into())
        }
    }
}

/// Map a node rejection family onto the stable class string carried in
/// journal attempts and submit outcomes.
fn rejection_class_text(reason: node::RejectionClass) -> String {
    match reason {
        node::RejectionClass::Decode => "decode".into(),
        node::RejectionClass::Policy => "policy".into(),
        node::RejectionClass::FeeFloor => "fee_floor".into(),
        node::RejectionClass::Protocol => "protocol".into(),
        node::RejectionClass::Capacity => "capacity".into(),
        node::RejectionClass::Other(raw) => raw.into(),
    }
}

/// The §7.2 provider adapter: one [`node::NodeSource`] seen through the
/// local [`submit::TxGateway`] mirror. Every call captures a fresh stamp on
/// the source side; chain identity re-verification happens in the submit
/// engine exactly as with the previous fake gateways.
pub(crate) struct GatewayFromSource {
    source: Arc<dyn node::NodeSource>,
    /// Stable decimal spelling of the wallet-minted SourceId, fixed at
    /// construction so `source_id()` can borrow it.
    source_id: String,
    timeout: Duration,
}

impl GatewayFromSource {
    pub(crate) fn new(source: Arc<dyn node::NodeSource>) -> Self {
        let source_id = source.id().0.to_string();
        Self {
            source,
            source_id,
            timeout: SOURCE_CALL_TIMEOUT,
        }
    }
}

impl submit::TxGateway for GatewayFromSource {
    fn source_id(&self) -> &str {
        &self.source_id
    }

    fn snapshot(&self) -> std::result::Result<submit::SourceSnapshot, submit::TxNodeError> {
        let snapshot = node::NodeSource::snapshot(self.source.as_ref(), self.timeout)
            .map_err(map_node_error)?;
        Ok(submit::SourceSnapshot {
            source_id: snapshot.stamp.source_id.0.to_string(),
            generation: snapshot.stamp.generation,
            chain_id: snapshot.stamp.chain_id,
            genesis_hash: *snapshot.stamp.genesis_hash.as_array(),
            tip_height: snapshot.tip_height,
            tip_hash: hex::encode(snapshot.tip_hash.as_array()),
            tip_time: snapshot.tip_time,
            synced: snapshot.synced,
        })
    }

    fn balance(
        &self,
        address: &str,
    ) -> std::result::Result<submit::BalanceReport, submit::TxNodeError> {
        let addr = field::Address::from_readable(address, sdk::mainnet_address_policy().context())
            .map_err(|_| submit::TxNodeError::InvalidResponse("invalid_address".into()))?;
        let report =
            node::NodeSource::balance(self.source.as_ref(), &addr, unix_now(), self.timeout)
                .map_err(map_node_error)?;
        let amount_zhu = report
            .amount
            .to_zhu_u128_exact()
            .map_err(|_| submit::TxNodeError::InvalidResponse("amount_precision".into()))?;
        Ok(submit::BalanceReport {
            address: report.address.to_readable(),
            amount_zhu,
            state: if report.amount.is_zero() {
                submit::BalanceState::Zero
            } else {
                submit::BalanceState::Value
            },
            height: Some(report.covering_height),
        })
    }

    fn fee_quote(
        &self,
        signed_size: usize,
    ) -> std::result::Result<submit::FeeQuote, submit::TxNodeError> {
        let quote = node::NodeSource::fee_quote(self.source.as_ref(), signed_size, self.timeout)
            .map_err(map_node_error)?;
        // The source floor is a shuo-per-billing-byte purity; the gateway
        // contract carries a total zhu floor for THIS size, so the conversion
        // happens here (see `floor_fee_zhu`). No estimator exists on this
        // source: suggested stays None (an estimate is never a floor).
        let floor_zhu = floor_fee_zhu(quote.floor_fee_purity, quote.for_size);
        Ok(submit::FeeQuote {
            floor_zhu,
            suggested_zhu: quote
                .suggested_fee_purity
                .and_then(|purity| floor_fee_zhu(purity, quote.for_size)),
            unit: "zhu".into(),
            applicable_height: Some(quote.applicable_height),
        })
    }

    fn preflight(
        &self,
        signed: &[u8],
    ) -> std::result::Result<submit::PreflightReport, submit::TxNodeError> {
        let report = node::NodeSource::preflight(self.source.as_ref(), signed, self.timeout)
            .map_err(map_node_error)?;
        // The in-process source never lets the bytes leave this process.
        let outcome = if report.applied {
            submit::PreflightOutcome::Accepted
        } else {
            submit::PreflightOutcome::Rejected {
                classification: report.rejection.unwrap_or("preflight_rejected").to_owned(),
            }
        };
        Ok(submit::PreflightReport {
            local_only: true,
            outcome,
            base_height: Some(report.base_head_height),
        })
    }

    fn submit(
        &self,
        signed: &[u8],
    ) -> std::result::Result<submit::SubmitOutcome, submit::TxNodeError> {
        let outcome = node::NodeSource::submit(self.source.as_ref(), signed, self.timeout)
            .map_err(map_node_error)?;
        Ok(match outcome {
            node::SubmitOutcome::Accepted { relay } => submit::SubmitOutcome::Accepted {
                // The pinned shape keeps an optional relay identifier; the
                // embedded source reports propagation intent as a flag only.
                relay: relay.then(|| "embedded".to_owned()),
            },
            node::SubmitOutcome::KnownDuplicate => submit::SubmitOutcome::KnownDuplicate,
            node::SubmitOutcome::Rejected { reason } => submit::SubmitOutcome::Rejected {
                reason: rejection_class_text(reason),
            },
            // Ambiguous stays unknown; no "broadcast" is ever invented.
            node::SubmitOutcome::Unknown => submit::SubmitOutcome::Unknown,
        })
    }

    fn lookup(
        &self,
        tx_id: &str,
    ) -> std::result::Result<submit::LookupReport, submit::TxNodeError> {
        self.lookup_verified(tx_id, None)
    }

    fn lookup_by_id_and_hash(
        &self,
        tx_id: &str,
        expected_hash: &str,
    ) -> std::result::Result<submit::LookupReport, submit::TxNodeError> {
        self.lookup_verified(tx_id, Some(expected_hash))
    }
}

impl GatewayFromSource {
    fn lookup_verified(
        &self,
        tx_id: &str,
        expected_hash: Option<&str>,
    ) -> std::result::Result<submit::LookupReport, submit::TxNodeError> {
        let mut hash = [0u8; 32];
        if tx_id.len() != 64 || hex::decode_to_slice(tx_id, &mut hash).is_err() {
            return Err(submit::TxNodeError::InvalidResponse("invalid_tx_id".into()));
        }
        let tx_id = field::Hash::from(hash);
        let report = match expected_hash {
            Some(text) => {
                let mut hash = [0u8; 32];
                hex::decode_to_slice(text, &mut hash).map_err(|_| {
                    submit::TxNodeError::InvalidResponse("invalid_expected_hash".into())
                })?;
                self.source
                    .lookup_by_id_and_hash(&tx_id, &field::Hash::from(hash), self.timeout)
            }
            None => self.source.lookup(&tx_id, self.timeout),
        }
        .map_err(map_node_error)?;
        Ok(match report {
            node::LookupReport::InPool { head_height: _, .. } => submit::LookupReport::InPool,
            node::LookupReport::Confirmed {
                stable,
                height,
                block_hash,
                head_height,
                ..
            } => submit::LookupReport::Confirmed {
                stable,
                height,
                block_hash: hex::encode(block_hash.as_array()),
                head_height,
            },
            node::LookupReport::NotSeen { checked_height, .. } => submit::LookupReport::NotSeen {
                checked_height: Some(checked_height),
            },
            node::LookupReport::Unavailable { reason, .. } => submit::LookupReport::Unavailable {
                reason: match reason {
                    node::UnavailableReason::DataUnavailable => "data_unavailable".into(),
                    node::UnavailableReason::SourceDown => "source_down".into(),
                },
            },
        })
    }
}

/// Live §4.2 snapshot of a started source: stamped identity + tip from the
/// [`node::NodeSource`], capability flags from the embedded controller's
/// typed status. `None` when the source cannot answer (not started,
/// starting, failed) — the UI then shows the explicit not-connected state.
pub(super) fn capture_source_status(
    source: &dyn node::NodeSource,
    controller: &Mutex<LocalNode>,
) -> Option<SourceStatusDto> {
    let snapshot = node::NodeSource::snapshot(source, SOURCE_CALL_TIMEOUT).ok()?;
    cache_note_capture(
        &snapshot.stamp.source_id.0.to_string(),
        snapshot.stamp.generation,
        snapshot.tip_height,
    );
    let capabilities = controller
        .lock()
        .ok()
        .map(|mut local| capabilities_of(local.snapshot()))
        .unwrap_or_default();
    Some(SourceStatusDto {
        chain_identity_verified: true,
        source_id: snapshot.stamp.source_id.0.to_string(),
        generation: snapshot.stamp.generation,
        chain_id: snapshot.stamp.chain_id.to_string(),
        genesis_hash: hex::encode(snapshot.stamp.genesis_hash.as_array()),
        tip_height: Some(snapshot.tip_height),
        tip_hash: Some(hex::encode(snapshot.tip_hash.as_array())),
        tip_time: Some(snapshot.tip_time),
        synced: snapshot.synced,
        capabilities,
    })
}

/// Map the embedded node's typed capability flags onto the UI capability
/// vocabulary (`balance | fee_quote | submit | lookup`; `address_history`
/// only ever appears with an index, which the embedded node has none of).
fn capabilities_of(status: desktop_tests::local_node::Status) -> Vec<&'static str> {
    let caps = status.node.snapshot.capabilities;
    let mut out = Vec::new();
    if caps.balance_hac {
        out.push("balance");
    }
    if caps.fee_info {
        out.push("fee_quote");
    }
    if caps.submit_signed_transaction {
        out.push("submit");
    }
    if caps.confirmed_transaction {
        out.push("lookup");
    }
    out
}

impl Devkit {
    /// Local file control used only by the synthetic GTK test harness.
    /// No additional IPC command, capability, or listener is published.
    fn fixture_control(&self) -> Result<()> {
        let Some(configured) = std::env::var_os("HACASH_WALLET_TEST_ROOT") else {
            return Ok(());
        };
        let root = self.file.parent().ok_or(Error::IoFailed)?;
        let Ok(canonical) = root.canonicalize() else {
            return Ok(());
        };
        let temporary = std::env::temp_dir()
            .canonicalize()
            .map_err(|_| Error::IoFailed)?;
        if PathBuf::from(configured).canonicalize().ok().as_ref() != Some(&canonical)
            || canonical == temporary
            || !canonical.starts_with(temporary)
        {
            return Err(Error::InvalidFile);
        }
        let control = canonical.join("wallet-test-control");
        if !control.is_dir() || control.canonicalize().ok().as_ref() != Some(&control) {
            return Ok(());
        }
        let mine = control.join("mine.request");
        let lookup = control.join("peer.request");
        let request = if mine.is_file() {
            &mine
        } else if lookup.is_file() {
            &lookup
        } else {
            return Ok(());
        };
        let meta = std::fs::symlink_metadata(request).map_err(|_| Error::InvalidFile)?;
        if !meta.is_file() || meta.len() > 80 {
            return Err(Error::InvalidFile);
        }
        let input = std::fs::read_to_string(request).map_err(|_| Error::IoFailed)?;
        let controller = self.controller.lock().map_err(|_| Error::IoFailed)?;
        if controller.network() != desktop_tests::local_node::Network::DevKitTest {
            return Err(Error::ChainMismatch);
        }
        let (result, filename) = if request == &mine {
            if input.trim() != "1" {
                return Err(Error::InvalidFile);
            }
            std::fs::remove_file(request).map_err(|_| Error::IoFailed)?;
            let (height, hash) = controller
                .produce_devkit_block()
                .map_err(|_| Error::IoFailed)?;
            (
                serde_json::json!({"height":height,"blockHash":hex::encode(hash.as_array())}),
                "mine.result.json",
            )
        } else {
            use desktop_tests::local_node::LookupReport;
            let mut raw = [0u8; 32];
            hex::decode_to_slice(input.trim(), &mut raw).map_err(|_| Error::InvalidFile)?;
            std::fs::remove_file(request).map_err(|_| Error::IoFailed)?;
            let result = match controller
                .fixture_peer_lookup(&field::Hash::from(raw))
                .map_err(|_| Error::IoFailed)?
            {
                LookupReport::InPool {
                    head_height,
                    tx_bytes,
                } => {
                    serde_json::json!({"state":"pool","headHeight":head_height,"rawHex":hex::encode(tx_bytes)})
                }
                LookupReport::Confirmed {
                    stable,
                    height,
                    block_hash,
                    head_height,
                    tx_bytes,
                    ..
                } => {
                    serde_json::json!({"state":"confirmed","stable":stable,"height":height,"blockHash":hex::encode(block_hash.as_array()),"headHeight":head_height,"rawHex":hex::encode(tx_bytes)})
                }
                LookupReport::NotSeen { head_height } => {
                    serde_json::json!({"state":"not_seen","headHeight":head_height})
                }
                LookupReport::NotSynced { head_height, .. } => {
                    serde_json::json!({"state":"not_synced","headHeight":head_height})
                }
            };
            (result, "peer.result.json")
        };
        let temporary = tempfile::NamedTempFile::new_in(&control).map_err(|_| Error::IoFailed)?;
        std::fs::write(
            temporary.path(),
            serde_json::to_vec(&result).map_err(|_| Error::IoFailed)?,
        )
        .map_err(|_| Error::IoFailed)?;
        temporary
            .persist(control.join(filename))
            .map_err(|_| Error::IoFailed)?;
        Ok(())
    }

    fn start(file: &Path, selected_text: &str) -> Result<Self> {
        let selected = parse_source_id(selected_text)?;
        let root = file.parent().ok_or(Error::IoFailed)?;
        let shared = Arc::new(Mutex::new(LocalNode::with_network(
            root.join("wallet-node"),
            desktop_tests::local_node::Network::DevKitTest,
        )));
        // Phase 2 (no state lock): start (or reuse) the embedded node. A
        // Failed lifecycle or a start that never reaches Running inside the
        // deadline is an explicit error: the selection is persisted, the
        // command does not pretend the source is usable.
        {
            let mut controller = shared.lock().map_err(|_| Error::IoFailed)?;
            let status = controller.start();
            if status.node.lifecycle == desktop_tests::contract::NodeLifecycle::Failed {
                return Err(Error::IoFailed);
            }
            let deadline = std::time::Instant::now() + SOURCE_START_TIMEOUT;
            loop {
                let lifecycle = controller.snapshot().node.lifecycle;
                match lifecycle {
                    desktop_tests::contract::NodeLifecycle::Running => break,
                    desktop_tests::contract::NodeLifecycle::Failed => return Err(Error::IoFailed),
                    _ => {}
                }
                if std::time::Instant::now() >= deadline {
                    return Err(Error::IoFailed);
                }
                drop(controller);
                std::thread::sleep(Duration::from_millis(20));
                controller = shared.lock().map_err(|_| Error::IoFailed)?;
            }
        }

        Ok(Self {
            file: file.to_owned(),
            source: Arc::new(node::LocalNodeSource::new(
                node::SourceId(selected),
                Arc::clone(&shared),
            )),
            controller: shared,
        })
    }

    pub(super) fn fixture_balance(
        source: &Arc<node::LocalNodeSource>,
        canonical: String,
        now: u64,
    ) -> Result<BalanceReportDto> {
        let addr =
            field::Address::from_readable(&canonical, sdk::mainnet_address_policy().context())
                .map_err(|_| Error::InvalidAccount)?;
        match node::NodeSource::balance(source.as_ref(), &addr, now, SOURCE_CALL_TIMEOUT) {
            Ok(report) => {
                let amount_zhu = report
                    .amount
                    .to_zhu_u128_exact()
                    .map_err(|_| Error::IoFailed)?;
                cache_record_balance(&report, amount_zhu);
                let state = if report.amount.is_zero() {
                    BALANCE_STATE_ZERO
                } else {
                    BALANCE_STATE_VALUE
                };
                Ok(BalanceReportDto {
                    holdings: None,
                    wire_amount: None,
                    zhu_fraction: None,
                    address: canonical,
                    amount_zhu: amount_zhu.to_string(),
                    state,
                    height: Some(report.covering_height),
                    read_at: Some(report.read_time),
                })
            }
            Err(_) => {
                cache_mark_failure(&canonical);
                Ok(cached_balance_dto(&canonical))
            }
        }
    }

    pub(super) fn fixture_gateway(
        &self,
        stored: &StoredRegistry,
        requested: Option<&str>,
    ) -> Result<Arc<dyn submit::TxGateway>> {
        let source = &self.source;
        let active_id = node::NodeSource::id(source.as_ref()).0.to_string();
        match requested {
            None => {}
            Some(text) => {
                if parse_source_id(text).is_err() {
                    return Err(Error::NotFound);
                }
                let configured = stored.sources.iter().any(|entry| entry.id == text);
                if !configured {
                    return Err(Error::NotFound);
                }
                if text != active_id {
                    return Err(Error::SourceUnavailable);
                }
            }
        }
        let concrete: Arc<node::LocalNodeSource> = Arc::clone(source);
        let gateway_source: Arc<dyn node::NodeSource> = concrete;
        Ok(Arc::new(GatewayFromSource::new(gateway_source)))
    }
}
