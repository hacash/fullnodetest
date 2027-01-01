use super::*;
use base::types::TxProtocol;
use std::collections::BTreeSet;

include!("merchant.rs");
include!("tariff.rs");

const MAX: u64 = 10_000_000_000;

fn around(points: impl IntoIterator<Item = u64>) -> BTreeSet<u64> {
    points
        .into_iter()
        .flat_map(|x| x.saturating_sub(1)..=MAX.min(x + 1))
        .collect()
}

// Both sides of a shifted band use the identical whole-zhu opening. A
// pre-escrow failure has no VM trace and must leave both deployments intact.
fn fixed_cash(
    f: &Fixture,
    parent: &Snap,
    images: &[ContractSto; 2],
    table: &[Row],
    profile: &str,
    x: u64,
    m: u8,
) -> &'static str {
    let Some(y) = x.checked_sub(500 * budget(m)) else {
        let order = rdr_order(profile);
        let tx = f.tx(
            1,
            m,
            f.c(2),
            vec![s11(order.iter().map(|child| rdr_main(child)).collect())],
        );
        let out = run(
            f,
            &fund(parent, f.p, x),
            &[tx],
            "",
            &[Prediction::new([0; 4], "RESERVE")],
            false,
        );
        assert!(out.reports[0].frames.is_empty());
        check_record(&out.snap, f.c(1), &images[0], &[], 0);
        check_record(&out.snap, f.c(2), &images[1], &slots(&[1, 0]), 0);
        return "RESERVE";
    };
    let r = table
        .iter()
        .find(|r| r[1] == profile && (num(r[2])..=num(r[3])).contains(&y))
        .unwrap();
    rdr(f, parent, images, r, y, m, None);
    r[0]
}

#[test]
fn tariff_cash_boundaries() {
    let f = Fixture::new();
    let images = rdr_images(&f);
    let parent = f.setup(&images, &[]);
    let table = rows(include_str!("../../../semantics/hvm/resume-reads.tsv"));
    for r in rows(include_str!("../../../semantics/review/reserves-11.tsv"))
        .iter()
        .filter(|r| r[1] == "RDR")
    {
        verify(&format!("R11.{}", r[0]), "BLOCK", || {
            let (l, h) = (num(r[5]), num(r[6]));
            for x in around([l, h]) {
                let left = fixed_cash(&f, &parent, &images, &table, r[2], x, num(r[3]));
                let right = fixed_cash(&f, &parent, &images, &table, r[2], x, num(r[4]));
                note(format!("{} x={x} m{} {left} m{} {right}", r[2], r[3], r[4]));
                assert_eq!((left, right) == (r[7], r[8]), (l..=h).contains(&x));
            }
        });
    }
    finish();
    for r in rows(include_str!("../../../semantics/review/turns-11.tsv"))
        .iter()
        .filter(|r| r[1] == "RDR")
    {
        verify(&format!("R11.{}", r[0]), "BLOCK", || {
            for i in 3..=4 {
                let x = num::<u64>(r[i]) + 500 * budget(57);
                let a = fixed_cash(&f, &parent, &images, &table, r[2], x, 57);
                assert_eq!(a, r[i + 2]);
            }
        });
    }
    finish();
    for r in rows(include_str!("../../../semantics/review/profiles-11.tsv"))
        .iter()
        .filter(|r| r[1] == "RDR")
    {
        verify(&format!("R11.{}", r[0]), "BLOCK", || {
            let points = [
                0,
                MAX,
                10000,
                100000,
                250000,
                3500000,
                4000000,
                56000000,
                num(r[12]),
            ];
            for y in around(points) {
                let x = y + 500 * budget(57);
                let a = fixed_cash(&f, &parent, &images, &table, r[2], x, 57);
                if y == num::<u64>(r[12]) {
                    assert_eq!(a, r[13]);
                }
            }
        });
    }
    finish();
    for r in rows(include_str!("../../../semantics/review/examples-11.tsv"))
        .iter()
        .filter(|r| r[2] == "RDR")
    {
        verify(&format!("R11.{}", r[0]), "BLOCK", || {
            let a = fixed_cash(&f, &parent, &images, &table, r[3], num(r[6]), num(r[5]));
            assert_eq!(a, r[4]);
        });
    }
    finish();
}

