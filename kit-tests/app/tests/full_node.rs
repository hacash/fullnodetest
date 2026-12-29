#![cfg(all(feature = "full-node", feature = "http"))]
//! The kit-only node uses a local test chain, a FIFO group and no VM or
//! mining component. The HTTP and P2P servers bind real loopback sockets.
use app::host::{Plan, Prepared};
use app::App;
use base::consensus::LongestHeightForkChoice;
use chain::{Chain, ChainTx, SubmitOutcome};
use db::{Backend, StoragePlan};
use field::{Address, Amount, Hash};
use leaf::{LeafChain, LeafEngineConfig, TestHooks, TestRules};
use node::transactions::{PoolPolicy, SubmissionMode};
use node::{LocalChain, Node, NodeConfig};
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};
use sys::{Rerr, Ret};
use txpool::{GroupConfig, MemTxPool, TxGroupId, TxOrdering};

struct Network((u32, Hash), bool);
impl NodeConfig for Network {
    type Chain = LocalChain<LeafChain>;
    fn identity(&self) -> (u32, Hash) {
        self.0
    }
    fn max_tx_bytes(&self) -> usize {
        16 * 1024
    }
    fn requires_network_for_production(&self) -> bool {
        self.1
    }
}
struct Policy;
impl PoolPolicy<LeafChain> for Policy {
    fn group(&self, _: &ChainTx<LeafChain>) -> Ret<TxGroupId> {
        Ok(TxGroupId(2))
    }
}

fn port() -> u16 {
    TcpListener::bind(("127.0.0.1", 0))
        .unwrap()
        .local_addr()
        .unwrap()
        .port()
}
fn prepare(path: &Path, listen_port: u16, seeds: Vec<String>) -> Ret<Prepared<LeafChain, Network>> {
    let storage = StoragePlan::persistent(path, Backend::Redb);
    let network = hacash_net::Config {
        listen_ip: "127.0.0.1".parse().unwrap(),
        listen_port,
        find_nodes: false,
        use_stable_nodes: false,
        boot_nodes: seeds,
        ..Default::default()
    }
    .validate(storage.data_dir())?;
    let runtime = runtime_async::runtime();
    let app = App::new(runtime.clone()).with_http(Arc::new(TestHttp(runtime)));
    let plan = Plan {
        storage: &storage,
        network,
        service_bits: 0,
        indexer: None,
    };
    let (host, ()) = plan.open(
        app,
        |store, stop| {
            Chain::<LeafChain>::boot(
                store,
                1,
                LeafEngineConfig::new,
                TestRules::new(),
                TestHooks::new(),
                LongestHeightForkChoice,
                4,
                || stop.is_stopping(),
            )
        },
        || {
            MemTxPool::new(vec![GroupConfig {
                id: TxGroupId(2),
                ordering: TxOrdering::Fifo,
                max_transactions: 8,
                max_bytes: 65536,
            }])
        },
        |chain, pool, network, stop| {
            let config = Network(chain.codec().identity(), network);
            let hold = stop.clone();
            let local = LocalChain::new(chain)?.with_admission(Box::new(move || hold.try_hold()));
            let (mut node, txs) =
                Node::open_with_pool(config, Arc::new(local), Arc::new(pool), Arc::new(Policy))?;
            let failure = stop.clone();
            node.set_failure_handler(Box::new(move |e| failure.report_failure("node", e)));
            Ok((Arc::new(node), txs, ()))
        },
    )?;
    Ok(host)
}

// The fixture serves exactly one GET over the selected runtime's TCP driver.
struct TestHttp(runtime::Runtime);

impl server::http::Executor for TestHttp {
    fn spawn_blocking(&self, work: Box<dyn FnOnce() + Send>) {
        self.0.spawn_blocking(work);
    }

    fn sleep(&self, duration: Duration) -> futures::future::BoxFuture<'static, ()> {
        self.0.sleep(duration)
    }
}

