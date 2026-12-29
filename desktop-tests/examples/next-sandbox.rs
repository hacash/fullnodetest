//! Test-only pair of isolated, memory-only Next nodes for the desktop UI test.
//! Synthetic balances, no public peers, chain files or wallet secrets. Test PoW is local only.
//! Both processes (test harness and this binary) require a loopback-only network.
#[cfg(not(all(debug_assertions, target_os = "linux")))]
fn main() {
    panic!("requires a Linux debug build and isolated test network");
}

#[cfg(all(debug_assertions, target_os = "linux"))]
fn main() {
    let interfaces = std::fs::read_to_string("/proc/net/dev").expect("network namespace");
    let names = interfaces
        .lines()
        .filter_map(|s| s.split_once(':').map(|pair| pair.0.trim()))
        .collect::<Vec<_>>();
    assert_eq!(names, ["lo"], "use an isolated loopback-only network");
    let payer = field::Address::from_readable(
        &std::env::args().nth(1).expect("fresh test address"),
        mainnet::params::address_policy().context(),
    )
    .unwrap();
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .unwrap();
    runtime
        .block_on(pair(payer, runtime.handle().clone()))
        .unwrap();
}

#[cfg(all(debug_assertions, target_os = "linux"))]
fn fixture(payer: &field::Address) -> sys::Ret<std::sync::Arc<mainnet::MainnetNode>> {
    use engine::{
        genesis::{GenesisRows, META_ENGINE_IDENTITY, META_GENESIS_FLAG},
        memstore::MemStorage,
        storage::CommitMeta,
        EngineConfig,
    };
    use mainnet::*;
    use std::sync::Arc;
    let store = MemStorage::new();
    let genesis = Mainnet.genesis()?.hash();
    let mut rows = GenesisRows::new(mainnet::params::address_policy().context());
    // Test sub-zhu precision without changing the wallet's eight-place input policy.
    let credit = field::Amount::from("1000000000001:237")?;
    base::corestate::hac_add(&mut rows, payer, &credit)?;
    base::corestate::sat_add(&mut rows, payer, &field::Satoshi::from(42))?;
    let mut initial = Mainnet.genesis_state_rows()?;
    initial.extend(rows.into_rows());
    let mut identity = Mainnet.chain_id().to_be_bytes().to_vec();
    identity.extend_from_slice(genesis.as_ref());
    store.initialize(
        initial,
        CommitMeta {
            height: 0,
            hash: genesis,
            marker: b"genesis".to_vec(),
        },
        vec![
            (META_ENGINE_IDENTITY.to_vec(), identity),
            (META_GENESIS_FLAG.to_vec(), genesis.as_ref().to_vec()),
        ],
    )?;
    let engine = engine::Engine::open(Mainnet, store)?;
    let chain = Chain::open(
        engine,
        MainnetRules::new(),
        MainnetHooks::live(params::mint_params()),
        base::consensus::LongestHeightForkChoice,
    )?
    .with_confirmation_window(4);
    let pool = Arc::new(MainnetTxPool::new(PoolConfig::new(10, 10).groups()?)?);
    Ok(Arc::new(MainnetNode::open(
        chain,
        pool,
        MainnetNodeConfig {
            requires_network_for_production: true,
            ..Default::default()
        },
    )?))
}

#[cfg(all(debug_assertions, target_os = "linux"))]
async fn pair(payer: field::Address, handle: tokio::runtime::Handle) -> sys::Rerr {
    let shutdown = node_runtime::shutdown::Shutdown::new();
    let mut networks = Vec::new();
    let mut block_miner = None;
    let mut servers = Vec::new();
    for (index, listen_port) in [8082, 8083].into_iter().enumerate() {
        let node = fixture(&payer)?;
        let prepared = hacash_net::Config {
            listen_ip: std::net::Ipv4Addr::LOCALHOST.into(),
            listen_port: if index == 0 { 33371 } else { 0 },
            boot_nodes: if index == 0 {
                vec![]
            } else {
                vec!["127.0.0.1:33371".into()]
            },
            find_nodes: false,
            use_stable_nodes: false,
            accept_nodes: index == 0,
            node_name: format!("isolated-wallet-{index}"),
            ..Default::default()
        }
        .validate(None)?
        .resolve()?
        .unwrap()
        .prepare(
            node.node.clone(),
            node.transactions.clone(),
            mainnet::DIAMOND_RELAY_SERVICE_BIT,
            |error| eprintln!("test network: {error}"),
        )?;
        let peers = prepared.peer_count();
        let list = prepared.peer_list();
        let network = prepared
            .start(runtime_tokio::runtime(handle.clone()))
            .await?;
        let config = fullnode::ServerConfig {
            enable: true,
            listen_port,
            ..Default::default()
        };
        if index == 0 {
            // Separate test coinbase address leaves both transfer balances observable.
            let reward = field::Address::from_readable(
                "1BgGZ9tcN4rm9KBzDn7KprQz87SZ26SAMH",
                mainnet::params::address_policy().context(),
            )?;
            let config = miner::BlockMinerConfig::new(reward, field::Fixed16::from([0u8; 16]))?;
            block_miner = Some(std::sync::Arc::new(miner::BlockMiner::new(
                node.clone(),
                config,
                Some(network.block_announcements()),
            )?));
        }
        let routes = fullnode_api::routes(
            node,
            config,
            fullnode_api::Services {
                blocks: None,
                relay: Some(network.tx_relay()),
                block_miner: if index == 0 {
                    block_miner.clone()
                } else {
                    None
                },
                diamond_miner: None,
                submit_gate: None,
                log_delete_auth_hash: None,
            },
            peers,
            list,
        );
        use http_axum::Server;
        servers.push(tokio::spawn(http_axum::Axum::new(handle.clone()).serve(
            routes,
            config,
            2 * (mainnet::params::MAX_BLOCK_SIZE + 100),
            shutdown.handle().into(),
        )?));
        networks.push(network);
    }
    println!("Isolated Next pair ready");
    tokio::task::spawn_blocking(|| std::io::stdin().read_line(&mut String::new()))
        .await
        .unwrap()
        .unwrap();
    block_miner.unwrap().stop();
    shutdown.handle().request_stop();
    for server in servers {
        server.await.unwrap()?;
    }
    for net in networks {
        net.shutdown().await?;
    }
    Ok(())
}
