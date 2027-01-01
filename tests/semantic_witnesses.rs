//! Replay signed primary histories with a passive storage observer. The
//! candidate stream remains separate from the frozen expectations and from
//! both of the ordinary block re-execution journals.
#[path = "semantic/ledger/common.rs"]
mod common;
#[path = "semantic/fault.rs"]
mod fault;
#[path = "semantic/input.rs"]
mod input;
#[path = "semantic/observer.rs"]
mod observer;
#[path = "semantic/support.rs"]
mod s;
use base::types::{Transaction, TxProtocol, sign_address};
use engine::receipts::{BlockReceipts, ReceiptConfig};
use field::Encode;
use s::*;
use serde_json::{Value, json};
use std::collections::BTreeSet;

fn transaction(tx: &Tx, pos: usize, offset: usize) -> Value {
    let t = tx.tx();
    let policy = mainnet::params::address_policy();
    let expected = match t {
        Transaction::Standard(user) => user
            .deterministic_signers(&policy)
            .map(|v| {
                v.into_iter()
                    .map(|a| hex::encode(a.as_ref()))
                    .collect::<Vec<_>>()
            })
            .ok(),
        _ => Some(Vec::new()),
    };
    let signers = t
        .signs()
        .iter()
        .map(|s| {
            sign_address(s, &policy)
                .ok()
                .map(|a| hex::encode(a.as_ref()))
        })
        .collect::<Vec<_>>();
    let accounts = t
        .addrs()
        .iter()
        .map(|a| hex::encode(a.as_ref()))
        .collect::<Vec<_>>();
    let actions = t
        .actions()
        .iter()
        .map(|a| hex::encode(a.encode()))
        .collect::<Vec<_>>();
    json!({"tx":pos,"start":offset,"length":tx.bytes().len(),"id":hex::encode(tx.id().as_ref()),
           "kind":t.ty(),"main":hex::encode(t.main().as_ref()),"addresses":accounts,
           "fee":hex::encode(t.fee().encode()),"gas_tier":t.gas_max_byte(),"reward":t.block_reward().map(|a|hex::encode(a.encode())),
           "required":expected,"supplied":signers,"actions":actions})
}

fn describe(block: &mainnet::BlockRef) -> Value {
    let mut pos = 89;
    let mut txs = vec![];
    for (i, tx) in block.block().txs.iter().enumerate() {
        txs.push(transaction(tx, i, pos));
        let next = pos + tx.bytes().len();
        assert_eq!(&block.bytes()[pos..next], &tx.bytes()[..]);
        pos = next;
    }
    assert_eq!(pos, block.bytes().len());
    json!({"hash":hex::encode(block.hash().as_ref()),"height":block.block().header.height,
           "parent_hash":hex::encode(block.block().header.prev_hash.as_ref()),
           "time":block.block().header.timestamp.value(),"txs":txs})
}

fn observe(c: &Chain, b: &Value, failed_read: Option<fault::ReadFailure>) {
    let block = c
        .engine
        .decode_block(sys::Bytes::from_vec(input::bytes(&b["wire"])))
        .unwrap();
    let info = describe(&block);
    assert_eq!(info["hash"], b["hash"]);
    assert_eq!(info["height"], b["height"]);
    let (p, mut opening) = input::restore(c, b, block.block().header.prev_hash, failed_read);
    let (p, tape) = observer::observe(p);
    let cfg = b["receipts"].as_str().map(|raw| {
        let old = BlockReceipts::decode(&hex::decode(raw).unwrap()).unwrap();
        ReceiptConfig {
            features: old.features,
            open_height: 0,
            keep_blocks: 4096,
        }
    });
    let e = engine::Engine::open(
        mainnet::Mainnet,
        engine::memstore::MemStorage::with_receipts(cfg),
    )
    .unwrap();
    let durable = e.durable_snapshot().id();
    let product = e.execute_block(p.clone(), &block, &e.cap_strict());
    assert_eq!(durable, e.durable_snapshot().id());
    assert_eq!(s::publication::materialize(&p), opening);
    let outcome = if product.is_ok() { "ACCEPT" } else { "REJECT" };
    note(format!(
        "OBSERVED {}",
        json!({"input":info,"events":tape.take(),"outcome":outcome})
    ));
    assert_eq!(outcome, b["outcome"]);
    match product {
        Ok(out) => {
            let actual: Option<String> = out.step.receipts().map(|r| hex::encode(r.encode()));
            assert_eq!(json!(actual), b["receipts"]);
            input::project(b, &mut opening);
            assert_eq!(s::publication::materialize(&out.snapshot), opening);
            let expected = b["changes"].as_array().unwrap();
            let delta = out.step.delta();
            let actual = delta.changes();
            assert_eq!(expected.len(), actual.len());
            for (k, v) in actual.iter() {
                let item = expected.iter().find(|it| it[0] == hex::encode(k)).unwrap();
                assert_eq!(item[2], json!(v.as_deref().map(hex::encode)));
            }
        }
        Err(e) => assert_eq!(b["error"], format!("{e:?}")),
    }
}

