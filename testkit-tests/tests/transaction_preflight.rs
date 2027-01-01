//! Transaction trial/preflight behavior on the next engine.
//!
//! The former file drove fullnode::app::standard_registry and its TEX
//! settlement sandbox. That app/preflight entry point and its old action types
//! are gone. These checks preserve the wire verification, execution, rollback
//! and read-only trial guarantees that are present in kit/engine.

use std::sync::Arc;

use base::action::{ActOut, ActScope, ActionConf, ActionExec, ActionWire};
use base::consensus::MintParams;
use base::params::ParamTable;
use base::registry::sys_block_hasher;
use base::types::{BlockBuilder, BlockHeader, BlockRef, TX_TYPE_2, Transaction, TxBuilder, TxRef};
use base::upgrade::UpgradeFlags;
use engine::memstore::MemStorage;
use engine::{BlockHasher, Engine, EngineConfig, ExecutionConfig, TrialOutcome};
use field::{Address, Amount, Balance, Decode, Encode, Hash, Reader, Uint1, Uint2};
use protocol::params::ProtocolParams;
use protocol::prelude::DefaultPreludeTx;
use sys::{Account, Ret};

const AUTHOR: Address = Address::from([
    0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
]);
const WRITE_KEY: &[u8] = b"preflight.write";
const REVERT_ID: u8 = 2;

type TestBlock = BlockRef<Probe, DefaultPreludeTx>;
type TestTx = TxRef<Probe, DefaultPreludeTx>;

#[derive(Clone)]
struct Probe {
    id: Uint1,
}

impl Encode for Probe {
    fn size(&self) -> usize {
        3
    }

    fn encode_to(&self, out: &mut Vec<u8>) {
        Uint2::from(Self::KIND).encode_to(out);
        self.id.encode_to(out);
    }
}

impl<C: Copy> Decode<C> for Probe {
    fn validate(&self, _ctx: C) -> sys::Ret<()> {
        Ok(())
    }
    fn decode(body: &[u8], ctx: C) -> Ret<(Self, usize)> {
        let mut reader = Reader::new(body, ctx);
        if reader.read::<Uint2>()?.uint() != Self::KIND {
            return Err(sys::errf!("unexpected preflight probe kind"));
        }
        let id = reader.read()?;
        Ok((Self { id }, reader.used()))
    }
}

impl ActionWire for Probe {
    const NAME: &'static str = "preflight_probe";
}

impl ActionConf for Probe {
    const KIND: u16 = 0x0a02;
    const SCOPE: ActScope = ActScope::TOP;
    const MIN_TX_TYPE: u8 = TX_TYPE_2;
}

impl ActionExec for Probe {
    fn execute(&self, ctx: &mut dyn base::ledger::Ledger) -> Ret<ActOut> {
        let id = self.id.uint();
        ctx.layer().set(WRITE_KEY, vec![id]);
        if id == REVERT_ID {
            return Err(sys::Error::revert("preflight probe reverted after write"));
        }
        Ok(ActOut::none())
    }
}

struct TestHasher;

impl BlockHasher for TestHasher {
    const HASH: base::BlockHashFn = sys_block_hasher;
}

impl base::ProtocolTypes for TestConfig {
    type Action = Probe;
    type Prelude = DefaultPreludeTx;
}

impl EngineConfig for TestConfig {
    fn address_policy(&self) -> chain_policy::ChainPolicy {
        test_address_policy()
    }
    type Hasher = TestHasher;

    fn params(&self) -> Ret<ParamTable> {
        let mut params = ParamTable::new();
        params.put(ProtocolParams::default())?;
        Ok(params)
    }

    fn chain_id(&self) -> u32 {
        2026
    }

    fn mint_params(&self) -> MintParams {
        MintParams {
            max_tx_size: 16 * 1024,
            ..MintParams::default()
        }
    }

    fn flags_at(&self, _height: u64) -> UpgradeFlags {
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
            base::corestate::balance_key(&self.funded).to_vec(),
            balance.encode(),
        )])
    }
}

impl base::ActionDispatch for Probe {
    type TxExt = ();
    fn dispatch(&self, session: &mut base::ExecSession<'_, ()>) -> Ret<ActOut> {
        self.execute(session.ledger_mut())
    }
}

