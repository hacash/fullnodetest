use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use base::{
    BlkPkg, Block, BlockAdmissionDecision, BlockBuild, BlockHistory, BlockProducer, BlockRef,
    ChainView, Consensus, ConsensusNodeHooks, DeferredBatch, DeferredBatchResult, DeferredId,
    Engine, ExecutionServices, ForkChoice, ForkChoiceKey, Peer, PkgOrigin, PkgSource,
    PowBlockBuild, PowBlockExt, StateChunkRef, StateLayer, StateRead, Transaction,
    TransactionBuild, TransactionSign, TxPkg, TxPolicy, TxPool, TxPoolGroupSpec,
};
use field::{Encode, Hash};
use protocol::block_std::{StdBlock, calculate_mrkl_prelude_modify, calculate_mrkl_prelude_update};
use sys::{Rerr, Ret, Waiter};

use mint::difficulty::u32_to_hash;
use mint::minter::MinerPendingWork;
use mint::tx_coinbase::CoinbaseTx;

include!("./genesis.rs");
include!("./hacds_fixture.rs");
include!("./initialize.rs");
include!("./params.rs");
include!("./pending.rs");

pub struct TestnetConsensus {
    inner: mint::HacashConsensus,

    miner_pending: Mutex<VecDeque<PendingBlock>>,
    miner_packing: Mutex<()>,
}

impl TestnetConsensus {
    pub fn create(
        services: &dyn ExecutionServices,
        mint_conf: mint::MintConf,
        miner_conf: mint::MinerConf,
    ) -> Ret<Self> {
        Ok(Self {
            inner: mint::HacashConsensus::with_config_and_genesis(
                services,
                mint_conf,
                miner_conf,
                create_genesis_block(),
            )?,
            miner_pending: Mutex::new(VecDeque::new()),
            miner_packing: Mutex::new(()),
        })
    }
}

impl Consensus for TestnetConsensus {
    fn name(&self) -> &str {
        "hacd-testnet"
    }
    fn chain_id(&self) -> base::ChainId {
        self.inner.chain_id()
    }
    fn mint_params(&self) -> base::MintParams {
        self.inner.mint_params()
    }
    fn genesis_block(&self) -> BlockRef {
        self.inner.genesis_block()
    }
    fn initialize(&self, layer: &mut dyn StateLayer) -> Rerr {
        self.inner.initialize(layer)?;
        do_initialize(layer)
    }
    fn validate_genesis_state(&self, state: &dyn StateRead, root_height: u64) -> Rerr {
        self.inner.validate_genesis_state(state, root_height)
    }
    fn genesis_state_needs_rebuild(&self, state: &dyn StateRead, root_height: u64) -> Ret<bool> {
        self.inner.genesis_state_needs_rebuild(state, root_height)
    }
    fn chain_flags(&self, height: u64) -> u64 {
        self.inner.chain_flags(height)
    }
    fn check_block_admission(
        &self,
        pkg: &base::BlkPkg,
        view: &dyn ChainView,
        fast_sync: bool,
    ) -> Ret<BlockAdmissionDecision> {
        self.inner.check_block_admission(pkg, view, fast_sync)
    }
    fn check_block_data(&self, data: &[u8], view: &dyn ChainView) -> Rerr {
        self.inner.check_block_data(data, view)
    }
    fn check_block_arrive_data(&self, data: &[u8], view: &dyn ChainView) -> Rerr {
        self.inner.check_block_arrive_data(data, view)
    }
    fn check_block_arrive(
        &self,
        pkg: &base::BlkPkg,
        view: &dyn ChainView,
        fast_sync: bool,
    ) -> Rerr {
        self.inner.check_block_arrive(pkg, view, fast_sync)
    }
    fn check_block_before_execute(
        &self,
        pkg: &base::BlkPkg,
        parent: &dyn Block,
        history: &dyn BlockHistory,
        fast_sync: bool,
    ) -> Rerr {
        self.inner
            .check_block_before_execute(pkg, parent, history, fast_sync)
    }
    fn check_block_after_execute(
        &self,
        pkg: &base::BlkPkg,
        new_state: &StateChunkRef,
        parent_state: &dyn StateRead,
        view: &dyn ChainView,
        fast_sync: bool,
    ) -> Rerr {
        self.inner
            .check_block_after_execute(pkg, new_state, parent_state, view, fast_sync)
    }
    fn on_block_accepted(&self, pkg: &base::BlkPkg, view: &dyn ChainView) -> Rerr {
        self.inner.on_block_accepted(pkg, view)
    }
    fn on_stable_block(&self, block: &dyn Block, view: &dyn ChainView) -> Rerr {
        self.inner.on_stable_block(block, view)
    }
}

