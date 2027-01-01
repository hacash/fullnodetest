//! Round-ten signed RXP cash endpoints. The three budgets attach by letter.
//! Every opening starts from the same sealed historical deployment for its
//! profile. Rebinding P's balance never mutates that deployment or a sibling.
use super::*;

const MAX: u64 = 10_000_000_000;
type Row = Vec<&'static str>;

fn rows(text: &'static str) -> impl Iterator<Item = Row> {
    text.lines().skip(1).map(|s| s.split('\t').collect())
}

fn reserve(m: u8) -> u64 {
    PRICE
        * match m {
            57 => 6527,
            58 => 6984,
            99 => 111911,
            _ => unreachable!(),
        }
}

fn gross(step: &Row) -> u64 {
    (11..15).map(|i| n(step, i)).sum()
}

fn gas(step: &Row) -> u64 {
    gross(step).saturating_sub(n(step, 15))
}

fn label(s: &str) -> &str {
    if s.is_empty() { "-" } else { s }
}

fn projected_lease(tip: &Snap, v: ContractAddress, state: &str) {
    records(tip, v, state);
    let h = tip.bind().height + 1;
    for (i, raw) in state.split_once('~').unwrap().0.split('/').enumerate() {
        let k = i as u8 + 1;
        let read = load(tip, v, k, h);
        let slot = projected(tip, v, k, h);
        let (live, recover, value) = if raw == "-" {
            (0, 0, 0)
        } else {
            let d = counts(raw);
            let cost = 21 * (h - d[0]);
            (
                d[1].saturating_sub(cost),
                d[2].saturating_sub(cost.saturating_sub(d[1])),
                d[3],
            )
        };
        if live + recover == 0 {
            assert!(slot.is_none());
            assert_eq!(read.unwrap(), Value::Nil);
        } else {
            let value_at_h = slot.unwrap();
            assert_eq!(value_at_h.live_credit.uint() as u64, live);
            assert_eq!(value_at_h.recover_credit.uint() as u64, recover);
            if live == 0 {
                assert!(read.is_err());
            } else {
                assert_eq!(read.unwrap(), Value::U8(value as u8));
            }
        }
    }
}

struct Trial<'a> {
    chain: &'a Chain,
    parent: &'a Snap,
    sponsor: Address,
    contract: ContractAddress,
    txs: Vec<Tx>,
    source: Vec<&'a Row>,
    reserves: Vec<u64>,
    schedule: &'a Row,
}

