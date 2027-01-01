//! ORDER8. Execute all four placements of every ordered word.
//! Fixed timestamps keep repeated requests distinct. Exactly the same
//! signed bodies apply to every cut from the same immutable source.
//! Compare each batch to the corresponding singleton controls. Only
//! issuance and inclusion heights may change in the business database.
use super::*;
use base::{
    CoreStateRead,
    corestate::{HacReconciliation, balance_key},
};
use engine::receipts::TxReceipt;
use field::BlockHeight;
use std::collections::BTreeMap;

type Row = Vec<&'static str>;
type Name = &'static str;
const FEE: u64 = 10_000;
const MEI: u64 = 100_000_000;
fn rows(s: &'static str) -> Vec<Row> {
    s.lines()
        .skip(1)
        .map(|line| line.split('\t').collect())
        .collect()
}
fn table(prefix: &str) -> (&'static str, &'static str) {
    macro_rules! src {
        ($n:literal) => {
            (
                include_str!(concat!("../../semantics/hvm/", $n, "-nodes.tsv")),
                include_str!(concat!("../../semantics/hvm/", $n, "-edges.tsv")),
            )
        };
    }
    match prefix {
        "UPR" => src!("upgrade"),
        "ATM" => src!("atomic"),
        "TRI" => src!("triple"),
        "PEN" => src!("pending"),
        _ => unreachable!(),
    }
}
fn index(p: &Snap, tx: &Tx) -> Option<u64> {
    CoreStateRead::wrap(&reader(p))
        .tx_exist(&tx.id())
        .unwrap()
        .map(|h| h.uint())
}
fn check_transfer(
    parent: &Snap,
    next: &Snap,
    miner: Address,
    payer: Address,
    fallback: Option<Address>,
    delta: u64,
    receipt: &TxReceipt,
    tx: &Tx,
) {
    use base::types::TxProtocol;
    let update = match tx.tx().actions() {
        [Act::ContractUpdate(edit)] => edit.protocol_cost.to_zhu_u64_exact().unwrap(),
        _ => 0,
    };
    let burnt = update + 500 * u64::try_from(receipt.gas_charged).unwrap();
    assert_eq!(zbal(parent, payer) - zbal(next, payer), FEE + burnt + delta);
    if let Some(f) = fallback {
        assert_eq!(zbal(next, f) - zbal(parent, f), delta)
    }
    assert_eq!(zbal(next, miner) - zbal(parent, miner), 8 * MEI + FEE);
    let mut totals = HacReconciliation::read(&reader(parent)).unwrap();
    totals.protocol_burn = totals.protocol_burn.add_exact(&zhu(burnt)).unwrap();
    assert_eq!(HacReconciliation::read(&reader(next)).unwrap(), totals);
}
fn compare_storage(head: &Snap, reference: &Snap, miner: Address, txs: &[Tx], assigned: &[u64]) {
    let mut expected = publication::materialize(reference);
    let less = reference.bind().height - head.bind().height;
    let mut author = CoreStateRead::wrap(&reader(reference))
        .balance(&miner)
        .unwrap()
        .unwrap();
    author.hacash = zhu(zbal(reference, miner) - less * 8 * MEI);
    expected.insert(balance_key(&miner).to_vec(), author.encode());
    // The singletons include the same transactions at consecutive heights.
    assert_eq!(assigned.len(), txs.len());
    for (i, tx) in txs.iter().enumerate() {
        assert_eq!(index(head, tx), Some(assigned[i]));
        let key = [&[0x0a][..], tx.id().as_ref()].concat();
        let ref_height =
            BlockHeight::from(reference.bind().height - txs.len() as u64 + i as u64 + 1);
        assert_eq!(
            expected.insert(key, BlockHeight::from(assigned[i]).encode()),
            Some(ref_height.encode())
        );
    }
    let actual = publication::materialize(head);
    if actual != expected {
        for k in actual.keys().chain(expected.keys()) {
            assert_eq!(
                actual.get(k),
                expected.get(k),
                "cut changed key {}",
                hex::encode(k)
            )
        }
    }
}

