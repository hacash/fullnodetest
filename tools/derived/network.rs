// Shared integration checks, compiled independently in the mirror and extended
// workspaces. Each workspace supplies its own closed enum and signed transaction.
use base::types::{
    calculate_mrklroot, Block, BlockHeader, BlockRef, Transaction, TxBuilder, TxRef,
};
use engine::EngineConfig;
use field::{Address, Amount, Fixed16, Hash, Timestamp};
use fullnode::{Backend, StoragePlan};
use mainnet::{CoinbaseTx, HacashNode};
use std::{
    io::{Read, Write},
    net::{TcpListener, TcpStream},
    path::Path,
    time::{Duration, Instant},
};
use sys::{Account, Ret};

const KEY: &str = "derived-profile-payer";
const TIME: u64 = 1_730_000_010;

fn payer() -> Address {
    mainnet::params::address_policy().account_address(*Account::create_by(KEY).unwrap().address())
}

fn genesis() -> Ret<BlockRef<Action, CoinbaseTx>> {
    genesis_block(payer())
}

fn engine() -> Ret<Engine> {
    make_engine(payer())
}

fn free_port() -> u16 {
    TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port()
}

fn config(path: &Path, port: u16, seeds: Vec<String>) -> Ret<Config> {
    let mut cfg = Config::new(
        engine()?,
        StoragePlan::persistent(path, Backend::Redb),
        seeds,
    );
    let p2p = &mut cfg.settings.p2p;
    p2p.listen_ip = "127.0.0.1".parse().unwrap();
    p2p.listen_port = port;
    p2p.find_nodes = false;
    p2p.use_stable_nodes = false;
    Ok(cfg)
}

fn wait_for(message: &str, until: impl Fn() -> bool) {
    let limit = Instant::now() + Duration::from_secs(20);
    while !until() {
        assert!(Instant::now() < limit, "{message}");
        std::thread::sleep(Duration::from_millis(40));
    }
}

fn request(port: u16, method: &str, path: &str, body: &[u8]) -> serde_json::Value {
    let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(3)))
        .unwrap();
    write!(stream, "{method} {path} HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\nContent-Length: {}\r\n\r\n", body.len()).unwrap();
    stream.write_all(body).unwrap();
    let mut response = String::new();
    stream.read_to_string(&mut response).unwrap();
    serde_json::from_str(response.split_once("\r\n\r\n").unwrap().1).unwrap()
}

#[test]
fn isolated_network_packs_syncs_and_restarts() -> Ret<()> {
    use node::production::ProductionOutcome;
    let root = tempfile::tempdir().unwrap();
    let pa = root.path().join("a");
    let pb = root.path().join("b");
    let a_port = free_port();
    let (host_a, a) =
        config(&pa, a_port, vec![])?.open(fullnode::tokio_host::app(&Default::default())?)?;
    assert_eq!(a.node.codec().identity(), (CHAIN_ID, genesis()?.hash()));
    assert_eq!(a.node.codec().mint_params(), mainnet::params::mint_params());
    assert_eq!(
        a.transactions.minimum_fee_purity(),
        mainnet::MINIMUM_FEE_PURITY
    );
    let running_a = host_a.start()?;
    let b_port = free_port();
    let mut b_cfg = config(&pb, b_port, vec![format!("127.0.0.1:{a_port}")])?;
    let http = free_port();
    b_cfg.settings.server.enable = true;
    b_cfg.settings.server.listen_port = http;
    let (host_b, b) = b_cfg.open(fullnode::tokio_host::app(&Default::default())?)?;
    let running_b = host_b.start()?;
    wait_for("peers did not synchronize", || {
        a.node.status().unwrap().production_allowed
    });
    let raw = signed_tx()?;
    let signed = a.node.codec().decode_tx(sys::Bytes::from_vec(raw))?;
    let submitted = request(
        http,
        "POST",
        "/v2/submit/transaction",
        signed.bytes().as_ref(),
    );
    assert_eq!(submitted["pool_accepted"], true, "{submitted}");
    assert_eq!(submitted["relay_queued"], true, "{submitted}");
    wait_for("transaction relay did not reach producer", || {
        a.transactions.pool().count(mainnet::NORMAL).ok() == Some(1)
    });
    assert_eq!(a.transactions.pool().count(mainnet::NORMAL)?, 1);
    let template = miner::BlockTemplate::build(&a, payer(), Fixed16::default(), TIME)?
        .expect("eligible producer");
    assert_eq!(template.transactions().len(), 1);
    assert_eq!(template.transactions()[0].hash(), signed.hash());
    let (header, reward) = template.candidate(Hash::default(), 0);
    assert_eq!(header.difficulty, u32::MAX);
    assert_eq!(
        reward.reward,
        Amount::mei(mainnet::params::block_reward_number(1)?)
    );
    assert_eq!(
        template.target(),
        Hash::from(mainnet::difficulty_target(header.difficulty))
    );
    let sealed = template.seal(Hash::default(), 0)?;
    let expected = sealed.bind();
    let relay = running_a.network().unwrap().block_announcements();
    let result = a
        .node
        .submit_produced_block(template.parent(), sealed, TIME, Some(&relay))?;
    assert!(
        matches!(result, ProductionOutcome::Canonical { .. }),
        "{result:?}"
    );
    wait_for("replayed block did not reach the second peer", || {
        b.node.reader().head().ok() == Some(expected)
    });
    assert_tx_state(&b)?;
    let status = request(http, "GET", "/v2/status", &[]);
    assert_eq!(status["height"], 1, "{status}");
    assert_eq!(status["chain_id"], CHAIN_ID);
    assert_eq!(status["peers"], 1);
    drop((template, relay, signed, a, b));
    running_b.shutdown()?;
    running_a.shutdown()?;
    for port in [a_port, b_port, http] {
        TcpListener::bind(("127.0.0.1", port)).expect("listener released");
    }
    let mut restarted = config(&pb, b_port, vec![])?;
    restarted.settings.p2p.enable = false;
    let (host, node) = restarted.open(fullnode::tokio_host::app(&Default::default())?)?;
    assert_eq!(node.node.reader().head()?, expected);
    assert_tx_state(&node)?;
    drop(node);
    host.start()?.shutdown()
}

