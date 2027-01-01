//! Independent bindings of AST.md, including intermediate gas and transfer paths.
use crate::{common::*, meter, s::*};
use base::{CoreStateRead, corestate::balance_key};
use field::{Address, Amount, Balance, SatoshiAuto};
use protocol::receipt::EventData;
use vmwire::rt::{Bytecode::*, ContractAbstCallList, ContractEdit};
macro_rules! bc{($($x:expr),* $(,)?)=>{vec![$($x as u8),*]}}
fn choices(b: &Book, k: usize, d: Address) -> Vec<Act> {
    let p = |n| pay(b.bb, Amount::mei(n));
    let q = |n| pay(b.cc, Amount::mei(n));
    let l = |n| move_hac(b.bb, b.cc, Amount::mei(n));
    let f = |n| floor(b.bb, Amount::mei(n), 0);
    let t = || interval(H, H);
    let r = || interval(H + 1, 0);
    let x = || maincall(bc![P1, RET]);
    let m = || maincall(bc![PTRUE, RET]);
    let j = || pay(d, Amount::mei(2));
    let bad = || select(2, 1, vec![p(2), q(1)]);
    let first = |v| select(1, 1, v);
    let act = match k {
        1 => select(1, 2, vec![p(2), f(2), q(4)]),
        2 => select(1, 2, vec![f(2), p(2), q(4)]),
        3 | 4 => select(1, if k == 3 { 2 } else { 1 }, vec![p(2), x(), q(4)]),
        5 => select(0, 0, vec![p(2)]),
        6 => first(vec![bad(), q(4)]),
        7 => branch(t(), p(2), bad()),
        8 | 9 => first(vec![p(1); if k == 8 { 200 } else { 201 }]),
        10 => branch(p(2), l(2), q(4)),
        11 => branch(
            select(2, 2, vec![p(2), f(3)]),
            p(4),
            first(vec![f(1), q(3)]),
        ),
        12 => branch(select(0, 1, vec![r()]), p(2), q(3)),
        13 => first(vec![branch(p(2), f(3), q(3)), q(4)]),
        14 => branch(x(), p(2), q(3)),
        15 => select(2, 2, vec![select(2, 2, vec![p(1), p(2)]), f(4)]),
        16 | 17 => first(vec![
            select(2, 2, vec![r(), if k == 16 { x() } else { p(2) }]),
            q(3),
        ]),
        18 => select(2, 2, vec![allow(&[7]), t(), p(2)]),
        19 => first(vec![allow(&[]), p(2)]),
        20 => branch(interval(H + 1, H), p(2), q(3)),
        21 => branch(floor(b.bb, Amount::mei(2), 5), p(1), q(3)),
        22 => return vec![f(3), q(4)],
        23 | 24 => branch(t(), p(2), l(3)),
        25 => select(0, 0, vec![p(1), require(&[b.cc])]),
        26 => branch(t(), p(1), Act::EnvHeight(vmwire::envfunc::EnvHeight {})),
        27 => first(vec![t(), allow(&[0])]),
        28 => first(vec![t(), allow(&[0]), p(1)]),
        29 => select(0, 0, vec![]),
        30 | 31 => branch(t(), p(1), s11(wrap(q(2), k - 26))),
        32 => branch(m(), p(2), q(3)),
        33 => branch(maincall(bc![PFALSE, RET]), p(2), q(3)),
        34 | 35 => first(vec![j(), q(3)]),
        36 | 37 => first(vec![select(2, 2, vec![j(), r()]), q(3)]),
        38 | 39 => first(vec![r(), p(2)]),
        40 => first(vec![f(1), q(3)]),
        41 => first(vec![m(), q(3)]),
        42 => return vec![first(vec![j(), q(3)]), p(2)],
        43 => {
            let edit = ContractEdit {
                new_revision: 1u16.into(),
                abstcalls: ContractAbstCallList::from(vec![hook(65, bc![PFALSE, RET])]).unwrap(),
                ..Default::default()
            };
            return vec![
                t(),
                Act::ContractUpdate(vmwire::contract::ContractUpdate {
                    protocol_cost: Amount::mei(10),
                    address: d,
                    marks: Default::default(),
                    edit,
                }),
                s11(p(1)),
            ];
        }
        44 => s11(p(2)),
        _ => unreachable!(),
    };
    vec![act]
}
fn setup(b: &Book, k: usize) -> (Snap, Address, Vec<Act>) {
    let mut start = b.parent(H - 1);
    let mut prefix = vec![];
    if k == 21 {
        let mut bb = Balance::hac(Amount::mei(2));
        bb.satoshi = SatoshiAuto::from_satoshi(&4u64.into()).unwrap();
        return (put(&b.parent(H), b.bb, bb), b.cc, prefix);
    }
    let mut hooks = vec![];
    let body = match k {
        34 => bc![PTRUE, RET],
        35 => bc![P1, RET],
        36 | 37 | 42 => {
            hooks.push(hook(50, bc![PTRUE, RET]));
            let mut code = vec![];
            if k == 37 {
                let old = image(vec![
                    hook(50, bc![PBUF, 1, b'x', GGET, P3, EQ, AST, P0, RET]),
                    hook(
                        65,
                        bc![PBUF, 1, b'x', P3, GPUT, PNIL, NTCTL, 1, POP, P0, RET],
                    ),
                ]);
                let (fresh, old_id) = b.install(&b.parent(H - 2), 800, &old);
                start = fresh;
                prefix.push(pay(old_id, zhu(1)));
            }
            if k == 36 || k == 37 {
                code.extend(bc![PBUF, 1, b'x', PU8, 7, GPUT]);
                if k == 36 {
                    code.extend(bc![PBUF, 1, b'l', PBUF, 7, 1, 2, 3, 4, 5, 6, 7, LOG1]);
                }
            }
            code.extend(bc![PNIL, NTCTL, 1, POP, P0, RET]);
            code
        }
        43 => {
            hooks.push(hook(1, bc![P0, RET]));
            bc![P0, RET]
        }
        _ => return (b.parent(H), b.cc, prefix),
    };
    hooks.push(hook(65, body));
    let (p, d) = b.install(&start, k as u32, &image(hooks));
    (p, d, prefix)
}
fn reason(k: usize) -> &'static str {
    match k {
        3 | 14 | 16 | 35 => "return|exit|non-zero",
        6 => "max cannot be less",
        9 => "num cannot exceed",
        15 => "must succeed at least 2",
        19 => "at least one chain",
        20 => "cannot exceed right height",
        22 => "lower than floor",
        23 => "sign",
        25 | 26 => "origin|scope|allowed|ast|top|call",
        27 => "guard",
        31 => "depth",
        42 => "defer|revert",
        43 => "guard|alone|only",
        44 => "requires tx type",
        _ => panic!("no failure reason for {k}"),
    }
}
fn gas_and_close(k: usize) -> (i64, u64, u64, u64) {
    // Child attempts, A net outgoing HAC, closing B and C in whole HAC.
    match k {
        1 => (2, 2, 2, 0),
        2 => (3, 6, 2, 4),
        3 => (2, 0, 0, 0),
        4 => (1, 2, 2, 0),
        5 => (0, 0, 0, 0),
        6 => (1, 0, 0, 0),
        7 => (4, 2, 2, 0),
        8 => (1, 1, 1, 0),
        10 => (4, 2, 0, 2),
        11 => (6, 3, 0, 3),
        12 => (4, 2, 2, 0),
        13 => (6, 4, 0, 4),
        14 => (2, 0, 0, 0),
        15 => (4, 0, 0, 0),
        16 => (3, 0, 0, 0),
        17 => (4, 3, 0, 3),
        18 => (3, 2, 2, 0),
        19 => (1, 0, 0, 0),
        20 => (2, 0, 0, 0),
        21 => (4, 3, 2, 3),
        24 => (4, 2, 2, 0),
        28 => (1, 0, 0, 0),
        30 => (4, 1, 1, 0),
        32 => (4, 3, 0, 3),
        33 => (4, 2, 2, 0),
        34 => (2, 3, 0, 3),
        35 => (1, 0, 0, 0),
        36 | 37 => (4, 3, 0, 3),
        42 => (1, 0, 0, 0),
        9 | 22 | 23 | 25..=27 | 29 | 31 | 43 | 44 => (0, 0, 0, 0),
        _ => unreachable!(),
    }
}
fn run(b: &Book, k: usize, expected: &str) {
    let (p, d, mut actions) = setup(b, k);
    actions.extend(choices(b, k, d));
    let mut keys = vec![&b.a];
    if [10, 24].contains(&k) {
        keys.push(&b.b);
    }
    if k == 25 {
        keys.push(&b.c);
    }
    let ty = if k == 44 { 2 } else { 3 };
    let saved = actions.clone();
    let tx = signed(
        ty,
        &keys,
        &[],
        zhu(1),
        if ty == 3 { 72 } else { 0 },
        NOW - 10,
        actions,
    );
    if k == 37 {
        crate::local::rebate(b, &p, &tx, &saved[0], &pay(d, Amount::mei(2)));
    }
    let mut txs = vec![];
    if k == 22 {
        txs.push(signed(
            3,
            &[&b.a],
            &[],
            zhu(1),
            72,
            NOW - 20,
            vec![pay(b.bb, Amount::mei(2))],
        ));
    }
    txs.push(tx.clone());
    if matches!(k, 38 | 39) {
        return budget(b, &p, &tx, k);
    }
    if k == 40 {
        return read_fault(b, &p, &tx);
    }
    if k == 41 {
        return restore_fault(b, &p, &tx);
    }
    let (attempts, a, x, y) = gas_and_close(k);
    let result = b.chain.execute(&p, &txs);
    focal_block();
    let report = meter::trace(&b.chain, &p, &txs, txs.len() - 1);
    note(format!(
        "attempts={attempts} C/R/S/J={:?} credits={} frames={} exit={:?} diagnostic={:?}",
        report.cost,
        report.rebate,
        report.frames.len(),
        report.exit,
        report.error
    ));
    assert_eq!(report.cost[3], 40 * attempts, "consumed AST attempt gas");
    assert_eq!(
        !report.frames.is_empty(),
        matches!(k, 3 | 14 | 16 | 32..=37 | 42)
    );
    if expected == "REJECT" {
        failure(result, reason(k));
        for t in &txs {
            assert_eq!(index(&p, t), None)
        }
        assert_eq!(zbal(&p, b.aa), START);
        assert_eq!(zbal(&p, b.bb), 0);
        assert_eq!(zbal(&p, b.cc), 0);
        if k == 35 {
            assert_eq!(zbal(&p, d), 0);
        }
        controls(b, k, &p, d, &txs);
        return;
    }
    if expected == "OPEN" {
        incomplete("D01 governance decision outstanding. Both root-empty outcomes retained.");
        if result.is_err() {
            failure(result, "guard|leaf|empty");
            return;
        }
    }
    let o = result.unwrap();
    let out = &o.snapshot;
    let fees = o.step.receipts().unwrap();
    assert_eq!(fees.transactions[1].gas_used, report.used());
    assert_eq!(
        fees.transactions[1].gas_charged,
        report.used() - report.rebate
    );
    let burn = (report.used() - report.rebate) as u64 * 500;
    let aclose = START - a * ONE - burn - 1 - u64::from(k == 37);
    assert_eq!(zbal(out, b.aa), aclose);
    assert_eq!(zbal(out, b.bb), x * ONE);
    assert_eq!(zbal(out, b.cc), y * ONE);
    assert_eq!(zbal(out, b.mm), zbal(&p, b.mm) + 8 * ONE + 1);
    assert_eq!(
        recon(out).protocol_burn,
        recon(&p).protocol_burn.add_exact(&zhu(burn)).unwrap()
    );
    let ev = events(&o, 1);
    let paths: Vec<_> = ev
        .iter()
        .filter_map(|(p, e)| {
            if matches!(e, EventData::Transfer { .. }) {
                Some(p.clone())
            } else {
                None
            }
        })
        .collect();
    let expected_paths = match k {
        1 | 4 | 8 => vec![vec![0, 0]],
        2 => vec![vec![0, 1], vec![0, 2]],
        5 | 28 | 29 => vec![],
        7 | 12 | 24 | 30 | 33 => vec![vec![0, 1, 0]],
        10 => vec![vec![0, 0, 0], vec![0, 1, 0]],
        11 => vec![vec![0, 2, 1]],
        13 | 17 | 34 | 36 => vec![vec![0, 1]],
        18 => vec![vec![0, 2]],
        21 | 32 => vec![vec![0, 2, 0]],
        37 => vec![vec![0], vec![1, 1]],
        _ => unreachable!(),
    };
    assert_eq!(paths, expected_paths);
    assert!(!ev.iter().any(|(_, e)| matches!(e, EventData::Log(_))));
    if k == 21 {
        assert_eq!(bal(out, b.bb).satoshi.to_satoshi().uint(), 4);
    }
    if matches!(k, 34 | 36 | 37) {
        assert_eq!(zbal(out, d), 0);
    }
    b.exact(out, &[(b.aa, aclose), (b.bb, x * ONE), (b.cc, y * ONE)]);
    if k == 18 || k == 28 {
        let next = signed(3, &[&b.a], &[], zhu(1), 72, NOW - 3, choices(b, k, d));
        let result = b.chain.execute(out, &[next]);
        if k == 18 {
            failure(result, "must succeed");
        } else {
            let again = result.unwrap();
            assert!(
                events(&again, 1)
                    .iter()
                    .any(|(_, e)| matches!(e,EventData::AstSelect{selected,..} if selected==&[2]))
            );
        }
    }
    if matches!(k, 2 | 24 | 32) {
        let (owner, n) = if k == 24 { (&b.b, x) } else { (&b.c, y) };
        let transfer = signed(
            2,
            &[&b.witness, owner],
            &[],
            zhu(1),
            0,
            NOW - 40,
            vec![from(addr(owner), Amount::mei(n))],
        );
        let spent = b.chain.block(out, &[transfer]).unwrap();
        assert_eq!(zbal(&spent, addr(owner)), 0)
    }
    if k == 29 {
        failure(b.chain.block(out, &[tx]), "exist|duplicate");
    }
}
fn controls(b: &Book, k: usize, p: &Snap, d: Address, txs: &[Tx]) {
    let mut keys = vec![&b.a];
    let acts = match k {
        22 => {
            let child = b.chain.block(p, &txs[..1]).unwrap();
            assert_eq!(zbal(&child, b.bb), 2 * ONE);
            return;
        }
        23 => {
            keys.push(&b.b);
            choices(b, 24, d)
        }
        25 => {
            keys.push(&b.c);
            vec![
                require(&[b.cc]),
                select(0, 0, vec![pay(b.bb, Amount::mei(1))]),
            ]
        }
        26 => vec![branch(
            interval(H, H),
            pay(b.bb, Amount::mei(1)),
            interval(H, 0),
        )],
        27 => choices(b, 28, d),
        31 => choices(b, 30, d),
        44 => choices(b, 44, d),
        43 => choices(b, 43, d)[..2].to_vec(),
        _ => return,
    };
    let tx = signed(3, &keys, &[], zhu(1), 72, NOW - 10, acts);
    b.chain.block(p, &[tx]).expect("positive sibling");
}
fn budget(b: &Book, p: &Snap, tx: &Tx, k: usize) {
    let limit = if k == 38 { 79 } else { 80 };
    // m=1 buys 147. The 48-unit Main admission and two opcodes cost
    // 50 C in total, so charge exactly 97-limit R before the original S11.
    // This makes both abstract local budgets reachable on a signed block.
    let mut actions = vec![maincall(bc![BURN, 0, 97 - limit, END])];
    actions.extend(choices(b, k, b.cc));
    let actual = signed(3, &[&b.a], &[], zhu(1), 1, NOW - 7, actions);
    let out = b.chain.execute(p, std::slice::from_ref(&actual));
    focal_block();
    let tr = meter::trace(&b.chain, p, std::slice::from_ref(&actual), 0);
    assert_eq!(tr.cost, [50, 97 - limit, 0, if k == 38 { 40 } else { 80 }]);
    note(format!(
        "signed m=1 leaves {limit} at S11, paid {:?}",
        tr.cost
    ));
    if k == 38 {
        failure(out, "gas");
        assert_eq!(index(p, &actual), None);
        assert_eq!(zbal(p, b.bb), 0);
    } else {
        let out = out.unwrap();
        let rc = &out.step.receipts().unwrap().transactions[1];
        assert_eq!((rc.gas_used, rc.gas_charged), (147, 147));
        assert_eq!(zbal(&out.snapshot, b.aa), START - 2 * ONE - 1 - 147 * 500);
        assert_eq!(zbal(&out.snapshot, b.bb), 2 * ONE);
        assert!(
            events(&out, 1)
                .iter()
                .any(|(_, e)| matches!(e,EventData::AstSelect{count:2,selected} if selected==&[2]))
        );
        b.exact(&out.snapshot, &[(b.bb, 2 * ONE)]);
    }
    b.chain
        .engine
        .begin_trial(p.clone(), Some(b.mm), NOW)
        .unwrap()
        .with_draft(tx, 72, None, |ledger, _, ext| {
            let mut gas = base::GasMeter::new(limit);
            let action = choices(b, k, b.cc).remove(0);
            let r = base::action_runtime::top(
                &mut base::ExecSession::new(ledger, &mut gas, ext),
                &action,
                &[b.aa],
            );
            note(format!(
                "budget {limit} spent {} error {:?}",
                gas.used(),
                r.as_ref().err()
            ));
            if k == 38 {
                assert!(r.is_err());
                assert_eq!(gas.used(), 40);
            } else {
                r.unwrap();
                assert_eq!(gas.used(), 80);
            }
            assert_eq!(
                CoreStateRead::wrap(ledger.layer()).balance_hac(&b.bb)?,
                Amount::mei(if k == 38 { 0 } else { 2 })
            );
            Ok(())
        })
        .unwrap();
    let out = b.chain.block(p, &[tx.clone()]).unwrap();
    assert_eq!(zbal(&out, b.bb), 2 * ONE);
}
fn read_fault(b: &Book, p: &Snap, tx: &Tx) {
    let damaged = set(p, &balance_key(&b.bb), vec![1]);
    let result = b.chain.block(&damaged, &[tx.clone()]);
    focal_block();
    let report = meter::measure(&b.chain, &damaged, &[tx.clone()], 0);
    note(format!("{:?}", report.error));
    assert_eq!(report.cost[3], 40);
    failure(
        result,
        "decode|invalid|buffer|length|short|insufficient|read",
    );
    let out = b.chain.block(p, &[tx.clone()]).unwrap();
    assert_eq!(zbal(&out, b.cc), 3 * ONE);
    crate::local::inject(b, p, tx, true);
}
fn restore_fault(b: &Book, p: &Snap, tx: &Tx) {
    let out = b.chain.block(p, &[tx.clone()]).unwrap();
    assert_eq!(zbal(&out, b.cc), 3 * ONE);
    crate::local::inject(b, p, tx, false);
}
#[test]
fn selection_and_rollback() {
    let b = Book::new();
    let rows = cases("AST");
    assert_eq!(rows.len(), 44);
    for row in rows {
        let k = row[0][4..].parse::<usize>().unwrap();
        verify(
            row[0],
            match k {
                38 | 39 | 41 => "MODEL",
                40 => "LOCAL",
                _ => "BLOCK",
            },
            || run(&b, k, row[8]),
        );
    }
    finish()
}

