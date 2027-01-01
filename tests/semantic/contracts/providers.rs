use super::*;

fn sample(live: bool) -> ContractUserFunc {
    no_args(
        2,
        if live {
            bc![PNIL, CALL, 8, 0, 0, 0, 0, 1, RET]
        } else {
            bc![PNIL, CALLSELFVIEW, 0, 0, 0, 1, RET]
        },
    )
}
fn sentinel(value: u8) -> ContractUserFunc {
    no_args(8, bc![PU8, b'v', PU8, value, SPUT, P0, RET])
}
fn approval(offset: u8) -> Vec<u8> {
    bc![
        PU8,
        b'u',
        PU8,
        offset,
        PNIL,
        CALLSELFVIEW,
        0,
        0,
        0,
        3,
        ADD,
        SPUT,
        END
    ]
}
fn payable(s: Address, tag: u8, late: bool) -> Vec<u8> {
    let mut b = Vec::new();
    assert_item(&mut b, P0, s.as_bytes());
    assert_item(&mut b, P1, &[0xf8, 1, 3]);
    b.extend(bc![
        PNIL, CALL, 8, 0, 0, 0, 0, 3, DUP, PU8, b'v', SWAP, SPUT, PU8, b't', PU8, tag, SPUT, PNIL,
        NTCTL, 1, POP
    ]);
    if !late {
        b.extend(bc![
            DUP, P1, NEQ, SWAP, PU8, tag, NEQ, AND, BRS, 1, END, PTRUE, RET
        ]);
    } else {
        b.push(END as u8);
    }
    b
}
fn deferred(late: bool) -> Vec<u8> {
    let mut b = bc![
        ALLOC, 2, PU8, b't', SGET, PUT, 0, PU8, b'v', SGET, PUT, 1, PU8, b'd', GET0, PU8, 10, MUL,
        GET1, ADD, SPUT
    ];
    if late {
        b.extend(bc![
            GET1, P1, NEQ, GET1, GET0, NEQ, AND, BRS, 1, END, PTRUE, RET
        ]);
    } else {
        b.push(END as u8);
    }
    b
}
fn selected_vote(b: &[u8], conditional: bool, refused: bool) -> Vec<u8> {
    if !conditional {
        return b.to_vec();
    }
    if refused {
        let mut v = b[..b.len() - 3].to_vec();
        v.extend(bc![PTRUE, RET]);
        v
    } else {
        b[..b.len() - 2].to_vec()
    }
}
struct Providers {
    base: Snap,
    old: [ContractSto; 4],
    a1: ContractSto,
    l1: ContractSto,
    edits: [ContractEdit; 2],
    s: Address,
    lock: Vec<u8>,
    tx: [Tx; 3],
    late: bool,
}
impl Providers {
    fn setup(f: &Fixture, row: &Row) -> Self {
        let (l, r, q, a) = (f.c(1), f.c(2), f.c(3), f.c(4));
        let late = row[3] == "FINAL";
        let mut lock = guard_payer(f.p);
        assert_item(&mut lock, P0, &[0xaa]);
        lock.extend(bc![DUP, P1, ITEMGET, PU16, 0, 14, EQ, AST]);
        assert_item(&mut lock, P2, a.to_addr().as_bytes());
        assert_item(&mut lock, P3, &[0xf8, 1, 3]);
        lock.extend(bc![PNIL, CALLEXTVIEW, 0, 0, 0, 0, 2, P1, NEQ, RET]);
        let (s, proof) = script(lock.clone(), &[l], 0xaa);
        let lib = image(
            &[],
            &[],
            vec![hook(1, bc![END])],
            vec![no_args(1, bc![P1, RET]), sample(false), sentinel(71)],
        );
        let provider = |label: &str, tag: u8| {
            let mut methods = vec![];
            if row[2] == "both" || row[2] == label {
                methods.push(no_args(1, bc![PU8, tag, RET]));
            }
            methods.extend([no_args(3, bc![PU8, tag + 6, RET]), sentinel(tag + 70)]);
            let mut hooks = vec![];
            if label == "Q" {
                hooks.push(hook(50, deferred(late)));
            }
            // Retain both method providers and the original payable owner.
            if row[1].starts_with(label) {
                hooks.push(hook(65, payable(s, tag, late)));
            }
            image(&[], &[], hooks, methods)
        };
        let parents = if row[1] == "RQ" { [r, q] } else { [q, r] };
        let target = image(
            &parents,
            &[l],
            vec![hook(1, approval(20)), hook(2, approval(10))],
            vec![no_args(3, bc![PNIL, CALLUSEVIEW, 0, 0, 0, 0, 2, RET])],
        );
        let old = [lib, provider("R", 2), provider("Q", 3), target];
        let setters = [l, r, q]
            .into_iter()
            .enumerate()
            .map(|(i, c)| {
                f.tx(
                    30 + i as u64,
                    99,
                    c,
                    vec![main_raw(bc![PNIL, CALLEXT, 1, 0, 0, 0, 8, POP, END])],
                )
            })
            .collect::<Vec<_>>();
        let start = f.setup(&old, &setters);
        let base = fund(&fund(&start, f.p, 10_000_000_000), s, 900_000_000);
        let d = packet(1, vec![], vec![sample(true)]);
        let u = packet(1, vec![], vec![no_args(1, bc![PU8, 4, RET])]);
        let l1 = edited(&old[0], &d);
        let a1 = edited(&old[3], &u);
        let fallback = Action::TransferHacTo(protocol::transfer::TransferHacTo::new(
            field::AddrOrPtr::Addr(addr(&f.other)),
            zhu(1),
        ));
        let tx = [
            f.tx(40, 99, l, vec![update(l, d.clone())]),
            f.tx(41, 99, a, vec![update(a, u.clone())]),
            f.tx(
                42,
                99,
                a,
                vec![
                    proof,
                    s11(vec![
                        main_raw(payment_body(Some(s), a.to_addr(), 3)),
                        fallback,
                    ]),
                ],
            ),
        ];
        Self {
            base,
            old,
            a1,
            l1,
            edits: [d, u],
            s,
            lock,
            tx,
            late,
        }
    }

