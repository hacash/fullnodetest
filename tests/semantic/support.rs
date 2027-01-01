//! Shared strict execution fixture. Detached parent snapshots select rules,
//! never skip any part of the block under test. No trusted import or live tip.
#![allow(dead_code)]
#[path = "layouts.rs"]
pub(crate) mod layouts;
#[path = "publication.rs"]
pub(crate) mod publication;
thread_local! {static SMALL:std::cell::Cell<bool>=const {std::cell::Cell::new(false)};}
fn compact_binary() -> bool {
    SMALL.get() || matches!(env!("CARGO_CRATE_NAME"), "semantic_sweeps" | "semantic_sat")
}
use base::{
    corestate::{CoreStateRead, balance_key},
    types::{BlockBuilder, BlockHeader, Transaction, TxBuilder, TxRef},
};
use engine::{
    BlockHasher, Engine,
    memstore::MemStorage,
    receipts::{DEFAULT_FEATURES, ExecuteProduct, FEE, Features, GAS_FEE, REWARD, ReceiptConfig},
    state::{ParentBind, StateSnapshot},
};
use field::{AddrOrList, Address, Amount, BytesW2, Encode, Hash, Uint1};
use mainnet::{CoinbaseTx, Mainnet};
use serde_json::{Value, json};
use std::{
    cell::RefCell,
    io::Write,
    path::PathBuf,
    sync::{Arc, Mutex, OnceLock},
};
use sys::Account;
use vmwire::{
    contract::ContractMainCall,
    rt::{CodeConf, CodeType},
};
pub type Snap = Arc<dyn StateSnapshot>;
pub type Act = mainnet::MainnetAction;
pub type Tx = mainnet::TxRef;
pub const NOW: u64 = 1_700_000_000;
pub fn account(label: &str) -> Account {
    Account::create_by_password(label).unwrap()
}
pub fn addr(a: &Account) -> Address {
    Address::from(*a.address())
}
pub fn zhu(n: u64) -> Amount {
    Amount::zhu(n)
}
pub fn reader(p: &Snap) -> engine::overlay::SnapshotReader {
    engine::overlay::SnapshotReader::new(p.clone(), mainnet::params::address_policy().context())
}
pub fn zbal(p: &Snap, a: Address) -> u64 {
    CoreStateRead::wrap(&reader(p))
        .balance_hac(&a)
        .unwrap()
        .to_zhu_u64_exact()
        .unwrap()
}
pub fn set(p: &Snap, key: &[u8], value: Vec<u8>) -> Snap {
    let mut fork = p.fork();
    fork.set(key, value);
    fork.freeze().unwrap().0
}
pub fn fund(p: &Snap, a: Address, zhu_amount: u64) -> Snap {
    let mut balance = CoreStateRead::wrap(&reader(p))
        .balance(&a)
        .unwrap()
        .unwrap_or_default();
    balance.hacash = zhu(zhu_amount);
    set(p, &balance_key(&a), balance.encode())
}
pub fn signed(
    ty: u8,
    signers: &[&Account],
    list: &[Address],
    fee: Amount,
    gas: u8,
    time: u64,
    actions: Vec<Act>,
) -> Tx {
    let policy = mainnet::params::address_policy();
    let mut b = TxBuilder::standard_by(ty, addr(signers[0]), fee, time).unwrap();
    if !list.is_empty() {
        assert_eq!(list[0], addr(signers[0]));
        b.set_addrlist(AddrOrList::from_list(list.to_vec()).unwrap())
            .unwrap();
    }
    b.set_gas_max(gas).unwrap();
    for a in actions {
        b.push_action(a).unwrap()
    }
    for key in signers {
        b.fill_sign_account(key, &policy).unwrap();
    }
    b.finalize(policy.context()).unwrap()
}
pub fn select(min: u8, max: u8, actions: Vec<Act>) -> Act {
    Act::AstSelect(mainnet::AstSelect {
        exe_min: min,
        exe_max: max,
        actions,
    })
}
pub fn maincall(bytes: Vec<u8>) -> Act {
    Act::ContractMainCall(ContractMainCall {
        marks: Default::default(),
        codeconf: Uint1::from(CodeConf::from_type(CodeType::Bytecode).raw()),
        codes: BytesW2::from(bytes).unwrap(),
    })
}
pub fn reward(h: u64) -> u64 {
    match h / 100_000 {
        0..=1 => 1,
        2 => 2,
        3 => 3,
        4 => 5,
        5..=15 => 8,
        16..=25 => 5,
        26..=35 => 3,
        36..=45 => 2,
        _ => 1,
    }
}
pub fn advance(p: &Snap, height: u64) -> Snap {
    assert!(height > p.bind().height && height <= field::BlockHeight::MAX);
    if height == p.bind().height + 1 {
        return p.clone();
    }
    let mut f = p.fork();
    let mut mark = [0u8; 32];
    mark[..8].copy_from_slice(b"semantic");
    mark[24..].copy_from_slice(&(height - 1).to_be_bytes());
    f.stamp_producing_bind(ParentBind {
        height: height - 1,
        block_hash: Hash::from(mark),
    });
    f.freeze().unwrap().0
}
pub struct Chain {
    pub engine: Arc<Engine<Mainnet>>,
    pub miner: Address,
}
impl Chain {
    pub fn new(miner: Address) -> Self {
        let features = Features::from_groups(DEFAULT_FEATURES.iter().copied().chain([
            FEE,
            GAS_FEE,
            REWARD,
            protocol::receipt::BURN,
            protocol::mainnet::receipt::CHANNEL,
            protocol::mainnet::receipt::ASSET_CREATE,
            protocol::mainnet::receipt::INSCRIPTION,
            protocol::mainnet::receipt::DIAMOND_MINT,
        ]));
        let store = MemStorage::with_receipts(Some(ReceiptConfig {
            open_height: 0,
            keep_blocks: 4096,
            features,
        }));
        Self {
            engine: Engine::open(Mainnet { diamond_form: true }, store).unwrap(),
            miner,
        }
    }
    pub fn parent(&self, height: u64) -> Snap {
        advance(&self.engine.durable_snapshot(), height)
    }
    pub fn candidate(&self, p: &Snap, txs: &[Tx]) -> mainnet::BlockRef {
        let height = p.bind().height + 1;
        let policy = mainnet::params::address_policy();
        let ctx = policy.context();
        let mut b = BlockBuilder::new(BlockHeader {
            height,
            prev_hash: p.bind().block_hash,
            timestamp: field::Timestamp::from(NOW),
            ..Default::default()
        });
        b.push_transaction(
            TxRef::from_transaction(
                Transaction::Prelude(CoinbaseTx {
                    address: self.miner,
                    reward: Amount::mei(reward(height)),
                    ..Default::default()
                }),
                ctx,
            )
            .unwrap(),
        )
        .unwrap();
        for tx in txs {
            b.push_transaction(tx.clone()).unwrap()
        }
        b.update_mrklroot();
        b.finalize(mainnet::X16rs::HASH, ctx).unwrap()
    }
    pub fn execute(&self, p: &Snap, txs: &[Tx]) -> Result<ExecuteProduct, String> {
        self.run(p, &self.candidate(p, txs))
    }
    pub fn run(&self, p: &Snap, b: &mainnet::BlockRef) -> Result<ExecuteProduct, String> {
        let height = b.block().header.height;
        let original = p.id();
        let publication = publication::Branch::new(p);
        let durable = self.engine.durable_snapshot().id();
        let id = hex::encode(b.hash().as_ref());
        let mut record = json!({"height":height,"hash":id,"parent":hex::encode(p.id().as_bytes()),"wire":pack(&b.bytes())});
        let result = self.engine.decode_block(b.bytes()).and_then(|decoded| {
            assert_eq!(decoded.hash(), b.hash());
            self.engine
                .execute_block(p.clone(), &decoded, &self.engine.cap_strict())
        });
        assert_eq!(p.id(), original);
        assert_eq!(self.engine.durable_snapshot().id(), durable);
        match result {
            Err(e) => {
                record["publication"] = publication.inspect(p, None);
                record["error"] = json!(format!("{e:?}"));
                record["outcome"] = json!("REJECT");
                record_block(record);
                Err(e.msg)
            }
            Ok(out) => {
                record["publication"] = publication.inspect(p, Some((&out, b.bytes())));
                assert_eq!(out.height, height);
                assert_eq!(out.snapshot.bind().block_hash, b.hash());
                assert_eq!(out.snapshot.bind().height, height);
                assert_eq!(out.step.parent(), p.id());
                assert_eq!(out.step.child(), out.snapshot.id());
                let changes = out
                    .step
                    .delta()
                    .changes()
                    .iter()
                    .map(|(key, value)| {
                        let start = p.get(key).unwrap();
                        assert_eq!(&out.snapshot.get(key).unwrap(), value);
                        json!([
                            hex::encode(key),
                            start.as_deref().map(pack),
                            value.as_deref().map(pack)
                        ])
                    })
                    .collect::<Vec<_>>();
                record["changes"] = json!(changes);
                record["child"] = json!(hex::encode(out.child_id.as_bytes()));
                record["outcome"] = json!("ACCEPT");
                if let Some(r) = out.step.receipts() {
                    assert_eq!(r.block_hash, b.hash());
                    assert_eq!(r.transactions.len(), b.block().txs.len());
                    record["gas"] = json!(
                        r.transactions
                            .iter()
                            .map(|t| [t.gas_used, t.gas_charged])
                            .collect::<Vec<_>>()
                    );
                    record["receipts"] = json!(pack(&r.encode()));
                }
                record_block(record);
                for tx in b.block().txs.iter().skip(1) {
                    assert_eq!(
                        CoreStateRead::wrap(&reader(&out.snapshot))
                            .tx_exist(&tx.id())
                            .unwrap()
                            .map(|h| h.uint()),
                        Some(height)
                    );
                }
                Ok(out)
            }
        }
    }
    pub fn block(&self, parent: &Snap, txs: &[Tx]) -> Result<Snap, String> {
        self.execute(parent, txs).map(|o| o.snapshot)
    }
}
fn pack(b: &[u8]) -> Value {
    if !compact_binary() || b.len() <= 65536 {
        return json!(hex::encode(b));
    }
    use sha2::{Digest, Sha256};
    json!({"bytes":b.len(),"sha256":hex::encode(Sha256::digest(b))})
}
pub fn cases(family: &str) -> Vec<Vec<&'static str>> {
    include_str!("../../semantics/catalog/cases.tsv")
        .lines()
        .skip(1)
        .filter(|line| line.split_once('-').is_some_and(|(p, _)| p == family))
        .map(|line| line.split('\t').collect())
        .collect()
}
#[derive(Default)]
struct Trace {
    active: bool,
    blocks: Vec<Value>,
    notes: Vec<String>,
    status: Option<&'static str>,
    failures: Vec<String>,
}
thread_local! {static TRACE:RefCell<Trace>=RefCell::new(Trace::default());}
fn record_block(block: Value) {
    TRACE.with_borrow_mut(|t| {
        if t.active {
            t.blocks.push(block)
        }
    });
}
/// Preserve an explicit focal position when controls precede or follow it.
/// Ordinals are zero based. No selection is made from the outcome.
pub fn focal_block() {
    TRACE.with_borrow_mut(|t| {
        if t.active {
            let ordinal = t
                .blocks
                .len()
                .checked_sub(1)
                .expect("missing execution before focal marker");
            t.notes.push(format!("FOCAL {ordinal}"));
        }
    });
}
pub fn note(msg: impl AsRef<str>) {
    TRACE.with_borrow_mut(|t| {
        if t.active {
            t.notes.push(msg.as_ref().to_owned())
        }
    });
}
pub fn blocked(reason: impl AsRef<str>) {
    note(reason);
    TRACE.with_borrow_mut(|t| t.status = Some("BLOCKED"));
}
pub fn incomplete(reason: impl AsRef<str>) {
    note(reason);
    TRACE.with_borrow_mut(|t| {
        t.status.get_or_insert("INCOMPLETE");
    });
}
// A test mismatch must not suppress evidence for the remaining predictions.
pub fn verify(id: &str, level: &str, f: impl FnOnce()) {
    TRACE.with_borrow_mut(|t| {
        assert!(!t.active, "nested verify");
        SMALL.set(
            ["E.", "Q.", "L8.", "W8.", "R9.", "R10.", "R11.", "R12."]
                .iter()
                .any(|tag| id.starts_with(tag)),
        );
        t.active = true;
        t.blocks.clear();
        t.notes.clear();
        t.status = None;
    });
    let err = std::panic::catch_unwind(std::panic::AssertUnwindSafe(f))
        .err()
        .map(|e| {
            e.downcast_ref::<String>()
                .cloned()
                .or_else(|| e.downcast_ref::<&str>().map(|v| v.to_string()))
                .unwrap_or_else(|| "panic".into())
        });
    let row=TRACE.with_borrow_mut(|t|{
        t.active=false;
        if let Some(reason)=&err{
            t.status=Some("MISMATCH");
            t.failures.push(format!("{id} {reason}"));
        }else if level=="BLOCK"&&t.blocks.is_empty() && t.status.is_none(){
            t.status=Some("INCOMPLETE");
            t.notes.push("No strict block evidence in this observation".into());
        }
        if compact_binary() && err.is_none() && id.contains('.') {
            // Each point is deterministic from its three coordinates. Keep
            // all identifiers, observed amounts, outcomes and diagnostics.
            // Retain full bytes on the first point and on every discrepancy.
            for b in &mut t.blocks{
                let entries=b.as_object_mut().unwrap();
                for key in ["wire","receipts","changes"]{entries.remove(key);}
            }
        }
        json!({"id":id,"level":level,"status":t.status.unwrap_or("MATCH"),"blocks":t.blocks,"notes":t.notes,"failure":err})
    });
    static FILE: OnceLock<Mutex<std::fs::File>> = OnceLock::new();
    let file = FILE.get_or_init(|| {
        let root = std::env::var_os("SEMANTIC_OUT")
            .map(PathBuf::from)
            .unwrap_or_else(|| {
                PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/semantic/results")
            });
        std::fs::create_dir_all(&root).unwrap();
        let name = format!("{}.jsonl", env!("CARGO_CRATE_NAME"));
        Mutex::new(std::fs::File::create(root.join(name)).unwrap())
    });
    SMALL.set(false);
    let mut bytes = serde_json::to_vec(&row).unwrap();
    bytes.push(b'\n');
    file.lock().unwrap().write_all(&bytes).unwrap();
}
pub fn finish() {
    let errors = TRACE.with_borrow_mut(|t| std::mem::take(&mut t.failures));
    assert!(
        errors.is_empty(),
        "{} semantic discrepancies\n{}",
        errors.len(),
        errors.join("\n")
    );
}
/// Retain bytes and stage for candidates refused before execute_block.
pub fn admission_failure(parent: &Snap, raw: &[u8], stage: &str, msg: &str) {
    record_block(
        json!({"publication":publication::Branch::new(parent).inspect(parent,None),"stage":stage, "height":parent.bind().height+1, "parent":hex::encode(parent.id().as_bytes()), "wire":pack(raw), "outcome":"REJECT","error":msg}),
    );
}
