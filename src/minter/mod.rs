//! Loopback-only test network. The production engine, HVM, pool and API
//! run against a fresh store with funded genesis accounts.
use base::consensus::{BlockHistory, LongestHeightForkChoice, MintParams};
use base::state::{StateLayer, StateRead};
use base::types::{BlockBuilder, BlockHeader, BlockPkgView, BlockView, TxProtocol};
use base::upgrade::UpgradeFlags;
use chain::{BlockValidator, Chain, ChainConfig, NoAdmission};
use engine::memstore::MemStorage;
use engine::{EngineConfig, ExecutionConfig};
use mainnet::{BlockRef, CoinbaseTx, Mainnet, MainnetAction, Transaction, TxRef};
use node::transactions::{NodeTransactions, PackOptions, PackingGroup, PoolPolicy};
use node::{LocalChain, Node, NodeConfig};
use serde_json::json;
use server::http::{Output, Routes};
use std::sync::Arc;
use sys::{Rerr, Ret, ToHex};
use txpool::{GroupConfig, MemTxPool, TxGroupId, TxOrdering};

include!("hacds_fixture.rs");
include!("initialize.rs");

pub struct Testnet {
    /// When set, fund this account without importing the pre-mined diamond pool.
    unseeded_author: Option<Address>,
}
impl base::ProtocolTypes for Testnet {
    type Action = MainnetAction;
    type Prelude = CoinbaseTx;
}
impl EngineConfig for Testnet {
    fn address_policy(&self) -> chain_policy::ChainPolicy {
        mainnet::params::address_policy()
    }
    type Hasher = mainnet::X16rs;
    fn params(&self) -> Ret<base::params::ParamTable> {
        // The test chain uses the original non-mainnet issuance window.
        // Chain selection no longer happens inside the asset action.
        let mut table = Mainnet.params()?;
        table.put_replace(protocol::mainnet::params::AssetRules {
            alive_height: 0,
            min_serial: 5,
        });
        Ok(table)
    }
    fn chain_id(&self) -> u32 {
        1
    }
    fn mint_params(&self) -> MintParams {
        MintParams {
            each_block_target_time: 1,
            difficulty_adjust_blocks: 0x00ff_ffff_ffff_ffff,
            difficulty_group_blocks: 1,
            ..Mainnet.mint_params()
        }
    }
    fn flags_at(&self, height: u64) -> UpgradeFlags {
        Mainnet.flags_at(height)
    }
    fn genesis(&self) -> Ret<BlockRef> {
        Mainnet.genesis()
    }
    fn genesis_state_rows(&self) -> Ret<Vec<(Vec<u8>, Vec<u8>)>> {
        let mut rows = engine::genesis::GenesisRows::new(self.address_policy().context());
        for (key, val) in Mainnet.genesis_state_rows()? {
            rows.set(&key, val);
        }
        if let Some(address) = self.unseeded_author {
            CoreState::wrap(&mut rows).balance_set(&address, &Balance::hac(Amount::mei(100)));
        } else {
            do_initialize(&mut rows)?;
        }
        Ok(rows.into_rows())
    }
}
impl ExecutionConfig for Testnet {
    type Shared = <Mainnet as ExecutionConfig>::Shared;
    type TxExt = <Mainnet as ExecutionConfig>::TxExt;

    fn bind_execution(
        &self,
        params: &base::params::ParamTable,
        policy: &chain_policy::ChainPolicy,
    ) -> Ret<Self::Shared> {
        Mainnet.bind_execution(params, policy)
    }
    fn new_extension(shared: &Self::Shared) -> Self::TxExt {
        Mainnet::new_extension(shared)
    }
    fn begin_block(shared: &Self::Shared, layer: &mut dyn StateLayer, height: u64) -> Rerr {
        Mainnet::begin_block(shared, layer, height)
    }
    fn end_block(
        shared: &Self::Shared,
        layer: &mut dyn StateLayer,
        height: u64,
        fast: bool,
    ) -> Rerr {
        Mainnet::end_block(shared, layer, height, fast)
    }
}
pub struct TestChain;
impl ChainConfig for TestChain {
    type Engine = Testnet;
    type Validator = TestRules;
    type Admission = NoAdmission;
    type Choice = LongestHeightForkChoice;
}

