//! Signed supplemental histories for storage access and serialized account reads.
//! Reuse exact input bytes, then qualify changed deployments and tip anchors.
#[path = "semantic/fault.rs"]
mod fault;
#[path = "semantic/input.rs"]
#[allow(dead_code)]
mod input;
#[path = "semantic/meter.rs"]
mod meter;
#[path = "semantic/support.rs"]
mod s;

use base::types::{TxBuilder, TxProtocol};
use engine::storage::{DBRead, DBWrite, KvBlockDB, SplitStorage, StateDB};
use field::{Amount, BytesW2};
use mainnet::{Mainnet, MainnetAction};
use s::*;
use serde_json::{Value, json};
use server::http::{Method, Service};
use std::{
    collections::BTreeMap,
    path::PathBuf,
    sync::{Arc, Mutex},
};
use sys::{Rerr, Ret};
use vmwire::rt::{
    Bytecode::*, CodeStuff, ContractAddress, ContractUserFunc, ContractUserFuncList, FuncArgvTypes,
    ValueTy,
};

macro_rules! ops { ($($b:expr),* $(,)?)=>{vec![$($b as u8),*]} }

type Rows = BTreeMap<Vec<u8>, Vec<u8>>;
#[derive(Default)]
struct Memory(Mutex<Rows>);
struct ReadView(Rows);
impl DBRead for ReadView {
    fn get(&self, key: &[u8]) -> Ret<Option<Vec<u8>>> {
        Ok(self.0.get(key).cloned())
    }
    fn scan_prefix(&self, p: &[u8], f: &mut dyn FnMut(&[u8], &[u8])) -> Rerr {
        for (k, v) in self
            .0
            .range(p.to_vec()..)
            .take_while(|(k, _)| k.starts_with(p))
        {
            f(k, v)
        }
        Ok(())
    }
}
impl StateDB for Memory {
    fn snapshot(&self) -> Ret<Arc<dyn DBRead>> {
        Ok(Arc::new(ReadView(self.0.lock().unwrap().clone())))
    }
    fn write_sync(&self, changes: &[DBWrite<'_>]) -> Rerr {
        let mut rows = self.0.lock().unwrap();
        for c in changes {
            match c.value {
                Some(data) => {
                    rows.insert(c.key.to_vec(), data.to_vec());
                }
                None => {
                    rows.remove(c.key);
                }
            }
        }
        Ok(())
    }
}

// Install one already executed header and its complete image in a fresh
// split database. Routes read through the actual canonical chain reader.
fn service(p: &Snap, wire: &[u8]) -> Service {
    let bind = p.bind();
    let h = bind.height.to_be_bytes();
    let hash = bind.block_hash.as_ref();
    assert!(wire.len() > 89);
    assert_eq!(
        mainnet::block_hash(bind.height, &wire[..89]),
        bind.block_hash
    );
    let marker = [
        &b"HCS1"[..],
        &1u64.to_be_bytes(),
        &h,
        p.id().as_bytes(),
        hash,
    ]
    .concat();
    let mut state = Rows::from([(b"\0split".to_vec(), marker)]);
    let (id, genesis) = Chain::new(field::Address::default()).engine.identity();
    state.insert(
        [&[1][..], engine::genesis::META_ENGINE_IDENTITY].concat(),
        [&id.to_be_bytes()[..], genesis.as_ref()].concat(),
    );
    state.insert(
        [&[1][..], engine::genesis::META_GENESIS_FLAG].concat(),
        genesis.as_ref().to_vec(),
    );
    let rows = s::publication::materialize(p);
    for (k, v) in &rows {
        state.insert([&[2][..], k].concat(), v.clone());
    }
    let block = Rows::from([
        (b"_block.cursor".to_vec(), h.to_vec()),
        ([&[2][..], &h].concat(), hash.to_vec()),
        ([&[1][..], hash].concat(), wire.to_vec()),
    ]);
    let root = SplitStorage::open(
        Box::new(KvBlockDB::new(Box::new(Memory(Mutex::new(block))))),
        Box::new(Memory(Mutex::new(state))),
    )
    .unwrap();
    let engine = engine::Engine::open(Mainnet, root).unwrap();
    assert_eq!(engine.durable_snapshot().bind(), bind);
    let chain = chain::Chain::<mainnet::MainnetChain>::open(
        engine,
        mainnet::MainnetRules::new(),
        mainnet::MainnetHooks::live(mainnet::params::mint_params()),
        base::consensus::LongestHeightForkChoice,
    )
    .unwrap();
    let reader = chain.reader();
    reader
        .read_canonical(|head, state| {
            assert_eq!(head.tip().height, bind.height);
            assert_eq!(head.tip().block_hash, bind.block_hash);
            for (k, v) in &rows {
                assert_eq!(state.get(k)?.as_ref(), Some(v))
            }
            Ok(())
        })
        .unwrap();
    let mut routes = api::routes();
    api::accounts::register(&mut routes, reader.clone());
    let input = Arc::new(api::TxInput::new(
        chain.codec(),
        mainnet::MAX_TX_SIZE,
        |_| Ok(()),
    ));
    hvm_api::register(
        &mut routes,
        reader,
        None,
        hvm_api::CallConfig {
            debug_routes: true,
            call_fee: Amount::unit232(100_000_000_000),
            call_credit: Amount::unit232(10_000_000_000_000_000),
            main_call: |_| None,
        },
        input,
    );
    Service::new(
        routes,
        Arc::new(http_axum::Axum::new(tokio::runtime::Handle::current())),
        1 << 20,
        sys::shutdown::ShutdownHandle::new(),
    )
}

fn get(api: &Service, uri: &str) -> Value {
    let response = tokio::runtime::Handle::current().block_on(api.dispatch(
        Method::GET,
        uri.parse().unwrap(),
        "127.0.0.1:1".parse().unwrap(),
        |_| async { Ok(server::http::Body::new()) },
    ));
    let result: Value = serde_json::from_slice(response.body()).unwrap();
    note(format!(
        "HTTP {}",
        json!({"path":uri,"status":response.status().as_u16(),"response":result})
    ));
    assert_eq!(response.status(), 200, "{result}");
    assert_eq!(result["ret"], 0, "{uri} {result}");
    result
}

fn original(c: &Chain, b: &Value) -> (Snap, mainnet::BlockRef) {
    let raw = c
        .engine
        .decode_block(sys::Bytes::from_vec(input::bytes(&b["wire"])))
        .unwrap();
    let (p, _) = input::restore(c, b, raw.block().header.prev_hash, None);
    (p, raw)
}

fn stored(p: &Snap, id: u32, value: u8) {
    use hvm::state::VMStateRead;
    let status = VMStateRead::wrap(&reader(p))
        .ctrtstatus(&contract(id))
        .unwrap()
        .unwrap();
    let mut expected = hvm::state::StatusMap::default();
    expected
        .set_or_remove(vec![1], vmwire::rt::Value::U8(value))
        .unwrap();
    assert_eq!(status.to_status_map().unwrap(), expected);
}

fn contract(id: u32) -> ContractAddress {
    ContractAddress::calculate(
        &addr(&account("STORE W")),
        &id.into(),
        &mainnet::params::address_policy(),
    )
    .unwrap()
}

fn alternate(c: &Chain, b: &Value, nonce: u32, body: Vec<u8>) -> Snap {
    let payer = account("STORE W");
    let (p, raw) = original(c, b);
    let mut txs = raw.block().txs[1..].to_vec();
    let mut touches = 0;
    for tx in &mut txs {
        let mut acts = tx.tx().actions().to_vec();
        let [MainnetAction::ContractDeploy(d)] = acts.as_mut_slice() else {
            panic!("expected deployments")
        };
        if d.nonce.uint() != nonce {
            continue;
        }
        assert_eq!(tx.tx().main(), addr(&payer));
        let mut users = d.contract.userfuncs.as_list().to_vec();
        users.push(ContractUserFunc {
            sign: [0, 0, 0, 250].into(),
            fncnf: [0x80].into(),
            pmdf: FuncArgvTypes::from_types(Some(ValueTy::U8), vec![ValueTy::U8]).unwrap(),
            code_stuff: CodeStuff {
                conf: Default::default(),
                data: BytesW2::from(body.clone()).unwrap(),
            },
            ..Default::default()
        });
        d.contract.userfuncs = ContractUserFuncList::from(users).unwrap();
        d.protocol_cost = zhu((d.contract.size() as u64 + 64) * 5_000_000);
        *tx = signed(
            3,
            &[&payer],
            &[],
            zhu(10000),
            99,
            tx.tx().timestamp().value(),
            acts,
        );
        touches += 1;
    }
    assert_eq!(touches, 1);
    c.block(&p, &txs).expect("modified deployment")
}

fn view(c: &Chain, p: &Snap, claims: &[u8], selector: u8, ok: bool) {
    let m = account("STORE M");
    let mut list = vec![addr(&m), contract(1).to_addr()];
    if claims.len() == 2 {
        list.push(contract(3).to_addr())
    }
    let mut code = vec![];
    for (i, claim) in claims.iter().enumerate() {
        code.extend(ops![
            P1,
            CALLEXTVIEW,
            i + 1,
            0,
            0,
            0,
            selector,
            PU8,
            *claim,
            EQ,
            AST
        ]);
    }
    code.push(END as u8);
    let tx = signed(
        3,
        &[&m],
        &list,
        zhu(10000),
        99,
        NOW - 1,
        vec![maincall(code)],
    );
    let result = c.block(p, &[tx]);
    if ok {
        result.unwrap();
    } else {
        assert!(result.err().unwrap().contains("ThrowAbort"));
    }
}

fn reads(k: &str, entries: &Value) {
    let prior = Chain::new(addr(&account("prior M")));
    let c = Chain::new(addr(&account("STORE miner")));
    let (seed, deploy) = original(&prior, &entries[0]);
    let start = prior.run(&seed, &deploy).unwrap().snapshot;
    let (focal, raw) = original(&c, &entries[1]);
    assert_eq!(start.bind(), focal.bind());
    assert_eq!(
        s::publication::materialize(&start),
        s::publication::materialize(&focal)
    );
    let txs = &raw.block().txs[1..];
    if k == "STORE-008" {
        let out = c.run(&start, &raw).unwrap().snapshot;
        stored(&out, 1, 7);
        stored(&out, 3, 9);
        let api = service(&out, &raw.bytes());
        for (nonce, v) in [(1, 7), (3, 9)] {
            let data = get(
                &api,
                &format!(
                    "/contract/storage?address={}&kind=status&key=1:u8",
                    contract(nonce).to_readable()
                ),
            );
            assert_eq!(data["execution_height"], 900001);
            assert_eq!(data["value"]["value"], v);
        }
        // A inherits P and L. A method on L is visible in both contexts.
        let alt = alternate(&prior, &entries[0], 3, ops![P1, SGET, RET]);
        let after = c.block(&alt, txs).unwrap();
        stored(&after, 1, 7);
        stored(&after, 3, 9);
        view(&c, &after, &[7, 9], 250, true);
        view(&c, &after, &[8, 9], 250, false);
        view(&c, &after, &[7, 8], 250, false);
    } else {
        let disabled = c.run(&start, &raw).err().unwrap();
        assert!(
            disabled.contains("disabled") || disabled.contains("Disabled"),
            "{disabled}"
        );
        // Selector 13 issues SSTAT then discards the result and returns U8(0).
        // The observer checks the Nil host reply on the unmodified program.
        view(&c, &start, &[0], 13, true);
        view(&c, &start, &[1], 13, false);
        // Direct signed Nil assertion on an alternate deployment.
        let alt = alternate(&prior, &entries[0], 1, ops![P1, SSTAT, TNIL, AST, P1, RET]);
        assert_eq!(c.block(&alt, txs).err().unwrap(), disabled);
        view(&c, &alt, &[1], 250, true);
        view(&c, &alt, &[0], 250, false);
    }
}

// The original STORE-021 binding at height H+199 is detached. Check that
// precise opening too, before supplying a real reward-only tip to the API.
fn projected_tip(c: &Chain, p: &Snap, present: bool) {
    use hvm::{ContractStateKind, ContractStateQuery, ContractStateValue};
    use vmwire::rt::Value as Typed;
    let before = s::publication::materialize(p);
    let height = p.bind().height + 1;
    let answer = hvm::query(
        c.engine.shared(),
        &reader(p),
        height,
        ContractStateQuery {
            addr: &contract(1),
            kind: ContractStateKind::Storage,
            key: &Typed::U8(1),
        },
    )
    .unwrap();
    let ContractStateValue::Storage {
        value,
        active,
        recoverable,
        live_rest,
        recover_rest,
    } = answer
    else {
        panic!("wrong query kind")
    };
    assert_eq!(
        value,
        if present {
            Typed::Bytes(b"ABCD".to_vec())
        } else {
            Typed::Nil
        }
    );
    assert_eq!(
        (active, recoverable, live_rest, recover_rest),
        (false, present, 0, if present { 100 } else { 0 })
    );
    assert_eq!(s::publication::materialize(p), before);
    note(format!(
        "TIP {}",
        json!({"height":height,"digest":s::publication::digest(&before),
        "value":format!("{value:?}"),"active":active,"recoverable":recoverable,
        "live_rest":live_rest,"recover_rest":recover_rest})
    ));
}

fn tips(k: &str, entries: &Value) {
    let c = Chain::new(addr(&account("STORE miner")));
    let (p, b) = original(&c, &entries[2]);
    let (tip, body) = if k == "STORE-014" {
        let out = c.run(&p, &b).unwrap().snapshot;
        projected_tip(&c, &out, true);
        (out, b)
    } else {
        let refusal = c.run(&p, &b).err().unwrap();
        assert!(refusal.contains("553"), "{refusal}");
        projected_tip(&c, &p, false);
        let (seed, creation) = original(&c, &entries[1]);
        let created = c.run(&seed, &creation).unwrap().snapshot;
        let before = advance(&created, 900199);
        let empty = c.candidate(&before, &[]);
        let tip = c.run(&before, &empty).unwrap().snapshot;
        assert_eq!(tip.bind().height, p.bind().height);
        assert!(
            c.block(&tip, &b.block().txs[1..])
                .err()
                .unwrap()
                .contains("553")
        );
        (tip, empty)
    };
    let api = service(&tip, &body.bytes());
    let uri = format!(
        "/contract/storage?address={}&key=1:u8",
        contract(1).to_readable()
    );
    let r = get(&api, &uri);
    let present = k == "STORE-014";
    assert_eq!(r["head_height"], tip.bind().height);
    assert_eq!(r["execution_height"], tip.bind().height + 1);
    assert_eq!(r["exists"], present);
    assert_eq!(r["active"], false);
    assert_eq!(r["recoverable"], present);
    assert_eq!(
        r["value"]["value"],
        if present {
            json!("41424344")
        } else {
            Value::Null
        }
    );
    assert_eq!(get(&api, &uri), r);
}

fn assets(k: &str, entries: &Value) {
    let c = Chain::new(addr(&account("issuer M")));
    let (p, b) = original(&c, &entries[0]);
    let issuer = account("issuer B");
    let who = addr(&issuer).to_readable();
    if k == "ASSET-016" {
        let refusal = c.run(&p, &b).err().unwrap();
        assert!(refusal.to_lowercase().contains("sign"), "{refusal}");
        let t = &b.block().txs[1];
        let mut builder = TxBuilder::from_tx_ref(t);
        let policy = mainnet::params::address_policy();
        builder.fill_sign_account(&issuer, &policy).unwrap();
        let tx = builder.finalize(policy.context()).unwrap();
        assert_eq!(tx.id(), t.id());
        assert_eq!(tx.hash(), t.hash());
        let yes = c.candidate(&p, &[tx]);
        let out = c.run(&p, &yes).unwrap().snapshot;
        let api = service(&out, &yes.bytes());
        for (name, q) in [("issuer B", "80"), ("issuer C", "20")] {
            let r = get(
                &api,
                &format!(
                    "/balance?address={}&asset=1101",
                    addr(&account(name)).to_readable()
                ),
            );
            assert_eq!(
                r["list"][0]["assets"],
                json!([{"serial":"1101","amount":q}])
            );
        }
        return;
    }

    let (tip, body) = match k {
        "ASSET-019" => (c.run(&p, &b).unwrap().snapshot, b),
        "ASSET-029" => {
            let init = c.run(&p, &b).unwrap().snapshot;
            let (_, retry) = original(&c, &entries[1]);
            assert!(
                c.run(&init, &retry)
                    .err()
                    .unwrap()
                    .contains("already exists")
            );
            (init, b)
        }
        "ASSET-032" => {
            let (p, focal) = original(&c, &entries[1]);
            (c.run(&p, &focal).unwrap().snapshot, focal)
        }
        _ => unreachable!(),
    };
    let api = service(&tip, &body.bytes());
    let asset = |n: u64| get(&api, &format!("/asset?serial={n}"))["asset"].clone();
    let balance =
        |q: &str| get(&api, &format!("/balance?address={who}&{q}"))["list"][0]["assets"].clone();
    match k {
        "ASSET-019" => {
            let meta = asset(1101);
            assert_eq!(meta["supply"], "2305843009213693951");
            assert_eq!(meta["decimal"], 16);
            assert_eq!(meta["metadata"], true);
            let items = balance("asset=1101&include=asset_meta");
            assert_eq!(items[0]["amount"], "2305843009213693950");
            assert_eq!(items[0]["metadata"], true);
        }
        "ASSET-029" => {
            let meta = asset(1101);
            assert_eq!(meta["issuer"], who);
            assert_eq!(meta["supply"], "100");
            assert_eq!(meta["metadata"], true);
            assert_eq!(balance("asset=1101"), json!([]));
        }
        "ASSET-032" => {
            for n in [8191, 8192] {
                let meta = asset(n);
                assert_eq!(meta["metadata"], true);
                assert_eq!(meta["serial"], n.to_string());
                assert_eq!(meta["supply"], "100");
                assert_eq!(
                    balance(&format!("asset={n}")),
                    json!([{"serial":n.to_string(),"amount":"100"}])
                );
            }
            assert_eq!(balance("include=assets").as_array().unwrap().len(), 20);
        }
        _ => unreachable!(),
    }
}

#[test]
#[ignore = "requires the completed signed asset capture"]
fn readback() {
    let ids = [
        "STORE-008",
        "STORE-011",
        "STORE-014",
        "STORE-021",
        "ASSET-016",
        "ASSET-019",
        "ASSET-029",
        "ASSET-032",
    ];
    let mut packets = BTreeMap::new();
    input::read(
        &PathBuf::from(std::env::var("SEMANTIC_ASSET_PARENT").unwrap()),
        |packet| {
            let id = packet["id"].as_str().unwrap();
            if ids.contains(&id) {
                assert!(packets.insert(id.to_owned(), packet).is_none());
            }
        },
    );
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(1)
        .enable_all()
        .build()
        .unwrap();
    let _guard = runtime.enter();
    for id in ids {
        let entries = &packets[id]["blocks"];
        verify(&format!("READBACK.{id}"), "BLOCK", || match id {
            "STORE-008" | "STORE-011" => reads(id, entries),
            "STORE-014" | "STORE-021" => tips(id, entries),
            _ => assets(id, entries),
        });
    }
    finish();
}
