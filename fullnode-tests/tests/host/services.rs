use app::shutdown::ShutdownHandle;
use fullnode::Fullnode;
use std::sync::Arc;
use std::sync::Mutex;
use sys::Ret;

fn application() -> app::App {
    fullnode::tokio_host::app(&Default::default()).unwrap()
}

fn offline() -> Fullnode {
    let mut settings = fullnode::FullnodeSettings::memory();
    settings.p2p.enable = false;
    fullnode::FullnodeConfig::new(settings)
        .unwrap()
        .open(application())
        .unwrap()
}

#[test]
fn starts_all_services_in_registration_order_and_joins_on_shutdown() {
    let mut host = offline();
    let starts = Arc::new(Mutex::new(Vec::new()));
    let finishes = Arc::new(Mutex::new(Vec::new()));
    for id in 1..=3 {
        let starts = starts.clone();
        let finishes = finishes.clone();
        host = host.with_service(move |stop| {
            starts.lock().unwrap().push(id);
            let hold = stop.try_hold().unwrap();
            Ok(async move {
                stop.cancelled().await;
                finishes.lock().unwrap().push(id);
                drop(hold);
                Ok(())
            })
        });
    }

    let running = host.start().unwrap();
    assert_eq!(*starts.lock().unwrap(), [1, 2, 3]);
    running.shutdown().unwrap();
    let mut finishes = finishes.lock().unwrap();
    finishes.sort_unstable();
    assert_eq!(*finishes, [1, 2, 3]);
}

#[test]
fn later_startup_failure_cancels_and_joins_earlier_service() {
    struct Pending {
        shutdown: ShutdownHandle,
        released: Arc<Mutex<Vec<u8>>>,
        id: u8,
    }
    impl Drop for Pending {
        fn drop(&mut self) {
            assert!(self.shutdown.is_stopping());
            self.released.lock().unwrap().push(self.id);
        }
    }

    let joined = Arc::new(Mutex::new(false));
    let earlier = joined.clone();
    let released = Arc::new(Mutex::new(Vec::new()));
    let mut host = offline()
        .with_service(move |stop| {
            let hold = stop.try_hold().unwrap();
            Ok(async move {
                stop.cancelled().await;
                *earlier.lock().unwrap() = true;
                drop(hold);
                Err(sys::errc("cleanup_error", "earlier service cleanup"))
            })
        })
        .with_service(|_| {
            Err::<std::future::Ready<sys::Rerr>, _>(sys::errc(
                "startup_error",
                "later service preparation",
            ))
        });
    for id in 1..=2 {
        let pending = Pending {
            shutdown: host.shutdown_handle(),
            released: released.clone(),
            id,
        };
        host = host.with_service(move |_| -> Ret<std::future::Ready<sys::Rerr>> {
            drop(pending);
            panic!("later service must not start");
        });
    }

    let error = host.start().err().expect("startup should fail");
    assert!(error.is("startup_error"));
    assert!(*joined.lock().unwrap());
    assert_eq!(*released.lock().unwrap(), [2, 1]);
}

#[test]
#[cfg(feature = "http-api")]
fn block_submit_gates_run_in_registration_order_and_short_circuit() {
    let observed = Arc::new(Mutex::new(Vec::new()));
    let mut host = offline();
    for id in 1..=3 {
        let observed = observed.clone();
        host = host.with_block_submit_gate(move || {
            observed.lock().unwrap().push(id);
            if id == 2 {
                return Err(sys::errc("denied", "second policy"));
            }
            Ok(())
        });
    }
    let gate = host.take_submit_gate().unwrap();
    assert!(gate().unwrap_err().is("denied"));
    assert_eq!(*observed.lock().unwrap(), [1, 2]);
}

struct LocalPool;
impl node::transactions::PoolPolicy<mainnet::MainnetChain> for LocalPool {
    fn group(&self, tx: &mainnet::TxRef) -> Ret<txpool::TxGroupId> {
        if mainnet::diamond_mint(tx).is_some() {
            return Err(sys::errc(
                "local_bid_disabled",
                "this offline pool does not take bids",
            ));
        }
        Ok(mainnet::NORMAL)
    }
    fn minimum_fee_purity(&self) -> u64 {
        871_234
    }
}

fn preset(storage: fullnode::StoragePlan) -> Ret<fullnode::FullnodeConfig> {
    let mut settings = fullnode::FullnodeSettings::new(storage);
    settings.p2p.enable = false;
    fullnode::FullnodeConfig::new(settings)
}

