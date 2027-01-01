//! Passive HVM observations on whole block inputs. Only the calls into
//! Builtin and the production host functions are wrapped. Re-execution must
//! preserve the original state, receipts, and failures byte for byte.
#[path = "semantic/fault.rs"]
mod fault;
#[path = "semantic/input.rs"]
mod input;
#[path = "semantic/support.rs"]
mod s;
use base::{ActOut, Ledger, params::ParamTable, state::StateLayer};
use engine::{
    Engine, EngineConfig, ExecutionConfig,
    memstore::MemStorage,
    receipts::{BlockReceipts, ReceiptConfig},
};
use hvm::{
    Builtin,
    diag::VmDiagLevel,
    exec::{Executor, LocalCost, Rules, Run, Stop, Work},
    machine::ObservationHandle,
    rt::{Value, VmrtErr, VmrtRes},
};
use mainnet::{Mainnet, MainnetAction as Action};
use s::*;
use serde_json::{Value as Json, json};
use std::{cell::RefCell, collections::BTreeSet};

struct Scope {
    spy: ObservationHandle,
    frames: usize,
    record: Vec<Json>,
}

thread_local! {
    static BATCH: RefCell<Vec<Scope>> = const { RefCell::new(Vec::new()) };
}

fn event(item: Json) {
    BATCH.with_borrow_mut(|b| b.last_mut().expect("active transaction").record.push(item))
}

// Never retain a reference to a VM operand after handing the frame back.
fn typed(v: &Value) -> String {
    match v {
        Value::Address(a) => format!("Address({})", hex::encode(a.as_ref())),
        Value::Bytes(b) => format!("Bytes({})", hex::encode(b)),
        _ => format!("{v:?}"),
    }
}
fn stack(w: &Work) -> Vec<String> {
    w.operands().iter().map(typed).collect()
}
struct Reported;
impl Executor for Reported {
    type Image = usize;
    fn prepare(&self, code: &[u8], rules: &Rules<'_>) -> usize {
        Builtin.prepare(code, rules);
        BATCH.with_borrow_mut(|b| {
            let t = b.last_mut().unwrap();
            let id = t.frames;
            t.frames += 1;
            t.record.push(json!(["prepare", id, hex::encode(code)]));
            id
        })
    }
    fn resume(
        &self,
        id: &usize,
        w: &mut Work,
        run: &mut Run<'_, impl FnMut(LocalCost) -> VmrtErr>,
    ) -> VmrtRes<Stop> {
        event(json!(["enter", id, w.pc, stack(w)]));
        let r = Builtin.resume(&(), w, run);
        event(match &r {
            Ok(Stop::Host) => json!(["yield", id, w.pc, run.code()[w.pc], stack(w)]),
            Ok(Stop::Return(v)) => json!(["return", id, w.pc, typed(v)]),
            Err(e) => json!(["error", id, w.pc, format!("{e:?}")]),
        });
        r
    }
}

fn action<const K: u16>(ledger: &mut dyn Ledger, raw: &[u8]) -> sys::Ret<ActOut> {
    let result = Action::host_fn(K).unwrap()(ledger, raw);
    let report = match &result {
        Ok(x) => json!({"gas":x.gas,"value":hex::encode(&x.ret),"op":format!("{:?}",x.op)}),
        Err(e) => json!({"error":format!("{e:?}")}),
    };
    event(json!(["handler", K, hex::encode(raw), report]));
    result
}

fn host(k: u16) -> Option<hvm::ActionCall> {
    macro_rules! map {
        ($($i:literal),* )=>{ match k {
            $($i=>Some(action::<$i>),)*
            _=>{assert!(Action::host_fn(k).is_none()); None},
        }};
    }
    map!(
        1, 13, 14, 10, 11, 12, 17, 18, 19, 5, 6, 7, 8, 34, 1793, 1794, 1795, 1796, 1797, 1537,
        1538, 1539, 1540, 1541, 1542, 1545, 1546, 1547, 1553, 1554, 1556, 1557, 1558, 1559,
        1560, 1569, 1570, 1571, 1572
    )
}

struct Instrumented;

