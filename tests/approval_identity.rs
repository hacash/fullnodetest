//! Signed experiments on test contracts whose alternative implementations
//! have identical bodies. A separate deployment adds distinguishing code.
//! Every later business transaction uses its original signed bytes.
#[path = "semantic/meter.rs"]
mod meter;
#[path = "semantic/support.rs"]
mod s;
use base::types::TxProtocol;
use field::BytesW2;
use mainnet::MainnetAction as Action;
use s::*;
use serde_json::Value;
use std::{
    io::{BufRead, BufReader},
    path::PathBuf,
};
use vmwire::rt::{
    Bytecode::*, CodeStuff, ContractAbstCallList, ContractAddress, ContractSto, ContractUserFunc,
    ContractUserFuncList, FuncArgvTypes, ValueTy,
};

macro_rules! code { ($($b:expr),* $(,)?) => {vec![$($b as u8),*]} }
const MARKER: u8 = 250;
const GETTER: u8 = 251;

fn octet(x: &Value) -> u8 {
    u8::try_from(x.as_u64().unwrap()).unwrap()
}

fn as_bytes(x: &Value) -> Vec<u8> {
    hex::decode(x.as_str().unwrap()).unwrap()
}

fn getter(sign: u8) -> ContractUserFunc {
    ContractUserFunc {
        sign: [0, 0, 0, GETTER].into(),
        fncnf: [128].into(),
        pmdf: FuncArgvTypes::from_types(Some(ValueTy::U8), vec![]).unwrap(),
        code_stuff: CodeStuff {
            conf: Default::default(),
            data: BytesW2::from(code![PU8, MARKER + sign - 1, SGET, RET]).unwrap(),
        },
        ..Default::default()
    }
}

fn hook_code(id: u8, body: &[u8]) -> Vec<u8> {
    // Separate keys preserve both decisions when two successful edits in
    // the very same block select different approval methods on one instance.
    let key = MARKER + id - 1;
    let mut probe = code![PU8, key, PU8, id, SPUT, PU8, key, SGET, PU8, id, EQ, AST];
    probe.extend_from_slice(body);
    probe
}

fn prepare(sto: &mut ContractSto, nonce: u8, job: &Value) -> bool {
    let mut users = sto.userfuncs.as_list().to_vec();
    if job["kind"] == "GJ" {
        if nonce != octet(&job["owner"]) {
            return false;
        }
        let mut hooks = sto.abstcalls.as_list().to_vec();
        let mut seen = vec![];
        for hook in &mut hooks {
            let sign = hook.sign[0];
            if matches!(sign, 1 | 2) {
                seen.push(sign);
                let original = hook.code_stuff.data.as_ref();
                let data = hook_code(sign, original);
                hook.code_stuff.data = BytesW2::from(data).unwrap();
            }
        }
        seen.sort();
        assert_eq!(seen, [1, 2]);
        sto.abstcalls = ContractAbstCallList::from(hooks).unwrap();
        assert!(users.iter().all(|u| u.sign[3] != GETTER));
        users.push(getter(octet(&job["selector"])));
    } else {
        let alternatives = job["alternatives"].as_array().unwrap();
        if !alternatives.iter().any(|a| octet(a) == nonce) {
            return false;
        }
        assert_ne!(nonce, octet(&job["owner"]));
        let selector = octet(&job["selector"]);
        let function = users.iter_mut().find(|f| f.sign[3] == selector).unwrap();
        let mut data = code![PU8, nonce, PU8, nonce, EQ, AST];
        data.extend_from_slice(function.code_stuff.data.as_ref());
        function.code_stuff.data = BytesW2::from(data).unwrap();
    }
    sto.userfuncs = ContractUserFuncList::from(users).unwrap();
    true
}

// Rebuild only the fixture's deployment transactions. Updated storage prices
// follow the signed fixture tariff and every change has a fresh signature.
fn deployments(txs: &mut [Tx], job: &Value) {
    let payer = account("contract issuer P");
    let mut altered = 0;
    for tx in txs {
        let mut actions = tx.tx().actions().to_vec();
        let mut touched = false;
        for act in &mut actions {
            if let Action::ContractDeploy(deploy) = act {
                let nonce = u8::try_from(deploy.nonce.uint()).unwrap();
                if prepare(&mut deploy.contract, nonce, job) {
                    touched = true;
                    altered += 1;
                    deploy.protocol_cost = zhu((deploy.contract.size() as u64 + 64) * 5_000_000);
                }
            }
        }
        if touched {
            assert_eq!(tx.tx().main(), addr(&payer));
            *tx = signed(
                3,
                &[&payer],
                &[],
                zhu(10000),
                99,
                tx.tx().timestamp().value(),
                actions,
            );
        }
    }
    assert_eq!(
        altered,
        if job["kind"] == "GJ" {
            1
        } else {
            job["alternatives"].as_array().unwrap().len()
        }
    );
}