fn expected_for(path: &[&Row], m: &[u8], x: u64) -> (Vec<Prediction<'static>>, &'static str) {
    let mut pred = Vec::new();
    let mut p = x;
    for row in path {
        let op = row[6].as_bytes()[0];
        let reserve = 500 * budget(m[usize::from(op - b'A')]);
        let Some(cash) = p.checked_sub(reserve) else {
            pred.push(Prediction::new([0; 4], "RESERVE"));
            return (pred, "RESERVE");
        };
        let bytes = if op == b'B' { 26 } else { 0 };
        let price = bytes * 5_000_000;
        assert_eq!(price, num::<u64>(row[17]));
        let Some(after) = cash.checked_sub(price) else {
            pred.push(Prediction::new([0; 4], "Edit.funds"));
            return (pred, "FUND");
        };
        let step = Prediction::new(costs(row, 11), row[10]).priced(bytes);
        pred.push(step);
        if !step.success() {
            return (pred, "BODY");
        }
        p = (after + reserve - 500 * step.gas())
            .checked_sub(10000)
            .expect("EDT always refunds enough for fee");
    }
    (pred, "PASS")
}

fn edit_case(
    f: &Fixture,
    merchant: &Merchant,
    path: &[&Row],
    gas: &[u8],
    txs: &[Tx],
    r: &Row,
    x: u64,
) -> ResultState {
    let (plan, event) = expected_for(path, gas, x);
    let spot = plan.len();
    let keep = if event == "PASS" {
        3
    } else {
        r[4][..spot - 1].rfind('C').map_or(0, |n| n + 1)
    };
    let expected = format!("{}{}.{event}/{keep}", spot, path[spot - 1][6]);
    let label = r[10]
        .split('|')
        .find_map(|s| {
            let (band, label) = s.split_once('=').unwrap();
            let (a, b) = band.split_once("..").unwrap();
            (num(a)..=num(b)).contains(&x).then_some(label)
        })
        .unwrap();
    assert_eq!(expected, label);
    note(format!(
        "{} {} {} m={} x={x} step={} {expected}",
        r[2],
        r[3],
        r[4],
        r[5],
        path[spot - 1][0]
    ));
    let out = run(f, &fund(&merchant.parent, f.p, x), txs, r[4], &plan, false);
    assert_eq!(out.kept, keep);
    assert_eq!(out.reports.len(), spot);
    for (step, report) in plan.iter().zip(&out.reports) {
        if matches!(step.stop, "RESERVE" | "Edit.funds") {
            assert!(report.frames.is_empty());
        }
    }
    let status = if keep == 0 {
        path[0][7]
    } else {
        path[keep - 1][8]
    }
    .split_once('.')
    .unwrap()
    .1;
    merchant.check(f, &out, status);
    let retained = &r[3][..keep];
    let promised = if !retained.contains('A') {
        0
    } else if retained.starts_with('B') && r[2] != "ADD" {
        1
    } else {
        2
    };
    let shipped = number_after(status, ".D");
    assert_eq!(number_after(status, ".O"), promised);
    assert_eq!(number_after(status, ".S"), shipped);
    let goal = retained.contains('B') && promised > 0 && promised == shipped;
    if keep > 0 {
        assert_eq!(path[keep - 1][20] == "MET", goal);
    }
    if x >= num(r[12]) {
        assert_eq!(r[13] == "ACCEPT", event == "PASS");
        assert_eq!(r[15].trim_matches('-'), retained);
        assert_eq!(r[16] == "MET", goal);
        assert_eq!(r[17], format!("{}.{}", r[2], status));
        assert_eq!(
            zbal(&out.snap, f.p),
            x.checked_add_signed(num(r[18])).unwrap()
        );
        assert_eq!(500 * out.gas, num::<u64>(r[20]));
        assert_eq!(out.blocks, num::<u64>(r[21]));
        assert_eq!(out.kept as u64 * 10_000, num::<u64>(r[19]));
    }
    out
}

const PROFILES: [&str; 6] = ["LIVE", "EXACT", "GUARD", "SELF", "KEEP", "ADD"];
const BYTES: [u8; 3] = [57, 58, 99];

struct EditSet<'a> {
    f: &'a Fixture,
    merchant: Merchant,
    signed: Vec<Vec<Tx>>,
    paths: Vec<Row>,
    cash: Vec<Row>,
}

