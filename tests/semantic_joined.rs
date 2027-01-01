//! Counterfactual batching of two adjacent graph moves. Preserve every
//! signed transaction byte. Keep one reward and test the entire state and
//! transaction receipts, including rollback when the last operation fails.
#[path = "semantic/ledger/common.rs"]
mod common;
#[path = "semantic/fault.rs"]
mod fault;
#[path = "semantic/input.rs"]
mod input;
#[path = "semantic/support.rs"]
mod s;
#[path = "semantic/ledger/validation.rs"]
mod validation;
use base::{corestate::balance_key, types::TxProtocol};
use engine::receipts::BlockReceipts;
use field::{Amount, Balance, BlockHeight, Decode, Encode};
use input::bytes;
use s::*;
use serde_json::Value;
use std::{collections::BTreeMap, sync::mpsc::sync_channel};
use validation::{Gate, build};

fn decode(c: &Chain, b: &Value) -> mainnet::BlockRef {
    let block = c
        .engine
        .decode_block(sys::Bytes::from_vec(bytes(&b["wire"])))
        .unwrap();
    assert_eq!(b["hash"], hex::encode(block.hash().as_ref()));
    block
}

fn join(c: &Chain, row: &Value) {
    let Some(key) = row["id"].as_str().unwrap().strip_prefix("ADJ.") else {
        return;
    };
    assert_eq!(row["status"], "MATCH");
    let source = row["blocks"].as_array().unwrap();
    let a = &source[0];
    let left = decode(c, a);
    let h = left.block().header.height;
    assert!((900000..910000).contains(&h));
    let author = left.block().txs[0].tx().main();
    let time = validation::V.max(left.block().header.timestamp.value());
    let gate = Gate::new(author, h, time - 300, time, time + 1);
    let (p, _) = input::restore(c, a, gate.parent.hash(), None);
    for (j, b) in source.iter().enumerate().skip(1) {
        verify(&format!("JOIN.{key}.{j}"), "BLOCK", || {
            assert_eq!(a["publication"]["after"], b["publication"]["before"]);
            let right = decode(c, b);
            let txs = &right.block().txs;
            assert_eq!(author, txs[0].tx().main());
            let mut all = left.block().txs.to_vec();
            all.extend_from_slice(&txs[1..]);
            let block = build(h, gate.parent.hash(), time, &all, None);
            assert_eq!(all.len(), block.block().txs.len());
            for (signed, merged) in all.iter().zip(block.block().txs.iter()) {
                assert_eq!(signed.bytes(), merged.bytes());
            }
            let actual = gate.admit(c, &p, &block);
            if let Some(rejected) = [a, b].into_iter().find(|s| s["outcome"] == "REJECT") {
                let error = actual.err().expect("batch accepted a refused prefix");
                if !rejected["error"]
                    .as_str()
                    .unwrap()
                    .contains(&format!("msg: {error:?},"))
                {
                    note(format!("DIFFERENT_REASON {error}"));
                }
                return;
            }
            let ok = actual.unwrap();
            let got = ok.step.receipts().unwrap();
            let one = BlockReceipts::decode(&bytes(&a["receipts"])).unwrap();
            let two = BlockReceipts::decode(&bytes(&b["receipts"])).unwrap();
            assert_eq!(
                got.transactions.len(),
                one.transactions.len() + two.transactions.len() - 1
            );
            assert_eq!(
                &got.transactions[1..one.transactions.len()],
                &one.transactions[1..]
            );
            assert_eq!(
                &got.transactions[one.transactions.len()..],
                &two.transactions[1..]
            );
            let mut expected: BTreeMap<_, _> = b["publication"]["opening"]
                .as_array()
                .unwrap()
                .iter()
                .map(|item| (bytes(&item[0]), bytes(&item[1])))
                .collect();
            input::project(b, &mut expected);
            // All profiles stay in the eight-HAC era. The same transactions
            // pay their original fees, only the second reward disappears.
            let miner = balance_key(&author).to_vec();
            let data = &expected[&miner];
            let (mut purse, size) =
                Balance::decode(data, mainnet::params::address_policy().context()).unwrap();
            assert_eq!(size, data.len());
            purse.hacash = purse.hacash.sub_exact(&Amount::mei(8)).unwrap();
            expected.insert(miner, purse.encode());
            for tx in &txs[1..] {
                let marker = [&[0x0a][..], tx.id().as_ref()].concat();
                assert_eq!(
                    expected.insert(marker, BlockHeight::from(h).encode()),
                    Some(BlockHeight::from(h + 1).encode())
                );
            }
            let state = s::publication::materialize(&ok.snapshot);
            if state != expected {
                for k in state.keys().chain(expected.keys()) {
                    assert_eq!(
                        state.get(k),
                        expected.get(k),
                        "different state at {}",
                        hex::encode(k)
                    );
                }
            }
        });
    }
}

#[test]
fn signed_batches() {
    let Some(path) = std::env::var_os("SEMANTIC_JOIN") else {
        let b = common::Book::new();
        let g = Gate::new(
            b.mm,
            900000,
            validation::V - 300,
            validation::V,
            validation::V + 1,
        );
        let p = g.bind(&b.parent(900000));
        verify("SAMPLE.JOIN", "BLOCK", || {
            let p1 = signed(
                2,
                &[&b.a],
                &[],
                zhu(10000),
                0,
                NOW - 2,
                vec![common::pay(b.bb, Amount::mei(5))],
            );
            for amount in [5, 6] {
                let p2 = signed(
                    3,
                    &[&b.witness],
                    &[],
                    zhu(10000),
                    99,
                    NOW - 1,
                    vec![
                        common::floor(b.bb, Amount::mei(amount), 0),
                        common::pay(b.cc, zhu(1)),
                    ],
                );
                let out = g.admit(&b.chain, &p, &g.build(b.mm, &[p1.clone(), p2]));
                if amount == 5 {
                    assert_eq!(zbal(&out.unwrap().snapshot, b.bb), 5 * common::ONE);
                } else {
                    assert!(out.is_err());
                    assert_eq!(zbal(&p, b.bb), 0);
                }
            }
        });
        finish();
        return;
    };
    let workers: usize = std::env::var("SEMANTIC_LANES")
        .unwrap_or_else(|_| "1".to_owned())
        .parse()
        .unwrap();
    assert!(workers > 0);
    std::thread::scope(|scope| {
        let mut senders = vec![];
        for _ in 0..workers {
            let (sender, receiver) = sync_channel(4);
            senders.push(sender);
            scope.spawn(move || {
                let c = Chain::new(addr(&account("merge independent parent")));
                for row in receiver {
                    join(&c, &row);
                }
                finish();
            });
        }
        let mut cursor = 0;
        for f in std::env::split_paths(&path) {
            input::read(&f, |row| {
                if row["id"].as_str().unwrap().starts_with("ADJ.") {
                    senders[cursor % workers].send(row).unwrap();
                    cursor += 1;
                }
            });
        }
        assert!(cursor > 0)
    })
}
