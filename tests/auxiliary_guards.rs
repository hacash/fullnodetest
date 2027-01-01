//! Direct child assertions for non-catalog inputs, with an independent
//! coinbase paying for the signed probe. See scripts/semantic-guards.py.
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

use field::Address;
use s::*;
use serde_json::Value;
use validation::{Gate, V};

fn result(c: &Chain, row: &Value) -> Snap {
    let packet = &row["block"];
    let block = c
        .engine
        .decode_block(sys::Bytes::from_vec(input::bytes(&packet["wire"])))
        .unwrap();
    assert_eq!(hex::encode(block.hash().as_ref()), packet["hash"]);
    let (p, mut state) = input::restore(c, packet, block.block().header.prev_hash, None);
    let product = c
        .engine
        .execute_block(p.clone(), &block, &c.engine.cap_strict());
    let tip = match product {
        Ok(accepted) => {
            assert_eq!(packet["outcome"], "ACCEPT");
            input::project(packet, &mut state);
            assert_eq!(accepted.snapshot.bind().block_hash, block.hash());
            accepted.snapshot
        }
        Err(error) => {
            assert_eq!(packet["outcome"], "REJECT");
            assert_eq!(packet["error"], format!("{error:?}"));
            p
        }
    };
    assert_eq!(publication::materialize(&tip), state);
    assert_eq!(publication::digest(&state), row["proof"]["base"]);
    tip
}

fn submit(c: &Chain, actor: &sys::Account, p: &Snap, plan: &Value) {
    let h = p.bind().height + 1;
    let time = V.max(300 * h.saturating_sub(738654) + 40 * 10800 + 1);
    let gate = Gate::new(c.miner, h, time - 300, time, time + 1);
    let bound = gate.bind(p);
    assert_eq!(zbal(&bound, addr(actor)), 0);
    let mut targets = vec![];
    if let Some(extra) = plan["targets"].as_array() {
        targets.push(addr(actor));
        for key in extra {
            targets.push(Address::from(
                <[u8; 21]>::try_from(input::bytes(key)).unwrap(),
            ));
        }
    }
    let pieces = plan["programs"].as_array().unwrap();
    assert!(!pieces.is_empty());
    for (part, group) in pieces.iter().enumerate() {
        let variants = group.as_array().unwrap();
        assert!(variants.len() >= 2);
        for (i, program) in variants.iter().enumerate() {
            let tx = signed(
                3,
                &[actor],
                &targets,
                zhu(100_000),
                99,
                time - 1,
                vec![maincall(input::bytes(program))],
            );
            let b = gate.build(c.miner, &[tx]);
            let out = gate.admit(c, &bound, &b);
            note(format!(
                "part={part} variant={i} error={:?}",
                out.as_ref().err()
            ));
            if i == 0 {
                assert!(out.is_ok(), "{:?}", out.err());
            } else {
                let msg = out.err().expect("a changed assertion must refuse");
                assert!(msg.contains("ThrowAbort(652)"), "{msg}");
            }
        }
    }
}

#[test]
fn signed_controls() {
    let actor = account("auxiliary guard author");
    let c = Chain::new(addr(&actor));
    if let Some(file) = std::env::var_os("SEMANTIC_AUXILIARY_PLAN") {
        let mut count = 0;
        input::read(std::path::Path::new(&file), |row| {
            let tag = &row["proof"];
            let key = tag["id"].as_str().unwrap();
            verify(&format!("PORTFOLIO.{key}"), "BLOCK", || {
                let p = result(&c, &row);
                note(format!("GUARD {tag}"));
                submit(&c, &actor, &p, &row);
            });
            count += 1;
        });
        assert!(count > 0);
    } else {
        // The hand-built pair checks true and false on the same funded parent.
        verify("SAMPLE.AUXILIARY", "BLOCK", || {
            use vmwire::rt::Bytecode::{AST, END, PFALSE, PTRUE};
            let code = |x| hex::encode([x, AST as u8, END as u8]);
            let plan = serde_json::json!({"programs":[[code(PTRUE as u8),code(PFALSE as u8)]]});
            submit(&c, &actor, &c.parent(900_000), &plan);
        });
    }
    finish()
}
