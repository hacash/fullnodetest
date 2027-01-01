fn code_read(f: &Fixture, head: &Snap, who: ContractAddress, record: &ContractSto, expected: u8) {
    let main = main_check(1, expected);
    let mut bill = Bill(48, load(record));
    bill.add(&main);
    bill.add(&bc![PU8, expected, RET]);
    let tx = f.tx(553, 99, who, vec![main_raw(main)]);
    let out = run(
        f,
        head,
        &[tx],
        "",
        &[Prediction::new(bill.price(0, 0), "-")],
        true,
    );
    assert_eq!(out.reports[0].frames[1].returned, Some(U8(expected)));
}

fn next_deploy(
    f: &Fixture,
    id: usize,
    head: &Snap,
    record: &ContractSto,
    main: Vec<u8>,
    deps: &[(u32, ContractSto)],
) {
    let [a, p, q, l] = [1, 2, 3, 4].map(|n| f.c(n));
    let mut probe = record.clone();
    let mut caller = main;
    let mut arg = vec![];
    let mut nonce = 1;
    let mut price = Bill::default();
    let mut extra = vec![];
    let mut state = vec![];
    let mut storage = 0;
    let mut parent = head.clone();
    let mut reason = "-";
    let mut deploy = true;
    let dep = |n| &deps.iter().find(|v| v.0 == n).unwrap().1;
    match id {
        1 => return code_read(f, head, a, record, 7),
        2 | 9 => (),
        3 => reason = "error:already exists",
        5 => {
            let lib = image(&[], &[], vec![], vec![value(4)]);
            extra.push((4, lib));
        }
        8 | 21 | 24 => {
            deploy = false;
            if id == 8 {
                storage = 8;
                state.push((b'k', U8(3)));
            }
            if id == 21 {
                price.1 += load(dep(2)) + load(dep(4));
                price.add(&bc![PU8, 2, RET]);
            }
        }
        11 => {
            arg = vec![1; 1280];
            price = Bill(82, load(&probe));
        }
        12 => probe = image(&[], &[], vec![], vec![value(7)]),
        13 => {
            let body = bc![PNIL, CALLUSEVIEW, 0, 0, 0, 0, 1, POP, END];
            probe = image(&[], &[l], vec![hook(0, body.clone())], vec![]);
            price = Bill(80, load(&probe) + load(dep(4)));
            price.add(&body);
            price.add(&bc![PU8, 1, RET]);
        }
        14 => {
            nonce = 5;
            probe = image(&[q, p], &[], vec![], vec![]);
            reason = "error:is declared by inherit parents";
        }
        15 => {
            let sibling = image(&[], &[], vec![], vec![]);
            parent = f.setup(&[], &[f.deployment(3, &sibling), f.deployment(2, dep(2))]);
            let owner = dep(2);
            price = Bill(80, load(&probe) + load(owner));
            price.add(owner.abstcalls.as_list()[0].code_stuff.data.as_ref());
            state.push((b'k', U8(1)));
            storage = 64;
        }
        17 => {
            nonce = 5;
            probe = image(&[p, q], &[q], vec![], vec![]);
        }
        18 => probe = image(&[], &[p], vec![], vec![]),
        19 => probe = image(&[q], &[], vec![], vec![]),
        20 => probe = image(&[], &[l], vec![], vec![wrap(CALLEXTVIEW)]),
        23 => {
            probe = image(
                &[p],
                &[],
                vec![],
                vec![untyped(1, bc![RET, CALL, 2, 0, 0, 0, 0, 3, PNIL], true)],
            )
        }
        25 => {
            probe = image(
                &[],
                &[l],
                vec![],
                vec![no_args(4, bc![PBUF, 1, 1, CALLUSEPURE, 0, 0, 0, 0, 3, RET])],
            )
        }
        26 => probe = image(&[], &[], vec![], vec![rv(true)]),
        27 | 28 => {
            deploy = id == 28;
            caller = bc![
                PU8, 255, PU16, 0, 7, P2, PACKTUPLE, CALLEXT, 1, 0, 0, 0, 1, PU16, 0, 255, EQ, AST,
                END
            ];
            if id == 28 {
                caller = bc![
                    PU16, 0, 255, PU8, 7, P2, PACKTUPLE, CALLEXT, 1, 0, 0, 0, 1, PU16, 0, 255, EQ,
                    AST, END
                ];
            }
        }
        29 => {
            probe = image(
                &[],
                &[l],
                vec![],
                vec![typed(
                    4,
                    true,
                    &[],
                    Some(ValueTy::U16),
                    bc![PNIL, CODE_CALL, 0, 0, 0, 0, 3],
                )],
            );
            price.1 += load(dep(4));
            price.add(&bc![PU16, 1, 0, RET]);
        }
        4 | 10 | 16 | 22 => return, // immutable records, status, or prior R04 pair
        _ => unreachable!(),
    }
    let mut actions = vec![];
    if !caller.is_empty() {
        price.0 += 48;
        price.1 += load(&probe);
        price.add(&caller);
        price.add(probe.userfuncs.as_list()[0].code_stuff.data.as_ref());
    }
    let mut pred = Prediction::new(price.price(storage, 0), reason);
    for (n, record) in &extra {
        actions.push(install(*n, record, vec![]));
        pred = pred.deployment(record);
    }
    if deploy {
        actions.push(install(nonce, &probe, arg));
        pred = pred.deployment(&probe);
    }
    if !caller.is_empty() {
        actions.push(main_raw(caller));
    }
    note(format!(
        "CODE-{id:03} next deploy={deploy}, gas={:?}",
        pred.cost
    ));
    let tx = f.tx(554, 99, f.c(nonce), actions);
    let out = run(f, &parent, &[tx], "", &[pred], true);
    if id == 14 {
        absent(&out.snap, f.c(nonce));
        return;
    }
    check_record(&out.snap, f.c(nonce), &probe, &state, 0);
    for (n, record) in &extra {
        check_record(&out.snap, f.c(*n), record, &[], 0);
    }
    if matches!(id, 27..=29) {
        assert_eq!(
            sites(&out.reports[0], CALLEXT)[0]
                .resumed
                .as_ref()
                .unwrap()
                .last(),
            Some(&Value::U16(if id == 29 { 256 } else { 255 }))
        );
    }
}

