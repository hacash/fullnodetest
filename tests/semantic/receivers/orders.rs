//! Round 11. For each ordered pair and budget, intersect the two observed
//! read ranges. Probe every integer vertex of each strip in (r, g) space.
//! GAS debit, body, credit and rollback all use the normal signed block path.
use super::*;
use std::collections::{BTreeSet, HashMap};

const MAX_R: i64 = 9_000_000_000;
const G: i64 = 100_000_000;
const MAX_Y: i64 = 10_000_000_000;
fn signed_num(s: &str) -> i64 {
    s.parse().unwrap()
}
fn r11(r: &Row, check: impl FnOnce()) {
    verify(&format!("R11.{}", r[0]), "BLOCK", check)
}
impl Order {
    fn signature(&self) -> (&'static str, &'static str) {
        self.trace.as_ref().map_or(("RESERVE", "REJECT"), |r| {
            (r[0], if self.bill.accept() { r[11] } else { "REJECT" })
        })
    }
    fn meter(&self, t: &Report) {
        let (id, effect) = self.signature();
        self.observe(t, id, effect);
    }
    fn close(&self, x: i64) -> i64 {
        if self.bill.accept() {
            x + self.bill.delta - (PRICE * self.bill.gross() + FEE) as i64
        } else {
            x
        }
    }
}

