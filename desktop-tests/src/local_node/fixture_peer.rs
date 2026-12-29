//! Explicit opt-in TCP peer for the synthetic desktop acceptance harness.
//! This module is compiled only for the debug test harness.
use super::{DevKitSurface, DevkitFunding, LookupReport, NodeSurface, open_devkit_surface};
use devchain::configured::DevChain;
use field::{Address, Hash};
use hacash_net::{Config, Service};
use node::network::{BlockAnnouncements, NetworkChain, NetworkPolicy, PeerCapabilities, SourceId};
use node::transactions::{NodeTransactions, SubmissionMode};
use std::{path::Path, sync::Arc, time::Duration};
use tokio::{
    runtime::{Builder, Runtime},
    sync::mpsc,
    time::timeout,
};

type Local = node::LocalChain<devchain::configured::DevChain>;
type Tx = <Local as NetworkChain>::TxRef;

struct Policy {
    ready: mpsc::UnboundedSender<()>,
    transactions: Arc<NodeTransactions<DevChain>>,
}

impl NetworkPolicy<Local> for Policy {
    fn peer_ready(&self, _: SourceId, _: &PeerCapabilities) -> sys::Ret<Option<Tx>> {
        let _ = self.ready.send(());
        Ok(None)
    }

    fn submit_tx(&self, _: &Local, tx: &Tx) -> sys::Ret<bool> {
        Ok(self
            .transactions
            .submit_transaction(tx.transaction(), SubmissionMode::Relay, super::unix_now())?
            .relay)
    }
}

fn failure(error: impl std::fmt::Display) -> sys::Error {
    sys::errf!("fixture peer: {error}")
}

pub(super) struct PeerPair {
    peer: Box<DevKitSurface>,
    runtime: Runtime,
    workers: Option<(Service<DevChain>, Service<DevChain>)>,
}