#[test]
fn primary_histories() {
    let c = Chain::new(addr(&account("observer independent author")));
    if let Some(list) = std::env::var_os("SEMANTIC_JOURNALS") {
        let cases = include_str!("../semantics/catalog/cases.tsv")
            .lines()
            .skip(1)
            .map(|l| l.split('\t').next().unwrap())
            .collect::<BTreeSet<_>>();
        let links = include_str!("../semantics/hvm/links.tsv")
            .lines()
            .skip(1)
            .flat_map(|line| line.split('\t').skip(1).take(2))
            .flat_map(|side| side.split(','))
            .filter(|k| !cases.contains(k))
            .collect::<BTreeSet<_>>();
        assert_eq!(links.len(), 9);
        let mut seen = BTreeSet::new();
        for path in std::env::split_paths(&list) {
            input::read(&path, |r| {
                let id = r["id"].as_str().unwrap();
                if std::env::var_os("SEMANTIC_LINKS").is_some() {
                    if !links.contains(id) {
                        return;
                    }
                } else if std::env::var_os("SEMANTIC_CONTROLS").is_some() {
                    if !id.starts_with("CONTROL.")
                        && !id.starts_with("EDITION.")
                        && !id.starts_with("MINT.")
                    {
                        return;
                    }
                } else if !cases.contains(id)
                    && !id.starts_with("KERNEL.")
                    && !id.starts_with("REBATE.")
                    && !id.starts_with("PROVISIONAL.")
                {
                    return;
                }
                assert!(seen.insert(id.to_owned()));
                verify(&format!("WITNESS.{id}"), "OBSERVER", || {
                    for (i, b) in r["blocks"].as_array().unwrap().iter().enumerate() {
                        if let Some(stage) = b.get("stage") {
                            assert_eq!(b["outcome"], "REJECT");
                            note(format!("ADMISSION {stage}"));
                        } else {
                            observe(&c, b, fault::ReadFailure::at(id, i))
                        }
                    }
                });
            });
        }
        assert!(!seen.is_empty());
    } else {
        let a = account("observer");
        let to = addr(&account("observer receiver"));
        let p = fund(&c.parent(900000), addr(&a), common::START);
        for (i, amount) in [2, 101].into_iter().enumerate() {
            verify(&format!("SAMPLE.WITNESS.{i}"), "BLOCK", || {
                let tx = signed(
                    2,
                    &[&a],
                    &[],
                    zhu(1000000),
                    0,
                    NOW - 1,
                    vec![common::pay(to, field::Amount::mei(amount))],
                );
                let block = c.candidate(&p, &[tx]);
                let (parent, tape) = observer::observe(p.clone());
                let out = c.run(&parent, &block);
                assert_eq!(out.is_ok(), i == 0);
                note(format!(
                    "OBSERVED {}",
                    json!({"input":describe(&block),"events":tape.take(),
                    "outcome":if out.is_ok(){"ACCEPT"}else{"REJECT"}})
                ));
            });
        }
    }
    finish()
}
