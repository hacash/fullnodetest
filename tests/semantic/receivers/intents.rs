//! INT. Bind the operations as raw instructions. In particular, handles are
//! values returned by the runtime. Never manufacture one from its expected ID.
use super::*;
use sha2::{Digest, Sha256};
use vmwire::rt::Bytecode::*;
const X: u8 = b'x';
const K: u8 = b'k';

fn nil(id: u8) -> Vec<u8> {
    bc![PNIL, NTCTL, id, POP]
}
fn key(key: u8, id: u8) -> Vec<u8> {
    bc![PBUF, 1, key, NTCTL, id, POP]
}
fn kv(v: u8, id: u8) -> Vec<u8> {
    bc![PBUF, 1, K, PU8, v, P2, PACKTUPLE, NTCTL, id, POP]
}
fn bind() -> Vec<u8> {
    bc![PBUF, 1, X, NTCTL, 21, NTCTL, 23, POP]
}
fn false_return(body: Vec<u8>) -> Vec<u8> {
    [body, bc![PFALSE, RET]].concat()
}
fn ext(index: u8, method: u8) -> Vec<u8> {
    bc![PNIL, CALLEXT, index, 0, 0, 0, method, POP]
}
fn values(t: &Report, id: u8) -> Vec<Value> {
    ctl(t, id).filter_map(reply).cloned().collect()
}
fn pages(t: &Report, id: u8) -> Vec<Vec<Value>> {
    values(t, id)
        .into_iter()
        .map(|v| {
            let Value::Tuple(tuple) = v else {
                panic!("unexpected result {v:?}")
            };
            tuple.to_vec()
        })
        .collect()
}
fn list(v: &Value) -> Vec<Value> {
    let Value::Compo(list) = v else {
        panic!("expected a list {v:?}")
    };
    list.with_list(|q| Ok(q.iter().cloned().collect())).unwrap()
}
fn byte(k: u8) -> Value {
    Value::Bytes(vec![k])
}
fn opening(w: &World, imgs: &[ContractSto], s: Address) -> Snap {
    let mut p = w.setup(imgs, &[]);
    for a in [w.o, w.a(1), w.a(2), w.a(3), s] {
        p = fund(&p, a, 100 * HAC);
    }
    fund(&p, w.p, 101 * HAC)
}
fn observe(t: &Report, opcode: vmwire::rt::Bytecode) -> Vec<Value> {
    sites(t, opcode as u8)
        .filter_map(|(_, s)| reply(s))
        .cloned()
        .collect()
}

