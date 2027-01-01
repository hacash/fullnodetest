use super::*;

fn lock(f: &Fixture, a: Address) -> Vec<u8> {
    let mut code = guard_payer(f.p);
    assert_item(&mut code, P0, &[0xaa]);
    code.extend(bc![DUP, P1, ITEMGET, PU16, 0, 14, EQ, AST]);
    assert_item(&mut code, P2, a.as_bytes());
    code.extend(bc![
        P3, ITEMGET, DUP, PBUF, 3, 0xf8, 1, 1, EQ, SWAP, DUP, PBUF, 3, 0xf8, 1, 2, EQ, SWAP, PBUF,
        3, 0xf8, 1, 3, EQ, OR, OR, AST, END
    ]);
    code
}
fn receipt(f: &Fixture, rows: &[Row], primary: &[Row]) {
    let b = num::<usize>(rows[0][1]);
    let prior = rows[0][2] == "1";
    let strategy = rows[0][3];
    let a = f.c(3);
    let filler = vec![0x5a; b - 1];
    let mut init = bc![PBUF, 1, b'f'];
    put_literal(&mut init, &filler);
    init.extend(bc![SPUT, PBUF, 1, b'r', PU16, 0, 7, SPUT, END]);
    let del = bc![PBUF, 1, b'r', PNIL, SPUT];
    let mut approve = guard_payer(f.p);
    if strategy == "APPROVE" {
        approve.extend(&del);
    }
    approve.push(END as u8);
    let book = bc![PBUF, 1, b'q', SWAP, SPUT, PNIL, NTCTL, 1, POP, P0, RET];
    let receive = bc![P1, ITEMGET, P2, BYTE, CALL, 5, 0, 0, 0, 0, 3, POP, END];
    let old_defer = bc![PBUF, 1, b'd', PBUF, 1, b'q', SGET, SPUT, END];
    let lib = image(&[], &[], vec![], vec![u(3, true, book.clone())]);
    let receiver = image(
        &[],
        &[f.c(1)],
        vec![hook(50, old_defer), hook(65, receive.clone())],
        vec![],
    );
    let issuer = image(
        &[f.c(2), f.c(1)],
        &[],
        vec![hook(0, init), hook(1, approve.clone())],
        vec![],
    );
    let mut before = Vec::new();
    if strategy == "EARLY" {
        before.extend(&del);
    }
    before.extend(bc![PBUF, 1, b'd', PBUF, 1, b'q', SGET, CU64, SPUT]);
    let mut defer = before.clone();
    if strategy == "LATE" {
        defer.extend(&del);
    }
    defer.push(END as u8);
    let edit = packet(1, vec![hook(50, defer.clone())], vec![]);
    let next = edited(&issuer, &edit);
    let up = f.tx(520, 99, a, vec![update(a, edit.clone())]);
    let code = lock(f, a.to_addr());
    let (s, w) = script(code.clone(), &[], 0xaa);
    let pay_body = |amount, refuse| {
        let mut body = payment_body(Some(s), a.to_addr(), amount);
        body.pop();
        body.extend(bc![if refuse { PTRUE } else { PFALSE }, RET]);
        body
    };
    let setup = Chain::new(addr(&account("receipts miner")));
    let deploy = [&lib, &receiver, &issuer]
        .iter()
        .enumerate()
        .map(|(n, im)| f.deployment(n as u32 + 1, im))
        .collect::<Vec<_>>();
    let initial = fund(
        &setup.parent(if prior { 899_998 } else { 899_999 }),
        f.p,
        100_000_000_000,
    );
    let mut parent = setup.block(&initial, &deploy).unwrap();
    parent = fund(&parent, s, 900_000_000);
    if prior {
        let tx = f.tx(518, 99, a, vec![w.clone(), main_raw(pay_body(1, false))]);
        parent = setup.block(&parent, &[tx]).unwrap();
    }
    parent = fund(&parent, f.p, 100_000_000_000);
    let mut opening = vec![(b'f', Value::Bytes(filler.clone())), (b'r', Value::U16(7))];
    if prior {
        opening.extend([(b'q', Value::U8(1)), (b'd', Value::U8(1))]);
    }
    check_record(
        &parent,
        a,
        &issuer,
        &opening,
        if prior { 100_000_000 } else { 0 },
    );
    // The origin-only replay records the common deployment and optional
    // prior receipt without replaying any of the six later scenarios.
    if primary.is_empty() {
        let root = publication::digest(&publication::materialize(&parent));
        note(format!("ROOT {root}"));
        return;
    }
    let mut price = Bill(80, load(&issuer) + 1);
    price.add(&approve);
    let uc = price.price(if strategy == "APPROVE" { 32 } else { 0 }, 0);
    for r in rows {
        let main = primary.iter().find(|c| c[15].starts_with(r[0]));
        projection(main, r[0], || {
            assert_eq!((r[1], r[2], r[3]), (rows[0][1], rows[0][2], rows[0][3]));
            if let Some(c) = main {
                assert_eq!(c[8], r[11]);
            }
            let (early, late) = (r[10] == "q", r[10] == "d");
            let mut children = vec![main_raw(pay_body(2, r[4] != "one"))];
            if r[4] == "divert" {
                children.push(fallback(f));
            }
            if r[4] == "retry" {
                children.push(main_raw(pay_body(3, false)));
            }
            let tx = f.tx(521, 99, a, vec![w.clone(), s11(children)]);
            let n = num::<i64>(r[23]);
            let d = num::<i64>(r[26]);
            assert_eq!(num::<i64>(r[28]), 80 + 192 * n + 80 * d);
            let mut bill = Bill(192 * n + 80 * d, load(&lib) + load(&receiver) + load(&next));
            for i in 0..n {
                let payment = pay_body(2 + i as u8, i == 0 && r[4] != "one");
                bill.add(if early {
                    &payment[..payment.len() - 2]
                } else {
                    &payment
                });
                bill.add(&code);
                // The 5-item witness costs one extra resource on each of four ITEMGETs.
                bill.1 += 2 + 4;
                bill.add(if early {
                    &receive[..receive.len() - 2]
                } else {
                    &receive
                });
                bill.add(if early { &book[..5] } else { &book });
            }
            if d != 0 {
                bill.add(if late { &before } else { &defer });
            }
            let storage = 64 * n
                + 296 * d
                + 32 * i64::from(d == 1 && (strategy == "EARLY" || (strategy == "LATE" && !late)));
            assert_eq!(num::<i64>(r[27]), uc[2] + storage);
            let pred = [
                Prediction::new(uc, "-").priced(edit.size() as u64),
                Prediction::new(
                    bill.price(storage, num(r[29])),
                    if early || late { "status" } else { "-" },
                )
                .movement(-num::<i64>(r[22])),
            ];
            let out = run(
                f,
                &parent,
                &[up.clone(), tx],
                if r[5] == "join" { "J" } else { "C" },
                &pred,
                true,
            );
            assert_eq!(out.blocks, num::<u64>(r[14]));
            assert_eq!(
                pred[..out.kept].iter().map(|p| p.cost[2]).sum::<i64>(),
                num::<i64>(r[30])
            );
            let diag = &out.reports[1];
            assert_eq!(sites(diag, NTCTL).len(), num::<usize>(r[24]));
            let puts = sites(diag, SPUT);
            for (i, site) in puts.iter().take(n as usize).enumerate() {
                assert_eq!(site.operands.last(), Some(&Value::U8(i as u8 + 2)));
            }
            if early || late {
                let size = if early { r[8] } else { r[9] };
                assert!(diag.error.as_ref().unwrap().msg.contains(size));
                assert!(puts.last().unwrap().resumed.is_none());
            }
            let mut vals = vec![(b'f', Value::Bytes(filler.clone()))];
            if r[16] != "∅" {
                vals.push((b'r', Value::U16(7)));
            }
            if r[17] != "∅" {
                vals.push((b'q', Value::U8(number_after(r[17], "(") as u8)));
            }
            if r[18] != "∅" {
                vals.push((
                    b'd',
                    if r[18] == "U8(1)" {
                        Value::U8(1)
                    } else {
                        Value::U64(number_after(r[18], "("))
                    },
                ));
            }
            assert_eq!(
                vals.iter().map(|(_, v)| 1 + v.val_size()).sum::<usize>(),
                num::<usize>(r[19])
            );
            check_record(
                &out.snap,
                a,
                if r[15] == "1" { &next } else { &issuer },
                &vals,
                100_000_000 * num::<u64>(r[21]),
            );
            check_record(&out.snap, f.c(1), &lib, &[], 0);
            check_record(&out.snap, f.c(2), &receiver, &[], 0);
            assert_eq!(zbal(&out.snap, s), 100_000_000 * num::<u64>(r[20]));
            assert_eq!(zbal(&out.snap, addr(&f.other)), num::<u64>(r[22]));
        });
    }
}

#[test]
fn transient_overflow() {
    let f = Fixture::new();
    let table = rows(include_str!("../../../semantics/hvm/status-space.tsv"));
    let main = cases("MAP");
    assert_eq!((table.len(), main.len()), (528, 72));
    for group in table.chunks(6) {
        receipt(&f, group, &main);
    }
    finish();
}

#[test]
fn signed_origin_map() {
    let f = Fixture::new();
    let table = rows(include_str!("../../../semantics/hvm/status-space.tsv"));
    for group in table.chunks_exact(6) {
        let r = &group[0];
        let label = format!("ORIGIN.MAP.{}.{}.{}", r[1], r[2], r[3]);
        verify(&label, "BLOCK", || receipt(&f, group, &[]));
    }
    finish();
}
