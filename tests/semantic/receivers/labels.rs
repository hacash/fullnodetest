//! TAG. Reconcile A's captured label and the independently relayed B label.
use super::*;
use vmwire::rt::Bytecode::*;
const P: u8 = b'p';
const T: u8 = b't';
const Q: u8 = b'q';
const D: u8 = b'd';
const R: u8 = b'r';
const G: u8 = b'g';
const E: u8 = b'e';
fn first() -> Vec<u8> {
    bc![PNIL, ACTVIEW, 0x22, P0, BYTE, CBYTES]
}
fn checks(w: &World, peer: Address) -> Vec<u8> {
    [
        main_is(w.p),
        bc![AST],
        require_item(0, address_literal(peer)),
        require_item(1, literal(&zhu(2 * HAC).encode())),
    ]
    .concat()
}
fn payout(w: &World, o: Address, n: Address) -> Vec<u8> {
    let mut b = main_is(w.p);
    b.extend(bc![AST]);
    b.extend(require_item(1, literal(&zhu(2 * HAC).encode())));
    for (who, tag, r) in [(o, b'x', b'O'), (n, b'y', b'N')] {
        let mut body = sign_check(who);
        body.extend(bc![
            AST, PU8, D, SGET, PU8, R, SGET, TNIL, AST, PBUF, 1, tag, EQ, BRS, 2, PTRUE, RET, PU8,
            R, PBUF, 1, r, SPUT, PNIL, ACTVIEW, 0x22, PBUF, 1, 1, NEQ, BRS, 2, P1, RET, END
        ]);
        b.extend(when(
            [item(0), address_literal(who), bc![EQ]].concat(),
            body,
        ));
    }
    b.extend(bc![P1, RET]);
    b
}
struct Labels {
    start: Snap,
    o: Account,
    n: Account,
}
impl Labels {
    fn new(w: &World, r: &Row) -> Self {
        let (o, n) = (account("TAG.O"), account("TAG.N"));
        let mut permit = checks(w, w.a(2));
        permit.extend(bc![
            PNIL, NTCTL, 28, DUP, PU8, P, SWAP, SPUT, DUP, PU8, G, SWAP, GPUT, PNIL, NTCTL, 2, POP
        ]);
        if r[3] == "permit" {
            permit.extend(first());
            permit.extend(bc![NEQ, BRS, 2, PTRUE, RET]);
        }
        permit.extend(bc![END]);
        let mut a_d = bc![PNIL, NTCTL, 28, DUP, PU8, T, SWAP, SPUT, PU8, E, GGET, NEQ];
        if r[4] == "FINAL" {
            a_d.extend(bc![NOT, BRS, 2, PTRUE, RET]);
        } else {
            a_d.extend(bc![POP]);
        }
        a_d.extend(bc![END]);
        let mut receive = checks(w, w.v);
        if r[2] == "FOREIGN" {
            receive.extend(bc![PNIL, NTCTL, 28, POP, END]);
        } else {
            receive.extend(bc![ALLOC, 2, PU8, G, GGET, PUT, 0]);
            receive.extend(if r[2] == "HEAD" { first() } else { bc![GET0] });
            receive.extend(bc![
                PUT, 1, PU8, Q, GET1, SPUT, GET1, NTCTL, 21, NTCTL, 1, POP
            ]);
            if r[3] == "payable" {
                receive.extend(bc![GET0]);
                receive.extend(first());
                receive.extend(bc![NEQ, BRS, 2, PTRUE, RET]);
            }
            if r[4] == "NOW" {
                receive.extend(bc![GET1, GET0, EQ, BRS, 2, PTRUE, RET]);
            }
            receive.extend(bc![END]);
        }
        let b_d = bc![
            PNIL, NTCTL, 28, DUP, PU8, D, SWAP, SPUT, PU8, E, SWAP, GPUT, END
        ];
        let a = functions(
            image(vec![(50, a_d), (55, permit), (65, bc![END])]),
            vec![user(
                1,
                vec![ValueTy::Bytes],
                Some(ValueTy::Handle),
                bc![NTCTL, 21, RET],
            )],
        );
        let b = image(vec![
            (50, b_d),
            (55, payout(w, addr(&o), addr(&n))),
            (65, receive),
        ]);
        let start = fund(
            &w.setup(&[a, b], &[w.setup_tx(0, vec![pay(w.v, 2 * HAC)])]),
            w.p,
            100 * HAC,
        );
        Self { start, o, n }
    }
    fn claim(&self, w: &World, claim: &str, hard: bool, serial: u64) -> Tx {
        let signer = if claim == "O" { &self.o } else { &self.n };
        let code = [
            q(w.a(2)),
            u64_literal(2 * HAC),
            bc![EQ, BRS, 2, PTRUE, RET],
            send(w.a(2), addr(signer), 2 * HAC),
            bc![END],
        ]
        .concat();
        let req = protocol::guard::RequiredSigners::create_by_addrs(vec![addr(signer)]).unwrap();
        signed(
            3,
            &[&w.sponsor, signer],
            &[],
            zhu(FEE),
            99,
            NOW - 30 + serial,
            vec![
                Act::RequiredSigners(req),
                message([u8::from(hard)]),
                one(vec![maincall(code), pay(w.o, 2)]),
            ],
        )
    }
    fn run(&self, w: &World, r: &Row, probe: bool) {
        let payment = |i: usize| {
            let tag = r[1].as_bytes()[i];
            let mut b = bc![
                PNIL, ACTVIEW, 0x22, PU8, i, BYTE, PU8, tag, EQ, AST, PBUF, 1, tag, CALLEXT, 1, 0,
                0, 0, 1, NTCTL, 23, POP
            ];
            b.extend(send(w.v, w.a(2), 2 * HAC));
            b.extend(bc![PNIL, NTCTL, 25, POP]);
            b.extend(if i == 0 && r[3] == "main" {
                bc![PTRUE, RET]
            } else {
                bc![END]
            });
            maincall(b)
        };
        let first = if r[3] == "group" {
            all(vec![payment(0), maincall(bc![PTRUE, RET])])
        } else {
            payment(0)
        };
        let t = signed(
            3,
            &[&w.sponsor],
            &[w.p, w.v],
            zhu(FEE),
            99,
            NOW - 30,
            vec![
                message(r[1].as_bytes()),
                one(vec![first, payment(1), pay(w.o, 1)]),
            ],
        );
        let j = self.claim(w, r[5], r[6] == "hard", 1);
        let stop = match r[15] {
            "B foreign" => "IntentNotOwner",
            "A Deferred" => "D.true",
            _ => "-",
        };
        let tb = Bill::subtotal(stop, if r[12] == "04" { -1 } else { 0 }).selected(r[12]);
        let decline = matches!(r[14], "absent" | "decline");
        let jb = Bill::subtotal(
            if r[15] == "J Permit" { "Permit.1" } else { "-" },
            if decline { -2 } else { 0 },
        )
        .selected(if decline { "02" } else { "01" });
        let (head, reports) = if r[7] == "0" {
            let bills = [tb, jb];
            w.run(
                &self.start,
                &[t, j],
                &bills[..if tb.accept() { 2 } else { 1 }],
            )
        } else {
            let (mid, mut logs) = w.run(&self.start, &[t], &[tb]);
            if tb.accept() {
                let (end, tail) = w.run(&mid, &[j], &[jb]);
                logs.extend(tail);
                (end, logs)
            } else {
                (mid, logs)
            }
        };
        assert_eq!(head.bind().height, H - 1 + num(r[18]));
        let mut entry = 0;
        for t in &reports {
            entry += 48 * t.frames.iter().filter(|f| f.initial.is_empty()).count() as u64;
            entry += 80
                * t.frames
                    .iter()
                    .filter(|f| {
                        matches!(f.initial.as_slice(), [Value::Tuple(_)])
                            || f.code.starts_with(&bc![PNIL, NTCTL, 28, DUP])
                    })
                    .count() as u64;
        }
        assert_eq!(entry, num(r[35]));
        assert_eq!(
            reports.iter().map(|t| t.cost[3]).sum::<i64>() as u64,
            num(r[34]) * 40
        );
        assert_eq!(
            reports.iter().map(|t| t.cost[2]).sum::<i64>() as u64,
            num(r[36])
        );
        let kept = r[17].trim_matches('∅').len();
        assert_eq!(
            reports.iter().take(kept).map(|t| t.cost[2]).sum::<i64>() as u64,
            num(r[37])
        );
        let t = &reports[0];
        let writes = puts(t);
        let captures = |key| {
            writes
                .iter()
                .filter_map(|(k, v)| match v {
                    Value::Bytes(b) if *k == key => Some(char::from(b[0])),
                    _ => None,
                })
                .collect::<String>()
        };
        assert_eq!(captures(P), r[9].trim_matches('-'));
        assert_eq!(captures(Q), r[10].trim_matches('-'));
        assert_eq!(ctl(t, 2).count() as u64, num(r[8]));
        let callbacks = writes
            .iter()
            .filter_map(|(k, _)| match *k {
                T => Some('A'),
                D => Some('B'),
                _ => None,
            })
            .collect::<String>();
        assert_eq!(callbacks, r[13].trim_matches('-'));
        for (who, col) in [
            (w.v, 19),
            (w.a(2), 20),
            (addr(&self.o), 21),
            (addr(&self.n), 22),
        ] {
            assert_eq!(zbal(&head, who), num(r[col]) * HAC);
        }
        assert_eq!(zbal(&head, w.o), num(r[23]));
        for (i, keys) in [
            (1, vec![(P, 24), (T, 25)]),
            (2, vec![(Q, 26), (D, 27), (R, 28)]),
        ] {
            let entries = keys
                .into_iter()
                .filter_map(|(k, col)| {
                    (r[col] != "∅").then(|| (k, Value::Bytes(r[col].as_bytes().to_vec())))
                })
                .collect::<Vec<_>>();
            state_is(&head, w.c(i), &entries);
        }
        if probe {
            for who in ["O", "N"] {
                let ok = r[27] == if who == "O" { "x" } else { "y" } && r[20] == "2";
                let tx = self.claim(w, who, false, 10);
                let (next, _) = w.run(
                    &head,
                    &[tx],
                    &[
                        Bill::subtotal("-", if ok { 0 } else { -2 }).selected(if ok {
                            "01"
                        } else {
                            "02"
                        }),
                    ],
                );
                assert_eq!(
                    zbal(&next, w.a(2)),
                    zbal(&head, w.a(2)) - if ok { 2 * HAC } else { 0 }
                );
            }
        }
    }
}
#[test]
fn tag_owner_labels() {
    let w = World::new("labels");
    let mut setups = std::collections::HashMap::new();
    placements(
        "TAG",
        table(include_str!("../../../semantics/hvm/tickets.tsv")),
        |r, p| {
            setups
                .entry((r[2], r[3], r[4]))
                .or_insert_with(|| Labels::new(&w, r))
                .run(&w, r, p)
        },
    );
}
