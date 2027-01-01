//! Additional admission check with real signed transaction bytes. Rebuild only
//! the enclosing header for detached strict-execution candidates. A synthetic
//! predecessor supplies time and target history. No peer or database import.
#[path = "semantic/ledger/common.rs"]
mod common;
#[path = "semantic/fault.rs"]
mod fault;
#[path = "semantic/support.rs"]
mod s;
#[path = "semantic/settlement.rs"]
mod settlement;
#[path = "semantic/ledger/validation.rs"]
mod validation;
use base::types::TxProtocol;
use field::{Decode, DiamondSmelt, Encode, Hash};
use s::*;
use serde_json::{Value, json};
use std::path::Path;
use validation::{Gate, build};
#[path = "semantic/input.rs"]
mod input;
use input::{bytes, project, restore};

fn same_refusal(b: &Value, error: &str) {
    let text = b["error"].as_str().unwrap();
    let escaped = format!("msg: {error:?}, extra_class:");
    assert!(
        text.contains(&escaped),
        "first refusal differs. {text} / {error}"
    );
}

// Re-execute the original, unmodified block with the optional event
// collector disabled. Admission-only refusals have no execution step.
fn quiet(c: &Chain, b: &Value, failed_read: Option<fault::ReadFailure>) {
    let block = c
        .engine
        .decode_block(sys::Bytes::from_vec(bytes(&b["wire"])))
        .unwrap();
    assert_eq!(hex::encode(block.hash().as_ref()), b["hash"]);
    let (p, mut expected) = restore(c, b, block.block().header.prev_hash, failed_read);
    let result = c.run(&p, &block);
    if b["outcome"] == "REJECT" {
        return same_refusal(
            b,
            &result
                .err()
                .expect("silent execution unexpectedly succeeded"),
        );
    }
    let out = result.unwrap();
    assert!(out.step.receipts().is_none());
    project(b, &mut expected);
    assert_eq!(s::publication::materialize(&out.snapshot), expected);
    if let Some(raw) = b["receipts"].as_str() {
        let priced = settlement::verify(&block, &hex::decode(raw).unwrap());
        note(format!("repriced {priced}"));
    }
}

fn observed(c: &Chain, b: &Value, failed_read: Option<fault::ReadFailure>) {
    use engine::{
        memstore::MemStorage,
        receipts::{BlockReceipts, GAS, ReceiptConfig},
    };
    let filtered = b["receipts"].as_str().and_then(|raw| {
        let saved = BlockReceipts::decode(&hex::decode(raw).unwrap()).unwrap();
        (!saved.features.any(GAS)).then(|| Chain {
            engine: engine::Engine::open(
                mainnet::Mainnet,
                MemStorage::with_receipts(Some(ReceiptConfig {
                    features: saved.features,
                    open_height: 0,
                    keep_blocks: 4096,
                })),
            )
            .unwrap(),
            miner: c.miner,
        })
    });
    let c = filtered.as_ref().unwrap_or(c);
    let block = c
        .engine
        .decode_block(sys::Bytes::from_vec(bytes(&b["wire"])))
        .unwrap();
    assert_eq!(hex::encode(block.hash().as_ref()), b["hash"]);
    let old = block.block();
    let h = old.header.height;
    assert_eq!(h, b["height"].as_u64().unwrap());
    let timestamp = old.header.timestamp.value();
    let mut t = timestamp;
    for tx in old.txs.iter().skip(1) {
        t = t.max(tx.tx().timestamp().value());
    }
    // A very distant synthetic future height still needs a nonnegative
    // activation time for the easiest target.
    t = t.max(300 * h.saturating_sub(738654) + 40 * 10800 + 1);
    let g = Gate::new(c.miner, h, t - 300, t, t + 1);
    let (p, mut opening) = restore(c, b, g.parent.hash(), failed_read);
    let rebuilt = build(h, g.parent.hash(), t, &old.txs, Some(old.header.mrkl_root));
    assert_eq!(rebuilt.bytes()[89..], block.bytes()[89..]);
    let out = g.admit(c, &p, &rebuilt);
    if t != timestamp {
        note(format!("enclosing timestamp {timestamp} -> {t}"))
    }
    if b["outcome"] == "REJECT" {
        let error = out.err().expect("admission replay unexpectedly succeeded");
        return same_refusal(b, &error);
    }
    assert_eq!(b["outcome"], "ACCEPT");
    let out = out.unwrap();
    let a = out.step.receipts().unwrap();
    let gas: Vec<_> = a
        .transactions
        .iter()
        .map(|r| [r.gas_used, r.gas_charged])
        .collect();
    assert_eq!(json!(gas), b["gas"]);
    project(b, &mut opening);
    let mut reference_receipts = bytes(&b["receipts"]);
    // A minted diamond binds its birth hash. Above the first activation
    // its gene is also a function of this hash and, later, of the gross bid.
    // Derive both before looking at any of the replayed application rows.
    for tx in old.txs.iter().skip(1) {
        for act in tx.tx().actions() {
            let Act::HacdMint(proof) = act else { continue };
            let hooks = mainnet::MainnetHooks::<Act>::live(mainnet_exec_params::mint_params());
            let verdict = chain::AdmissionHooks::after_execute(
                &hooks,
                &chain::AdmissionBlock::unbound(rebuilt.clone()),
                &reader(&out.snapshot),
                &reader(&p),
                false,
                t,
            )
            .unwrap();
            assert!(matches!(verdict, chain::AdmissionDecision::Accept));
            let mut born = DiamondSmelt::decode(
                &opening[&vec![2]],
                mainnet::params::address_policy().context(),
            )
            .unwrap()
            .0;
            assert_eq!(born.born_hash, block.hash());
            assert_eq!(born.number, proof.d.number);
            assert_eq!(born.diamond, proof.d.diamond);
            let named = base::corestate::diamond_smelt_key(&born.diamond).to_vec();
            assert_eq!(&opening[&named], &born.encode());
            born.born_hash = rebuilt.hash();
            if born.number.uint() > 40000 {
                let d = &proof.d;
                let round = mainnet::diamond::DiamondRound {
                    number: d.number,
                    prev_hash: d.prev_hash,
                };
                let (_, q) = round.hashes(d.address, d.nonce, d.custom_message);
                let expected = |hash: Hash| {
                    let mut mixed = [q.as_slice(), hash.as_ref()].concat();
                    if d.number.uint() > 41000 {
                        mixed.extend(tx.tx().fee().encode())
                    }
                    Hash::from(sys::calculate_hash(mixed))
                };
                assert_eq!(born.life_gene, expected(block.hash()));
                let prior = born.life_gene;
                born.life_gene = expected(rebuilt.hash());
                let hits = reference_receipts
                    .windows(32)
                    .enumerate()
                    .filter_map(|(i, x)| (x == prior.as_ref()).then_some(i))
                    .collect::<Vec<_>>();
                assert_eq!(hits.len(), 1);
                reference_receipts[hits[0]..hits[0] + 32].copy_from_slice(born.life_gene.as_ref());
            }
            note(format!(
                "Recomputed birth record and receipt for {}",
                born.number.uint()
            ));
            opening.insert(named, born.encode());
            opening.insert(vec![2], born.encode());
        }
    }
    let actual = s::publication::materialize(&out.snapshot);
    if actual != opening {
        let changed = actual
            .keys()
            .chain(opening.keys())
            .filter(|k| actual.get(*k) != opening.get(*k))
            .map(hex::encode)
            .collect::<Vec<_>>();
        panic!("changed application keys with fresh header: {changed:?}");
    }
    // The outer receipt hash depends on the fresh header.
    let mut receipts = out.step.receipts().unwrap().as_ref().clone();
    receipts.block_hash = block.hash();
    assert_eq!(receipts.encode(), reference_receipts);
}

