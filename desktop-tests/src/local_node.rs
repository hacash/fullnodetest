//! Isolated DevKit wallet test node, never used for mainnet.
#[cfg(debug_assertions)]
mod fixture_peer;

use std::fs::{self, File, OpenOptions};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};

use crate::contract::{
    ChainIdentity, LocalNodeStatus, NodeCapabilities, NodeLifecycle, NodeSnapshot, NodeTip,
    SyncPhase,
};
use devchain::configured::{DevChain, DevConfig};
use field::{Address, Amount, Hash};
use sys::shutdown::ShutdownHandle;
pub const DEVKIT_TEST_NETWORK: &str = "devkit-test";

/// The network an embedded node runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Network {
    DevKitTest,
}

impl Network {
    /// Network selector by its stable directory/registry name.
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            DEVKIT_TEST_NETWORK => Some(Self::DevKitTest),
            _ => None,
        }
    }

    pub fn name(&self) -> &'static str {
        match self {
            Self::DevKitTest => DEVKIT_TEST_NETWORK,
        }
    }
}

/// Complete signed transaction bytes, raw or hex encoded.
#[derive(Clone, Debug)]
pub enum TxBytes {
    Raw(Vec<u8>),
    Hex(String),
}

impl TxBytes {
    fn into_bytes(self) -> Result<Vec<u8>, NodeCallError> {
        match self {
            Self::Raw(bytes) => Ok(bytes),
            Self::Hex(hex) => {
                if hex.len() % 2 != 0 {
                    return Err(NodeCallError::InvalidInput(
                        "transaction hex has an odd length",
                    ));
                }
                sys::bytes_from_hex(hex.as_bytes(), hex.len() / 2)
                    .map_err(|_| NodeCallError::InvalidInput("transaction hex is not valid"))
            }
        }
    }
}

