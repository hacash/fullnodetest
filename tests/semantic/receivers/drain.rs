//! DRN. Restore full batches and locate the first unpaid callback instruction.
use super::*;
use vmwire::rt::Bytecode::*;

pub(super) struct Batch {
    pub start: Snap,
    pub lp: u64,
    pub pairs: Vec<(Address, Address)>,
    pub p: usize,
    pub n: usize,
}
impl Batch {
    pub(super) fn new(w: &World, p: usize, n: usize) -> Self {
        let mut images = vec![];
        let mut pairs = vec![];
        let mut setup = vec![];
        for i in 0..p {
            let (x, y) = (w.a(2 * i as u32 + 1), w.a(2 * i as u32 + 2));
            let mut permit = bc![PNIL, NTCTL, 1, POP];
            if i == 0 {
                for id in 1..=n {
                    permit.extend(bc![PBUF, 1, id, NTCTL, 21, NTCTL, 1, POP]);
                }
            }
            permit.extend(bc![END]);
            images.push(image(vec![(50, bc![END]), (55, permit), (65, bc![END])]));
            images.push(image(vec![
                (50, bc![END]),
                (65, bc![PNIL, NTCTL, 1, POP, END]),
            ]));
            pairs.push((x, y));
            setup.push(pay(x, HAC));
        }
        assert!(images.iter().all(|img| img.size() <= 2048));
        let lp = images.iter().map(load).sum();
        let start = fund(&w.setup(&images, &[w.setup_tx(0, setup)]), w.p, 100 * HAC);
        Self {
            start,
            lp,
            pairs,
            p,
            n,
        }
    }
    pub(super) fn direct(&self) -> Vec<Act> {
        self.pairs
            .iter()
            .map(|&(x, y)| transfer(x, y, HAC))
            .collect()
    }
    pub(super) fn action(&self) -> Act {
        let mut program: Vec<u8> = self
            .pairs
            .iter()
            .flat_map(|&(x, y)| send(x, y, HAC))
            .collect();
        assert_eq!(program.len(), 49 * self.p);
        program.extend(bc![END]);
        maincall(program)
    }
    pub(super) fn check(&self, head: &Snap, paid: u64) {
        for &(x, y) in &self.pairs {
            assert_eq!(zbal(head, x), if paid == 0 { HAC } else { 0 });
            assert_eq!(zbal(head, y), if paid == 0 { 0 } else { HAC });
        }
    }
    fn check_route(
        &self,
        w: &World,
        route: &str,
        pad: usize,
        row: Option<&Row>,
        primary: bool,
    ) -> bool {
        let (p, n) = (self.p, self.n);
        let keep = route == "keep";
        let again = route == "again";
        let mut program = bc![P1, P1, P1, MULDIV, POP].repeat(pad / 16);
        program.extend(vec![NOP as u8; pad % 16]);
        program.extend(bc![PFALSE, RET]);
        let vote = maincall(if keep {
            bc![PFALSE, RET]
        } else {
            bc![PTRUE, RET]
        });
        let alt = if again {
            self.action()
        } else {
            all(self.direct())
        };
        let tx = w.tx(
            99,
            1,
            None,
            vec![
                maincall(program),
                one(vec![all(vec![self.action(), vote]), alt]),
            ],
        );
        let bitmap = if keep {
            "03+01"
        } else if again {
            "02"
        } else {
            ["", "01+02", "03+02", "07+02", "0f+02", "1f+02", "3f+02"][p]
        };
        let g = 49 * (p + 1);
        let h = 198 * p + 34 * n;
        let queued = 2 * p + n;
        let before = pad
            + 100
            + g
            + h
            + if keep {
                0
            } else if again {
                h + g
            } else {
                h
            };
        let demand = before + 81 * queued;
        let completed = queued.min((18_009 - before) / 81);
        let accept = completed == queued;
        let base_miss = !accept && before + 81 * completed < 18_009;
        let paid = before + 81 * completed + usize::from(base_miss);
        let resource = 22 * p
            + 34 * n
            + if keep {
                0
            } else if again {
                22 * p + 34 * n
            } else {
                16 * p + 34 * n
            };
        let edges = if keep {
            3
        } else if again {
            4
        } else {
            4 + p
        };
        let bill = Bill {
            cost: [
                paid as i64,
                resource as i64 + self.lp as i64,
                0,
                (40 * edges) as i64,
            ],
            stop: if accept { "-" } else { "C" },
            delta: 0,
            bitmap,
        };
        let mut callbacks = Vec::with_capacity(queued);
        for (i, &(x, y)) in self.pairs.iter().enumerate() {
            callbacks.push((x, format!("X{}∅", i + 1)));
            if i == 0 {
                for id in 1..=n {
                    callbacks.push((x, format!("X1#{id}")));
                }
            }
            callbacks.push((y, format!("Y{}∅", i + 1)));
        }
        let failure = if accept {
            "-".to_owned()
        } else {
            format!(
                "{} {}",
                callbacks[queued - 1 - completed].1,
                if base_miss { "base" } else { "END" }
            )
        };
        let deliveries = if accept { p } else { 0 };
        if let Some(r) = row {
            assert_eq!(num(r[6]), demand as u64);
            assert_eq!(num(r[7]), before as u64);
            assert_eq!(num(r[8]), (queued * if keep { 1 } else { 2 }) as u64);
            assert_eq!(num(r[9]), if keep { 0 } else { queued as u64 });
            assert_eq!(num(r[10]), queued as u64);
            assert_eq!(num(r[11]), (completed + usize::from(!accept)) as u64);
            assert_eq!(num(r[12]), completed as u64);
            assert_eq!(r[13], failure);
            assert_eq!(
                bill.cost,
                [
                    num(r[14]) as i64,
                    (num(r[15]) + self.lp) as i64,
                    0,
                    num(r[16]) as i64
                ]
            );
            assert_eq!(r[17] == "ACCEPT", accept);
            assert_eq!(num(r[19]), deliveries as u64);
            if accept {
                assert_eq!(num(r[20]) + self.lp, bill.gross());
                assert!(bitmap.ends_with(r[18]));
            }
        }
        note(format!(
            "{route} pad {pad}, {} completed, first unpaid {failure}",
            completed
        ));
        let (head, reports) = w.run(&self.start, &[tx], &[bill]);
        self.check(&head, deliveries as u64);
        let rep = &reports[0];
        let registrations = ctl(rep, 1).filter(|site| site.resumed.is_some()).count();
        assert_eq!(registrations, queued * if keep { 1 } else { 2 });
        let ids: Vec<_> = ctl(rep, 21).map(|s| intent_id(reply(s).unwrap())).collect();
        assert_eq!(
            ids,
            (1..=n)
                .cycle()
                .take(if keep { n } else { n * 2 })
                .collect::<Vec<_>>()
        );
        let drains: Vec<_> = rep.frames.iter().filter(|f| f.code == bc![END]).collect();
        assert_eq!(drains.len(), completed + usize::from(!accept));
        let ends = drains.iter().filter(|f| f.returned.is_some()).count();
        assert_eq!(ends, completed + usize::from(base_miss));
        assert_eq!(before + completed * 80 + ends, paid);
        if !accept && let Some(hop) = rep.exit.as_ref().and_then(|x| x.chain.first()) {
            assert_eq!(hop.contract, Some(callbacks[queued - 1 - completed].0));
        }
        if primary {
            let probe = w.tx(99, 2, None, vec![pay(w.v, HAC), income(w.v, HAC)]);
            let probe_rep = meter::trace(&w.chain, &head, std::slice::from_ref(&probe), 0);
            let fresh = w.chain.block(&head, &[probe]).unwrap();
            assert_eq!(
                intent_id(reply(ctl(&probe_rep, 21).next().unwrap()).unwrap()),
                1
            );
            self.check(&fresh, deliveries as u64);
        }
        accept
    }
}

