use crate::{input, meter, observer, s::*};
use base::types::TxProtocol;
use field::{Address, Encode, Fold64};
use serde_json::{Value as Json, json};
use std::{collections::BTreeSet, path::Path};
use vmwire::rt::{Bytecode::*, Value, ValueTy};

macro_rules! bc { ($($code:expr),* $(,)?)=>{vec![$($code as u8),*]} }

fn address(value: &Json) -> Address {
    Address::from(<[u8; 21]>::try_from(input::bytes(value)).unwrap())
}

fn number(value: &Json) -> u8 {
    value.as_u64().unwrap().try_into().unwrap()
}

/// Re-execute the archived packet without journaling an extra copy. The
/// chosen tip must match every recorded key, including the producing bind.
fn tip(c: &Chain, source: &Json) -> Snap {
    let original = c
        .engine
        .decode_block(sys::Bytes::from_vec(input::bytes(&source["wire"])))
        .unwrap();
    assert_eq!(hex::encode(original.hash().as_ref()), source["hash"]);
    let (p, mut state) = input::restore(c, source, original.block().header.prev_hash, None);
    let result = c
        .engine
        .execute_block(p.clone(), &original, &c.engine.cap_strict());
    let snap = if source["outcome"] == "ACCEPT" {
        let child = result.unwrap().snapshot;
        assert_eq!(child.bind().block_hash, original.hash());
        input::project(source, &mut state);
        child
    } else {
        let err = result.err().expect("source must refuse");
        assert_eq!(format!("{err:?}"), source["error"]);
        p
    };
    assert_eq!(publication::materialize(&snap), state);
    snap
}

fn expected(q: &Json) -> (Value, ValueTy) {
    match q["type"].as_str().unwrap() {
        "U8" => (Value::U8(number(&q["value"])), ValueTy::U8),
        "U16" => (
            Value::U16(q["value"].as_u64().unwrap().try_into().unwrap()),
            ValueTy::U16,
        ),
        "U32" => (
            Value::U32(q["value"].as_u64().unwrap().try_into().unwrap()),
            ValueTy::U32,
        ),
        "U64" => (Value::U64(q["value"].as_u64().unwrap()), ValueTy::U64),
        "Bool" => (Value::Bool(q["value"].as_bool().unwrap()), ValueTy::Bool),
        _ => panic!("{q}"),
    }
}

fn compile(
    who: Address,
    actions: &[Json],
    bad: Option<usize>,
    wrong_type: bool,
) -> (Vec<Address>, Vec<u8>, Vec<usize>) {
    let mut addrs = vec![who];
    let mut code = Vec::new();
    let mut asserts = Vec::new();
    for (i, q) in actions.iter().enumerate() {
        let target = address(&q["to"]);
        match q["op"].as_str().unwrap() {
            "balance" => {
                let mut bytes = target.as_bytes().to_vec();
                bytes.extend(
                    Fold64::from(q["serial"].as_u64().unwrap())
                        .unwrap()
                        .encode(),
                );
                code.extend(bc![PBUF, bytes.len()]);
                code.extend(bytes);
                code.extend(bc![ACTVIEW, 3]);
            }
            kind @ ("read" | "invoke") => {
                if !addrs.contains(&target) {
                    addrs.push(target);
                }
                let n = addrs.iter().position(|a| a == &target).unwrap();
                if q["arg"].is_null() {
                    code.push(PNIL as u8);
                } else if q["arg"] == 256 {
                    code.extend(bc![PU16, 1, 0]);
                } else {
                    code.extend(bc![PU8, number(&q["arg"])]);
                }
                code.extend(bc![
                    if kind == "read" { CALLEXTVIEW } else { CALLEXT },
                    n,
                    0,
                    0,
                    0,
                    number(&q["selector"])
                ]);
            }
            other => panic!("{other}"),
        }
        if q["stop"].is_string() {
            assert_eq!(actions.len(), 1);
            code.push(POP as u8);
            continue;
        }
        let (v, ty) = expected(q);
        let altered = wrong_type && bad == Some(i);
        let tested = match (ty, altered) {
            (ValueTy::U8, true) => ValueTy::U16,
            (_, true) => ValueTy::U8,
            _ => ty,
        };
        code.extend(bc![DUP, TIS, tested, AST]);
        let type_at = code.len() - 1;
        let flip = !wrong_type && bad == Some(i);
        match v {
            Value::U8(n) => code.extend(bc![PU8, n ^ u8::from(flip)]),
            Value::U16(n) => {
                code.push(PU16 as u8);
                code.extend((n ^ u16::from(flip)).to_be_bytes());
            }
            Value::U32(n) => {
                code.extend(bc![PBUF, 4]);
                code.extend((n ^ u32::from(flip)).to_be_bytes());
                code.push(CU32 as u8);
            }
            Value::U64(n) => {
                code.extend(bc![PBUF, 8]);
                code.extend((n ^ u64::from(flip)).to_be_bytes());
                code.push(CU64 as u8);
            }
            Value::Bool(b) => code.push(if b ^ flip { PTRUE } else { PFALSE } as u8),
            _ => unreachable!(),
        }
        code.push(EQ as u8);
        asserts.push(if altered { type_at } else { code.len() });
        code.push(AST as u8);
    }
    code.push(END as u8);
    (addrs, code, asserts)
}

