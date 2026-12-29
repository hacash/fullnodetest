//! The two independent sample packages share a launch policy and differ
//! only in chain identity and registered actions.
use super::{Action, Config, Engine, CHAIN_ID};
use base::types::{calculate_mrklroot, Block, BlockHeader, BlockRef, Transaction, TxRef};
use field::{Address, Amount, Balance, Encode, Fixed16, Timestamp};
use fullnode::{Backend, StoragePlan};
use mainnet::CoinbaseTx;
use sys::{Rerr, Ret};

/// Commit both the selected recipient and this network's complete ID.
pub fn genesis_block(recipient: Address) -> Ret<BlockRef<Action, CoinbaseTx>> {
    let policy = mainnet::params::address_policy();
    mainnet::production::verify_coinbase_privakey(Some(recipient))?;
    let mut message = *b"sample-chain0000";
    message[12..].copy_from_slice(&CHAIN_ID.to_be_bytes());
    let tx = TxRef::from_transaction(
        Transaction::Prelude(CoinbaseTx {
            address: recipient,
            message: Fixed16::from(message),
            reward: Amount::mei(10),
            ..Default::default()
        }),
        policy.context(),
    )?;
    let header = BlockHeader {
        timestamp: Timestamp::from(1_730_000_000),
        tx_count: 1,
        mrkl_root: calculate_mrklroot(&[tx.hash()]),
        ..Default::default()
    };
    BlockRef::from_block(
        Block {
            header,
            txs: vec![tx],
        },
        mainnet::block_hash,
        policy.context(),
    )
}

pub fn make_engine(recipient: Address) -> Ret<Engine> {
    let initial_state = vec![
        (
            base::corestate::balance_key(&recipient).to_vec(),
            Balance::hac(Amount::mei(10)).encode(),
        ),
        (b"_consensus.diamond_form".to_vec(), vec![1]),
    ];
    Engine::new(
        CHAIN_ID,
        genesis_block(recipient)?,
        initial_state,
        Action::host_fn,
    )
}

/// Run a local demo node. Both peers must name the same genesis recipient.
pub fn run() -> Rerr {
    let mut args = std::env::args().skip(1);
    let usage =
        || sys::errf!("expected DATA_DIR GENESIS_ADDRESS P2P_PORT API_PORT [BOOT_PEER ...]");
    let dir = args.next().ok_or_else(usage)?;
    let address = args.next().ok_or_else(usage)?;
    let p2p: u16 = args
        .next()
        .ok_or_else(usage)?
        .parse()
        .map_err(|_| usage())?;
    let http: u16 = args
        .next()
        .ok_or_else(usage)?
        .parse()
        .map_err(|_| usage())?;
    let policy = mainnet::params::address_policy();
    let recipient = Address::from_readable(&address, policy.context())?;
    let mut config = Config::new(
        make_engine(recipient)?,
        StoragePlan::persistent(dir, Backend::Redb),
        args.collect(),
    );
    config.settings.p2p.listen_ip = std::net::Ipv4Addr::LOCALHOST.into();
    config.settings.p2p.listen_port = p2p;
    config.settings.p2p.find_nodes = false;
    config.settings.p2p.use_stable_nodes = false;
    config.settings.server.enable = http != 0;
    config.settings.server.listen_port = http;
    let app = fullnode::tokio_host::process(&config.settings.runtime)?;
    let (host, node) = config.open(app)?;
    let (id, hash) = node.node.codec().identity();
    let running = host.start()?;
    println!("chain={id} genesis={hash:?} p2p={p2p} api={http}");
    drop(node);
    running.wait()
}