impl ForkChoice for TestnetConsensus {
    fn fork_choice_key(
        &self,
        block: &base::BlkPkg,
        parent_key: &ForkChoiceKey,
        history: &dyn BlockHistory,
    ) -> Ret<ForkChoiceKey> {
        self.inner.fork_choice_key(block, parent_key, history)
    }
}

impl TxPolicy for TestnetConsensus {
    fn check_tx(&self, view: &dyn ChainView, tx: &TxPkg) -> Rerr {
        self.inner.check_tx(view, tx)
    }
    fn failed_revalidation_can_remove(&self, tx: &dyn Transaction) -> bool {
        self.inner.failed_revalidation_can_remove(tx)
    }
    fn tx_pool_groups(&self) -> Vec<TxPoolGroupSpec> {
        self.inner.tx_pool_groups()
    }
    fn tx_pool_group(&self, tx: &TxPkg) -> base::TxGroupId {
        self.inner.tx_pool_group(tx)
    }
    fn on_txs_confirmed(
        &self,
        view: &dyn ChainView,
        txpool: &dyn TxPool,
        txs: Vec<field::Hash>,
        height: u64,
    ) {
        self.inner.on_txs_confirmed(view, txpool, txs, height)
    }
}

impl BlockProducer for TestnetConsensus {
    fn external_exec_author(&self) -> field::Address {
        self.inner.external_exec_author()
    }
    fn build_next_block(&self, engine: &dyn Engine, txpool: &dyn TxPool) -> Ret<Option<BlockRef>> {
        self.inner.build_next_block(engine, txpool)
    }
}

impl ConsensusNodeHooks for TestnetConsensus {
    fn on_p2p_connect(
        &self,
        peer: Arc<dyn Peer>,
        engine: Arc<dyn Engine>,
        txpool: Arc<dyn TxPool>,
    ) -> Rerr {
        self.inner.on_p2p_connect(peer, engine, txpool)
    }
    fn poll_one_deferred_batch(&self, view: &dyn ChainView) -> Ret<Option<DeferredBatch>> {
        self.inner.poll_one_deferred_batch(view)
    }
    fn on_deferred_batch_result(&self, id: DeferredId, result: DeferredBatchResult) {
        self.inner.on_deferred_batch_result(id, result)
    }
    fn start(&self, waiter: Waiter) -> Rerr {
        self.inner.start(waiter)
    }
    fn exit(&self) {
        self.inner.exit()
    }
}

impl mint::ConsensusApi for TestnetConsensus {
    fn mint_params(&self) -> base::MintParams {
        base::Consensus::mint_params(&self.inner)
    }
    fn tx_pool_groups(&self) -> Vec<TxPoolGroupSpec> {
        base::TxPolicy::tx_pool_groups(&self.inner)
    }
    fn pending_replay_count(&self) -> usize {
        self.inner.pending_replay_count()
    }
    fn miner_enabled(&self) -> bool {
        self.inner.miner_enabled()
    }
    fn diamond_miner_enabled(&self) -> bool {
        self.inner.diamond_miner_enabled()
    }
    fn diamond_miner_bid_address(&self) -> field::Address {
        self.inner.diamond_miner_bid_address()
    }
    fn diamond_miner_reward_address(&self) -> field::Address {
        self.inner.diamond_miner_reward_address()
    }
    fn miner_notice_count(&self) -> u64 {
        self.inner.miner_notice_count()
    }
    fn begin_miner_notice(&self) -> mint::minter::MinerNoticeGuard {
        self.inner.begin_miner_notice()
    }
    fn miner_pending_work(
        &self,
        engine: &dyn Engine,
        txpool: &dyn TxPool,
    ) -> Ret<mint::minter::MinerPendingWork> {
        self.pending_work(engine, txpool)
    }
    fn miner_success_block(
        &self,
        reg: &dyn base::BinaryCodecs,
        height: u64,
        block_nonce: u32,
        coinbase_nonce: field::Hash,
    ) -> Ret<base::BlkPkg> {
        self.success_block(reg, height, block_nonce, coinbase_nonce)
    }
    fn miner_mark_block_submitted(&self, height: u64) {
        self.mark_block_submitted(height)
    }
    fn diamond_miner_success_tx(
        &self,
        reg: &dyn base::BinaryCodecs,
        view: &dyn ChainView,
        txpool: &dyn TxPool,
        node: &dyn base::Node,
        action_body: Vec<u8>,
    ) -> Ret<TxPkg> {
        self.inner
            .diamond_miner_success_tx(reg, view, txpool, node, action_body)
    }
}
