use crate::{input, meter, observer, s::*};
use base::types::TxProtocol;
use field::{Address, BytesW2, Encode};
use serde_json::{Value as Json, json};
use std::{collections::BTreeSet, path::Path};
use vmwire::rt::{
    Bytecode::*, CodeStuff, ContractAddress, ContractSto, ContractUserFunc, ContractUserFuncList,
    FuncArgvTypes, ValueTy,
};

macro_rules! bc { ($($code:expr),* $(,)?)=>{vec![$($code as u8),*]} }

fn replacement(n: u8, mut image: ContractSto) -> ContractSto {
    // Only rejected histories need a change to the payment path. Use the
    // original signed deployment as input, retaining all unaffected methods.
    let mut users = image.userfuncs.as_list().to_vec();
    let mut change = |index: usize, expr: Vec<u8>| {
        let mut code = bc![ALLOC, 1, PUT, 0];
        code.extend(expr);
        code.push(RET as u8);
        users[index - 1].code_stuff.data = BytesW2::from(code).unwrap();
    };
    match n {
        2 => change(1, bc![PU8, 255, PBUF, 2, 0, 1, CU16, ADD]),
        4 => {
            users[0].pmdf =
                FuncArgvTypes::from_types(Some(ValueTy::U16), vec![ValueTy::Bytes]).unwrap();
        }
        6 => {
            let mut expr = bc![PU8, 129, PBUF, 16];
            expr.extend(1u128.to_be_bytes());
            expr.extend(bc![CU128, BSHR]);
            change(1, expr)
        }
        8 => change(1, bc![PU8, 11, GET0, P2, BYTE, PTRUE, CU8, FIN3, 1]),
        9 => change(2, bc![GET0, CU8, PU8, 1, EQ]),
        11 => change(
            1,
            bc![PU8, 1, PBUF, 8, 0, 0, 0, 0, 255, 255, 255, 255, CU64, POW],
        ),
        13 => {
            change(1, bc![PU8, 6, PU8, 2, FIN2, 4]);
            change(2, bc![PU8, 6, PU8, 2, FIN2, 0])
        }
        15 => {
            change(1, bc![GET0, P2, BYTE, PBUF, 2, 0, 10, CU16, FIN2, 10]);
            change(2, bc![PU8, 251, PBUF, 2, 0, 10, CU16, FIN2, 7]);
            change(3, bc![PU8, 251, PBUF, 2, 0, 10, CU16, FIN2, 8]);
        }
        21 => change(1, bc![PU8, 0, GET0, P2, BYTE, PU8, 8, FIN3, 20]),
        22 => change(
            1,
            bc![
                PU8, 250, PBUF, 8, 0, 0, 0, 0, 0, 0, 0, 2, CU64, PBUF, 4, 0, 0, 0, 2, CU32, FIN3,
                22
            ],
        ),
        26 => change(
            1,
            bc![GET0, P2, BYTE, PU8, 1, GET0, P2, BYTE, PU8, 0, FIN4, 19],
        ),
        29 => {
            let hook = &mut image.abstcalls.as_mut()[0].code_stuff;
            let mut code = hook.data.as_ref().to_vec();
            assert!(code.ends_with(&bc![P1, SGET, CU8, RET]));
            code.remove(code.len() - 2);
            hook.data = BytesW2::from(code).unwrap();
        }
        32 => change(1, bc![PU8, 0, PU8, 0, PU8, 10, FINPOW3, 0]),
        _ => {}
    }
    users.push(ContractUserFunc {
        sign: [0, 0, 0, 16].into(),
        fncnf: [0x80].into(),
        code_stuff: CodeStuff {
            conf: Default::default(),
            data: BytesW2::from(bc![SGET, RET]).unwrap(),
        },
        ..Default::default()
    });
    image.userfuncs = ContractUserFuncList::from(users).unwrap();
    image
}

fn key(code: &mut Vec<u8>, k: u8) {
    code.extend(bc![PU8, k, CALLEXTVIEW, 1, 0, 0, 0, 16]);
}

