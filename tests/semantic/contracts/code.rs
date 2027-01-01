use super::*;
use Value::U8;
use rv64::container::{CODE_BASE, CalcContainer};
fn value(v: u8) -> ContractUserFunc {
    no_args(1, bc![PU8, v, RET])
}
fn approve(sign: u8, write: Option<u8>, refuse: bool) -> ContractAbstCall {
    let mut body = write.map_or_else(Vec::new, |v| bc![PU8, b'k', PU8, v, SPUT]);
    if refuse {
        body.extend(bc![PTRUE, RET]);
    } else {
        body.push(END as u8);
    }
    hook(sign, body)
}
fn wrap(op: vmwire::rt::Bytecode) -> ContractUserFunc {
    no_args(4, bc![PNIL, op, 0, 0, 0, 0, 1, RET])
}
fn rv(valid: bool) -> ContractUserFunc {
    let code = [0x00000513u32, 0x01000593, 0x00000893, 0x00000073]
        .into_iter()
        .flat_map(u32::to_le_bytes)
        .collect::<Vec<_>>();
    let kernel = CalcContainer::from_code(0, 8, CODE_BASE as u32, code, 17, 16);
    let mut k = typed(
        3,
        false,
        &[if valid { ValueTy::Bytes } else { ValueTy::U8 }],
        Some(ValueTy::Bytes),
        kernel.encode().unwrap(),
    );
    k.code_stuff.conf = 2.into();
    k
}
fn main_check(selector: u8, expected: u8) -> Vec<u8> {
    bc![
        PNIL, CALLEXT, 1, 0, 0, 0, selector, PU8, expected, EQ, AST, END
    ]
}
fn absent(s: &Snap, c: ContractAddress) {
    let r = reader(s);
    let v = VMStateRead::wrap(&r);
    assert!(
        v.contract(&c).unwrap().is_none()
            && v.contract_edition(&c).unwrap().is_none()
            && v.ctrtstatus(&c).unwrap().is_none()
    );
}
include!("code_next.rs");
fn deploy(f: &Fixture, id: usize) {
    if id == 22 {
        inherited_visibility(f);
    }
    let [a, p, q, l] = [1, 2, 3, 4].map(|n| f.c(n));
    let mut deps = vec![];
    let mut hooks = vec![];
    let mut fun = vec![];
    let mut parents = vec![];
    let mut libs = vec![];
    let mut input = vec![];
    let mut acts = vec![];
    let mut after = vec![];
    let mut main = vec![];
    let mut bill = Bill::default();
    let mut stop = "-";
    let mut state = vec![];
    let mut prior = None;
    let mut storage = 0;
    match id {
        1 | 2 => {
            fun.push(value(7));
            if id == 1 {
                main = main_check(1, 7);
            } else {
                after.push(install(1, &image(&[], &[], vec![], vec![value(8)]), vec![]));
                stop = "error:already exists";
            }
        }
        3 => (),
        4 | 5 => {
            libs.push(l);
            let lib = image(&[], &[], vec![], vec![value(4)]);
            if id == 4 {
                acts.push(install(4, &lib, vec![]));
                fun.push(wrap(CALLEXT));
                main = main_check(4, 4);
                bill.1 += load(&lib);
                bill.add(&bc![PU8, 4, RET]);
                prior = Some(lib);
            } else {
                after.push(install(4, &lib, vec![]));
                stop = "error:does not exist";
            }
        }
        6 | 7 => {
            let old = image(&[], &[], vec![hook(2, bc![END])], vec![]);
            let base = f.setup(&[old.clone()], &[]);
            let u = update(a, packet(1, vec![], vec![value(7)]));
            let actions = if id == 6 {
                vec![u, main_raw(main_check(1, 7))]
            } else {
                vec![s11(vec![u, main_raw(bc![END])])]
            };
            let tx = f.tx(300, 99, a, actions);
            let err = f
                .chain
                .block(&base, &[tx.clone()])
                .err()
                .expect("invalid update topology");
            note(&err);
            assert!(
                if id == 6 {
                    err.contains("only combine with guard")
                } else {
                    err.contains("top") || err.contains("Top")
                },
                "{err}"
            );
            check_record(&base, a, &old, &[], 0);
            assert_eq!(indexed(&base, &tx), None);
            let change = packet(1, vec![], vec![value(7)]);
            let next = edited(&old, &change);
            let mut prices = vec![authorize(&old, 2, &change, "-")];
            let mut txs = vec![f.tx(551, 99, a, vec![update(a, change)])];
            if id == 6 {
                let check = main_check(1, 7);
                let mut price = Bill(48, load(&next));
                price.add(&check);
                price.add(&bc![PU8, 7, RET]);
                txs.push(f.tx(552, 99, a, vec![main_raw(check)]));
                prices.push(Prediction::new(price.price(0, 0), "-"));
            }
            let accepted = run(f, &base, &txs, "J", &prices, true);
            check_record(&accepted.snap, a, &next, &[], 0);
            return;
        }
        8 => {
            hooks.push(hook(0, bc![PBUF, 0, EQ, AST, PU8, b'k', P3, SPUT, END]));
            fun.push(no_args(1, bc![PU8, b'k', SGET, RET]));
            state.push((b'k', U8(3)));
            storage = 72;
            bill.1 -= 1;
            main = main_check(1, 3);
        }
        9 => {
            fun.push(value(7));
            input.push(0);
            stop = "error:Construct hook not found";
        }
        10 | 11 => {
            input = vec![1; if id == 10 { 1280 } else { 1281 }];
            if id == 10 {
                hooks.push(hook(0, bc![SIZE, PU16, 5, 0, EQ, AST, PFALSE, RET]));
            } else {
                hooks.push(hook(0, bc![PFALSE, RET]));
                stop = "error:construct argv size overflow";
            }
        }
        12 => {
            hooks.push(approve(0, Some(5), true));
            storage = 64;
            stop = "error:Construct return error code 1";
        }
        13 => {
            deps.push((4, image(&[], &[], vec![], vec![value(1)])));
            libs.push(l);
            hooks.push(hook(0, bc![PNIL, CALLEXTVIEW, 0, 0, 0, 0, 1, POP, END]));
            stop = "CallInAbst";
        }
        14..=19 => {
            let qh = if id <= 15 {
                vec![approve(0, Some(2), false)]
            } else {
                vec![]
            };
            let qf = if id == 16 { vec![value(6)] } else { vec![] };
            let ph = match id {
                14 | 15 => vec![approve(0, Some(1), false)],
                16 => vec![hook(
                    0,
                    bc![PU8, b'k', PNIL, CALLUSEVIEW, 0, 0, 0, 0, 1, SPUT, END],
                )],
                18 => vec![approve(2, None, true)],
                _ => vec![],
            };
            let qr = image(&[], &[], qh, qf);
            let pr = image(
                if id == 19 {
                    std::slice::from_ref(&q)
                } else {
                    &[]
                },
                if (15..=17).contains(&id) {
                    std::slice::from_ref(&q)
                } else {
                    &[]
                },
                ph,
                vec![],
            );
            if id != 18 {
                deps.push((3, qr.clone()));
            }
            deps.push((2, pr.clone()));
            parents.push(p);
            if !matches!(id, 17 | 18) {
                parents.push(q);
            }
            if matches!(id, 16 | 17) {
                libs.push(q);
            }
            match id {
                14 => {
                    note(
                        "Revised admission rejects duplicate parent constructors without libraries. Frozen CODE-014 predicts acceptance.",
                    );
                    stop = "error:is declared by inherit parents";
                }
                16 => {
                    state.push((b'k', U8(6)));
                    storage = 64;
                    bill.0 += 80;
                    bill.1 += load(&pr);
                    bill.add(pr.abstcalls.as_list()[0].code_stuff.data.as_ref());
                    bill.1 += load(&qr);
                    bill.add(&bc![PU8, 6, RET]);
                }
                15 => stop = "error:is declared by inherit parents",
                17 => note(
                    "Revised admission accepts a locked library outside the parent list. Frozen CODE-017 predicts rejection.",
                ),
                18 => stop = "error:must be update-locked",
                _ => stop = "error:cannot have parent inherit",
            }
        }
        20..=22 => {
            let mut target = value(2);
            if id != 22 {
                target.fncnf = [0].into();
            }
            let pr = image(&[], &[], vec![], vec![target]);
            deps.push((2, pr.clone()));
            let mut lp = vec![p];
            if id != 22 {
                lp.push(q);
                deps.push((3, image(&[], &[], vec![], vec![value(3)])));
            }
            let lr = image(&lp, &[], vec![], vec![]);
            deps.push((4, lr.clone()));
            libs.push(l);
            fun.push(wrap(match id {
                20 => CALLEXT,
                21 => CALLEXTVIEW,
                _ => CALLUSEVIEW,
            }));
            match id {
                20 => stop = "error:is not external",
                21 => {
                    main = main_check(4, 2);
                    bill.1 += load(&pr) + load(&lr);
                    bill.add(&bc![PU8, 2, RET]);
                }
                _ => stop = "error:not found",
            }
        }
        23 => {
            parents.push(p);
            deps.push((2, image(&[], &[], vec![], vec![no_args(3, bc![P1, RET])])));
            fun.push(untyped(1, bc![RET, CALLSELF, 0, 0, 0, 3, PNIL], true));
            stop = "error:not found";
        }
        24 => {
            let payload = bc![CALLSELF, 0, 0, 0, 3];
            let mut literal = vec![];
            put_literal(&mut literal, &payload);
            literal.push(RET as u8);
            fun.push(typed(1, true, &[], Some(ValueTy::Bytes), literal));
            main = bc![PNIL, CALLEXT, 1, 0, 0, 0, 1];
            put_literal(&mut main, &payload);
            main.extend(bc![EQ, AST, END]);
        }
        25 => {
            deps.push((4, image(&[], &[], vec![], vec![rv(true)])));
            libs.push(l);
            fun.push(no_args(4, bc![PBUF, 1, 1, CALLUSEVIEW, 0, 0, 0, 0, 3, RET]));
            stop = "error:requires pure call";
        }
        26 => {
            fun.push(rv(false));
            stop = "error:bytes";
        }
        27 | 28 => {
            let func = typed(
                1,
                true,
                &[ValueTy::U8, ValueTy::U16],
                Some(ValueTy::U16),
                bc![P0, ITEMGET, RET],
            );
            assert_eq!(func.pmdf.encode(), [0x32, 0x23]);
            fun.push(func);
            let [x, y] = if id == 27 { [0, 255] } else { [1, 0] };
            main = bc![
                PU16, x, y, PU8, 7, P2, PACKTUPLE, CALLEXT, 1, 0, 0, 0, 1, PU16, 0, 255, EQ, AST,
                END
            ];
            if id == 28 {
                stop = "error:CallArgvTypeFail";
            }
        }
        29 => {
            let qfn = typed(3, true, &[], Some(ValueTy::U16), bc![PU16, 1, 0, RET]);
            let lr = image(&[], &[], vec![], vec![qfn]);
            libs.push(l);
            deps.push((4, lr.clone()));
            fun.push(no_args(4, bc![PNIL, CODE_CALL, 0, 0, 0, 0, 3]));
            main = bc![PNIL, CALLEXT, 1, 0, 0, 0, 4, POP, END];
            stop = "error:CallArgvTypeFail";
            bill.1 += load(&lr);
            bill.add(&bc![PU16, 1, 0, RET]);
        }
        _ => unreachable!(),
    }
    let record = image(&parents, &libs, hooks, fun);
    let start = f.setup(
        &[],
        &deps
            .iter()
            .map(|(n, c)| f.deployment(*n, c))
            .collect::<Vec<_>>(),
    );
    acts.push(install(1, &record, input));
    acts.extend(after);
    if !main.is_empty() {
        bill.0 += 48;
        bill.add(if matches!(id, 28 | 29) {
            through(&main, CALLEXT)
        } else {
            &main
        });
        if id != 28 {
            bill.add(record.userfuncs.as_list()[0].code_stuff.data.as_ref());
        }
        acts.push(main_raw(main.clone()));
    }
    if matches!(id, 8 | 10 | 12 | 13) {
        bill.0 += 80;
        let body = record.abstcalls.as_list()[0].code_stuff.data.as_ref();
        bill.add(if id == 13 {
            through(body, CALLEXTVIEW)
        } else {
            body
        });
    }
    if !main.is_empty() || matches!(id, 10 | 12 | 13 | 16) {
        bill.1 += load(&record);
    }
    let mut pred = Prediction::new(bill.price(storage, 0), stop).deployment(&record);
    if let Some(ref lib) = prior {
        pred = pred.deployment(lib);
    }
    let tx = f.tx(400, 99, a, acts);
    let out = run(f, &start, &[tx], "", &[pred], true);
    if pred.success() {
        check_record(&out.snap, a, &record, &state, 0);
    } else {
        absent(&out.snap, a);
    }
    if let Some(ref lib) = prior {
        check_record(&out.snap, l, lib, &[], 0);
    }
    if id == 5 {
        absent(&out.snap, l);
    }
    if id == 27 {
        assert_eq!(
            sites(&out.reports[0], CALLEXT)[0]
                .resumed
                .as_ref()
                .unwrap()
                .last(),
            Some(&Value::U16(255))
        );
    }
    if matches!(id, 8 | 10) {
        assert_eq!(
            out.reports[0].frames[0].initial.last(),
            Some(&Value::Bytes(if id == 8 { vec![] } else { vec![1; 1280] }))
        );
    }
    next_deploy(f, id, &out.snap, &record, main, &deps);
}
#[test]
fn deployment() {
    let f = Fixture::new();
    for row in cases("CODE").into_iter().take(29) {
        verify(row[0], "BLOCK", || deploy(&f, index(row[0]) + 1));
    }
    finish();
}
fn authorize(
    old: &ContractSto,
    sign: u8,
    edit: &ContractEdit,
    stop: &'static str,
) -> Prediction<'static> {
    let mut bill = Bill(80, load(old));
    let mut storage = 0;
    if let Some(body) = old.abstcalls.as_list().iter().find(|x| x.sign[0] == sign) {
        bill.add(body.code_stuff.data.as_ref());
        if body.code_stuff.data.as_ref().contains(&(SPUT as u8)) {
            storage = 64;
        }
    }
    Prediction::new(bill.price(storage, 0), stop).priced(edit.size() as u64)
}
fn revised(f: &Fixture, id: usize) {
    let [a, p, l, k, b] = [1, 2, 4, 5, 6].map(|n| f.c(n));
    let mut edit = packet(1, vec![], vec![value(3)]);
    let mut parents = vec![];
    let mut libs = vec![];
    let mut funcs = vec![];
    let mut deps = vec![];
    let mut change = Some(approve(1, None, false));
    let mut append = None;
    let mut authorizer = 1;
    let mut stop = "-";
    let mut status = vec![];
    let mut expected_libs = None;
    let mut extra = Bill::default();
    let deny = approve(1, None, true);
    match id {
        30 | 34 => {
            parents.push(p);
            // CODE-030 only declares a parent. Its new selector is absent
            // on P. CODE-034 explicitly declares the inherited function.
            deps.push((
                2,
                image(
                    &[],
                    &[],
                    vec![],
                    if id == 34 { vec![value(2)] } else { vec![] },
                ),
            ));
            if id == 30 {
                edit.inherit_replace_at = replace_slots(&[(0, p)]);
                stop = "error:inherit cannot be changed";
            } else {
                change = Some(approve(1, Some(1), false));
                append = Some(approve(2, None, true));
                status.push((b'k', U8(1)));
                edit = packet(1, vec![], vec![value(3), no_args(2, bc![PU8, 4, RET])]);
            }
        }
        31 | 35 | 36 => {
            if id != 35 {
                libs.push(l);
            }
            deps.push((4, image(&[], &[], vec![], vec![value(2)])));
            if id != 35 {
                edit = packet(1, vec![], vec![]);
            }
            match id {
                31 => {
                    for i in 5..=6 {
                        deps.push((i, image(&[], &[], vec![], vec![])));
                    }
                    edit.library_add = ContractAddrListW1::from(vec![k]).unwrap();
                    edit.library_replace_at = replace_slots(&[(1, b)]);
                    stop = "error:LibraryError";
                }
                35 => {
                    edit.library_add = ContractAddrListW1::from(vec![l]).unwrap();
                    expected_libs = Some(vec![l]);
                    append = Some(approve(2, Some(2), false));
                    change = Some(deny);
                    authorizer = 2;
                    status.push((b'k', U8(2)));
                }
                _ => {
                    edit.library_replace_at = replace_slots(&[(0, l)]);
                    append = Some(approve(2, None, true));
                }
            }
        }
        32 => {
            edit = packet(1, vec![hook(0, bc![END])], vec![value(3)]);
            stop = "error:ContractUpgradeErr";
        }
        33 => {
            append = Some(approve(2, None, false));
            change = None;
            edit = packet(1, vec![], vec![]);
            stop = "error:contract edit is empty";
        }
        37 => {
            append = Some(approve(2, None, false));
            change = None;
            edit = packet(1, vec![hook(66, bc![END])], vec![]);
            stop = "miss";
        }
        38 => {
            append = Some(approve(2, Some(7), true));
            authorizer = 2;
            stop = "error:Append return error code 1";
        }
        39 => {
            change = Some(approve(1, Some(1), true));
            edit = packet(1, vec![hook(1, bc![PFALSE, RET])], vec![]);
            stop = "Change";
        }
        40 => {
            change = Some(hook(1, bc![PU8, b'k', P1, SPUT, PFALSE, RET]));
            funcs.push(value(2));
            status.push((b'k', U8(1)));
            edit = packet(1, vec![deny], vec![value(3)]);
        }
        41 => {
            libs.push(l);
            expected_libs = Some(vec![k]);
            for (n, op) in [(4, PFALSE), (5, PTRUE)] {
                let lib = image(
                    &[],
                    &[],
                    vec![],
                    vec![user(3, true, false, true, bc![op, RET])],
                );
                if n == 4 {
                    extra.1 += load(&lib);
                    extra.add(&bc![op, RET]);
                }
                deps.push((n, lib));
            }
            change = Some(hook(1, bc![PNIL, CALLUSEVIEW, 0, 0, 0, 0, 3, RET]));
            edit = packet(1, vec![], vec![]);
            edit.library_replace_at = replace_slots(&[(0, k)]);
        }
        42 | 43 => {
            append = Some(approve(2, None, false));
            authorizer = 2;
            edit = packet(1, vec![], vec![value(1)]);
        }
        _ => unreachable!(),
    }
    let old = image(
        &parents,
        &libs,
        change.into_iter().chain(append).collect(),
        funcs,
    );
    deps.push((1, old.clone()));
    let base = f.setup(
        &[],
        &deps
            .iter()
            .map(|(i, c)| f.deployment(*i, c))
            .collect::<Vec<_>>(),
    );
    let mut next = edited(&old, &edit);
    if let Some(libs) = expected_libs {
        next.library = ContractAddrListW1::from(libs).unwrap();
    }
    let mut acts = vec![];
    if id == 42 {
        acts.push(Action::HeightScope(protocol::guard::HeightScope::new(
            900_000.into(),
            900_000.into(),
        )));
    }
    acts.push(update(a, edit.clone()));
    let mut txs = vec![f.tx(510, 99, a, acts)];
    let mut first = if id <= 33 {
        Prediction::new([0; 4], stop)
    } else {
        authorize(&old, authorizer, &edit, stop)
    };
    first.cost[0] += extra.0;
    first.cost[1] += extra.1;
    let mut pred = vec![first];
    if matches!(id, 42 | 43) {
        let edit = packet(if id == 42 { 2 } else { 1 }, vec![], vec![value(2)]);
        txs.push(f.tx(511, 99, a, vec![update(a, edit.clone())]));
        pred.push(if id == 43 {
            Prediction::new([0; 4], "revision")
        } else {
            authorize(&next, 1, &edit, "-")
        });
        next = edited(&next, &edit);
    }
    if matches!(id, 40 | 42) {
        let x = if id == 40 { 3 } else { 2 };
        let body = main_check(1, x);
        let mut bill = Bill(48, load(&next));
        bill.add(&body);
        bill.add(&bc![PU8, x, RET]);
        txs.push(f.tx(512, 99, a, vec![main_raw(body)]));
        pred.push(Prediction::new(bill.price(0, 0), "-"));
    }
    let out = run(f, &base, &txs, "JJ", &pred, true);
    check_record(
        &out.snap,
        a,
        if out.kept == 0 { &old } else { &next },
        &status,
        0,
    );
    if id == 41 {
        assert_eq!(out.reports[0].frames[1].returned, Some(Value::Bool(false)));
    }
    if matches!(id, 38 | 39) {
        assert_eq!(
            writes(&out.reports[0]),
            vec![(b'k', U8(if id == 38 { 7 } else { 1 }))]
        );
    }
    next_revision(
        f,
        id,
        &out.snap,
        if out.kept == 0 { &old } else { &next },
        &status,
        &deps,
    );
}
fn redirect(f: &Fixture, id: usize) {
    let (a, l) = (f.c(1), f.c(4));
    let x = match id {
        44 => 3,
        48 => 4,
        _ => 0,
    };
    let aga = if id == 47 {
        vec![hook(2, bc![END])]
    } else if id == 48 {
        vec![hook(1, bc![END])]
    } else {
        vec![]
    };
    let body = bc![PU8, 7, CALLEXTVIEW, 0, 0, 0, 0, 1, RET];
    let old_a = image(
        &[],
        &[l],
        aga,
        vec![if id == 46 {
            no_args(4, body.clone())
        } else {
            wrap(CALLEXT)
        }],
    );
    let old_l = image(
        &[],
        &[],
        vec![hook(1, bc![END])],
        vec![if id == 46 {
            u(1, true, bc![P0, RET])
        } else {
            value(x)
        }],
    );
    let next = match id {
        44 => value(8),
        46 => typed(1, true, &[ValueTy::Bool], Some(ValueTy::U8), bc![P0, RET]),
        _ => {
            let mut v = value(x);
            v.fncnf = [0].into();
            v
        }
    };
    let edit = packet(1, vec![], vec![next]);
    let mut a1 = old_a.clone();
    let l1 = edited(&old_l, &edit);
    let start = f.setup(&[], &[f.deployment(4, &old_l), f.deployment(1, &old_a)]);
    let mut txs = vec![];
    let mut pred = vec![];
    let read = |serial,
                record: &ContractSto,
                lib: &ContractSto,
                v,
                stop,
                txs: &mut Vec<Tx>,
                pred: &mut Vec<Prediction<'static>>| {
        let m = main_check(4, v);
        let mut bill = Bill(48, load(record) + load(lib));
        let inner = record.userfuncs.as_list()[0].code_stuff.data.as_ref();
        if stop == "-" {
            bill.add(&m);
            bill.add(inner);
            bill.add(&bc![PU8, v, RET]);
        } else {
            bill.add(through(&m, CALLEXT));
            bill.add(&inner[..inner.len() - 1]);
        }
        txs.push(f.tx(serial, 99, a, vec![main_raw(m)]));
        pred.push(Prediction::new(bill.price(0, 0), stop));
    };
    if id == 44 {
        read(500, &old_a, &old_l, 3, "-", &mut txs, &mut pred);
    }
    txs.push(f.tx(501, 99, l, vec![update(l, edit.clone())]));
    pred.push(authorize(&old_l, 1, &edit, "-"));
    if matches!(id, 47 | 48) {
        let mut funcs = vec![no_args(2, bc![PU8, 7, RET])];
        if id == 48 {
            funcs.insert(0, wrap(CALLEXTVIEW));
        }
        let ah = packet(1, vec![], funcs);
        txs.push(f.tx(502, 99, a, vec![update(a, ah.clone())]));
        pred.push(if id == 47 {
            Prediction::new([0; 4], "error:is not external")
        } else {
            authorize(&old_a, 1, &ah, "-")
        });
        if id == 48 {
            a1 = edited(&old_a, &ah);
        }
    }
    if id != 47 {
        read(
            503,
            &a1,
            &l1,
            if id == 44 { 8 } else { x },
            match id {
                45 => "error:CallNotExternal",
                46 => "error:CallArgvTypeFail",
                _ => "-",
            },
            &mut txs,
            &mut pred,
        );
    }
    let out = run(
        f,
        &start,
        &txs,
        if id == 44 { "JJ" } else { "SJ" },
        &pred,
        true,
    );
    check_record(&out.snap, a, &a1, &[], 0);
    check_record(&out.snap, l, &l1, &[], 0);
    if id == 44 {
        let (mut txs, mut pred) = (vec![], vec![]);
        read(557, &a1, &l1, 8, "-", &mut txs, &mut pred);
        run(f, &out.snap, &txs, "", &pred, true);
    } else if id == 46 {
        let call = bc![PTRUE, CALLEXT, 1, 0, 0, 0, 1, P0, EQ, AST, END];
        let mut bill = Bill(48, load(&l1));
        bill.add(&call);
        bill.add(&bc![P0, RET]);
        let tx = f.tx(557, 99, l, vec![main_raw(call)]);
        run(
            f,
            &out.snap,
            &[tx],
            "",
            &[Prediction::new(bill.price(0, 0), "-")],
            true,
        );
    }
}
#[test]
fn revision() {
    let f = Fixture::new();
    for row in cases("CODE").into_iter().skip(29).take(19) {
        let id = index(row[0]) + 1;
        verify(row[0], "BLOCK", || {
            if id < 44 {
                revised(&f, id)
            } else {
                redirect(&f, id)
            }
        });
    }
    finish();
}
fn cache(f: &Fixture, id: usize) {
    let a = f.c(1);
    if id == 49 {
        let body = bc![PU8, b'k', P1, SPUT, PTRUE, RET];
        let read = bc![PU8, b'k', SGET, RET];
        let record = image(
            &[],
            &[],
            vec![],
            vec![
                user(1, true, false, true, body.clone()),
                untyped(2, read.clone(), false),
            ],
        );
        let start = f.setup(&[record.clone()], &[]);
        let one = bc![PNIL, CALLEXT, 1, 0, 0, 0, 1, RET];
        let two = bc![PNIL, CALLEXT, 1, 0, 0, 0, 2, TNIL, AST, END];
        let mut bill = Bill(96, load(&record));
        for b in [&body, &read, &one, &two] {
            bill.add(b);
        }
        let tx = f.tx(
            600,
            99,
            a,
            vec![s11(vec![main_raw(one), main_raw(two.clone())])],
        );
        let out = run(
            f,
            &start,
            &[tx],
            "",
            &[Prediction::new(bill.price(64, 80), "-")],
            true,
        );
        let rep = &out.reports[0];
        assert_eq!(writes(rep), [(b'k', U8(1))]);
        assert_eq!(rep.frames[3].returned, Some(Value::Nil));
        check_record(&out.snap, a, &record, &[], 0);
        let mut fresh = Bill(48, load(&record));
        fresh.add(&two);
        fresh.add(&read);
        let tx = f.tx(601, 99, a, vec![main_raw(two)]);
        let child = run(
            f,
            &out.snap,
            &[tx],
            "",
            &[Prediction::new(fresh.price(0, 0), "-")],
            true,
        );
        assert_eq!(child.reports[0].frames[1].returned, Some(Value::Nil));
        return;
    }
    let n = if id == 51 { 20 } else { 19 };
    let lib = image(&[], &[], vec![], vec![value(0)]);
    let libraries = (4..4 + n).map(|i| f.c(i)).collect::<Vec<_>>();
    let mut w = vec![];
    for i in 0..20 {
        w.extend(bc![PNIL, CALLEXTVIEW, i % n, 0, 0, 0, 1, POP]);
    }
    w.extend(bc![P0, RET]);
    let mut funcs = vec![no_args(4, w.clone())];
    if id == 52 {
        funcs.insert(0, value(8));
    }
    let mut old = image(&[], &libraries, vec![], funcs);
    let mut setup = (4..4 + n)
        .map(|i| f.deployment(i, &lib))
        .collect::<Vec<_>>();
    setup.push(f.deployment(1, &old));
    let mut start = f.setup(&[], &setup);
    let body = main_check(4, 0);
    let mut bill = Bill(48, load(&old) + 19 * load(&lib));
    bill.add(&bc![PU8, 0, RET].repeat(if id == 51 { 19 } else { 20 }));
    if id == 51 {
        bill.add(through(&body, CALLEXT));
        bill.add(&w[..w.len() - 3]);
    } else {
        bill.add(&body);
        bill.add(&w);
    }
    let tx = f.tx(633, 99, a, vec![main_raw(body.clone())]);
    if id != 52 {
        let pred = Prediction::new(
            bill.price(0, 0),
            if id == 51 {
                "error:OutOfLoadContract"
            } else {
                "-"
            },
        );
        let out = run(f, &start, &[tx], "", &[pred], true);
        check_record(&out.snap, a, &old, &[], 0);
        assert_eq!(sites(&out.reports[0], CALLEXTVIEW).len(), 20);
        if id == 50 {
            let tx = f.tx(635, 99, a, vec![main_raw(body)]);
            let fresh = run(f, &out.snap, &[tx], "", &[pred], true);
            assert_eq!(sites(&fresh.reports[0], CALLEXTVIEW).len(), 20);
        }
        return;
    }
    // The ledger rewind with equal revision and length is a stipulated
    // MODEL input. Only the disposable draft changes the pair in place.
    old.metas.revision = 1u16.into();
    start = seed_image(&start, a, &old);
    let mut fresh = old.clone();
    fresh.userfuncs.as_mut()[0] = value(3);
    assert_eq!(old.size(), fresh.size());
    assert_ne!(old.calc_edition().hash, fresh.calc_edition().hash);
    let trial = f
        .chain
        .engine
        .begin_trial(start.clone(), Some(f.chain.miner), NOW)
        .unwrap();
    trial
        .with_draft(&tx, 99, None, |ledger, mut gas, ext| {
            let spy = ext.observe();
            for (i, (code, expect)) in [
                (body.clone(), None),
                (main_check(1, 8), Some(0)),
                (main_check(1, 3), Some(load(&fresh))),
                (main_check(1, 3), Some(0)),
                (body.clone(), None),
            ]
            .into_iter()
            .enumerate()
            {
                if i == 2 {
                    hvm::state::VMState::wrap(ledger.layer()).contract_set_sync_edition(&a, &fresh);
                }
                let mut price = bill;
                if i==4 {
                    // Revisit all nineteen other entries after the digest
                    // substitution. No replacement may have evicted a peer.
                    price.1-=load(&old)+19*load(&lib);
                    note("CODE-R10 revisit A and all 19 peer editions at full capacity without another cold debit");
                }
                if let Some(load) = expect {
                    price = Bill(48, load);
                    price.add(&code);
                    price.add(&bc![PU8, 3, RET]);
                }
                let Action::ContractMainCall(call) = main_raw(code) else {
                    unreachable!()
                };
                hvm::action::main_call(&call, ledger, gas.reborrow(), ext)?;
                let g = spy.take().gas;
                assert_eq!([g.compute, g.resource, g.storage, 0], price.price(0, 0));
                note(format!(
                    "draft main {i} gas={:?}, ledger edition {:?}",
                    price.price(0, 0),
                    if i < 2 {
                        old.calc_edition()
                    } else {
                        fresh.calc_edition()
                    }
                ));
            }
            Ok(())
        })
        .unwrap();
    check_record(&start, a, &old, &[], 0);
}
#[test]
fn warmth() {
    let f = Fixture::new();
    for row in cases("CODE").into_iter().skip(48) {
        verify(
            row[0],
            if row[4] == "MODEL" { "MODEL" } else { "BLOCK" },
            || cache(&f, index(row[0]) + 1),
        );
    }
    finish();
}

