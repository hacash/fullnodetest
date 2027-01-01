use super::*;

fn hac() -> Vec<u8> {
    bc![
        NTENV, 1, P1, CAT, ACTVIEW, 3, CU64, PBUF, 4, 5, 245, 225, 0, CU64, DIV, CU8
    ]
}
fn terminal(profile: &str, p: u8) -> Vec<u8> {
    if profile == "PC" {
        return bc![PU8, p, RET];
    }
    let mut v = bc![ALLOC, 1, PBUF, 1, b'k', SGET, PUT, 0];
    v.extend(hac());
    v.extend(bc![PU8, 10, MUL, PU8, 9, GET0, SUB, ADD, PU8, p, ADD]);
    if matches!(profile, "EW" | "EQ" | "VW") {
        v.extend(bc![PBUF, 1, b'k', GET0, PU8, p, SUB, SPUT]);
    }
    if profile == "EQ" {
        v.extend(bc![PNIL, NTCTL, 1, POP]);
    }
    v.push(RET as u8);
    v
}
fn inner_call(route: &str, e: u8, s: u8) -> Vec<u8> {
    match (route, e) {
        ("THIS", 0) => bc![CALLTHIS, 0, 0, 0, s],
        ("THIS", _) => bc![CALL, e, 0, 0, 0, 0, s],
        ("SELF", _) => bc![
            match e {
                0 => CALLSELF,
                8 => CALLSELFVIEW,
                _ => CALLSELFPURE,
            },
            0,
            0,
            0,
            s
        ],
        ("USE", 0) => bc![CALL, 5, 0, 0, 0, 0, s],
        ("USE", _) => bc![
            if e == 8 { CALLUSEVIEW } else { CALLUSEPURE },
            0,
            0,
            0,
            0,
            s
        ],
        ("SPLICE", _) => bc![CODE_CALL, 0, 0, 0, 0, s],
        ("EXT", 16) => bc![CALL, 20, 0, 0, 0, 0, s],
        ("EXT", _) => bc![if e == 8 { CALLEXTVIEW } else { CALLEXT }, 0, 0, 0, 0, s],
        _ => unreachable!(),
    }
}
fn init(k: u8) -> ContractAbstCall {
    hook(0, bc![PBUF, 1, b'k', PU8, k, SPUT, END])
}
fn observe() -> ContractUserFunc {
    user(
        4,
        true,
        false,
        true,
        bc![PBUF, 1, b'k', SGET, PU8, 7, GE, RET],
    )
}
fn reenter(f: &Fixture, r: &Row) {
    let (b, l, upper, a) = (f.c(1), f.c(2), f.c(3), f.c(4));
    let (stage, route, profile, policy) = (r[1], r[2], r[3], r[4]);
    let number = policy == "NUMBER";
    let (after, direct) = (stage == "AFTER", stage == "HOOK");
    let abi_err = matches!(
        r[23],
        "CallInAbst" | "InstDisabled.SGET" | "InstDisabled.SPUT" | "DeferredError.auth"
    );
    let e = match profile.as_bytes()[0] {
        b'E' => 0,
        b'V' => 8,
        b'P' => 16,
        _ => unreachable!(),
    };
    let mut bill = Bill(
        48 * num::<i64>(r[39]) + 80 * (num::<i64>(r[40]) + num::<i64>(r[41])),
        0,
    );
    let mut bridge = inner_call(route, e, 1);
    bill.add(&bridge);
    if route != "SPLICE" {
        let tail = bc![PU8, 100, ADD, RET];
        if !abi_err {
            bill.add(&tail);
        }
        bridge.extend(tail);
    }
    if r[14] != "-" {
        let v = terminal(profile, num(r[14]));
        if r[23] == "DeferredError.auth" {
            bill.1 -= 8;
        }
        bill.add(match r[23] {
            "InstDisabled.SGET" => through(&v, SGET),
            "InstDisabled.SPUT" => through(&v, SPUT),
            "DeferredError.auth" => through(&v, NTCTL),
            _ => &v,
        });
    }
    let mut outer = bc![ALLOC, 1, PBUF, 1, b'k', SGET, PUT, 0, P1];
    outer.extend(inner_call("USE", e, 2));
    let mut resume = bc![PBUF, 1, b'r', SWAP, SPUT];
    let debit = bc![P2, SUB, PBUF, 1, b'k', SWAP, SPUT, P0, RET];
    if policy == "CACHE" {
        resume.push(GET0 as u8);
    } else {
        resume.extend(bc![PBUF, 1, b'k', SGET]);
    }
    if matches!(policy, "VETO" | "NUMBER") {
        resume.extend(bc![DUP, GET0, NEQ]);
        resume = branch(resume, bc![P1, RET], debit);
    } else {
        resume.extend(debit);
    }
    let header = bc![DUP, P0, EQ];
    for _ in 0..1 + usize::from(route == "THIS") {
        bill.add(&header);
        bill.0 += 2;
    }
    bill.add(&outer);
    let fail = [r[21] == "-"];
    if !abi_err {
        bill.path(
            &resume,
            if matches!(policy, "NUMBER" | "VETO") {
                &fail[..]
            } else {
                &[]
            },
        );
    }
    outer.extend(resume);
    let visit = branch(header, outer, terminal(profile, 1));
    let mut dispatch = bc![P0, CALLTHIS, 0, 0, 0, 1];
    if !number {
        dispatch.extend(bc![P1, EQ]);
    }
    dispatch.push(RET as u8);
    bill.add(if abi_err {
        through(&dispatch, CALLTHIS)
    } else {
        &dispatch
    });

    let defer = bc![PNIL, NTCTL, 1, POP];
    let mut x = if direct && profile == "EQ" {
        vec![]
    } else {
        defer.clone()
    };
    let mut x_test = Vec::new();
    assert_item(&mut x_test, P0, f.p.as_bytes());
    x_test.extend(bc![P1, ITEMGET, DUP, PBUF, 3, 0xf8, 1, 2, EQ]);
    if direct {
        x.extend(&dispatch);
    } else {
        x.push(END as u8);
    }
    let mut w = hac();
    w.extend(bc![
        PU8, 4, EQ, AST, PBUF, 1, b'k', SGET, PU8, 9, EQ, AST, PBUF, 1, b'r', SGET, P0, EQ, AST,
        PBUF, 1, b'd', SGET, P0, EQ, AST
    ]);
    w.extend(defer);
    w.push(END as u8);
    let test_w = bc![DUP, PBUF, 3, 0xf8, 1, 4, EQ];
    let yz = bc![
        DUP, PBUF, 3, 0xf8, 1, 1, EQ, SWAP, PBUF, 3, 0xf8, 1, 3, EQ, OR, AST, END
    ];
    let receive = branch(
        x_test.clone(),
        x.clone(),
        branch(test_w.clone(), w.clone(), yz.clone()),
    );

    let mut drain = hac();
    drain.extend(bc![DUP, PBUF, 1, b'd', SWAP, SPUT]);
    if stage == "FINAL" {
        drain.extend(bc![PU8, 6, EQ, AST]);
    }
    if r[41] == "1" {
        bill.add(&drain);
    }
    if stage == "FINAL" {
        drain.extend(&dispatch);
    } else {
        drain.push(END as u8);
        bill.0 += num::<i64>(r[41]);
    }
    let b0 = image(
        &[],
        &[],
        vec![init(7), hook(65, bc![END])],
        vec![u(1, true, terminal(profile, 3)), observe()],
    );
    let l0 = image(
        &[],
        &[b],
        vec![init(6)],
        vec![u(1, true, terminal(profile, 2)), u(2, true, bridge)],
    );
    let u0 = image(
        &[],
        &[],
        vec![init(8), hook(50, drain), hook(65, receive)],
        vec![
            u(1, true, bc![PU8, 99, RET]),
            user(3, true, false, !number, dispatch),
        ],
    );
    let a0 = image(
        &[upper],
        &[l],
        vec![hook(
            0,
            bc![
                PBUF, 1, b'k', PU8, 9, SPUT, PBUF, 1, b'r', P0, SPUT, PBUF, 1, b'd', P0, SPUT, END
            ],
        )],
        vec![u(1, true, visit), observe()],
    );
    let images = [b0, l0, u0, a0];
    let gift = f.tx(711, 99, b, vec![pay(f.p, b.to_addr(), 8)]);
    let base = fund(&f.setup(&images, &[gift]), f.p, 10_000_000_000);

    let leg = |n| {
        let mut v = payment_body(None, a.to_addr(), n);
        v.pop();
        v
    };
    let mut first = leg(2);
    first.extend(leg(1));
    if after {
        let mut request = bc![PNIL, CALLEXT, 1, 0, 0, 0, 3];
        if abi_err {
            bill.add(&request);
        }
        request.push(DUP as u8);
        if !abi_err {
            bill.add(&request);
            bill.0 += 3;
        }
        let mut go = leg(3);
        go.push(RET as u8);
        first.extend(branch(request, bc![RET], go));
    } else {
        first.extend(leg(3));
        first.push(END as u8);
        if r[24] == "XYZ" {
            bill.0 += 1;
        }
    }
    let replacement = payment_body(None, a.to_addr(), 4);
    for ch in r[24].bytes().filter(|&c| c != b'/') {
        bill.add(&leg(2));
        bill.add(&x_test);
        bill.0 += 2;
        bill.1 += 1;
        if ch == b'X' {
            if direct {
                if profile != "EQ" {
                    bill.add(&bc![PNIL, NTCTL, 1, POP]);
                }
            } else {
                bill.add(&x);
            }
        } else {
            bill.add(&test_w);
            bill.0 += 2;
            if ch == b'W' {
                bill.add(&w);
                bill.0 += 1;
            } else {
                bill.add(&yz);
            }
        }
    }
    let tx = f.tx(
        712,
        99,
        a,
        vec![s11(vec![main_raw(first), main_raw(replacement)])],
    );
    assert!(bill.0 >= num::<i64>(r[48]) && bill.1 >= num::<i64>(r[49]));
    for c in r[46].bytes() {
        bill.1 += load(
            &images[match c {
                b'B' => 0,
                b'L' => 1,
                b'U' => 2,
                b'A' => 3,
                _ => unreachable!(),
            }],
        );
    }
    let stop = match r[23] {
        "-" | "Payable.true" | "Main.true" => "-",
        "Payable.U8(1)" => "Payable",
        "Main.U8(1)" => "Main",
        "Deferred.U8(1)" | "Deferred.true" => "Deferred",
        "CallInAbst" => "CallInAbst",
        "InstDisabled.SGET" | "InstDisabled.SPUT" => "disabled",
        "DeferredError.auth" => "auth",
        _ => unreachable!(),
    };
    let cash = num::<i64>(r[31]) * 100_000_000;
    let p = Prediction::new(bill.price(num(r[50]), num(r[51])), stop).movement(-cash);
    let out = run(f, &base, &[tx], "", &[p], true);
    let rep = &out.reports[0];
    let mut reads = Vec::new();
    let mut checks = Vec::new();
    if stage == "FINAL" {
        reads.push((a, 6));
    }
    if r[16] != "-" {
        reads.push((if route == "EXT" { b } else { a }, num(r[16])));
    }
    if r[39] == "2" {
        reads.push((a, 4));
    }
    if stage != "FINAL" && r[26] != "-" {
        reads.push((a, num(r[26])));
    }
    for (addr, amt) in reads {
        let mut raw = addr.to_addr().as_bytes().to_vec();
        raw.push(1);
        checks.push((Value::Bytes(raw), Value::U64(amt as u64 * 100_000_000)));
    }
    assert_eq!(sites(rep, ACTVIEW).len(), checks.len());
    for (s, (req, res)) in sites(rep, ACTVIEW).iter().zip(checks) {
        assert_eq!(s.operands.last(), Some(&req));
        assert_eq!(s.resumed.as_ref().unwrap().last(), Some(&res));
    }
    let expected = r[27]
        .split(['>', '/'])
        .filter(|&s| s != "-")
        .map(|s| &s[2..])
        .collect::<Vec<_>>();
    let mut wrote = key_trace(rep)
        .into_iter()
        .filter(|e| e.contains('='))
        .collect::<Vec<_>>();
    if r[23] == "InstDisabled.SPUT" && sites(rep, SPUT).last().is_some_and(|s| s.resumed.is_none())
    {
        wrote.pop();
    }
    assert_eq!(wrote, expected);
    check_record(
        &out.snap,
        b,
        &images[0],
        &ascii_status(b"k", &r[34..35]),
        800_000_000,
    );
    check_record(&out.snap, l, &images[1], &[(b'k', Value::U8(6))], 0);
    check_record(&out.snap, upper, &images[2], &[(b'k', Value::U8(8))], 0);
    check_record(
        &out.snap,
        a,
        &images[3],
        &ascii_status(b"krd", &[r[33], r[35], r[36]]),
        cash as u64,
    );
    let probe = |idx| bc![PNIL, CALLEXTVIEW, idx, 0, 0, 0, 4, POP];
    let tx = f.multi(
        713,
        99,
        &[a, b],
        vec![main_raw([probe(1), probe(2), bc![END]].concat())],
        false,
    );
    let res = f.chain.block(&out.snap, std::slice::from_ref(&tx)).unwrap();
    assert!(indexed(&res, &tx).is_some());
    let q = meter::trace(&f.chain, &out.snap, &[tx], 0);
    assert_eq!(q.frames[1].returned, Some(Value::Bool(r[37] == "1")));
    assert_eq!(q.frames[2].returned, Some(Value::Bool(r[38] == "1")));
}
#[test]
fn reentry() {
    let f = Fixture::new();
    let main = cases("RNT");
    let table = rows(include_str!("../../../semantics/hvm/reentrance.tsv"));
    assert_eq!((main.len(), table.len()), (88, 420));
    for r in &table {
        let c = main.iter().find(|c| c[15].starts_with(r[0]));
        projection(c, r[0], || {
            if let Some(c) = c {
                assert_eq!(c[8], r[29]);
            }
            reenter(&f, r)
        });
    }
    finish();
}