struct Prefix {
    head: Snap,
    receipt: TxReceipt,
}
struct Profile<'a> {
    chain: &'a Chain,
    payer: Address,
    beneficiary: Option<Address>,
    nodes: BTreeMap<Name, Row>,
    moves: BTreeMap<(Name, Name), Row>,
    prepared: BTreeMap<Name, [Tx; 3]>,
    typ: Name,
    check: &'a dyn Fn(&Snap, &Row),
}
impl Profile<'_> {
    fn word(&self, root: &Snap, source: Name, ops: [Name; 3]) {
        let chain = self.chain;
        let txs: [Tx; 3] = std::array::from_fn(|i| self.prepared[ops[i]][i].clone());
        let mut state = source;
        let mut successful = Vec::new();
        let mut visited = vec![state];
        let mut reason = None;
        let mut edges = Vec::new();
        assert!(txs.iter().all(|t| index(root, t).is_none()));
        assert!(
            txs[0].id() != txs[1].id() && txs[1].id() != txs[2].id() && txs[2].id() != txs[0].id()
        );
        for (op, tx) in ops.iter().zip(&txs) {
            let e = &self.moves[&(state, *op)];
            edges.push(e[0]);
            let p = successful.last().map_or(root, |z: &Prefix| &z.head);
            let out = chain.execute(p, std::slice::from_ref(tx));
            if e[4] == "REJECT" {
                assert_eq!(e[3], state);
                reason = Some(out.err().expect("rejection at isolated transaction"));
                break;
            }
            let out = out.unwrap();
            state = e[3];
            visited.push(state);
            (self.check)(&out.snapshot, &self.nodes[state]);
            let receipt = out.step.receipts().unwrap().transactions[1].clone();
            let fallback = match self.typ {
                "UPR" => 0,
                "TRI" | "PEN" => e[19].parse().unwrap(),
                "ATM" => e[15].parse().unwrap(),
                _ => unreachable!(),
            };
            check_transfer(
                p,
                &out.snapshot,
                chain.miner,
                self.payer,
                self.beneficiary,
                fallback,
                &receipt,
                tx,
            );
            successful.push(Prefix {
                head: out.snapshot,
                receipt,
            });
        }
        let n = successful.len();
        note(format!("edges={} singletons={n}", edges.join(",")));
        let mut tips = [source; 4];
        tips[3] = visited[n];
        for (cut, ends) in [[3, 0], [2, 3], [1, 3]].into_iter().enumerate() {
            let mut p = root.clone();
            let mut assigned = Vec::new();
            let mut first = 0;
            for hi in ends.into_iter().take_while(|&end| end != 0) {
                let out = chain.execute(&p, &txs[first..hi]);
                if hi > n {
                    let err = out.err().expect("missing batch refusal");
                    assert_eq!(
                        err,
                        reason.as_ref().unwrap().as_str(),
                        "different failure for same request"
                    );
                    for t in &txs[first..] {
                        assert_eq!(index(&p, t), None)
                    }
                    break;
                }
                let out = out.unwrap();
                let rows = &out.step.receipts().unwrap().transactions;
                for (i, indexed) in (first..hi).enumerate() {
                    assert_eq!(
                        rows[i + 1],
                        successful[indexed].receipt,
                        "wrong request effect"
                    );
                    assigned.push(p.bind().height + 1);
                }
                compare_storage(
                    &out.snapshot,
                    &successful[hi - 1].head,
                    chain.miner,
                    &txs[..hi],
                    &assigned,
                );
                (self.check)(&out.snapshot, &self.nodes[visited[hi]]);
                first = hi;
                p = out.snapshot;
            }
            let published = match (cut, n) {
                (_, 3) => 3,
                (1, 2) => 2,
                (2, 1 | 2) => 1,
                _ => 0,
            };
            assert_eq!(first, published);
            assert_eq!(
                p.bind().height - root.bind().height,
                if first == 0 {
                    0
                } else if cut != 0 && n == 3 {
                    2
                } else {
                    1
                }
            );
            tips[cut] = visited[first];
        }
        note(format!("cuts=00,01,10,11 tips={}", tips.join(",")));
    }
}