#[test]
fn identity_and_missing_host_rejected_before_acquiring_resources() -> Ret<()> {
    assert!(Engine::new(0, genesis()?, vec![], Action::host_fn).is_err());
    assert!(Engine::new(CHAIN_ID, genesis()?, vec![], |_| None).is_err());
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("unopened");
    let seed = fullnode::FullnodeSettings::memory().p2p.boot_nodes[0].clone();
    let error = config(&path, free_port(), vec![seed])?
        .open(fullnode::tokio_host::app(&Default::default())?)
        .err()
        .unwrap();
    assert!(error.is("derived_boot_nodes"));
    assert!(!path.exists());
    assert_ne!(engine()?.chain_id(), mainnet::params::MAINNET_CHAIN_ID);
    Ok(())
}

#[test]
fn diamond_business_is_bound_and_classified() -> Ret<()> {
    use node::transactions::PoolPolicy;
    let policy = mainnet::params::address_policy();
    let mut mint = mainnet::HacdMint::default();
    mint.d.number = field::DiamondNumber::from(107_001);
    mint.d.address = payer();
    mint.d.diamond = field::DiamondName::from(*b"WTYUIA");
    let mut tx = TxBuilder::<Action, CoinbaseTx>::standard(2, payer(), Amount::mei(1))?;
    tx.push_action(Action::HacdMint(mint.clone()))?;
    tx.set_timestamp(TIME)?;
    tx.fill_sign_account(&Account::create_by(KEY)?, &policy)?;
    let tx = TxRef::from_transaction(tx.build(), policy.context())?;
    assert_eq!(mainnet::diamond_mint(&tx), Some(&mint));
    let mainnet_tx = mainnet::TxRef::decode(tx.bytes(), policy.context())?;
    assert_eq!(mainnet::diamond_mint(&mainnet_tx), Some(&mint));
    let store = StoragePlan::Memory { receipts: None }.open()?;
    let chain = mainnet::HacashChain::boot_derived(
        engine()?,
        store.as_ref(),
        4,
        || false,
        Default::default(),
        |_| {},
    )?;
    let pool = mainnet::HacashPoolPolicy::new(&chain, Default::default());
    assert_eq!(pool.group(&tx)?, mainnet::HACD_MINT);
    let store_main = StoragePlan::Memory { receipts: None }.open()?;
    let main = mainnet::boot_chain(store_main.as_ref(), 4, || false)?;
    let main_pool = mainnet::HacashPoolPolicy::new(&main, Default::default());
    assert_eq!(main_pool.group(&mainnet_tx)?, pool.group(&tx)?);
    for height in [4, 5, 600_005] {
        let parent = chain::ParentBind {
            height: height - 1,
            block_hash: Hash::default(),
        };
        assert_eq!(
            pool.filter_candidates(mainnet::HACD_MINT, parent, &tx)?,
            main_pool.filter_candidates(mainnet::HACD_MINT, parent, &mainnet_tx)?
        );
    }
    Ok(())
}

