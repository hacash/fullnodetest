//! SHARED.md. Full signed histories on the exact integer boundary points.
//! Source intervals describe a single transaction. A prefix becomes durable
//! only after the enclosing block succeeds. Keep provisional and confirmed
//! accounting separate even if their physical contract fields coincide.
use crate::{meter, s::*};
use base::{CoreStateRead, corestate::HacReconciliation};
use field::{Address, Encode};
use protocol::transfer::TransferHacTo;
use std::collections::{BTreeMap, BTreeSet};
use sys::Account;
use vmwire::rt::Bytecode;

type Row = Vec<&'static str>;
type Key = &'static str;
const DONOR: i64 = 200_000_000;
const LARGE: i64 = 40_000_000_000;
const FEE: i64 = 10_000;
const GAS: i64 = 500;
const AWARD: i64 = 800_000_000;
fn reserve(m: u8) -> i64 {
    match m {
        57 => 3_263_500,
        58 => 3_492_000,
        99 => 55_955_500,
        _ => unreachable!(),
    }
}
fn n(v: &str) -> i64 {
    v.parse().unwrap()
}
fn tables(s: Key) -> impl Iterator<Item = Row> {
    s.lines().skip(1).map(|x| x.split('\t').collect())
}
fn cost(r: &Row) -> [i64; 4] {
    std::array::from_fn(|i| n(r[8 + i]))
}
fn credit(a: &Account, b: Address, amount: i64, j: usize) -> Tx {
    assert!(amount > 0);
    signed(
        3,
        &[a],
        &[],
        zhu(FEE as u64),
        57,
        NOW - 820 + j as u64,
        vec![Act::TransferHacTo(TransferHacTo::new(
            b.into(),
            zhu(amount as u64),
        ))],
    )
}
fn expected_reason(stop: &str) -> &str {
    match stop {
        "RESERVE" | "Edit.funds" => "insufficient",
        "Select.min1" => "action ast select must succeed at least 1",
        "W.lookup" => "p2sh '",
        "D.status" => ".Deferred return error code 1",
        "Change.short" => ".Change return error code 1",
        "Main3.floor" | "Main3.proof" | "Main.mismatch" => "main call return error code 1",
        _ => panic!("unknown stopping point {stop}"),
    }
}
struct Scenario<'a> {
    chain: &'a Chain,
    seed: &'a Snap,
    payer: &'a Account,
    donor: Account,
    auditor: Account,
    independent: Chain,
    business: BTreeMap<(usize, u8), Tx>,
    local: BTreeMap<Key, &'a Row>,
    check: &'a dyn Fn(&Snap, Option<&Row>),
    trace: &'a dyn Fn(&Row, u64, &meter::Report),
}
#[derive(Clone, Default)]
struct Ledger {
    p: i64,
    d: i64,
    fees: i64,
    used: i64,
    edits: i64,
    blocks: i64,
    count: usize,
    retained: Vec<(usize, u64)>,
}
struct Vector {
    meters: Vec<u8>,
    path: Vec<Key>,
    opening: i64,
    donor: i64,
    between: Vec<Vec<i64>>,
}
impl Scenario<'_> {
    // Query all three exact balances from a distinct subsequent author and
    // fee payer so neither the new miner's reward nor escrow masks an error.
    fn witness(&self, head: &Snap, state: &Ledger) {
        use Bytecode::*;
        let mut code = vec![];
        for (who, amount) in [
            (addr(self.payer), state.p),
            (addr(&self.donor), state.d),
            (self.chain.miner, state.blocks * AWARD + state.fees),
        ] {
            code.extend([PBUF as u8, 22]);
            code.extend(who.encode());
            code.extend([1, ACTVIEW as u8, 3, PBUF as u8, 8]);
            code.extend(amount.to_be_bytes());
            code.extend([CU64 as u8, EQ as u8, AST as u8]);
        }
        code.push(END as u8);
        let tx = signed(
            3,
            &[&self.auditor],
            &[],
            zhu(10_000),
            57,
            NOW - 910,
            vec![maincall(code)],
        );
        self.independent
            .block(head, &[tx])
            .expect("sponsored post-state witness");
    }
    fn execute(&self, v: &Vector, cuts: &str, probe: bool) -> Ledger {
        let p = addr(self.payer);
        let d = addr(&self.donor);
        let mut head = fund(
            &fund(&fund(self.seed, p, v.opening as u64), d, v.donor as u64),
            addr(&self.auditor),
            100_000_000,
        );
        assert_eq!(head.bind().height, 899_999);
        assert_eq!(zbal(&head, self.chain.miner), 0);
        let original = HacReconciliation::read(&reader(&head)).unwrap();
        let mut txs = vec![];
        let mut grants = vec![];
        for (i, &m) in v.meters.iter().enumerate() {
            if i > 0 {
                for &g in &v.between[i - 1] {
                    let tx = if g > 0 {
                        credit(&self.donor, p, g, txs.len())
                    } else {
                        credit(self.payer, d, -g, txs.len())
                    };
                    txs.push(tx);
                    grants.push(g);
                }
            }
            txs.push(self.business[&(i + 1, m)].clone());
            grants.push(0);
        }
        assert_eq!(txs.len(), cuts.len() + 1);
        for tx in &txs {
            assert!(
                CoreStateRead::wrap(&reader(&head))
                    .tx_exist(&tx.id())
                    .unwrap()
                    .is_none()
            )
        }
        let mut state = Ledger {
            p: v.opening,
            d: v.donor,
            ..Default::default()
        };
        let mut lo = 0;
        let mut seen = vec![];
        let mut error = None;
        for (i, bit) in cuts.bytes().chain([b'C']).enumerate() {
            if bit == b'J' {
                continue;
            }
            assert_eq!(bit, b'C');
            let block = &txs[lo..=i];
            let out = self.chain.execute(&head, block);
            let mut next = state.clone();
            let mut charges = vec![];
            for (k, &gift) in grants[lo..=i].iter().enumerate() {
                let report = meter::trace(self.chain, &head, block, k);
                let mut stop = "-";
                let mut want = [0i64; 4];
                if gift != 0 {
                    next.p += gift - i64::from(gift < 0) * FEE;
                    next.d -= gift + i64::from(gift > 0) * FEE;
                } else {
                    let j = next.count;
                    let y = next.p - reserve(v.meters[j]);
                    let id = v.path[j];
                    seen.push((id, y));
                    if y < 0 {
                        assert_eq!(id, "RESERVE");
                        stop = "RESERVE";
                    } else {
                        let r = self.local[id];
                        assert_eq!(n(r[2]), (j + 1) as i64);
                        assert!((n(r[4])..=n(r[5])).contains(&y));
                        assert_eq!(
                            r[3],
                            if j == 0 {
                                "ROOT"
                            } else {
                                self.local[v.path[j - 1]][14]
                            }
                        );
                        (self.trace)(r, y as u64, &report);
                        stop = r[7];
                        assert_eq!(r[6] == "REJECT", stop != "-");
                        want = cost(r);
                        let amount = n(r[12]);
                        next.edits += (-amount).max(0);
                        next.p += amount - FEE - GAS * want.iter().sum::<i64>();
                        next.count += 1;
                    }
                }
                assert_eq!(report.cost, want);
                assert_eq!(report.rebate, 0);
                if stop != "-" {
                    let msg = expected_reason(stop);
                    assert!(
                        report.error.as_ref().unwrap().msg.contains(msg),
                        "{stop} {:?}",
                        report.error
                    );
                    error = Some(stop);
                    break;
                }
                assert!(report.error.is_none(), "{:?}", report.error);
                charges.push(report.used());
                next.fees += FEE;
                next.used += report.used();
                next.retained.push((lo + k, head.bind().height + 1));
            }
            if let Some(stop) = error {
                let message = out.err().expect("candidate must fail");
                assert!(message.contains(expected_reason(stop)), "{stop} {message}");
                break;
            }
            let out = out.unwrap();
            for (r, used) in out.step.receipts().unwrap().transactions[1..]
                .iter()
                .zip(&charges)
            {
                assert_eq!((r.gas_used, r.gas_charged), (*used, *used));
            }
            next.blocks += 1;
            head = out.snapshot;
            state = next;
            self.check_head(&head, &state, &original, v);
            lo = i + 1;
        }
        assert_eq!(seen.len(), v.path.len());
        assert_eq!(error.is_none(), state.count == v.meters.len());
        self.check_head(&head, &state, &original, v);
        let view = reader(&head);
        for (index, tx) in txs.iter().enumerate() {
            let actual = CoreStateRead::wrap(&view)
                .tx_exist(&tx.id())
                .unwrap()
                .map(|h| h.uint());
            assert_eq!(
                actual,
                state
                    .retained
                    .iter()
                    .find(|(i, _)| *i == index)
                    .map(|&(_, h)| h)
            );
        }
        note(format!(
            "x={} cuts={cuts} moves={:?} live={seen:?} stop={error:?} kept={:?} P={} D={} M={} U={}",
            v.opening,
            v.between,
            state.retained,
            state.p,
            state.d,
            state.blocks * AWARD + state.fees,
            state.used
        ));
        if probe {
            self.witness(&head, &state)
        }
        state
    }
    fn check_head(&self, p: &Snap, s: &Ledger, recon: &HacReconciliation, v: &Vector) {
        assert_eq!(p.bind().height, 899_999 + s.blocks as u64);
        assert_eq!(zbal(p, addr(self.payer)) as i64, s.p);
        assert_eq!(zbal(p, addr(&self.donor)) as i64, s.d);
        assert_eq!(zbal(p, self.chain.miner) as i64, AWARD * s.blocks + s.fees);
        let mut expected = recon.clone();
        expected.protocol_burn = recon
            .protocol_burn
            .add_exact(&zhu((s.edits + GAS * s.used) as u64))
            .unwrap();
        assert_eq!(HacReconciliation::read(&reader(p)).unwrap(), expected);
        (self.check)(p, s.count.checked_sub(1).map(|j| self.local[v.path[j]]))
    }

    fn route(&self, r: &Row, high: bool) {
        let path = r[3].split('>').collect::<Vec<_>>();
        let mut p = reserve(57) + n(self.local[path[0]][4 + usize::from(high)]);
        let mut v = Vector {
            opening: p,
            meters: vec![57; path.len()],
            path,
            donor: LARGE,
            between: vec![],
        };
        let mut cuts = String::new();
        let mut movements = vec![];
        for (j, id) in v.path.iter().enumerate() {
            let local = self.local[id];
            let goal = reserve(57) + n(local[4 + usize::from(high)]);
            if j > 0 {
                let diff = goal - p;
                let moves = if diff > 0 {
                    vec![diff]
                } else if diff == 0 {
                    vec![]
                } else if diff < -FEE {
                    vec![diff + FEE]
                } else {
                    vec![FEE + 1, diff - 1]
                };
                cuts.push('C');
                cuts.push_str(&"J".repeat(moves.len()));
                movements.push(if moves.is_empty() {
                    "=".into()
                } else {
                    moves
                        .iter()
                        .map(|x| format!("{x:+}"))
                        .collect::<Vec<_>>()
                        .join("/")
                });
                v.between.push(moves);
            }
            p = goal - FEE - GAS * cost(local).iter().sum::<i64>() + n(local[12]);
        }
        let x = self.execute(&v, &cuts, true);
        if !high {
            assert_eq!(
                if movements.is_empty() {
                    "none".into()
                } else {
                    movements.join(">")
                },
                r[15]
            );
            assert_eq!(x.count as i64, n(r[16]));
            assert_eq!(899_999 + x.blocks, n(r[17]));
            assert_eq!(x.p, n(r[19]));
            assert_eq!(x.d, n(r[20]));
            assert_eq!(x.blocks * AWARD + x.fees, n(r[21]));
            assert_eq!(GAS * x.used, n(r[22]));
            assert_eq!(x.fees, n(r[23]));
        }
    }
    fn span(&self, r: &Row, all: bool) {
        let meters = r[3]
            .split('-')
            .map(|v| v.parse::<u8>().unwrap())
            .collect::<Vec<_>>();
        let path = r[12].split('>').collect::<Vec<_>>();
        let l = n(r[4]);
        let h = n(r[5]);
        let d = n(r[6]);
        let f = n(r[7]);
        for positive in [false, true] {
            let min = n(r[8]).max(i64::from(positive));
            let max = if positive { n(r[9]) } else { 0 };
            if min > max {
                continue;
            }
            // Every vertex of the integer rectangle clipped by the two
            // diagonal credit bounds. No floating-point intersections.
            let mut points = BTreeSet::new();
            for g in [min, max, d - l, d - h, f - l, f - h] {
                if (min..=max).contains(&g) {
                    for x in [l.max(d - g), h.min(f - g)] {
                        assert!((l..=h).contains(&x) && (d..=f).contains(&(x + g)));
                        points.insert((g, x));
                    }
                }
            }
            for (g, x) in points {
                let mut between = vec![vec![]; meters.len() - 1];
                if g != 0 {
                    between[0].push(g)
                }
                let cuts = meters.len() - 1 + usize::from(positive);
                let v = Vector {
                    meters: meters.clone(),
                    path: path.clone(),
                    opening: x,
                    donor: DONOR,
                    between,
                };
                for mask in 0..1 << cuts {
                    let order = (0..cuts)
                        .map(|i| if mask & (1 << i) == 0 { 'J' } else { 'C' })
                        .collect::<String>();
                    let id = format!(
                        "{}.{}.{x}.{g}.{order}",
                        if all { "R12" } else { "SAMPLE.R12" },
                        r[0]
                    );
                    verify(&id, "BLOCK", || {
                        self.execute(&v, &order, mask == 0);
                    });
                }
            }
        }
    }
}

