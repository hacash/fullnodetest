//! HFL. Cash gates, block boundaries and prior earnings are independent.
use super::*;
use vmwire::rt::Bytecode::*;
const DRAW: u64 = 3_000_000;
const WAGE: u64 = 4_000_000;
const MAX: u64 = 10_000_000_000;

pub(super) fn start(w: &World, check: bool) -> Snap {
    let mut permit = bc![P1, SGET, P1, P0, SPUT];
    permit.extend(if check {
        bc![P1, NEQ, RET]
    } else {
        bc![POP, PFALSE, RET]
    });
    let img = image(vec![
        (50, bc![P1, P1, SPUT, END]),
        (55, permit),
        (65, bc![PNIL, NTCTL, 1, POP, END]),
    ]);
    assert_eq!(img.size(), 63);
    let head = w.setup(
        &[img],
        &[
            w.setup_tx(0, vec![pay(w.v, 2 * DRAW)]),
            w.setup_tx(1, vec![income(w.v, DRAW)]),
        ],
    );
    assert_eq!(zbal(&head, w.v), DRAW);
    w.status(&head, &[(1, Value::U8(0))]);
    fund(&head, addr(&w.i), WAGE)
}

pub(super) fn candidate(w: &World, letter: u8, profile: &str, m: u8) -> Tx {
    let actions = match letter {
        b'A' => vec![income(addr(&w.i), WAGE)],
        b'B' => {
            let n: u16 = if profile.ends_with("FULL") { 6059 } else { 0 };
            let [a, b] = n.to_be_bytes();
            vec![
                maincall(bc![BURN, a, b, NOP, NOP, NOP, END]),
                pay(w.v, DRAW),
            ]
        }
        b'C' => {
            let mut legs = vec![income(w.v, DRAW), pay(w.o, DRAW + 1)];
            if profile.contains("SEND") {
                legs.reverse();
            }
            legs
        }
        _ => unreachable!(),
    };
    w.tx(
        m,
        (letter - b'A') as u64,
        (letter == b'A').then_some(&w.i),
        actions,
    )
}

pub(super) fn check(w: &World, head: &Snap, status: &str) {
    for (a, key) in [(addr(&w.i), "E"), (w.v, ".V"), (w.o, ".U")] {
        assert_eq!(zbal(head, a), at(status, key), "{key} {status}");
    }
    w.status(head, &[(1, Value::U8(at(status, ".K") as u8))]);
}