#[test]
fn early_history_relaxations_are_mainnet_only() -> Ret<()> {
    use base::upgrade::UpgradeFlags;
    use chain::BlockValidator;
    let parent = genesis()?;
    let policy = mainnet::params::address_policy();
    let store = StoragePlan::Memory { receipts: None }.open()?;
    let chain = mainnet::HacashChain::boot_derived(
        engine()?,
        store.as_ref(),
        4,
        || false,
        Default::default(),
        |_| {},
    )?;
    let rules = mainnet::MainnetRules::derived(&mainnet::params::mint_params());
    let historical = mainnet::MainnetRules::new();
    for (difficulty, author) in [(u32::MAX - 1, payer()), (u32::MAX, base::BLACKHOLE_ADDR)] {
        let coinbase = CoinbaseTx {
            reward: Amount::mei(mainnet::params::block_reward_number(1)?),
            address: author,
            ..Default::default()
        };
        let tx: TxRef<Action, CoinbaseTx> =
            TxRef::from_transaction(Transaction::Prelude(coinbase), policy.context())?;
        let header = BlockHeader {
            height: 1,
            timestamp: Timestamp::from(TIME),
            difficulty,
            tx_count: 1,
            mrkl_root: calculate_mrklroot(&[tx.hash()]),
            prev_hash: parent.hash(),
            ..Default::default()
        };
        let block = BlockRef::from_block(
            Block {
                header,
                txs: vec![tx],
            },
            mainnet::block_hash,
            policy.context(),
        )?;
        chain.reader().with_head_history(|_, _, history| {
            historical.validate_against_parent(
                &block,
                &parent,
                history,
                TIME,
                UpgradeFlags::default(),
            )?;
            assert!(rules
                .validate_against_parent(&block, &parent, history, TIME, UpgradeFlags::default())
                .is_err());
            Ok(())
        })?;
    }
    Ok(())
}

#[test]
fn historical_transaction_exception_and_fitsh_pause_do_not_leak() -> Ret<()> {
    use engine::ExecutionConfig;
    let derived = engine()?;
    let duplicate = Hash::from([
        0xf2, 0x2d, 0xeb, 0x27, 0xdd, 0x28, 0x93, 0x39, 0x7c, 0x2b, 0xc2, 0x03, 0xdd, 0xc9, 0xbc,
        0x90, 0x34, 0xe4, 0x55, 0xfe, 0x63, 0x0d, 0x8e, 0xe3, 0x10, 0xe8, 0xb5, 0xec, 0xc6, 0xdc,
        0x56, 0x28,
    ]);
    let context = protocol::exec::TxRuleContext {
        chain_id: 0,
        block_hash: Hash::default(),
        height: 63_450,
        tx_index: Some(1),
    };
    assert!(mainnet::Mainnet
        .tx_rules()
        .allow_duplicate(&context, &duplicate, 63_448));
    assert!(!derived
        .tx_rules()
        .allow_duplicate(&context, &duplicate, 63_448));
    assert!(
        mainnet::Mainnet
            .protocol_rules_at(1)
            .skip_hac_self_transfer_balance_check
    );
    assert!(
        !derived
            .protocol_rules_at(1)
            .skip_hac_self_transfer_balance_check
    );
    assert!(!mainnet::Mainnet
        .flags_at(800_000)
        .has(hvm::UPGRADE_FITSH_OPCODES));
    assert!(derived.flags_at(800_000).has(hvm::UPGRADE_FITSH_OPCODES));
    Ok(())
}