fn assertion(code: &mut Vec<u8>, tagged: &Json, fault: &str) {
    let tag = tagged[0].as_u64().unwrap() as u8;
    let value = tagged[1].as_str().unwrap().parse::<u128>().unwrap() ^ u128::from(fault == "wrong");
    if tag == 0 {
        assert!(fault.is_empty());
        code.extend(bc![TNIL, AST]);
        return;
    }
    let tested = if fault == "type" {
        if tag == 1 { 2 } else { 1 }
    } else {
        tag
    };
    code.extend(bc![DUP, TIS, tested, AST]);
    match tag {
        1 => code.push(if value == 0 { PFALSE } else { PTRUE } as u8),
        2 => code.extend(bc![PU8, value]),
        3..=6 => {
            let size = 1usize << (tag - 2);
            code.extend(bc![PBUF, size]);
            code.extend_from_slice(&value.to_be_bytes()[16 - size..]);
            code.push([CU16, CU32, CU64, CU128][usize::from(tag - 3)] as u8);
        }
        _ => panic!("unrecognized tag"),
    }
    code.extend(bc![EQ, AST]);
}

fn formula(code: &mut Vec<u8>, n: u8, overflow: bool) {
    // Each Ki is fetched from the post-payment contract. In particular,
    // arithmetic here never substitutes a local constant for a private cell.
    macro_rules! k {
        ($num:literal) => {
            key(code, $num)
        };
    }
    macro_rules! sub {
        ($x:literal,$y:literal) => {{
            k!($x);
            k!($y);
            code.push(SUB as u8);
        }};
    }
    match n {
        1 => {
            k!(1);
            code.extend(bc![PU8, 255, ADD]);
        }
        2 | 4 | 6 | 8 | 11 | 21 | 22 | 26 | 32 => k!(1),
        3 => {
            k!(1);
            code.extend(bc![PU8, overflow, ADD]);
        }
        5 => {
            k!(1);
            code.extend(bc![PU8, 1, BSHR]);
        }
        7 | 16 => sub!(2, 1),
        9 => k!(2),
        10 => {
            k!(1);
            k!(2);
            code.extend(bc![PU8, 7, ADDMOD]);
        }
        12 => sub!(3, 4),
        13 => {
            k!(1);
            k!(2);
            code.push(EQ as u8);
        }
        14 => sub!(3, 1),
        15 => k!(3),
        17 => {
            sub!(2, 3);
            code.extend(bc![PU8, 1, EQ]);
            k!(3);
            k!(4);
            code.extend(bc![EQ, AND]);
        }
        18 => sub!(6, 7),
        19 => {
            sub!(2, 1);
            k!(4);
            code.push(EQ as u8);
        }
        20 => {
            sub!(2, 1);
            sub!(4, 3);
            code.push(EQ as u8);
        }
        23 => {
            k!(2);
            code.extend(bc![PBUF, 16]);
            code.extend((1u128 << 64).to_be_bytes());
            code.extend(bc![CU128, SUB]);
        }
        24 => sub!(2, 3),
        25 => {
            sub!(2, 1);
            sub!(3, 4);
            code.push(EQ as u8);
        }
        27 => {
            k!(5);
            code.push(NOT as u8);
        }
        28 | 29 => {
            k!(1);
            code.push(TNIL as u8);
        }
        30 => {
            k!(3);
            code.extend(bc![TNIL, NOT]);
        }
        31 => {
            k!(1);
            code.extend(bc![PU8, 51, SUB]);
        }
        _ => panic!("unknown case"),
    }
}

fn program(meta: &Json, fault: &str) -> Vec<u8> {
    let mut code = vec![];
    for (i, tagged) in meta["cells"].as_array().unwrap().iter().enumerate() {
        key(&mut code, if i == 0 { 112 } else { i as u8 });
        assertion(&mut code, tagged, "");
    }
    formula(
        &mut code,
        meta["n"].as_u64().unwrap() as u8,
        fault == "overflow",
    );
    assertion(&mut code, &meta["answer"], fault);
    code.push(END as u8);
    code
}

