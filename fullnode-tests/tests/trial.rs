use std::assert_matches;
use std::cell::Cell;
use std::sync::Arc;

use base::action::{ActOut, ActScope, ActionConf, ActionDispatch, ActionWire};
use base::consensus::MintParams;
use base::params::ParamTable;
use base::registry::sys_block_hasher;
use base::types::{
    BlockBuilder, BlockHeader, BlockRef, Transaction, TxBuilder, TxRef, TX_TYPE_1, TX_TYPE_2,
    TX_TYPE_3,
};
use base::upgrade::UpgradeFlags;
use engine::cap::{TrustCred, TrustedLinearSource};
use engine::memstore::MemStorage;
use engine::receipts::{EventData, ExecuteProduct, Features, ReceiptConfig, TxReceipt, GAS, LOG};
use engine::{BlockHasher, Engine, EngineConfig, ExecutionConfig, TrialOutcome};
use field::{AddrOrList, Address, Amount, Balance, Decode, Encode, Hash, Reader, Uint1, Uint2};
use hvm::budget::{
    consume_block_contract_storage_discount, read_block_contract_storage_snapshot,
    ContractStorageBudget, ContractStorageFeeConfig, BLOCK_BUDGET_START_KEY, BLOCK_BUDGET_USED_KEY,
    KEY_CONTRACT_STORAGE_BUDGET,
};
use protocol::params::ProtocolParams;
use protocol::prelude::DefaultPreludeTx;
use sys::Account;
use sys::Ret;

const AUTHOR: Address = Address::from([
    0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
]);

type TestBlock = BlockRef<Probe, DefaultPreludeTx>;
type TestTx = TxRef<Probe, DefaultPreludeTx>;

const CHECK_SIGNERS: u8 = 7;
const CHECK_GAS_LIMIT: u8 = 8;
thread_local! {
    static ACTION_ENCODES: Cell<usize> = const { Cell::new(0) };
}

#[derive(Clone)]
struct Probe {
    id: Uint1,
    charge: Uint1,
}

impl Encode for Probe {
    fn size(&self) -> usize {
        4
    }

    fn encode_to(&self, out: &mut Vec<u8>) {
        ACTION_ENCODES.set(ACTION_ENCODES.get() + 1);
        Uint2::from(Self::KIND).encode_to(out);
        self.id.encode_to(out);
        self.charge.encode_to(out);
    }
}

impl<C: Copy> Decode<C> for Probe {
    fn validate(&self, _ctx: C) -> sys::Ret<()> {
        Ok(())
    }
    fn decode(body: &[u8], _ctx: C) -> Ret<(Self, usize)> {
        let mut reader = Reader::new(body, ());
        if reader.read::<Uint2>()?.uint() != Self::KIND {
            return Err(sys::errf!("unexpected trial probe kind"));
        }
        let id = reader.read()?;
        let charge = reader.read()?;
        Ok((Self { id, charge }, reader.used()))
    }
}

impl ActionWire for Probe {
    const NAME: &'static str = "trial_probe";
}

impl ActionConf for Probe {
    const KIND: u16 = 0x0a01;
    const SCOPE: ActScope = ActScope::TOP;
    const MIN_TX_TYPE: u8 = TX_TYPE_1;
}

impl ActionDispatch for Probe {
    type TxExt = hvm::HvmTx;
    fn dispatch(&self, session: &mut base::ExecSession<'_, Self::TxExt>) -> Ret<ActOut> {
        let (ctx, mut gas, _) = session.split();
        let id = self.id.uint();
        assert_eq!(ctx.env().block_author, Some(AUTHOR));
        if id == CHECK_SIGNERS {
            for address in ctx.env().tx.addrs.clone() {
                ctx.check_sign_data(&address)?;
            }
        }
        let height = ctx.env().height;
        let snapshot = read_block_contract_storage_snapshot(ctx.layer(), &budget(), height)?
            .expect("trial and block both initialize the discount budget");
        consume_block_contract_storage_discount(
            ctx.layer(),
            &snapshot,
            self.charge.uint() as usize,
        )?;
        if id == 3 {
            assert_eq!(ctx.layer().get(&[0xf0, 1])?, Some(vec![1]));
            assert_eq!(ctx.layer().get(&[0xf0, 2])?, None);
        }
        ctx.layer().set(&[0xf0, id], vec![1]);
        ctx.emit_log("trial", &[id]);
        if id == CHECK_GAS_LIMIT {
            gas.charge(21)?;
        }
        match id {
            2 => Err(sys::Error::revert(
                "reject after writing state and spending quota",
            )),
            4 => Err(sys::errc(
                sys::codes::STORAGE_READ_FAILED,
                "simulated storage failure",
            )),
            6 => {
                ctx.layer().del(BLOCK_BUDGET_USED_KEY);
                Ok(ActOut::none())
            }
            _ => Ok(ActOut::none()),
        }
    }
}

fn budget() -> ContractStorageFeeConfig {
    ContractStorageFeeConfig {
        rule_version: hvm::budget::CONTRACT_STORAGE_RULE_V1,
        target_capacity_blocks: 10,
        curve_steps: 1000,
        period_floor: 10,
        max_block_discount_bytes: 10,
        store_perm_periods_max: 10_000,
        supplement_schedule: vec![(0, 10)],
    }
}

struct TestEngineConfig {
    account: Address,
    protocol: ProtocolParams,
    mint: MintParams,
    storage_fee: Option<ContractStorageFeeConfig>,
}