// A continuation that changes code or call order gets its own signed deployment.
// variant 0 is always the unchanged primary scenario.
fn ordinary(w: &World, i: u64, r: &Row, variant: u8) {
    let alt = variant != 0;
    if i == 4 {
        controls::side("INT-R01", alt);
    }
    if i == 7 && variant < 2 {
        controls::side("INT-R02", alt);
    }
    if alt {
        note(format!("{} signed continuation {variant}: {}", r[0], r[13]));
    }
    let new = bc![PBUF, 1, X, NTCTL, 21];
    let use_empty = nil(23);
    let mut a = vec![];
    let mut a2 = vec![];
    let mut b = vec![];
    let mut lib = vec![];
    let mut top = ext(1, 1);
    let mut result = None;
    let mut child = vec![];
    let mut custom = false;
    let reb = key(X, 24);
    let reads = bc![PBUF, 1, K, GGET, POP, PBUF, 1, K, MGET, POP];
    let mut tx = vec![];
    let put = |n| kv(n, 48);
    match i {
        1 => {
            a = [new.clone(), nil(26), bc![NTCTL, 23, POP], put(7), nil(25)].concat();
            a2 = [nil(26), reb, key(K, 55), nil(31)].concat();
        }
        2 | 4 => {
            if i == 2 {
                a = [bind(), put(1), nil(if alt { 30 } else { 32 })].concat();
                a2 = key(X, 21);
            } else {
                for k in 1..=127 {
                    a.extend(key(k, 21));
                }
                a.extend(key(1, 24));
                a.extend(nil(30));
                a.extend(nil(25));
                a2 = key(1, 21);
                if alt {
                    a2.extend(key(1, 24));
                    a2.extend(nil(28));
                }
            }
            b = key(X, 21);
            if i != 4 || !alt {
                top.extend(ext(2, 1));
            }
            top.extend(ext(1, 2));
        }
        3 => {
            a = [
                new.clone(),
                bc![DUP, NTCTL, 23, POP],
                put(1),
                nil(31),
                key(K, 60),
                new.clone(),
                nil(26),
                bc![SWAP, NTCTL, 27, POP],
                nil(25),
                bc![NTCTL, 23, POP],
                key(K, 38),
            ]
            .concat();
        }
        5 => {
            a = [
                bind(),
                use_empty,
                bc![PNIL, CALLSELF, 0, 0, 0, 3, AST],
                nil(26),
                nil(25),
                nil(26),
                nil(28),
            ]
            .concat();
            a2 = [nil(26), reb, bc![PNIL, NTCTL, 26, RET]].concat();
        }
        6 => {
            a = [bind(), bc![PNIL, CALLSELF, 0, 0, 0, 3, POP]].concat();
            a2 = if alt {
                [nil(26), nil(23), nil(25), nil(28)].concat()
            } else {
                [nil(26), nil(25)].concat()
            };
        }
        7 => {
            a = [
                new.clone(),
                bc![DUP, NTCTL, 23, POP, CALLSELF, 0, 0, 0, 3, POP],
            ]
            .concat();
            child.push(ValueTy::Handle);
            a2 = use_empty.repeat(if variant == 1 { 9 } else { 10 });
            a2.extend(nil(26));
            if variant == 2 {
                a2.extend(nil(25));
            }
            a2.extend(bc![NTCTL, 23, POP]);
            a.extend(nil(28));
        }
        8 => {
            a = [bind(), use_empty, bc![POP, PNIL, CODE_CALL, 0, 0, 0, 0, 1]].concat();
            lib = [nil(25), put(3)].concat();
            a2 = [reb, key(K, 38)].concat();
            top.extend(ext(1, 2));
            custom = true;
        }
        9 | 10 => {
            a = [new.clone(), bc![RET]].concat();
            result = Some(ValueTy::Handle);
            custom = true;
            top = bc![PNIL, CALLEXT, 1, 0, 0, 0, 1];
            if i == 9 {
                b = [bc![DUP, NTCTL, 27, POP, NTCTL, 23, POP], nil(26), nil(28)].concat();
                if alt {
                    child.push(ValueTy::Handle);
                    a2 = b.clone();
                    top.extend(bc![CALLEXT, 1, 0, 0, 0, 2, POP]);
                } else {
                    top.extend(bc![CALLEXT, 2, 0, 0, 0, 1, POP]);
                }
            } else if alt {
                top.extend(bc![POP, PFALSE, RET]);
            } else {
                top.push(RET as u8);
            }
        }
        11 => {
            a = [
                new.clone(),
                bc![DUP, NTCTL, 23, POP],
                put(7),
                bc![PBUF, 1, K, PU16, 0, 7, P2, PACKTUPLE, NTCTL, 50, POP],
                kv(8, 57),
                bc![PBUF, 1, K, PU8, 7, PU8, 9, P3, PACKTUPLE, NTCTL, 53, POP],
                kv(9, 57),
                nil(33),
                bc![NTCTL, 27, POP],
            ]
            .concat();
        }
        12 => {
            a = [
                bind(),
                kv(255, 66),
                bc![PBUF, 1, K, PU16, 0, 1, P2, PACKTUPLE, NTCTL, 67, POP],
                kv(1, 68),
                key(K, 55),
            ]
            .concat()
        }
        13 => {
            a = bind();
            a2 = if variant == 2 { vec![] } else { reb };
            a2.extend(kv(255, 66));
            a2.extend(if variant == 1 {
                bc![PBUF, 1, K, PU16, 0, 1, P2, PACKTUPLE, NTCTL, 67, POP]
            } else {
                kv(1, 67)
            });
        }
        14 => {
            a = [
                bind(),
                bc![PU16, 0, 1, PU8, 7],
                if alt { literal(&[0, 1]) } else { literal(&[1]) },
                bc![PU8, 8, PU8, 4, PACKLIST, NTCTL, 51, POP],
                nil(33),
            ]
            .concat()
        }
        15 => {
            a = bind();
            for k in 1..=32 {
                a.extend(packed_put(k, k, 48));
            }
            a.extend(packed_put(1, 9, 48));
            a.extend(packed_put(32, 33, 54));
            a.extend(bc![
                PU8, 33, P1, P2, PACKLIST, NTCTL, 58, POP, PU8, 32, PU8, 5, PU8, 34, PU8, 6, PU8,
                4, PACKLIST, NTCTL, 51, POP, PU8, 32, PU8, 34, P2, PACKLIST, NTCTL, 46, POP
            ]);
        }
        16 => {
            a = bind();
            for k in b"cab" {
                a.extend(bc![PBUF, 1, *k, P1, P2, PACKTUPLE, NTCTL, 48, POP]);
            }
            a.extend(packed_put(0, 1, 36));
            a.extend(key(b'a', 62));
            a.extend(packed_put(1, 1, 36));
            for k in b"ab" {
                a.extend(bc![PBUF, 1, *k, P1, P2, PACKTUPLE, NTCTL, 37, POP]);
            }
        }
        17 => {
            a = bc![
                PBUF,
                1,
                K,
                PU8,
                4,
                GPUT,
                PBUF,
                1,
                K,
                PU8,
                5,
                MPUT,
                PNIL,
                CALL,
                13,
                0,
                0,
                0,
                0,
                1,
                POP,
                PNIL,
                CALLEXTVIEW,
                1,
                0,
                0,
                0,
                1,
                POP,
                PBUF,
                1,
                K,
                PNIL,
                GPUT
            ];
            lib = reads.clone();
            b = reads.clone();
            a2 = reads;
            top.extend(ext(1, 2));
        }
        18 => {
            for k in 1..=40 {
                a.extend(bc![PU8, k, P1, GPUT]);
            }
            b = bc![P1, P2, GPUT, P2, PNIL, GPUT, PU8, 41, P1, GPUT];
            if !alt {
                b.extend(bc![PU8, 42, P1, GPUT]);
            }
            b.extend(bc![P1, GGET, POP, PU8, 41, GGET, POP]);
            top.extend(ext(2, 1));
        }
        19 => {
            for k in 1..=24 {
                a.extend(bc![PU8, k, P1, MPUT]);
            }
            b = bc![P1, P2, MONCE, P1, MGET, POP];
            a2 = bc![
                P1, MTAKE, POP, P1, P3, MONCE, P2, PNIL, MPUT, P1, MGET, POP, P2, MGET, POP
            ];
            top.extend(ext(2, 1));
            top.extend(ext(1, 2));
        }
        20 => {
            a = [
                key(K, 81),
                key(K, 81),
                if alt {
                    bc![PBUF, 1, K, MTAKE, POP]
                } else {
                    vec![]
                },
                bc![PBUF, 1, K, PU8, 9, MONCE, PBUF, 1, K, MGET, POP],
            ]
            .concat()
        }
        21 => {
            a = bc![
                PBUF,
                1,
                K,
                PU8,
                7,
                MPUT,
                PBUF,
                1,
                K,
                PNIL,
                MPUT,
                PBUF,
                1,
                K,
                MGET,
                POP,
                PBUF,
                1,
                K,
                if alt { MGET } else { MTAKE },
                POP
            ]
        }
        22..=24 => {
            let original: &[u8] = match i {
                22 => b"abcdef",
                23 => b"abc",
                _ => b"abcd",
            };
            a = [literal(&[K]), literal(original), bc![MPUT]].concat();
            let edits: Vec<&[u8]> = match i {
                22 => vec![&[
                    2, 0, 1, 0, 2, 0, 3, b'X', b'Y', b'Z', 0, 4, 0, 1, 0, 1, b'Q',
                ]],
                23 => vec![&[1, 0, 1, 0, 1, 0, 1, b'X'], &[1, 0, 2, 0, 1, 0, 1, b'Y']],
                _ if alt => vec![&[2, 0, 1, 0, 2, 0, 1, b'X', 0, 3, 0, 1, 0, 1, b'Y']],
                _ => vec![&[2, 0, 1, 0, 2, 0, 1, b'X', 0, 2, 0, 1, 0, 1, b'Y']],
            };
            for (idx, edits) in edits.into_iter().enumerate() {
                a.extend(
                    [
                        literal(&[K]),
                        literal(if alt && idx > 0 { b"aXc" } else { original }),
                        literal(edits),
                        bc![MPATCH, POP],
                    ]
                    .concat(),
                );
            }
            if alt {
                a.extend(bc![PBUF, 1, K, MGET, POP]);
            }
            if i == 22 {
                a.extend(bc![PBUF, 1, K, MTAKE, POP, PBUF, 1, K, MGET, POP]);
            }
        }
        25 => {
            a = bc![
                PBUF,
                1,
                K,
                P3,
                MPUT,
                PNIL,
                CALL,
                if alt { 5 } else { 13 },
                0,
                0,
                0,
                0,
                1,
                POP
            ];
            lib = bc![PBUF, 1, K, MGET, POP, PBUF, 1, K, MTAKE, POP];
        }
        26 => {
            a = [
                bind(),
                bc![PNIL, CALL, if alt { 13 } else { 21 }, 0, 0, 0, 0, 1, POP],
            ]
            .concat();
            lib = nil(26);
        }
        _ => unreachable!(),
    }
    let mut methods = vec![user(
        1,
        vec![],
        result,
        if custom { a } else { false_return(a) },
    )];
    if !a2.is_empty() {
        methods.push(user(
            if matches!(i, 5..=7) { 3 } else { 2 },
            child,
            None,
            if i == 5 { a2 } else { false_return(a2) },
        ));
    }
    let mut img = functions(image(vec![]), methods);
    img.library = ContractAddrListW1::from(vec![w.c(1), w.c(2)]).unwrap();
    let lib = functions(
        image(vec![]),
        vec![user(1, vec![], None, false_return(lib))],
    );
    let other = functions(
        image(vec![]),
        vec![user(
            1,
            if i == 9 {
                vec![ValueTy::Handle]
            } else {
                vec![]
            },
            None,
            false_return(b),
        )],
    );
    let start = opening(w, &[lib, other, img], proof(&bc![END], 0).0);
    tx.push(maincall(if i == 10 { top } else { false_return(top) }));
    let next = || maincall(false_return(ext(1, 2)));
    if i == 1 {
        tx.push(next());
    }
    if i == 13 {
        tx.push(one(vec![next(), pay(w.o, HAC)]));
    }
    let raw = signed(
        3,
        &[&w.sponsor],
        &[w.p, w.a(3), w.a(2)],
        zhu(FEE),
        99,
        NOW - 30,
        tx,
    );
    let stop = match i {
        13 if variant == 2 => "IntentUnbound",
        _ if alt => "-",
        2 => "IntentAlreadyOpen",
        4 => "IntentCreationLimit",
        6 => "IntentEmptyStack",
        7 => "IntentBindDepth",
        9 => "IntentNotOwner",
        10 => "CastBeFnRetvFail",
        13 => "IntentOverflow",
        14 => "IntentDuplicateKey",
        18 => "OutOfGlobal",
        20 => "MemoryKeyExists",
        21 | 23 | 24 => "MemoryError",
        25 => "InstDisabled",
        26 => "IntentPureDenied",
        _ => "-",
    };
    if !alt {
        assert_eq!(r[8] == "ACCEPT", stop == "-");
    }
    let mut bill = Bill::subtotal(stop, 0);
    bill.cost[2] = 0;
    bill.cost[3] = if i == 13 { 40 } else { 0 };
    let (head, reports) = w.run(&start, &[raw], &[bill]);
    assert_eq!(zbal(&head, w.o), 100 * HAC);
    let t = &reports[0];
    let ids = values(t, 21).iter().map(intent_id).collect::<Vec<_>>();
    let count = match i {
        2 if alt => 3,
        2 | 3 => 2,
        4 => 128,
        17..=25 => 0,
        _ => 1,
    };
    assert_eq!(ids, (1..=count).collect::<Vec<_>>());
    use Value::{Bool, Nil, U8, U16};
    match i {
        1 => {
            assert_eq!(values(t, 26), [Bool(false), Bool(false)]);
            assert_eq!(values(t, 55), [U8(7)]);
            assert_eq!(values(t, 31), [Bool(true)]);
        }
        2 => assert_eq!(ctl(t, 21).count(), 3),
        4 => {
            let created = ctl(t, 21).collect::<Vec<_>>();
            assert_eq!(created.len(), if alt { 128 } else { 129 });
            assert_eq!(
                created[127].operands.last(),
                Some(&byte(if alt { 1 } else { X }))
            );
            assert_eq!(created.last().unwrap().operands.last(), Some(&byte(1)));
            assert_eq!(values(t, 30), [Nil]);
            assert_eq!(values(t, 25), [Nil]);
            if alt {
                assert_eq!(values(t, 28), [byte(1)]);
            } else {
                assert!(created.last().unwrap().resumed.is_none());
            }
            let last = created.len();
            note(format!(
                "{} live before final attempt {last}, 128 created, one destroyed",
                last - 2
            ));
        }
        3 => {
            assert_eq!(values(t, 31), [Bool(false)]);
            assert_eq!(values(t, 60), [U8(1)]);
            assert_eq!(values(t, 26), [Bool(true)]);
            assert_eq!(values(t, 27), [Bool(false)]);
            assert_eq!(values(t, 38), [Nil]);
        }
        5 => {
            assert_eq!(
                values(t, 26),
                [Bool(false), Bool(true), Bool(false), Bool(true)]
            );
            assert_eq!(values(t, 28), [byte(X)]);
        }
        6 => {
            assert_eq!(values(t, 26), [Bool(true)]);
            if alt {
                assert_eq!(values(t, 28), [byte(X)]);
            }
        }
        7 => {
            let pushes = ctl(t, 23).skip(1).collect::<Vec<_>>();
            let n = pushes.len();
            let successful = pushes.iter().filter(|s| s.resumed.is_some()).count();
            assert_eq!(successful, if variant == 2 { 11 } else { 10 });
            assert_eq!(n, if variant == 1 { 10 } else { 11 });
            assert_eq!(intent_id(pushes[n - 1].operands.last().unwrap()), 1);
            assert_eq!(values(t, 26), [Bool(false)]);
            assert_eq!(values(t, 25).len(), usize::from(variant == 2));
            if alt {
                assert_eq!(values(t, 28), [byte(X)]);
            }
            let compute = vmwire::rt::GasTable::new(H).gas(NTCTL as u8) * n as i64;
            let resource = vmwire::rt::NativeCtl::intent_use.gas_of() * successful as i64;
            assert_eq!(compute, if variant == 1 { 160 } else { 176 });
            assert_eq!(resource, if variant == 2 { 88 } else { 80 });
            note(format!(
                "Child use operations {successful}/{n}, subtotal C{compute}/R{resource}, parent kind {:?}",
                values(t, 28)
            ));
        }
        8 => assert_eq!(values(t, 38), [U8(3)]),
        9 => {
            assert_eq!(values(t, 27), [Bool(alt)]);
            if alt {
                assert_eq!(values(t, 28), [byte(X)]);
            }
            assert_eq!(values(t, 26), [Bool(true)]);
        }
        11 => {
            assert_eq!(values(t, 50), [Bool(false)]);
            assert_eq!(
                pages(t, 57),
                [vec![Bool(false), U8(7)], vec![Bool(true), U8(9)]]
            );
            assert_eq!(values(t, 53), [Bool(true)]);
            assert_eq!(values(t, 33), [Value::U64(0)]);
            assert_eq!(values(t, 27), [Bool(true)]);
        }
        12 => {
            assert_eq!(values(t, 66), [U8(255)]);
            assert_eq!(values(t, 67), [U16(256)]);
            assert_eq!(values(t, 68), [U16(255)]);
            assert_eq!(values(t, 55), [U16(255)]);
        }
        13 => {
            if variant == 2 {
                assert!(values(t, 66).is_empty());
            } else {
                assert_eq!(values(t, 66), [U8(255)]);
            }
            if variant == 1 {
                assert_eq!(values(t, 67), [U16(256)]);
            }
        }
        14 if alt => assert_eq!(values(t, 33), [Value::U64(2)]),
        15 => {
            assert_eq!(list(&values(t, 58)[0]), [U8(32), U8(9)]);
            assert_eq!(values(t, 46), [Bool(true)]);
        }
        16 => {
            let mut pages = pages(t, 36).into_iter().chain(pages(t, 37));
            for (cursor, key) in [
                (Value::U32(1), b'a'),
                (Nil, b'c'),
                (byte(b'b'), b'b'),
                (Nil, b'c'),
            ] {
                let page = pages.next().unwrap();
                assert_eq!(page[0], cursor);
                assert_eq!(list(&page[1]), [byte(key)]);
            }
        }
        17 => {
            assert_eq!(observe(t, GGET), [U8(4), U8(4), Nil]);
            assert_eq!(observe(t, MGET), [U8(5), Nil, U8(5)]);
        }
        18 => {
            assert_eq!(sites(t, GPUT as u8).count(), if alt { 43 } else { 44 });
            if alt {
                assert_eq!(observe(t, GGET), [U8(2), U8(1)]);
            }
        }
        19 => {
            assert_eq!(observe(t, MTAKE), [U8(1)]);
            assert_eq!(observe(t, MGET), [U8(2), U8(3), Nil]);
        }
        20 => {
            assert_eq!(values(t, 81), [Bool(true), Bool(false)]);
            if alt {
                assert_eq!(observe(t, MGET), [U8(9)]);
            }
        }
        21 => assert_eq!(observe(t, MGET), vec![Nil; 1 + usize::from(alt)]),
        23 | 24 if alt => {
            assert_eq!(observe(t, MGET), [Value::Bytes(b"aXY".to_vec())]);
            assert_eq!(
                observe(t, MPATCH).last(),
                Some(&Value::Bytes(Sha256::digest(b"aXY").to_vec()))
            );
        }
        22 | 23 => {
            let final_bytes: &[u8] = if i == 22 { b"aXYZdQf" } else { b"aXc" };
            assert_eq!(
                observe(t, MPATCH),
                [Value::Bytes(Sha256::digest(final_bytes).to_vec())]
            );
            if i == 22 {
                assert_eq!(observe(t, MTAKE), [Value::Bytes(final_bytes.to_vec())]);
                assert_eq!(observe(t, MGET), [Nil]);
            }
        }
        24 => assert!(observe(t, MPATCH).is_empty()),
        25 => {
            assert_eq!(observe(t, MGET), [U8(3)]);
            if alt {
                assert_eq!(observe(t, MTAKE), [U8(3)]);
            }
        }
        26 if alt => assert_eq!(values(t, 26), [Bool(true)]),
        _ => (),
    }
}
#[test]
fn int_scopes() {
    let w = World::new("intent");
    for r in cases("INT") {
        let i = at(r[0], "INT-");
        if i <= 26 {
            verify(r[0], "BLOCK", || {
                ordinary(&w, i, &r, 0);
                if matches!(i, 2 | 4 | 6 | 7 | 9 | 10 | 13 | 14 | 18 | 20 | 21 | 23..=26) {
                    ordinary(&w, i, &r, 1);
                }
                if matches!(i, 7 | 13) {
                    ordinary(&w, i, &r, 2);
                }
            });
        }
    }
    finish();
}