pub(super) fn schedule(
    w: &World,
    base: &Snap,
    steps: &[Row],
    cash: &Row,
    x: u64,
    primary: Option<&Row>,
) -> Snap {
    note(format!("{} [{}] x={x}", cash[0], cash[6]));
    let (profile, order, cuts) = (cash[2], cash[3], cash[4].as_bytes());
    let gas: Vec<_> = cash[5].split('-').map(|n| num(n) as u8).collect();
    let rows = cash[6]
        .split(',')
        .map(|key| {
            let row = &steps[(at(key, "FLOWX-") - 1) as usize];
            assert_eq!(row[0], key);
            assert_eq!(row[1..4], cash[2..5]);
            row
        })
        .collect::<Vec<_>>();
    let gate = cash[10]
        .split('|')
        .find_map(|g| {
            let (range, result) = g.split_once('=').unwrap();
            let (lo, hi) = range.split_once("..").unwrap();
            (num(lo)..=num(hi)).contains(&x).then_some(result)
        })
        .unwrap();
    let (last, n) = gate.split_once('/').unwrap();
    let n = num(n) as usize;
    let end = (last.as_bytes()[0] - b'0') as usize;
    let category = last.split_once('.').unwrap().1;
    let accepted = category == "PASS";
    assert_eq!(last.as_bytes()[1], order.as_bytes()[end - 1]);
    let mut head = fund(base, w.p, x);
    let txs: Vec<_> = order
        .bytes()
        .map(|b| candidate(w, b, profile, gas[(b - b'A') as usize]))
        .collect();
    let mut attempt = Vec::new();
    let mut start = 0;
    let mut spent = 0;
    let mut published = 0;
    let mut blocks = 0;
    for (i, r) in rows.iter().enumerate().take(end) {
        let mut bill = Bill {
            cost: vector(r, 11),
            delta: r[16].parse().unwrap(),
            stop: r[10],
            bitmap: "-",
        };
        if i + 1 == end {
            match category {
                "PASS" | "BODY" => (),
                "RESERVE" => {
                    bill.cost = [0; 4];
                    bill.stop = "reserve";
                }
                "FUND" => {
                    bill.stop = "FUND";
                    match r[6] {
                        "B" => {
                            bill.cost = [53, if profile.ends_with("FULL") { 6059 } else { 0 }, 0, 0]
                        }
                        "C" if profile.contains("SEND") => bill.cost = [0; 4],
                        "C" => (),
                        _ => unreachable!(),
                    }
                }
                "FEE" => bill.stop = "FEE",
                _ => unreachable!(),
            }
        }
        attempt.push(bill);
        if i + 1 < end && cuts[i] == b'J' {
            continue;
        }
        let limit = (i..2).find(|&j| cuts[j] == b'C').map_or(3, |j| j + 1);
        let (now, reports) = w.run(&head, &txs[start..limit], &attempt);
        for (report, r) in reports.iter().zip(&rows[start..=i]) {
            assert_eq!(num(r[5]), head.bind().height + 1);
            match r[6] {
                "C" if report.cost[0] > 0 => {
                    let (_, hit) = sites(report, SGET as u8).next().unwrap();
                    assert_eq!(reply(hit), Some(&Value::U8(at(r[7], ".K") as u8)));
                    assert_eq!(puts(report), vec![(1, Value::U8(0))]);
                }
                "B" if report.cost[0] > 53 => assert_eq!(puts(report), vec![(1, Value::U8(1))]),
                _ => assert!(puts(report).is_empty()),
            }
        }
        if bill.accept() {
            spent += attempt.iter().map(|b| b.gross() * PRICE).sum::<u64>();
            published = i + 1;
            blocks += 1;
            check(w, &now, r[8]);
        }
        head = now;
        if i + 1 == end
            && let Some(c) = primary
        {
            assert_eq!(c[8] == "ACCEPT", accepted);
            assert!(c[15].starts_with(r[0]));
            assert_eq!(at(c[12], "attempted U="), bill.gross());
            assert_eq!(at(c[12], "Published gas "), spent);
            assert_eq!(at(c[12], "fees "), published as u64 * FEE);
            w.check_primary(&head, c);
            assert_eq!(head.bind().height, at(c[10], "Head "));
        }
        attempt.clear();
        start = i + 1;
    }
    assert_eq!(n, published);
    let tip = if n == 0 { rows[0][7] } else { rows[n - 1][8] };
    check(w, &head, tip);
    let prefix = &order[..n];
    let early = prefix.find('C').is_some_and(|i| !prefix[..i].contains('B'));
    assert_eq!(early, tip.ends_with(".X1"));
    if x == MAX {
        assert_eq!(accepted, cash[13] == "ACCEPT");
        assert_eq!(tip, cash[17]);
        assert_eq!(
            zbal(&head, w.p) as i64 - MAX as i64,
            cash[18].parse::<i64>().unwrap()
        );
        assert_eq!(blocks, num(cash[21]));
        assert_eq!(spent, num(cash[20]));
    }
    if let Some(c) = primary {
        assert!(c[10].contains(tip));
        assert_eq!(at(c[13], "at "), head.bind().height + 1);
        assert_eq!(at(c[13], "V[01]="), at(tip, ".K"));
        assert_eq!(at(c[13], "U="), zbal(&head, w.o));
        // Independent, already funded setup signer probes the remaining right.
        let probe = w.setup_tx(10, vec![income(w.v, DRAW)]);
        let result = w.chain.block(&head, &[probe]);
        if zbal(&head, w.v) < DRAW {
            assert!(result.err().unwrap().contains("insufficient"));
        } else if profile.starts_with("CHECK") && at(tip, ".K") == 0 {
            assert!(result.err().unwrap().contains("PermitHAC"));
        } else {
            let fresh = result.unwrap();
            assert_eq!(zbal(&fresh, w.v), zbal(&head, w.v) - DRAW);
            w.status(&fresh, &[(1, Value::U8(0))]);
        }
    }
    head
}
#[test]
fn hfl_cash_and_cuts() {
    let w = World::new("float");
    let bases = [start(&w, false), start(&w, true)];
    let steps = table(include_str!("../../../semantics/hvm/float-sequence.tsv"));
    let cash: Vec<_> = table(include_str!("../../../semantics/review/cash-10.tsv"))
        .into_iter()
        .filter(|r| r[1] == "HFL")
        .collect();
    let cases = cases("HFL");
    let full = std::env::var_os("SEMANTIC_FULL_HFL").is_some();
    for (i, c) in cases.iter().enumerate() {
        verify(c[0], "BLOCK", || {
            let key = c[15].split(", ").nth(1).unwrap();
            let primary = cash.iter().find(|r| r[0] == key).unwrap();
            let run = |r: &Row, x, case| {
                schedule(
                    &w,
                    &bases[r[2].starts_with("CHECK") as usize],
                    &steps,
                    r,
                    x,
                    case,
                );
            };
            run(primary, at(c[6], "P="), Some(c));
            for r in cash
                .iter()
                .filter(|r| full || r[5] == "57-57-57")
                .skip(i)
                .step_by(cases.len())
            {
                if full {
                    let mut probes = std::collections::BTreeSet::new();
                    for range in r[10].split('|') {
                        let (lo, hi) = range.split_once('=').unwrap().0.split_once("..").unwrap();
                        probes.extend([num(lo), num(hi)]);
                    }
                    for x in probes {
                        run(r, x, None)
                    }
                } else {
                    run(r, MAX, None)
                }
            }
        });
    }
    finish();
}
