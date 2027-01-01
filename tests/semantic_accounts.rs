//! The ten hand-worked rows in semantics/review/ACCOUNTING.md and
//! supplementary controls with independent initial states.
#[path = "semantic/ledger/common.rs"]
mod common;
#[path = "semantic/meter.rs"]
mod meter;
#[path = "semantic/ledger/more_controls.rs"]
mod more_controls;
#[path = "semantic/support.rs"]
mod s;
#[path = "semantic/ledger/validation.rs"]
mod validation;
use base::corestate::balance_key;
use common::*;
use field::Amount;
use s::*;
use validation::{Gate, V};

const AT: u64 = 810001;
const F: u64 = 10_000;

fn verify_bounds(b: &Book, state: &Snap, body: mainnet::BlockRef, amounts: [u64; 4]) {
    let roles = [b.aa, b.bb, b.cc, b.mm];
    for (address, n) in roles.into_iter().zip(amounts) {
        assert_eq!(zbal(state, address), n);
    }
    // A pays for this independent proof. The guard sees its precharge.
    // Change the miner so the existing miner balance can also be read.
    let mut checks = Vec::new();
    for (owner, mut n) in roles.into_iter().zip(amounts) {
        if owner == b.aa {
            n -= 10481 * 500;
        }
        if n > 0 {
            checks.push(floor(owner, zhu(n), 0));
        }
        checks.push(branch(
            floor(owner, zhu(n + 1), 0),
            interval(AT + 2, 0),
            select(0, 0, vec![]),
        ));
    }
    checks.push(pay(b.aa, zhu(1)));
    let proof = signed(3, &[&b.a], &[], zhu(1), 64, V - 3, checks);
    let mut g = Gate::new(b.ww, AT + 1, V - 2, V - 1, V);
    g.parent = body;
    let after = g.admit(&b.chain, state, &g.build(b.ww, &[proof])).unwrap();
    assert_eq!(zbal(&after.snapshot, b.mm), amounts[3]);
}