impl TestEngineConfig {
    fn new(account: Address) -> Self {
        Self {
            account,
            protocol: ProtocolParams {
                max_tx_size: 0,
                ..ProtocolParams::default()
            },
            mint: MintParams::default(),
            storage_fee: Some(budget()),
        }
    }
}

struct TestHasher;
impl BlockHasher for TestHasher {
    const HASH: base::BlockHashFn = sys_block_hasher;
}

impl base::ProtocolTypes for TestEngineConfig {
    type Action = Probe;
    type Prelude = DefaultPreludeTx;
}

impl EngineConfig for TestEngineConfig {
    fn address_policy(&self) -> chain_policy::ChainPolicy {
        mainnet::params::address_policy()
    }
    type Hasher = TestHasher;

    fn params(&self) -> Ret<ParamTable> {
        let mut params = ParamTable::new();
        params.put(self.protocol.clone())?;
        if let Some(fee) = &self.storage_fee {
            params.put(fee.clone())?;
        }
        hvm::validate_params(&params)?;
        Ok(params)
    }

    fn chain_id(&self) -> u32 {
        2026
    }

    fn mint_params(&self) -> MintParams {
        self.mint
    }

    fn flags_at(&self, _: u64) -> UpgradeFlags {
        UpgradeFlags(0)
    }

    fn genesis(&self) -> Ret<TestBlock> {
        Ok(block(0, Hash::default(), []))
    }

    fn genesis_state_rows(&self) -> Ret<Vec<(Vec<u8>, Vec<u8>)>> {
        let balance = Balance {
            hacash: Amount::mei(1000),
            ..Balance::default()
        };
        Ok(vec![(
            base::corestate::balance_key(&self.account).to_vec(),
            balance.encode(),
        )])
    }
}

impl ExecutionConfig for TestEngineConfig {
    type Shared = Arc<hvm::HvmConfig>;
    type TxExt = hvm::HvmTx;
    fn bind_execution(
        &self,
        params: &ParamTable,
        policy: &chain_policy::ChainPolicy,
    ) -> Ret<Self::Shared> {
        mainnet::Mainnet.bind_execution(params, policy)
    }
    fn new_extension(shared: &Self::Shared) -> Self::TxExt {
        mainnet::Mainnet::new_extension(shared)
    }
    fn begin_block(
        shared: &Self::Shared,
        layer: &mut dyn base::state::StateLayer,
        height: u64,
    ) -> sys::Rerr {
        mainnet::Mainnet::begin_block(shared, layer, height)
    }
    fn end_block(
        shared: &Self::Shared,
        layer: &mut dyn base::state::StateLayer,
        height: u64,
        fast: bool,
    ) -> sys::Rerr {
        mainnet::Mainnet::end_block(shared, layer, height, fast)
    }
}

fn block(height: u64, prev_hash: Hash, txs: impl IntoIterator<Item = TestTx>) -> TestBlock {
    let mut builder = BlockBuilder::new(BlockHeader {
        height,
        prev_hash,
        ..BlockHeader::default()
    });
    builder
        .push_transaction(
            TxRef::from_transaction(
                Transaction::Prelude(DefaultPreludeTx {
                    address: AUTHOR,
                    reward: Amount::mei(1),
                    ..DefaultPreludeTx::default()
                }),
                mainnet::params::address_policy().context(),
            )
            .unwrap(),
        )
        .unwrap();
    for tx in txs {
        builder.push_transaction(tx).unwrap();
    }
    builder.update_mrklroot();
    builder
        .finalize(
            sys_block_hasher,
            mainnet::params::address_policy().context(),
        )
        .unwrap()
}

fn signed_tx(account: &Account, id: u8, charge: u8, time: u64, sign: bool) -> TestTx {
    signed_tx_with_fee(account, id, charge, time, sign, Amount::mei(1), 0)
}

fn signed_tx_with_fee(
    account: &Account,
    id: u8,
    charge: u8,
    time: u64,
    sign: bool,
    fee: Amount,
    gas_max: u8,
) -> TestTx {
    let mut builder = TxBuilder::standard_by(
        if gas_max == 0 { TX_TYPE_2 } else { TX_TYPE_3 },
        Address::from(*account.address()),
        fee,
        time,
    )
    .unwrap();
    builder.set_gas_max(gas_max).unwrap();
    builder
        .push_action(Probe {
            id: Uint1::from(id),
            charge: Uint1::from(charge),
        })
        .unwrap();
    if sign {
        builder
            .fill_sign_account(account, &mainnet::params::address_policy())
            .unwrap();
    }
    builder
        .finalize(mainnet::params::address_policy().context())
        .unwrap()
}

fn receipt_storage() -> Arc<dyn engine::storage::Storage> {
    MemStorage::with_receipts(Some(ReceiptConfig {
        open_height: 1,
        keep_blocks: 0,
        features: Features::from_groups([GAS, LOG]),
    }))
}

fn block_receipts<'a>(product: &'a ExecuteProduct, block: &TestBlock) -> &'a [TxReceipt] {
    let receipts = product.step.receipts().expect("block receipts enabled");
    assert_eq!(receipts.block_hash, block.hash());
    assert_eq!(receipts.transactions.len(), block.block().txs.len());
    &receipts.transactions
}

mod trial {
    mod budget;
    mod execution;
    mod limits;
}