impl server::http::Server for TestHttp {
    fn serve(
        &self,
        routes: server::http::Routes,
        config: server::http::ServerConfig,
        max_body: usize,
        stop: sys::shutdown::ShutdownHandle,
    ) -> Ret<server::http::ServiceTask> {
        use futures::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
        use server::http::{Body, Method, Service};
        let listener = self
            .0
            .block_on(self.0.bind((config.listen_ip, config.listen_port).into()))
            .map_err(|e| sys::errf!("bind fixture: {e}"))?;
        let service = Service::new(
            routes,
            Arc::new(Self(self.0.clone())),
            max_body,
            stop.clone(),
        );
        Ok(Box::pin(async move {
            let request = async {
                let (socket, peer) = listener
                    .accept()
                    .await
                    .map_err(|e| sys::errf!("accept: {e}"))?;
                let mut reader = BufReader::new(socket);
                let mut line = String::new();
                reader
                    .read_line(&mut line)
                    .await
                    .map_err(|e| sys::errf!("read: {e}"))?;
                let uri = line.split_whitespace().nth(1).unwrap().parse().unwrap();
                let response = service
                    .dispatch(Method::GET, uri, peer, |_| async { Ok(Body::new()) })
                    .await;
                let header = format!(
                    "HTTP/1.1 {}\r\nConnection: close\r\n\r\n",
                    response.status()
                );
                let mut socket = reader.into_inner();
                socket
                    .write_all(header.as_bytes())
                    .await
                    .map_err(|e| sys::errf!("write: {e}"))?;
                socket
                    .write_all(response.body())
                    .await
                    .map_err(|e| sys::errf!("write: {e}"))?;
                Ok::<_, sys::Error>(())
            };
            if let futures::future::Either::Left((result, _)) =
                futures::future::select(std::pin::pin!(request), std::pin::pin!(stop.cancelled()))
                    .await
            {
                result?;
                stop.cancelled().await;
            }
            Ok(())
        }))
    }
}

fn attach_api(host: &mut Prepared<LeafChain, Network>, listen_port: u16) {
    let mut routes = api::routes();
    let config = server::http::ServerConfig {
        enable: true,
        listen_port,
        ..Default::default()
    };
    api::latest(&mut routes, host.node().reader().clone(), |_| {
        Ok(serde_json::json!({}))
    });
    let http = host.http().unwrap();
    host.add_service(move |stop| http.serve(routes, config, 65536, stop.into()));
}
fn wait_for(condition: impl Fn() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(15);
    while !condition() {
        assert!(Instant::now() < deadline, "peer did not catch up");
        std::thread::sleep(Duration::from_millis(25));
    }
}

#[test]
fn kit_only_two_peers_query_replay_and_release() -> Rerr {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("b");
    let peer = port();
    let a = prepare(&root.path().join("a"), peer, vec![])?;
    let node = a.node().clone();
    let txs = a.transactions().clone();
    let running_a = a.start()?;
    let receiver = port();
    let mut b = prepare(&path, receiver, vec![format!("127.0.0.1:{peer}")])?;
    let other = b.node().clone();
    let api_port = port();
    attach_api(&mut b, api_port);
    let running_b = b.start()?;
    wait_for(|| node.status().unwrap().production_allowed);
    let account = leaf::leaf_account(1);
    let to = Address::from(*leaf::leaf_account(2).address());
    let tx = leaf::transfer_tx(&account, &to, 100, 10, 10)?;
    txs.submit_transaction(&tx, SubmissionMode::LocalOnly, 11)?;
    assert_eq!(txs.pool().count(TxGroupId(2))?, 1);
    let block = leaf::build_block(
        node.codec().identity().1,
        1,
        12,
        leaf::prelude(leaf::leaf_miner_address(), 12),
        vec![tx],
    );
    let message = node.codec().decode_block(block.bytes())?;
    let announcements = running_a.network().unwrap().block_announcements();
    let (outcome, _) = node.submit_and_announce(message, 13, Some(&announcements))?;
    assert!(matches!(outcome, SubmitOutcome::Connected(_)));
    wait_for(|| {
        other
            .reader()
            .head()
            .is_ok_and(|h| h.block_hash == block.hash())
    });
    let mut http = TcpStream::connect(("127.0.0.1", api_port)).unwrap();
    http.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
    write!(
        http,
        "GET /latest HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n"
    )
    .unwrap();
    let mut reply = String::new();
    http.read_to_string(&mut reply).unwrap();
    let latest: serde_json::Value =
        serde_json::from_str(reply.split_once("\r\n\r\n").unwrap().1).unwrap();
    assert_eq!(latest["height"], 1, "{latest}");
    drop((node, other, txs, announcements));
    running_b.shutdown()?;
    running_a.shutdown()?;
    let reopened = prepare(&path, receiver, vec![])?;
    let value = reopened
        .node()
        .reader()
        .read_canonical(|_, state| base::corestate::CoreStateRead::wrap(state).balance_hac(&to))?;
    assert_eq!(value, Amount::zhu(5_000_100));
    reopened.start()?.shutdown()
}