// All branches of the D01 policy control. The working rule is descriptive.
// A distinction between alternatives remains unresolved even when the
// current node consistently selects one of them.
#[test]
fn empty_tree_controls() {
    use crate::validation::{Gate, V};
    let b = Book::new();
    let g = Gate::new(b.mm, H, V - 302, V - 2, V);
    let p = g.bind(&b.parent(H));
    let rows = include_str!("../../../semantics/review/alternatives.tsv")
        .lines()
        .skip(1)
        .map(|l| l.split('\t').collect::<Vec<_>>())
        .filter(|r| r[1] == "D01")
        .collect::<Vec<_>>();
    assert_eq!(rows.len(), 12);
    for (i, row) in rows.iter().enumerate() {
        verify(row[0], "BLOCK", || {
            let guard = i % 2 == 1;
            let payment = i % 4 >= 2;
            let wrapper = i / 4;
            let mut actions = Vec::new();
            if guard {
                actions.push(interval(H, H))
            }
            if payment {
                actions.push(pay(b.bb, Amount::mei(1)))
            }
            let inner_len = actions.len() as u32;
            let inner = select(0, 0, actions);
            let act = match wrapper {
                0 => inner,
                1 => s11(inner),
                2 => select(0, 0, vec![inner]),
                _ => unreachable!(),
            };
            let tx = signed(3, &[&b.a], &[], zhu(1), 72, NOW - 10, vec![act]);
            let block = g.build(b.mm, std::slice::from_ref(&tx));
            let observed = g.admit(&b.chain, &p, &block);
            focal_block();
            let report = meter::trace(&b.chain, &p, std::slice::from_ref(&tx), 0);
            let left = payment;
            let right = payment || !guard;
            let verdict = |ok| if ok { "ACCEPT" } else { "REJECT" };
            assert_eq!(row[6], verdict(left));
            assert_eq!(row[7], verdict(right));
            note(format!(
                "D01 {} business={} guard={} observed={} left={} right={} J={}",
                row[3],
                payment,
                guard,
                verdict(observed.is_ok()),
                row[6],
                row[7],
                report.cost[3]
            ));
            if left != right {
                incomplete("D01 has two pending predictions. Observed rule excludes guard-only.");
            }
            assert_eq!(observed.is_ok(), right, "guard-only exclusion");
            let gas = i64::from(right && wrapper == 1) * 40;
            assert_eq!(report.cost, [0, 0, 0, gas]);
            assert_eq!(report.rebate, 0);
            if !right {
                failure(observed, "guard");
                assert_eq!(index(&p, &tx), None);
                assert_eq!([b.aa, b.bb, b.mm].map(|a| zbal(&p, a)), [START, 0, 0]);
                return;
            }
            let out = observed.unwrap();
            let fees = &out.step.receipts().unwrap().transactions[1];
            assert_eq!((fees.gas_used, fees.gas_charged), (gas, gas));
            let head = &out.snapshot;
            let ev = events(&out, 1);
            assert!(
                !ev.iter()
                    .any(|(_, e)| matches!(e, EventData::Transfer { .. }))
            );
            let mut maps = ev
                .iter()
                .filter_map(|(path, e)| match e {
                    EventData::AstSelect { count, selected } => {
                        Some((path.clone(), (*count, selected.clone())))
                    }
                    _ => None,
                })
                .collect::<std::collections::BTreeMap<_, _>>();
            let leaf = (inner_len, vec![0; usize::from(inner_len > 0)]);
            if wrapper == 0 {
                assert_eq!(maps.remove(&vec![0]), Some(leaf));
            } else {
                assert_eq!(
                    maps.remove(&vec![0]),
                    Some((1, vec![u8::from(wrapper == 1)]))
                );
                if wrapper == 1 {
                    assert_eq!(maps.remove(&vec![0, 0]), Some(leaf))
                }
            }
            assert!(maps.is_empty());
            let burn = gas as u64 * 500;
            assert_eq!(index(head, &tx), Some(H));
            assert_eq!(zbal(head, b.mm), 8 * ONE + 1);
            assert_eq!(recon(head).protocol_burn, zhu(burn));
            b.exact(head, &[(b.aa, START - 1 - burn), (b.bb, 0)]);
        });
    }
    finish()
}