fn step(
    chain: &Chain,
    p: &Snap,
    tx: Tx,
    signer: Address,
    label: &str,
    denied: &str,
) -> Option<Snap> {
    let [sign] = tx.tx().signs() else {
        panic!("expected one signature")
    };
    let recovered = base::types::sign_address(sign, &mainnet::params::address_policy()).unwrap();
    assert_eq!(recovered, signer);
    let [action] = tx.tx().actions() else {
        panic!("expected one action")
    };
    let b = chain.candidate(p, std::slice::from_ref(&tx));
    let (observed, tape) = observer::observe(p.clone());
    let execution = chain.run(&observed, &b);
    let trace = meter::trace(chain, p, std::slice::from_ref(&tx), 0);
    let mut cells = Vec::new();
    for frame in &trace.frames {
        for site in &frame.sites {
            let op = frame.code[site.pc];
            if op == SPUT as u8 || op == SGET as u8 {
                let after = site
                    .resumed
                    .as_ref()
                    .expect("cell operation did not resume");
                let args = site
                    .operands
                    .iter()
                    .map(|v| format!("{v:?}"))
                    .collect::<Vec<_>>();
                let value = after.last().map(|v| format!("{v:?}"));
                cells.push((site.ordinal, op, args, value));
            }
        }
    }
    cells.sort_by_key(|v| v.0);
    let frames = trace
        .frames
        .iter()
        .map(|f| {
            json!({
                "code":hex::encode(&f.code),"pc":f.stopped_pc,"result":format!("{:?}",f.returned)
            })
        })
        .collect::<Vec<_>>();
    note(format!(
        "STEP {}",
        json!({
            "stage":label,"action":hex::encode(action.encode()),"signer":hex::encode(recovered.as_ref()),
            "txid":hex::encode(tx.id().as_ref()),"coinbase":hex::encode(b.block().txs[0].id().as_ref()),
            "events":tape.take(),"frames":frames,"cost":trace.cost,"cells":cells,
            "error":trace.error.as_ref().map(|e|&e.msg)
        })
    ));
    match execution {
        Ok(out) => {
            assert!(denied.is_empty(), "{label} admitted");
            assert!(trace.error.is_none());
            Some(out.snapshot)
        }
        Err(msg) => {
            assert!(!denied.is_empty() && msg.contains(denied), "{label}: {msg}");
            assert_eq!(trace.error.unwrap().msg, msg);
            None
        }
    }
}

fn original(chain: &Chain, source: &Json) -> (Snap, Tx) {
    let b = chain
        .engine
        .decode_block(sys::Bytes::from_vec(input::bytes(&source["wire"])))
        .unwrap();
    assert_eq!(hex::encode(b.hash().as_ref()), source["hash"]);
    let (p, mut rows) = input::restore(chain, source, b.block().header.prev_hash, None);
    let execution = chain
        .engine
        .execute_block(p.clone(), &b, &chain.engine.cap_strict());
    if source["outcome"] == "ACCEPT" {
        input::project(source, &mut rows);
        assert_eq!(publication::materialize(&execution.unwrap().snapshot), rows);
    } else {
        let error = execution.err().expect("expected source rejection");
        assert_eq!(format!("{error:?}"), source["error"]);
        assert_eq!(publication::materialize(&p), rows);
    }
    (p, b.block().txs[1].clone())
}