#[test]
fn failed_late_service_releases_database_and_both_listeners() -> Rerr {
    let dir = tempfile::tempdir().unwrap();
    let p2p = port();
    let mut host = prepare(dir.path(), p2p, vec![])?;
    let api = port();
    attach_api(&mut host, api);
    host.add_service(move |_| {
        assert!(TcpListener::bind(("127.0.0.1", p2p)).is_err());
        assert!(TcpListener::bind(("127.0.0.1", api)).is_err());
        Err::<std::future::Ready<Rerr>, _>(sys::errc("fixture_failure", "forced late failure"))
    });
    assert!(host.start().err().unwrap().is("fixture_failure"));
    let mut host = prepare(dir.path(), p2p, vec![])?;
    attach_api(&mut host, api);
    host.start()?.shutdown()
}

#[test]
fn chain_workers_join_in_reverse_order_after_a_late_extension_error() -> Rerr {
    use std::sync::Mutex;
    struct Workers {
        port: u16,
        events: Arc<Mutex<Vec<&'static str>>>,
    }
    impl app::host::Extensions<LeafChain> for Workers {
        fn indexed(&mut self, _: &App) -> Rerr {
            self.events.lock().unwrap().push("indexed");
            Ok(())
        }
        fn connected(&mut self, _: &App, network: Option<&hacash_net::Service<LeafChain>>) -> Rerr {
            assert_eq!(network.unwrap().local_addr().unwrap().port(), self.port);
            self.events.lock().unwrap().push("connected");
            Err(sys::errc("extension_error", "late extension failed"))
        }
        fn stop(&mut self) {
            self.events.lock().unwrap().push("stop");
        }
        fn join(&mut self, _: &App) {
            self.events.lock().unwrap().push("join_connected");
        }
        fn join_indexed(&mut self, _: &App) {
            TcpListener::bind(("127.0.0.1", self.port)).expect("network already released");
            self.events.lock().unwrap().push("join_indexed");
        }
        fn stopped(&mut self) {
            self.events.lock().unwrap().push("stopped");
        }
    }
    let port = port();
    let root = tempfile::tempdir().unwrap();
    let events = Arc::new(Mutex::new(Vec::new()));
    let host = prepare(root.path(), port, vec![])?;
    let failure = host
        .start_with(Workers {
            port,
            events: events.clone(),
        })
        .err()
        .unwrap();
    assert!(failure.is("extension_error"));
    assert_eq!(
        *events.lock().unwrap(),
        [
            "indexed",
            "connected",
            "stop",
            "join_connected",
            "join_indexed",
            "stopped"
        ]
    );
    Ok(())
}

#[test]
fn shutdown_cancels_an_incomplete_handshake_and_releases_the_listener() -> Rerr {
    let root = tempfile::tempdir().unwrap();
    let listen_port = port();
    let running = prepare(root.path(), listen_port, vec![])?.start()?;
    let mut peer = TcpStream::connect(("127.0.0.1", listen_port)).unwrap();
    peer.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
    let magic = 2480357196u32.to_be_bytes();
    peer.write_all(&magic).unwrap();
    let mut reply = [0; 4];
    peer.read_exact(&mut reply).unwrap();
    assert_eq!(reply, magic);
    // The accepted socket is now waiting for VERSION. Stop must cancel it
    // before the handshake timeout and before returning control to the host.
    let started = Instant::now();
    running.shutdown()?;
    assert!(started.elapsed() < Duration::from_secs(5));
    assert_eq!(peer.read(&mut reply).unwrap(), 0);
    TcpListener::bind(("127.0.0.1", listen_port)).unwrap();
    Ok(())
}