pub fn survey(
    typ: Name,
    profile: Name,
    chain: &Chain,
    start: &Snap,
    payer: Address,
    beneficiary: Option<Address>,
    make: impl Fn(Name, u64) -> Tx,
    check: impl Fn(&Snap, &Row),
    mode: Mode,
) {
    let all = matches!(
        mode,
        Mode::Triples(true) | Mode::Widths { sample: false, .. }
    );
    let (node_data, edge_data) = table(typ);
    let nodes: BTreeMap<_, _> = rows(node_data)
        .into_iter()
        .filter(|r| r[1] == profile)
        .map(|r| (r[0], r))
        .collect();
    let first = nodes.values().find(|r| r[2] == "1").unwrap()[0];
    let moves: BTreeMap<_, _> = rows(edge_data)
        .into_iter()
        .filter(|r| nodes.contains_key(r[1]))
        .map(|r| ((r[1], r[2]), r))
        .collect();
    let ops = moves
        .keys()
        .filter(|(x, _)| *x == first)
        .map(|(_, op)| *op)
        .collect::<Vec<_>>();
    assert_eq!(ops.len(), if typ == "TRI" { 6 } else { 8 });
    assert_eq!(moves.len(), nodes.len() * ops.len());
    let prepared = ops
        .iter()
        .map(|&k| (k, std::array::from_fn(|i| make(k, 24 + i as u64))))
        .collect();
    let world = Profile {
        chain,
        payer,
        beneficiary,
        nodes,
        moves,
        prepared,
        typ,
        check: &check,
    };
    for row in world.nodes.values() {
        let source = row[0];
        if !all && source != first {
            continue;
        }
        if let Mode::Widths {
            sample: false,
            lane,
            lanes,
        } = mode
        {
            let rank = source.split_once('-').unwrap().1.parse::<usize>().unwrap();
            if (rank - 1) % lanes != lane {
                continue;
            }
        }
        let mut p = start.clone();
        let mut at = first;
        for (i, op) in row[3].split(',').filter(|op| *op != "-").enumerate() {
            assert!(i < 16);
            let e = &world.moves[&(at, op)];
            assert_eq!(e[4], "ACCEPT");
            p = chain.block(&p, &[make(op, 6 + i as u64)]).unwrap();
            at = e[3];
            check(&p, &world.nodes[at]);
        }
        assert_eq!(source, at);
        check(&p, row);
        if let Mode::Widths { sample, .. } = mode {
            WidthTree::visit(&world, &p, source, &ops, sample, &make);
            finish();
            continue;
        }
        for &a in &ops {
            for &b in &ops {
                for &c in &ops {
                    if !all && (b != a || c != ops[1]) {
                        continue;
                    }
                    let id = format!(
                        "{}.{source}.{a}.{b}.{c}",
                        if all { "L8" } else { "SAMPLE.L8" }
                    );
                    verify(&id, "BLOCK", || world.word(&p, source, [a, b, c]));
                }
            }
        }
        finish()
    }
}

#[derive(Clone, Copy)]
pub enum Mode {
    Triples(bool),
    Widths {
        sample: bool,
        lane: usize,
        lanes: usize,
    },
}

#[derive(Clone)]
struct Path {
    visits: Vec<Name>,
    edges: Vec<Name>,
    receipts: Vec<TxReceipt>,
    refusal: Option<String>,
    head: Snap,
}

