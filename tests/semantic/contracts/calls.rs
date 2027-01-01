use super::*;
use Value::U8;

fn fun(s: u8, types: &[ValueTy], out: Option<ValueTy>, body: Vec<u8>) -> ContractUserFunc {
    let mut f = untyped(s, body, false);
    f.pmdf = FuncArgvTypes::from_types(out, types.to_vec()).unwrap();
    f
}
fn event(x: u8) -> Vec<u8> {
    bc![PU8, 7, PU8, x, LOG1]
}
fn put(x: u8) -> Vec<u8> {
    bc![PU8, b'k', PU8, x, SPUT]
}
fn effect(x: u8) -> Vec<u8> {
    [put(x), event(x), bc![P0, RET]].concat()
}
fn logs(n: usize) -> Vec<u8> {
    [bc![PU8, 7, PBUFL, 3, 191], vec![0; 959], bc![LOG1]]
        .concat()
        .repeat(n)
}
fn tuple(n: u8) -> Vec<u8> {
    let mut b = Vec::new();
    for i in 1..=n {
        b.extend(bc![PU8, i]);
    }
    b.extend(bc![PU8, n, PACKTUPLE]);
    b
}
fn sat_action(action: Action) -> Vec<u8> {
    let raw = action.encode();
    let mut b = Vec::new();
    put_literal(&mut b, &raw[2..]);
    b.extend(bc![ACTION, raw[1], END]);
    b
}
fn sat(p: &Snap, a: Address) -> u64 {
    CoreStateRead::wrap(&reader(p))
        .balance(&a)
        .unwrap()
        .unwrap_or_default()
        .satoshi
        .uint()
}
fn call_case(f: &Fixture, id: usize) {
    if id == 49 {
        abst_read_controls(f);
    }
    use protocol::transfer::{TransferSatFrom, TransferSatFromTo, TransferSatTo};
    let [q, p, l, b, a] = [1, 2, 3, 4, 5].map(|n| f.c(n));
    let mut funcs: [Vec<ContractUserFunc>; 5] =
        std::array::from_fn(|_| vec![u(10, true, bc![PU8, b'k', SWAP, SPUT, P0, RET])]);
    let mut hooks: [Vec<ContractAbstCall>; 5] = std::array::from_fn(|_| vec![]);
    let mut bill = Bill(48, 0);
    let mut storage = 0;
    let mut j = 0;
    let mut cold = "A";
    let mut args = bc![PNIL];
    let mut selector = if matches!(id, 1..=3 | 7 | 8) { 5 } else { 4 };
    let mut invoke = CALLEXT;
    let mut tail = bc![POP, P0, RET];
    let mut expected = U8(10);
    let mut qval = 30;
    let mut bval = 50;
    let mut count_logs = 0;
    let mut actions = vec![];
    let mut zw = None;
    let mut direct = None;
    for (n, v) in [(0, 31), (1, 21), (2, 41), (4, 11)] {
        let mut t = no_args(1, effect(v));
        if n == 4 && id == 12 {
            t.fncnf = [0].into();
        }
        funcs[n].push(t);
    }
    funcs[0].push(no_args(2, effect(32)));
    if matches!(id, 1 | 2) {
        funcs[1].push(no_args(3, bc![PU8, b'k', SGET, RET]));
    }
    for n in [0, 2, 4] {
        let ty = match (id, n) {
            (25, 4) => ValueTy::U16,
            (36 | 37, 4) => ValueTy::U32,
            _ => ValueTy::U8,
        };
        let mut read = typed(3, true, &[], Some(ty), bc![PU8, b'k', SGET, RET]);
        if n == 4 && id == 13 {
            read.fncnf = [0].into();
        }
        funcs[n].push(read);
    }
    let mut stop = "-";
    let mut fun_body = vec![];
    let mut types = vec![];
    let mut out = None;
    let mut paid_caller = true;
    let mut paid_main = true;
    let mut fallback = None;
    let heap = bc![ALLOC, 1, P3, PUT, 0, HGROW, 1, PU8, 4, HWRITEX, 0];
    let record = bc![DUP, PU8, b'k', SWAP, SPUT, RET];
    let no_ret = bc![P0, RET];
    match id {
        1..=7 => {
            let x = match id {
                1 => 11,
                2..=4 => 21,
                6 => 32,
                _ => 31,
            };
            cold = match id {
                1..=4 => "AP",
                5 => "AQ",
                _ => "APQ",
            };
            let site = match id {
                1 => bc![CALLTHIS, 0, 0, 0, 1],
                2 => bc![CALLSELF, 0, 0, 0, 1],
                3 | 6 => bc![CALL, 2, 0, 0, 0, 0, if id == 6 { 2 } else { 1 }],
                4 | 5 => bc![CALLSUPER, 0, 0, 0, 1],
                _ => bc![CALL, 5, 0, 0, 0, 0, 1],
            };
            fun_body = [bc![PNIL], site, bc![RET]].concat();
            bill.add(&effect(x));
            storage = 66;
            expected = U8(x);
            count_logs = 1;
        }
        8 => {
            fun_body = bc![
                PNIL, CALLEXT, 0, 0, 0, 0, 1, POP, PU8, b'k', DUP, SGET, P1, ADD, SPUT, P0, RET
            ];
            cold = "APQ";
            bill.add(&effect(31));
            storage = 138;
            expected = U8(11);
            qval = 31;
            count_logs = 1;
        }
        9 => {
            fun_body = bc![
                PU8,
                b'k',
                PNIL,
                CALLUSEVIEW,
                0,
                0,
                0,
                0,
                3,
                PNIL,
                CALLEXTVIEW,
                1,
                0,
                0,
                0,
                3,
                ADD,
                SPUT,
                P0,
                RET
            ];
            cold = "ALBQ";
            bill.add(&bc![PU8, b'k', SGET, RET].repeat(2));
            storage = 80;
            expected = U8(60);
        }
        10 | 24 => {
            let data = if id == 10 {
                bc![PNIL, CALLSELF, 0, 0, 0, 2, RET]
            } else {
                bc![PNIL, CODE_CALL, 0, 0, 0, 0, 2]
            };
            let f0 = no_args(4, data);
            let target = if id == 10 {
                image(&[q], &[], vec![], vec![f0])
            } else {
                image(&[], &[b], vec![], vec![f0])
            };
            direct = Some(f.deployment(6, &target));
            bill = Bill::default();
            cold = "";
            stop = "error:not found";
        }
        11 => {
            invoke = CALLUSEVIEW;
            selector = 2;
            cold = "B";
            stop = "miss";
            paid_main = false;
        }
        12 => {
            selector = 1;
            stop = "error:CallNotExternal";
            paid_main = false;
        }
        13 => {
            selector = 3;
            invoke = CALLEXTVIEW;
            tail = bc![PU8, 10, SUB, RET];
            bill.add(&bc![PU8, b'k', SGET, RET]);
            storage = 8;
        }
        14 => {
            selector = 1;
            stop = "error:CallOtherInMain";
            cold = "";
            paid_main = false;
        }
        15 => {
            selector = 3;
            invoke = CALLUSEVIEW;
            stop = "error:StorageError";
            cold = "L";
            paid_main = false;
            bill.add(&bc![PU8, b'k', SGET]);
        }
        16 | 17 => {
            invoke = if id == 16 { CALLEXTVIEW } else { CALL };
            fun_body = if id == 16 {
                bc![PNIL, CALLSELF, 0, 0, 0, 1, RET]
            } else {
                bc![PNIL, CALLUSEVIEW, 0, 0, 0, 0, 3, RET]
            };
            stop = if id == 16 {
                "error:CallLocInView"
            } else {
                "error:CallInPure"
            };
            paid_caller = false;
            paid_main = false;
        }
        18 => {
            invoke = CALLEXTVIEW;
            fun_body = bc![
                ACTENV,
                1,
                POP,
                PNIL,
                CALLSELFPURE,
                0,
                0,
                0,
                6,
                POP,
                ACTENV,
                1,
                POP,
                P0,
                RET
            ];
            funcs[4].push(no_args(6, bc![P3, RET]));
            bill.0 += 2;
            bill.1 -= 2;
        }
        19..=23 => {
            cold = "AL";
            let (g, in_ty, gout) = match id {
                19 => {
                    fun_body = [heap.clone(), bc![P2, PU8, 5, CODE_CALL, 0, 0, 0, 0, 6]].concat();
                    out = Some(ValueTy::U8);
                    expected = U8(12);
                    storage = 64;
                    (
                        [bc![GET0, ADD, HREADU, 0, ADD], record.clone()].concat(),
                        vec![ValueTy::U8],
                        ValueTy::U8,
                    )
                }
                20 | 21 => {
                    fun_body = bc![PNIL, CODE_CALL, 0, 0, 0, 0, 6];
                    storage = 66;
                    count_logs = 1;
                    out = Some(if id == 20 { ValueTy::U8 } else { ValueTy::U16 });
                    if id == 20 {
                        stop = "error:CallArgvTypeFail";
                        paid_main = false;
                    } else {
                        expected = U8(41);
                    }
                    (
                        [put(41), event(41), bc![PU16, 1, 0, RET]].concat(),
                        vec![],
                        if id == 20 { ValueTy::U16 } else { ValueTy::U8 },
                    )
                }
                22 => {
                    fun_body = [put(12), bc![PU16, 1, 0, CODE_CALL, 0, 0, 0, 0, 6]].concat();
                    storage = 64;
                    stop = "error:CallArgvTypeFail";
                    paid_main = false;
                    (no_ret.clone(), vec![ValueTy::U8], ValueTy::U8)
                }
                _ => {
                    fun_body = bc![PNIL, CODE_CALL, 0, 0, 0, 0, 6];
                    invoke = CALLEXTVIEW;
                    stop = "disabled";
                    paid_main = false;
                    count_logs = 1;
                    ([event(41), no_ret.clone()].concat(), vec![], ValueTy::U8)
                }
            };
            if id != 22 {
                bill.add(if id == 23 { through(&g, LOG1) } else { &g });
            }
            funcs[2].push(fun(6, &in_ty, Some(gout), g));
        }
        25..=31 => match id {
            25 => {
                args = bc![PU16, 0, 255, P1, P2, PACKTUPLE];
                types = vec![ValueTy::U8, ValueTy::U16];
                out = Some(ValueTy::U16);
                fun_body = [
                    bc![DUP, P0, ITEMGET, SWAP, P1, ITEMGET, ADD],
                    record.clone(),
                ]
                .concat();
                expected = Value::U16(256);
                storage = 96;
            }
            26 => {
                funcs[4].push(fun(6, &[ValueTy::U8, ValueTy::U16], None, no_ret.clone()));
                fun_body = [
                    put(12),
                    bc![PU16, 1, 0, P1, P2, PACKTUPLE, CALLSELF, 0, 0, 0, 6, RET],
                ]
                .concat();
                storage = 64;
                stop = "error:CallArgvTypeFail";
                paid_main = false;
                paid_caller = false;
            }
            27 | 29 => {
                types = vec![ValueTy::U8; if id == 27 { 2 } else { 1 }];
                args = if id == 27 {
                    bc![P1, P2, P2, PACKLIST]
                } else {
                    bc![PBUF, 1, 1]
                };
                funcs[4].push(fun(4, &types, None, [put(1), no_ret.clone()].concat()));
                stop = "error:CallArgvTypeFail";
                paid_main = false;
            }
            28 => {
                args.clear();
                put_literal(&mut args, f.p.as_bytes());
                types = vec![ValueTy::Address];
                out = Some(ValueTy::Bytes);
                fun_body = bc![RET];
            }
            30 => {
                args = tuple(15);
                bill.1 += 7;
                types = vec![ValueTy::U8; 15];
                storage = 64;
                expected = U8(120);
                fun_body = bc![ALLOC, 1, PUT, 0, P0];
                for i in 0..15 {
                    fun_body.extend(bc![GET0, PU8, i, ITEMGET, ADD]);
                }
                fun_body.extend(&record);
                bill.1 += 15 * 3;
            }
            _ => {
                args = tuple(16);
                bill.1 += 7;
                cold = "";
                selector = 9;
                stop = "error:CastBeFnArgvFail";
                paid_main = false;
            }
        },
        32 => {
            fun_body = bc![PNIL, CALLSELF, 0, 0, 0, 6];
            out = Some(ValueTy::U8);
            let g = [put(11), event(11), bc![PU16, 1, 0, RET]].concat();
            bill.add(&g);
            funcs[4].push(fun(6, &[], Some(ValueTy::U16), g));
            storage = 66;
            count_logs = 1;
            stop = "error:CallArgvTypeFail";
            paid_main = false;
        }
        33 | 34 => {
            let g = if id == 33 {
                bc![
                    ALLOC, 1, PU8, 7, PUT, 0, HGROW, 1, PU8, 9, HWRITEX, 0, GET0, HREADU, 0, ADD,
                    RET
                ]
            } else {
                bc![HREADU, 0, RET]
            };
            if id == 33 {
                fun_body = [
                    heap,
                    bc![PU8, 5, CALLSELF, 0, 0, 0, 6, GET0, ADD, HREADU, 0, ADD],
                    record.clone(),
                ]
                .concat();
                storage = 64;
                expected = U8(23);
                bill.add(&g);
            } else {
                fun_body = bc![
                    HGROW, 1, PU8, 4, HWRITEX, 0, PU8, 5, CALLSELF, 0, 0, 0, 6, RET
                ];
                paid_caller = false;
                paid_main = false;
                stop = "error:HeapError";
                bill.0 += 1;
            }
            funcs[4].push(u(6, false, g));
        }
        35 => {
            fun_body = bc![ALLOC, 255, PNIL, CALLSELF, 0, 0, 0, 6, RET];
            funcs[4].push(no_args(6, bc![ALLOC, 2, P0, RET]));
            paid_caller = false;
            paid_main = false;
            stop = "error:OutOfStack";
            bill.0 += 1;
        }
        36 | 37 | 38 => {
            let mut body = if id == 38 {
                bc![
                    PU8, 4, P1, PACKLIST, DUP, PU8, 5, P2, PACKTUPLE, CALL, 20, 0, 0, 0, 0, 6, POP,
                    P1, ITEMGET
                ]
            } else {
                let mut b = bc![P2, P1, PACKLIST, DUP];
                if id == 37 {
                    b.push(CLONE as u8);
                }
                b.extend(bc![CALLSELFPURE, 0, 0, 0, 6, POP, LENGTH]);
                b
            };
            body.extend(&record);
            fun_body = body;
            if id == 38 {
                cold = "AL";
                expected = U8(5);
                storage = 64;
                let g = bc![DUP, P0, ITEMGET, SWAP, P1, ITEMGET, APPEND, RET];
                bill.add(&g);
                funcs[2].push(fun(
                    6,
                    &[ValueTy::Compo, ValueTy::U8],
                    Some(ValueTy::Compo),
                    g,
                ));
            } else {
                expected = Value::U32(if id == 36 { 2 } else { 1 });
                storage = 160;
                let g = bc![P3, APPEND, RET];
                bill.add(&g);
                funcs[4].push(fun(6, &[ValueTy::Compo], Some(ValueTy::Compo), g));
            }
        }
        39 | 40 => {
            args = bc![PU8, 30];
            types = vec![ValueTy::U8];
            let at_zero = if id == 39 {
                [put(31), no_ret.clone()].concat()
            } else {
                bc![PNIL, CODE_CALL, 0, 0, 0, 0, 6]
            };
            fun_body = branch(
                bc![DUP, P0, EQ],
                at_zero,
                bc![P1, SUB, CALLSELF, 0, 0, 0, 4, RET],
            );
            for _ in 0..30 {
                bill.add(&bc![DUP, P0, EQ, BRSL, 0, 0, P1, SUB, CALLSELF, 0, 0, 0, 4]);
                if id == 39 {
                    bill.0 += 1;
                }
            }
            bill.add(&bc![DUP, P0, EQ, BRSL, 0, 0]);
            bill.add(&fun_body[14..]);
            if id == 39 {
                storage = 64;
                expected = U8(31);
            } else {
                funcs[2].push(no_args(6, no_ret.clone()));
                stop = "error:OutOfCallDepth";
                paid_main = false;
            }
        }
        41..=43 => {
            let x = if id == 42 { 12 } else { 11 };
            fun_body = [put(x), event(x)].concat();
            storage = 66;
            count_logs = 1;
            if id == 42 {
                fun_body.extend(bc![PU8, b'k', PU8, 4, GPUT]);
            }
            fun_body.extend(bc![if id == 43 { P1 } else { PTRUE }, RET]);
            out = Some(if id == 43 { ValueTy::U8 } else { ValueTy::Bool });
            tail = if id == 41 { bc![NOT, RET] } else { bc![RET] };
            match id {
                41 => expected = U8(11),
                42 => {
                    expected = U8(11);
                    count_logs = 2;
                    storage += 74;
                    j = 80;
                    let body = bc![
                        PU8,
                        b'k',
                        GGET,
                        TNIL,
                        AST,
                        PNIL,
                        CALLEXTVIEW,
                        1,
                        0,
                        0,
                        0,
                        3,
                        PU8,
                        10,
                        EQ,
                        AST,
                        PNIL,
                        CALLEXT,
                        1,
                        0,
                        0,
                        0,
                        1,
                        POP,
                        END
                    ];
                    bill.add(&body);
                    bill.add(&bc![PU8, b'k', SGET, RET]);
                    bill.add(&effect(11));
                    bill.0 += 48;
                    fallback = Some(main_raw(body));
                }
                _ => {
                    stop = "Main";
                    fallback = Some(dispatch(1));
                    j = 40;
                }
            }
        }
        44 => {
            fun_body = vec![P0 as u8; 16];
            fun_body.extend(bc![PU8, 16, PACKTUPLE, RET]);
            bill.1 += 7;
            out = Some(ValueTy::Tuple);
            tail = bc![RET];
            stop = "error:CastBeFnRetvFail";
        }
        45 | 46 => {
            storage = 9600;
            count_logs = 10;
            if id == 45 {
                cold = "AL";
                let g = [logs(5), no_ret.clone()].concat();
                bill.add(&g);
                funcs[2].push(no_args(6, g));
                fun_body = [logs(5), bc![PNIL, CALLEXT, 0, 0, 0, 0, 6, RET]].concat();
            } else {
                fun_body = [logs(10), bc![PTRUE, RET]].concat();
                tail = bc![RET];
                j = 80;
                fallback = Some(main_raw(bc![PNIL, CALLEXT, 1, 0, 0, 0, 1, POP, END]));
                bill.0 += 48 + 25;
                bill.add(through(&effect(11), LOG1));
                count_logs = 11;
                storage += 64;
                stop = "error:OutOfLogSize";
            }
        }
        47..=52 => {
            let log = bc![PU8, 7, SWAP, P0, ITEMGET, LOG1, P0, RET];
            let script_lib = [event(7), no_ret.clone()].concat();
            funcs[2].push(no_args(6, script_lib.clone()));
            let lock = if id == 52 {
                bc![PNIL, CALLEXT, 0, 0, 0, 0, 6, RET]
            } else {
                bc![PNIL, CALL, 5, 0, 0, 0, 0, 6, RET]
            };
            let (z, proof) = script(lock.clone(), &[l], 0xaa);
            zw = Some(z);
            if id <= 50 {
                let pay = if id == 47 {
                    Action::TransferSatFromTo(TransferSatFromTo::new(
                        a.to_addr().into(),
                        b.to_addr().into(),
                        7.into(),
                    ))
                } else {
                    Action::TransferSatTo(TransferSatTo::new(b.to_addr().into(), 7.into()))
                };
                let main = sat_action(pay);
                bill.add(if id >= 49 {
                    through(&main, ACTION)
                } else {
                    &main
                });
                actions.push(main_raw(main));
                bill.0 += 80;
                let receive = match id {
                    47 => {
                        cold = "AB";
                        bill.0 += 80;
                        count_logs = 2;
                        storage = 44;
                        hooks[4].push(hook(56, log.clone()));
                        bill.add(&log);
                        bill.add(&log);
                        log
                    }
                    48 => {
                        cold = "BL";
                        count_logs = 1;
                        storage = 66;
                        bval = 41;
                        let code = bc![PNIL, CALL, 5, 0, 0, 0, 0, 1, RET];
                        bill.add(&code);
                        bill.add(&effect(41));
                        code
                    }
                    49 => {
                        cold = "B";
                        stop = "CallInAbst";
                        let code = bc![PNIL, CALLSELF, 0, 0, 0, 6, RET];
                        let g = bc![PNIL, CALLEXTVIEW, 0, 0, 0, 0, 3, RET];
                        bill.add(through(&code, CALLSELF));
                        bill.add(through(&g, CALLEXTVIEW));
                        funcs[3].push(no_args(6, g));
                        code
                    }
                    _ => {
                        cold = "B";
                        stop = "error:ActDisabled";
                        let code = sat_action(Action::TransferSatFromTo(TransferSatFromTo::new(
                            b.to_addr().into(),
                            a.to_addr().into(),
                            2.into(),
                        )));
                        bill.0 += 49;
                        bill.1 += 2;
                        code
                    }
                };
                hooks[3].push(hook(66, receive));
            } else {
                actions.extend([
                    proof,
                    Action::TransferSatFrom(TransferSatFrom::new(z.into(), 7.into())),
                ]);
                bill = Bill(64, 0);
                if id == 51 {
                    cold = "L";
                    bill.add(&lock);
                    bill.add(&script_lib);
                    storage = 2;
                    count_logs = 1;
                } else {
                    cold = "";
                    bill.add(through(&lock, CALLEXT));
                    stop = "error:CallOtherInP2sh";
                }
            }
        }
        _ => unreachable!(),
    }
    if !fun_body.is_empty() {
        if id != 39 && id != 40 {
            bill.add(if paid_caller {
                &fun_body
            } else {
                &fun_body[..fun_body.len() - 1]
            });
        }
        funcs[if selector == 5 { 1 } else { 4 }].push(fun(selector, &types, out, fun_body));
    }
    if actions.is_empty() && direct.is_none() {
        let mut body = args;
        body.extend(match id {
            14 => bc![CALL, 5, 1, 0, 0, 0, selector],
            17 => bc![CALL, 20, 1, 0, 0, 0, selector],
            _ => bc![invoke, 1, 0, 0, 0, selector],
        });
        bill.add(&body);
        if paid_main {
            bill.add(&tail);
        }
        body.extend(tail);
        actions.push(if let Some(other) = fallback {
            s11(vec![main_raw(body), other])
        } else {
            main_raw(body)
        });
    }
    let addresses = [q, p, l, b, a];
    let parents = [
        vec![],
        vec![],
        vec![],
        vec![q],
        if id == 5 { vec![q, p] } else { vec![p, q] },
    ];
    let libs = [
        vec![],
        vec![q],
        vec![],
        if id >= 47 { vec![l] } else { vec![] },
        vec![l, b],
    ];
    let records: Vec<_> = (0..5)
        .map(|i| {
            funcs[i].sort_by(|a, b| a.sign.as_ref().cmp(b.sign.as_ref()));
            image(&parents[i], &libs[i], hooks[i].clone(), funcs[i].clone())
        })
        .collect();
    let init = addresses
        .iter()
        .zip([30, 20, 40, 50, 10])
        .enumerate()
        .map(|(i, (&who, k))| {
            f.tx(
                701 + i as u64,
                99,
                who,
                vec![main_raw(bc![PU8, k, CALLEXT, 1, 0, 0, 0, 10, POP, END])],
            )
        })
        .collect::<Vec<_>>();
    let mut base = f.setup(&records, &init);
    if let Some(z) = zw {
        for who in [f.p, a.to_addr(), b.to_addr(), z] {
            let mut bal = CoreStateRead::wrap(&reader(&base))
                .balance(&who)
                .unwrap()
                .unwrap_or_default();
            bal.satoshi = field::SatoshiAuto::from_satoshi(&100.into()).unwrap();
            base = set(&base, &base::corestate::balance_key(&who), bal.encode());
        }
    }
    for k in cold.bytes() {
        bill.1 += load(&records[b"QPLBA".iter().position(|x| *x == k).unwrap()]);
    }
    let original = actions.clone();
    let tx = direct.unwrap_or_else(|| {
        f.tx(
            750,
            99,
            match id {
                11 => b,
                14 | 15 => l,
                _ => a,
            },
            actions,
        )
    });
    let out = run(
        f,
        &base,
        &[tx],
        "",
        &[Prediction::new(bill.price(storage, j), stop)],
        true,
    );
    let rep = &out.reports[0];
    assert_eq!(sites(rep, LOG1).len(), count_logs);
    for i in 0..5 {
        check_record(
            &out.snap,
            addresses[i],
            &records[i],
            &[(
                b'k',
                [U8(qval), U8(20), U8(40), U8(bval), expected.clone()][i].clone(),
            )],
            0,
        );
    }
    if let Some(z) = zw {
        let actual = [a.to_addr(), b.to_addr(), f.p, z].map(|who| sat(&out.snap, who));
        assert_eq!(
            actual,
            match id {
                47 => [93, 107, 100, 100],
                48 => [100, 107, 93, 100],
                51 => [100, 100, 107, 93],
                _ => [100; 4],
            }
        );
    }
    if id == 18 {
        for site in sites(rep, ACTENV) {
            assert_eq!(
                site.resumed.as_ref().unwrap().last(),
                Some(&Value::U64(900_000))
            );
        }
    }
    if matches!(id, 19 | 21 | 25 | 28) {
        let value = match id {
            19 => U8(12),
            28 => Value::Bytes(f.p.encode()),
            _ => Value::U16(256),
        };
        assert_eq!(
            sites(rep, CALLEXT)[0].resumed.as_ref().unwrap().last(),
            Some(&value)
        );
    }
    if matches!(id, 39 | 40) {
        assert_eq!(sites(rep, CALLSELF).len(), 30);
    }
    next_call(
        f,
        id,
        &out.snap,
        &records,
        &addresses,
        &expected,
        original,
        bill.price(storage, j),
    );
}
include!("call_next.rs");
#[test]
fn calls() {
    let f = Fixture::new();
    for row in cases("CALL") {
        verify(row[0], "BLOCK", || call_case(&f, index(row[0]) + 1));
    }
    finish();
}

