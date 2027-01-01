// Regenerate the reverse-order name batches for a supplied cardinality.
// One set is rejected at the wire limit, the other is its nearest prefix.
fn smelt_query(q: &mut Queries, history: &[DiamondSmelt], id: usize, over: bool) {
    for (op, limit) in [(0x15, 25), (0x16, 160), (0x17, 128), (0x18, 40)] {
        if id != 27 && op != 0x15 + id - 28 {
            continue;
        }
        let n = limit + usize::from(over);
        let mut req = vec![n as u8];
        let mut expected = vec![];
        for i in (1..=n).rev() {
            let m = &history[i - 1];
            req.extend(m.diamond.encode());
            if matches!(op, 0x15 | 0x16) {
                expected.extend((i as u64).to_be_bytes());
            }
            if matches!(op, 0x15 | 0x17) {
                expected.extend(visual(m));
            }
            if matches!(op, 0x15 | 0x18) {
                expected.extend(m.life_gene.encode());
            }
        }
        q.view(op as u8, req, Bytes(expected));
    }
}
fn next_env(f: &Fixture, id: usize, head: &Snap, history: &[DiamondSmelt], paid: u64) {
    let (m, a, b, c) = (
        f.p,
        addr(&f.other),
        addr(&account("environment recipient")),
        f.c(1),
    );
    let mut actions = vec![];
    let mut q = Queries::new();
    let mut edge = 0;
    let mut cosign = false;
    let set = |keys: &[Address]| {
        let mut data = vec![keys.len() as u8];
        for k in keys {
            data.extend(k.as_bytes());
        }
        data
    };
    let mut parent = head.clone();
    match id {
        1 => q.env(1, U64(H)),
        2 => {
            let mut second = Queries::new();
            second.view(
                1,
                a.encode(),
                Bytes([vec![0; 12], Amount::zero().encode()].concat()),
            );
            second.body.push(END as u8);
            actions.push(s11(vec![main_raw(bc![END]), main_raw(second.body)]));
            edge = 40;
        }
        3 => q.view(0x22, vec![], Value::Nil),
        4 | 6 => {
            let message = if id == 4 { b"a" } else { b"A" };
            actions.push(msg(message));
            q.view(0x22, vec![], Bytes(message.to_vec()));
        }
        7 => {
            actions.push(blob(vec![0, 255, 1]));
            q.view(0x23, vec![1, 0, 0, 0, 0], Value::Nil);
        }
        8 => {
            cosign = true;
            actions.push(send(a, b, 9));
            edge = 423;
            q.view(2, asset(a), U64(0));
            q.view(2, asset(b), U64(9));
        }
        9 => q.env(5, U8(0)),
        10 => {
            actions.push(blob(vec![255; 1281]));
            q.view(0x23, vec![0, 0, 0, 5, 0], Bytes(vec![255; 1280]));
            q.view(0x23, vec![0, 5, 0, 5, 1], Bytes(vec![255]));
        }
        11 => q.view(10, set(&[b, m, a]), U8(1)),
        12 => q.view(11, [set(&[m, b]), vec![1]].concat(), Bool(true)),
        13 => q.view(10, set(&[m, b]), U8(1)),
        14 => {
            let mut keys = vec![m];
            keys.extend((1..200).map(|i| addr(&account(&format!("non-signing candidate {i}")))));
            q.view(11, [set(&keys), vec![201]].concat(), Value::Nil);
        }
        15 => {
            let settled = 9_900_000_000 - 10_000 - 500 * paid;
            assert_eq!(zbal(head, m), settled);
            q.view(
                1,
                m.encode(),
                Bytes([vec![0; 12], zhu(settled).encode()].concat()),
            );
        }
        16 => q.view(3, concatenate(a, &[10]), Value::Nil),
        17 => {
            // The alternative initial amount is exactly 2 zhu. Rebuild
            // the opening record to avoid rounding a half-zhu payment.
            parent = fund(head, a, 2);
            q.view(3, concatenate(a, &[1]), U64(2));
        }
        18 => q.view(
            4,
            fold(1025).encode(),
            Bytes([vec![2], 1000u64.to_be_bytes().to_vec(), a.encode()].concat()),
        ),
        19 => q.view(2, concatenate(a, &fold(1026).encode()), U64(0)),
        20 | 21 => {
            let mut req = concatenate(a, &[2]);
            req.extend(fold(1025).encode());
            req.push(if id == 20 { 7 } else { 6 });
            if id == 20 {
                req.extend(fold(1025).encode());
                req.push(6);
            } else {
                req.extend([2, 0]);
            }
            q.view(5, req, Bool(false));
        }
        22 => {
            let mut req = concatenate(a, &[32]);
            req.extend(fold(1025).encode().repeat(32));
            q.view(
                6,
                req,
                Bytes([vec![32], 7u64.to_be_bytes().repeat(32)].concat()),
            );
        }
        24 | 25 => {
            let n = if id == 24 { 1 } else { 51 };
            for chunk in history[..n].iter().rev().collect::<Vec<_>>().chunks(50) {
                let mut req = vec![chunk.len() as u8];
                for m in chunk {
                    req.extend(m.diamond.encode());
                }
                q.view(0x14, req, Bytes(a.encode().repeat(chunk.len())));
            }
        }
        26 => q.view(
            0x12,
            [history[0].diamond.encode(), vec![0]].concat(),
            Bytes(b"a".to_vec()),
        ),
        27..=31 => {
            if id == 27 {
                cosign = true;
                let list = field::DiamondNameListMax200::from(vec![history[0].diamond]).unwrap();
                actions.push(Action::TransferHacdFromTo(TransferHacdFromTo::new(
                    a.into(),
                    b.into(),
                    list,
                )));
            }
            smelt_query(&mut q, history, id, false);
        }
        _ => unreachable!(),
    }
    if id != 2 {
        q.body.push(END as u8);
        actions.push(main_raw(q.body));
    }
    if q.stop == "-" {
        q.c += 1;
    }
    let mut plan = Prediction::new([q.c, q.r, 0, edge], q.stop);
    let mut third;
    let (fixture, tx) = if id == 15 {
        third = Fixture::new();
        third.other = account("environment recipient");
        plan.secondary = true;
        let tx = signed(
            3,
            &[&third.other],
            &[b],
            zhu(10_000),
            99,
            NOW - 458,
            actions,
        );
        (&third, tx)
    } else {
        (f, f.multi(542, 99, &[c], actions, cosign))
    };
    note(format!(
        "ENV next {id} gas={:?} outcome={}",
        plan.cost, q.stop
    ));
    let out = run(fixture, &parent, &[tx], "", &[plan], true);
    assert_eq!(query_results(&out.reports[0]), q.expected);
    if id == 2 {
        assert_eq!(out.reports[0].frames.len(), 1);
    }
    if id == 8 {
        assert_eq!((amount(&out.snap, a), amount(&out.snap, b)), (0, 9));
    }
    if id == 27 {
        let owner = MintStateRead::wrap(&reader(&out.snap))
            .diamond(&history[0].diamond)
            .unwrap()
            .unwrap();
        assert_eq!(owner.address, b);
    }
}