impl Profile<'_> {
    fn extend(&self, prev: &Path, op: Name, tx: &Tx) -> Path {
        let mut path = prev.clone();
        if path.refusal.is_some() {
            return path;
        }
        let here = *path.visits.last().unwrap();
        let edge = &self.moves[&(here, op)];
        path.edges.push(edge[0]);
        let observed = self.chain.execute(&prev.head, std::slice::from_ref(tx));
        if edge[4] == "REJECT" {
            assert_eq!(edge[3], here);
            path.refusal = Some(observed.err().expect("missing prefix refusal"));
        } else {
            assert_eq!(edge[4], "ACCEPT");
            let out = observed.unwrap();
            let receipt = out.step.receipts().unwrap().transactions[1].clone();
            let fallback = match self.typ {
                "UPR" => 0,
                "TRI" | "PEN" => edge[19].parse().unwrap(),
                "ATM" => edge[15].parse().unwrap(),
                _ => unreachable!(),
            };
            check_transfer(
                &prev.head,
                &out.snapshot,
                self.chain.miner,
                self.payer,
                self.beneficiary,
                fallback,
                &receipt,
                tx,
            );
            (self.check)(&out.snapshot, &self.nodes[edge[3]]);
            path.head = out.snapshot;
            path.visits.push(edge[3]);
            path.receipts.push(receipt);
        }
        path
    }

    fn wider(&self, tree: &WidthTree, prev: &Path, ops: &mut Vec<Name>, txs: &mut Vec<Tx>) {
        for (&op, tx) in &tree.bodies {
            if ops.contains(&op) {
                continue;
            }
            let safe = ops.iter().all(|other| tree.pairs[&(*other, op)]);
            // Both directions of every pair, then every qualified permutation.
            if ops.len() >= 2 && !safe {
                continue;
            }
            ops.push(op);
            txs.push(tx.clone());
            let mut next = None;
            let source = prev.visits[0];
            let id = format!(
                "{}W8.{source}.{}",
                if tree.sample { "SAMPLE." } else { "" },
                ops.join(".")
            );
            verify(&id, "BLOCK", || {
                let path = self.extend(prev, op, tx);
                let n = path.receipts.len();
                if txs.len() > 1 {
                    let batch = self.chain.execute(tree.root, txs);
                    if let Some(reason) = &path.refusal {
                        assert_eq!(
                            batch.err().unwrap(),
                            *reason,
                            "joined failure must match its earliest prefix"
                        );
                        for t in txs.iter() {
                            assert_eq!(index(tree.root, t), None)
                        }
                    } else {
                        let out = batch.unwrap();
                        let receipts = &out.step.receipts().unwrap().transactions;
                        assert_eq!(&receipts[1..], path.receipts.as_slice(), "joined receipts");
                        compare_storage(
                            &out.snapshot,
                            &path.head,
                            self.chain.miner,
                            txs,
                            &vec![tree.root.bind().height + 1; n],
                        );
                        (self.check)(&out.snapshot, &self.nodes[path.visits.last().unwrap()]);
                    }
                }
                note(format!(
                    "edges={} successful={n} qualified={} tips={},{}",
                    path.edges.join(","),
                    u8::from(safe),
                    if path.refusal.is_some() {
                        source
                    } else {
                        path.visits.last().unwrap()
                    },
                    path.visits.last().unwrap()
                ));
                next = Some(path);
            });
            if safe
                && let Some(path) = next
                && (!tree.sample || ops.len() < 4)
            {
                self.wider(tree, &path, ops, txs);
            }
            ops.pop();
            txs.pop();
        }
    }
}

struct WidthTree<'a> {
    root: &'a Snap,
    pairs: BTreeMap<(Name, Name), bool>,
    bodies: BTreeMap<Name, Tx>,
    sample: bool,
}
impl<'a> WidthTree<'a> {
    fn visit(
        world: &Profile,
        root: &'a Snap,
        source: Name,
        ops: &[Name],
        sample: bool,
        make: &dyn Fn(Name, u64) -> Tx,
    ) {
        let mut pairs = BTreeMap::new();
        for line in include_str!("../../semantics/review/orders-08.tsv")
            .lines()
            .skip(1)
        {
            if !line.contains(source) {
                continue;
            }
            let row = line.split('\t').collect::<Row>();
            if row[3] != source {
                continue;
            }
            for p in [(row[4], row[5]), (row[5], row[4])] {
                assert!(pairs.insert(p, row[13] == "1").is_none());
            }
        }
        assert_eq!(pairs.len(), ops.len() * (ops.len() - 1));
        let bodies: BTreeMap<_, _> = ops
            .iter()
            .enumerate()
            .map(|(i, &op)| (op, make(op, 40 + i as u64)))
            .collect();
        let mut ids = std::collections::BTreeSet::new();
        for t in bodies.values() {
            assert!(ids.insert(hex::encode(t.id().as_ref())));
            assert_eq!(index(root, t), None)
        }
        let tree = Self {
            root,
            pairs,
            bodies,
            sample,
        };
        let seed = Path {
            visits: vec![source],
            edges: vec![],
            receipts: vec![],
            refusal: None,
            head: root.clone(),
        };
        world.wider(&tree, &seed, &mut vec![], &mut vec![]);
    }
}
