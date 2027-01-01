//! Two issued receipts are immutable evidence. Repair changes the calculation
//! of an unpaid quote and leaves all prior paid markers in their owners' state.
use super::{books::*, issuance::*, pricing::*, rent::*, store::*, *};
use std::{cell::RefCell, collections::HashMap};
use vmwire::rt::{Bytecode::*, ContractAddrListW1, ContractEdit, ContractSto};
macro_rules! bc { ($($code:expr),* $(,)?)=>{vec![$($code as u8),*]} }
fn main_p(p: Address) -> Vec<u8> {
    [bc![ACTENV, 2], buf(p.as_ref()), bc![EQ, AST]].concat()
}
fn zero() -> Vec<u8> {
    bc![DUP, TNIL, BRS, 2, JMPS, 2, POP, P0]
}
fn marker() -> Vec<u8> {
    bc![GET0, P1, EQ, PU8, b'x', PU8, b'y', CHOOSE]
}
fn plan(mode: &str) -> Vec<u8> {
    let mut data = bc![ALLOC, 3, PUT, 0, PU8, b'c', SGET, PU8, b'd', SGET];
    data.extend(match mode {
        "PIN" | "REPAIR" => bc![PUT, 2, PUT, 1, GET0, P1, EQ, GET1, GET2, CHOOSE],
        "SWAP" => bc![PUT, 2, PUT, 1, GET0, P1, EQ, GET2, GET1, CHOOSE],
        "LIVE" => bc![POP, POP, P1, CALLUSEVIEW, 0, 0, 0, 0, 2],
        "POOL" => bc![ADD, P2, DIV],
        _ => unreachable!(),
    });
    if mode == "REPAIR" {
        data.push(NOP as u8)
    }
    data.extend(bc![PUT, 1]);
    data.extend(marker());
    data.push(SGET as u8);
    data.extend(zero());
    data.extend(bc![
        PUT, 2, GET1, GET2, GT, BRS, 2, P0, RET, GET1, GET2, SUB, CU8, RET
    ]);
    data
}
fn subject(p: Address, c: Address, d: Address, l: ContractAddress, mode: &str) -> ContractSto {
    let deposit = [
        main_p(p),
        bc![DUP, P0, ITEMGET],
        buf(p.as_ref()),
        bc![
            EQ, AST, DUP, P1, ITEMGET, PU16, 4, 1, CU64, EQ, AST, P2, ITEMGET, P1, CU64, EQ, AST
        ],
        bc![
            PU8,
            b'c',
            SGET,
            TNIL,
            BRS,
            9,
            PU8,
            b'd',
            SGET,
            TNIL,
            AST,
            PU8,
            b'd',
            JMPS,
            2,
            PU8,
            b'c',
            P1,
            CALLUSEVIEW,
            0,
            0,
            0,
            0,
            2,
            SPUT,
            END
        ],
    ]
    .concat();
    let permit = [
        main_p(p),
        bc![ALLOC, 2, DUP, P0, ITEMGET, DUP],
        buf(c.as_ref()),
        bc![EQ, SWAP],
        buf(d.as_ref()),
        bc![EQ, OR, AST, DUP, P0, ITEMGET],
        buf(c.as_ref()),
        bc![
            EQ,
            P1,
            P2,
            CHOOSE,
            PUT,
            0,
            P1,
            ITEMGET,
            GET0,
            CALLSELFVIEW,
            0,
            0,
            0,
            1,
            DUP,
            PUT,
            1
        ],
        bc![PBUF, 2, 0xf0, 1, SWAP, CAT, EQ, AST],
        marker(),
        bc![DUP, SGET],
        zero(),
        bc![
            GET1, ADD, CU8, SPUT, PNIL, ACTVIEW, 0x22, PBUF, 1, 1, EQ, BRS, 1, END, PTRUE, RET
        ],
    ]
    .concat();
    let change = bc![PNIL, ACTVIEW, 0x22, PBUF, 1, 7, EQ, BRS, 1, END, PTRUE, RET];
    let mut model = methods(
        image(vec![
            (1, change),
            (55, permit),
            (65, bc![END]),
            (68, deposit),
        ]),
        vec![ext(1, plan(mode))],
    );
    model.library = ContractAddrListW1::from(vec![l]).unwrap();
    model
}
fn receiver(a: Address) -> ContractSto {
    let pay = [
        bc![DUP, P0, ITEMGET],
        buf(a.as_ref()),
        bc![
            EQ, AST, P1, ITEMGET, DUP, SIZE, P3, EQ, AST, DUP, LEFT, 2, PBUF, 2, 0xf0, 1, EQ, AST,
            P2, BYTE, DUP, P0, GT, AST, DUP, PU8, 5, LE, AST, ALLOC, 1, PUT, 0, PU8, b's', DUP,
            SGET
        ],
        zero(),
        bc![
            GET0, ADD, CU8, SPUT, PNIL, NTCTL, 1, POP, PNIL, ACTVIEW, 0x22, DUP, PBUF, 1, 2, EQ,
            BRS, 9, PBUF, 1, 4, EQ, BRS, 1, END, P1, RET, PTRUE, RET
        ],
    ]
    .concat();
    let late = bc![
        PU8, b'b', PU8, b's', SGET, SPUT, PNIL, ACTVIEW, 0x22, DUP, PBUF, 1, 5, EQ, SWAP, PBUF, 1,
        6, EQ, OR, BRS, 1, END, PTRUE, RET
    ];
    image(vec![(50, late), (65, pay)])
}
fn draw(a: Address, dest: Address, first: bool) -> Act {
    let account = [a.encode(), vec![1]].concat();
    let request = [a.encode(), dest.encode(), vec![0xf0, 1]].concat();
    maincall(
        [
            bc![
                ALLOC,
                1,
                if first { P1 } else { P2 },
                CALLEXTVIEW,
                1,
                0,
                0,
                0,
                1,
                PUT,
                0,
                GET0,
                P0,
                GT,
                BRS,
                2,
                PTRUE,
                RET
            ],
            buf(&account),
            bc![ACTVIEW, 3, CU64, GET0, CU64, GE, BRS, 2, PTRUE, RET],
            buf(&request),
            bc![
                GET0, CAT, ACTION, 14, PNIL, ACTVIEW, 0x22, PBUF, 1, 3, EQ, BRS, 1, END, PTRUE, RET
            ],
        ]
        .concat(),
    )
}
struct Book {
    p: Snap,
    old: ContractSto,
    fix: ContractEdit,
    current: ContractSto,
    lib: ContractSto,
    holder: ContractSto,
    a: ContractAddress,
    c: ContractAddress,
    d: ContractAddress,
    l: ContractAddress,
}
impl Book {
    fn new(issuer: &Account, chain: &Chain, mode: &str) -> Self {
        let [l, a, c, d] = [1, 2, 3, 4].map(|n| contract(issuer, n));
        let pp = addr(issuer);
        let old = subject(pp, c.to_addr(), d.to_addr(), l, mode);
        let fix = replace(1, 1, plan("REPAIR"));
        assert!(fix.size() <= 2048);
        let current = version(old.clone(), &fix);
        let market = methods(image(vec![(1, bc![END])]), vec![ext(2, bc![P3, RET])]);
        let price = replace(1, 2, bc![PU8, 5, RET]);
        let lib = version(market.clone(), &price);
        let holder = receiver(a.to_addr());
        let pre = init(chain, H - 4, &[(issuer, 500 * HAC)]);
        let make = |idx, act| tx(3, &[issuer], zhu(FEE), 99, idx, vec![act]);
        let built = decide(
            chain,
            &pre,
            &[
                make(0, issue(meta(1025, pp, 2), zhu(8 * HAC))),
                make(1, deployment(1, &market)),
                make(2, deployment(2, &old)),
                make(3, deployment(3, &holder)),
                make(4, deployment(4, &holder)),
            ],
            "ACCEPT",
            "",
        );
        let first = decide(
            chain,
            &built,
            &[
                make(5, pay(a.to_addr(), zhu(8))),
                make(6, payment(pp, pp, a.to_addr(), 1025, 1)),
            ],
            "ACCEPT",
            "",
        );
        status(&first, a, &[("c", Value::U8(3))]);
        let quoted = decide(
            chain,
            &first,
            &[make(7, update(l, &price, price.size() as u64 * 5_000_000))],
            "ACCEPT",
            "",
        );
        let p = decide(
            chain,
            &quoted,
            &[make(8, payment(pp, pp, a.to_addr(), 1025, 1))],
            "ACCEPT",
            "",
        );
        assert!(zbal(&p, pp) >= 100 * HAC);
        status(&p, a, &[("c", Value::U8(3)), ("d", Value::U8(5))]);
        Self {
            p,
            old,
            fix,
            current,
            lib,
            holder,
            a,
            c,
            d,
            l,
        }
    }
    fn update(&self, p: &Account, id: u64, signal: u8) -> Tx {
        tx(
            3,
            &[p],
            zhu(FEE),
            99,
            id,
            vec![
                msg(&[signal]),
                update(self.a, &self.fix, self.fix.size() as u64 * 5_000_000),
            ],
        )
    }
    fn draw(&self, p: &Account, f: Address, id: u64, who: u8, signal: u8, fee: u64) -> Tx {
        let dest = match who {
            b'C' => self.c,
            b'D' => self.d,
            _ => unreachable!(),
        };
        caller(
            p,
            &[self.a],
            99,
            id,
            vec![
                msg(&[signal]),
                select(
                    1,
                    1,
                    vec![
                        draw(self.a.to_addr(), dest.to_addr(), who == b'C'),
                        pay(f, zhu(fee)),
                    ],
                ),
            ],
        )
    }
    fn assert_state(&self, out: &Snap, rev: u64, c: u64, d: u64) {
        check_image(
            out,
            self.a,
            if rev == 0 { &self.old } else { &self.current },
        );
        check_image(out, self.l, &self.lib);
        let mut paid = vec![(b'c', 3), (b'd', 5)];
        for (v, k, q) in [(self.c, b'x', c), (self.d, b'y', d)] {
            assert_eq!(zbal(out, v.to_addr()), q);
            check_image(out, v, &self.holder);
            if q > 0 {
                simple(out, v, &[(b's', q as u8), (b'b', q as u8)]);
                paid.push((k, q as u8))
            } else {
                simple(out, v, &[])
            }
        }
        simple(out, self.a, &paid);
        assert_eq!(zbal(out, self.a.to_addr()), 8 - c - d);
        assert_eq!(amount(out, self.a.to_addr(), 1025), 2)
    }
}
fn signal(op: u8, t: &str) -> u8 {
    match (op, t) {
        (b'1', "permit1") => 1,
        (b'1', "receive1") => 2,
        (b'1', "main1") => 3,
        (b'1', "fault1") => 4,
        (b'1', "late1") => 5,
        (b'2', "late2") => 6,
        (b'R', "veto") => 7,
        _ => 0,
    }
}
#[test]
fn vested_claims() {
    let [a, m, f, prior] = ["VST P", "VST M", "VST F", "prior M"].map(account);
    let c = Chain::new(addr(&m));
    let earlier = Chain::new(addr(&prior));
    let cache = RefCell::new(HashMap::new());
    let closure = include_str!("../../../semantics/review/vintage-closure.tsv")
        .lines()
        .skip(1)
        .map(|v| {
            let row = v.split('\t').collect::<Vec<_>>();
            (row[0], row)
        })
        .collect::<HashMap<_, _>>();
    project(
        "VST",
        include_str!("../../../semantics/hvm/vintage.tsv"),
        |x, _| {
            let (profile, requests, order, cuts, reason) = (x[1], x[2], x[3], x[4], x[5]);
            let mut cache = cache.borrow_mut();
            let book = cache
                .entry(profile.to_string())
                .or_insert_with(|| Book::new(&a, &earlier, profile));
            let routes = x[6].split_whitespace().collect::<Vec<_>>();
            let end = routes.len();
            let mut tip = book.p.clone();
            let mut receipts = vec![];
            let mut local = [0u64; 4];
            let mut kept = String::new();
            for range in group_ranges(&order[..end], cuts) {
                let txs = range
                    .clone()
                    .map(|pos| {
                        let op = order.as_bytes()[pos];
                        let code = signal(op, reason);
                        if op == b'R' {
                            book.update(&a, 22, code)
                        } else {
                            let num = op - b'0';
                            book.draw(
                                &a,
                                addr(&f),
                                10 + num as u64,
                                requests.as_bytes()[num as usize - 1],
                                code,
                                num as u64,
                            )
                        }
                    })
                    .collect::<Vec<_>>();
                let failed = range.end == end && x[8] == "REJECT";
                let why = match x[7] {
                    "1 receiver" => "return|fault|exit",
                    "R Change" => "change|revert",
                    _ => "deferred|revert",
                };
                let (out, rc) = verdict_with_receipts(
                    &c,
                    &tip,
                    &txs,
                    if failed { "REJECT" } else { "ACCEPT" },
                    why,
                );
                for (index, pos) in range.clone().enumerate() {
                    let rep = measured(&c, &tip, &txs, index);
                    assert_eq!(rep.error.is_some(), failed && pos + 1 == end);
                    local[0] += rep.cost[3] as u64 / 40;
                    local[2] += rep.cost[2] as u64;
                    if !failed {
                        local[3] += rep.cost[2] as u64
                    }
                    if order.as_bytes()[pos] == b'R' {
                        assert_eq!(rep.frames.len(), 1);
                        local[1] += 80;
                        continue;
                    }
                    let (quote, path) = routes[pos].split_once('/').unwrap();
                    let q = counts(quote)[0] as u8;
                    assert_eq!(site_results(&rep, CALLEXTVIEW), vec![Value::U8(q)]);
                    let attempts = if matches!(path, "zero" | "short") {
                        0
                    } else {
                        1
                    };
                    assert_eq!(
                        site_results(&rep, CALLSELFVIEW),
                        vec![Value::U8(q); attempts]
                    );
                    let hooks =
                        rep.frames
                            .iter()
                            .skip(1)
                            .filter(|frame| {
                                [&book.old, &book.holder].iter().any(|contract| {
                                    contract.abstcalls.as_list().iter().any(|h| {
                                        h.code_stuff.data.as_ref() == frame.code.as_slice()
                                    })
                                })
                            })
                            .count();
                    assert_eq!(
                        hooks,
                        match path {
                            "zero" | "short" => 0,
                            "permit" => 1,
                            "paid" | "late" => 3,
                            _ => 2,
                        }
                    );
                    local[1] += 48 + 80 * hooks as u64;
                }
                if !failed {
                    kept.push_str(&order[range]);
                    receipts.extend(rc)
                }
                tip = out;
            }
            assert_eq!(kept, if x[9] == "∅" { "" } else { x[9] });
            assert_eq!(local, [n(x, 21), n(x, 22), n(x, 23), n(x, 24)]);
            let (rev, balance, cp, dp, fp) = (n(x, 12), n(x, 13), n(x, 14), n(x, 15), n(x, 16));
            book.assert_state(&tip, rev, cp, dp);
            assert_eq!(zbal(&tip, addr(&f)), fp);
            assert_eq!(balance + cp + dp, 8);
            assert_eq!(n(x, 17), 3u64.saturating_sub(cp));
            assert_eq!(n(x, 18), 5u64.saturating_sub(dp));
            assert_eq!(n(x, 17) + n(x, 18), balance + n(x, 19));
            let fees = FEE * receipts.len() as u64;
            let bytes = rev * book.fix.size() as u64;
            let burn = bytes * 5_000_000;
            totals(&book.p, &tip, 0, rev, bytes, burn * 100);
            let gas = check_fees(&book.p, &tip, fees, fees, burn);
            assert_eq!(
                gas,
                PRICE * receipts.iter().map(|x| x.gas_charged as u64).sum::<u64>()
            );
            assert_eq!(
                zbal(&tip, addr(&a)),
                zbal(&book.p, addr(&a)) - fees - burn - gas - fp
            );
            assert_eq!(zbal(&tip, c.miner), 8 * HAC * n(x, 10) + fees);
            let mut state = &closure[x[11]];
            let path = state[17];
            match path {
                "done" => assert_eq!((cp, dp), (3, 5)),
                "impossible" => {
                    assert!(cp > 3 || dp > 5);
                    assert_eq!(n(x, 19), n(x, 20));
                    assert_eq!(n(x, 20), cp.saturating_sub(3) + dp.saturating_sub(5));
                    // Reprice once if needed. The overpaid claimant has a zero
                    // quote, while the other claim exceeds the entire reserve.
                    if rev == 0 {
                        tip = decide(&c, &tip, &[book.update(&a, 92, 0)], "ACCEPT", "");
                        state = &closure[state[15]];
                    }
                    book.assert_state(&tip, 1, cp, dp);
                    assert_eq!(state[17], "impossible");
                    for (i, op) in [b'C', b'D'].into_iter().enumerate() {
                        assert_eq!(state[13 + i], state[0]);
                        assert_eq!(n(state, 11 + i), n(x, 17 + i));
                        let retry = book.draw(&a, addr(&f), 93 + i as u64, op, 0, 1);
                        tip = decide(&c, &tip, &[retry], "ACCEPT", "");
                        book.assert_state(&tip, 1, cp, dp);
                        assert_eq!(zbal(&tip, addr(&f)), fp + 1 + i as u64);
                    }
                }
                _ => {
                    for (i, op) in path.bytes().enumerate() {
                        let id = 92 + i as u64;
                        let check = if op == b'R' {
                            book.update(&a, id, 0)
                        } else {
                            book.draw(&a, addr(&f), id, op, 0, 1)
                        };
                        tip = decide(&c, &tip, &[check], "ACCEPT", "");
                        let link = match op {
                            b'C' => 13,
                            b'D' => 14,
                            b'R' => 15,
                            _ => unreachable!(),
                        };
                        state = &closure[state[link]];
                        book.assert_state(&tip, n(state, 2), n(state, 3), n(state, 4))
                    }
                }
            }
            if path != "impossible" {
                assert_eq!(state[16], "1")
            }
        },
    );
}

