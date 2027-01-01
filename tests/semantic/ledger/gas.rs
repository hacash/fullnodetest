//! U238 accounting with exact sub-unit fee tails, unrounded initial
//! balances, gross charges, per-bucket discounts and miner precision.
use crate::{common::*, meter, s::*, validation::*};
use field::{AddrOrPtr, Amount as A, Balance};
use protocol::{
    receipt::EventData,
    tex::TexCell,
    transfer::{TransferAssetFrom, TransferAssetTo},
};
const AT: u64 = 810000;
const F: u64 = 1_000_000;
const UNIT: u64 = 10_000_000_000;
fn a(v: u64) -> A {
    A::unit238(v)
}
fn fee(k: usize) -> A {
    match k {
        4 => A::coin(1, 224),
        6 => a(11),
        13..=15 => a(10_000_001),
        16 => A::coin(81_000_001, 237),
        _ => a(F),
    }
}
fn tier(k: usize) -> u8 {
    match k {
        7 | 11..=14 | 16 | 19..=22 | 32 => 8,
        10 => 7,
        15 => 19,
        17 => 255,
        18 => 99,
        23 | 24 | 30 | 31 => 1,
        25 => 16,
        26 => 15,
        27 => 4,
        28 => 32,
        29 => 31,
        _ => 0,
    }
}
fn start(b: &Book, k: usize, g: &Gate) -> Snap {
    let mut aa = 10 * UNIT;
    let mut bb = 0;
    let mut x = 100;
    let mut y = 0;
    match k {
        8 => aa = F + 100,
        14 => y = 1,
        17 => aa = 5595550001,
        18 => {
            aa = 5595549999;
            bb = F
        }
        19 => aa = 11850100,
        20 => aa = 11850099,
        21 => aa = 12700000,
        22 => aa = 12699999,
        23 => x = 1,
        24 => x = 2,
        27 => bb = 4600,
        28 | 29 => y = 2,
        _ => {}
    }
    let mut p = g.bind(&b.parent(g.parent.block().header.height + 1));
    p = put(
        &p,
        b.aa,
        Balance::hac(if k == 4 { A::coin(2, 224) } else { a(aa) }),
    );
    if bb > 0 {
        p = put(&p, b.bb, Balance::hac(a(bb)))
    }
    if matches!(k,5..=7|9..=16|21..=26|28|29|32) {
        let mut positions = vec![(b.aa, x)];
        if y > 0 {
            positions.push((b.bb, y))
        }
        p = add_asset(&p, 1025, b.ww, x + y, &positions)
    }
    p
}
fn actions(b: &Book, k: usize) -> Vec<Act> {
    let x = |n| Act::TransferAssetTo(TransferAssetTo::new(b.bb.into(), asset(1025, n)));
    let p = |n| pay(b.bb, a(n));
    let ptr = AddrOrPtr::from_ptr(0);
    match k {
        1 | 2 | 8 | 19 | 20 => vec![p(100)],
        4 => vec![pay(b.bb, fee(4))],
        5 => vec![x(2), p(100), x(3)],
        12 => vec![x(32)],
        14 => vec![Act::TransferAssetFrom(TransferAssetFrom::new(
            b.bb.into(),
            asset(1025, 1),
        ))],
        15 => vec![x(2), x(3)],
        17 => vec![p(1)],
        18 => vec![from(b.bb, a(F))],
        23 | 24 => vec![select(1, 1, vec![x(2), p(100), x(1)])],
        25 | 26 => vec![select(
            1,
            1,
            vec![select(2, 2, vec![x(1), p(10 * UNIT)]), p(100)],
        )],
        27 => vec![tex(
            &b.b,
            46,
            vec![TexCell::DirectedZhuPay {
                to: ptr,
                haczhu: fold(1),
            }],
        )],
        28 | 29 => vec![tex(
            &b.b,
            2,
            vec![TexCell::DirectedAssetPay {
                to: ptr,
                asset: asset(1025, 1),
            }],
        )],
        32 => vec![x(3)],
        _ => vec![x(1)],
    }
}
fn txs(b: &Book, k: usize, corr: bool) -> Vec<Tx> {
    let mut t = vec![];
    if k == 32 {
        t.push(signed(
            2,
            &[&b.a],
            &[],
            a(F),
            0,
            NOW - 9,
            vec![Act::TransferAssetTo(TransferAssetTo::new(
                b.bb.into(),
                asset(1025, 2),
            ))],
        ))
    }
    let mut ty = if k <= 3 {
        1
    } else if k <= 7 {
        2
    } else {
        3
    };
    let mut acts = actions(b, k);
    let mut price = fee(k);
    let mut m = tier(k);
    if corr {
        match k {
            2 => ty = 2,
            3 => acts = vec![pay(b.bb, a(1))],
            7 => m = 0,
            9 | 10 => m = 8,
            12 => {
                acts = vec![Act::TransferAssetTo(TransferAssetTo::new(
                    b.bb.into(),
                    asset(1025, 31),
                ))]
            }
            17 => m = 99,
            18 => m = 98,
            20 => acts = vec![pay(b.bb, a(99))],
            22 => price = a(F - 1),
            24 => m = 11,
            26 => m = 16,
            29 => m = 32,
            _ => unreachable!(),
        }
    }
    let mut keys = vec![&b.a];
    if k == 14 || k == 18 {
        keys.push(&b.b)
    }
    t.push(signed(ty, &keys, &[], price, m, NOW - 1, acts));
    t
}
fn gross(k: usize) -> i64 {
    match k {
        11 | 13 | 14 | 16 | 21 | 22 | 32 => 234,
        15 => 468,
        23 => 80,
        24 => 40,
        25 => 394,
        26 => 354,
        27 => 180,
        28 => 1188,
        _ => 0,
    }
}
// Independently transcribed escrow, net cost and refund from GAS.tsv.
fn amounts(k: usize) -> (u64, u64, u64) {
    match k {
        11 | 14 | 21 | 32 => (11850000, 11700000, 150000),
        13 => (14720499, 14534163, 186336),
        15 => (26684495, 25026741, 1657754),
        16 => (11850001, 11700001, 150000),
        17 => (5595550000, 0, 5595550000),
        19 => (11850000, 0, 11850000),
        23 => (7350000, 4000000, 3350000),
        25 => (20350000, 19700000, 650000),
        27 => (9000000, 9000000, 0),
        28 => (60100000, 59400000, 700000),
        _ => (0, 0, 0),
    }
}
fn rejection(k: usize) -> &'static str {
    match k {
        2 => "deprecated",
        3 => "requires tx type",
        7 => "gas_max",
        9 => "not initialized",
        10 | 12 | 24 | 26 | 29 => "gas has run out|out of gas|gas insufficient|gas not enough",
        18 | 20 | 22 => "insufficient",
        _ => unreachable!(),
    }
}
fn run(b: &Book, k: usize, accept: bool) {
    let h = match k {
        1 | 3 => 33033,
        2 => 33034,
        _ => AT,
    };
    let g = Gate::new(b.mm, h, V - 302, V - 2, V);
    let p = start(b, k, &g);
    if k == 30 || k == 31 {
        return super::local::abstract_budget(b, &p, k == 31);
    }
    let txs0 = txs(b, k, false);
    let tx = txs0.last().unwrap();
    let result = g.admit(&b.chain, &p, &g.build(b.mm, &txs0));
    focal_block();
    let diag = meter::measure(&b.chain, &p, &txs0, txs0.len() - 1);
    note(format!(
        "budget tier {}, charged gross {:?}, wire {}, error {:?}",
        tier(k),
        diag.cost,
        tx.bytes().len(),
        diag.error
    ));
    assert_eq!(diag.cost, [0, 0, 0, gross(k)]);
    assert_eq!(diag.rebate, 0);
    if !accept {
        failure(result, rejection(k));
        assert_eq!(index(&p, tx), None);
        let corrected = txs(b, k, true);
        let other = g
            .admit(&b.chain, &p, &g.build(b.mm, &corrected))
            .expect("one-variable repair");
        assert_eq!(index(&other.snapshot, corrected.last().unwrap()), Some(h));
        return;
    }
    let o = result.unwrap();
    let s = &o.snapshot;
    let (esc, cost, refund) = amounts(k);
    assert_eq!(esc, cost + refund);
    if matches!(k, 13..=16) {
        let size = [161, 258, 187, 162][k - 13];
        assert_eq!(tx.bytes().len(), size);
        let gas_budget = if k == 15 { 499 } else { 237 };
        let f = fee(k).to_unit_u128_exact(232).unwrap();
        let ideal = f.max(size as u128 * 50_000_000_000);
        let bill = |n: u128| (n * ideal).div_ceil(size as u128 * 1_000_000);
        assert_eq!(bill(gas_budget), esc as u128);
        assert_eq!(bill(gross(k) as u128), cost as u128)
    }
    let receipt = &o.step.receipts().unwrap().transactions[txs0.len()];
    assert_eq!(
        (receipt.gas_used, receipt.gas_charged),
        (gross(k), gross(k))
    );
    let ev = events(&o, txs0.len());
    let gas = ev
        .iter()
        .filter_map(|(_, e)| match e {
            EventData::GasFee {
                payer,
                escrow,
                refund,
                burned,
            } => Some((*payer, escrow.clone(), refund.clone(), burned.clone())),
            _ => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(
        gas,
        if esc != 0 {
            vec![(b.aa, a(esc), a(refund), a(cost))]
        } else {
            vec![]
        }
    );
    if matches!(k, 23 | 25) {
        assert!(
            ev.iter()
                .any(|(_, e)| matches!(e,EventData::AstSelect{selected,..} if selected==&[2]))
        );
    }
    if k == 27 || k == 28 {
        assert_eq!(
            ev.iter()
                .filter(|(_, e)| matches!(e, EventData::TexDirected { .. }))
                .count(),
            if k == 27 { 46 } else { 2 }
        )
    }
    let paid = if k == 32 { a(2 * F) } else { fee(k) };
    let got = match k {
        5 => a(100000),
        6 => A::coin(11, 237),
        32 => a(1100000),
        _ => paid.clone(),
    };
    let legacy = paid.sub_exact(&got).unwrap();
    let burn = legacy.add_exact(&a(cost)).unwrap();
    let total = totals(s);
    assert_eq!(
        [
            total.tx_fee_pay_total_238.uint(),
            total.tx_fee_got_total_238.uint(),
            total.tx_fee_burn90_238.uint(),
            total.ast_vm_gas_burn_238.uint()
        ],
        [
            paid.to_238_u128().unwrap(),
            got.to_238_u128().unwrap(),
            legacy.to_238_u128().unwrap(),
            cost as u128
        ]
    );
    assert_eq!(recon(s).protocol_burn, burn);
    let loss = if k == 4 { fee(k) } else { A::zero() };
    assert_eq!(recon(s).miner_precision_burn, loss);
    let miner = A::mei(reward(h))
        .add_exact(&got)
        .unwrap()
        .sub_exact(&loss)
        .unwrap();
    assert_eq!(hac(s, b.mm), miner);
    let outs = match k {
        1 | 5 | 8 | 19 | 23 | 25 => a(100),
        4 => fee(4),
        17 => a(1),
        _ => A::zero(),
    };
    let ins = if k == 27 { a(4600) } else { A::zero() };
    let net = hac(&p, b.aa)
        .add_exact(&ins)
        .unwrap()
        .sub_exact(&outs)
        .unwrap()
        .sub_exact(&paid)
        .unwrap()
        .sub_exact(&a(cost))
        .unwrap();
    assert_eq!(hac(s, b.aa), net);
    assert_eq!(
        hac(s, b.bb),
        hac(&p, b.bb)
            .add_exact(&outs)
            .unwrap()
            .sub_exact(&ins)
            .unwrap()
    );
    let qty = match k {
        5 | 15 | 32 => 5,
        6 | 11 | 13 | 16 | 21 => 1,
        14 => -1,
        28 => -2,
        _ => 0,
    };
    assert_eq!(
        holding(s, b.aa, 1025) as i64,
        holding(&p, b.aa, 1025) as i64 - qty
    );
    assert_eq!(
        holding(s, b.bb, 1025) as i64,
        holding(&p, b.bb, 1025) as i64 + qty
    );
    let credit = o
        .step
        .receipts()
        .unwrap()
        .block_events
        .iter()
        .filter_map(|e| {
            match EventData::decode(e, mainnet::params::address_policy().context()).unwrap() {
                EventData::FeeCredit { receiver, amount } => Some((receiver, amount)),
                _ => None,
            }
        })
        .collect::<Vec<_>>();
    assert_eq!(credit, vec![(b.mm, got)]);
    if k == 17 {
        let s2 = g
            .admit(&b.chain, &p, &g.build(b.mm, &txs(b, k, true)))
            .unwrap()
            .snapshot;
        assert_eq!(hac(&s2, b.aa), net);
        assert_eq!(hac(&s2, b.mm), miner);
    }
    if k == 1 {
        let retry = signed(1, &[&b.a], &[], fee(k), 0, NOW - 2, actions(b, k));
        failure(b.chain.block(s, &[retry]), "deprecated");
    }
    if k == 4 || k == 32 {
        let take = signed(
            2,
            &[&b.witness, &b.miner],
            &[],
            zhu(1),
            0,
            NOW - 7,
            vec![from(b.mm, miner)],
        );
        let follow = Chain::new(b.cc).block(s, &[take]).unwrap();
        assert_eq!(zbal(&follow, b.mm), 0)
    }
    if k == 5 || k == 11 {
        let sweep = signed(
            2,
            &[&b.witness, &b.b],
            &[],
            zhu(100),
            0,
            NOW - 7,
            vec![Act::TransferAssetFrom(TransferAssetFrom::new(
                b.bb.into(),
                asset(1025, qty as u64),
            ))],
        );
        let follow = b.chain.block(s, &[sweep]).unwrap();
        assert_eq!(holding(&follow, b.bb, 1025), 0);
        assert_eq!(holding(&follow, b.ww, 1025), qty as u64);
    }
}
#[test]
fn gas_escrow_and_rebates() {
    let b = Book::new();
    let rows = cases("GAS");
    assert_eq!(rows.len(), 32);
    for r in rows {
        let k = r[0][4..].parse::<usize>().unwrap();
        verify(
            r[0],
            if k == 30 || k == 31 { "MODEL" } else { "BLOCK" },
            || run(&b, k, r[8] == "ACCEPT"),
        )
    }
    finish();
}

#[test]
fn paired_precision_control() {
    let b = Book::new();
    verify("CONTROL.GAS-004", "BLOCK", || {
        let x = fee(4);
        let g = Gate::new(b.mm, AT - 1, V - 602, V - 302, V);
        let src = fund(&fund(&b.parent(AT - 1), b.aa, 0), b.cc, ONE);
        let p = g.bind(&src);
        let grant = signed(
            2,
            &[&b.witness, &b.c],
            &[],
            zhu(1),
            0,
            NOW - 40,
            vec![move_hac(b.cc, b.aa, A::coin(2, 224))],
        );
        let prelude = g.build(b.bb, &[grant]);
        let opening = g.admit(&b.chain, &p, &prelude).unwrap().snapshot;
        assert_eq!(hac(&opening, b.aa), A::coin(2, 224));
        assert_eq!(hac(&opening, b.cc), A::coin_u128(10u128.pow(24) - 2, 224));
        assert_eq!(hac(&opening, b.mm), A::zero());
        let mut at = Gate::new(b.mm, AT, V - 302, V - 2, V);
        at.parent = prelude;
        // The previous author is a separate principal. Use a new B here.
        let buyer = account("GAS-004 ordinary recipient");
        let bb = addr(&buyer);
        for sponsored in [false, true] {
            let tx = if sponsored {
                signed(
                    2,
                    &[&b.witness, &b.a],
                    &[],
                    zhu(1_000_000),
                    0,
                    NOW - 30,
                    vec![move_hac(b.aa, bb, x.clone())],
                )
            } else {
                signed(
                    2,
                    &[&b.a],
                    &[],
                    x.clone(),
                    0,
                    NOW - 30,
                    vec![pay(bb, x.clone())],
                )
            };
            let out = at
                .admit(&b.chain, &opening, &at.build(b.mm, &[tx]))
                .unwrap();
            let s = &out.snapshot;
            let tail = if sponsored { 1_000_000 } else { 0 };
            let miner = 8 * ONE + tail;
            assert_eq!(zbal(s, b.mm), miner);
            assert_eq!(hac(s, b.aa), if sponsored { x.clone() } else { A::zero() });
            assert_eq!(hac(s, bb), x);
            assert_eq!(
                recon(s).miner_precision_burn,
                if sponsored { A::zero() } else { x.clone() }
            );
            assert!(recon(s).protocol_burn.is_zero());
            let sponsor = account("GAS-004 later sponsor");
            let a = addr(&sponsor);
            let take = signed(
                2,
                &[&sponsor, &b.miner],
                &[],
                zhu(1),
                0,
                NOW - 3,
                vec![from(b.mm, A::mei(8))],
            );
            let z = Chain::new(b.cc).block(&fund(s, a, ONE), &[take]).unwrap();
            assert_eq!(zbal(&z, b.mm), tail);
            assert_eq!(zbal(&z, a), 9 * ONE - 1);
            note(format!(
                "sponsored {sponsored}, miner {miner} zhu before later debit, retained {tail}"
            ));
        }
    });
    finish()
}