fn candidate(b: &Book, k: usize) {
    let make_i = || {
        signed(
            2,
            &[&b.a],
            &[],
            Amount::coin(1, 244),
            0,
            V - 550,
            vec![pay(b.bb, Amount::mei(3))],
        )
    };
    let make_j = |index: usize| {
        let n = match index {
            3 => 3 * ONE,
            4 => 3 * ONE - F,
            5 => 3 * ONE - F + 1,
            _ => 2 * ONE,
        };
        let dst = if index == 6 { b.aa } else { b.cc };
        let mut acts = vec![
            floor(b.bb, zhu(3 * ONE + u64::from(index == 9)), 0),
            pay(dst, zhu(n)),
        ];
        if matches!(index, 2 | 7) {
            acts.reverse()
        }
        signed(2, &[&b.b], &[], Amount::coin(1, 244), 0, V - 430, acts)
    };
    let (i, j) = (make_i(), make_j(k));
    let mut g = Gate::new(b.mm, AT, V - 320, V - 2, V);
    let mut p = fund(
        &fund(&b.chain.parent(AT - u64::from(k == 7)), b.aa, 5 * ONE),
        b.mm,
        10 * ONE,
    );
    for who in [b.bb, b.cc] {
        assert!(p.get(&balance_key(&who)).unwrap().is_none());
    }
    if k == 7 {
        let prev = Gate::new(b.mm, AT - 1, V - 650, V - 320, V);
        let body = prev.build(b.mm, &[i.clone()]);
        p = prev
            .admit(&b.chain, &prev.bind(&p), &body)
            .unwrap()
            .snapshot;
        g.parent = body;
    }
    let p = g.bind(&p);
    assert_eq!(index(&p, &i), (k == 7).then_some(AT - 1));
    assert_eq!(index(&p, &j), None);
    let acts = match k {
        1 => vec![j.clone(), i.clone()],
        7 => vec![j.clone()],
        _ => vec![i.clone(), j.clone()],
    };
    if k == 8 {
        let failed = make_j(3);
        failure(
            g.admit(&b.chain, &p, &g.build(b.mm, &[i.clone(), failed.clone()])),
            "insufficient",
        );
        assert_eq!(index(&p, &i), None);
        assert_eq!(index(&p, &failed), None);
        assert_eq!(zbal(&p, b.mm), 10 * ONE);
    }
    let body = g.build(b.mm, &acts);
    let out = g.admit(&b.chain, &p, &body);
    focal_block();
    if matches!(k, 1 | 2 | 3 | 5 | 7 | 9) {
        failure(
            out,
            if matches!(k, 3 | 5) {
                "insufficient"
            } else {
                "lower than floor"
            },
        );
        let parent = if k == 7 {
            [199990000, 300000000, 0, 1800010000]
        } else {
            [500000000, 0, 0, 1000000000]
        };
        assert_eq!([b.aa, b.bb, b.cc, b.mm].map(|w| zbal(&p, w)), parent);
        assert_eq!(index(&p, &i), (k == 7).then_some(AT - 1));
        assert_eq!(index(&p, &j), None);
        assert_eq!(
            totals(&p).tx_fee_pay_total_238.uint(),
            if k == 7 { 1_000_000 } else { 0 }
        );
        // A sibling can reuse the identities and spend the published rights.
        let legal = make_j(0);
        let txs = if k == 7 {
            vec![legal.clone()]
        } else {
            vec![make_i(), legal.clone()]
        };
        let side = g
            .admit(&b.chain, &p, &g.build(b.mm, &txs))
            .unwrap()
            .snapshot;
        assert_eq!(index(&side, &legal), Some(AT));
        assert_eq!(zbal(&side, b.bb), 99990000);
        assert_eq!(
            zbal(&side, b.mm),
            1800020000 + if k == 7 { 8 * ONE } else { 0 }
        );
        return;
    }
    let result = out.unwrap();
    let s = &result.snapshot;
    for tx in [i, j] {
        assert_eq!(index(s, &tx), Some(AT));
    }
    let balances = match k {
        4 => [199990000, 0, 299990000, 1800020000],
        6 => [399990000, 99990000, 0, 1800020000],
        0 | 8 => [199990000, 99990000, 200000000, 1800020000],
        _ => unreachable!(),
    };
    assert_eq!(balances.iter().sum::<u64>(), 23 * ONE);
    let t = totals(s);
    assert_eq!(
        (t.tx_fee_pay_total_238.uint(), t.tx_fee_got_total_238.uint()),
        (2000000, 2000000)
    );
    assert_eq!(recon(s), recon(&p));
    assert_eq!(t.tx_fee_burn90_238.uint() + t.ast_vm_gas_burn_238.uint(), 0);
    assert_eq!(s.get(&balance_key(&b.cc)).unwrap().is_none(), k == 6);
    // One mandatory block budget row is initialized at this height, even
    // with zero contract usage. Its two transient slots are tombstones.
    let mut budget = vec![1];
    for _ in 0..2 {
        budget.extend_from_slice(&1_000_000u128.to_be_bytes()[4..]);
    }
    assert_eq!(s.get(&[18]).unwrap(), Some(budget));
    for (key, v) in result.step.delta().changes() {
        match key.as_slice() {
            [1] | [10, ..] | [11, ..] | [18] => {}
            b"_contract_storage_budget_start" | b"_contract_storage_budget_used" => {
                assert!(v.is_none() && p.get(key).unwrap().is_none());
            }
            _ => panic!("unexpected ledger write {key:?}"),
        }
    }
    note(format!("A B C M {balances:?} zhu"));
    verify_bounds(b, s, body, balances)
}

#[test]
fn hand_worked_ledger() {
    let b = Book::new();
    for k in 0..10 {
        verify(&format!("LEDGER.E{k}"), "BLOCK", || candidate(&b, k));
    }
    finish()
}