    fn plan(&self, f: &Fixture, r: &Row, op: u8, prefix: &str) -> Prediction<'static> {
        let live = prefix.contains('D');
        let installed = prefix.contains('U');
        let lib = if live { &self.l1 } else { &self.old[0] };
        if op == b'D' {
            return Prediction::new([81, load(lib), 0, 0], "-").priced(self.edits[0].size() as u64);
        }
        let t = op == b'T';
        let tag = if r[1] == "RQ" { 2 } else { 3 };
        let late_stop = t && r[9] == "T Deferred";
        let fallback = t && r[10] == "fallback";
        let missing = if t { r[8] == "miss" } else { r[7] == "miss" };
        let mut bill = Bill(
            80,
            load(lib) + load(if installed { &self.a1 } else { &self.old[3] }),
        );
        let mut providers = [false; 2];
        if t {
            providers[tag as usize - 2] = true;
        }
        if live && !installed {
            for provider in r[1].chars() {
                providers[usize::from(provider == 'Q')] = true;
                if r[2] == "both" || r[2].starts_with(provider) {
                    break;
                }
            }
        }
        if t && !missing && !fallback {
            providers[1] = true;
        }
        for (idx, seen) in providers.iter().enumerate() {
            if *seen {
                bill.1 += load(&self.old[idx + 1]);
            }
        }
        // Receiver and old approval share A.bridge -> Use(L.sample) -> rate.
        bill.0 += if missing {
            13 + 25
        } else {
            14 + if live { 26 } else { 12 } + 2
        };
        if !t {
            let b = approval(if r[6] == "Append" { 10 } else { 20 });
            bill.add(if missing { &b[..b.len() - 3] } else { &b });
            return Prediction::new(
                bill.price(if missing { 0 } else { 64 }, 0),
                if missing { "miss" } else { "-" },
            )
            .priced(self.edits[1].size() as u64);
        }
        bill.0 += 48 + 64;
        let main = payment_body(Some(self.s), f.c(4).to_addr(), 3);
        bill.add(if missing || fallback {
            &main[..main.len() - 1]
        } else {
            &main
        });
        bill.add(&self.lock);
        // Four tuple-of-five accesses and two address comparisons.
        bill.1 += 4 + 2;
        bill.0 += if live { 26 } else { 12 } + 2;
        let payable = payable(self.s, tag, self.late);
        if missing {
            let end = payable.iter().rposition(|&b| b == CALL as u8).unwrap() + 7;
            bill.add(&payable[..end]);
        } else {
            bill.add(&selected_vote(&payable, !self.late, fallback));
        }
        bill.1 += 1;
        if !missing && !fallback {
            bill.0 += 80;
            bill.add(&selected_vote(&deferred(self.late), self.late, late_stop));
        }
        let stop = if missing {
            "miss"
        } else if late_stop {
            "Deferred"
        } else {
            "-"
        };
        Prediction::new(
            bill.price(
                if missing {
                    0
                } else if fallback {
                    128
                } else {
                    208
                },
                if fallback { 80 } else { 40 },
            ),
            stop,
        )
        .movement(-i64::from(fallback))
    }

    fn check(&self, f: &Fixture, r: &Row) {
        let mut plan = Vec::new();
        let mut txs = vec![];
        for (i, op) in r[4].bytes().enumerate() {
            let idx = match op {
                b'D' => 0,
                b'U' => 1,
                b'T' => 2,
                _ => unreachable!(),
            };
            txs.push(self.tx[idx].clone());
            if plan.last().is_none_or(|step: &Prediction| step.success()) {
                plan.push(self.plan(f, r, op, &r[4][..i]));
            }
        }
        let out = run(f, &self.base, &txs, r[5], &plan, true);
        assert_eq!(r[11] == "ACCEPT", out.kept == 3);
        assert_eq!(&r[4][..out.kept], if r[12] == "∅" { "" } else { r[12] });
        assert_eq!(num::<u64>(r[13]), out.blocks);
        let a = if r[14] == "1" { &self.a1 } else { &self.old[3] };
        let l = if r[15] == "1" { &self.l1 } else { &self.old[0] };
        for (i, obj) in [l, &self.old[1], &self.old[2]].into_iter().enumerate() {
            check_record(
                &out.snap,
                f.c(i as u32 + 1),
                obj,
                &[(b'v', Value::U8(71 + i as u8))],
                0,
            );
        }
        check_record(
            &out.snap,
            f.c(4),
            a,
            &ascii_status(b"utvd", &r[16..=19]),
            num::<u64>(r[21]) * 100_000_000,
        );
        assert_eq!(zbal(&out.snap, self.s), num::<u64>(r[20]) * 100_000_000);
        assert_eq!(zbal(&out.snap, addr(&f.other)), num::<u64>(r[22]));
        let status: i64 = out.reports.iter().map(|rep| rep.cost[2]).sum();
        let edges: i64 = out.reports.iter().map(|rep| rep.cost[3]).sum();
        assert_eq!(status, num::<i64>(r[25]));
        assert_eq!(edges, num::<i64>(r[23]) * 40);
        for (op, rep) in r[4].bytes().zip(&out.reports) {
            if op == b'T' {
                let w = writes(rep);
                if r[8] == "miss" {
                    assert!(w.is_empty());
                } else {
                    assert_eq!(w[0], (b'v', Value::U8(num(r[8]))));
                    assert_eq!(w[1], (b't', Value::U8(if r[1] == "RQ" { 2 } else { 3 })));
                }
            }
        }
    }
}

