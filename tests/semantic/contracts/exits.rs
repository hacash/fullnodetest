use super::*;
use vmwire::rt::verify::VerifyEntryStack::Empty;

fn standalone(f: &Fixture, row: &Row) {
    let id = index(row[0]) + 1;
    let check = |mut v: Vec<u8>, n: vmwire::rt::Bytecode| {
        v.splice(0..0, bc![AST, EQ]);
        v.push(n as u8);
        v
    };
    let mut code = match id {
        1 => bc![IRLIST, 0, 0],
        2 => bc![IRLISTR, 0, 0],
        3 => bc![IRLISTR, 0, 1, P1],
        4 => bc![IRLIST, 0, 1, P1],
        5 => check(bc![IRLISTR, 0, 3, P1, IRBYTECODE, 0, 1, POP, P0], P0),
        6 => check(bc![IRLISTR, 0, 2, P1, IRBYTECODE, 0, 1, POP], P0),
        7 => bc![IRLIST, 0, 2, P1, IRBYTECODE, 0, 1, POP],
        8 => bc![IRLIST, 0, 2, IRBYTECODE, 0, 1, POP, P1],
        9 => check(bc![ADD, P1, IRLISTR, 0, 1, P1], P2),
        10 => check(
            bc![ADD, P1, IRLISTR, 0, 3, IRBYTECODE, 0, 1, POP, P1, P1],
            P2,
        ),
        11 | 12 => check(
            bc![
                IRLISTR,
                0,
                1,
                if id == 11 { IRLISTR } else { IRLIST },
                0,
                1,
                P1
            ],
            P1,
        ),
        13 | 14 => bc![
            IRLISTR,
            0,
            4,
            P0,
            P1,
            if id == 13 { P2 } else { P1 },
            PACKLIST
        ],
        15 => bc![IRLISTR, 0, 3, P1, P1, PACKTUPLE],
        16 => bc![IRLISTR, 0, 3, P1, ADD, P0, P1, PACKTUPLE],
        17 => bc![IRLISTR, 0, 3, P1, P1, PACKLIST],
        18 => bc![IRLISTR, 0, 2, P0, PACKLIST],
        19 => bc![IRLISTR, 0, 4, P1, P0, P2, PACKMAP],
        20 => bc![IRLISTR, 0, 3, P1, P1, PACKMAP],
        21 | 22 => bc![
            if id == 21 { IRLISTR } else { IRLIST },
            0,
            3,
            P0,
            P1,
            PACKLIST
        ],
        23 => bc![IRBLOCK, 0, 2, IRLIST, 0, 2, IRLEAVE, 0, NOP, NOP],
        24 => bc![IRBLOCK, 0, 2, IRLIST, 0, 2, NOP, IRLEAVE, 0, NOP],
        25 | 26 => check(
            bc![
                IRBLOCKR,
                0,
                2,
                IRBLOCK,
                0,
                1,
                IRLIST,
                0,
                2,
                IRLEAVE,
                id - 24,
                P1,
                NOP,
                P0
            ],
            P1,
        ),
        27 | 28 => check(
            bc![
                IRBLOCKR,
                0,
                2,
                IRBLOCK,
                0,
                1,
                IRLIST,
                0,
                2,
                IRIF,
                PFALSE,
                IRLEAVE,
                id - 26,
                P1,
                NOP,
                NOP,
                P0
            ],
            P0,
        ),
        29 => check(
            bc![
                IRBLOCKR, 0, 2, IRBLOCK, 0, 1, IRLIST, 0, 2, IRLEAVE, 1, P0, NOP, P1
            ],
            P0,
        ),
        30 => check(
            bc![
                IRBLOCKR, 0, 2, IRBLOCK, 0, 1, IRLIST, 0, 3, P0, IRLEAVE, 1, P0, NOP, P1
            ],
            P0,
        ),
        31 => bc![IRBLOCK, 0, 1, IRLIST, 0, 2, IRLEAVE, 0, NOP],
        32 => bc![IRBLOCK, 0, 1, IRLIST, 0, 3, P1, IRLEAVE, 0, NOP],
        33 => check(bc![ADD, P1, IRLISTR, 0, 1, P0], P1),
        34 => check(bc![ADD, P1, IRLIST, 0, 0], P1),
        _ => unreachable!(),
    };
    code.push(END as u8);
    let start = fund(&f.chain.parent(900_000), f.p, 10_000_000_000);
    let tx = f.tx(830, 99, f.c(1), vec![ir_main(code.clone())]);
    let pred = if row[8] == "ACCEPT" {
        let (ops, resource) = match id {
            1 => (1, 0),
            3 | 7 => (3, 0),
            5 => (8, 1),
            9 | 33 => (9, 1),
            11 => (6, 1),
            13 | 19 => (13, 1),
            15 | 17 | 21 => (12, 1),
            23 | 31 => (2, 0),
            25 | 29 => (7, 1),
            27 => (12, 1),
            _ => unreachable!(),
        };
        Prediction::new(
            [48 + code.len().div_ceil(20) as i64 + ops, resource, 0, 0],
            "-",
        )
    } else {
        Prediction::new([0; 4], "error:ItrErr(")
    };
    let out = run(f, &start, &[tx], "", &[pred], true);
    let compiled = prepare(&code, Empty);
    assert_eq!(compiled.is_ok(), row[8] == "ACCEPT");
    if let Ok(v) = compiled {
        assert_eq!(out.reports[0].frames[0].code, v);
    } else {
        assert!(out.reports[0].frames.is_empty());
    }
}