fn read_journal(c: &Chain, silent: &Chain, path: &Path) {
    let (mut checked, mut copies) = (0, 0);
    input::read(path, |row| {
        let id = row["id"].as_str().unwrap();
        for (i, b) in row["blocks"].as_array().unwrap().iter().enumerate() {
            if b.get("stage").is_some()
                || !b["wire"].is_string()
                || !b["publication"]["opening"].is_array()
            {
                continue;
            }
            let failed_read = fault::ReadFailure::at(id, i);
            let wire = b["wire"].as_str().unwrap();
            verify(&format!("Q.{id}.{i}"), "BLOCK", || {
                quiet(silent, b, failed_read)
            });
            copies += 1;
            // Preserve the original difficulty and header for archived births.
            if &wire[166..174] == "ffffffff"
                || (id.starts_with("BIRTHS.") && &wire[166..174] != "00000000")
            {
                continue;
            }
            assert_eq!(&wire[166..174], "00000000");
            verify(&format!("E.{id}.{i}"), "BLOCK", || {
                observed(c, b, failed_read)
            });
            checked += 1;
        }
    });
    eprintln!(
        "{} new headers and {copies} original receipt-free executions for {}",
        checked,
        path.display()
    );
}

#[test]
fn validate_envelopes() {
    let b = common::Book::new();
    let silent = Chain {
        engine: engine::Engine::open(
            mainnet::Mainnet,
            engine::memstore::MemStorage::with_receipts(None),
        )
        .unwrap(),
        miner: b.chain.miner,
    };
    if let Some(list) = std::env::var_os("SEMANTIC_JOURNALS") {
        for path in std::env::split_paths(&list) {
            read_journal(&b.chain, &silent, &path);
        }
    } else {
        let p = b.parent(900000);
        let tx = signed(
            2,
            &[&b.a],
            &[],
            zhu(10000),
            0,
            NOW - 1,
            vec![common::pay(b.bb, zhu(200))],
        );
        let block = b.chain.candidate(&p, &[tx]);
        let result = b.chain.run(&p, &block).unwrap();
        let opening = s::publication::materialize(&p)
            .into_iter()
            .map(|(k, v)| [hex::encode(k), hex::encode(v)])
            .collect::<Vec<_>>();
        let changes = result
            .step
            .delta()
            .changes()
            .iter()
            .map(|(k, v)| {
                json!([
                    hex::encode(k),
                    p.get(k).unwrap().map(hex::encode),
                    v.as_ref().map(hex::encode)
                ])
            })
            .collect::<Vec<_>>();
        let b1 = json!({"outcome":"ACCEPT","height":900000,"hash":hex::encode(block.hash().as_ref()),"wire":hex::encode(block.bytes().as_ref()),
                       "publication":{"opening":opening},"changes":changes,"gas":[[0,0],[0,0]],"receipts":hex::encode(result.step.receipts().unwrap().encode())});
        verify("E.smoke", "BLOCK", || observed(&b.chain, &b1, None));
        verify("Q.smoke", "BLOCK", || quiet(&silent, &b1, None));
    }
    finish()
}