fn assert_preset(host: &Fullnode, storage: &str, floor: u64) -> sys::Rerr {
    assert_eq!(host.storage_name(), storage);
    assert_eq!(
        host.node().node.codec().identity(),
        (
            fullnode::MAINNET_CHAIN_ID,
            field::Hash::from(fullnode::MAINNET_GENESIS)
        )
    );
    assert_eq!(
        host.node().transactions.pool().groups(),
        mainnet::PoolConfig::new(10, 10).groups()?
    );
    assert_eq!(host.node().transactions.minimum_fee_purity(), floor);
    assert_eq!(
        host.node().node.codec().mint_params(),
        mainnet::params::mint_params()
    );
    assert!(!host.has_network());
    #[cfg(feature = "mining")]
    assert!(
        host.block_miner().is_none() && host.diamond_miner().is_none() && !host.has_auto_bidder()
    );
    #[cfg(feature = "http-api")]
    assert!(!host.server_enabled());
    Ok(())
}

#[test]
fn default_identity_and_single_pool_override_are_independent() -> sys::Rerr {
    let plain = offline();
    assert_preset(&plain, "memory", mainnet::MINIMUM_FEE_PURITY)?;
    plain.start()?.shutdown()?;
    let custom = preset(fullnode::StoragePlan::Memory { receipts: None })?
        .with_pool_policy(|_, _| Ok(Arc::new(LocalPool)))
        .open(application())?;
    assert_preset(&custom, "memory", 871_234)?;
    custom.start()?.shutdown()
}

#[test]
fn incompatible_network_policy_and_failed_factory_are_not_replaced() -> sys::Rerr {
    let err = fullnode::FullnodeConfig::new(fullnode::FullnodeSettings::memory())?
        .with_pool_policy(|_, _| Ok(Arc::new(LocalPool)))
        .open(application())
        .err()
        .unwrap();
    assert!(err.is("hacash_pool_incompatible"));
    let err = preset(fullnode::StoragePlan::Memory { receipts: None })?
        .with_pool_policy(|_, _| Err(sys::errc("custom_factory_failure", "factory failed")))
        .open(application())
        .err()
        .unwrap();
    assert!(err.is("custom_factory_failure"));
    Ok(())
}

#[test]
#[cfg(feature = "redb")]
fn single_store_override_then_combine_store_pool_and_service() -> sys::Rerr {
    let dir = tempfile::tempdir().unwrap();
    let store = fullnode::StoragePlan::persistent(dir.path(), fullnode::Backend::Redb);
    let first = preset(store.clone())?.open(application())?;
    assert_preset(&first, "redb", mainnet::MINIMUM_FEE_PURITY)?;
    first.start()?.shutdown()?;
    let (tx, rx) = std::sync::mpsc::channel();
    let second = preset(store)?
        .with_pool_policy(|_, _| Ok(Arc::new(LocalPool)))
        .open(application())?
        .with_service(move |stop| {
            Ok(async move {
                stop.cancelled().await;
                tx.send("joined").unwrap();
                Ok(())
            })
        });
    assert_preset(&second, "redb", 871_234)?;
    second.start()?.shutdown()?;
    assert_eq!(rx.try_recv().unwrap(), "joined");
    Ok(())
}

#[test]
#[cfg(feature = "http-api")]
fn injected_http_uses_selected_runtime_and_releases_listener() -> Ret<()> {
    use server::http::{Output, Routes, ServerConfig};
    use std::io::{Read, Write};
    use std::net::{TcpListener, TcpStream};
    use std::time::Duration;

    let mut app = application();
    let http = app.http()?;
    let reserved = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let address = reserved.local_addr().unwrap();
    let config = ServerConfig {
        enable: true,
        listen_port: address.port(),
        ..Default::default()
    };
    assert!(http
        .serve(Routes::default(), config, 2, app.handle().into())
        .is_err());
    drop(reserved);
    let mut routes = Routes::default();
    routes.register("/echo", true, |_, body| {
        Ok(Output::Data {
            bytes: body.to_vec(),
            binary: true,
            next: None,
        })
    });
    routes.enable_v2();
    let task = app.start_service("HTTP test", |stop| {
        http.serve(routes, config, 2, stop.into())
    })?;
    for (body, status) in [("ok", "200 OK"), ("too long", "413 Payload Too Large")] {
        let mut client = TcpStream::connect(address).unwrap();
        client
            .set_read_timeout(Some(Duration::from_secs(3)))
            .unwrap();
        write!(client, "POST /v2/echo HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{body}", body.len()).unwrap();
        let mut reply = String::new();
        client.read_to_string(&mut reply).unwrap();
        assert!(reply.starts_with(&format!("HTTP/1.1 {status}")), "{reply}");
        assert!(reply.contains("cache-control: no-store"), "{reply}");
    }
    app.handle().request_stop();
    app.runtime().block_on(task.join())?;
    app.finish()?;
    TcpListener::bind(address).unwrap();
    Ok(())
}