/// Typed result of one signed-transaction submission.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SubmitOutcome {
    /// Admitted into this node's pool; `relay` reports propagation intent.
    Accepted { relay: bool },
    /// The node already holds this exact transaction identity.
    KnownDuplicate,
    /// Identifiable rejection (decode, policy, fee floor, protocol rules).
    Rejected { class: &'static str },
    /// The node could not decide (internal failure). Never invented.
    Unknown { class: Option<&'static str> },
}

/// One address balance with its covering canonical height.
#[derive(Clone, Debug)]
pub struct BalanceReport {
    pub address: Address,
    /// Exact HAC amount at node precision.
    pub amount: Amount,
    /// Height of the read view this balance was taken at.
    pub height: u64,
    pub head_hash: Hash,
}

/// The node's fee policy facts.
#[derive(Clone, Copy, Debug)]
pub struct FeeQuote {
    /// Minimum fee purity the pool admits, in [`FeeQuote::unit`].
    pub floor_fee_purity: u64,
    /// Always `"shuo_per_billing_byte"`.
    pub unit: &'static str,
    /// Height the floor was read at.
    pub applicable_height: u64,
}

/// Where a transaction identity stands right now.
#[derive(Clone, Debug)]
pub enum LookupReport {
    /// In this node's pending pool (bytes echo the pool entry).
    InPool { head_height: u64, tx_bytes: Vec<u8> },
    /// Member of a canonical block inside the read view.
    Confirmed {
        stable: bool,
        height: u64,
        block_hash: Hash,
        index: usize,
        head_height: u64,
        tx_bytes: Vec<u8>,
    },
    /// Nothing at this identity in a successfully read view.
    NotSeen { head_height: u64 },
    /// A mapped height exists beyond the verified head.
    NotSynced {
        mapped_height: u64,
        head_height: u64,
    },
}

/// One disposable pending-draft trial of signed bytes (remote preflight).
#[derive(Clone, Debug)]
pub struct PreviewReport {
    /// True when the trial applied cleanly at the reported head.
    pub applied: bool,
    /// Stable rejection/unknown class when not applied.
    pub class: Option<&'static str>,
    /// The head the trial ran against.
    pub head_height: u64,
    pub head_hash: Hash,
}

/// Typed failure of one wallet call on the embedded node.
#[derive(Clone, Debug)]
pub enum NodeCallError {
    /// The node is not running (never started, stopped or failed).
    NotRunning,
    /// Input failed before reaching the node.
    InvalidInput(&'static str),
    /// The node answered with a typed error; `class()` carries the stable
    /// failure class (e.g. `tx_data_unavailable`).
    Unavailable(sys::Error),
    /// The requested operation does not exist on this network.
    NotSupported,
}

pub struct Status {
    pub node: LocalNodeStatus,
    pub error: Option<String>,
}

/// The network-agnostic typed surface one running node exposes. Both
/// backends delegate to the same generic wallet implementation.
trait NodeSurface: Send + Sync + 'static {
    fn snapshot(&self) -> sys::Ret<NodeSnapshot>;
    fn balance(&self, address: &Address) -> sys::Ret<BalanceReport>;
    fn fee(&self) -> sys::Ret<FeeQuote>;
    fn lookup(&self, tx_id: &Hash) -> sys::Ret<LookupReport>;
    fn submit(&self, bytes: &[u8]) -> sys::Ret<SubmitOutcome>;
    fn preview(&self, bytes: &[u8]) -> sys::Ret<PreviewReport>;
    /// Fixture block minting where the backend implements it.
    fn produce_packed(&self) -> Option<sys::Ret<(u64, Hash)>> {
        None
    }
    #[cfg(debug_assertions)]
    fn fixture_peer_lookup(&self, _tx_id: &Hash) -> sys::Ret<LookupReport> {
        Err(sys::err("fixture peer is not active"))
    }
}

/// Devkit test chain surface: the desktop-assembled node.
struct DevKitSurface {
    identity: ChainIdentity,
    transactions: Arc<node::transactions::NodeTransactions<DevChain>>,
    node: Arc<node::Node<DevKitNodeConfig>>,
    #[cfg(debug_assertions)]
    peer: Mutex<Option<fixture_peer::PeerPair>>,
}

impl NodeSurface for DevKitSurface {
    fn snapshot(&self) -> sys::Ret<NodeSnapshot> {
        let block = self.node.reader().block(None)?.ok_or_else(|| {
            sys::errc(sys::codes::STORAGE_READ_FAILED, "missing devkit tip block")
        })?;
        Ok(NodeSnapshot {
            chain: Some(self.identity),
            tip: Some(NodeTip {
                height: block.block().header.height,
                hash: block.hash(),
                timestamp: block.block().header.timestamp.value(),
            }),
            capabilities: NodeCapabilities {
                block_by_height: true,
                balance_hac: true,
                confirmed_transaction: true,
                fee_info: true,
                submit_signed_transaction: true,
                ..NodeCapabilities::default()
            },
        })
    }

    fn balance(&self, address: &Address) -> sys::Ret<BalanceReport> {
        self.node.reader().read_canonical(|head, state| {
            let amount = base::corestate::CoreStateRead::wrap(state)
                .balance(address)?
                .unwrap_or_default()
                .hacash;
            Ok(BalanceReport {
                address: *address,
                amount,
                height: head.tip().height,
                head_hash: head.tip().block_hash,
            })
        })
    }
    fn fee(&self) -> sys::Ret<FeeQuote> {
        Ok(FeeQuote {
            floor_fee_purity: 0,
            unit: "shuo_per_billing_byte",
            applicable_height: self.snapshot()?.tip.unwrap().height,
        })
    }
    fn lookup(&self, tx_id: &Hash) -> sys::Ret<LookupReport> {
        self.node.reader().read_canonical(|head, state| {
            let head_height = head.tip().height;
            if let Some(height) = base::corestate::CoreStateRead::wrap(state)
                .tx_exist(tx_id)?
                .map(|h| h.uint())
            {
                if height > head_height {
                    return Ok(LookupReport::NotSynced {
                        mapped_height: height,
                        head_height,
                    });
                }
                let block = head
                    .typed_block_at_height(height)?
                    .ok_or_else(|| sys::err("missing canonical block"))?;
                let (index, tx) = block
                    .block()
                    .txs
                    .iter()
                    .enumerate()
                    .find(|(_, tx)| tx.id() == *tx_id)
                    .ok_or_else(|| sys::err("missing canonical transaction"))?;
                return Ok(LookupReport::Confirmed {
                    height,
                    stable: height <= head.stable_height(),
                    block_hash: block.hash(),
                    index,
                    head_height,
                    tx_bytes: tx.bytes().to_vec(),
                });
            }
            Ok(match self.transactions.pool().get(tx_id)? {
                Some(tx) => LookupReport::InPool {
                    head_height,
                    tx_bytes: tx.bytes().to_vec(),
                },
                None => LookupReport::NotSeen { head_height },
            })
        })
    }
    fn submit(&self, bytes: &[u8]) -> sys::Ret<SubmitOutcome> {
        let Ok(tx) = self
            .node
            .codec()
            .decode_tx(sys::Bytes::from_vec(bytes.to_vec()))
        else {
            return Ok(SubmitOutcome::Rejected { class: "decode" });
        };
        use txpool::StoreOutcome::*;
        let report = self.transactions.submit_transaction(
            tx.transaction(),
            node::transactions::SubmissionMode::Relay,
            unix_now(),
        )?;
        #[cfg(debug_assertions)]
        let relay = report.relay
            && self
                .peer
                .lock()
                .map_err(|_| sys::err("fixture peer lock"))?
                .as_ref()
                .is_some_and(|p| p.relay(tx));
        #[cfg(not(debug_assertions))]
        let relay = false;
        Ok(match report.stored {
            Stored | Replaced => SubmitOutcome::Accepted { relay },
            Duplicate => SubmitOutcome::KnownDuplicate,
            NotStored(_) => SubmitOutcome::Rejected { class: "pool" },
        })
    }
    fn preview(&self, bytes: &[u8]) -> sys::Ret<PreviewReport> {
        let tx = self
            .node
            .codec()
            .decode_tx(sys::Bytes::from_vec(bytes.to_vec()))?;
        let trial = self.transactions.preflight(tx.transaction(), unix_now())?;
        let applied = matches!(trial.result, chain::TrialOutcome::Applied(_));
        Ok(PreviewReport {
            applied,
            class: (!applied).then_some("trial"),
            head_height: trial.parent.height,
            head_hash: trial.parent.block_hash,
        })
    }

    /// Mint one canonical devkit block over the ready pool candidates
    /// (fixture tooling).
    fn produce_packed(&self) -> Option<sys::Ret<(u64, Hash)>> {
        Some(self.produce_packed_inner())
    }
    #[cfg(debug_assertions)]
    fn fixture_peer_lookup(&self, tx_id: &Hash) -> sys::Ret<LookupReport> {
        self.peer
            .lock()
            .map_err(|_| sys::err("fixture peer lock"))?
            .as_ref()
            .ok_or_else(|| sys::err("fixture peer inactive"))?
            .lookup(tx_id)
    }
}

impl DevKitSurface {
    fn produce_packed_inner(&self) -> sys::Ret<(u64, Hash)> {
        use base::types::{BlockBuilder, BlockHeader, Transaction};
        use node::production::ProductionOutcome;
        use node::transactions::{PackOptions, PackingGroup};

        let mint = devchain::devcons::mint_params();
        let packed = self.transactions.pack(PackOptions {
            groups: &[PackingGroup {
                id: txpool::TxGroupId(0),
                max_candidates: 512,
                max_included: 512,
            }],
            max_transactions: (mint.max_block_txs as usize).min(512),
            max_bytes: mint.max_block_size as usize,
            reserved_transactions: 1,
            reserved_bytes: 4096,
            author: None,
            now: unix_now(),
        })?;
        let txs: Vec<_> = packed.transactions.iter().cloned().collect();
        let reader = self.node.reader();
        let built = reader.with_head_history(|position, head_header, _| {
            // Fixture blocks must strictly increase their parent's timestamp
            // (DevRules::validate_block_time). The header timestamp is derived
            // from the HEAD header, never from a fresh header's default value
            // — the default-derived value (1) silently capped fixture
            // production at ONE block per fresh chain (T09 regression).
            let timestamp = head_header
                .timestamp
                .value()
                .checked_add(1)
                .ok_or_else(|| sys::err("devkit timestamp overflow"))?;
            let height = position
                .parent
                .height
                .checked_add(1)
                .ok_or_else(|| sys::err("devkit height overflow"))?;
            let header = BlockHeader {
                height,
                timestamp: field::Timestamp::from(timestamp),
                prev_hash: position.parent.block_hash,
                difficulty: 1,
                ..BlockHeader::default()
            };
            let mut builder = BlockBuilder::new(header);
            builder.push_transaction(devchain::TxRef::from_transaction(
                Transaction::Prelude(devchain::Prelude::new(
                    devchain::dev_producer(
                        &hvm_address::VmPolicy::bind_versions(
                            chain_policy::ChainPolicy::from_bits(
                                35,
                                chain_policy::Signer::ReservedLow32(0),
                            )
                            .unwrap(),
                            1,
                            5,
                        )
                        .unwrap(),
                    ),
                    Amount::zero(),
                    field::Fixed16::DEFAULT,
                    Hash::DEFAULT,
                )),
                hvm_address::VmPolicy::bind_versions(
                    chain_policy::ChainPolicy::from_bits(
                        35,
                        chain_policy::Signer::ReservedLow32(0),
                    )
                    .unwrap(),
                    1,
                    5,
                )
                .unwrap()
                .context(),
            )?)?;
            for tx in &txs {
                builder.push_transaction(tx.clone())?;
            }
            Ok(builder.build())
        })?;
        let parent = built.position();
        let sealed = reader.codec().seal_block(built.result)?;
        let bind = sealed.bind();
        #[cfg(debug_assertions)]
        let announcements = self
            .peer
            .lock()
            .map_err(|_| sys::err("fixture peer lock"))?
            .as_ref()
            .and_then(|peer| peer.announcements());
        #[cfg(not(debug_assertions))]
        let announcements = None;
        match self
            .node
            .submit_produced_block(parent, sealed, unix_now(), announcements.as_ref())?
        {
            ProductionOutcome::Canonical { .. } => Ok((bind.height, bind.block_hash)),
            other => Err(sys::errc(
                "devkit_block_not_canonical",
                format!("devkit production returned {other:?}"),
            )),
        }
    }
}

fn unix_now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}
struct Policy;
impl node::transactions::PoolPolicy<DevChain> for Policy {
    fn group(&self, _: &devchain::TxRef) -> sys::Ret<txpool::TxGroupId> {
        Ok(txpool::TxGroupId(0))
    }
}