#[test]
fn first_real_diamond_proof_is_held_until_the_mint_slot_and_executed() -> Ret<()> {
    // Hacash height 35135, block
    // 00000000c005b0988b6e7facb13809a96e503d9e17c7a8cd6b2387e86487298a.
    // Keep the proof and mint reward, sign a new bid from our funded account.
    use field::Decode;
    let proof = include_str!("diamond-1.hex").trim();
    let bytes = sys::bytes_from_hex(proof.as_bytes(), proof.len() / 2)?;
    let policy = mainnet::params::address_policy();
    let (mint, used) = mainnet::HacdMint::decode(&bytes, policy.context())?;
    assert_eq!(used, bytes.len());
    assert_eq!(mint.d.number.uint(), 1);
    let mut tx = TxBuilder::<Action, CoinbaseTx>::standard(2, payer(), Amount::mei(1))?;
    tx.push_action(Action::HacdMint(mint.clone()))?;
    tx.set_timestamp(TIME)?;
    tx.fill_sign_account(&Account::create_by(KEY)?, &policy)?;
    let tx = TxRef::from_transaction(tx.build(), policy.context())?;
    let mut config = Config::new(engine()?, StoragePlan::Memory { receipts: None }, vec![]);
    config.settings.p2p.enable = false;
    let (host, node) = config.open(fullnode::tokio_host::app(&Default::default())?)?;
    let running = host.start()?;
    for height in 1..=5 {
        let now = TIME + height;
        if height == 4 {
            node.transactions.submit_transaction(
                &tx,
                node::transactions::SubmissionMode::LocalOnly,
                now,
            )?;
            assert_eq!(node.transactions.pool().count(mainnet::HACD_MINT)?, 1);
        }
        let template =
            miner::BlockTemplate::build(&node, payer(), Fixed16::default(), now)?.unwrap();
        assert_eq!(template.transactions().len(), usize::from(height == 5));
        let block = template.seal(Hash::default(), 0)?;
        let outcome = node
            .node
            .submit_produced_block(template.parent(), block, now, None)?;
        assert!(matches!(
            outcome,
            node::production::ProductionOutcome::Canonical { .. }
        ));
    }
    let latest = node
        .node
        .reader()
        .read_canonical(|_, state| base::corestate::CoreStateRead::wrap(state).latest_diamond())?
        .unwrap();
    assert_eq!(latest.diamond, mint.d.diamond);
    assert_eq!(latest.number, mint.d.number);
    assert_eq!(latest.miner_address, mint.d.address);
    assert_eq!(latest.bid_fee, Amount::mei(1));
    assert_eq!(latest.born_height.uint(), 5);
    assert_eq!(node.transactions.pool().count(mainnet::HACD_MINT)?, 0);
    drop(node);
    running.shutdown()
}

#[test]
fn derived_store_rejects_mainnet_and_reopens_under_its_owner() -> Ret<()> {
    let root = tempfile::tempdir().unwrap();
    let storage = StoragePlan::persistent(root.path(), Backend::Redb);
    let mut first = Config::new(engine()?, storage.clone(), vec![]);
    first.settings.p2p.enable = false;
    let (host, node) = first.open(fullnode::tokio_host::app(&Default::default())?)?;
    drop(node);
    host.start()?.shutdown()?;
    let mut wrong = fullnode::FullnodeSettings::new(storage.clone());
    wrong.p2p.enable = false;
    let error = fullnode::FullnodeConfig::new(wrong)?
        .open(fullnode::tokio_host::app(&Default::default())?)
        .err()
        .unwrap();
    assert!(error.is(engine::codes::IDENTITY_MISMATCH), "{error}");
    let mut again = Config::new(engine()?, storage, vec![]);
    again.settings.p2p.enable = false;
    let (host, node) = again.open(fullnode::tokio_host::app(&Default::default())?)?;
    assert_eq!(node.node.codec().identity(), (CHAIN_ID, genesis()?.hash()));
    drop(node);
    host.start()?.shutdown()
}

#[test]
fn asert_seed_stays_aligned_but_early_targets_use_current_encoding() -> Ret<()> {
    let store = StoragePlan::Memory { receipts: None }.open()?;
    let chain = mainnet::HacashChain::boot_derived(
        engine()?,
        store.as_ref(),
        4,
        || false,
        Default::default(),
        |_| {},
    )?;
    chain.reader().with_head_history(|head, header, history| {
        for height in [1, mainnet::headers::ASERT_UPGRADE_HEIGHT] {
            let mut previous = *header;
            previous.height = height - 1;
            previous.difficulty = 0xe9cf_ffff;
            let mut parent = head.parent;
            parent.height = height - 1;
            let (main, old_target) =
                mainnet::production::next_header(parent, &previous, history, TIME)?;
            let (derived, target) = mainnet::production::next_header_with_params(
                parent,
                &previous,
                history,
                TIME,
                &mainnet::params::mint_params(),
                false,
            )?;
            assert_eq!(main, derived);
            if height == 1 {
                assert_ne!(old_target, target);
            } else {
                assert_eq!(main.difficulty, mainnet::headers::ASERT_START_TARGET_NUM);
                assert_eq!(old_target, target);
            }
        }
        Ok(())
    })?;
    Ok(())
}