fn next_context(
    f: &Fixture,
    id: usize,
    head: &Snap,
    images: &[ContractSto; 3],
    mut actions: Vec<Action>,
    bill: Bill,
    script_owner: Option<Address>,
) {
    let (m, a, b) = (f.p, addr(&f.other), addr(&account("environment recipient")));
    let (l, k, c) = (f.c(1), f.c(2), f.c(3));
    let (lc, kc, cc) = (l.to_addr(), k.to_addr(), c.to_addr());
    let mut parent = head.clone();
    let mut price = Bill(48, 0);
    let mut j = 0;
    let mut expected = vec![];
    match id {
        32..=35 => {
            let index = if id <= 33 { 2 } else { 1 };
            let op = match id {
                33 => CALLUSEVIEW,
                35 => CALLEXT,
                _ => CALLEXTVIEW,
            };
            let main = bc![PNIL, op, index, 0, 0, 0, 1, POP, END];
            let record = &images[if index == 2 { 0 } else { 2 }];
            price.1 += load(record);
            price.add(&main);
            price.add(record.userfuncs.as_list()[0].code_stuff.data.as_ref());
            actions.clear();
            expected = match id {
                32 => [lc, m, f.chain.miner].map(Value::Address).to_vec(),
                33 => {
                    price.1 += 8 + 1 + 1 + 1;
                    vec![U64(102), Value::Address(m)]
                }
                34 => {
                    actions.push(msg(b"m"));
                    price.1 -= 1;
                    vec![U8(1)]
                }
                35 => vec![Bool(false), Bool(true)],
                _ => unreachable!(),
            };
            actions.push(main_raw(main));
        }
        36 => {
            price = bill;
            j = 423;
            let who = script_owner.unwrap();
            for first in [true, false] {
                expected.extend([
                    Value::Address(who),
                    Value::Address(m),
                    Bool(first),
                    Value::Address(who),
                    U64(1),
                ]);
            }
        }
        37 | 38 | 39 | 42 => {
            let mut q = Queries::new();
            let holdings = match id {
                37 => vec![(script_owner.unwrap(), 9)],
                38 => vec![(cc, 5), (kc, 5)],
                39 => vec![(kc, 1)],
                42 => vec![(cc, 5), (kc, 3), (b, 2)],
                _ => unreachable!(),
            };
            for (who, n) in holdings {
                q.view(3, asset(who), U64(n));
            }
            price = Bill(q.c, q.r);
            expected = q.expected;
            if id == 39 {
                let retry = bc![PNIL, CALLEXT, 3, 0, 0, 0, 1, AST];
                price.add(&retry);
                price.add(images[1].userfuncs.as_list()[0].code_stuff.data.as_ref());
                price.1 += load(&images[1]);
                q.body.extend(retry);
                expected.push(Bool(true));
            }
            q.body.push(END as u8);
            price.0 += 1;
            actions = vec![main_raw(q.body)];
        }
        40 => {
            actions.remove(0);
            price = bill;
            price.0 += 1;
            price.1 += 423;
            expected.push(U8(0));
            j = 40;
        }
        41 => {
            // Independent installation. The replacement library reports
            // the current address so Use.View has an observable result.
            let reader = bc![NTENV, 1, POP, P0, RET];
            let pay = [
                balance_checks(&[kc]),
                bc![PNIL, CALLUSEVIEW, 0, 0, 0, 0, 1, POP, END],
            ]
            .concat();
            let mut changed = images.clone();
            changed[0] = image(&[], &[], vec![], vec![no_args(1, reader.clone())]);
            changed[1] = image(&[], &[l], vec![hook(68, pay.clone())], vec![]);
            parent = issue(&setup(f, &changed), a, &[(a, 7)]);
            price = Bill(80, load(&changed[0]) + load(&changed[1]));
            price.add(&reader);
            price.add(&pay);
            j = 423;
            expected.extend([U64(2), Value::Address(kc)]);
        }
        _ => unreachable!(),
    }
    let tx = f.multi(543, 99, &[c, l, k], actions, id == 41);
    note(format!(
        "ENV-{id:03} next {:?}, gas={:?}",
        expected,
        price.price(0, j)
    ));
    let out = run(
        f,
        &parent,
        &[tx],
        "",
        &[Prediction::new(price.price(0, j), "-")],
        true,
    );
    assert_eq!(query_results(&out.reports[0]), expected);
    match id {
        36 => assert_eq!(
            (
                amount(&out.snap, script_owner.unwrap()),
                amount(&out.snap, b)
            ),
            (1, 8)
        ),
        40 => assert_eq!((amount(&out.snap, cc), amount(&out.snap, kc)), (5, 5)),
        41 => assert_eq!((amount(&out.snap, a), amount(&out.snap, kc)), (5, 2)),
        42 => assert_eq!(out.reports[0].frames.len(), 1),
        _ => (),
    }
}