/// One address funded at the devkit genesis. Funding applies to FRESH data
/// directories only (the preset rows build the first genesis); reopening an
/// existing directory ignores them.
#[derive(Clone, Copy, Debug)]
pub struct DevkitFunding {
    /// PRIVAKEY-version address receiving the funds.
    pub address: Address,
    /// Funding in mei units (`Amount::mei`; UNIT_MEI = 248 = one whole HAC).
    pub amount_mei: u64,
}

pub struct LocalNode {
    dir: PathBuf,
    network: Network,
    devkit_funding: Vec<DevkitFunding>,
    worker: Option<Worker>,
    failure: Option<String>,
}

struct Worker {
    state: Arc<Mutex<WorkerState>>,
    thread: JoinHandle<Result<(), String>>,
}

struct WorkerState {
    starting: bool,
    stopping: bool,
    running: Option<RunningNode>,
}

struct RunningNode {
    shutdown: ShutdownHandle,
    surface: Arc<dyn NodeSurface>,
}

impl LocalNode {
    /// Embedded DevKit over `dir` (P1 compatibility constructor).
    pub fn new(dir: PathBuf) -> Self {
        Self::with_network(dir, Network::DevKitTest)
    }

    /// Embedded node over `dir` on the selected network.
    pub fn with_network(dir: PathBuf, network: Network) -> Self {
        Self {
            dir,
            network,
            devkit_funding: Vec::new(),
            worker: None,
            failure: None,
        }
    }

