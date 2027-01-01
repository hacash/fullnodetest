//! Round 10. The same signed cash matrix checks every local interval and the
//! declared affordability boxes, changed cuts and primary witness amounts.
use super::*;
use grants::Grant;
use std::collections::{BTreeSet, HashMap};

type Key = (&'static str, &'static str, &'static str, &'static str);
fn select_rows(source: &'static str) -> Vec<Row> {
    table(source)
        .into_iter()
        .filter(|r| matches!(r[1], "HFL" | "SGX"))
        .collect()
}
fn prices(code: &str) -> [u8; 3] {
    code.split('-')
        .map(|s| num(s) as u8)
        .collect::<Vec<_>>()
        .try_into()
        .unwrap()
}
fn bounds(r: &str) -> (u64, u64, &str) {
    let (band, description) = r.split_once('=').unwrap();
    let (lo, hi) = band.split_once("..").unwrap();
    (num(lo), num(hi), description)
}
struct Projection {
    steps: Vec<Row>,
    boxes: HashMap<Key, Row>,
    examples: HashMap<(&'static str, u64), Row>,
    links: HashMap<&'static str, Vec<(&'static str, Option<u64>)>>,
}
impl Projection {
    fn new() -> Self {
        let steps = table(include_str!("../../../semantics/hvm/grant-sequence.tsv"));
        let mut links: HashMap<_, Vec<_>> = HashMap::new();
        let plans = select_rows(include_str!("../../../semantics/review/plans-10.tsv"));
        assert_eq!(plans.len(), 378);
        for r in plans {
            for (floor, id) in [(8, 9), (10, 11), (12, 13)] {
                if r[id] != "-" {
                    links
                        .entry(r[id])
                        .or_default()
                        .push((r[0], Some(num(r[floor]))));
                }
            }
        }
        let cuts = select_rows(include_str!("../../../semantics/review/cuts-10.tsv"));
        assert_eq!(cuts.len(), 336);
        for r in cuts {
            for i in [15, 16] {
                links.entry(r[i]).or_default().push((r[0], None));
            }
            if r[20] != "-" {
                for i in [21, 22] {
                    links
                        .entry(r[i])
                        .or_default()
                        .push((r[0], Some(num(r[20]))));
                }
            }
        }
        let twins = select_rows(include_str!("../../../semantics/review/twins-10.tsv"));
        assert_eq!(twins.len(), 1);
        for r in twins {
            for i in [3, 4] {
                links.entry(r[i]).or_default().push((r[0], None));
            }
        }
        let boxes = select_rows(include_str!("../../../semantics/review/boxes-10.tsv"))
            .into_iter()
            .map(|r| ((r[1], r[2], r[3], r[4]), r))
            .collect::<HashMap<_, _>>();
        assert_eq!(boxes.len(), 336);
        let examples = table(include_str!("../../../semantics/review/examples-10.tsv"))
            .into_iter()
            .filter(|r| matches!(r[2], "HFL" | "SGX"))
            .map(|r| {
                let x = num(r[7]);
                links.entry(r[8]).or_default().push((r[0], Some(x)));
                ((r[8], x), r)
            })
            .collect::<HashMap<_, _>>();
        assert_eq!(examples.len(), 163);
        Self {
            steps,
            links,
            examples,
            boxes,
        }
    }
    fn grant<'a>(
        &self,
        w: &World,
        grant: &Grant<'a>,
        r: &Row,
        x: u64,
        attempt: usize,
        why: &str,
    ) -> Snap {
        let gas = prices(r[5]);
        let txs = r[3]
            .bytes()
            .enumerate()
            .map(|(i, op)| grant.tx_with(op, i as u64, gas[(op - b'A') as usize]))
            .collect::<Vec<_>>();
        let rows = r[6]
            .split(',')
            .map(|k| &self.steps[at(k, "GRANTX-") as usize - 1])
            .collect::<Vec<_>>();
        let mut head = fund(&grant.parent, w.p, x);
        grant.check(&head, rows[0][7]);
        let cuts = r[4].as_bytes();
        let mut start = 0;
        while start < attempt {
            let end = (start..2).find(|&j| cuts[j] == b'C').map_or(3, |j| j + 1);
            let reached = attempt.min(end);
            let mut bills = rows[start..reached]
                .iter()
                .map(|row| grants::bill(row))
                .collect::<Vec<_>>();
            if reached == attempt {
                match why {
                    "RESERVE" => {
                        *bills.last_mut().unwrap() = Bill {
                            cost: [0; 4],
                            ..Bill::subtotal("reserve", 0)
                        }
                    }
                    "PASS" => assert!(bills.last().unwrap().accept()),
                    "BODY" => assert!(!bills.last().unwrap().accept()),
                    _ => unreachable!(),
                }
            }
            let (after, reports) = w.run(&head, &txs[start..end], &bills);
            for (i, report) in reports.iter().enumerate() {
                let step = rows[start + i];
                assert_eq!(step[1..4], r[2..5]);
                assert_eq!(num(step[5]), head.bind().height + 1);
                if bills[i].stop == "reserve" {
                    assert!(report.frames.is_empty());
                } else {
                    grant.trace(report, r[3].as_bytes()[start + i], step[18]);
                }
            }
            if bills.last().unwrap().accept() {
                grant.check(&after, rows[reached - 1][8]);
            }
            head = after;
            start = end;
        }
        head
    }
    fn run(&self, w: &World, r: &Row, floats: &[Snap; 2], steps: &[Row]) {
        let box_row = &self.boxes[&(r[1], r[2], r[3], r[4])];
        assert_eq!(box_row[5], r[6]);
        note(format!("{} {} {} [{}]", r[0], box_row[0], r[5], r[6]));
        let grant = (r[1] == "SGX").then(|| Grant::new(w, r[2]));
        let bands = r[10].split('|').map(bounds).collect::<Vec<_>>();
        let boxes = box_row[11]
            .split('|')
            .filter(|s| *s != "-")
            .map(bounds)
            .collect::<Vec<_>>();
        assert_eq!(num(r[11]) as usize, bands.len());
        let mut probes = BTreeSet::new();
        for (l, h, _) in bands.iter().chain(&boxes) {
            probes.extend([*l, *h]);
        }
        if let Some(references) = self.links.get(r[0]) {
            for &(key, x) in references {
                note(format!("{key} witness x={}", x.unwrap_or(100 * HAC)));
                probes.insert(x.unwrap_or(100 * HAC));
            }
        }
        let source = if grant.is_some() {
            self.steps.as_slice()
        } else {
            steps
        };
        let local = r[6]
            .split(',')
            .map(|id| &source[num(id.split_once('-').unwrap().1) as usize - 1])
            .collect::<Vec<_>>();
        for x in probes {
            let (_, _, gate) = bands.iter().find(|&&(l, h, _)| l <= x && x <= h).unwrap();
            let (last, retained) = gate.split_once('/').unwrap();
            let n = num(retained) as usize;
            let attempt = (last.as_bytes()[0] - b'0') as usize;
            let event = last.split_once('.').unwrap().1;
            let allowed = boxes.iter().any(|&(l, h, code)| {
                l <= x
                    && x <= h
                    && prices(r[5])
                        .into_iter()
                        .zip(prices(code))
                        .all(|(m, max)| m <= max)
            });
            assert_eq!(allowed, event == "PASS", "box {} x={x}", box_row[0]);
            note(format!("x={x} {gate}"));
            let head = if let Some(g) = &grant {
                self.grant(w, g, r, x, attempt, event)
            } else {
                floats::schedule(
                    w,
                    &floats[usize::from(r[2].starts_with("CHECK"))],
                    steps,
                    r,
                    x,
                    None,
                )
            };
            let tip = if n == 0 { local[0][7] } else { local[n - 1][8] };
            let goal = if n == 0 { "MISS" } else { local[n - 1][20] };
            if let Some(g) = &grant {
                g.check(&head, tip);
            }
            let cost = |row: &&Row| vector(row, 11).iter().sum::<i64>() * PRICE as i64;
            let gas = local[..n].iter().map(cost).sum::<i64>();
            let delta = local[..n]
                .iter()
                .map(|r| r[16].parse::<i64>().unwrap())
                .sum::<i64>();
            let fees = n as u64 * FEE;
            let h = if n == 0 { H - 1 } else { num(local[n - 1][5]) };
            assert_eq!(head.bind().height, h);
            assert_eq!(
                zbal(&head, w.p) as i64,
                x as i64 + delta - gas - fees as i64
            );
            assert_eq!(zbal(&head, w.chain.miner), REWARD * (h + 1 - H) + fees);
            if x >= num(r[12]) {
                assert_eq!(tip, r[17]);
                assert_eq!(goal, r[16]);
                assert_eq!(gas as u64, num(r[20]));
                assert_eq!(fees, num(r[19]));
                assert_eq!(h + 1 - H, num(r[21]));
                assert_eq!(delta - gas - fees as i64, r[18].parse::<i64>().unwrap());
                assert_eq!(r[15].trim_matches('-'), &r[3][..n]);
            }
            if let Some(example) = self.examples.get(&(r[0], x)) {
                let row = local[attempt - 1];
                note(format!("{} primary {}", example[0], example[1]));
                assert_eq!(example[2..7], r[1..6]);
                assert_eq!(example[9], row[0]);
                assert_eq!(example[11] == "ACCEPT", allowed);
                assert_eq!((example[12], example[13]), (event, goal));
                assert_eq!(example[20].trim_matches('-'), &r[3][..n]);
                assert_eq!(example[29], tip);
                assert_eq!(example[28].parse::<i64>().unwrap(), delta);
                assert_eq!(
                    [
                        h,
                        zbal(&head, w.p),
                        zbal(&head, w.chain.miner),
                        gas as u64,
                        fees
                    ],
                    [23, 24, 25, 26, 27].map(|i| num(example[i]))
                );
            }
        }
    }
}

#[test]
#[ignore = "Expanded Round 10 cash sweep, use release"]
fn r10_cash_boundaries() {
    let model = Projection::new();
    let rows = select_rows(include_str!("../../../semantics/review/cash-10.tsv"));
    let steps = table(include_str!("../../../semantics/hvm/float-sequence.tsv"));
    assert_eq!(rows.len(), 9072);
    let lanes = std::env::var("SEMANTIC_LANES")
        .ok()
        .map(|s| s.parse().unwrap())
        .unwrap_or(4usize)
        .max(1);
    std::thread::scope(|scope| {
        for lane in 0..lanes {
            let (model, rows, steps) = (&model, &rows, &steps);
            scope.spawn(move || {
                let w = World::new("cash");
                let bases = [floats::start(&w, false), floats::start(&w, true)];
                for r in rows.iter().skip(lane).step_by(lanes) {
                    verify(&format!("R10.{}", r[0]), "BLOCK", || {
                        model.run(&w, r, &bases, steps)
                    });
                }
                finish();
            });
        }
    });
}