fn log_body(length: usize) -> Vec<u8> {
    let [high, low] = (length as u16).to_be_bytes();
    [bc![PBUFL, high, low], vec![0xab; length]].concat()
}
fn deferred(w: &World, i: u64, r: &Row, alt: bool) {
    if alt {
        note(format!("{} signed continuation: {}", r[0], r[13]));
    }
    if !alt && matches!(i, 33 | 34) {
        controls::side("INT-R06", i == 34);
    }
    let (a, b, l) = (w.a(3), w.a(2), w.c(1));
    let mut y = vec![];
    let mut d = vec![];
    let mut permit = vec![];
    let mut bd = vec![];
    let mut by = vec![];
    let mut ext_a = vec![];
    let mut lib = vec![];
    let mut lock = vec![];
    let mut main = ext(1, 1);
    let new = bc![PBUF, 1, X, NTCTL, 21];
    let defer = bc![NTCTL, 1, POP];
    let explicit = [new.clone(), defer.clone()].concat();
    let inspect = bc![PBUF, 1, K, GGET, TNIL, AST, PBUF, 1, K, MGET, TNIL, AST];
    let mut typed = false;
    match i {
        27 => {
            y = [bind(), nil(1), nil(2), nil(25)].concat();
            d = nil(26);
        }
        28 => {
            y = [
                new.clone(),
                bc![DUP, NTCTL, 23, POP],
                defer,
                nil(if alt { 1 } else { 2 }),
            ]
            .concat();
            d = nil(26);
        }
        29 => {
            y = [nil(23), nil(if alt { 1 } else { 2 })].concat();
            d = nil(26);
        }
        30 => {
            y = nil(1);
            if alt {
                y.extend(explicit);
            } else {
                ext_a = explicit;
            }
            d = nil(26);
        }
        31 => {
            by = bc![PNIL, CALL, 5, 0, 0, 0, 0, 1, POP];
            lib = [bind(), kv(7, 48), nil(2)].concat();
            d = [key(K, 38), nil(28)].concat();
        }
        32 => {
            y = [bind(), kv(2, 48), nil(2)].concat();
            ext_a = [key(X, 24), kv(7, 48), nil(25)].concat();
            d = [key(K, 60), nil(26)].concat();
        }
        33 | 34 => {
            y = [
                new.clone(),
                bc![DUP, NTCTL, 23, POP],
                defer,
                nil(30),
                key(X, 21),
            ]
            .concat();
            if alt {
                y = [bind(), nil(30), explicit].concat();
            }
            d = bc![PNIL, NTCTL, 26, AST];
            if i == 34 {
                d.extend(nil(28));
            }
        }
        35 => {
            for k in b"xyz" {
                y.extend(bc![PBUF, 1, *k, NTCTL, 21, NTCTL, 1, POP]);
            }
            d = if alt {
                false_return(nil(28))
            } else {
                bc![PNIL, NTCTL, 28, PBUF, 1, b'y', EQ, RET]
            };
        }
        36 => {
            y = nil(1);
            d = if alt { key(X, 21) } else { explicit };
        }
        37 => {
            typed = true;
            ext_a = [new, bc![RET]].concat();
            permit = [nil(2), nil(23)].concat();
            by = [bc![PNIL, NTCTL, 26, AST], nil(1)].concat();
            bd = nil(26);
            d = nil(28);
            main = [
                bc![PNIL, CALLEXT, 1, 0, 0, 0, 1, NTCTL, 23, POP],
                send(a, b, 3 * HAC),
                nil(25),
            ]
            .concat();
        }
        38 => {
            permit = bc![
                PNIL,
                if alt { CALLUSEVIEW } else { CALLEXTVIEW },
                0,
                0,
                0,
                0,
                1,
                POP
            ]
        }
        39 => {
            main = inline(a, 2 * HAC);
            if !alt {
                y = inline(w.o, HAC);
            }
        }
        40 | 41 => {
            lib = bc![PBUF, 1, K, P1, MONCE];
            lock = if i == 40 || alt {
                bc![PNIL, CALL, 5, 0, 0, 0, 0, 1, POP]
            } else {
                bc![PNIL, CALLEXT, 0, 0, 0, 0, 1, POP]
            };
            lock.extend(digit(3));
            lock.extend(bc![P2, EQ, RET]);
            by = bc![PBUF, 1, K, MGET, TNIL, AST];
        }
        42 => {
            y = [inspect.clone(), bind(), nil(2)].concat();
            for op in [GPUT, MPUT, LOG1] {
                y.extend(digit(1));
                y.extend(bc![PBUF, 1, K, SWAP, op]);
            }
            d = nil(28);
        }
        43 => {
            let stable = [
                bind(),
                kv(5, 48),
                nil(2),
                bc![PBUF, 1, b's', PU8, 7, P1, SNEW, PFALSE, RET],
            ]
            .concat();
            y = when_amount(1, 1, stable);
            y.extend(
                [
                    if alt { vec![] } else { key(X, 24) },
                    nil(30),
                    bc![
                        PBUF, 1, b'y', NTCTL, 21, NTCTL, 1, POP, PBUF, 1, b's', SDEL, PTRUE, RET
                    ],
                ]
                .concat(),
            );
            d = [nil(28), key(K, 38)].concat();
        }
        44 | 45 => (),
        46 => {
            y = [
                inspect.clone(),
                key(X, 21),
                when_amount(
                    1,
                    1,
                    [nil(1), bc![PBUF, 1, K, P1, GPUT, PBUF, 1, K, P1, MPUT]].concat(),
                ),
            ]
            .concat();
            ext_a = inspect;
        }
        _ => unreachable!(),
    }
    let lib = functions(
        image(vec![]),
        vec![user(1, vec![], None, false_return(lib))],
    );
    let mut other = functions(
        image(vec![(50, false_return(bd)), (65, false_return(by))]),
        vec![user(
            1,
            vec![],
            None,
            false_return(if i == 38 { bc![NTENV, 1, POP] } else { vec![] }),
        )],
    );
    let mut hooks = vec![
        (50, if i == 35 { d } else { false_return(d) }),
        (55, false_return(permit)),
    ];
    if i != 31 {
        hooks.push((65, if i == 43 { y } else { false_return(y) }));
    }
    let method = user(
        1,
        vec![],
        typed.then_some(ValueTy::Handle),
        if typed { ext_a } else { false_return(ext_a) },
    );
    let mut img = functions(
        image(hooks),
        vec![
            method,
            user(2, vec![], None, bc![PBUF, 1, b's', SLOAD, RET]),
        ],
    );
    if i == 31 {
        other.abstcalls = ContractAbstCallList::from(
            other
                .abstcalls
                .as_list()
                .iter()
                .filter(|h| h.sign.encode() == [65])
                .cloned()
                .collect(),
        )
        .unwrap();
        other.library = ContractAddrListW1::from(vec![l]).unwrap();
        img.inherit = ContractAddrListW1::from(vec![w.c(2), l]).unwrap();
    }
    if i == 38 {
        img.library = ContractAddrListW1::from(vec![w.c(2)]).unwrap();
    }
    let (s, proof) = proof_with(
        if lock.is_empty() { &[END as u8] } else { &lock },
        &[l],
        b'w',
    );
    let p = opening(w, &[lib, other, img], s);
    let to = |n| pay(a, n * HAC);
    let acts = match i {
        27 => vec![to(2)],
        28 => vec![one(vec![to(2), pay(w.o, HAC)])],
        29 | 33 | 34 | 36 | 46 => vec![to(1)],
        30 | 32 => vec![
            to(if i == 30 { 1 } else { 2 }),
            maincall(false_return(main)),
        ],
        31 => vec![to(3)],
        35 => vec![to(4)],
        37 | 39 => vec![maincall(false_return(main))],
        38 => vec![transfer(a, b, 2 * HAC)],
        40 => vec![
            proof.clone(),
            one(vec![transfer(s, b, 2 * HAC), transfer(s, b, HAC)]),
        ],
        41 => vec![proof.clone(), transfer(s, b, HAC)],
        42 => vec![one(vec![
            all(vec![to(2), maincall(bc![PTRUE, RET])]),
            to(1),
        ])],
        43 => vec![to(1), one(vec![to(2), pay(w.o, HAC)])],
        44 | 45 => {
            let first = [
                log_body(1099),
                bc![
                    PU8, 8, SWAP, DUP, P1, SWAP, LOG1, SWAP, DEC, 1, DUP, BRS, 245, POP, POP,
                    PTRUE, RET
                ],
            ]
            .concat();
            let last = [
                bc![P1],
                log_body(if i == 44 || alt { 799 } else { 800 }),
                bc![LOG1],
                if alt && i == 44 {
                    bc![P1, P1, LOG1]
                } else {
                    vec![]
                },
                bc![PFALSE, RET],
            ]
            .concat();
            vec![one(vec![maincall(first), maincall(last)])]
        }
        _ => unreachable!(),
    };
    let stop = match i {
        43 if alt => "IntentUnbound",
        44 if alt => "OutOfLogSize",
        _ if alt => "-",
        28..=30 | 36 => "DeferredError",
        34 => "IntentNotFound",
        35 => "D.true",
        38 => "CallInAbst",
        39 => "ActDisabled",
        41 => "CallOtherInP2sh",
        45 => "OutOfLogSize",
        _ => "-",
    };
    let paid = match i {
        28 | 39 if alt => 2,
        29 | 30 | 34 | 36 if alt => 1,
        35 if alt => 4,
        27 | 32 => 2,
        31 => 3,
        33 | 42 | 46 => 1,
        43 => 2,
        _ => 0,
    };
    let mut bill = Bill::subtotal(stop, -(paid * HAC as i64));
    if !alt {
        assert_eq!(bill.accept(), r[8] == "ACCEPT");
    }
    bill.cost[2] = match i {
        42 => 4,
        43 if alt => -1,
        43 => 1045,
        45 if alt => 9600,
        44 => 9600,
        45 => 8800,
        _ => 0,
    };
    bill.cost[3] = match i {
        43 if alt => 40,
        28 => 40,
        40 | 43..=45 => 80,
        42 => 160,
        _ => 0,
    };
    if alt && i == 28 {
        bill.bitmap = "01";
    }
    if matches!(i, 40 | 42..=44) || (i == 45 && alt) {
        bill.bitmap = "02";
    }
    let mut bills = vec![bill];
    let mut txs = vec![signed(
        3,
        &[&w.sponsor],
        &[w.p, a],
        zhu(FEE),
        99,
        NOW - 30,
        acts,
    )];
    if i == 46 {
        txs.push(w.tx(99, 1, None, vec![to(2)]));
        bills.push(Bill::subtotal("-", -2 * HAC as i64));
    }
    let (h, reps) = w.run(&p, &txs, &bills);
    let t = &reps[0];
    if alt {
        use Value::{Bool, Nil};
        assert_eq!(zbal(&h, w.o), 100 * HAC);
        assert_eq!(
            zbal(&h, a),
            if i == 38 {
                98
            } else if i == 43 {
                100
            } else {
                100 + paid as u64
            } * HAC
        );
        assert_eq!(
            zbal(&h, b),
            if i == 38 {
                102
            } else if i == 41 {
                101
            } else {
                100
            } * HAC
        );
        match i {
            28 => {
                assert_eq!(values(t, 1), [Nil, Nil]);
                assert_eq!(values(t, 26), [Bool(false), Bool(true)]);
            }
            29 => {
                assert_eq!(values(t, 1), [Nil]);
                assert_eq!(values(t, 26), [Bool(false)]);
            }
            30 => {
                assert_eq!(values(t, 1), [Nil, Nil]);
                assert_eq!(values(t, 26), [Bool(true), Bool(false)]);
            }
            34 => {
                assert_eq!(
                    intent_id(ctl(t, 1).next().unwrap().operands.last().unwrap()),
                    2
                );
                assert_eq!(values(t, 28), [byte(X)]);
            }
            35 => assert_eq!(values(t, 28), [byte(b'z'), byte(b'y'), byte(b'x')]),
            36 => {
                assert_eq!(t.frames.len(), 2);
                assert_eq!(values(t, 1), [Nil]);
                assert_eq!(intent_id(&values(t, 21)[0]), 1);
            }
            38 => assert_eq!(observe(t, NTENV), [Value::Address(a)]),
            39 => assert_eq!(sites(t, ACTION as u8).count(), 1),
            41 => {
                assert_eq!(zbal(&h, s), 99 * HAC);
                assert_eq!(sites(t, MONCE as u8).count(), 1);
                assert_eq!(observe(t, MGET), [Nil]);
            }
            43 => {
                assert_eq!(ctl(t, 30).count(), 1);
                assert!(values(t, 30).is_empty());
                assert_eq!(sites(t, SDEL as u8).count(), 0);
            }
            44 => assert_eq!(sites(t, LOG1 as u8).count(), 10),
            45 => assert_eq!(sites(t, LOG1 as u8).count(), 9),
            _ => unreachable!(),
        }
        return;
    }
    let change = match i {
        37 => -3,
        43 => 1,
        46 => 3,
        _ => paid,
    };
    assert_eq!(zbal(&h, a), (100 + change) as u64 * HAC);
    assert_eq!(
        zbal(&h, b),
        match i {
            37 => 103,
            40 => 101,
            _ => 100,
        } * HAC
    );
    assert_eq!(zbal(&h, w.o), if i == 43 { 101 } else { 100 } * HAC);
    assert_eq!(zbal(&h, s), if i == 40 { 99 } else { 100 } * HAC);
    use Value::{Bool, Nil, U8};
    let ids = |t: &Report| values(t, 21).iter().map(intent_id).collect::<Vec<_>>();
    match i {
        27 => {
            assert_eq!(values(t, 26), [Bool(true), Bool(false)]);
            let follow = w.tx(99, 11, None, vec![pay(w.o, HAC)]);
            let (_, log) = w.run(&h, &[follow], &[Bill::subtotal("-", -(HAC as i64))]);
            assert!(log[0].frames.is_empty());
        }
        28 => {
            assert_eq!(values(t, 1), [Nil]);
            assert_eq!(ctl(t, 2).count(), 1);
        }
        29 => assert_eq!(values(t, 23), [Nil]),
        30 | 36 => {
            assert_eq!(ctl(t, 1).count(), 2);
            assert_eq!(values(t, 1), [Nil]);
        }
        31 => {
            assert_eq!(values(t, 38), [U8(7)]);
            assert_eq!(values(t, 28), [byte(X)]);
        }
        32 => {
            assert_eq!(values(t, 60), [U8(7)]);
            assert_eq!(values(t, 26), [Bool(true)]);
        }
        33 | 34 => {
            assert_eq!(ids(t), [1, 2]);
            let registration = ctl(t, 1).next().unwrap();
            assert_eq!(intent_id(registration.operands.last().unwrap()), 1);
            assert_eq!(values(t, 1), [Nil]);
            assert_eq!(t.frames.len(), 2);
            assert_eq!(values(t, 30), [Nil]);
            assert!(registration.ordinal < ctl(t, 30).next().unwrap().ordinal);
            note(
                "Only ID 1 was registered. Its owner destroyed 1 and recreated x as 2. D entered once.",
            );
            assert_eq!(values(t, 26), [Bool(true)]);
            assert_eq!(ctl(t, 28).count(), usize::from(i == 34));
        }
        35 => assert_eq!(values(t, 28), [byte(b'z'), byte(b'y')]),
        37 => {
            assert_eq!(values(t, 26), [Bool(true), Bool(false)]);
            assert_eq!(values(t, 28), [byte(X)]);
        }
        38 => assert_eq!(t.frames.len(), 1),
        39 => assert_eq!(sites(t, ACTION as u8).count(), 2),
        40 => {
            assert_eq!(sites(t, MONCE as u8).count(), 2);
            assert_eq!(observe(t, MGET), [Nil]);
            let missing = w.tx(99, 10, None, vec![transfer(s, b, HAC)]);
            w.run(&h, &[missing], &[Bill::subtotal("W.lookup", 0)]);
            let again = w.tx(99, 11, None, vec![proof, transfer(s, b, HAC)]);
            let (after, log) = w.run(&h, &[again], &[Bill::subtotal("-", 0)]);
            assert_eq!(zbal(&after, s), 98 * HAC);
            assert_eq!(sites(&log[0], MONCE as u8).count(), 1);
        }
        41 => assert_eq!(sites(t, MONCE as u8).count(), 0),
        42 => {
            assert_eq!(ids(t), [1, 1]);
            assert_eq!(values(t, 2), [Nil, Nil]);
            assert_eq!(values(t, 28), [byte(X)]);
            assert_eq!(observe(t, GGET), [Nil, Nil]);
            assert_eq!(observe(t, MGET), [Nil, Nil]);
        }
        43 => {
            assert_eq!(ids(t), [1, 2]);
            assert_eq!(values(t, 28), [byte(X)]);
            assert_eq!(values(t, 38), [U8(5)]);
            assert_eq!(sites(t, SDEL as u8).count(), 1);
            let key = state::VMState::skey(&a, &byte(b's'), 64, &mainnet::params::address_policy())
                .unwrap();
            let storage = state::VMStateRead::wrap(&reader(&h))
                .ctrtkvdb(&key)
                .unwrap()
                .unwrap();
            assert_eq!(
                (
                    storage.charge.uint(),
                    storage.live_credit.uint(),
                    storage.data
                ),
                (H, 2100, U8(7))
            );
            let probe = extra_tx(w, a, &[], 10, vec![maincall(false_return(ext(1, 2)))]);
            let (_, probes) = w.run(&h, &[probe], &[Bill::subtotal("-", 0)]);
            assert_eq!(observe(&probes[0], SLOAD), [U8(7)]);
        }
        44 | 45 => assert_eq!(sites(t, LOG1 as u8).count(), 9),
        46 => {
            for (ix, t) in reps.iter().enumerate() {
                assert_eq!(ids(t), [1]);
                assert_eq!(observe(t, GGET), [Nil]);
                assert_eq!(observe(t, MGET), [Nil]);
                assert_eq!(t.frames.len(), if ix == 0 { 2 } else { 1 });
            }
            let probe = extra_tx(w, a, &[], 10, vec![maincall(false_return(ext(1, 1)))]);
            w.run(&h, &[probe], &[Bill::subtotal("-", 0)]);
        }
        _ => (),
    }
    if matches!(i, 42 | 44) {
        use engine::{
            Engine,
            memstore::MemStorage,
            receipts::{Features, ReceiptConfig},
        };
        let features = Features::new([
            vmwire::receipt::LOG.selector(),
            vmwire::receipt::MAIN_CALL_RETURN.selector(),
        ]);
        let store = MemStorage::with_receipts(Some(ReceiptConfig {
            open_height: 0,
            keep_blocks: 4096,
            features,
        }));
        let logs = Chain {
            engine: Engine::open(mainnet::Mainnet, store).unwrap(),
            miner: w.chain.miner,
        };
        let out = logs.execute(&p, &txs).unwrap();
        assert_eq!(out.snapshot.id(), h.id());
        let receipt = &out.step.receipts().unwrap().transactions[1];
        let mut events = receipt
            .events
            .iter()
            .filter(|e| e.kind == vmwire::receipt::LOG);
        let data = &events.next().unwrap().data;
        let log =
            vmwire::receipt::VmLog::from_bytes(data, mainnet::params::address_policy().context())
                .unwrap();
        assert!(events.next().is_none());
        if i == 42 {
            assert_eq!((log.addr, log.topic0, log.data), (a, byte(K), U8(1)));
        } else {
            assert_eq!(
                (log.addr, log.topic0, log.data),
                (w.p, U8(1), Value::Bytes(vec![0xab; 799]))
            );
        }
    }
}
#[test]
fn int_deferred() {
    let w = World::new("intent");
    for r in cases("INT") {
        let i = at(r[0], "INT-");
        if i >= 27 {
            verify(r[0], "BLOCK", || {
                deferred(&w, i, &r, false);
                if matches!(i,28..=30|34..=36|38|39|41|43..=45) {
                    deferred(&w, i, &r, true);
                }
            });
        }
    }
    finish();
}