impl<'a> EditSet<'a> {
    fn new(f: &'a Fixture, profile: &str) -> Self {
        let merchant = Merchant::setup(f, profile, false);
        // Re-sign each letter at each requested budget, then permute the
        // resulting signed wire images in independently forked histories.
        let signed = BYTES
            .into_iter()
            .map(|m| {
                merchant
                    .tx
                    .iter()
                    .enumerate()
                    .map(|(n, tx)| f.tx(n as u64 + 1, m, f.c(2), tx.tx().actions().to_vec()))
                    .collect()
            })
            .collect();
        let paths = rows(include_str!("../../../semantics/hvm/edit-sequence.tsv"))
            .into_iter()
            .filter(|r| r[1] == profile)
            .collect();
        let cash: Vec<_> = rows(include_str!("../../../semantics/review/cash-10.tsv"))
            .into_iter()
            .filter(|r| r[1] == "EDT" && r[2] == profile)
            .collect();
        assert_eq!(cash.len(), 648);
        Self {
            f,
            merchant,
            signed,
            paths,
            cash,
        }
    }
    fn by_id(&self, id: &str) -> &Row {
        self.cash.iter().find(|r| r[0] == id).unwrap()
    }
    fn matching(&self, box_row: &Row, gas: &str) -> &Row {
        self.cash
            .iter()
            .find(|r| r[3..5] == box_row[3..5] && r[5] == gas)
            .unwrap()
    }
    fn observe(&self, r: &Row, x: u64) -> ResultState {
        let gas = r[5].split('-').map(num::<u8>).collect::<Vec<_>>();
        let path = self
            .paths
            .iter()
            .filter(|s| s[1..4] == r[2..5])
            .collect::<Vec<_>>();
        let txs = r[3]
            .bytes()
            .map(|op| {
                let i = usize::from(op - b'A');
                let mi = BYTES.iter().position(|&n| n == gas[i]).unwrap();
                self.signed[mi][i].clone()
            })
            .collect::<Vec<_>>();
        edit_case(self.f, &self.merchant, &path, &gas, &txs, r, x)
    }
    fn example(&self, anchor: &Row) {
        let r = self.by_id(anchor[8]);
        let x = num(anchor[7]);
        assert_eq!(x, MAX);
        assert_eq!(anchor[3..7], r[2..6]);
        let out = self.observe(r, x);
        let pos = out.reports.len();
        let path = self
            .paths
            .iter()
            .filter(|s| s[1..4] == r[2..5])
            .collect::<Vec<_>>();
        let focal = path[pos - 1];
        let report = out.reports.last().unwrap();
        let success = report.error.is_none();
        assert_eq!(anchor[9], focal[0]);
        assert_eq!(num::<usize>(anchor[10]), pos);
        assert_eq!(anchor[11], r[13]);
        assert_eq!(anchor[12], if success { "PASS" } else { "BODY" });
        assert_eq!(anchor[13], r[16]);
        let mut before = x;
        for (step, t) in path[..pos - 1].iter().zip(&out.reports) {
            before =
                before.checked_add_signed(num(step[16])).unwrap() - 500 * t.used() as u64 - 10000;
        }
        let reserve = budget(57) * 500;
        assert_eq!(anchor[6], "57-57-57");
        assert_eq!(
            [before, reserve, before - reserve, num(focal[17])],
            [14, 15, 16, 17].map(|i| num::<u64>(anchor[i]))
        );
        if success {
            assert_eq!(
                before.checked_add_signed(num(focal[16])).unwrap() - 500 * report.used() as u64,
                num::<u64>(anchor[18])
            );
        } else {
            assert_eq!(anchor[18], "-");
        }
        assert_eq!(report.cost.iter().sum::<i64>(), num::<i64>(anchor[19]));
        assert_eq!(anchor[20], r[15]);
        let restored = if pos - 1 > out.kept {
            &r[3][out.kept..pos - 1]
        } else {
            ""
        };
        assert_eq!(anchor[21].trim_matches('-'), restored);
        assert_eq!(anchor[22].trim_matches('-'), &r[3][pos..]);
        assert_eq!(
            [
                out.snap.bind().height,
                zbal(&out.snap, self.f.p),
                zbal(&out.snap, self.f.chain.miner),
                out.gas * 500,
                out.kept as u64 * 10_000
            ],
            [23, 24, 25, 26, 27].map(|i| num::<u64>(anchor[i]))
        );
        assert_eq!(
            num::<i64>(anchor[28]),
            if r[15].contains('B') { -130000000 } else { 0 }
        );
        assert_eq!(anchor[29], r[17]);
        note(format!("{} {} {}", anchor[1], anchor[8], anchor[9]));
    }
    fn attainable(&self, r: &Row, x: u64) -> bool {
        note(format!("{} x={x}", r[0]));
        self.observe(r, x).kept == 3
    }
    fn boxes(&self, b: &Row) {
        let base = self.matching(b, "57-57-57");
        assert_eq!(b[5], base[6]);
        assert_eq!((b[6], b[7], b[8]), (base[13], base[14], base[16]));
        if b[9] == "-" {
            assert_eq!((b[10], b[11]), ("0", "-"));
            assert!(!self.attainable(base, MAX));
            return;
        }
        let mut top = num::<u64>(b[9]) - 1;
        assert!(!self.attainable(base, top));
        assert_eq!(b[11].split('|').count(), num::<usize>(b[10]));
        for band in b[11].split('|') {
            let (xy, bytes) = band.split_once('=').unwrap();
            let (l, h) = xy.split_once("..").unwrap();
            let (l, h) = (num::<u64>(l), num::<u64>(h));
            assert_eq!(l, top + 1);
            top = h;
            let schedule = self.matching(b, bytes);
            assert!(self.attainable(schedule, l));
            assert!(self.attainable(schedule, h));
            // At the cash-rich end no single letter can move one tier higher.
            for i in 0..3 {
                let mut m = bytes.split('-').map(num::<u8>).collect::<Vec<_>>();
                if let Some(&next) = BYTES.iter().find(|&&v| v > m[i]) {
                    m[i] = next;
                    let denied = self.matching(b, &format!("{}-{}-{}", m[0], m[1], m[2]));
                    assert!(!self.attainable(denied, h));
                }
            }
        }
        assert_eq!(top, MAX);
    }
    fn plan(&self, p: &Row) {
        let mut tested = BTreeSet::new();
        for (index, goal) in [(9, None), (11, Some("MET")), (13, Some("MISS"))] {
            if p[index] == "-" {
                continue;
            }
            let r = self.by_id(p[index]);
            assert_eq!(r[5], p[3]);
            if let Some(status) = goal {
                assert_eq!(r[16], status);
            }
            let x = num::<u64>(p[index - 1]);
            assert_eq!(num::<u64>(r[12]), x);
            if tested.insert(r[0]) {
                assert!(!self.attainable(r, x - 1));
                assert!(self.attainable(r, x));
            }
        }
        // Witness the maximum minimum over all compliant schedules too.
        let slow = self
            .cash
            .iter()
            .find(|r| r[5] == p[3] && r[12] == p[15] && r[13] == "ACCEPT" && r[16] == "MET")
            .unwrap();
        if tested.insert(slow[0]) {
            let x = num::<u64>(p[15]);
            assert!(!self.attainable(slow, x - 1));
            assert!(self.attainable(slow, x));
        }
    }
    fn cut(&self, c: &Row) {
        let extra = num::<usize>(c[6]);
        assert_eq!(c[4].as_bytes()[extra - 1], b'J');
        assert_eq!(c[5].as_bytes()[extra - 1], b'C');
        let mut results = vec![];
        for i in 0..2 {
            let r = self.by_id(c[15 + i]);
            assert_eq!((r[3], r[4], r[5]), (c[3], c[4 + i], "57-57-57"));
            let out = self.observe(r, MAX);
            assert_eq!((r[13], r[15], r[16]), (c[9 + i], c[11 + i], c[13 + i]));
            results.push(out);
        }
        let [a, b] = [&results[0], &results[1]];
        // No EDT operation reads height. A cut can only change publication.
        assert_eq!(a.reports.len(), b.reports.len());
        for (x, y) in a.reports.iter().zip(&b.reports) {
            assert_eq!((x.cost, x.error.is_some()), (y.cost, y.error.is_some()));
        }
        let label = if a.reports.len() <= extra {
            "UNREACHED"
        } else if a.kept != b.kept {
            "KEEP"
        } else {
            "LAYOUT"
        };
        assert_eq!(label, c[7]);
    }
}

