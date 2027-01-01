//! Round 11 worked settlements. Contracts and scripts are rebound for the
//! second order. Both orders share P and the miner. G is separately signed.
use super::*;
use scripts::Script;
use vmwire::rt::Bytecode::*;

const LEVELS: [[u64; 3]; 2] = [
    [10_000, 250_000, 3_500_000],
    [100_000, 4_000_000, 56_000_000],
];
fn tariffs(w: &World, library: ContractAddress) -> [ContractSto; 2] {
    let method = |n, code| {
        let mut f = user(n, vec![ValueTy::U8], Some(ValueTy::U8), code);
        if (5..9).contains(&n) {
            f.fncnf = [0].into();
        }
        f
    };
    let lib = functions(
        image(vec![]),
        vec![
            method(5, bc![CALLTHIS, 0, 0, 0, 7, RET]),
            method(6, bc![CALLTHIS, 0, 0, 0, 8, RET]),
            method(7, bc![P3, RET]),
            method(8, bc![P3, RET]),
        ],
    );
    let mut body = vec![];
    for n in 1..=4 {
        let mut b = bc![
            P2,
            SGET,
            P0,
            LE,
            AST,
            P2,
            P1,
            SGET,
            P1,
            CALL,
            5,
            0,
            0,
            0,
            0,
            5 + (n - 1) / 2,
            POP
        ];
        if n % 2 == 1 {
            b.extend(bc![POP, P1, SGET]);
        }
        b.extend(bc![
            DUP, P0, LE, BRS, 4, SPUT, P2, SGET, RET, POP, POP, P0, RET
        ]);
        body.push(method(n, b));
    }
    for (i, levels) in LEVELS.into_iter().enumerate() {
        let mut b = bc![P1];
        for (n, skip) in levels.into_iter().zip([92, 48, 4]) {
            b.extend(q(w.p));
            b.extend(u64_literal(n));
            b.extend(bc![LT, BRS, skip]);
        }
        for quantity in [P3, P2, P1, P0] {
            b.extend(bc![quantity, SPUT, P0, RET]);
        }
        assert_eq!(b.len(), 137);
        body.push(method(7 + i as u8, b));
    }
    body.push(method(9, bc![P1, SGET, PU8, 10, MUL, P2, SGET, ADD, RET]));
    let mut a = functions(image(vec![(0, bc![P1, P1, SPUT, P2, P0, SPUT, END])]), body);
    a.library = ContractAddrListW1::from(vec![library]).unwrap();
    assert_eq!((lib.size(), a.size()), (93, 560));
    [lib, a]
}