fn next_revision(
    f: &Fixture,
    id: usize,
    parent: &Snap,
    installed: &ContractSto,
    status: &[(u8, Value)],
    deps: &[(u32, ContractSto)],
) {
    let [a, l, k, b] = [1, 4, 5, 6].map(|n| f.c(n));
    let mut body = packet(1, vec![], vec![value(3)]);
    let mut sign = 2;
    let mut reason = "-";
    match id {
        30 | 32 => reason = "miss",
        31 => {
            let mut first = packet(1, vec![], vec![]);
            first.library_replace_at = replace_slots(&[(0, l)]);
            first.library_add = ContractAddrListW1::from(vec![k]).unwrap();
            let mut second = packet(2, vec![], vec![]);
            second.library_replace_at = replace_slots(&[(1, b)]);
            assert_eq!((first.size(), second.size()), (54, 33));
            let mut interim = edited(installed, &first);
            interim.library = ContractAddrListW1::from(vec![l, k]).unwrap();
            let mut complete = edited(&interim, &second);
            complete.library = ContractAddrListW1::from(vec![l, b]).unwrap();
            let pred = [
                authorize(installed, 1, &first, "-"),
                authorize(&interim, 1, &second, "-"),
            ];
            let txs = [
                f.tx(555, 99, a, vec![update(a, first)]),
                f.tx(556, 99, a, vec![update(a, second)]),
            ];
            let out = run(f, parent, &txs, "J", &pred, true);
            check_record(&out.snap, a, &complete, status, 0);
            return;
        }
        33 | 37 => (),
        34 | 35 => return code_read(f, parent, a, installed, 3),
        36 | 38 => return,
        39 | 40 => {
            sign = 1;
            reason = "Change";
            body = if id == 39 {
                packet(1, vec![approve(1, None, false)], vec![])
            } else {
                packet(2, vec![], vec![value(4)])
            };
        }
        41 => {
            sign = 1;
            reason = "Change";
            body = packet(2, vec![], vec![]);
            body.library_replace_at = replace_slots(&[(0, l)]);
        }
        42 => {
            sign = 1;
            body = packet(3, vec![], vec![value(3)]);
        }
        43 => body = packet(1, vec![], vec![value(1)]),
        _ => unreachable!(),
    }
    let mut pred = authorize(installed, sign, &body, reason);
    if id == 30 {
        // With no local J the resolver also checks P before reporting a miss.
        pred.cost[1] += load(&deps.iter().find(|(n, _)| *n == 2).unwrap().1);
    }
    if id == 41 {
        pred.cost[0] += 2;
        pred.cost[1] += load(&deps.iter().find(|(n, _)| *n == 5).unwrap().1);
    }
    let after = if reason == "-" {
        edited(installed, &body)
    } else {
        installed.clone()
    };
    let tx = f.tx(555, 99, a, vec![update(a, body)]);
    note(format!(
        "CODE-{id:03} continuation approval {sign} stop={reason}"
    ));
    let out = run(f, parent, &[tx], "", &[pred], true);
    check_record(&out.snap, a, &after, status, 0);
    if id == 41 {
        assert_eq!(out.reports[0].frames[1].returned, Some(Value::Bool(true)));
    }
}