    pub fn network(&self) -> Network {
        self.network
    }

    /// Fund devkit test accounts at the genesis of a FRESH data directory.
    /// Retained for diagnostics on other networks, where it has no effect.
    pub fn fund_devkit_accounts(&mut self, funding: Vec<DevkitFunding>) -> &mut Self {
        self.devkit_funding = funding;
        self
    }

    pub fn start(&mut self) -> Status {
        self.reap_finished();
        if self.worker.is_none() {
            let state = Arc::new(Mutex::new(WorkerState {
                starting: true,
                stopping: false,
                running: None,
            }));
            let dir = self.dir.clone();
            let network = self.network;
            let funding = self.devkit_funding.clone();
            let worker_state = Arc::clone(&state);
            self.failure = None;
            match thread::Builder::new()
                .name(format!("hacash-{}-node", network.name()))
                .spawn(move || run(&dir, network, &funding, &worker_state))
            {
                Ok(thread) => self.worker = Some(Worker { state, thread }),
                Err(err) => self.failure = Some(format!("Could not start the node thread: {err}")),
            }
        }
        self.snapshot()
    }

    pub fn stop(&mut self) -> Status {
        if let Some(worker) = &self.worker {
            worker.request_stop();
        }
        self.snapshot()
    }

    pub fn snapshot(&mut self) -> Status {
        self.reap_finished();
        let mut node = LocalNodeStatus::default();
        let mut error = self.failure.clone();
        if let Some(worker) = &self.worker {
            let state = worker.state.lock().expect("node lifecycle state");
            if state.stopping {
                node.lifecycle = NodeLifecycle::Stopping;
            } else if state.starting {
                node.lifecycle = NodeLifecycle::Starting;
            } else if let Some(running) = &state.running {
                match running.surface.snapshot() {
                    Ok(snapshot) => node.snapshot = snapshot,
                    Err(err) => error = Some(err.msg),
                }
                // Neither embedded network attaches a peer transport.
                node.sync_phase = Some(SyncPhase::Offline);
                node.peers = Some(0);
                node.lifecycle = NodeLifecycle::Running;
            }
        } else if error.is_some() {
            node.lifecycle = NodeLifecycle::Failed;
        }
        Status { node, error }
    }

    /// Submit complete signed transaction bytes to the running node's real
    /// admission path (protocol decode, policy, fee floor, trial, pool).
    pub fn submit_signed_tx(&self, tx: TxBytes) -> Result<SubmitOutcome, NodeCallError> {
        let bytes = tx.into_bytes()?;
        self.with_surface(|surface| surface.submit(&bytes))
    }

    /// Exact HAC balance of `address` at the covering canonical height.
    pub fn balance(&self, address: &Address) -> Result<BalanceReport, NodeCallError> {
        self.with_surface(|surface| surface.balance(address))
    }

    /// The pool's fee floor facts at the current height.
    pub fn fee_quote(&self) -> Result<FeeQuote, NodeCallError> {
        self.with_surface(|surface| surface.fee())
    }

    /// Locate a transaction identity in pool or canonical chain.
    pub fn lookup(&self, tx_id: &Hash) -> Result<LookupReport, NodeCallError> {
        self.with_surface(|surface| surface.lookup(tx_id))
    }

    /// Execute signed bytes in a disposable pending draft at the current
    /// head. Nothing is stored and nothing relays.
    pub fn preflight(&self, tx: TxBytes) -> Result<PreviewReport, NodeCallError> {
        let bytes = tx.into_bytes()?;
        self.with_surface(|surface| surface.preview(&bytes))
    }

    /// Mint one canonical block over the ready pool candidates. Only the
    /// devkit test chain implements fixture production.
    pub fn produce_devkit_block(&self) -> Result<(u64, Hash), NodeCallError> {
        if self.network != Network::DevKitTest {
            return Err(NodeCallError::NotSupported);
        }
        self.with_surface(|surface| match surface.produce_packed() {
            Some(result) => result,
            None => Err(sys::errc(
                "not_supported",
                "this network has no fixture production",
            )),
        })
    }

    #[cfg(debug_assertions)]
    pub fn fixture_peer_lookup(&self, tx_id: &Hash) -> Result<LookupReport, NodeCallError> {
        self.with_surface(|surface| surface.fixture_peer_lookup(tx_id))
    }