#[test]
fn drn_callbacks() {
    let w = World::new("drain");
    let variants = table(include_str!("../../../semantics/hvm/drain.tsv"));
    let primaries = cases("DRN");
    let mut count = 0;
    let mut batches = std::collections::HashMap::new();
    for (i, case) in primaries.iter().enumerate() {
        verify(case[0], "BLOCK", || {
            let key = case[15].split(',').next().unwrap();
            let chosen = variants.iter().find(|v| v[0] == key).unwrap();
            assert_eq!(chosen[17], case[8]);
            let p = num(chosen[1]) as usize;
            assert_eq!(at(case[6], "p="), p as u64);
            assert_eq!(at(case[6], "n="), num(chosen[2]));
            assert_eq!(at(case[6], "pad="), num(chosen[5]));
            for (j, variant) in variants.iter().enumerate() {
                if variant[0] != key
                    && (j % primaries.len() != i
                        || primaries.iter().any(|c| c[15].starts_with(variant[0])))
                {
                    continue;
                }
                let (p, n) = (num(variant[1]) as usize, num(variant[2]) as usize);
                note(variant[0]);
                batches
                    .entry((p, n))
                    .or_insert_with(|| Batch::new(&w, p, n))
                    .check_route(
                        &w,
                        variant[4],
                        num(variant[5]) as usize,
                        Some(variant),
                        variant[0] == key,
                    );
                count += 1;
            }
        });
    }
    finish();
    assert_eq!(count, 432);
}