pub fn run(
    topic: Key,
    profile: Key,
    chain: &Chain,
    seed: &Snap,
    payer: &Account,
    rows: &[Row],
    make: impl Fn(usize, u8) -> Tx,
    check: impl Fn(&Snap, Option<&Row>),
    trace: impl Fn(&Row, u64, &meter::Report),
    all: bool,
) {
    let local = rows
        .iter()
        .filter(|r| r[1] == profile)
        .map(|r| (r[0], r))
        .collect::<BTreeMap<_, _>>();
    let width = local.values().map(|r| n(r[2]) as usize).max().unwrap();
    let mut business = BTreeMap::new();
    for i in 1..=width {
        for m in [57, 58, 99] {
            business.insert((i, m), make(i, m));
        }
    }
    let scene = Scenario {
        chain,
        seed,
        payer,
        local,
        business,
        check: &check,
        trace: &trace,
        donor: account("shared-state donor"),
        auditor: account("shared-state auditor"),
        independent: Chain::new(addr(&account("other miner"))),
    };
    let select = |row: &Row| row[1] == topic && row[2] == profile;
    let data = include_str!("../../semantics/review/routes-12.tsv");
    let routes = tables(data).filter(select).collect::<Vec<_>>();
    for (i, r) in routes.iter().enumerate() {
        if !all && i != 0 && i + 1 != routes.len() && i != routes.len() / 2 {
            continue;
        }
        for high in [false, true] {
            let id = format!(
                "{}.{}.{}",
                if all { "R12" } else { "SAMPLE.R12" },
                r[0],
                if high { "high" } else { "low" }
            );
            verify(&id, "BLOCK", || scene.route(r, high))
        }
    }
    finish();
    let data = include_str!("../../semantics/review/paths-12.tsv");
    for (i, r) in tables(data).filter(select).enumerate() {
        if all || i == 0 {
            scene.span(&r, all)
        }
        if i % 50 == 0 {
            finish()
        }
    }
    finish()
}