    fn with_surface<T>(
        &self,
        call: impl FnOnce(&dyn NodeSurface) -> sys::Ret<T>,
    ) -> Result<T, NodeCallError> {
        let worker = self.worker.as_ref().ok_or(NodeCallError::NotRunning)?;
        let (surface, _hold) = {
            let state = worker.state.lock().expect("node lifecycle state");
            let running = state.running.as_ref().ok_or(NodeCallError::NotRunning)?;
            (
                Arc::clone(&running.surface) as Arc<dyn NodeSurface>,
                running
                    .shutdown
                    .try_hold()
                    .ok_or(NodeCallError::NotRunning)?,
            )
        };
        call(surface.as_ref()).map_err(NodeCallError::Unavailable)
    }

    /// The running node's shutdown handle (signal installs), if running.
    pub fn shutdown_handle(&self) -> Option<ShutdownHandle> {
        let worker = self.worker.as_ref()?;
        let state = worker.state.lock().expect("node lifecycle state");
        state
            .running
            .as_ref()
            .map(|running| running.shutdown.clone())
    }

    /// Finish the node's stop sequence and release the data-directory lock.
    pub fn shutdown(&mut self) -> Result<(), String> {
        if let Some(worker) = self.worker.take() {
            worker.request_stop();
            self.finish(worker);
        }
        match &self.failure {
            Some(error) => Err(error.clone()),
            None => Ok(()),
        }
    }

    fn reap_finished(&mut self) {
        if self
            .worker
            .as_ref()
            .is_some_and(|worker| worker.thread.is_finished())
        {
            let worker = self.worker.take().expect("finished node worker");
            self.finish(worker);
        }
    }

    fn finish(&mut self, worker: Worker) {
        self.failure = match worker.thread.join() {
            Ok(result) => result.err(),
            Err(_) => Some("The node thread panicked".into()),
        };
    }
}

impl Drop for LocalNode {
    fn drop(&mut self) {
        let _ = self.shutdown();
    }
}

impl Worker {
    fn request_stop(&self) {
        let mut state = self.state.lock().expect("node lifecycle state");
        if let Some(running) = &state.running {
            running.shutdown.trigger();
        }
        state.stopping = true;
    }
}

fn run(
    dir: &Path,
    network: Network,
    funding: &[DevkitFunding],
    state: &Mutex<WorkerState>,
) -> Result<(), String> {
    if state.lock().expect("node lifecycle state").stopping {
        return Ok(());
    }
    let _directory_lock = lock_directory(dir)?;
    match network {
        Network::DevKitTest => {
            let opened = open_devkit(dir, funding).map_err(|err| err.msg)?;
            if !publish(state, &opened.shutdown, opened.surface) {
                return Ok(());
            }
            opened.shutdown.wait_complete();
            unpublish(state);
            Ok(())
        }
    }
}

/// Hand the running handles to the controller. A stop already requested
/// during startup triggers the shutdown and refuses the handover.
fn publish(
    state: &Mutex<WorkerState>,
    shutdown: &ShutdownHandle,
    surface: Arc<dyn NodeSurface>,
) -> bool {
    let mut state = state.lock().expect("node lifecycle state");
    if state.stopping {
        shutdown.trigger();
        return false;
    }
    state.starting = false;
    state.running = Some(RunningNode {
        shutdown: shutdown.clone(),
        surface,
    });
    true
}

fn unpublish(state: &Mutex<WorkerState>) {
    let mut state = state.lock().expect("node lifecycle state");
    state.running = None;
    state.stopping = true;
}

/// The devkit test chain node, assembled from the engine +
/// chain + pool + typed Node + wallet routes. Storage lives under
/// `<dir>/devkit-test-v2` in the engine file store.
fn open_devkit(dir: &Path, funding: &[DevkitFunding]) -> sys::Ret<RunningNode> {
    let surface = Arc::new(open_devkit_surface(dir, funding, 0)?);
    #[cfg(debug_assertions)]
    {
        let peer = fixture_peer::PeerPair::open(&surface, dir)?;
        *surface
            .peer
            .lock()
            .map_err(|_| sys::err("fixture peer lock"))? = peer;
    }
    Ok(RunningNode {
        shutdown: ShutdownHandle::new(),
        surface,
    })
}