// Exercise every compact row at both ends plus the two sides of each
// admission transition. FULL_DRN expands every interior pad as well.
#[test]
fn drn_boundaries() {
    let bounds = table(include_str!("../../../semantics/hvm/drain-bounds.tsv"));
    let full = std::env::var_os("SEMANTIC_FULL_DRN").is_some();
    let lanes = if full { 4 } else { 1 };
    let (total, decisions) = std::thread::scope(|scope| {
        let workers = (0..lanes)
            .map(|i| {
                let work = bounds.iter().skip(i).step_by(lanes);
                scope.spawn(move || run_boundaries(work, full))
            })
            .collect::<Vec<_>>();
        let mut count = 0;
        let mut classes = [0; 2];
        for worker in workers {
            let (local, observed) = worker.join().unwrap();
            count += local;
            classes[0] += observed[0];
            classes[1] += observed[1];
        }
        (count, classes)
    });
    assert_eq!((bounds.len(), total), (444, 404_262));
    if full {
        assert_eq!(decisions, [170_718, 233_544]);
    } else {
        assert_eq!(decisions.iter().sum::<u64>(), 444 * (2 + 5 + 4));
    }
}

fn run_boundaries<'a>(bounds: impl Iterator<Item = &'a Row>, full: bool) -> (u64, [u64; 2]) {
    let w = World::new("drain");
    let mut total = 0;
    let mut decisions = [0u64; 2];
    for r in bounds {
        verify(r[0], "BLOCK", || {
            let p = num(r[1]);
            let n = num(r[2]);
            let k = 2 * p + n;
            let g = 49 * (p + 1);
            let h = 198 * p + 34 * n;
            let b = g + h;
            assert_eq!([k, g, b, h], std::array::from_fn(|i| num(r[i + 3])));
            let keep = 100 + b + 81 * k;
            let loads = [keep, keep + h, keep + b];
            let (lo, hi) = (num(r[13]), num(r[14]));
            assert_eq!([lo, hi], [18_009 - keep - b, 18_009 - keep - h + 82]);
            assert_eq!(num(r[15]), 3 * (hi - lo + 1));
            total += num(r[15]);
            let batch = Batch::new(&w, p as usize, n as usize);
            for (i, route) in ["keep", "direct", "again"].into_iter().enumerate() {
                let cap = num(r[10 + i]);
                assert_eq!(loads[i], num(r[7 + i]));
                assert_eq!(cap + loads[i], 18_009);
                let mut pads = vec![lo, hi];
                if full {
                    pads = (lo..=hi).collect();
                } else {
                    pads.extend(
                        [cap, cap + 1, cap + 81]
                            .into_iter()
                            .filter(|v| (lo..=hi).contains(v)),
                    );
                    pads.sort();
                    pads.dedup();
                }
                for pad in pads {
                    let accepted = batch.check_route(&w, route, pad as usize, None, false);
                    assert_eq!(accepted, pad <= cap);
                    decisions[usize::from(accepted)] += 1;
                }
            }
        });
    }
    finish();
    (total, decisions)
}