fn check_marker(chain: &Chain, parent: &Snap, job: &Value) {
    let payer = account("contract issuer P");
    let nonce = u32::from(octet(&job["owner"]));
    let owner = ContractAddress::calculate(
        &addr(&payer),
        &nonce.into(),
        &mainnet::params::address_policy(),
    )
    .unwrap();
    let yes = octet(&job["selector"]);
    for claim in [yes, 3 - yes] {
        let tx = signed(
            3,
            &[&payer],
            &[addr(&payer), owner.to_addr()],
            zhu(10000),
            57,
            NOW - 2,
            vec![maincall(code![
                PNIL,
                CALLEXTVIEW,
                1,
                0,
                0,
                0,
                GETTER,
                PU8,
                claim,
                EQ,
                AST,
                END
            ])],
        );
        let outcome = chain.block(parent, &[tx]);
        if claim == yes {
            outcome.unwrap();
        } else {
            assert!(outcome.err().unwrap().contains("ThrowAbort"));
        }
    }
}

fn run(job: &Value) {
    let deploy = Chain::new(addr(&account("deployment miner")));
    let c = Chain::new(addr(&account("contract miner M")));
    let opening = job["opening"].as_object().unwrap();
    let mut p = deploy.parent(899999);
    for (key, v) in opening {
        p = set(&p, &hex::decode(key).unwrap(), as_bytes(v));
    }
    assert_eq!(s::publication::materialize(&p).len(), opening.len());
    let sequence = job["history"].as_array().unwrap();
    let last = sequence.len() - 1;
    let slot = usize::from(octet(&job["slot"])) - 1;
    for (i, wire) in sequence.iter().enumerate() {
        let chain = if i == 0 { &deploy } else { &c };
        let b = chain
            .engine
            .decode_block(sys::Bytes::from_vec(as_bytes(wire)))
            .unwrap();
        let mut txs = b.block().txs[1..].to_vec();
        assert_eq!(p.bind().height + 1, b.block().header.height);
        if i == 0 {
            deployments(&mut txs, job)
        } else {
            for (key, value) in job["funding"][i - 1].as_object().unwrap() {
                assert!(key.starts_with("0b"));
                p = set(&p, &hex::decode(key).unwrap(), as_bytes(value));
            }
        }
        let outcome = chain.block(&p, &txs);
        if i < last {
            p = outcome.expect("signed prefix");
            continue;
        }
        assert_eq!(hex::encode(txs[slot].bytes()), job["target"]);
        if job["decision"] == "ACCEPT" {
            let head = outcome.as_ref().expect("published terminal");
            if job["kind"] == "GJ" {
                check_marker(chain, head, job)
            }
        } else {
            assert_eq!(job["decision"], "REJECT");
            assert!(outcome.is_err(), "terminal refusal");
        }
        let trace = meter::trace(chain, &p, &txs, slot);
        let original = as_bytes(&job["body"]);
        if job["kind"] == "GJ" {
            assert_eq!(
                trace.frames[0].code,
                hook_code(octet(&job["selector"]), &original)
            );
        } else {
            for point in job["sites"].as_array().unwrap() {
                let n = point["child"].as_u64().unwrap() as usize;
                assert_eq!(trace.frames[n].code, original);
            }
        }
    }
}

#[test]
#[ignore = "requires a plan bound to the archived signed transactions"]
fn labelled_dispatch() {
    let path = PathBuf::from(std::env::var_os("SEMANTIC_IDENTITY_PLAN").expect("identity plan"));
    let mut count = 0;
    for line in BufReader::new(std::fs::File::open(path).unwrap()).lines() {
        let req: Value = serde_json::from_str(&line.unwrap()).unwrap();
        verify(req["id"].as_str().unwrap(), "BLOCK", || run(&req));
        count += 1;
    }
    assert_eq!(count, 86);
    finish();
}