impl PeerPair {
    /// A is already open at its fixture tip. B is independently funded and
    /// replays only the small number of initial empty blocks; no wallet or
    /// node directory is copied. Both genesis and tip must match.
    pub(super) fn open(a: &DevKitSurface, node_dir: &Path) -> sys::Ret<Option<Self>> {
        let Some(funding) = std::env::var_os("HACASH_WALLET_TEST_PEER_FUNDING") else {
            return Ok(None);
        };
        let root = node_dir
            .parent()
            .ok_or_else(|| failure("missing app data directory"))?;
        let isolated = std::env::var_os("HACASH_WALLET_TEST_ROOT")
            .ok_or_else(|| failure("missing isolated root"))?;
        let root = root.canonicalize().map_err(failure)?;
        let temporary = std::env::temp_dir().canonicalize().map_err(failure)?;
        if std::path::PathBuf::from(isolated)
            .canonicalize()
            .map_err(failure)?
            != root
            || root == temporary
            || !root.starts_with(&temporary)
            || node_dir.file_name().and_then(|name| name.to_str()) != Some("wallet-node")
        {
            return Err(failure(
                "fixture peer must use an explicit isolated wallet data root",
            ));
        }
        let value: serde_json::Value =
            serde_json::from_str(funding.to_str().ok_or_else(|| failure("invalid funding"))?)
                .map_err(failure)?;
        let list = value
            .as_array()
            .filter(|items| !items.is_empty() && items.len() <= 8)
            .ok_or_else(|| failure("invalid funding list"))?;
        let mut rows = Vec::new();
        for item in list {
            let address = Address::from_readable(
                item.get("address")
                    .and_then(|value| value.as_str())
                    .ok_or_else(|| failure("missing fixture address"))?,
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
            .map_err(failure)?;
            let amount_mei = item
                .get("amount_mei")
                .and_then(|value| value.as_u64())
                .filter(|value| (1..=1000).contains(value))
                .ok_or_else(|| failure("invalid fixture balance"))?;
            rows.push(DevkitFunding {
                address,
                amount_mei,
            });
        }
        let peer_dir = root.join("wallet-peer-node");
        // Refuse any existing directory; this is a fresh, independent
        // synthetic node per fixture session.
        std::fs::create_dir(&peer_dir).map_err(failure)?;
        let peer = open_devkit_surface(&peer_dir, &rows, 0)?;
        let tip = a.snapshot()?.tip.ok_or_else(|| failure("A has no tip"))?;
        if a.identity != peer.identity || tip.height > 16 {
            return Err(failure("fixture chains do not share an initial identity"));
        }
        for _ in 0..tip.height {
            peer.produce_packed_inner()?;
        }
        let peer_tip = peer
            .snapshot()?
            .tip
            .ok_or_else(|| failure("B has no tip"))?;
        if peer_tip.hash != tip.hash {
            return Err(failure("independent fixture tips differ"));
        }
        for row in &rows {
            let left = a.balance(&row.address)?;
            let right = peer.balance(&row.address)?;
            if left.amount != right.amount || left.amount != field::Amount::mei(row.amount_mei) {
                return Err(failure("independent synthetic funding differs"));
            }
        }
        let runtime = Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
            .map_err(failure)?;
        let driver = runtime_tokio::runtime(runtime.handle().clone());
        let workers = runtime.block_on(async {
            let port = std::net::TcpListener::bind("127.0.0.1:0")
                .map_err(failure)?
                .local_addr()
                .map_err(failure)?
                .port();
            let (ready_tx, mut ready) = mpsc::unbounded_channel();
            let prepare = |s: &DevKitSurface, server: bool| {
                let cfg = Config {
                    listen_ip: std::net::Ipv4Addr::LOCALHOST.into(),
                    listen_port: if server { port } else { 0 },
                    accept_nodes: server,
                    boot_nodes: if server {
                        vec![]
                    } else {
                        vec![format!("127.0.0.1:{port}")]
                    },
                    use_stable_nodes: false,
                    find_nodes: false,
                    node_name: if server { "fixture-a" } else { "fixture-b" }.into(),
                    ..Default::default()
                };
                cfg.validate(None)?
                    .resolve()?
                    .ok_or_else(|| failure("network disabled"))?
                    .prepare(
                        s.node.clone(),
                        Arc::new(Policy {
                            ready: ready_tx.clone(),
                            transactions: s.transactions.clone(),
                        }),
                        0,
                        |err| eprintln!("fixture: {err}"),
                    )
            };
            let left = prepare(a, true)?.start(driver.clone()).await?;
            let right = prepare(&peer, false)?.start(driver.clone()).await?;
            timeout(Duration::from_secs(10), async {
                for _ in 0..2 {
                    ready.recv().await.ok_or_else(|| failure("peer closed"))?;
                }
                Ok::<_, sys::Error>(())
            })
            .await
            .map_err(failure)??;
            Ok::<_, sys::Error>((left, right))
        })?;
        Ok(Some(Self {
            peer: Box::new(peer),
            runtime,
            workers: Some(workers),
        }))
    }
    pub(super) fn relay(&self, tx: Tx) -> bool {
        self.workers.as_ref().is_some_and(|(left, _)| {
            matches!(
                left.tx_relay().enqueue(tx),
                node::network::RelayOutcome::Queued
            )
        })
    }

    pub(super) fn lookup(&self, hash: &Hash) -> sys::Ret<LookupReport> {
        self.peer.lookup(hash)
    }

    pub(super) fn announcements(&self) -> Option<BlockAnnouncements<Local>> {
        self.workers
            .as_ref()
            .map(|(left, _)| left.block_announcements())
    }
}

impl Drop for PeerPair {
    fn drop(&mut self) {
        if let Some((left, right)) = self.workers.take() {
            let _ = self
                .runtime
                .block_on(async { tokio::join!(left.shutdown(), right.shutdown()) });
        }
    }
}