#[test]
fn edit_cash_boundaries() {
    let f = Fixture::new();
    for profile in PROFILES {
        let set = EditSet::new(&f, profile);
        for r in &set.cash {
            verify(&format!("R10.{}", r[0]), "BLOCK", || {
                let ends = r[10].split('|').flat_map(|segment| {
                    segment
                        .split_once('=')
                        .unwrap()
                        .0
                        .split("..")
                        .map(num::<u64>)
                });
                for x in around(ends) {
                    set.observe(r, x);
                }
            });
        }
        finish();
    }
}

#[test]
fn edit_price_witnesses() {
    let f = Fixture::new();
    let examples = rows(include_str!("../../../semantics/review/examples-10.tsv"));
    let boxes = rows(include_str!("../../../semantics/review/boxes-10.tsv"));
    let plans = rows(include_str!("../../../semantics/review/plans-10.tsv"));
    let cuts = rows(include_str!("../../../semantics/review/cuts-10.tsv"));
    for profile in PROFILES {
        let set = EditSet::new(&f, profile);
        for b in examples.iter().filter(|b| b[2] == "EDT" && b[3] == profile) {
            verify(&format!("R10.{}", b[0]), "BLOCK", || set.example(b));
        }
        for b in boxes.iter().filter(|b| b[1] == "EDT" && b[2] == profile) {
            verify(&format!("R10.{}", b[0]), "BLOCK", || set.boxes(b));
        }
        for p in plans.iter().filter(|p| p[1] == "EDT" && p[2] == profile) {
            verify(&format!("R10.{}", p[0]), "BLOCK", || set.plan(p));
        }
        for c in cuts.iter().filter(|c| c[1] == "EDT" && c[2] == profile) {
            verify(&format!("R10.{}", c[0]), "BLOCK", || set.cut(c));
        }
        finish();
    }
}