// Test blocks need no PoW and may share a timestamp with their parent.
// Chain still checks the header, Merkle root, signatures and state transition.
pub struct TestRules;
impl BlockValidator<MainnetAction, CoinbaseTx> for TestRules {
    fn validate_stateless(&self, block: &BlockRef, _: &MintParams) -> Rerr {
        if block.header().difficulty != 1 {
            return Err(sys::err("unexpected test difficulty"));
        }
        Ok(())
    }
    fn validate_block_time(&self, block: &BlockHeader, parent: &BlockHeader, now: u64) -> Rerr {
        if block.timestamp < parent.timestamp || block.timestamp.value() > now {
            return Err(sys::err("invalid test block time"));
        }
        Ok(())
    }
    fn validate_against_parent(
        &self,
        block: &BlockRef,
        _: &dyn BlockPkgView,
        _: &dyn BlockHistory,
        _: u64,
        _: UpgradeFlags,
    ) -> Rerr {
        let Some(Transaction::Prelude(tx)) = block.block().txs.first().map(|t| t.tx()) else {
            return Err(sys::err("missing test coinbase"));
        };
        if !mainnet::params::address_policy().is_signer(&tx.address)
            || tx.reward
                != Amount::mei(mainnet::params::block_reward_number(block.header().height)?)
        {
            return Err(sys::err("invalid test coinbase"));
        }
        Ok(())
    }
    fn verify_after_state(
        &self,
        block: &BlockRef,
        state: &dyn StateRead,
        parent: &dyn StateRead,
    ) -> Rerr {
        mainnet::MainnetRules::new().verify_after_state(block, state, parent)
    }
}
pub struct TestNode((u32, Hash));
impl NodeConfig for TestNode {
    type Chain = LocalChain<TestChain>;
    fn identity(&self) -> (u32, Hash) {
        self.0
    }
    fn max_tx_bytes(&self) -> usize {
        mainnet::MAX_TX_SIZE
    }
}
const GROUP: TxGroupId = TxGroupId(0);
struct Policy(Address);
impl PoolPolicy<TestChain> for Policy {
    fn group(&self, _: &TxRef) -> Ret<TxGroupId> {
        Ok(GROUP)
    }
    fn trial_author(&self) -> Option<Address> {
        Some(self.0)
    }
    fn recheck_interval(&self, _: TxGroupId) -> Option<u64> {
        Some(1)
    }
}

pub fn mine(
    node: &Node<TestNode>,
    txs: &NodeTransactions<TestChain>,
    author: Address,
) -> Ret<Output> {
    let now = api::operations::now()?;
    let parent = node.reader().head()?;
    let height = parent.height + 1;
    let coinbase = TxRef::from_transaction(
        Transaction::Prelude(CoinbaseTx {
            address: author,
            reward: Amount::mei(mainnet::params::block_reward_number(height)?),
            ..Default::default()
        }),
        node.codec().address_policy().context(),
    )?;
    let limit = mainnet::params::MAX_BLOCK_TXS;
    let (_, packed) = txs.pack_with_prelude(
        PackOptions {
            groups: &[PackingGroup {
                id: GROUP,
                max_candidates: limit,
                max_included: limit,
            }],
            max_transactions: limit,
            max_bytes: mainnet::params::MAX_BLOCK_SIZE,
            reserved_transactions: 1,
            reserved_bytes: coinbase.bytes().len() + 100,
            author: Some(author),
            now,
        },
        &coinbase,
        |_, _, _| Ok(()),
    )?;
    if packed.head.parent != parent {
        return Err(sys::err("head changed during packing"));
    }
    let count = packed.transactions.len();
    let mut block = BlockBuilder::new(BlockHeader {
        height,
        timestamp: Timestamp::from(now),
        prev_hash: parent.block_hash,
        difficulty: 1,
        ..Default::default()
    });
    block.push_transaction(coinbase)?;
    for tx in packed.transactions {
        block.push_transaction(tx)?;
    }
    let block = node.codec().seal_block(block.build())?;
    let result = node.submit_produced_block(packed.head, block, now, None)?;
    if !matches!(
        result,
        node::production::ProductionOutcome::Canonical { .. }
    ) {
        return Err(sys::errf!("test block not canonical: {result:?}"));
    }
    Ok(Output::Json(json!({"height":height,"packed_txs":count})))
}