impl base::ProtocolTypes for Instrumented {
    type Action = Action;
    type Prelude = mainnet::CoinbaseTx;
}
impl EngineConfig for Instrumented {
    type Hasher = mainnet::X16rs;
    fn address_policy(&self) -> chain_policy::ChainPolicy {
        Mainnet.address_policy()
    }
    fn params(&self) -> sys::Ret<ParamTable> {
        Mainnet.params()
    }
    fn chain_id(&self) -> u32 {
        Mainnet.chain_id()
    }
    fn mint_params(&self) -> base::consensus::MintParams {
        Mainnet.mint_params()
    }
    fn flags_at(&self, h: u64) -> base::upgrade::UpgradeFlags {
        Mainnet { diamond_form: true }.flags_at(h)
    }
    fn protocol_rules_at(&self, h: u64) -> base::tx_view::ProtocolRules {
        Mainnet.protocol_rules_at(h)
    }
    fn genesis(&self) -> sys::Ret<mainnet::BlockRef> {
        Mainnet.genesis()
    }
    fn genesis_state_rows(&self) -> sys::Ret<Vec<(Vec<u8>, Vec<u8>)>> {
        Mainnet { diamond_form: true }.genesis_state_rows()
    }
}
impl ExecutionConfig for Instrumented {
    type Shared = <Mainnet as ExecutionConfig>::Shared;
    type TxExt = hvm::HvmTx;
    fn bind_execution(
        &self,
        table: &ParamTable,
        policy: &chain_policy::ChainPolicy,
    ) -> sys::Ret<Self::Shared> {
        let p = table.get_shared::<protocol::params::ProtocolParams>()?;
        let [c, r, s] = mainnet_exec_params::LIMITS.map(|n| p.decode_gas_budget(n));
        for row in hvm::hosts::host_specs() {
            assert!(host(row.kind).is_some() && Action::host_fn(row.kind).is_some());
        }
        hvm::HvmConfig::bind(
            hvm::rt::SpaceCap::new(0),
            hvm::gas::GasExtra::new(0, c, r, s),
            hvm::rt::GasTable::new(0),
            hvm::HostTable::bind_standard(host)?,
            Reported,
            table,
            policy.clone(),
        )
    }
    fn new_extension(s: &Self::Shared) -> Self::TxExt {
        let mut ext = Mainnet::new_extension(s);
        let spy = ext.observe();
        ext.set_diag_level(VmDiagLevel::Full);
        BATCH.with_borrow_mut(|v| {
            v.push(Scope {
                spy,
                frames: 0,
                record: vec![],
            })
        });
        ext
    }
    fn begin_block(s: &Self::Shared, l: &mut dyn StateLayer, h: u64) -> sys::Rerr {
        Mainnet::begin_block(s, l, h)
    }
    fn end_block(s: &Self::Shared, l: &mut dyn StateLayer, h: u64, fast: bool) -> sys::Rerr {
        Mainnet::end_block(s, l, h, fast)
    }
    fn tx_rules(&self) -> &dyn protocol::exec::TxRules {
        Mainnet.tx_rules()
    }
}

fn observations() -> Vec<Json> {
    BATCH.take().into_iter().map(|s|{
        let r=s.spy.take();
        let g=r.gas;
        let ok=r.successful_call_gas;
        let exit=r.exit.map(|x|{
            let hops=x.chain.iter().map(|h|{
                let frames=h.frames.iter().map(|f|{
                    json!([f.contract.map(|a|hex::encode(a.as_ref())),hex::encode(f.code_id),f.pc,format!("{:?}",f.sign)])
                }).collect::<Vec<_>>();
                json!({"depth":h.depth,"entry":format!("{:?}",h.entry),"contract":h.contract.map(|a|hex::encode(a.as_ref())),
                       "kind":format!("{:?}",h.exit_kind),"code":h.code,"frames":frames})
            }).collect::<Vec<_>>();
            json!({"code":x.code,"kind":format!("{:?}",x.kind),"host":format!("{:?}",x.host),
                   "returned":x.returned.as_ref().map(typed),"trap":format!("{:?}",x.trap),"chain":hops})
        });
        json!({"events":s.record,"frames":s.frames,"cost":[g.compute,g.resource,g.storage],
               "success":[ok.compute,ok.resource,ok.storage],"exit":exit,"error":r.failure.map(|e|format!("{e:?}"))})
    }).collect()
}

