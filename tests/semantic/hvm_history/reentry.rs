use super::*;

// Context-local HAC in zhu, converted to whole HAC for the RNT formula.
fn hac() -> Vec<u8> {
    bc![
        NTENV, 1, P1, CAT, ACTVIEW, 3, CU64, PBUF, 4, 5, 245, 225, 0, CU64, DIV, CU8
    ]
}
fn terminal(digit: u8, signer: Option<Address>) -> Vec<u8> {
    let mut v = bc![ALLOC, 1, PBUF, 1, b'k', SGET, PUT, 0];
    v.extend(hac());
    v.extend(bc![PU8, 10, MUL, PU8, 9, GET0, SUB, ADD, PU8, digit, ADD]);
    let debit = bc![PBUF, 1, b'k', GET0, PU8, digit, SUB, SPUT, RET];
    if let Some(who) = signer {
        v.extend(signer_query(who));
        branch(v, debit, bc![RET])
    } else {
        v.extend(debit);
        v
    }
}
fn init(n: u8) -> ContractAbstCall {
    hook(0, bc![PBUF, 1, b'k', PU8, n, SPUT, END])
}
fn available() -> ContractUserFunc {
    user(
        4,
        true,
        false,
        true,
        bc![PBUF, 1, b'k', SGET, PU8, 7, GE, RET],
    )
}