// CALL-R08. Keep the transfer, hook, Self call and constant reader fixed.
// NTENV before and after the inner call records the three caller contexts.
fn abst_read_controls(f: &Fixture) {
    use protocol::transfer::TransferSatTo;
    for satoshi in [false, true] {
        for op in [CALLEXTVIEW, CALLUSEVIEW] {
            let allowed = op as u8 == CALLUSEVIEW as u8;
            note(format!(
                "CALL-R08 {op:?} control asset={} positive SAT uses a conditional opening",
                if satoshi { "SAT" } else { "HAC" }
            ));
            let l = f.c(1);
            let b = f.c(2);
            let read = bc![NTENV, 1, POP, P0, RET];
            let g = bc![PNIL, op, 0, 0, 0, 0, 3, NTENV, 1, POP, RET];
            let hook_body = bc![PNIL, CALLSELF, 0, 0, 0, 6, NTENV, 1, POP, RET];
            let lib = image(&[], &[], vec![], vec![no_args(3, read.clone())]);
            let receiver = image(
                &[],
                &[l],
                vec![hook(if satoshi { 66 } else { 65 }, hook_body.clone())],
                vec![no_args(6, g.clone())],
            );
            let mut base = f.setup(&[lib.clone(), receiver.clone()], &[]);
            let mut body = if satoshi {
                for who in [f.p, b.to_addr()] {
                    let mut balance = CoreStateRead::wrap(&reader(&base))
                        .balance(&who)
                        .unwrap()
                        .unwrap_or_default();
                    balance.satoshi = field::SatoshiAuto::from_satoshi(&100.into()).unwrap();
                    base = set(&base, &base::corestate::balance_key(&who), balance.encode());
                }
                sat_action(Action::TransferSatTo(TransferSatTo::new(
                    b.to_addr().into(),
                    7.into(),
                )))
            } else {
                payment_body(None, b.to_addr(), 7)
            };
            body.pop();
            body.extend(bc![NTENV, 1, POP, END]);
            let mut bill = Bill(48 + 80, load(&receiver));
            if allowed {
                bill.1 += load(&lib);
                for code in [&read, &g, &hook_body, &body] {
                    bill.add(code);
                }
            } else {
                bill.add(through(&body, ACTION));
                bill.add(through(&hook_body, CALLSELF));
                bill.add(through(&g, CALLEXTVIEW));
            }
            let moved = if allowed && !satoshi { 700_000_000 } else { 0 };
            let tx = f.tx(751, 99, b, vec![main_raw(body)]);
            let pred = Prediction::new(bill.price(0, 0), if allowed { "-" } else { "CallInAbst" })
                .movement(-moved);
            let out = run(f, &base, &[tx], "", &[pred], true);
            let trace = &out.reports[0];
            let contexts = sites(trace, NTENV)
                .into_iter()
                .map(|s| s.resumed.as_ref().unwrap().last().unwrap().clone())
                .collect::<Vec<_>>();
            if allowed {
                assert_eq!(
                    contexts,
                    [b.to_addr(), b.to_addr(), b.to_addr(), f.p].map(Value::Address)
                );
                assert_eq!(trace.frames[3].returned, Some(U8(0)));
            } else {
                assert!(contexts.is_empty());
                assert_eq!(trace.frames.len(), 3);
                assert_eq!(sites(trace, CALLEXTVIEW).len(), 1);
            }
            let action = sites(trace, ACTION);
            assert_eq!(action.len(), 1);
            assert_eq!(action[0].resumed.is_some(), allowed);
            check_record(&out.snap, l, &lib, &[], 0);
            check_record(&out.snap, b, &receiver, &[], moved as u64);
            if satoshi {
                assert_eq!(
                    [sat(&out.snap, f.p), sat(&out.snap, b.to_addr())],
                    if allowed { [93, 107] } else { [100, 100] }
                );
            }
        }
    }
}
