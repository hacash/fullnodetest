use super::*;

fn initializer(k: u8) -> ContractAbstCall {
    hook(0, bc![PBUF, 1, b'k', PU8, k, SPUT, END])
}

fn weave(f: &Fixture, r: &Row) {
    let (frame, fresh, xe, signal, check) =
        (r[3], r[4] == "FRESH", r[5] == "XE", r[6], r[7] == "check");
    let (iso, empty) = (frame == "ISO", frame == "EMPTY");
    let (l, a) = (f.c(1), f.c(3));
    let mut bridge = bc![PNIL, CALLSELFVIEW, 0, 0, 0, 2];
    let pop = bc![PNIL, NTCTL, 25, POP];
    if matches!(frame, "ISO" | "CODE") {
        bridge.extend(&pop);
    }
    bridge.extend(bc![CALLTHIS, 0, 0, 0, 4, RET]);
    let samplers = [
        bc![PNIL, CALLSELFVIEW, 0, 0, 0, 1, RET],
        bc![PNIL, CALL, 8, 0, 0, 0, 0, 1, RET],
    ];
    let l0 = image(
        &[],
        &[],
        vec![initializer(72), hook(1, bc![END])],
        vec![
            no_args(1, bc![P1, RET]),
            no_args(2, samplers[0].clone()),
            no_args(3, bridge.clone()),
            u(4, true, bc![PU8, 72, RET]),
        ],
    );
    let edit = packet(1, vec![], vec![no_args(2, samplers[1].clone())]);
    let l1 = edited(&l0, &edit);
    let mut mid = Vec::new();
    if frame != "USE" {
        mid.extend(bc![PNIL, NTCTL, 23, POP]);
    }
    let replace = frame == "CODE" || empty;
    if replace {
        mid.extend(bc![PNIL, CODE_CALL, 0, 0, 0, 0, 3]);
    } else {
        mid.extend(bc![PNIL, CALL, 5, 0, 0, 0, 0, 3, RET]);
    }
    let mut outer = bc![
        ALLOC, 1, PBUF, 1, b'k', SGET, PUT, 0, PNIL, CALLSELF, 0, 0, 0, 5
    ];
    let mut resumed = bc![PBUF, 1, b'k'];
    resumed.extend(if fresh {
        bc![PBUF, 1, b'k', SGET]
    } else {
        bc![GET0]
    });
    resumed.extend(bc![P1, SUB, SPUT, RET]);
    let inner = bc![
        ALLOC, 1, PUT, 0, PBUF, 1, b'k', DUP, SGET, GET0, SUB, SPUT, PBUF, 1, b't', GET0, SPUT,
        PNIL, NTCTL, 2, POP, GET0, RET
    ];
    let prefix = bc![DUP, P0, EQ];
    let mut bill = Bill::default();
    bill.add(&prefix);
    bill.0 += 2;
    bill.add(&outer);
    if !empty && !iso {
        bill.add(&resumed);
    }
    outer.extend(resumed);
    let reserve = branch(prefix.clone(), outer, inner.clone());
    if !iso {
        bill.add(&prefix);
        bill.0 += 2;
        bill.add(if empty {
            &inner[..inner.len() - 3]
        } else {
            &inner
        });
        if empty {
            bill.1 -= 8;
        }
    }
    let open = bc![NTCTL, 21, RET];
    let mut opening = u(6, true, open.clone());
    opening.pmdf = FuncArgvTypes::from_types(Some(ValueTy::Handle), vec![ValueTy::Bytes]).unwrap();
    let owner = image(
        &[f.c(2)],
        &[l],
        vec![initializer(9)],
        vec![
            no_args(1, bc![P2, RET]),
            u(4, true, reserve),
            no_args(5, mid.clone()),
            opening,
        ],
    );

    let defer = bc![PNIL, NTCTL, 1, POP];
    let mut full = Vec::new();
    if !xe {
        full.extend(&defer);
    }
    full.extend(bc![P0, CALLTHIS, 0, 0, 0, 4]);
    let entered = full.len();
    full.push(POP as u8);
    if xe {
        full.extend(&defer);
    }
    full.extend(match signal {
        "number" => bc![P1, RET],
        "receiver" => bc![PTRUE, RET],
        _ => bc![END],
    });
    let retry = bc![
        PBUF, 1, b'k', SGET, PU8, 9, EQ, AST, PBUF, 1, b'k', PU8, 8, SPUT, PBUF, 1, b't', P0, SPUT,
        PNIL, NTCTL, 2, POP, PNIL, NTCTL, 1, POP, END
    ];
    let amount = bc![P1, ITEMGET, P2, BYTE, P2, EQ];
    let receive = branch(amount.clone(), full.clone(), retry.clone());
    let mut audit = Vec::new();
    // The second callback retains a from the initial lookup, computes 9-a
    // once, stores it, and uses the retained copy in its independent vote.
    audit.extend(bc![
        ALLOC, 2, PUT, 0, PBUF, 1, b't', SGET, PUT, 1, PBUF, 1, b'b', PU8, 9, GET0, SUB, DUP, PUT,
        0, SPUT
    ]);
    audit.extend(if check {
        bc![GET0, P1, GET1, ADD, NEQ, RET]
    } else {
        bc![END]
    });
    let on_x = branch(
        bc![
            PNIL, NTCTL, 28, PBUF, 1, b'x', EQ, AST, PBUF, 1, b'a', SGET, DUP, TNIL
        ],
        bc![PTRUE, RET],
        audit,
    );
    let drain = branch(
        bc![PNIL, NTCTL, 26],
        on_x,
        bc![PBUF, 1, b'a', PBUF, 1, b'k', SGET, SPUT, END],
    );
    let parent = image(
        &[],
        &[],
        vec![initializer(71), hook(50, drain.clone()), hook(65, receive)],
        vec![u(4, true, bc![PU8, 71, RET])],
    );
    let mut lock = guard_payer(f.p);
    assert_item(&mut lock, P0, &[0xaa]);
    lock.extend(bc![DUP, P1, ITEMGET, PU16, 0, 14, EQ, AST]);
    assert_item(&mut lock, P2, a.to_addr().as_bytes());
    lock.extend(bc![
        P3,
        ITEMGET,
        DUP,
        PBUF,
        3,
        0xf8,
        1,
        1,
        EQ,
        SWAP,
        PBUF,
        3,
        0xf8,
        1,
        2,
        EQ,
        OR,
        AST,
        PNIL,
        CALLEXTVIEW,
        0,
        0,
        0,
        0,
        2,
        P1,
        EQ,
        AST,
        PBUF,
        1,
        b'w',
        NTCTL,
        81,
        NOT,
        RET
    ]);
    let (s, w) = script(lock.clone(), &[l], 0xaa);
    let make_payment = |n: u8| {
        let mut body = bc![PBUF, 1, b'x', CALLEXT, 1, 0, 0, 0, 6, NTCTL, 23, POP];
        body.extend(payment_body(Some(s), a.to_addr(), n));
        body.pop();
        body.extend(&pop);
        body.extend(bc![
            if n == 2 && signal == "main" {
                PTRUE
            } else {
                PFALSE
            },
            RET
        ]);
        body
    };
    let mut first = main_raw(make_payment(2));
    if signal == "group" {
        first = select(2, 2, vec![first, main_raw(bc![PTRUE, RET])]);
        bill.0 += 2;
    }
    let tx = f.tx(
        431,
        99,
        a,
        vec![w, s11(vec![first, main_raw(make_payment(1))])],
    );
    let update_tx = f.tx(
        if r[1] == "UT" { 430 } else { 432 },
        99,
        l,
        vec![update(l, edit.clone())],
    );
    let base = f.setup(&[l0.clone(), parent.clone(), owner.clone()], &[]);
    let base = fund(&fund(&base, s, 900_000_000), f.p, 10_000_000_000);
    let updated = r[1] == "UT";
    let tries = num::<usize>(r[27]);
    let stop = match r[15] {
        "a absent" | "audit" => "Deferred",
        "status type" => "Payable",
        x => x,
    };
    let approval = Prediction::new([81, load(&l0), 0, 0], "-").priced(edit.size() as u64);
    bill.0 += num::<i64>(r[29]) - 80 * i64::from(updated || stop == "-");
    bill.1 += load(&owner) + load(&parent) + load(if updated { &l1 } else { &l0 });
    bill.add(if iso || empty {
        &mid[..mid.len() - usize::from(!replace)]
    } else {
        &mid
    });
    bill.add(if iso {
        &bridge[..bridge.len() - 7]
    } else if empty {
        &bridge[..bridge.len() - 1]
    } else {
        &bridge
    });
    if iso {
        bill.1 -= 8;
    }
    bill.add(&samplers[usize::from(updated)]);
    bill.0 += 2;
    for i in 0..tries {
        let main = make_payment(2 - i as u8);
        bill.add(
            if i == 0 && (iso || empty || matches!(signal, "receiver" | "number")) {
                &main[..main.len() - 6]
            } else {
                &main
            },
        );
        bill.add(&open);
        bill.add(&lock);
        bill.1 += 6;
        bill.add(&samplers[usize::from(updated)]);
        bill.0 += 2;
        bill.add(&amount);
        bill.0 += 2;
        bill.add(if i == 1 {
            &retry
        } else if iso || empty {
            &full[..entered]
        } else {
            &full
        });
    }
    for kind in r[13].bytes() {
        if kind == b'E' {
            bill.path(&drain, &[false]);
        }
        if kind == b'X' {
            bill.path(&drain, &[true, r[15] == "a absent"]);
            if r[15] == "a absent" {
                bill.1 -= 1;
            }
        }
    }
    let payment = Prediction::new(bill.price(num(r[30]), 40 * num::<i64>(r[28])), stop);
    let (txs, pred) = if updated {
        ([update_tx, tx], vec![approval, payment])
    } else {
        (
            [tx, update_tx],
            if stop == "-" {
                vec![payment, approval]
            } else {
                vec![payment]
            },
        )
    };
    let out = run(f, &base, &txs, r[2], &pred, true);
    let rep = &out.reports[usize::from(updated)];
    assert_eq!(out.blocks, num::<u64>(r[18]));
    assert_eq!(sites(rep, CODE_CALL).len(), usize::from(replace));
    let samples = rep
        .frames
        .iter()
        .filter(|fr| fr.code == samplers[usize::from(updated)])
        .map(|fr| fr.returned.clone())
        .collect::<Vec<_>>();
    assert_eq!(samples.len(), 1 + tries);
    assert_eq!(samples[0], Some(Value::U8(1)));
    assert_eq!(samples[1], Some(Value::U8(num(r[8]))));
    let mut writes = Vec::new();
    if r[9] != "-" {
        writes.extend([format!("k={}", r[9]), format!("t={}", r[8])]);
    }
    if r[10] != "-" {
        writes.push(format!("k={}", r[10]));
    }
    if tries == 2 {
        writes.extend(["k=8".into(), "t=0".into()]);
    }
    if r[14] != "-" {
        writes.extend([format!("a={}", &r[14][..1]), format!("b={}", &r[14][1..])]);
    }
    assert_eq!(
        key_trace(rep)
            .into_iter()
            .filter(|e| e.contains('='))
            .collect::<Vec<_>>(),
        writes
    );
    check_record(
        &out.snap,
        l,
        if r[19] == "1" { &l1 } else { &l0 },
        &[(b'k', Value::U8(72))],
        0,
    );
    check_record(&out.snap, f.c(2), &parent, &[(b'k', Value::U8(71))], 0);
    check_record(
        &out.snap,
        a,
        &owner,
        &ascii_status(b"ktab", &r[22..=25]),
        100_000_000 * num::<u64>(r[21]),
    );
    assert_eq!(zbal(&out.snap, s), 100_000_000 * num::<u64>(r[20]));
}
#[test]
fn settlement() {
    let f = Fixture::new();
    let main = cases("FUS");
    let table = rows(include_str!("../../../semantics/hvm/weave.tsv"));
    assert_eq!((main.len(), table.len()), (80, 328));
    for r in &table {
        let c = main.iter().find(|c| c[15].starts_with(r[0]));
        projection(c, r[0], || {
            if let Some(c) = c {
                assert_eq!(c[8], r[16]);
            }
            weave(&f, r);
        });
    }
    finish();
}