fn open_devkit_surface(
    dir: &Path,
    funding: &[DevkitFunding],
    confirmation_window: u64,
) -> sys::Ret<DevKitSurface> {
    // Keep old instruction-format stores intact. The network label is stable.
    let store_dir = dir.join("devkit-test-v2");
    fs::create_dir_all(&store_dir).map_err(|error| {
        sys::errc(
            sys::codes::STORAGE_READ_FAILED,
            format!("could not create the devkit data directory: {error}"),
        )
    })?;
    let mut config = DevConfig::new(
        hvm_address::VmPolicy::bind_versions(
            chain_policy::ChainPolicy::from_bits(35, chain_policy::Signer::ReservedLow32(0))
                .unwrap(),
            1,
            5,
        )
        .unwrap(),
    )?;
    for row in funding {
        config.preset(|rows| {
            base::corestate::hac_add(rows, &row.address, &Amount::mei(row.amount_mei))
        })?;
    }
    let storage = db::open(&store_dir, "chain", db::Backend::Redb, false, true)?;
    let engine = engine::Engine::open(config, storage)?;
    let (chain_id, genesis_hash) = engine.identity();
    let chain =
        devchain::configured::attach_chain(engine)?.with_confirmation_window(confirmation_window);
    let pool = Arc::new(txpool::MemTxPool::new(vec![txpool::GroupConfig {
        id: txpool::TxGroupId(0),
        ordering: txpool::TxOrdering::Fifo,
        max_transactions: 512,
        max_bytes: 512 * 65536,
    }])?);
    let policy = Arc::new(Policy);
    let config = DevKitNodeConfig((chain_id, genesis_hash));
    let local = Arc::new(node::LocalChain::new(chain)?);
    let (node, transactions) =
        node::Node::open_with_pool(config, Arc::clone(&local), pool, policy)?;
    let node = Arc::new(node);
    Ok(DevKitSurface {
        identity: ChainIdentity {
            chain_id,
            genesis_hash,
        },
        transactions,
        node,
        #[cfg(debug_assertions)]
        peer: Mutex::new(None),
    })
}

struct DevKitNodeConfig((u32, Hash));

impl node::NodeConfig for DevKitNodeConfig {
    type Chain = node::LocalChain<DevChain>;

    fn identity(&self) -> (u32, Hash) {
        self.0
    }

    fn max_tx_bytes(&self) -> usize {
        devchain::devcons::mint_params().max_tx_size as usize
    }
}