impl ExecutionConfig for TestConfig {
    type Shared = ();
    type TxExt = ();
    fn bind_execution(&self, _: &ParamTable, _: &chain_policy::ChainPolicy) -> Ret<()> {
        Ok(())
    }
    fn new_extension(_: &()) {}
}

struct TestConfig {
    funded: Address,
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
                test_address_policy().context(),
            )
            .unwrap(),
        )
        .unwrap();
    for tx in txs {
        builder.push_transaction(tx).unwrap();
    }
    builder.update_mrklroot();
    builder
        .finalize(sys_block_hasher, test_address_policy().context())
        .unwrap()
}

fn signed_probe(account: &Account, id: u8, signed: bool) -> TestTx {
    let main = Address::from(*account.address());
    let signer = signed.then_some(account);
    probe_tx(main, id, signer)
}

fn probe_tx(main: Address, id: u8, signer: Option<&Account>) -> TestTx {
    let mut builder = TxBuilder::standard_by(TX_TYPE_2, main, Amount::mei(1), 10).unwrap();
    builder
        .push_action(Probe {
            id: Uint1::from(id),
        })
        .unwrap();
    if let Some(signer) = signer {
        builder
            .fill_sign_account(signer, &test_address_policy())
            .unwrap();
    }
    builder.finalize(test_address_policy().context()).unwrap()
}

fn open_engine(account: &Account) -> Arc<Engine<TestConfig>> {
    Engine::open(
        TestConfig {
            funded: Address::from(*account.address()),
        },
        MemStorage::new(),
    )
    .unwrap()
}

#[test]
fn signed_preflight_executes_trial_but_does_not_commit_state() {
    let account = Account::create_by_password("preflight success account").unwrap();
    let engine = open_engine(&account);
    let parent = engine.durable_snapshot();
    let tx = signed_probe(&account, 1, true);

    let mut trial = engine
        .begin_trial(Arc::clone(&parent), Some(AUTHOR), 10)
        .unwrap();
    assert!(matches!(
        trial.try_tx(&tx).unwrap(),
        TrialOutcome::Applied(_)
    ));
    drop(trial);

    assert_eq!(parent.get(WRITE_KEY).unwrap(), None);
    assert_eq!(engine.durable_snapshot().id(), parent.id());
}

#[test]
fn signature_failure_and_execution_revert_leave_parent_state_unchanged() {
    let account = Account::create_by_password("preflight rejection account").unwrap();
    let wrong_signer = Account::create_by_password("preflight wrong signer").unwrap();
    let engine = open_engine(&account);
    let parent = engine.durable_snapshot();

    let invalid = probe_tx(Address::from(*account.address()), 1, Some(&wrong_signer));
    let reverted = signed_probe(&account, REVERT_ID, true);
    let mut trial = engine
        .begin_trial(Arc::clone(&parent), Some(AUTHOR), 10)
        .unwrap();
    assert!(matches!(
        trial.try_tx(&invalid).unwrap(),
        TrialOutcome::Rejected(error) if error.msg.contains("signature")
    ));
    assert!(matches!(
        trial.try_tx(&reverted).unwrap(),
        TrialOutcome::Rejected(error) if error.is_fault() && error.msg == "preflight probe reverted after write"
    ));
    drop(trial);

    assert_eq!(parent.get(WRITE_KEY).unwrap(), None);
    assert_eq!(engine.durable_snapshot().id(), parent.id());
}

#[test]
fn unsealed_transaction_is_rejected_without_trial_state_changes() {
    let account = Account::create_by_password("preflight unsigned account").unwrap();
    let engine = open_engine(&account);
    let parent = engine.durable_snapshot();
    let unsigned = signed_probe(&account, 3, false);
    let mut trial = engine
        .begin_trial(Arc::clone(&parent), Some(AUTHOR), 10)
        .unwrap();
    assert!(matches!(
        trial.try_tx(&unsigned).unwrap(),
        TrialOutcome::Rejected(error) if error.msg.contains("signature")
    ));
    drop(trial);
    assert_eq!(parent.get(WRITE_KEY).unwrap(), None);
}

fn test_address_policy() -> chain_policy::ChainPolicy {
    hvm_address::VmPolicy::bind_versions(
        chain_policy::ChainPolicy::from_bits(35, chain_policy::Signer::ReservedLow32(0)).unwrap(),
        1,
        5,
    )
    .unwrap()
}