pub use mainnet;
pub use node;
pub use node::transactions::SubmissionMode;

type LocalTestNode = (Arc<Node<TestNode>>, Arc<NodeTransactions<TestChain>>);
fn receipts() -> engine::receipts::ReceiptConfig {
    use engine::receipts::{Features, DEFAULT_FEATURES};
    engine::receipts::ReceiptConfig {
        open_height: 0,
        keep_blocks: 0,
        features: Features::from_groups(DEFAULT_FEATURES.iter().copied().chain([
            mainnet::receipt::CONTRACT_LOG,
            mainnet::receipt::MAINCALL_RETURN,
        ])),
    }
}

/// A fresh node and transaction pool for integration tests without an HTTP listener.
pub fn open_node(author: Address) -> Ret<LocalTestNode> {
    open_test_node(
        author,
        Testnet {
            unseeded_author: None,
        },
    )
}

/// For tests that mine the first diamond with a known proof.
pub fn open_unseeded_node(author: Address) -> Ret<LocalTestNode> {
    open_test_node(
        author,
        Testnet {
            unseeded_author: Some(author),
        },
    )
}

fn open_test_node(author: Address, network: Testnet) -> Ret<LocalTestNode> {
    open_with_store(
        author,
        network,
        MemStorage::for_simulation(Some(receipts()), 0),
    )
}

fn open_with_store(
    author: Address,
    network: Testnet,
    store: Arc<MemStorage>,
) -> Ret<LocalTestNode> {
    let chain = Chain::<TestChain>::open(
        engine::Engine::open(network, store)?,
        TestRules,
        NoAdmission,
        LongestHeightForkChoice,
    )?
    .with_confirmation_window(0);
    let config = TestNode(chain.codec().identity());
    let pool = MemTxPool::new(vec![GroupConfig {
        id: GROUP,
        ordering: TxOrdering::FeePurity,
        max_transactions: 10_000,
        max_bytes: 64 << 20,
    }])?;
    let (node, txs) = Node::open_with_pool(
        config,
        Arc::new(LocalChain::new(chain)?),
        Arc::new(pool),
        Arc::new(Policy(author)),
    )?;
    Ok((Arc::new(node), txs))
}