fn lock_directory(dir: &Path) -> Result<File, String> {
    fs::create_dir_all(dir)
        .map_err(|err| format!("Could not create the DevKit node directory: {err}"))?;
    let lock = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(dir.join(".desktop-node.lock"))
        .map_err(|err| format!("Could not open the DevKit node lock: {err}"))?;
    lock.try_lock()
        .map_err(|err| format!("Could not lock the DevKit node directory: {err}"))?;
    Ok(lock)
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use super::*;

    fn wait_for(node: &mut LocalNode, lifecycle: NodeLifecycle) -> Status {
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            let status = node.snapshot();
            if status.node.lifecycle == lifecycle {
                return status;
            }
            assert!(
                Instant::now() < deadline,
                "Expected {lifecycle:?}, got {:?} ({:?})",
                status.node.lifecycle,
                status.error
            );
            thread::sleep(Duration::from_millis(5));
        }
    }

    #[test]
    fn devkit_node_can_query_stop_and_reopen_without_mining() {
        let dir = crate::tests::temp_data_dir("local-node");
        let mut controller = LocalNode::new(dir.clone());
        assert_eq!(controller.snapshot().node.lifecycle, NodeLifecycle::Stopped);
        assert!(!dir.exists());
        controller.start();
        let running = wait_for(&mut controller, NodeLifecycle::Running);
        assert_eq!(running.node.snapshot.tip.unwrap().height, 0);
        let mut other = LocalNode::new(dir.clone());
        other.start();
        assert!(
            wait_for(&mut other, NodeLifecycle::Failed)
                .error
                .unwrap()
                .contains("lock")
        );

        controller.stop();
        wait_for(&mut controller, NodeLifecycle::Stopped);
        assert!(controller.worker.is_none());
        other.start();
        assert_eq!(
            wait_for(&mut other, NodeLifecycle::Running)
                .node
                .snapshot
                .tip
                .unwrap()
                .height,
            0
        );
        other.shutdown().unwrap();
        assert!(other.worker.is_none());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn shutdown_joins_a_node_even_if_requested_during_startup() {
        let dir = crate::tests::temp_data_dir("local-node-early-stop");
        let mut controller = LocalNode::new(dir.clone());
        controller.start();
        controller.shutdown().unwrap();
        assert_eq!(controller.snapshot().node.lifecycle, NodeLifecycle::Stopped);
        assert!(controller.worker.is_none());
        if dir.exists() {
            fs::remove_dir_all(dir).unwrap();
        }
    }

    #[test]
    fn devkit_node_serves_identity_balance_fee_and_pool_lookup() {
        let dir = crate::tests::temp_data_dir("local-node-devkit");
        let mut controller = LocalNode::with_network(dir.clone(), Network::DevKitTest);
        assert_eq!(controller.network(), Network::DevKitTest);
        controller.start();
        let running = wait_for(&mut controller, NodeLifecycle::Running);
        let snapshot = running.node.snapshot;
        assert_eq!(snapshot.chain.unwrap().chain_id, devchain::DEV_CHAIN_ID);
        assert_eq!(snapshot.tip.unwrap().height, 0);
        assert!(snapshot.capabilities.submit_signed_transaction);
        assert!(snapshot.capabilities.confirmed_transaction);

        // The default assembly funds only the dev producer.
        let producer = devchain::dev_producer(
            &hvm_address::VmPolicy::bind_versions(
                chain_policy::ChainPolicy::from_bits(35, chain_policy::Signer::ReservedLow32(0))
                    .unwrap(),
                1,
                5,
            )
            .unwrap(),
        );
        let balance = controller.balance(&producer).expect("balance call works");
        assert_eq!(balance.height, 0);
        assert!(balance.amount.not_zero());
        let stranger = sys::Account::create_by_secret_key_value([21; 32]).unwrap();
        let empty = controller
            .balance(&Address::from(*stranger.address()))
            .expect("balance call works");
        assert!(empty.amount.is_zero());

        let quote = controller.fee_quote().expect("fee call works");
        assert_eq!(quote.floor_fee_purity, 0);
        assert_eq!(quote.unit, "shuo_per_billing_byte");
        assert_eq!(quote.applicable_height, 0);

        let missing = controller
            .lookup(&Hash::from([7u8; 32]))
            .expect("lookup works");
        assert!(matches!(missing, LookupReport::NotSeen { head_height: 0 }));

        let rejected = controller
            .submit_signed_tx(TxBytes::Hex("not-hex".into()))
            .expect_err("invalid hex is rejected");
        assert!(matches!(rejected, NodeCallError::InvalidInput(_)));

        controller.shutdown().unwrap();
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn devkit_funding_admits_signed_transfers_through_the_real_pool() {
        let dir = crate::tests::temp_data_dir("local-node-devkit-funding");
        let sender = sys::Account::create_by_secret_key_value([31; 32]).unwrap();
        let recipient = sys::Account::create_by_secret_key_value([32; 32]).unwrap();
        let mut controller = LocalNode::with_network(dir.clone(), Network::DevKitTest);
        controller.fund_devkit_accounts(vec![DevkitFunding {
            address: Address::from(*sender.address()),
            amount_mei: 1_000, // 1_000 HAC
        }]);
        controller.start();
        wait_for(&mut controller, NodeLifecycle::Running);

        let sender_address = Address::from(*sender.address());
        let balance = controller.balance(&sender_address).expect("funded balance");
        assert_eq!(balance.amount, Amount::mei(1_000));

        // A real signed hac-v1-shaped transfer: ChainAllow([56832]) first,
        // then TransferHacTo, signed by the funded main account.
        let tx = signed_devkit_transfer(&sender, &recipient, 125, 1);
        let bytes = tx.bytes();
        let submitted = controller
            .submit_signed_tx(TxBytes::Raw(bytes.to_vec()))
            .expect("submission reaches the real pool");
        assert_eq!(submitted, SubmitOutcome::Accepted { relay: false });

        let duplicate = controller
            .submit_signed_tx(TxBytes::Raw(bytes.to_vec()))
            .expect("duplicate path");
        assert_eq!(duplicate, SubmitOutcome::KnownDuplicate);

        let tx_id = tx.id();
        let in_pool = controller.lookup(&tx_id).expect("pool lookup");
        assert!(matches!(
            in_pool,
            LookupReport::InPool { head_height: 0, .. }
        ));

        // Mint the pending transfer into a canonical block and confirm it.
        let (height, block_hash) = controller
            .produce_devkit_block()
            .expect("devkit fixture production works");
        assert_eq!(height, 1);
        let confirmed = controller.lookup(&tx_id).expect("confirmed lookup");
        match confirmed {
            LookupReport::Confirmed {
                height: at,
                block_hash: at_hash,
                head_height,
                ..
            } => {
                assert_eq!(at, 1);
                assert_eq!(at_hash, block_hash);
                assert_eq!(head_height, 1);
            }
            other => panic!("expected a confirmed lookup, got {other:?}"),
        }
        let sender_after = controller.balance(&sender_address).expect("balance");
        assert!(sender_after.amount.not_zero());
        assert!(
            sender_after.amount < balance.amount,
            "sender paid the transfer and the fee"
        );

        let rejected = controller
            .submit_signed_tx(TxBytes::Raw(vec![0xff, 0x00]))
            .expect("decode outcome is a value");
        assert!(matches!(rejected, SubmitOutcome::Rejected { .. }));

        controller.shutdown().unwrap();
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn devkit_real_competing_branch_rolls_back_canonical_wallet_evidence() {
        let a_dir = crate::tests::temp_data_dir("wallet-reorg-a");
        let b_dir = crate::tests::temp_data_dir("wallet-reorg-b");
        let sender = sys::Account::create_by_secret_key_value([31; 32]).unwrap();
        let recipient = sys::Account::create_by_secret_key_value([32; 32]).unwrap();
        let sender_address = Address::from(*sender.address());
        let recipient_address = Address::from(*recipient.address());
        let funding = [DevkitFunding {
            address: sender_address,
            amount_mei: 10,
        }];
        {
            let a = open_devkit_surface(&a_dir, &funding, 6).unwrap();
            let b = open_devkit_surface(&b_dir, &funding, 6).unwrap();
            assert_eq!(a.identity, b.identity);
            let tx = signed_devkit_transfer(&sender, &recipient, 2, 1);
            let tx_id = tx.id();
            let initial = a.balance(&sender_address).unwrap().amount;
            assert_eq!(
                a.submit(tx.bytes().as_ref()).unwrap(),
                SubmitOutcome::Accepted { relay: false }
            );
            let (_, old_hash) = a.produce_packed_inner().unwrap();
            assert!(
                matches!(a.lookup(&tx_id).unwrap(), LookupReport::Confirmed { block_hash, .. } if block_hash == old_hash)
            );
            assert!(a.balance(&recipient_address).unwrap().amount.not_zero());

            // Independently produce a longer branch without the transaction,
            // then submit its actual sealed block bytes to node A.
            for height in 1..=2 {
                b.produce_packed_inner().unwrap();
                let block = b.node.reader().block(Some(height)).unwrap().unwrap();
                a.node.submit_block(block.bytes(), unix_now()).unwrap();
            }
            let tip = a.snapshot().unwrap().tip.unwrap();
            assert_eq!(tip.height, 2);
            assert_eq!(tip.hash, b.snapshot().unwrap().tip.unwrap().hash);
            assert_ne!(tip.hash, old_hash);
            assert!(!matches!(
                a.lookup(&tx_id).unwrap(),
                LookupReport::Confirmed { .. }
            ));
            assert_eq!(a.balance(&sender_address).unwrap().amount, initial);
            assert!(a.balance(&recipient_address).unwrap().amount.is_zero());

            // After lookup, submit the original bytes if not already back
            // in the pool. A canonical reenrollment must use a new block.
            if !matches!(a.lookup(&tx_id).unwrap(), LookupReport::InPool { .. }) {
                assert_eq!(
                    a.submit(tx.bytes().as_ref()).unwrap(),
                    SubmitOutcome::Accepted { relay: false }
                );
            }
            let (_, new_hash) = a.produce_packed_inner().unwrap();
            assert_ne!(old_hash, new_hash);
            assert!(
                matches!(a.lookup(&tx_id).unwrap(), LookupReport::Confirmed { height: 3, block_hash, .. } if block_hash == new_hash)
            );
            assert!(a.balance(&recipient_address).unwrap().amount.not_zero());
        }
        fs::remove_dir_all(a_dir).unwrap();
        fs::remove_dir_all(b_dir).unwrap();
    }

    /// Regression (T09): fixture production mints CONSECUTIVE canonical
    /// blocks with strictly increasing timestamps. The header timestamp used
    /// to be derived from the fresh header's default value (1) instead of
    /// the head's, which capped every fresh chain at exactly one block and
    /// broke the §8 step 3 "produce two more blocks" acceptance step.
    #[test]
    fn devkit_fixture_production_mints_consecutive_blocks() {
        let dir = crate::tests::temp_data_dir("local-node-devkit-produce-many");
        let mut controller = LocalNode::with_network(dir.clone(), Network::DevKitTest);
        controller.start();
        wait_for(&mut controller, NodeLifecycle::Running);
        let mut previous_time = 0u64;
        for expected_height in 1..=3u64 {
            let (height, _hash) = controller
                .produce_devkit_block()
                .expect("consecutive fixture production works");
            assert_eq!(height, expected_height);
            let tip = controller
                .snapshot()
                .node
                .snapshot
                .tip
                .expect("tip after production");
            assert_eq!(tip.height, expected_height);
            assert!(
                tip.timestamp > previous_time,
                "timestamps strictly increase: {} !> {}",
                tip.timestamp,
                previous_time
            );
            previous_time = tip.timestamp;
        }
        controller.shutdown().unwrap();
        fs::remove_dir_all(dir).unwrap();
    }

    /// Build and sign one type-2 devkit transfer with the wallet-shaped
    /// action list (single chain guard + transfer, main signer only).
    fn signed_devkit_transfer(
        sender: &sys::Account,
        recipient: &sys::Account,
        amount_mei: u64,
        fee_mei: u64,
    ) -> devchain::TxRef {
        let mut builder =
            base::types::TxBuilder::<devchain::ChainAction, devchain::Prelude>::standard_by(
                base::types::TX_TYPE_2,
                Address::from(*sender.address()),
                Amount::mei(fee_mei),
                1_700_000_000,
            )
            .unwrap();
        let chains =
            field::ChainIDList::from(vec![field::Uint4::from(devchain::DEV_CHAIN_ID)]).unwrap();
        builder
            .push_action(devchain::ChainAction::ChainAllow(
                protocol::guard::ChainAllow::new(chains),
            ))
            .unwrap();
        builder
            .push_action(devchain::ChainAction::TransferHacTo(
                protocol::transfer::TransferHacTo::new(
                    base::action::AddrOrPtr::Addr(Address::from(*recipient.address())),
                    Amount::mei(amount_mei),
                ),
            ))
            .unwrap();
        builder
            .fill_sign_account(
                &sender,
                &hvm_address::VmPolicy::bind_versions(
                    chain_policy::ChainPolicy::from_bits(
                        35,
                        chain_policy::Signer::ReservedLow32(0),
                    )
                    .unwrap(),
                    1,
                    5,
                )
                .unwrap(),
            )
            .unwrap();
        builder
            .finalize(
                hvm_address::VmPolicy::bind_versions(
                    chain_policy::ChainPolicy::from_bits(
                        35,
                        chain_policy::Signer::ReservedLow32(0),
                    )
                    .unwrap(),
                    1,
                    5,
                )
                .unwrap()
                .context(),
            )
            .unwrap()
    }
}