fn session(
    chain: &Chain,
    p: &Snap,
    payer: &sys::Account,
    adjudicator: Address,
    queries: &[Json],
    bad: Option<usize>,
    wrong_type: bool,
) {
    let (addrs, program, positions) = compile(addr(payer), queries, bad, wrong_type);
    let transfer = Act::TransferHacTo(protocol::transfer::TransferHacTo::new(
        field::AddrOrPtr::Addr(adjudicator),
        zhu(1),
    ));
    let list = if addrs.len() > 1 { &addrs[..] } else { &[] };
    let tx = signed(
        3,
        &[payer],
        list,
        zhu(10_000),
        57,
        NOW - 5,
        vec![maincall(program.clone()), transfer],
    );
    let signed_block = chain.candidate(p, std::slice::from_ref(&tx));
    let (observed, tape) = observer::observe(p.clone());
    let result = chain.run(&observed, &signed_block);
    let report = meter::trace(chain, p, std::slice::from_ref(&tx), 0);
    let frame = report.frames.first().unwrap_or_else(|| {
        panic!(
            "missing main frame {:?} {:?}",
            report.error,
            result.as_ref().err()
        )
    });
    let values = frame
        .sites
        .iter()
        .map(|site| site.resumed.as_ref().and_then(|s| s.last()).cloned())
        .collect::<Vec<_>>();
    let coinbase = signed_block.block().txs[0].id();
    let policy = mainnet::params::address_policy();
    let [signature] = tx.tx().signs() else {
        panic!("expected one signature")
    };
    let signer = base::types::sign_address(signature, &policy).unwrap();
    assert_eq!(signer, addr(payer));
    let measured = values.iter().map(|v| format!("{v:?}")).collect::<Vec<_>>();
    note(format!(
        "RUN {}",
        json!({
            "bad":bad, "type_error":wrong_type, "input":hex::encode(&program),
            "coinbase":hex::encode(coinbase.as_ref()), "txid":hex::encode(tx.id().as_ref()),
            "signer":hex::encode(signer.as_ref()), "pc":frame.stopped_pc, "actual":measured,
            "cost":report.cost, "error":report.error.as_ref().map(|e|&e.msg), "events":tape.take()
        })
    ));
    assert_eq!(frame.code, program);
    assert_eq!(
        values.len(),
        bad.map_or(queries.len(), |x| x + 1),
        "{report:?}"
    );
    if let Some(stop) = queries[0]["stop"].as_str() {
        assert_eq!(values, [None]);
        let err = result.err().expect("fault control must refuse");
        assert_eq!(err, report.error.unwrap().msg);
        assert!(err.contains(stop), "{stop} vs {err}");
        return;
    }
    for (q, actual) in queries.iter().zip(values) {
        assert_eq!(Some(expected(q).0), actual, "{q}");
    }
    assert_eq!(zbal(p, adjudicator), 0);
    if let Some(idx) = bad {
        let err = result.err().expect("bad literal must refuse");
        assert_eq!(err, report.error.unwrap().msg);
        assert_eq!(frame.stopped_pc, positions[idx] + 1, "{err}");
        assert!(err.contains("VM return failed"), "{err}");
    } else {
        let child = result.unwrap().snapshot;
        assert!(report.error.is_none());
        assert_eq!(frame.stopped_pc, program.len());
        assert_eq!(zbal(&child, adjudicator), 1);
    }
}

#[test]
fn signed_postconditions() {
    let auditor = account("HVM postcondition auditor");
    let recipient = addr(&account("HVM postcondition marker"));
    let issuer = account("contract issuer P");
    let chain = Chain::new(addr(&auditor));
    let mut ids = BTreeSet::new();
    let mut one = |request: Json| {
        let name = request["id"].as_str().unwrap();
        let id = format!("PROBE.{name}");
        assert!(ids.insert(id.clone()));
        verify(&id, "BLOCK", || {
            let meta = &request["meta"];
            note(format!("PROBE {meta}"));
            let state = if name == "fixture" {
                chain.parent(900000)
            } else {
                tip(&chain, &request["source"])
            };
            let actor = if meta["issuer"] == true {
                &issuer
            } else {
                &auditor
            };
            let predicates = meta["checks"].as_array().unwrap();
            assert!(!predicates.is_empty());
            session(&chain, &state, actor, recipient, predicates, None, false);
            for i in 0..predicates.len() {
                session(&chain, &state, actor, recipient, predicates, Some(i), false);
                if predicates[i]["op"] != "balance" {
                    session(&chain, &state, actor, recipient, predicates, Some(i), true);
                }
            }
            if let Some(stops) = meta["stops"].as_array() {
                for issue in stops {
                    session(
                        &chain,
                        &state,
                        actor,
                        recipient,
                        std::slice::from_ref(issue),
                        None,
                        false,
                    );
                }
            }
        });
    };
    if let Some(path) = std::env::var_os("SEMANTIC_PROBE_PLAN") {
        input::read(Path::new(&path), &mut one);
    } else {
        one(json!({"id":"fixture","meta":{"issuer":false,"checks":[{
            "name":"marker","to":hex::encode(recipient.as_bytes()),"op":"balance","serial":1,"type":"U64","value":0
        }]}}));
    }
    assert!(!ids.is_empty());
    finish()
}