fn literal(v: &str) -> Value {
    match v {
        "Nil" => Value::Nil,
        "Bool(false)" => Value::Bool(false),
        "Bool(true)" => Value::Bool(true),
        "U8(0)" => Value::U8(0),
        "U8(1)" => Value::U8(1),
        "Bytes(00)" => Value::Bytes(vec![0]),
        "Bytes(01)" => Value::Bytes(vec![1]),
        _ => unreachable!(),
    }
}
fn program(r: &Row) -> Vec<u8> {
    let mut code = bc![RET, IRBLOCKR, 0, 2, IRBLOCK, 0, 1];
    if r[1] != "Plain" {
        code.extend(bc![if r[1] == "One" { IRLISTR } else { IRLIST }, 0, 2]);
    }
    code.extend(bc![
        IRIF,
        if r[2] == "true" { PTRUE } else { PFALSE },
        IRLEAVE,
        1
    ]);
    code.extend(match literal(r[3]) {
        Value::Nil => bc![PNIL],
        Value::Bool(flag) => bc![if flag { PTRUE } else { PFALSE }],
        Value::U8(x) => bc![if x == 0 { P0 } else { P1 }],
        Value::Bytes(d) => bc![PBUF, 1, d[0]],
        _ => unreachable!(),
    });
    code.push(NOP as u8);
    if r[1] != "Plain" {
        code.push(if r[1] == "One" { P1 } else { NOP } as u8);
    }
    code.push(PNIL as u8);
    code
}
fn status(f: &Fixture, r: &Row) {
    let (q, a, d) = (f.c(1), f.c(2), f.c(3));
    let site = r[4];
    let expression = program(r);
    let mut bill = Bill(num(r[21]), 0);
    let mut raw = expression.clone();
    let mut prefix = |p: Vec<u8>| {
        let mut b = bc![IRBYTECODE, 0, p.len()];
        b.extend(&p);
        b.extend(&expression);
        raw = b.clone();
        b
    };
    let mut funcs = Vec::new();
    let mut qhooks = vec![hook(0, bc![PBUF, 1, b'k', PU8, 99, SPUT, END])];
    let mut hooks = vec![hook(0, bc![END])];
    let write = bc![PBUF, 1, b'k', PU8, 7, SPUT];
    let done = bc![PBUF, 1, b'd', PU8, 8, SPUT];
    let destination = bc![PBUF, 1, b'k', PU8, 9, SPUT, END];
    let (s, proof) = if site == "LOCK" {
        ir_script(expression.clone(), &[])
    } else {
        script(bc![END], &[], 0xaa)
    };
    let mut acts = Vec::new();
    let main = match site {
        "DATA" | "PASS" => {
            funcs.push(untyped(1, prefix(write.clone()), true));
            bill.add(&write);
            let mut call = bc![PNIL, CALLEXT, 1, 0, 0, 0, 1];
            call.extend(if site == "DATA" {
                bc![POP, END]
            } else {
                bc![RET]
            });
            bill.add(&call);
            main_raw(call)
        }
        "RESUME" | "FINAL" => {
            let mut register = write.clone();
            register.extend(bc![PNIL, NTCTL, 1, POP, END]);
            bill.add(&register);
            if site == "FINAL" {
                hooks.push(ir_hook(50, prefix(done.clone())));
                bill.add(&done);
            } else {
                let mut code = done.clone();
                code.push(END as u8);
                if r[19] == "1" {
                    bill.add(&code);
                }
                hooks.push(hook(50, code));
            }
            hooks.push(hook(65, register));
            let mut payment = payment_body(None, a.to_addr(), 3);
            if site == "RESUME" {
                payment.pop();
                bill.add(&payment);
                ir_main(prefix(payment))
            } else {
                bill.add(&payment);
                main_raw(payment)
            }
        }
        "PERMIT" | "LOCK" | "PAY" | "PARENT" => {
            let body = match site {
                "LOCK" => {
                    acts.push(proof);
                    payment_body(Some(s), d.to_addr(), 3)
                }
                "PERMIT" => {
                    hooks.push(ir_hook(55, prefix(write.clone())));
                    bill.add(&write);
                    payment_body(Some(a.to_addr()), d.to_addr(), 3)
                }
                _ => {
                    let payable = ir_hook(65, prefix(write.clone()));
                    bill.add(&write);
                    if site == "PAY" {
                        hooks.push(payable);
                    } else {
                        qhooks.push(payable);
                    }
                    payment_body(None, a.to_addr(), 3)
                }
            };
            bill.add(if r[7] == "primary" {
                &body
            } else {
                &body[..body.len() - 1]
            });
            main_raw(body)
        }
        _ => unreachable!(),
    };
    let q0 = image(&[], &[], qhooks, vec![]);
    let parents = if site == "PARENT" { vec![q] } else { vec![] };
    let a0 = image(&parents, &[], hooks, funcs);
    let d0 = image(&[], &[], vec![hook(65, destination.clone())], vec![]);
    let mut base = f.setup(&[q0.clone(), a0.clone(), d0.clone()], &[]);
    for (to, cash) in [
        (f.p, 10_000_000_000),
        (s, 900_000_000),
        (a.to_addr(), 900_000_000),
    ] {
        base = fund(&base, to, cash);
    }
    if site != "LOCK" {
        bill.1 += load(&a0);
    }
    if site == "PARENT" {
        bill.1 += load(&q0);
    }
    if r[16] != "∅" {
        bill.1 += load(&d0);
        bill.add(&destination);
    }
    bill.0 += raw.len().div_ceil(20) as i64
        + if r[2] == "true" {
            6
        } else {
            match r[1] {
                "Plain" => 7,
                "Zero" => 8,
                "One" => 9,
                _ => unreachable!(),
            }
        };
    bill.1 += i64::from(r[2] == "true" && r[3].starts_with("Bytes"));
    acts.push(s11(vec![main, fallback(f)]));
    let tx = f.tx(840, 99, a, acts);
    let stop = if r[8] == "ACCEPT" {
        "-"
    } else if r[5] == "Bytes(01)" {
        "error:return error bytes 0x01"
    } else {
        match site {
            "FINAL" => "Deferred",
            "LOCK" => "Lock",
            "PERMIT" => "Permit",
            "PAY" | "PARENT" => "Payable",
            _ => "Main",
        }
    };
    let p = Prediction::new(bill.price(num(r[23]), num(r[22])), stop).movement(num(r[10]));
    let out = run(f, &base, &[tx], "", &[p], true);
    let rep = &out.reports[0];
    assert_eq!(sites(rep, SPUT).len(), num::<usize>(r[20]));
    let frame = match site {
        "RESUME" => 0,
        "FINAL" => 2,
        _ => 1,
    };
    assert_eq!(rep.frames[frame].returned, Some(literal(r[5])));
    if matches!(r[0], "EXIT-301" | "EXIT-317") {
        let fault = r[0] == "EXIT-317";
        assert_eq!(rep.cost[3], if fault { 40 } else { 80 });
        let actions = sites(rep, ACTION);
        assert_eq!(actions.len(), 1);
        assert!(actions[0].resumed.is_none());
        assert_eq!(rep.frames[0].returned, None);
        if fault {
            let e = &rep.error.as_ref().unwrap().msg;
            assert!(
                e.contains("ActCallError(604)") && e.contains(".PayableHAC return error code 1"),
                "{e}"
            );
        }
        note(format!(
            "XIT-R03 receiver={:?} no ACTION return, outer stop={:?} edge cost={} fallback={}",
            rep.frames[1].returned,
            rep.error,
            rep.cost[3],
            zbal(&out.snap, addr(&f.other))
        ));
    }
    check_record(&out.snap, q, &q0, &[(b'k', Value::U8(99))], 0);
    check_record(
        &out.snap,
        a,
        &a0,
        &ascii_status(b"kd", &[r[15], r[17]]),
        num::<u64>(r[11]) * 100_000_000,
    );
    check_record(
        &out.snap,
        d,
        &d0,
        &ascii_status(b"k", &r[16..17]),
        num::<u64>(r[13]) * 100_000_000,
    );
    assert_eq!(zbal(&out.snap, s), num::<u64>(r[12]) * 100_000_000);
    assert_eq!(zbal(&out.snap, addr(&f.other)), num::<u64>(r[14]));
}
#[test]
fn exit_shapes() {
    let f = Fixture::new();
    let table = rows(include_str!("../../../semantics/hvm/exits.tsv"));
    let main = cases("XIT");
    assert_eq!((main.len(), table.len()), (66, 336));
    for c in &main[..34] {
        verify(c[0], "BLOCK", || standalone(&f, c));
    }
    for r in &table {
        let c = main.iter().find(|c| c[15].starts_with(r[0]));
        projection(c, r[0], || {
            if let Some(c) = c {
                assert_eq!(c[8], r[8]);
            }
            status(&f, r)
        });
    }
    finish();
}