impl Trial<'_> {
    fn endpoint(&self, x: u64, predicted: &str, anchor: Option<&Row>) {
        let r = self.schedule;
        let mut spendable = x;
        let mut spot = 0;
        let mut event = "PASS";
        let mut keep = 0;
        let mut before = 0;
        for (idx, step) in self.source.iter().enumerate() {
            spot = idx + 1;
            before = spendable;
            if spendable < self.reserves[idx] {
                event = "RESERVE";
                break;
            }
            if step[9] == "REJECT" {
                event = "BODY";
                break;
            }
            spendable -= PRICE * gas(step);
            assert!(
                spendable >= FEE,
                "No RXP action list can exhaust the ordinary fee"
            );
            spendable -= FEE;
            if spot == 3 || r[4].as_bytes()[idx] == b'C' {
                keep = spot;
            }
        }
        let end = self.source[spot - 1];
        assert_eq!(format!("{spot}{}.{event}/{keep}", end[6]), predicted);
        let pass = event == "PASS";
        let parent = fund(self.parent, self.sponsor, x);
        let mut state = parent.clone();
        let mut published = 0;
        let mut paid_gas = 0;
        let mut blocks = 0;
        let mut start = 0;
        let mut work = 0;
        note(format!(
            "{} profile={} {} {} gas={} x={x} event={predicted} stop={}",
            r[0], r[2], r[3], r[4], r[5], end[0]
        ));
        for stop_at in 1..=spot {
            if stop_at < spot && r[4].as_bytes()[stop_at - 1] != b'C' {
                continue;
            }
            let reject = stop_at == spot && !pass;
            let txs = &self.txs[start..stop_at];
            let h = state.bind().height + 1;
            let first = self.source[start];
            let last = self.source[stop_at - 1];
            records(&state, self.contract, first[7]);
            let reason = if event == "RESERVE" {
                "insufficient"
            } else {
                fault(end[10].rsplit('.').next().unwrap())
            };
            let (out, receipts) = verdict_with_receipts(
                self.chain,
                &state,
                txs,
                if reject { "REJECT" } else { "ACCEPT" },
                reason,
            );
            assert_eq!(reject, receipts.is_empty());
            for (i, step) in self.source[start..stop_at].iter().enumerate() {
                assert_eq!(n(step, 5), h);
                let report = meter::trace(self.chain, &state, txs, i);
                let failed = reject && i + 1 == txs.len();
                assert_eq!(report.error.is_some(), failed);
                work = report.used() as u64;
                if failed && event == "RESERVE" {
                    exact(&report, [0; 4]);
                    assert!(report.frames.is_empty());
                    assert_eq!(report.rebate, 0);
                } else {
                    exact(
                        &report,
                        [n(step, 11), n(step, 12), n(step, 13), n(step, 14)],
                    );
                    if !failed {
                        assert_eq!(report.rebate, n(step, 15) as i64);
                        assert_eq!(
                            report.frames.len(),
                            if step[18] == "IssueO" { 4 } else { 2 }
                        );
                        if step[6] == "B" {
                            let refuse = !matches!(step[1], "SWAP" | "REOPEN");
                            assert_eq!(report.frames[0].returned, Some(Value::Bool(refuse)));
                        }
                    }
                }
                note(format!(
                    "{} local={:?} rebate={} error={:?}",
                    step[0], report.cost, report.rebate, report.error
                ));
                if !reject {
                    assert_eq!(receipts[i].gas_used, report.used());
                    assert_eq!(receipts[i].gas_charged, gas(step) as i64);
                    paid_gas += gas(step) * PRICE;
                    published += 1;
                }
            }
            if !reject {
                blocks += 1;
            }
            records(&out, self.contract, if reject { first[7] } else { last[8] });
            state = out;
            start = stop_at;
        }
        assert_eq!(published, keep);
        let binding = reader(&state);
        let ledger = CoreStateRead::wrap(&binding);
        for (i, t) in self.txs.iter().enumerate() {
            assert_eq!(
                ledger.tx_exist(&t.id()).unwrap().map(|k| k.uint()),
                (i < keep).then(|| n(self.source[i], 5))
            );
        }
        let fees = keep as u64 * FEE;
        let closing = x - paid_gas - fees;
        let reward = blocks * 8 * HAC + fees;
        assert_eq!(state.bind().height, H - 1 + blocks);
        assert_eq!(check_fees(&parent, &state, fees, fees, 0), paid_gas);
        assert_eq!(zbal(&state, self.sponsor), closing);
        assert_eq!(zbal(&state, self.chain.miner), reward);
        let business = if keep == 0 {
            self.source[0][7]
        } else {
            self.source[keep - 1][8]
        };
        projected_lease(&state, self.contract, business);
        let retained = &r[3][..keep];
        let renewal = retained.find('A');
        let issue = retained.find('B');
        let use_at = retained.find('C');
        let check_in = matches!((renewal,issue,use_at),(Some(a),Some(b),Some(c)) if a<c && b<c);
        let goal = if check_in && !matches!(r[2], "SWAP" | "REOPEN") {
            "MET"
        } else {
            "MISS"
        };
        assert_eq!(
            goal,
            if keep == 0 {
                "MISS"
            } else {
                self.source[keep - 1][20]
            }
        );
        note(format!(
            "confirmed={} P={closing} M={reward} gas_zhu={paid_gas} tip={business} {goal}",
            label(retained)
        ));
        let result = if pass { "ACCEPT" } else { "REJECT" };
        if x >= n(r, 12) {
            assert_eq!(
                (result, end[10], label(retained), goal, business),
                (r[13], r[14], r[15], r[16], r[17])
            );
            assert_eq!(closing as i64 - x as i64, r[18].parse::<i64>().unwrap());
            assert_eq!((fees, paid_gas, blocks), (n(r, 19), n(r, 20), n(r, 21)));
        }
        if let Some(a) = anchor {
            assert_eq!(&a[3..7], &r[2..6]);
            assert_eq!((a[8], a[9], n(a, 10)), (r[0], end[0], spot as u64));
            assert_eq!((a[11], a[12], a[13]), (result, event, goal));
            let hold = self.reserves[spot - 1];
            assert_eq!(
                (n(a, 14), n(a, 15), n(a, 16), n(a, 17)),
                (before, hold, before - hold, 0)
            );
            if pass {
                assert_eq!(n(a, 18), closing + FEE);
            } else {
                assert_eq!(a[18], "-");
            }
            assert_eq!(n(a, 19), work);
            let rollback = if pass { "" } else { &r[3][keep..spot - 1] };
            assert_eq!(
                (a[20], a[21], a[22]),
                (label(retained), label(rollback), label(&r[3][spot..]))
            );
            assert_eq!(
                (n(a, 23), n(a, 24), n(a, 25), n(a, 26), n(a, 27), n(a, 28)),
                (state.bind().height, closing, reward, paid_gas, fees, 0)
            );
            assert_eq!(a[29], business);
            note(format!("case={} step={}", a[1], a[9]));
        }
    }
}