pub(super) fn recursive(f: &Fixture, mode: Sign) {
    let [b, l, upper, a] = [1, 2, 3, 4].map(contract);
    let signed = mode == Signed;
    let accepted = mode != Missing;
    let bridge = bc![CALLTHIS, 0, 0, 0, 1, PU8, 100, ADD, RET];
    let dispatch = bc![P0, CALLTHIS, 0, 0, 0, 1, P1, EQ, RET];
    // The two invocations run the very same selector. Only argument 1
    // reaches the signer check. The waiting caller must read k afresh.
    let outer = bc![
        ALLOC, 1, PBUF, 1, b'k', SGET, PUT, 0, P1, CALL, 5, 0, 0, 0, 0, 2, PBUF, 1, b'r', SWAP,
        SPUT, PBUF, 1, b'k', SGET, P2, SUB, PBUF, 1, b'k', SWAP, SPUT, P0, RET
    ];
    let visit = branch(bc![DUP, P0, EQ], outer, terminal(1, Some(addr(&f.other))));
    let defer = bc![PNIL, NTCTL, 1, POP];
    let mut choose = vec![];
    assert_item(&mut choose, P0, f.p.as_bytes());
    choose.extend(bc![P1, ITEMGET, DUP, PBUF, 3, 0xf8, 1, 2, EQ]);
    let mut replacement = hac();
    replacement.extend(bc![
        PU8, 4, EQ, AST, PBUF, 1, b'k', SGET, PU8, 9, EQ, AST, PBUF, 1, b'r', SGET, P0, EQ, AST,
        PBUF, 1, b'd', SGET, P0, EQ, AST
    ]);
    replacement.extend(&defer);
    replacement.push(END as u8);
    let yz = bc![
        DUP, PBUF, 3, 0xf8, 1, 1, EQ, SWAP, PBUF, 3, 0xf8, 1, 3, EQ, OR, AST, END
    ];
    let receive = branch(
        choose,
        [defer, dispatch.clone()].concat(),
        branch(bc![DUP, PBUF, 3, 0xf8, 1, 4, EQ], replacement, yz),
    );
    let mut drain = hac();
    drain.extend(bc![DUP, PBUF, 1, b'd', SWAP, SPUT, END]);
    let images = [
        image(
            &[],
            &[],
            vec![init(7), hook(65, bc![END])],
            vec![u(1, true, terminal(3, None)), available()],
        ),
        image(
            &[],
            &[b],
            vec![init(6)],
            vec![u(1, true, terminal(2, None)), u(2, true, bridge.clone())],
        ),
        image(
            &[],
            &[],
            vec![init(8), hook(50, drain.clone()), hook(65, receive.clone())],
            vec![
                u(1, true, bc![PU8, 99, RET]),
                user(3, true, false, true, dispatch),
            ],
        ),
        image(
            &[upper],
            &[l],
            vec![hook(
                0,
                bc![
                    PBUF, 1, b'k', PU8, 9, SPUT, PBUF, 1, b'r', P0, SPUT, PBUF, 1, b'd', P0, SPUT,
                    END
                ],
            )],
            vec![
                u(1, true, visit.clone()),
                available(),
                no_args(5, bc![PBUF, 1, b'r', SGET, RET]),
                no_args(6, bc![PBUF, 1, b'd', SGET, RET]),
            ],
        ),
    ];
    let base = setup(f, &images, Some((b.to_addr(), 8)));
    let mut first = vec![];
    for n in [2, 1, 3] {
        first.extend(payment_body(None, a.to_addr(), n));
        assert_eq!(first.pop(), Some(END as u8));
    }
    first.push(END as u8);
    let mut bill = Bill(48 + 4 * 80, images[1..].iter().map(load).sum());
    bill.add(&first);
    bill.path(&receive, &[true]);
    bill.path(&receive, &[false, false]);
    bill.path(&receive, &[false, false]);
    bill.1 += 3; // three comparisons of the full payer address
    bill.path(&visit, &[true]);
    bill.add(&bridge);
    bill.path(&visit, &[false, signed]);
    bill.add(&drain);
    let pay = s11(vec![
        main_raw(first),
        main_raw(payment_body(None, a.to_addr(), 4)),
    ]);
    let pred = Prediction::new(bill.price(8 * 3 + 64 * (3 + i64::from(signed)), 40), "-")
        .movement(-600_000_000);
    let (head, rep) = candidate(f, &base, mode, &[a], pay, pred);
    if let Some(report) = rep {
        let frames = &report.frames;
        assert_eq!(frames.len(), 8);
        assert_eq!(frames[2].code, visit);
        assert_eq!(frames[3].code, bridge);
        assert_eq!(frames[4].code, visit);
        assert_eq!(frames[2].initial, [Value::U8(0)]);
        assert_eq!(frames[4].initial, [Value::U8(1)]);
        assert_eq!(frames[4].returned, Some(Value::U8(21)));
        assert_eq!(frames[3].returned, Some(Value::U8(121)));
        assert_eq!(frames[2].returned, Some(Value::U8(0)));
        assert_eq!(frames[1].returned, Some(Value::Bool(false)));
        assert_eq!(sites(&report, NTCTL).len(), 1);
        assert_eq!(
            key_trace(&report),
            if signed {
                vec!["k?9", "k?9", "k=8", "r=121", "k?8", "k=6", "d=6"]
            } else {
                vec!["k?9", "k?9", "r=121", "k?9", "k=7", "d=6"]
            }
        );
    }
    for (i, c, k, cash) in [(0, b, 7, 8 * HAC), (1, l, 6, 0), (2, upper, 8, 0)] {
        for snap in [&base, &head] {
            check_record(snap, c, &images[i], &[(b'k', Value::U8(k))], cash);
        }
    }
    let original = ascii_status(b"krd", &["9", "0", "0"]);
    check_record(&base, a, &images[3], &original, 0);
    let data = if accepted {
        ascii_status(b"krd", &[if signed { "6" } else { "7" }, "121", "6"])
    } else {
        original
    };
    check_record(
        &head,
        a,
        &images[3],
        &data,
        if accepted { 6 * HAC } else { 0 },
    );
    probes(f, &head, &[a, b], |pass| {
        bc![
            PNIL,
            CALLEXTVIEW,
            2,
            0,
            0,
            0,
            4,
            AST,
            PNIL,
            CALLEXTVIEW,
            1,
            0,
            0,
            0,
            5,
            PU8,
            if accepted { 121 } else { 0 },
            EQ,
            AST,
            PNIL,
            CALLEXTVIEW,
            1,
            0,
            0,
            0,
            6,
            PU8,
            if accepted { 6 } else { 0 },
            EQ,
            AST,
            PNIL,
            CALLEXTVIEW,
            1,
            0,
            0,
            0,
            4,
            if pass == signed { PFALSE } else { PTRUE },
            EQ,
            AST,
            END
        ]
    });
}