fn test_routes(author: Address, max: usize, (node, txs): LocalTestNode) -> Ret<Routes> {
    let reader = node.reader().clone();
    let mut routes = api::routes();
    api::latest(&mut routes, reader.clone(), |state| {
        Ok(json!({
            "diamond_number":base::CoreStateRead::wrap(state).latest_diamond()?.map_or(0,|d|d.number.uint())
        }))
    });
    api::accounts::register(&mut routes, reader.clone());
    api::pool(&mut routes, txs.clone(), max);
    api::blocks::register(&mut routes, reader.clone(), max);
    api::transactions::register(
        &mut routes,
        reader.clone(),
        txs.clone(),
        |tx, body| {
            if let Some(address) = tx.tx().actions().iter().find_map(|act| match act {
                MainnetAction::ContractDeploy(d) => Some(
                    vm::ContractAddress::calculate(
                        &tx.tx().main(),
                        &d.nonce,
                        &mainnet::params::address_policy(),
                    )
                    .unwrap()
                    .to_addr(),
                ),
                _ => None,
            }) {
                body["contract_address"] = json!(address.to_readable());
            }
        },
        max,
        api::EventProfile {
            log: |log| hvm_api::log_json(log, &mainnet::params::address_policy()),
            features: &[
                ("contract_log", mainnet::receipt::CONTRACT_LOG),
                ("maincall_return", mainnet::receipt::MAINCALL_RETURN),
            ],
            extension: |kind, data, _, _| {
                hvm_api::receipt_event(kind, data, &mainnet::params::address_policy())
            },
            ..Default::default()
        },
    );
    let input = Arc::new(api::TxInput::new(node.codec(), node.max_tx_bytes(), |tx| {
        if tx.tx().is_block_prelude() {
            return Err(sys::err("coinbase is not a user transaction"));
        }
        Ok(())
    }));
    hvm_api::register(
        &mut routes,
        reader,
        Some(author),
        hvm_api::CallConfig {
            debug_routes: true,
            call_fee: Amount::unit232(100_000_000_000),
            call_credit: Amount::unit232(10_000_000_000_000_000),
            main_call: |tx| {
                tx.tx().actions().iter().find_map(|a| match a {
                    MainnetAction::ContractMainCall(call) => {
                        Some(hvm::contract_vm::ContractMainCallLeg {
                            codeconf: call.codeconf.uint(),
                            codes: call.codes.as_ref().to_vec(),
                        })
                    }
                    _ => None,
                })
            },
        },
        input,
    );
    let admin = node.clone();
    hvm_api::register_delete(&mut routes, LOG_AUTH.into(), move |h| {
        admin.delete_events(h, vmwire::receipt::LOG.selector())
    });
    let codec = node.codec();
    let submit = txs.clone();
    routes.submit("/submit/transaction", true, move |p, body| {
        let raw = match p.get("encoding").map(String::as_str).unwrap_or("raw") {
            "raw" => body.to_vec(),
            "hex" => sys::bytes_from_hex(&body, body.len() / 2)?,
            _ => return Err(sys::err("expected raw or hex transaction")),
        };
        let bound = codec.decode_tx(sys::Bytes::from_vec(raw))?;
        let tx = bound.transaction();
        let mode = if api::Query(p).flag("only_insert_txpool")? {
            SubmissionMode::LocalOnly
        } else {
            SubmissionMode::Relay
        };
        let receipt = submit.submit_transaction(tx, mode, api::operations::now()?)?;
        api::submission_response(
            json!({"id":tx.id().as_ref().to_hex(), "hash":tx.hash().as_ref().to_hex()}),
            receipt.stored,
            false,
        )
    });
    routes.submit("/test/mine", true, move |_, _| mine(&node, &txs, author));
    Ok(routes)
}

// Only bound on loopback, for the log deletion integration tests.
pub(crate) const LOG_AUTH: &str = "fullnodetest-local";
/// Holds the runtime and listener for exactly the lifetime of a simulation.
pub struct Simulation {
    pub api_base: String,
    store: Arc<MemStorage>,
    app: app::App,
    service: app::ServiceTask,
}

impl Simulation {
    pub fn start(path: &str) -> Ret<Self> {
        Self::open_with_history(
            crate::automation::config::simulation_server(path)?,
            crate::automation::config::miner_reward(path)?,
            crate::automation::config::history_blocks(path)?,
        )
    }

    pub fn open(cfg: server::http::ServerConfig, author: Address) -> Ret<Self> {
        Self::open_with_history(cfg, author, 0)
    }

    /// Preserve a specific recent block or the next block until released
    /// with None. A subsequent request replaces the previous exception.
    pub fn retain_history(&self, height: Option<u64>) -> Rerr {
        self.store.retain_history(height)
    }

    pub fn history_counts(&self) -> (usize, usize, usize) {
        self.store.history_counts()
    }

