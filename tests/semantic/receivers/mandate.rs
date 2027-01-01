//! MND. Each history starts from a prior signed payment. Regroup three fresh
//! transactions at the prescribed block boundaries, then probe the actual head.
use super::*;
use std::collections::HashMap;
use vmwire::rt::Bytecode::*;
const B: u8 = b'b';
const X: u8 = b'x';
const Y: u8 = b'y';
const P: u8 = b'p';
const R: u8 = b'r';
const S: u8 = b's';
struct Roles {
    o: Account,
    n: Account,
    x: Account,
    y: Account,
    z: Account,
}
impl Roles {
    fn new() -> Self {
        let key = |tag| account(&format!("mandate/{tag}"));
        Self {
            o: key("O"),
            n: key("N"),
            x: key("X"),
            y: key("Y"),
            z: key("Z"),
        }
    }
    fn quorum(&self) -> Vec<u8> {
        let mut input = vec![3];
        for a in [&self.x, &self.y, &self.z] {
            input.extend(addr(a).encode());
        }
        let first = literal(&input);
        input.push(2);
        [
            first,
            bc![ACTVIEW, 10, P2, GE],
            literal(&input),
            bc![ACTVIEW, 11, DUPN, 2, EQ, AST, SWAP, POP],
        ]
        .concat()
    }
    fn rotate(&self, w: &World) -> Vec<u8> {
        [
            main_is(w.p),
            bc![AST, PU8, B, SGET, P1, EQ, AST],
            sign_check(addr(&self.o)),
            sign_check(addr(&self.n)),
            bc![AND],
            self.quorum(),
            bc![AND, NOT, DUP, BRS, 4, PU8, B, P2, SPUT, RET],
        ]
        .concat()
    }
    fn payable(&self, w: &World) -> Vec<u8> {
        let setup = bc![
            PU8, B, SGET, TNIL, AST, PU8, X, SGET, TNIL, AST, PU8, B, P1, SPUT, PU8, X, P1, SPUT,
            END
        ];
        [
            require_item(0, address_literal(w.p)),
            when(
                [item(1), literal(&zhu(4 * HAC).encode()), bc![EQ]].concat(),
                setup,
            ),
            require_item(1, literal(&zhu(2 * HAC).encode())),
            bc![
                PU8, B, SGET, PU8, Y, SGET, TNIL, AST, PU8, Y, SWAP, SPUT, END
            ],
        ]
        .concat()
    }
    // Locals 0 and 1 hold the proposed party and bill amount. Compare both
    // inputs independently even when one condition has already failed.
    fn eligible(&self, policy: &str) -> Vec<u8> {
        let mut body = bc![PU8, B, SGET, PUT, 2];
        for (amount, bill, marker) in [(4, X, R), (2, Y, S)] {
            body.extend(when(
                bc![GET1, PU8, amount, EQ],
                bc![
                    PU8, bill, SGET, DUP, TNIL, NOT, AST, PUT, 3, PU8, marker, SGET, TNIL, AST
                ],
            ));
        }
        body.extend(bc![GET0, if policy == "LIVE" { GET2 } else { GET3 }, EQ]);
        body.extend(self.quorum());
        if policy == "CARRY" {
            body.extend(bc![GET2, P2, EQ, OR]);
        }
        body.push(AND as u8);
        body
    }
    fn permit(&self, w: &World, policy: &str, gate: &str) -> Vec<u8> {
        let mut body = [
            main_is(w.p),
            bc![AST, ALLOC, 4],
            item(0),
            bc![DUP],
            address_literal(addr(&self.o)),
            bc![EQ, SWAP],
            address_literal(addr(&self.n)),
            bc![EQ, OR, AST],
            item(0),
            address_literal(addr(&self.o)),
            bc![EQ, BRS, 3, P2, JMPS, 1, P1, PUT, 0],
            item(1),
            bc![DUP],
            literal(&zhu(4 * HAC).encode()),
            bc![EQ, SWAP],
            literal(&zhu(2 * HAC).encode()),
            bc![EQ, OR, AST],
            digit(1),
            bc![
                PUT, 1, PU8, P, GET0, PU8, 10, MUL, GET1, ADD, SPUT, PNIL, NTCTL, 1, POP
            ],
        ]
        .concat();
        if gate == "NOW" {
            body.extend(self.eligible(policy));
            body.extend(bc![BRS, 2, PTRUE, RET]);
        }
        body.push(END as u8);
        body
    }
    fn deferred(&self, policy: &str, gate: &str) -> Vec<u8> {
        let mut body = bc![
            TNIL, AST, ALLOC, 4, PU8, P, SGET, DUP, PU8, 10, DIV, PUT, 0, PU8, 10, MOD, PUT, 1
        ];
        if gate == "FINAL" {
            body.extend(self.eligible(policy));
        }
        body.extend(bc![
            GET1, PU8, 4, EQ, BRS, 4, PU8, S, JMPS, 2, PU8, R, GET0, SPUT
        ]);
        if gate == "FINAL" {
            body.extend(bc![BRS, 2, PTRUE, RET]);
        }
        body.push(END as u8);
        body
    }
    fn view(&self, k: u8, m: u8, policy: &str) -> Vec<u8> {
        let mut body = self.quorum();
        body.extend(bc![
            AST, PU8, k, SGET, DUP, TNIL, NOT, BRS, 2, P0, RET, PU8, m, SGET, TNIL, BRS, 2, P3, RET
        ]);
        if policy == "LIVE" {
            body.extend(bc![POP, PU8, B, SGET]);
        }
        body.push(RET as u8);
        body
    }
    fn setup(&self, w: &World, policy: &str, gate: &str) -> (Snap, u64) {
        let img = functions(
            image(vec![
                (50, self.deferred(policy, gate)),
                (55, self.permit(w, policy, gate)),
                (65, self.payable(w)),
            ]),
            vec![
                user(1, vec![], Some(ValueTy::Bool), self.rotate(w)),
                user(2, vec![], Some(ValueTy::U8), self.view(X, R, policy)),
                user(3, vec![], Some(ValueTy::U8), self.view(Y, S, policy)),
            ],
        );
        let prior = w.tx(99, 21, None, vec![pay(w.v, 4 * HAC)]);
        let k = load(&img);
        let start = fund(&w.setup(&[img], &[prior]), w.p, 100 * HAC);
        assert_eq!(zbal(&start, w.v), 4 * HAC);
        for a in [&self.o, &self.n, &self.x, &self.y, &self.z] {
            assert_eq!(zbal(&start, addr(a)), 0);
        }
        w.status(&start, &[(B, Value::U8(1)), (X, Value::U8(1))]);
        (start, k)
    }
    fn claim(&self, w: &World, who: Address, amount: u64, yz: bool, serial: u64) -> Tx {
        let acts = vec![one(vec![
            maincall([send(w.v, who, amount * HAC), bc![END]].concat()),
            pay(w.o, 2),
        ])];
        let mut signers = vec![&self.z];
        if yz {
            signers.insert(0, &self.y);
        }
        extra_tx(w, w.v, &signers, serial, acts)
    }
    fn run(&self, w: &World, r: &Row, start: &Snap, k: u64) {
        let extras = match r[1] {
            "joint" | "veto" => vec![&self.o, &self.n, &self.x, &self.y],
            "short" => vec![&self.o, &self.n, &self.x],
            "noO" => vec![&self.n, &self.x, &self.y, &self.z],
            "noN" => vec![&self.o, &self.x, &self.y, &self.z],
            _ => unreachable!(),
        };
        let mut rotate = bc![PNIL, CALLEXT, 1, 0, 0, 0, 1];
        if r[1] == "veto" {
            rotate.extend(bc![POP, PTRUE]);
        }
        rotate.push(RET as u8);
        let amount = num(&r[3][1..]);
        let asked = if r[3].starts_with('O') { 1 } else { 2 };
        let who = addr(if asked == 1 { &self.o } else { &self.n });
        let txs = [
            extra_tx(
                w,
                w.v,
                &extras,
                0,
                vec![one(vec![maincall(rotate), pay(w.o, 1)])],
            ),
            w.tx(99, 1, None, vec![pay(w.v, 2 * HAC)]),
            self.claim(w, who, amount, r[4] == "YZ", 2),
        ];
        let stop = match r[27] {
            "ACCEPT" => "-",
            "REJECT" => "D.true",
            _ => unreachable!(),
        };
        let fallback = r[12] == "02";
        let d = r[22] != "-";
        let wrote = matches!(r[1], "joint" | "veto");
        let mut bills = [
            Bill::subtotal("-", -i64::from(fallback)).selected(r[12]),
            Bill::subtotal("-", -2 * HAC as i64),
            Bill::subtotal(stop, if d { 0 } else { -2 }).selected(r[21]),
        ];
        let partial = [
            [
                40 + 40 * i64::from(fallback),
                292 + 128 * i64::from(wrote),
                22,
                8 + 64 * i64::from(wrote),
            ],
            [0, 336, 0, 72],
            [
                if d { 40 } else { 80 },
                605 + 272 * i64::from(d),
                30,
                80 + 72 * i64::from(d),
            ],
        ];
        for i in 0..3 {
            bills[i].cost[2] = partial[i][3];
            bills[i].cost[3] = partial[i][0];
        }
        let mut head = start.clone();
        let mut first = 0;
        let mut reports = vec![];
        let mut heights = [None; 3];
        for end in 0..3 {
            if end < 2 && r[6].as_bytes()[end] == b'0' {
                continue;
            }
            let (next, rs) = w.run(&head, &txs[first..=end], &bills[first..=end]);
            if next.bind().height > head.bind().height {
                heights[first..=end].fill(Some(next.bind().height));
            }
            head = next;
            first = end + 1;
            reports.extend(rs);
        }
        for (j, report) in reports.iter().enumerate() {
            assert!(report.cost[0] >= partial[j][1]);
            assert!(report.cost[1] >= partial[j][2] + k as i64);
            assert_eq!(
                CoreStateRead::wrap(&reader(&head))
                    .tx_exist(&txs[j].id())
                    .unwrap()
                    .map(|h| h.uint()),
                heights[j]
            );
        }
        let n = heights.iter().flatten().count();
        assert_eq!(head.bind().height, H - 1 + num(r[29]));
        assert_eq!(r[28], if n == 0 { "∅" } else { &"MJT"[..n] });
        for (limit, off) in [(3, 46), (n, 50)] {
            let totals: [i64; 4] =
                std::array::from_fn(|j| partial[..limit].iter().map(|t| t[j]).sum());
            assert_eq!(totals, vector(r, off));
        }
        self.trace(&reports, r, amount, asked);
        let mut expected = vec![];
        for (key, val) in [B, X, Y, P, R, S].into_iter().zip(&r[30..36]) {
            if *val != "-" {
                expected.push((key, Value::U8(num(val) as u8)));
            }
        }
        w.status(&head, &expected);
        let balances = [w.v, addr(&self.o), addr(&self.n)].map(|a| zbal(&head, a));
        assert_eq!(
            balances,
            [num(r[36]) * HAC, num(r[37]) * HAC, num(r[38]) * HAC]
        );
        assert_eq!(zbal(&head, w.o), num(r[39]));
        assert_eq!(
            balances.iter().sum::<u64>(),
            (4 + 2 * u64::from(n >= 2)) * HAC
        );
        let mut due = [4, 0];
        if n >= 2 {
            due[(num(r[13]) - 1) as usize] += 2;
        }
        let paid = balances[asked as usize] / HAC;
        if paid > 0 && asked == num(r[17]) {
            due[(asked - 1) as usize] -= paid;
        }
        assert_eq!(due, [num(r[40]), num(r[41])]);
        assert_eq!(due.iter().sum::<u64>() - balances[0] / HAC, num(r[42]));
        assert_eq!(if r[4] == "Z" { paid } else { 0 }, num(r[43]));
        self.follow(w, &head, r);
    }
    fn trace(&self, reports: &[Report], r: &Row, amount: u64, asked: u64) {
        let [m, j, t] = reports else {
            panic!("missing transaction")
        };
        use Value::{Bool, Nil, U8};
        let ops = |report: &Report| {
            sites(report, ACTVIEW as u8)
                .map(|(f, s)| (f.code[s.pc + 1], reply(s).unwrap().clone()))
                .collect::<Vec<_>>()
        };
        let has = |position: usize| r[7].as_bytes()[position] == b'1';
        assert_eq!(
            ops(m),
            [
                (9, Bool(has(0))),
                (9, Bool(has(1))),
                (10, U8(num(r[8]) as u8)),
                (11, Bool(r[9] == "1"))
            ]
        );
        assert_eq!(
            ops(t),
            [(10, U8(num(r[15]) as u8)), (11, Bool(r[16] == "1"))]
        );
        let mstop = if !has(0) {
            "O"
        } else if !has(1) {
            "N"
        } else if r[9] == "0" {
            "quorum"
        } else if r[1] == "veto" {
            "veto"
        } else {
            "-"
        };
        assert_eq!(mstop, r[11]);
        assert_eq!(reads(m), [(B, U8(1))]);
        assert_eq!(
            puts(m),
            if r[10] == "-" {
                vec![]
            } else {
                vec![(B, U8(2))]
            }
        );
        let vote = sites(m, CALLEXT as u8).next().unwrap().1;
        assert_eq!(reply(vote), Some(&Bool(r[10] == "-")));
        let active = num(r[13]);
        assert_eq!(reads(j), [(B, U8(active as u8)), (Y, Nil)]);
        assert_eq!(puts(j), [(Y, U8(active as u8))]);
        let p = U8((10 * asked + amount) as u8);
        assert_eq!(num(r[14]), 10 * asked + amount);
        let mut writes = vec![(P, p.clone())];
        let (bill, marker) = if amount == 4 { (X, R) } else { (Y, S) };
        let mut expected = vec![
            (B, U8(active as u8)),
            (bill, U8(num(r[17]) as u8)),
            (marker, Nil),
        ];
        if r[22] != "-" {
            assert_eq!(r[22], format!("{}{asked}", marker as char));
            writes.push((marker, U8(asked as u8)));
            expected.insert(if r[5] == "FINAL" { 0 } else { 3 }, (P, p));
        }
        assert_eq!(reads(t), expected);
        assert_eq!(puts(t), writes);
        assert_eq!(ctl(t, 1).filter(|s| s.resumed.is_some()).count(), 1);
        assert_eq!(sites(t, ACTION as u8).count(), 1);
        let booked = if amount == 4 { 1 } else { active };
        let tested = if r[2] == "LIVE" { active } else { booked };
        let quorum = r[4] == "YZ";
        let approval = quorum || (r[2] == "CARRY" && active == 2);
        assert_eq!(
            (booked, tested, u64::from(approval)),
            (num(r[17]), num(r[18]), num(r[19]))
        );
        assert_eq!(
            r[20],
            match (tested == asked, approval) {
                (true, true) => "-",
                (false, true) => "party",
                (true, false) => "quorum",
                _ => "both",
            }
        );
        let veto = if r[5] == "NOW" { "recover" } else { "reject" };
        let route = if tested == asked && approval {
            "pay"
        } else {
            veto
        };
        let ideal = if booked == asked && quorum {
            "pay"
        } else {
            veto
        };
        assert_eq!((r[23], r[24]), (route, ideal));
        let site = if r[5] == "NOW" { "Permit" } else { "Deferred" };
        let changed = if tested != booked {
            format!("{site}.party")
        } else if quorum != approval {
            format!("{site}.quorum")
        } else {
            "-".to_string()
        };
        assert_eq!(changed, r[25]);
        assert_eq!(
            r[26],
            if route == ideal {
                "same"
            } else if route != "pay" {
                "denied"
            } else if asked != booked {
                "divert"
            } else {
                "stale"
            }
        );
        note(format!(
            "M {:?} T {:?} eligible party {tested}, approved {approval}, writes {writes:?}",
            ops(m),
            ops(t)
        ));
    }
    fn follow(&self, w: &World, head: &Snap, r: &Row) {
        let body = bc![
            PNIL,
            CALLEXTVIEW,
            1,
            0,
            0,
            0,
            2,
            POP,
            PNIL,
            CALLEXTVIEW,
            1,
            0,
            0,
            0,
            3,
            POP,
            END
        ];
        let signers = [&self.y, &self.z];
        let views = extra_tx(w, w.v, &signers, 10, vec![maincall(body)]);
        let (_, report) = w.run(head, &[views], &[Bill::subtotal("-", 0)]);
        let values = sites(&report[0], CALLEXTVIEW as u8)
            .map(|(_, s)| reply(s).unwrap().clone())
            .collect::<Vec<_>>();
        let tag = |name: &str| {
            Value::U8(match name {
                "unbooked" => 0,
                "O" => 1,
                "N" => 2,
                "closed" => 3,
                _ => unreachable!(),
            })
        };
        assert_eq!(values, [tag(r[44]), tag(r[45])]);
        if r[45] == "unbooked" {
            let retry = w.tx(99, 11, None, vec![pay(w.v, 2 * HAC)]);
            let (next, report) = w.run(head, &[retry], &[Bill::subtotal("-", -2 * HAC as i64)]);
            assert_eq!(puts(&report[0]), [(Y, Value::U8(num(r[30]) as u8))]);
            assert_eq!(zbal(&next, w.v), 6 * HAC);
        }
        if r[1] == "veto" && r[44] == "O" && r[45] == "O" {
            let tx = self.claim(w, addr(&self.o), 4, true, 12);
            let (next, report) = w.run(head, &[tx], &[Bill::subtotal("-", 0).selected("01")]);
            assert_eq!(puts(&report[0]), [(P, Value::U8(14)), (R, Value::U8(1))]);
            assert_eq!(zbal(&next, w.v), 2 * HAC);
            assert_eq!(zbal(&next, addr(&self.o)), 4 * HAC);
            assert_eq!(zbal(&next, w.o), num(r[39]));
        }
    }
}
#[test]
fn mnd_mandates() {
    let w = World::new("mandate");
    let roles = Roles::new();
    let mut openings = HashMap::new();
    placements(
        "MND",
        table(include_str!("../../../semantics/hvm/mandates.tsv")),
        |r, _| {
            let (start, k) = openings
                .entry((r[2], r[5]))
                .or_insert_with(|| roles.setup(&w, r[2], r[5]));
            roles.run(&w, r, start, *k);
        },
    );
}

#[path = "signed_origin_mnd.rs"]
mod signed_origin_mnd;
