// Reuse the installed read selectors. A View to B resolves Q.r
// while keeping B's own status. A private reader is also legal via View.
fn next_call(
    f: &Fixture,
    id: usize,
    parent: &Snap,
    records: &[ContractSto],
    addresses: &[ContractAddress; 5],
    value: &Value,
    original: Vec<Action>,
    cost: Cost,
) {
    let a = addresses[4];
    let mut plan = Prediction::new(cost, "-");
    let mut checks = vec![];
    let mut actions = original;
    let mut alt = parent.clone();
    let mut expected_record = None;
    match id {
        47 | 49..=52 => return,
        10 | 24 => {
            let read = reader(parent);
            let vm = VMStateRead::wrap(&read);
            let d = f.c(6);
            assert!(vm.contract(&d).unwrap().is_none());
            assert!(vm.contract_edition(&d).unwrap().is_none());
            assert!(vm.ctrtstatus(&d).unwrap().is_none());
            return;
        }
        18 | 28 | 45 => (),
        27 | 29 => {
            let mut code = if id == 27 {
                bc![P1, P2, P2, PACKTUPLE]
            } else {
                bc![PBUF, 1, 1, CU8]
            };
            code.extend(bc![CALLEXT, 1, 0, 0, 0, 4, POP, P0, RET]);
            let mut bill = Bill(48, load(&records[4]));
            bill.add(&code);
            bill.add(&put(1));
            bill.add(&bc![P0, RET]);
            plan.cost = bill.price(64, 0);
            actions = vec![main_raw(code)];
        }
        31 => {
            let code = [tuple(15), bc![CALLEXT, 1, 0, 0, 0, 9, POP, P0, RET]].concat();
            let mut bill = Bill(
                48,
                load(&records[4]) + load(&records[1]) + load(&records[0]) + 7,
            );
            bill.add(through(&code, CALLEXT));
            plan = Prediction::new(bill.price(0, 0), "miss");
            actions = vec![main_raw(code)];
        }
        34 | 35 => {
            let child = if id == 34 {
                bc![HGROW, 1, HREADU, 0, RET]
            } else {
                bc![ALLOC, 1, P0, RET]
            };
            let mut changed = records.to_vec();
            let target = changed[4]
                .userfuncs
                .as_mut()
                .iter_mut()
                .find(|v| v.sign[3] == 6)
                .unwrap();
            *target = if id == 34 {
                u(6, false, child.clone())
            } else {
                no_args(6, child.clone())
            };
            let mut bill = Bill(48, load(&changed[4]));
            let code = bc![PNIL, CALLEXT, 1, 0, 0, 0, 4, POP, P0, RET];
            bill.add(&code);
            bill.add(
                changed[4]
                    .userfuncs
                    .as_list()
                    .iter()
                    .find(|v| v.sign[3] == 4)
                    .unwrap()
                    .code_stuff
                    .data
                    .as_ref(),
            );
            bill.add(&child);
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
            alt = f.setup(&changed, &init);
            expected_record = Some(changed[4].clone());
            plan.cost = bill.price(0, 0);
            actions = vec![main_raw(code)];
        }
        40 => {
            let code = bc![PU8, 29, CALLEXT, 1, 0, 0, 0, 4, POP, P0, RET];
            let mut bill = Bill(48, load(&records[4]) + load(&records[2]));
            bill.add(&code);
            for _ in 0..29 {
                bill.add(&bc![
                    DUP, P0, EQ, BRSL, 0, 0, P1, SUB, CALLSELF, 0, 0, 0, 4, RET
                ]);
            }
            bill.add(&bc![
                DUP, P0, EQ, BRSL, 0, 0, PNIL, CODE_CALL, 0, 0, 0, 0, 6, P0, RET
            ]);
            plan.cost = bill.price(0, 0);
            actions = vec![main_raw(code)];
        }
        44 => {
            // The same callee can return this tuple. Extract its first
            // scalar in Main before entry status classification.
            let code = bc![PNIL, CALLEXT, 1, 0, 0, 0, 4, P0, ITEMGET, RET];
            plan.cost[0] += 2;
            // ITEMGET reads the 16-item tuple and copies a scalar.
            plan.cost[1] += 16 / 4 + 1;
            actions = vec![main_raw(code)];
        }
        _ => {
            checks = match id {
                1 | 2 => vec![(1, U8(20))],
                4..=7 | 11 => vec![(0, U8(30))],
                8 => vec![(4, U8(11)), (0, U8(31))],
                9 => vec![(3, U8(50)), (2, U8(40))],
                14 | 15 | 17 => vec![(2, U8(40))],
                38 => vec![(4, U8(5)), (2, U8(40))],
                48 => vec![(3, U8(41)), (2, U8(40))],
                _ => vec![(4, value.clone())],
            };
            let mut bill = Bill(48, 0);
            let mut storage = 0;
            let mut calls = vec![];
            for (i, v) in &checks {
                bill.1 += load(&records[*i]);
                if *i == 3 {
                    bill.1 += load(&records[0]);
                }
                calls.extend(bc![PNIL, CALLEXTVIEW, *i + 1, 0, 0, 0, 3, POP]);
                bill.add(&bc![PU8, b'k', SGET, RET]);
                storage += 8 * v.val_size() as i64;
            }
            calls.push(END as u8);
            bill.add(&calls);
            plan.cost = bill.price(storage, 0);
            actions = vec![main_raw(calls)];
        }
    }
    let tx = if checks.is_empty() {
        f.tx(753, 99, a, actions)
    } else {
        f.multi(753, 99, addresses, actions, false)
    };
    note(format!(
        "CALL-{id:03} next gas={:?} reads={checks:?}",
        plan.cost
    ));
    let out = run(f, &alt, &[tx], "", &[plan], true);
    let rep = &out.reports[0];
    match id {
        18 => {
            let heights = sites(rep, ACTENV);
            assert_eq!(heights.len(), 2);
            for site in heights {
                assert_eq!(
                    site.resumed.as_ref().unwrap().last(),
                    Some(&Value::U64(900_001))
                );
            }
        }
        27 | 29 => check_record(&out.snap, a, &records[4], &[(b'k', U8(1))], 0),
        28 => {
            assert_eq!(rep.frames[1].returned, Some(Value::Address(f.p)));
            assert_eq!(
                sites(rep, CALLEXT)[0].resumed.as_ref().unwrap().last(),
                Some(&Value::Bytes(f.p.encode()))
            );
        }
        31 => assert_eq!(rep.frames.len(), 1),
        34 | 35 => {
            assert_eq!(rep.frames[2].returned, Some(U8(0)));
            check_record(
                &out.snap,
                a,
                expected_record.as_ref().unwrap(),
                &[(b'k', U8(10))],
                0,
            );
        }
        40 => {
            assert_eq!(sites(rep, CALLSELF).len(), 29);
            assert_eq!(sites(rep, CODE_CALL).len(), 1);
        }
        44 => assert_eq!(rep.frames[0].returned, Some(U8(0))),
        45 => assert_eq!(sites(rep, LOG1).len(), 10),
        _ => {
            let reads = sites(rep, SGET);
            assert_eq!(reads.len(), checks.len());
            for ((_, expected), read) in checks.iter().zip(reads) {
                assert_eq!(read.resumed.as_ref().unwrap().last(), Some(expected));
            }
        }
    }
}