enum Program {
    Ticket,
    Booking,
    Spend(Script),
    Dispatch {
        library: ContractAddress,
        order: [&'static str; 2],
    },
}
struct Order {
    w: World,
    program: Program,
    body: Tx,
    y: i64,
    ranges: Vec<Row>,
    trace: Option<Row>,
    bill: Bill,
}
impl Order {
    fn build(index: u32, images: &mut Vec<ContractSto>, profile: &str, m: u8, y: i64) -> Self {
        let mut w = World::bind(&format!("booky-{index}"));
        w.sponsor = account("receivers/books/P");
        w.p = addr(&w.sponsor);
        let (topic, name) = profile.split_once('.').unwrap();
        let n = images.len() as u32 + 1;
        w.contract = w.c(n + u32::from(topic == "RDR"));
        w.v = w.contract.to_addr();
        let (program, body, source) = match topic {
            "TIL" => {
                let (tx, d, y, _) = tickets::til_program(&w, name, m);
                images.push(image(vec![(50, d), (65, y)]));
                (
                    Program::Ticket,
                    tx,
                    include_str!("../../../semantics/hvm/message-reads.tsv"),
                )
            }
            "PIV" => {
                let s = Script::new(&w, name, false);
                let tx = s.piv_tx(&w, name, m);
                images.push(image(vec![(50, s.d.clone()), (65, s.y.clone())]));
                (
                    Program::Spend(s),
                    tx,
                    include_str!("../../../semantics/hvm/script-reads.tsv"),
                )
            }
            "LIV" => {
                let (tx, d, y) = live::program(&w, name, m);
                images.push(image(vec![(50, d), (65, y)]));
                (
                    Program::Booking,
                    tx,
                    include_str!("../../../semantics/hvm/live-reads.tsv"),
                )
            }
            "RDR" => {
                let library = w.c(n);
                images.extend(tariffs(&w, library));
                let order = match name {
                    "CACHED" => ["aKF", "bRE"],
                    "DIRECT" => ["aRE", "bRE"],
                    "FLEX" => ["aRE", "bRF"],
                    "HIDDEN" => ["aKE", "bRE"],
                    "OPEN" => ["aRF", "bRE"],
                    "REVERSE" => ["bRE", "aRE"],
                    "RIGID" => ["aRE", "bKE"],
                    "STALE" => ["aRE", "bKF"],
                    "STOP1" => ["aRX", "bRE"],
                    "STOP2" => ["aRE", "bRX"],
                    "SWAP" => ["bRE", "aRX"],
                    _ => unreachable!(),
                };
                let actions = order
                    .map(|code| {
                        let i =
                            1 + 2 * u8::from(code.starts_with('b')) + u8::from(code.contains('K'));
                        let mut b = bc![P1, CALLEXT, 1, 0, 0, 0, i];
                        b.extend(match &code[2..] {
                            "E" => bc![P2, NEQ, RET],
                            "F" => bc![P0, LE, RET],
                            _ => bc![DUP, P2, GT, BRS, 3, P2, NEQ, RET, POP, P1, RET],
                        });
                        maincall(b)
                    })
                    .to_vec();
                let tx = signed(
                    3,
                    &[&w.sponsor],
                    &[w.p, w.v],
                    zhu(FEE),
                    m,
                    NOW - 30 + index as u64,
                    vec![one(actions)],
                );
                assert_eq!(
                    tx.bytes().len(),
                    196 + 8 * usize::from(order.iter().any(|s| s.ends_with('X')))
                );
                (
                    Program::Dispatch { library, order },
                    tx,
                    include_str!("../../../semantics/hvm/resume-reads.tsv"),
                )
            }
            _ => unreachable!(),
        };
        let ranges = table(source)
            .into_iter()
            .filter(|r| r[1] == name)
            .collect::<Vec<_>>();
        assert!(!ranges.is_empty());
        let mut order = Self {
            w,
            program,
            body,
            y,
            ranges,
            trace: None,
            bill: Bill::subtotal("-", 0),
        };
        order.select(y);
        order
    }
    fn select(&mut self, y: i64) {
        self.y = y;
        let mut matched = self
            .ranges
            .iter()
            .filter(|r| (num(r[2]) as i64..=num(r[3]) as i64).contains(&y));
        self.trace = matched.next().cloned();
        assert!(matched.next().is_none());
        self.bill = if let Some(r) = &self.trace {
            Bill::local(r, 6).selected(match &self.program {
                Program::Booking => match r[19] {
                    "M" => "01",
                    "F" => "02",
                    _ => "-",
                },
                Program::Dispatch { .. } => r[18],
                _ => r[17],
            })
        } else {
            assert!(y < 0);
            Bill {
                cost: [0; 4],
                ..Bill::subtotal("reserve", 0)
            }
        };
    }
    fn funded(&self, head: &Snap) -> Snap {
        match &self.program {
            Program::Ticket => fund(head, addr(&self.w.i), 5 * HAC),
            Program::Spend(s) => fund(head, s.x, 20_000),
            _ => head.clone(),
        }
    }
    fn observe(&self, t: &Report, id: &str, effect: &str) {
        let Some(r) = &self.trace else {
            assert_eq!((id, effect), ("RESERVE", "REJECT"));
            assert!(t.frames.is_empty());
            assert_eq!(t.used(), 0);
            return;
        };
        assert_eq!(r[0], id);
        assert_eq!(effect, if self.bill.accept() { r[11] } else { "REJECT" });
        let y = self.y as u64;
        let w = &self.w;
        note(format!(
            "{id} y={y} reads {:?} writes {:?}",
            balances(t, w.p),
            puts(t)
        ));
        match &self.program {
            Program::Ticket => tickets::ticket_trace(w, t, y, r[13], false),
            Program::Booking => {
                live::trace(w, r, t, y);
            }
            Program::Spend(s) => s.trace(w, t, r, y, false),
            Program::Dispatch { order, .. } => {
                let mut reads = 0;
                let mut writes = vec![];
                assert_eq!(t.frames.len(), 4 * r[16].split('/').count());
                for ((vote, &code), group) in
                    r[16].split('/').zip(order).zip(t.frames.chunks_exact(4))
                {
                    let qty = LEVELS[usize::from(code.starts_with('b'))]
                        .iter()
                        .filter(|&&n| y >= n)
                        .count() as u8;
                    reads += usize::from(qty.min(2)) + 1;
                    writes.push((1, Value::U8(qty)));
                    let refresh = code.contains('R');
                    let dispatch = if refresh { qty } else { 1 };
                    if dispatch > 0 {
                        writes.push((2, Value::U8(dispatch)));
                    }
                    let resumed: Vec<_> = group[1]
                        .sites
                        .iter()
                        .filter(|s| group[1].code[s.pc] == SGET as u8)
                        .map(reply)
                        .collect();
                    assert_eq!(&resumed[..2], &[Some(&Value::U8(0)), Some(&Value::U8(1))]);
                    if refresh {
                        assert_eq!(resumed[2], Some(&Value::U8(qty)));
                    }
                    assert_eq!(group[1].returned, Some(Value::U8(dispatch)));
                    let expected = match &code[2..] {
                        "X" if dispatch > 2 => Value::U8(1),
                        "F" => Value::Bool(dispatch == 0),
                        _ => Value::Bool(dispatch != 2),
                    };
                    assert_eq!(
                        &expected,
                        &match vote {
                            "T" => Value::Bool(true),
                            "F" => Value::Bool(false),
                            "U1" => Value::U8(1),
                            _ => unreachable!(),
                        }
                    );
                    assert_eq!(group[0].returned, Some(expected));
                }
                assert_eq!(balances(t, w.p), vec![y; reads]);
                assert_eq!(puts(t), writes);
            }
        }
    }
    fn retained(&self, head: &Snap, yes: bool) -> &'static str {
        let w = &self.w;
        let r = if yes {
            Some(self.trace.as_ref().unwrap())
        } else {
            None
        };
        let met = match &self.program {
            Program::Ticket => {
                let n = r.map_or(0, |t| at(t[11], "paid"));
                assert_eq!(zbal(head, addr(&w.i)), (5 - n) * HAC);
                assert_eq!(zbal(head, w.v), n * HAC);
                if yes {
                    w.status(head, &[(1, tickets::price(n as u8)), (2, Value::U8(1))]);
                } else {
                    w.status(head, &[]);
                }
                n == 2
            }
            Program::Booking => {
                let n = r.map_or(0, |t| at(t[14], "A"));
                assert_eq!(zbal(head, w.v), n);
                assert_eq!(zbal(head, w.o), if yes { 12 } else { 0 });
                if yes {
                    let available = self.y as u64 - 12 - n;
                    w.status(head, &[(1, Value::U64(available))]);
                    let target = if self.y >= 132 {
                        60
                    } else if self.y >= 80 {
                        8
                    } else {
                        0
                    };
                    n == target && available >= 60
                } else {
                    w.status(head, &[]);
                    false
                }
            }
            Program::Spend(s) => {
                s.check(w, head, r.map_or("X20000.V0.r-.d-", |t| t[14]));
                self.bill.delta == 2000 && zbal(head, w.v) == 8000 && zbal(head, s.x) == 10000
            }
            Program::Dispatch { library, .. } => {
                let (q, d) = r.map_or((1, 0), |t| (at(t[14], ".Q") as u8, at(t[14], ".D") as u8));
                state_is(head, *library, &[]);
                assert_eq!(zbal(head, library.to_addr()), 0);
                assert_eq!(zbal(head, w.v), 0);
                w.status(head, &[(1, Value::U8(q)), (2, Value::U8(d))]);
                d == 2
            }
        };
        let result = if met { "MET" } else { "MISS" };
        assert_eq!(result, r.map_or("MISS", |t| t[12]));
        result
    }
}