#[test]
fn supply_audit_uses_one_canonical_view_and_detects_the_smallest_difference() -> Ret<()> {
    use base::corestate::KEY_BALANCE;
    use field::{Amount, Balance, Decode, Encode};
    use mainnet::supply::Audit;
    let host = offline();
    let node = host.node();
    let reader = node.node.reader();
    for change in [false, true] {
        let report = reader.read_canonical(|head, state| {
            let tip = head.tip();
            let mut audit = Audit::new(tip.height, tip.block_hash, state)?;
            let mut changed = false;
            head.scan_state(|key, raw| {
                if change && !changed && key[0] == KEY_BALANCE {
                    let mut balance = Balance::decode(raw, state.decode_context())?.0;
                    balance.hacash = balance.hacash.add_exact(&Amount::small(1, 0))?;
                    audit.observe(key, &balance.encode())?;
                    changed = true;
                } else {
                    audit.observe(key, raw)?;
                }
                Ok(())
            })?;
            audit.finish()
        })?;
        assert_eq!(report.balanced, !change);
        assert!(report.summary.contains(if change {
            "EXCESS HAC"
        } else {
            "BALANCED difference=0 HAC"
        }));
    }
    let failed = reader
        .read_canonical(|head, _| head.scan_state(|_, _| Err(sys::errf!("injected scan failure"))));
    assert!(failed.unwrap_err().msg.contains("injected scan failure"));
    Ok(())
}

#[test]
fn supply_audit_includes_blocks_above_the_durable_root() -> Ret<()> {
    use base::consensus::LongestHeightForkChoice;
    use engine::{memstore::MemStorage, Engine};
    let mut chain = mainnet::Chain::open(
        Engine::open(mainnet::Mainnet, MemStorage::new())?,
        mainnet::MainnetRules::new(),
        mainnet::MainnetHooks::live(mainnet::params::mint_params()),
        LongestHeightForkChoice,
    )?;
    for line in include_str!("../../fixtures/blocks-1-10.hex")
        .lines()
        .take(3)
    {
        let block = sys::fixed_from_hex::<131>(line.as_bytes()).unwrap();
        chain.submit_block(sys::Bytes::from_slice(&block), 1_700_000_000)?;
        chain.select_best()?;
    }
    let reader = chain.reader();
    assert_eq!(reader.stable()?.height, 0);
    let report = reader.read_canonical(|head, state| {
        let tip = head.tip();
        assert_eq!(tip.height, 3);
        let mut audit = mainnet::supply::Audit::new(tip.height, tip.block_hash, state)?;
        head.scan_state(|k, v| audit.observe(k, v).map(|_| ()))?;
        audit.finish()
    })?;
    assert!(report.balanced, "{}", report.summary);
    assert!(report.summary.contains("held: 3.109 HAC"));
    Ok(())
}

#[test]
#[cfg(feature = "redb")]
fn diamond_index_is_fixed_at_initialization_but_samples_can_change() -> sys::Rerr {
    for enabled in [false, true] {
        let dir = tempfile::tempdir().unwrap();
        let open = |form, sample| {
            let mut s = fullnode::FullnodeSettings::new(fullnode::StoragePlan::persistent(
                dir.path(),
                fullnode::Backend::Redb,
            ));
            s.p2p.enable = false;
            s.chain.diamond_form = form;
            s.chain.options.recent_blocks = sample;
            s.chain.options.average_fee_purity = sample;
            fullnode::FullnodeConfig::new(s)?.open(application())
        };
        open(enabled, false)?.start()?.shutdown()?;
        let err = open(!enabled, true)
            .err()
            .expect("must reject changing the index");
        assert!(err.is("diamond_form_mismatch"), "{err}");
        open(enabled, true)?.start()?.shutdown()?;
    }
    Ok(())
}
