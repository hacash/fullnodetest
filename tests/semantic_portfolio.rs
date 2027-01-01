//! Signed public assertions derived from openings, actions and surviving
//! events. The probe pays its own costs from a separate coinbase and touches
//! no balance being queried. Each false sibling changes one expected count.
#[path = "semantic/ledger/common.rs"]
mod common;
#[path = "semantic/fault.rs"]
mod fault;
#[path = "semantic/input.rs"]
#[allow(dead_code)]
mod input;
#[path = "semantic/support.rs"]
mod s;
#[path = "semantic/ledger/validation.rs"]
mod validation;
use field::{Encode, Fold64};
use s::*;
use serde_json::{Value, json};
use std::io::{BufRead, BufReader};
use std::process::{Command, Stdio};
use validation::{Gate, V};
use vmwire::rt::Bytecode::*;

enum Clause {
    Table(Vec<u8>),
    Coin(Vec<u8>, Vec<u8>),
}

fn clauses(items: &Value) -> Vec<Clause> {
    let mut result = Vec::new();
    for row in items.as_array().unwrap() {
        let owner = input::bytes(&row[0]);
        assert_eq!(owner.len(), 21);
        let pairs = row[1].as_array().unwrap();
        for group in pairs.chunks(12) {
            let mut v = owner.clone();
            v.push(group.len() as u8);
            for pair in group {
                for item in pair.as_array().unwrap() {
                    v.extend(Fold64::from(item.as_u64().unwrap()).unwrap().encode());
                }
            }
            assert!(v.len() < 255);
            result.push(Clause::Table(v))
        }
        if let Some(value) = row.get(2) {
            result.push(Clause::Coin(owner, input::bytes(value)));
        }
    }
    result
}

fn assertions(items: &[Clause], wrong: bool) -> Vec<u8> {
    let mut code = Vec::new();
    for (i, clause) in items.iter().enumerate() {
        let flip = wrong && i + 1 == items.len();
        match clause {
            Clause::Table(request) => {
                code.extend([PBUF as u8, request.len() as u8]);
                code.extend(request);
                // The leading width bits in the Fold64 are unchanged.
                if flip {
                    *code.last_mut().unwrap() ^= 1;
                }
                code.extend([ACTVIEW as u8, 5, AST as u8]);
            }
            Clause::Coin(owner, coin) => {
                code.extend([PBUF as u8, 21]);
                code.extend(owner);
                code.extend([ACTVIEW as u8, 1, PBUF as u8, coin.len() as u8]);
                code.extend(coin);
                if flip {
                    *code.last_mut().unwrap() ^= 1;
                }
                code.extend([EQ as u8, AST as u8]);
            }
        }
    }
    code.push(END as u8);
    code
}

fn pairs(c: &Chain, p: &Snap, who: &sys::Account, items: &Value) {
    let h = p.bind().height + 1;
    let time = V.max(300 * h.saturating_sub(738654) + 40 * 10800 + 1);
    let g = Gate::new(c.miner, h, time - 300, time, time + 1);
    let p = g.bind(p);
    let parts = clauses(items);
    assert!(!parts.is_empty());
    assert_eq!(zbal(&p, addr(who)), 0);
    for (piece, items) in parts.chunks(24).enumerate() {
        for wrong in [false, true] {
            let program = assertions(items, wrong);
            let tx = signed(
                3,
                &[who],
                &[],
                zhu(100_000),
                99,
                time - 1,
                vec![maincall(program)],
            );
            let block = g.build(c.miner, &[tx]);
            let out = g.admit(c, &p, &block);
            note(format!(
                "chunk={piece} wrong={wrong} clauses={} error={:?}",
                items.len(),
                out.as_ref().err()
            ));
            if wrong {
                let msg = out.err().expect("wrong portfolio accepted");
                assert!(msg.contains("ThrowAbort(652)"), "{msg}");
            } else {
                let s = out.unwrap().snapshot;
                assert!(
                    base::CoreStateRead::wrap(&reader(&s))
                        .balance_hac(&addr(who))
                        .unwrap()
                        .is_positive()
                );
            }
        }
    }
}

fn stage(c: &Chain, row: &Value) -> Snap {
    let b = &row["block"];
    let hash = if b.get("stage").is_some() {
        field::Hash::default()
    } else {
        c.engine
            .decode_block(sys::Bytes::from_vec(input::bytes(&b["wire"])))
            .unwrap()
            .block()
            .header
            .prev_hash
    };
    let (p, _) = input::restore(c, b, hash, None);
    let mut p = p;
    if b.get("stage").is_none() {
        let block = c
            .engine
            .decode_block(sys::Bytes::from_vec(input::bytes(&b["wire"])))
            .unwrap();
        let parent = if row["id"] == "DIA-032" && row["ordinal"] == 0 {
            fault::interrupted(&p).0
        } else {
            p.clone()
        };
        match c
            .engine
            .execute_block(parent, &block, &c.engine.cap_strict())
        {
            Ok(product) => {
                assert_eq!(b["outcome"], "ACCEPT");
                p = product.snapshot;
            }
            Err(e) => {
                assert_eq!(b["outcome"], "REJECT");
                assert_eq!(b["error"], format!("{e:?}"));
            }
        }
    }
    assert_eq!(
        s::publication::digest(&s::publication::materialize(&p)),
        row["base"]
    );
    p
}

#[test]
fn portfolio_guards() {
    let who = account("portfolio verifier coinbase");
    let c = Chain::new(addr(&who));
    if let Some(folder) = std::env::var_os("SEMANTIC_PORTFOLIO") {
        let mut child = Command::new("python3")
            .args(["-B", "tests/semantic/evidence/portfolio.py", "--emit"])
            .arg(folder)
            .current_dir(env!("CARGO_MANIFEST_DIR"))
            .env_remove("PYTHONOPTIMIZE")
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let mut count = 0;
        for line in BufReader::new(child.stdout.take().unwrap()).lines() {
            let mut row: Value = serde_json::from_str(&line.unwrap()).unwrap();
            let id = format!("PORTFOLIO.{}", row["id"].as_str().unwrap());
            verify(&id, "BLOCK", || {
                let p = stage(&c, &row);
                row.as_object_mut().unwrap().remove("block");
                note(format!("GUARD {row}"));
                pairs(&c, &p, &who, &row["items"]);
            });
            count += 1;
        }
        assert!(child.wait().unwrap().success());
        assert_eq!(count, 5212);
    } else {
        let a = addr(&account("neutral held asset"));
        let p = fund(&c.parent(900000), a, 3 * common::ONE);
        let tests = json!([[
            hex::encode(a.as_ref()),
            [[1, 3 * common::ONE], [2, 0], [3, 0], [1025, 0]],
            "000000000000000000000000f80103"
        ]]);
        verify("SAMPLE.PORTFOLIO", "BLOCK", || pairs(&c, &p, &who, &tests));
    }
    finish()
}