fn exercise(setup: &Chain, chain: &Chain, row: &Json) {
    let issuer = account("prior numeric contract deployment");
    let buyer = account("contract issuer P");
    let recipient = addr(&account("contract issuer I"));
    let c = ContractAddress::calculate(
        &addr(&issuer),
        &1.into(),
        &mainnet::params::address_policy(),
    )
    .unwrap()
    .to_addr();
    let m = &row["meta"];
    let n = m["n"].as_u64().unwrap() as u8;
    note(format!("NUMERIC {m}"));
    let (parent, deploy) = original(setup, &row["setup"]);
    let (_, tx) = original(chain, &row["payment"]);
    let [Act::ContractDeploy(old)] = deploy.tx().actions() else {
        panic!("expected deployment")
    };
    let image = replacement(n, old.contract.clone());
    let mut new = old.clone();
    new.protocol_cost = zhu((image.size() as u64 + 64) * 5_000_000);
    new.contract = image;
    let revised = signed(
        3,
        &[&issuer],
        &[],
        zhu(10_000),
        99,
        NOW - 2_000,
        vec![Act::ContractDeploy(new)],
    );
    // Put the buyer's specified opening balance in place before the
    // alternate deployment. All later blocks link without synthetic edits.
    let parent = fund(&parent, addr(&buyer), 11_000_000_000);
    let deployed = step(setup, &parent, revised, addr(&issuer), "deploy", "").unwrap();
    let paid = step(chain, &deployed, tx, addr(&buyer), "payment", "").unwrap();
    let backup = matches!(n, 28 | 29);
    assert_eq!(zbal(&paid, c), if backup { 0 } else { 700_000_000 });
    assert_eq!(zbal(&paid, recipient), if backup { 300_000_000 } else { 0 });
    for (kind, error) in [
        ("read", ""),
        ("wrong", "ThrowAbort(652)"),
        ("type", "ThrowAbort(652)"),
        ("overflow", "Arithmetic(521)"),
    ] {
        if kind == "overflow" && n != 3 {
            continue;
        }
        let code = program(m, kind);
        let call = signed(
            3,
            &[&buyer],
            &[addr(&buyer), c],
            zhu(10_000),
            99,
            NOW - 176,
            vec![maincall(code)],
        );
        step(chain, &paid, call, addr(&buyer), kind, error);
    }
}

#[test]
fn numeric_continuations() {
    let Some(path) = std::env::var_os("SEMANTIC_NUMERIC_PLAN") else {
        // A plan-free invocation checks the compiler's independent mutations.
        for n in 1..=32 {
            let m = json!({"n":n,"cells":[[2,"1"]],"answer":[2,"1"]});
            let read = program(&m, "read");
            for different in ["wrong", "type"] {
                let alt = program(&m, different);
                assert_eq!(read.len(), alt.len());
                assert_eq!(read.iter().zip(alt).filter(|(a, b)| **a != *b).count(), 1);
            }
        }
        verify("SAMPLE.NUMERIC", "BLOCK", || {
            let signer = account("prior numeric contract deployment");
            let who = addr(&signer);
            let chain = Chain::new(addr(&account("contract miner M")));
            let c = ContractAddress::calculate(&who, &1.into(), &mainnet::params::address_policy())
                .unwrap()
                .to_addr();
            let contract = replacement(28, ContractSto::default());
            let deployment = Act::ContractDeploy(vmwire::contract::ContractDeploy {
                protocol_cost: zhu((contract.size() as u64 + 64) * 5_000_000),
                nonce: 1.into(),
                contract,
                construct_argv: Default::default(),
                marks: Default::default(),
            });
            let parent = fund(&chain.parent(900_000), who, 11_000_000_000);
            let tx = signed(
                3,
                &[&signer],
                &[],
                zhu(10_000),
                99,
                NOW - 2000,
                vec![deployment],
            );
            let p = step(&chain, &parent, tx, who, "deploy", "").unwrap();
            let m = json!({"n":28,"cells":[[0,"0"],[0,"0"]],"answer":[1,"1"]});
            for (name, error) in [
                ("read", ""),
                ("wrong", "ThrowAbort(652)"),
                ("type", "ThrowAbort(652)"),
            ] {
                let call = signed(
                    3,
                    &[&signer],
                    &[who, c],
                    zhu(10_000),
                    99,
                    NOW - 176,
                    vec![maincall(program(&m, name))],
                );
                step(&chain, &p, call, who, name, error);
            }
        });
        finish();
        return;
    };
    let setup = Chain::new(addr(&account("prior numeric contractor miner")));
    let chain = Chain::new(addr(&account("contract miner M")));
    let mut seen = BTreeSet::new();
    input::read(Path::new(&path), |row| {
        let k = row["meta"]["id"].as_str().unwrap();
        assert!(seen.insert(k.to_owned()));
        verify(&format!("NUMERIC.{k}"), "BLOCK", || {
            exercise(&setup, &chain, &row)
        });
    });
    assert_eq!(seen.len(), 32);
    finish()
}