// CODE-R04. The same marker read inherited from P can distinguish code owner
// from the context owning the status map. A remains absent on static refusal.
fn inherited_visibility(f: &Fixture) {
    let [a, p, l] = [1, 2, 4].map(|n| f.c(n));
    let init = |v| hook(0, bc![P1, PU8, v, SPUT, END]);
    let read = bc![P1, SGET, RET];
    let parent = image(&[], &[], vec![init(9)], vec![no_args(1, read.clone())]);
    let child = image(&[p], &[], vec![init(2)], vec![]);
    let start = f.setup(&[], &[f.deployment(2, &parent), f.deployment(4, &child)]);
    for (op, pass) in [(CALLUSEVIEW, false), (CALLEXTVIEW, true)] {
        note(format!(
            "CODE-R04 marker control op={op:?} L.k=2 P.k=9, deployment is separate from execution"
        ));
        let wrapper = wrap(op);
        let mut bill = Bill(48, load(&child) + load(&parent));
        bill.add(wrapper.code_stuff.data.as_ref());
        let record = image(&[], &[l], vec![], vec![wrapper]);
        let stop = if pass { "-" } else { "error:not found" };
        let deployed = run(
            f,
            &start,
            &[f.deployment(1, &record)],
            "",
            &[Prediction::new([0; 4], stop).deployment(&record)],
            true,
        );
        assert!(deployed.reports[0].frames.is_empty());
        if !pass {
            absent(&deployed.snap, a);
            continue;
        }
        check_record(&deployed.snap, a, &record, &[], 0);
        let main = main_check(4, 2);
        bill.add(&read);
        bill.add(&main);
        bill.1 += load(&record);
        let tx = f.tx(401, 99, a, vec![main_raw(main)]);
        let out = run(
            f,
            &deployed.snap,
            &[tx],
            "",
            &[Prediction::new(bill.price(8, 0), "-")],
            true,
        );
        let activation = sites(&out.reports[0], SGET);
        assert_eq!(activation.len(), 1);
        assert_eq!(activation[0].resumed.as_ref().unwrap().last(), Some(&U8(2)));
        check_record(&out.snap, l, &child, &[(1, U8(2))], 0);
        check_record(&out.snap, p, &parent, &[(1, U8(9))], 0);
        check_record(&out.snap, a, &record, &[], 0);
    }
}
