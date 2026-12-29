use super::*;

/// Chain id of the test second chain.
pub const LEAF_CHAIN_ID: u32 = 0xA12;

fn leaf_mint_params() -> MintParams {
    MintParams {
        max_block_txs: 8,
        max_block_size: 64 * 1024,
        max_tx_size: 16 * 1024,
        each_block_target_time: 10,
        difficulty_adjust_blocks: 100,
        difficulty_group_blocks: 10,
    }
}

fn leaf_genesis_block(
    policy: &chain_policy::ChainPolicy,
) -> Ret<BlockRef<Action, DefaultPreludeTx>> {
    // The genesis is the leaf-assembled block at height 0: prelude only.
    let tx: TxRef<Action, DefaultPreludeTx> = TxRef::from_transaction(
        Transaction::Prelude(DefaultPreludeTx::new(
            leaf_miner_address(),
            Amount::mei(1),
            Fixed16::DEFAULT,
            Hash::DEFAULT,
        )),
        policy.context(),
    )
    .unwrap();
    let mut header = BlockHeader::default();
    header.height = 0;
    header.timestamp = Timestamp::from(0);
    header.tx_count = 1;
    header.mrkl_root = calculate_mrklroot(&[tx.hash()]);
    let block = Block {
        header,
        txs: vec![tx],
    };
    Ok(BlockRef::from_block(block, sys_block_hasher, policy.context()).unwrap())
}

fn leaf_genesis_state_rows() -> Ret<Vec<(Vec<u8>, Vec<u8>)>> {
    let mut rows = Vec::new();
    for (acc, zhu) in leaf_funded_accounts() {
        // Genesis funding rides the composite corestate record
        // (`0x0B ‖ address`, field::Balance value) — the layout the
        // consensus transfer legs move.
        let row = field::Balance {
            hacash: Amount::zhu(zhu),
            ..Default::default()
        };
        rows.push((base::corestate::numeric_state_key(0x0b, &acc), row.encode()));
    }
    Ok(rows)
}

/// Second-chain instances can share executable types and supply independent values.
pub struct LeafEngineConfig {
    pub address_policy: chain_policy::ChainPolicy,
    pub chain_id: u32,
    pub require_chain_id: bool,
    pub require_chain_id_from: Option<u64>,
    pub mint: MintParams,
}

impl LeafEngineConfig {
    pub fn new() -> Self {
        Self {
            address_policy: chain_policy::ChainPolicy::from_bits(
                1,
                chain_policy::Signer::Version(0),
            )
            .unwrap(),
            chain_id: LEAF_CHAIN_ID,
            require_chain_id: false,
            require_chain_id_from: None,
            mint: leaf_mint_params(),
        }
    }
}

pub struct TestHasher;

impl engine::BlockHasher for TestHasher {
    const HASH: base::BlockHashFn = sys_block_hasher;
}

impl base::ProtocolTypes for LeafEngineConfig {
    type Action = Action;
    type Prelude = DefaultPreludeTx;
}

impl EngineConfig for LeafEngineConfig {
    fn address_policy(&self) -> chain_policy::ChainPolicy {
        self.address_policy.clone()
    }
    type Hasher = TestHasher;

    fn params(&self) -> Ret<ParamTable> {
        let mut table = ParamTable::new();
        table.put(ProtocolParams::default())?;
        Ok(table)
    }

    fn chain_id(&self) -> u32 {
        self.chain_id
    }

    fn mint_params(&self) -> MintParams {
        self.mint
    }

    fn flags_at(&self, _height: u64) -> UpgradeFlags {
        UpgradeFlags(0)
    }

    fn protocol_rules_at(&self, height: u64) -> ProtocolRules {
        ProtocolRules {
            require_chain_id: self.require_chain_id
                || self
                    .require_chain_id_from
                    .is_some_and(|from| height >= from),
            ..ProtocolRules::default()
        }
    }

    fn genesis(&self) -> Ret<BlockRef<Action, DefaultPreludeTx>> {
        leaf_genesis_block(&self.address_policy)
    }

    fn genesis_state_rows(&self) -> Ret<Vec<(Vec<u8>, Vec<u8>)>> {
        leaf_genesis_state_rows()
    }
}

impl engine::ExecutionConfig for LeafEngineConfig {
    type Shared = ();
    type TxExt = ();
    fn bind_execution(&self, _: &ParamTable, _: &chain_policy::ChainPolicy) -> Ret<()> {
        Ok(())
    }
    fn new_extension(_: &()) {}
}

// --- accounts ----------------------------------------------------------------

pub fn leaf_account(n: u8) -> Account {
    Account::create_by_secret_key_value([n; 32]).expect("deterministic account")
}

pub fn leaf_miner_address() -> Address {
    Address::from(*leaf_account(200).address())
}

/// Funded accounts at genesis: `(address, zhu)`.
pub fn leaf_funded_accounts() -> Vec<(Address, u64)> {
    vec![
        (Address::from(*leaf_account(1).address()), 10_000_000),
        (Address::from(*leaf_account(2).address()), 5_000_000),
    ]
}

pub struct LeafChain;

impl ChainConfig for LeafChain {
    type Engine = LeafEngineConfig;
    type Validator = Arc<TestRules>;
    type Admission = TestHooks;
    type Choice = LongestHeightForkChoice;
}

pub fn configured_chain(
    engine: &Arc<engine::Engine<LeafEngineConfig>>,
    rules: Arc<TestRules>,
    hooks: TestHooks,
) -> Chain<LeafChain> {
    Chain::new(Arc::clone(engine), rules, hooks, LongestHeightForkChoice)
}

/// The typed genesis of kit `K` under the sealed hasher.
pub fn genesis_ref() -> Ret<BlockRef<Action, DefaultPreludeTx>> {
    leaf_genesis_block(&LeafEngineConfig::new().address_policy)
}