fn run(c: &Chain, b: &Json, failed_read: Option<fault::ReadFailure>) {
    let block = c
        .engine
        .decode_block(sys::Bytes::from_vec(input::bytes(&b["wire"])))
        .unwrap();
    assert_eq!(hex::encode(block.hash().as_ref()), b["hash"]);
    let (p, mut opening) = input::restore(c, b, block.block().header.prev_hash, failed_read);
    let config = b["receipts"].as_str().map(|raw| {
        let old = BlockReceipts::decode(&hex::decode(raw).unwrap()).unwrap();
        ReceiptConfig {
            features: old.features,
            open_height: 0,
            keep_blocks: 4096,
        }
    });
    let e = Engine::open(Instrumented, MemStorage::with_receipts(config)).unwrap();
    BATCH.with_borrow_mut(|v| v.clear());
    let base = e.durable_snapshot().id();
    let product = e.execute_block(p.clone(), &block, &e.cap_strict());
    let items = observations();
    let outcome = if product.is_ok() { "ACCEPT" } else { "REJECT" };
    note(format!(
        "FRAME {}",
        json!({"hash":b["hash"],"result":outcome,"attempts":items})
    ));
    assert_eq!(base, e.durable_snapshot().id());
    assert_eq!(s::publication::materialize(&p), opening);
    assert_eq!(outcome, b["outcome"]);
    assert!(items.len() <= block.block().txs.len());
    match product {
        Ok(out) => {
            assert_eq!(items.len(), block.block().txs.len());
            let actual = out.step.receipts().map(|r| hex::encode(r.encode()));
            assert_eq!(json!(actual), b["receipts"]);
            input::project(b, &mut opening);
            assert_eq!(s::publication::materialize(&out.snapshot), opening);
            let changes = b["changes"].as_array().unwrap();
            let delta = out.step.delta();
            assert_eq!(delta.changes().len(), changes.len());
            for (k, v) in delta.changes().iter() {
                let entry = changes.iter().find(|a| a[0] == hex::encode(k)).unwrap();
                assert_eq!(entry[2], json!(v.as_deref().map(hex::encode)));
            }
        }
        Err(err) => assert_eq!(b["error"], format!("{err:?}")),
    }
}

#[test]
fn instrumented_blocks() {
    let c = Chain::new(addr(&account("frame observer")));
    if let Some(list) = std::env::var_os("SEMANTIC_JOURNALS") {
        let cases = include_str!("../semantics/catalog/cases.tsv")
            .lines()
            .skip(1)
            .map(|l| l.split('\t').next().unwrap())
            .collect::<BTreeSet<_>>();
        let mut seen = BTreeSet::new();
        for file in std::env::split_paths(&list) {
            let all = std::env::var_os("SEMANTIC_FRAME_ALL").is_some();
            input::read(&file, |row| {
                let id = row["id"].as_str().unwrap();
                if !all
                    && !cases.contains(id)
                    && !["KERNEL.", "PROVISIONAL.", "REBATE."]
                        .iter()
                        .any(|s| id.starts_with(s))
                {
                    return;
                }
                assert!(seen.insert(id.to_owned()), "{id}");
                verify(&format!("FRAMES.{id}"), "OBSERVER", || {
                    for (n, b) in row["blocks"].as_array().unwrap().iter().enumerate() {
                        if let Some(stage) = b.get("stage") {
                            assert_eq!(b["outcome"], "REJECT");
                            note(format!("ADMISSION {stage}"));
                        } else {
                            run(&c, b, fault::ReadFailure::at(id, n));
                        }
                    }
                });
            });
        }
        assert!(!seen.is_empty());
    } else {
        let payer = account("whole block frames");
        let p = fund(&c.parent(900000), addr(&payer), 10_000_000_000);
        let observed = Engine::open(Instrumented, MemStorage::with_receipts(None)).unwrap();
        for i in 0..=1 {
            verify(&format!("SAMPLE.FRAME.{i}"), "BLOCK", || {
                let tx = signed(
                    3,
                    &[&payer],
                    &[],
                    zhu(100000),
                    99,
                    NOW - 1,
                    vec![maincall(vec![0x07, 1, 0x42, 0x24 + i, 0xee])],
                );
                let b = c.candidate(&p, &[tx]);
                let plain = c.run(&p, &b);
                assert_eq!(plain.is_ok(), i == 0);
                BATCH.with_borrow_mut(|v| v.clear());
                let traced = observed.execute_block(p.clone(), &b, &observed.cap_strict());
                let items = observations();
                note(format!("SAMPLE {:?}", items));
                assert_eq!(items.len(), 2);
                assert_eq!(items[1]["frames"], 1);
                let sites = items[1]["events"].as_array().unwrap();
                assert!(sites.iter().any(|e| e[0] == "handler" && e[1] == 1793));
                match (plain, traced) {
                    (Ok(a), Ok(b)) => assert_eq!(
                        s::publication::materialize(&a.snapshot),
                        s::publication::materialize(&b.snapshot)
                    ),
                    (Err(a), Err(b)) => assert_eq!(a, b.msg),
                    _ => panic!("observer changed decision"),
                }
            });
        }
    }
    finish()
}