    pub fn open_with_history(
        mut cfg: server::http::ServerConfig,
        author: Address,
        history_blocks: u64,
    ) -> Ret<Self> {
        if !cfg.listen_ip.is_loopback() {
            return Err(sys::err("the test API must listen on loopback"));
        }
        let store = MemStorage::for_simulation(Some(receipts()), history_blocks);
        let network = Testnet {
            unseeded_author: None,
        };
        let node = open_with_store(author, network, store.clone())?;
        let routes = test_routes(author, cfg.max_size, node)?;
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
            .map_err(|e| sys::errf!("runtime: {e}"))?;
        let http = http_axum::Axum::new(runtime.handle().clone());
        let app = app::App::new(runtime_tokio::owned(runtime)).with_http(Arc::new(http));
        if cfg.listen_port == 0 {
            cfg.listen_port = std::net::TcpListener::bind((cfg.listen_ip, 0))
                .and_then(|s| s.local_addr())
                .map_err(|e| sys::errf!("choose loopback port: {e}"))?
                .port();
        }
        let http = app.http()?;
        let service = app.start_service("test API", |stop| {
            http.serve(routes, cfg, cfg.max_size, stop.into())
        })?;
        Ok(Self {
            store,
            api_base: format!("http://{}:{}/", cfg.listen_ip, cfg.listen_port),
            app,
            service,
        })
    }

    pub fn wait(self) -> Rerr {
        self.app.runtime().block_on(self.service.join())
    }
}

#[cfg(test)]
mod history_tests {
    use super::*;
    use engine::storage::Storage;

    #[test]
    fn history_window_expires_bodies_indexes_and_receipts_together() {
        let author = Address::from_readable(
            "1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9",
            mainnet::params::address_policy().context(),
        )
        .unwrap();
        for window in [0, 1, 8] {
            let store = MemStorage::for_simulation(Some(receipts()), window);
            let network = Testnet {
                unseeded_author: None,
            };
            let (node, txs) = open_with_store(author, network, store.clone()).unwrap();
            let hash_at = |h| {
                engine::stable_hash_at(
                    store.as_ref(),
                    store.durable_snapshot().as_ref(),
                    Default::default(),
                    h,
                )
                .map(|hash| hash.unwrap())
            };
            store.retain_history(Some(1)).unwrap();
            assert!(store.retain_history(Some(2)).is_err());
            for _ in 1..=12 {
                mine(&node, &txs, author).unwrap();
            }
            let first = hash_at(1).unwrap();
            let count = if window == 0 { 12 } else { window as usize + 1 };
            assert_eq!(store.history_counts(), (count, count, count));
            assert!(store.read_body(&first).unwrap().is_some());
            assert!(store.load_receipts(1, &first).unwrap().is_some());
            store.retain_history(Some(12)).unwrap();
            if window != 0 {
                assert!(hash_at(1).unwrap_err().is("simulation_history_pruned"));
                assert!(!store.contains_body(&first).unwrap());
                assert!(store.load_receipts(1, &first).unwrap().is_none());
                assert!(store.retain_history(Some(1)).is_err());
            }
            for _ in 13..=22 {
                mine(&node, &txs, author).unwrap();
            }
            let pinned = hash_at(12).unwrap();
            assert!(store.load_receipts(12, &pinned).unwrap().is_some());
            store.retain_history(None).unwrap();
            let keep = if window == 0 { 22 } else { window };
            let count = keep as usize;
            assert_eq!(store.history_counts(), (count, count, count));
            for h in 23 - keep..=22 {
                let hash = hash_at(h).unwrap();
                assert!(store.read_body(&hash).unwrap().is_some());
                assert!(store.load_receipts(h, &hash).unwrap().is_some());
            }
            if window != 0 {
                assert!(hash_at(22 - keep).is_err());
                assert!(!store.contains_body(&pinned).unwrap());
                assert!(store.load_receipts(12, &pinned).unwrap().is_none());
            }
        }
    }
}