fn cash(profiles: &[&str]) {
    let [a, w, m, prior] = ["RXP P", "RXP I", "RXP M", "prior M"].map(account);
    let chain = Chain::new(addr(&m));
    let earlier = Chain::new(addr(&prior));
    let v = contract(&w, 1);
    let steps = rows(include_str!("../../../semantics/hvm/rent-sequence.tsv"))
        .map(|r| (r[0], r))
        .collect::<HashMap<_, _>>();
    let plans = rows(include_str!("../../../semantics/review/cash-10.tsv"))
        .filter(|r| r[1] == "RXP" && profiles.contains(&r[2]))
        .collect::<Vec<_>>();
    let anchors = rows(include_str!("../../../semantics/review/examples-10.tsv"))
        .filter(|r| r[2] == "RXP")
        .map(|r| (r[8], r))
        .collect::<HashMap<_, _>>();
    let mut cache = HashMap::new();
    assert_eq!(plans.len(), profiles.len() * 648);
    assert_eq!(anchors.len(), 72);
    for r in &plans {
        let source = r[6].split(',').map(|id| &steps[id]).collect::<Vec<_>>();
        let gas_abc = counts(r[5]);
        let tiers = source
            .iter()
            .map(|x| gas_abc[(x[6].as_bytes()[0] - b'A') as usize] as u8)
            .collect::<Vec<_>>();
        let txs = source
            .iter()
            .zip(&tiers)
            .map(|(x, m)| rxp_request(&a, v, x, *m))
            .collect::<Vec<_>>();
        let reserves = tiers.iter().map(|m| reserve(*m)).collect::<Vec<_>>();
        let parent = cache
            .entry(r[2])
            .or_insert_with(|| rxp_parent(&earlier, &w, &a, r[2]));
        let trial = Trial {
            chain: &chain,
            parent,
            sponsor: addr(&a),
            contract: v,
            txs,
            source,
            reserves,
            schedule: r,
        };
        let mut last = "";
        verify(&format!("R10.{}", r[0]), "BLOCK", || {
            let mut opening = 0;
            let mut count = 0;
            for (i, step) in trial.source.iter().enumerate() {
                assert_eq!(&step[1..4], &r[2..5]);
                assert_eq!(step[6], &r[3][i..i + 1]);
                assert_eq!(n(step, 4), i as u64 + 1);
                assert_eq!((n(step, 16), n(step, 17)), (0, 0));
                if i > 0 {
                    assert_eq!(step[7], trial.source[i - 1][8]);
                }
            }
            for range in r[10].split('|') {
                let (bounds, predicted) = range.split_once('=').unwrap();
                let num = counts(bounds);
                let (lo, hi) = (num[0], num[1]);
                assert_eq!(lo, opening);
                assert!(lo <= hi);
                trial.endpoint(lo, predicted, None);
                if hi > lo {
                    trial.endpoint(hi, predicted, None);
                }
                opening = hi + 1;
                count += 1;
                last = predicted;
                if hi == MAX {
                    assert_eq!(n(r, 12), lo);
                }
            }
            assert_eq!(count, n(r, 11));
            assert_eq!(opening, MAX + 1);
        });
        if let Some(anchor) = anchors.get(r[0]) {
            verify(&format!("R10.{}", anchor[0]), "BLOCK", || {
                assert_eq!(n(anchor, 7), MAX);
                trial.endpoint(MAX, last, Some(anchor));
            });
        }
    }
    finish()
}

#[test]
fn cash_last_and_grace() {
    cash(&["LAST", "GRACE"])
}
#[test]
fn cash_rescue_and_prior() {
    cash(&["RESCUE", "PRIOR"])
}
#[test]
fn cash_swap_and_reopen() {
    cash(&["SWAP", "REOPEN"])
}
#[test]
fn cash_hold() {
    cash(&["HOLD"])
}