#[test]
fn provider_switch() {
    let f = Fixture::new();
    let table = rows(include_str!("../../../semantics/hvm/provider-switch.tsv"));
    let primary = cases("PRV");
    assert_eq!((table.len(), primary.len()), (384, 100));
    for group in table.chunks_exact(24) {
        let model = Providers::setup(&f, &group[0]);
        for r in group {
            let row = primary.iter().find(|row| row[15].starts_with(r[0]));
            projection(row, r[0], || {
                if let Some(row) = row {
                    assert_eq!(row[8], r[11]);
                    assert_eq!(row[7], format!("{}, cuts {}", r[4], r[5]));
                }
                model.check(&f, r);
            });
        }
    }
    finish();
}

#[test]
fn signed_origin_providers() {
    let f = Fixture::new();
    let table = rows(include_str!("../../../semantics/hvm/provider-switch.tsv"));
    for group in table.chunks_exact(24) {
        let r = &group[0];
        let label = format!("ORIGIN.PRV.{}.{}.{}", r[1], r[2], r[3]);
        verify(&label, "BLOCK", || {
            let model = Providers::setup(&f, r);
            assert_eq!(zbal(&model.base, model.s), 900_000_000);
            let root = publication::digest(&publication::materialize(&model.base));
            note(format!("ROOT {root}"));
        });
    }
    finish();
}