struct ProgramPair {
    left: Order,
    right: Order,
    parent: Snap,
    donor: Account,
    credits: HashMap<u64, Tx>,
    escrow: [i64; 2],
}
struct Outcome {
    first: &'static str,
    second: &'static str,
    y2: i64,
    goals: [&'static str; 2],
    stop: &'static str,
    delivered: &'static str,
}
impl ProgramPair {
    fn new(a: &str, b: &str, m1: u8, m2: u8) -> Self {
        let mut images = vec![];
        let left = Order::build(1, &mut images, a, m1, 0);
        let right = Order::build(2, &mut images, b, m2, 0);
        let donor = account("receivers/books/donor");
        assert_ne!(left.body.id(), right.body.id());
        assert_eq!(left.w.p, right.w.p);
        assert_ne!(left.w.v, right.w.v);
        if let (Program::Spend(x), Program::Spend(y)) = (&left.program, &right.program) {
            assert_ne!(x.x, y.x);
        }
        let parent = left.w.setup(&images, &[]);
        let parent = right.funded(&left.funded(&fund(&parent, addr(&donor), 2 * HAC)));
        Self {
            left,
            right,
            parent,
            donor,
            credits: HashMap::new(),
            escrow: [reserve(m1) as i64, reserve(m2) as i64],
        }
    }
    fn run(&mut self, r: i64, g: i64) -> Outcome {
        assert!((0..=MAX_R).contains(&r) && (0..=G).contains(&g));
        self.left.select(r);
        let x = r + self.escrow[0];
        let y2 = self.left.close(x) + g - self.escrow[1];
        let w = &self.left.w;
        let p = fund(&self.parent, w.p, x as u64);
        let mut txs = vec![self.left.body.clone()];
        let mut bills = vec![self.left.bill];
        let first = self.left.bill.accept();
        if g > 0 {
            let tx = self.credits.entry(g as u64).or_insert_with(|| {
                signed(
                    3,
                    &[&self.donor],
                    &[],
                    zhu(FEE),
                    57,
                    NOW - 22,
                    vec![pay(w.p, g as u64)],
                )
            });
            txs.push(tx.clone());
            if first {
                bills.push(Bill {
                    cost: [0; 4],
                    ..Bill::subtotal("-", g)
                });
            }
        }
        txs.push(self.right.body.clone());
        if first {
            self.right.select(y2);
            bills.push(self.right.bill);
        }
        note(format!(
            "r={r} g={g} x={x} y2={}",
            if first {
                y2.to_string()
            } else {
                "-".to_string()
            }
        ));
        let (head, reports) = w.run(&p, &txs, &bills);
        self.left.meter(&reports[0]);
        if first {
            self.right.meter(reports.last().unwrap());
        }
        let yes = first && self.right.bill.accept();
        let used = if yes && g > 0 { g as u64 + FEE } else { 0 };
        assert_eq!(zbal(&head, addr(&self.donor)), 2 * HAC - used);
        assert_eq!(
            zbal(&head, w.p) as i64,
            if yes {
                self.right.close(y2 + self.escrow[1])
            } else {
                x
            }
        );
        let goals = [
            self.left.retained(&head, yes),
            self.right.retained(&head, yes),
        ];
        let stop = if !first {
            self.left.bill.stop
        } else if y2 < 0 {
            "RESERVE"
        } else {
            self.right.bill.stop
        };
        Outcome {
            first: self.left.signature().0,
            second: if first { self.right.signature().0 } else { "-" },
            y2,
            goals,
            stop,
            delivered: if first { self.right.signature().1 } else { "-" },
        }
    }
}
fn corners(l: i64, h: i64, d: i64, f: i64) -> BTreeSet<(i64, i64)> {
    let mut points = BTreeSet::new();
    let mut add = |r, g| {
        if (l..=h).contains(&r) && (0..=G).contains(&g) && (d..=f).contains(&(r + g)) {
            points.insert((r, g));
        }
    };
    for r in [l, h] {
        for g in [0, G] {
            add(r, g);
        }
        for z in [d, f] {
            add(r, z - r);
        }
    }
    for g in [0, G] {
        for z in [d, f] {
            add(z - g, g);
        }
    }
    points
}
// Number of integer pairs with r+g <= z in the initial rectangle.
fn below(l: i64, h: i64, z: i64) -> u64 {
    let full = (z - G).min(h);
    let left = (full + 1).max(l);
    let right = h.min(z);
    let flat = (full - l + 1).max(0) * (G + 1);
    let slope = (right - left + 1).max(0) * (2 * (z + 1) - left - right) / 2;
    (flat + slope) as u64
}
fn all_cells(r: &Row) {
    let mut fixture = ProgramPair::new(r[1], r[2], num(r[3]) as u8, num(r[4]) as u8);
    let mut counts = [0u64; 5];
    let (mut cells, mut zero, mut vertices) = (0, 0, 0);
    let lhs = fixture.left.ranges.clone();
    let rhs = fixture.right.ranges.clone();
    for a in &lhs {
        let (l, h) = (signed_num(a[2]), MAX_R.min(signed_num(a[3])));
        if l > h {
            continue;
        }
        let bill = Bill::local(a, 6);
        let shift = fixture.escrow[0] - fixture.escrow[1] + bill.delta
            - (PRICE * bill.gross() + FEE) as i64;
        let mut visit = |b: Option<&Row>, d: i64, f: i64, category: usize| {
            let p = corners(l, h, d, f);
            if p.is_empty() {
                return;
            }
            cells += 1;
            zero += u64::from(p.iter().any(|&(_, g)| g == 0));
            vertices += p.len();
            let weight = below(l, h, f) - below(l, h, d - 1);
            assert!(weight > 0);
            let next = b.map_or(if bill.accept() { "RESERVE" } else { "-" }, |row| row[0]);
            note(format!("cell {cells} {} {next} {} corners", a[0], p.len()));
            for (opening, g) in p {
                let observed = fixture.run(opening, g);
                assert_eq!((observed.first, observed.second), (a[0], next));
                if bill.accept() {
                    assert_eq!(observed.y2, opening + g + shift);
                }
                let branch = if !bill.accept() {
                    0
                } else if observed.stop == "RESERVE" {
                    1
                } else if observed.stop != "-" {
                    2
                } else if observed.goals == ["MET", "MET"] {
                    4
                } else {
                    3
                };
                assert_eq!(branch, category);
            }
            counts[category] += weight;
        };
        if !bill.accept() {
            visit(None, l, h + G, 0);
            continue;
        }
        visit(None, l, -1 - shift, 1);
        for b in &rhs {
            let c = if b[4] == "REJECT" {
                2
            } else if a[12] == "MET" && b[12] == "MET" {
                4
            } else {
                3
            };
            visit(
                Some(b),
                signed_num(b[2]) - shift,
                signed_num(b[3]) - shift,
                c,
            );
        }
    }
    assert_eq!([cells, zero], [num(r[5]), num(r[6])]);
    assert_eq!(counts, [9, 10, 11, 12, 13].map(|i| num(r[i])));
    assert_eq!(
        counts.iter().sum::<u64>(),
        (MAX_R as u64 + 1) * (G as u64 + 1)
    );
    note(format!(
        "cells={cells} vertices={vertices} zero_credit={zero} counts={counts:?}"
    ));
}
fn parallel(rows: Vec<Row>, f: fn(&Row)) {
    let lanes = std::env::var("SEMANTIC_LANES")
        .ok()
        .map(|s| s.parse().unwrap())
        .unwrap_or(4usize)
        .max(1);
    std::thread::scope(|scope| {
        for lane in 0..lanes {
            let rows = &rows;
            scope.spawn(move || {
                for r in rows.iter().skip(lane).step_by(lanes) {
                    r11(r, || f(r));
                }
                finish();
            });
        }
    });
}

#[test]
#[ignore = "Expanded Round 11 complete pair grid, use release"]
fn r11_all_pair_cells() {
    let rows = table(include_str!("../../../semantics/review/pairs-11.tsv"));
    assert_eq!(rows.len(), 20736);
    let rows = if let Ok(value) = std::env::var("SEMANTIC_R11_SHARD") {
        let (lane, total) = value.split_once('/').unwrap();
        let (lane, total) = (num(lane) as usize, num(total) as usize);
        assert!(lane < total);
        rows.into_iter().skip(lane).step_by(total).collect()
    } else {
        rows
    };
    parallel(rows, all_cells);
}

struct One {
    order: Order,
    parent: Snap,
    escrow: i64,
}
struct ResultAt {
    trace: &'static str,
    decision: &'static str,
    goal: &'static str,
    charge: i64,
    p: i64,
    m: u64,
}
impl One {
    fn new(name: &str, m: u8) -> Self {
        let mut images = vec![];
        let order = Order::build(1, &mut images, name, m, 0);
        let parent = order.funded(&order.w.setup(&images, &[]));
        Self {
            order,
            parent,
            escrow: reserve(m) as i64,
        }
    }
    fn at(&mut self, x: i64) -> ResultAt {
        self.order.select(x - self.escrow);
        let a = &self.order;
        let w = &a.w;
        let p = fund(&self.parent, w.p, x as u64);
        let (head, logs) = w.run(&p, std::slice::from_ref(&a.body), &[a.bill]);
        a.meter(&logs[0]);
        let yes = a.bill.accept();
        let result = ResultAt {
            trace: a.signature().0,
            decision: a.signature().1,
            goal: a.retained(&head, yes),
            charge: logs[0].used(),
            p: zbal(&head, w.p) as i64,
            m: zbal(&head, w.chain.miner),
        };
        assert_eq!(a.close(x), result.p);
        result
    }
}
fn readings(r: &Row) {
    match r[0].split('-').next().unwrap() {
        "BINDY" => {
            let mut one = One::new(&format!("{}.{}", r[2], r[3]), num(r[5]) as u8);
            let measured = one.at(signed_num(r[6]));
            let trace = one.order.trace.as_ref().unwrap();
            note(format!("primary {} {}", r[1], r[4]));
            assert_eq!(trace[0], r[4]);
            assert_eq!(one.order.y, signed_num(r[7]));
            assert_eq!(trace[4..6], r[8..10]);
            assert_eq!(trace[11..13], r[10..12]);
            assert_eq!(one.order.bill.delta, signed_num(r[12]));
            let kept = one.order.bill.accept();
            let burn = if kept {
                measured.charge * PRICE as i64
            } else {
                0
            };
            let refund = if kept { one.escrow - burn } else { 0 };
            let fee = if kept { FEE as i64 } else { 0 };
            assert_eq!(
                [
                    measured.charge,
                    refund,
                    burn,
                    fee,
                    measured.p,
                    measured.m as i64
                ],
                [13, 14, 15, 16, 17, 18].map(|i| signed_num(r[i]))
            );
        }
        "JUMPX" => {
            let mut one = One::new(&format!("{}.{}", r[1], r[2]), 57);
            let [l, h] = [3, 4].map(|i| one.at(signed_num(r[i]) + reserve(57) as i64));
            assert_eq!(
                (l.trace, h.trace, l.decision, h.decision, l.goal, h.goal),
                (r[5], r[6], r[8], r[9], r[10], r[11])
            );
            assert_eq!(
                [l.charge, h.charge, h.charge - l.charge, l.p, h.p, h.p - l.p],
                [12, 13, 14, 15, 16, 17].map(|i| signed_num(r[i]))
            );
        }
        "LOCKX" => {
            let name = format!("{}.{}", r[1], r[2]);
            let [mut a, mut b] = [3, 4].map(|i| One::new(&name, num(r[i]) as u8));
            for x in endpoints(r, 5) {
                let (l, h) = (a.at(x as i64), b.at(x as i64));
                assert_eq!(
                    (l.trace, h.trace, l.decision, h.decision, l.goal, h.goal),
                    (r[7], r[8], r[9], r[10], r[11], r[12])
                );
                assert_eq!(h.p - l.p, signed_num(r[14]));
            }
        }
        "READX" => {
            let mut one = One::new(&format!("{}.{}", r[1], r[2]), 57);
            let sample = signed_num(r[12]);
            let mut points = BTreeSet::from([sample, 0, MAX_Y]);
            for field in &r[6..9] {
                for range in field.split('|').filter(|s| *s != "-") {
                    let (l, h) = range.split_once("..").unwrap();
                    for n in [
                        signed_num(l) - 1,
                        signed_num(l),
                        signed_num(h),
                        signed_num(h) + 1,
                    ] {
                        if (0..=MAX_Y).contains(&n) {
                            points.insert(n);
                        }
                    }
                }
            }
            assert_eq!(num(r[3]) as usize, one.order.ranges.len());
            for y in points {
                let a = one.at(y + one.escrow);
                if y == sample {
                    assert_eq!(a.trace, r[13]);
                }
                let within = |ranges: &str| {
                    ranges.split('|').filter(|s| *s != "-").any(|band| {
                        let (l, h) = band.split_once("..").unwrap();
                        (signed_num(l)..=signed_num(h)).contains(&y)
                    })
                };
                assert_eq!(one.order.bill.accept(), within(r[6]));
                assert_eq!(a.goal == "MET", within(r[7]));
                assert_eq!(one.order.bill.accept() && a.goal == "MISS", within(r[8]));
            }
        }
        _ => unreachable!(),
    }
}

fn loss(r: &Row) {
    for m in [57, 58, 99] {
        let mut pair = ProgramPair::new(r[1], r[2], m, m);
        note(format!("{} common m={m}", r[3]));
        for g in endpoints(r, 10) {
            let [left, right] = [4, 5].map(|i| pair.run(signed_num(r[i]), g as i64));
            assert_eq!(
                (left.first, right.first, left.second, right.second),
                (r[6], r[7], r[14], r[15])
            );
            assert_eq!((left.delivered, right.stop), (r[16], r[17]));
            assert_eq!(left.stop, "-");
            let offset = g as i64 - signed_num(r[10]);
            assert_eq!(
                (left.y2, right.y2),
                (signed_num(r[12]) + offset, signed_num(r[13]) + offset)
            );
            assert_eq!(right.y2 - left.y2, signed_num(r[9]));
            assert_eq!(1 + left.y2 - right.y2, signed_num(r[8]));
        }
    }
}
fn funding(r: &Row) {
    if matches!(r[3], "NO_FIRST" | "NO_SECOND") {
        let mut impossible = One::new(if r[3] == "NO_FIRST" { r[1] } else { r[2] }, 57);
        for range in impossible.order.ranges.clone() {
            for y in endpoints(&range, 2) {
                let measured = impossible.at(y as i64 + impossible.escrow);
                assert_eq!(measured.trace, range[0]);
                assert_eq!(measured.goal, "MISS");
            }
        }
        return;
    }
    let [m1, m2] = [7, 8].map(|i| num(r[i]) as u8);
    let mut pair = ProgramPair::new(r[1], r[2], m1, m2);
    let g = match r[3] {
        "SHORT" => G,
        "EXCESS" => 0,
        _ => signed_num(r[5]),
    };
    note(format!("{} {} m={m1}/{m2}", r[3], r[14]));
    let opening = signed_num(r[10]);
    assert_eq!(opening + pair.escrow[0], signed_num(r[9]));
    let witness = pair.run(opening, g);
    assert_eq!(
        (witness.first, witness.second, witness.y2),
        (r[11], r[13], signed_num(r[12]))
    );
    if matches!(r[3], "SHORT" | "EXCESS") {
        assert_ne!(witness.goals, ["MET", "MET"]);
        let gap = pair
            .right
            .ranges
            .iter()
            .filter(|b| b[12] == "MET")
            .flat_map(|b| [signed_num(b[2]) - witness.y2, signed_num(b[3]) - witness.y2])
            .min_by_key(|n| n.abs())
            .unwrap();
        assert_eq!(gap, signed_num(r[6]));
        return;
    }
    assert_eq!(witness.goals, ["MET", "MET"]);
    let (a, b) = (&pair.left.ranges, &pair.right.ranges);
    // Reconstruct each credit boundary independently of min_g. Use the
    // lexicographically smallest gas bytes, then the least feasible opening.
    let choose = |credit: i64| {
        let mut best = None;
        for a in a.iter().filter(|a| a[12] == "MET") {
            let bill = Bill::local(a, 6);
            for b in b.iter().filter(|b| b[12] == "MET") {
                for m in [57, 58, 99] {
                    for n in [57, 58, 99] {
                        let d = reserve(m) as i64 - reserve(n) as i64 + bill.delta
                            - (PRICE * bill.gross() + FEE) as i64;
                        let low = signed_num(a[2]).max(signed_num(b[2]) - credit - d);
                        let high = signed_num(a[3])
                            .min(MAX_R)
                            .min(signed_num(b[3]) - credit - d);
                        if low <= high {
                            let proposed = (m, n, low);
                            best = Some(best.map_or(proposed, |previous| proposed.min(previous)));
                        }
                    }
                }
            }
        }
        best
    };
    assert_eq!(choose(g), Some((m1, m2, opening)));
    for range in r[4].split('|') {
        let (l, h) = range.split_once("..").unwrap();
        let (l, h) = (signed_num(l), signed_num(h));
        for outside in [l - 1, h + 1] {
            if (0..=G).contains(&outside) {
                assert_eq!(choose(outside), None);
            }
        }
        for credit in BTreeSet::from([l, h]) {
            if credit == g {
                continue;
            }
            let (m, n, y) = choose(credit).unwrap();
            let other = ProgramPair::new(r[1], r[2], m, n).run(y, credit);
            assert_eq!(other.goals, ["MET", "MET"]);
        }
    }
}

#[test]
#[ignore = "Expanded Round 11 standalone balances, use release"]
fn r11_individual_boundaries() {
    let rows = [
        include_str!("../../../semantics/review/examples-11.tsv"),
        include_str!("../../../semantics/review/profiles-11.tsv"),
        include_str!("../../../semantics/review/reserves-11.tsv"),
        include_str!("../../../semantics/review/turns-11.tsv"),
    ]
    .into_iter()
    .flat_map(table)
    .filter(|r| !matches!(r[1], "RDR") && !matches!(r[2], "RDR"))
    .collect::<Vec<_>>();
    assert_eq!(rows.len(), 1881);
    parallel(rows, readings);
}
#[test]
#[ignore = "Expanded Round 11 credit endpoints, use release"]
fn r11_funding_endpoints() {
    parallel(
        table(include_str!("../../../semantics/review/funding-11.tsv")),
        funding,
    );
}
#[test]
#[ignore = "Expanded Round 11 loss endpoints, use release"]
fn r11_loss_endpoints() {
    parallel(
        table(include_str!("../../../semantics/review/loss-11.tsv")),
        loss,
    );
}