fn settle(row: &Row) {
    let [m1, m2] = [5, 6].map(|i| num(row[i]) as u8);
    let (x, g) = (num(row[7]), num(row[8]));
    let mut images = vec![];
    let y1 = x as i64 - reserve(m1) as i64;
    let a = Order::build(1, &mut images, row[3], m1, y1);
    assert!(a.bill.accept());
    let after = x as i64 + a.bill.delta - (PRICE * a.bill.gross() + FEE) as i64;
    let y2 = after + g as i64 - reserve(m2) as i64;
    assert_eq!(y1.to_string(), row[10]);
    assert_eq!(after.to_string(), row[13]);
    assert_eq!(y2.to_string(), row[14]);
    let b = Order::build(2, &mut images, row[4], m2, y2);
    let w = &a.w;
    assert_eq!(w.p, b.w.p);
    assert_ne!(w.v, b.w.v);
    assert_ne!(a.body.id(), b.body.id());
    assert_eq!(row[17], if y2 < 0 { "RESERVE" } else { b.bill.stop });
    let donor = account("receivers/books/donor");
    let parent = w.setup(&images, &[]);
    let parent = fund(&fund(&parent, w.p, x), addr(&donor), 2 * HAC);
    let parent = b.funded(&a.funded(&parent));
    let mut txs = vec![a.body.clone()];
    let mut bills = vec![a.bill];
    if g > 0 {
        txs.push(signed(
            3,
            &[&donor],
            &[],
            zhu(FEE),
            57,
            NOW - 22,
            vec![pay(w.p, g)],
        ));
        bills.push(Bill {
            cost: [0; 4],
            ..Bill::subtotal("-", g as i64)
        });
    }
    txs.push(b.body.clone());
    bills.push(b.bill);
    let cut = match row[9] {
        "JOIN" => txs.len(),
        "AFTER_1" => 1,
        "AFTER_G" => {
            assert!(g > 0);
            2
        }
        _ => unreachable!(),
    };
    note(format!(
        "{} {} {} x={x} g={g} {} / {}",
        row[1], row[2], row[9], row[3], row[4]
    ));
    let (mut head, mut reports) = w.run(&parent, &txs[..cut], &bills[..cut]);
    if cut < txs.len() {
        let (after, rest) = w.run(&head, &txs[cut..], &bills[cut..]);
        reports.extend(rest);
        head = after;
    }
    a.observe(&reports[0], row[11], row[12]);
    b.observe(reports.last().unwrap(), row[15], row[16]);
    let kept = |tx: &Tx| {
        CoreStateRead::wrap(&reader(&head))
            .tx_exist(&tx.id())
            .unwrap()
            .is_some()
    };
    let mut published = String::new();
    for (&c, tx) in (if g > 0 { "1G2" } else { "12" })
        .as_bytes()
        .iter()
        .zip(&txs)
    {
        if kept(tx) {
            published.push(c as char);
        }
    }
    let close = zbal(&head, w.p);
    let donor_close = zbal(&head, addr(&donor));
    let miner_close = zbal(&head, w.chain.miner);
    let gas = reports
        .iter()
        .zip(&txs)
        .filter(|(_, tx)| kept(tx))
        .map(|(report, _)| report.used() as u64 * PRICE)
        .sum::<u64>();
    let fees = published.len() as u64 * FEE;
    let goals = format!(
        "{}/{}",
        a.retained(&head, kept(&a.body)),
        b.retained(&head, kept(&b.body))
    );
    note(format!(
        "retained {published} donor={donor_close} gas={gas} fees={fees} {goals}"
    ));
    assert_eq!(published, row[18].trim_matches('-'));
    assert_eq!(
        [
            head.bind().height,
            close,
            donor_close,
            miner_close,
            gas,
            fees
        ],
        [19, 20, 21, 22, 23, 24].map(|i| num(row[i]))
    );
    assert_eq!(goals, row[25]);
    let deltas = [&a, &b]
        .iter()
        .filter(|order| kept(&order.body))
        .map(|order| order.bill.delta)
        .sum::<i64>();
    assert_eq!(
        (close + donor_close + miner_close + gas) as i64,
        (x + 2 * HAC + REWARD * (head.bind().height + 1 - H)) as i64 + deltas
    );
    for n in 1..=images.len() {
        for k in [state::KEY_CONTRACT, state::KEY_CONTRACT_EDITION] {
            let key = state::state_key(k, &w.c(n as u32));
            assert_eq!(head.get(&key).unwrap(), parent.get(&key).unwrap());
        }
    }
}

#[test]
fn booky_cross_profile_settlements() {
    let rows = table(include_str!("../../../semantics/review/settlements-11.tsv"));
    assert_eq!(rows.len(), 63);
    for row in &rows {
        verify(row[0], "BLOCK", || settle(row));
    }
    finish();
}

#[path = "orders.rs"]
mod orders;