// Expanded signed origins.
#[test]
fn signed_origin_vintage_tail() {
    let [a, m, f, prior] = ["VST P", "VST M", "VST F", "prior M"].map(account);
    let c = Chain::new(addr(&m));
    let earlier = Chain::new(addr(&prior));
    let cache = RefCell::new(HashMap::new());

    let mut done = 0;
    for line in include_str!("../../../semantics/hvm/vintage.tsv")
        .lines()
        .skip(1)
    {
        let row = line.split('\t').collect::<Vec<_>>();
        let x = row.as_slice();
        if x[8] != "REJECT" {
            continue;
        }
        let end = x[6].split_whitespace().count();
        if end >= 3 || x[4].as_bytes()[end - 1] != b'0' {
            continue;
        }
        done += 1;
        verify(&format!("ORIGIN.{}", x[0]), "BLOCK", || {
            let (profile, requests, order, cuts, reason) = (x[1], x[2], x[3], x[4], x[5]);
            let mut cache = cache.borrow_mut();
            let book = cache
                .entry(profile.to_string())
                .or_insert_with(|| Book::new(&a, &earlier, profile));

            let txs = (0..3)
                .map(|pos| {
                    let op = order.as_bytes()[pos];
                    let code = signal(op, reason);
                    if op == b'R' {
                        book.update(&a, 22, code)
                    } else {
                        let num = op - b'0';
                        book.draw(
                            &a,
                            addr(&f),
                            10 + num as u64,
                            requests.as_bytes()[num as usize - 1],
                            code,
                            num as u64,
                        )
                    }
                })
                .collect::<Vec<_>>();

            let why = match x[7] {
                "1 receiver" => "return|fault|exit",
                "R Change" => "change|revert",
                _ => "deferred|revert",
            };
            origin::expanded(&c, &book.p, &txs, order, cuts, end, why);
        });
    }
    assert_eq!(done, 268);
    finish();
}
