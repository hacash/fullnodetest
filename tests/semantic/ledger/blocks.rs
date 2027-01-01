//! Whole-block decisions and the two distinct miner postings in BLK.md.
use crate::{common::*, s::*, validation::*};
use field::{
    Address, Amount as A, Balance, BytesW1, DiamondName, DiamondNameListMax200, WireAmount,
};
use protocol::{
    mainnet::{inscription::HacdInscPush, state::MintStateRead},
    receipt::EventData,
};
const P: u64 = V - 301;
const F: u64 = 1_000_000;
const N: u128 = (1 << 80) - 1;
const W: u64 = (1 << 32) + 1;
const NAME: [u8; 6] = *b"WTYUIA";
fn q(n: u64) -> A {
    A::coin(n, 224)
}
fn r(n: u128) -> A {
    A::coin_u128(n, 225)
}
fn h(k: usize) -> u64 {
    match k {
        11 | 18 | 19 => 1_600_000,
        16 => 57_599,
        17 => 57_600,
        20 => 6_600_000,
        21 => 199_999,
        22 | 23 => 200_000,
        24 => 200_001,
        25 => 800_000,
        26 => 802_499,
        27 => 802_500,
        _ => H,
    }
}
fn gate(b: &Book, k: usize) -> Gate {
    Gate::new(
        b.mm,
        h(k) - u64::from(k == 11),
        P,
        match k {
            12 => P,
            13 => V + 1,
            _ => P + 300,
        },
        if k == 12 { P } else { V },
    )
}
fn x(b: &Book, t: u64, f: u64) -> Tx {
    let tx = signed(2, &[&b.a], &[], zhu(f), 0, t, vec![pay(b.bb, A::mei(1))]);
    assert_eq!(tx.bytes().len(), 159);
    tx
}
fn y(b: &Book, t: u64, len: usize) -> Tx {
    let tx = signed(
        2,
        &[&b.a],
        &[],
        zhu(F),
        0,
        t,
        vec![blob(len - 163), pay(b.bb, A::mei(1))],
    );
    assert_eq!(tx.bytes().len(), len);
    tx
}
fn packet(b: &Book, t: u64, count: u32) -> Tx {
    signed(3, &[&b.a], &[], zhu(F / 10), 1, t, vec![cond(&b.a, count)])
}
fn push(b: &Book, t: u64) -> Tx {
    let action = Act::HacdInscPush(HacdInscPush {
        diamonds: DiamondNameListMax200::from(vec![DiamondName::from(NAME)]).unwrap(),
        protocol_cost: WireAmount::from_amount(A::zero()),
        engraved_type: 0u8.into(),
        engraved_content: BytesW1::from(vec![b'a']).unwrap(),
    });
    signed(2, &[&b.a], &[], zhu(20 * F), 0, t, vec![action])
}
fn prior(b: &Book, g: &Gate, k: usize) -> Snap {
    let p = b.parent(g.parent.block().header.height + 1);
    g.bind(&match k {
        4 | 5 => fund(&p, b.aa, 1100 * ONE),
        21..=24 => fund(&p, b.aa, ONE),
        29 => tx_mark(&fund(&p, b.cc, 2 * ONE), &x(b, 1566571972, F), 63448),
        33 => title(&p, b.aa, &[NAME]),
        34 => put(
            &put(&p, b.aa, Balance::hac(q(10))),
            b.mm,
            Balance::hac(q(7)),
        ),
        35 => put(&p, b.aa, Balance::hac(q(10))),
        36 => put(
            &put(&p, b.aa, Balance::hac(r(10))),
            b.mm,
            Balance::hac(r(N).sub_exact(&A::mei(8)).unwrap()),
        ),
        _ => p,
    })
}
fn items(b: &Book, k: usize) -> Vec<Tx> {
    let miner = |n| signed(2, &[&b.miner], &[], zhu(F), 0, P, vec![pay(b.cc, zhu(n))]);
    let wide = |n| {
        signed(
            2,
            &[&b.a],
            &[],
            A::unit238(W),
            0,
            P,
            vec![pay(b.aa, A::mei(n))],
        )
    };
    let small = |f, t| signed(2, &[&b.a], &[], f, 0, t, vec![pay(b.aa, q(1))]);
    let to_miner = || signed(2, &[&b.a], &[], zhu(F), 0, P, vec![pay(b.mm, zhu(F))]);
    let first = || x(b, P, F);
    match k {
        3 => vec![first(), coin(b.cc, A::mei(8))],
        4 | 5 => (1..=if k == 4 { 999 } else { 1000 })
            .map(|j| x(b, P - j, F))
            .collect(),
        6..=8 => (1..=64)
            .map(|j| {
                y(
                    b,
                    P - j,
                    if j == 64 {
                        [16342, 16343, 16354][k - 6]
                    } else {
                        16384
                    },
                )
            })
            .collect(),
        9 => vec![first(), y(b, P - 1, 16385)],
        14 => vec![x(b, V, F), first()],
        15 => vec![x(b, V, F), x(b, V + 1, F)],
        19 => vec![first(), miner(499 * F)],
        20 => vec![],
        21 | 22 => vec![wide(2)],
        23 | 24 => vec![wide(1)],
        25..=27 => vec![first(), packet(b, P, if k == 26 { 1 } else { 2 })],
        28 => vec![first(), x(b, P, 2 * F)],
        29 => vec![
            signed(2, &[&b.c], &[], zhu(F), 0, P, vec![pay(b.cc, A::mei(1))]),
            x(b, 1566571972, 2 * F),
        ],
        30 => vec![first(), miner(8 * ONE)],
        31 => vec![to_miner(), miner(8 * ONE)],
        32 => vec![miner(8 * ONE), to_miner()],
        33 => vec![first(), push(b, P)],
        34 => vec![small(q(3), P)],
        35 => vec![small(q(3), P - 1), small(q(7), P)],
        36 => vec![small(r(1), P)],
        _ => vec![first()],
    }
}
fn reject(k: usize) -> &'static str {
    match k {
        1 => "trailing|consumed|remain",
        2 => "first transaction",
        3 => "prelude|coinbase",
        5 => "tx count",
        7 => "transaction payload",
        8 => "wire size|too large|block size",
        9 => "tx(2) size",
        10 => "prev hash",
        11 => "extend parent",
        12 => "timestamp|time",
        13 => "block timestamp",
        15 => "timestamp",
        17 => "private|address|coinbase",
        18 => "reward expected",
        22 | 30 | 32 => "insufficient",
        24 => "fee",
        25 => "TexCellRepeat not enabled",
        28 | 29 => "already exists",
        _ => unreachable!(),
    }
}
fn run(b: &Book, k: usize, accept: bool) {
    let g = gate(b, k);
    let p = prior(b, &g, k);
    let mut all = vec![coin(
        if k == 16 || k == 17 {
            Address::default()
        } else {
            b.mm
        },
        if k == 18 {
            zhu(501 * F)
        } else {
            A::mei(reward(h(k)))
        },
    )];
    assert!(all[0].bytes().len() == 42 || k == 18);
    let txs = items(b, k);
    if k == 28 {
        assert_eq!(txs[0].id(), txs[1].id());
        assert_ne!(txs[0].hash(), txs[1].hash());
    }
    all.extend(txs.iter().cloned());
    if k == 2 {
        all.swap(0, 1)
    }
    let prev = if k == 10 {
        field::Hash::from([1; 32])
    } else {
        g.parent.hash()
    };
    let block = build(h(k), prev, g.time, &all, None);
    let mut raw = block.bytes().to_vec();
    if k == 1 {
        raw[75..79].copy_from_slice(&1u32.to_be_bytes());
        assert_eq!(raw.len(), 290)
    }
    if (6..=8).contains(&k) {
        assert_eq!(raw.len(), [1048665, 1048666, 1048677][k - 6])
    }
    note(format!(
        "bodies={} wire={} time={} clock={}",
        all.len(),
        raw.len(),
        g.time,
        g.clock
    ));
    let result = g.raw(&b.chain, &p, sys::Bytes::from_vec(raw));
    focal_block();
    if !accept {
        failure(result, reject(k));
        let original = prior(b, &g, k);
        assert_eq!(original.id(), p.id());
        for (j, tx) in txs.iter().enumerate() {
            assert_eq!(
                index(&p, tx),
                if k == 29 && j == 1 { Some(63448) } else { None }
            );
        }
        sibling(b, &g, k, &p, &txs);
        return;
    }
    let o = result.unwrap();
    let s = &o.snapshot;
    let z = |a| hac(s, a);
    let rcn = recon(s);
    let zero = A::zero();
    let (a, bb, d, m) = match k {
        4 => (zhu(9101 * F), A::mei(999), zero.clone(), zhu(1799 * F)),
        6 => (zhu(3536 * F), A::mei(64), zero.clone(), zhu(864 * F)),
        14 => (zhu(9798 * F), A::mei(2), zero.clone(), zhu(802 * F)),
        16 => (zhu(9899 * F), A::mei(1), zero.clone(), zero.clone()),
        19 => (zhu(9899 * F), A::mei(1), zhu(499 * F), zhu(2 * F)),
        20 => (A::mei(100), zero.clone(), zero.clone(), A::mei(1)),
        21 | 23 => (
            A::unit238(5_705_032_703),
            zero.clone(),
            zero.clone(),
            A::unit238(W + reward(h(k)) * 10_000_000_000),
        ),
        26 | 27 => (
            zhu(9_898_900_000 - if k == 27 { 3000 } else { 0 }),
            A::mei(1),
            zero.clone(),
            zhu(801_100_000),
        ),
        31 => (zhu(9998 * F), zero.clone(), A::mei(8), zhu(2 * F)),
        33 => (zhu(9879 * F), A::mei(1), zero.clone(), zhu(803 * F)),
        34 => (q(7), zero.clone(), zero.clone(), A::mei(8)),
        35 => (
            zero.clone(),
            zero.clone(),
            zero.clone(),
            A::mei(8).add_exact(&q(10)).unwrap(),
        ),
        36 => (r(9), zero.clone(), zero.clone(), r(N)),
        _ => unreachable!(),
    };
    for (who, v) in [
        (b.aa, a.clone()),
        (b.bb, bb.clone()),
        (b.cc, d.clone()),
        (b.mm, m),
    ] {
        assert_eq!(z(who), v, "{}", who.to_readable())
    }
    assert_eq!(
        rcn.protocol_burn,
        match k {
            27 => zhu(3000),
            33 => zhu(18 * F),
            _ => zero.clone(),
        }
    );
    assert_eq!(
        rcn.miner_precision_burn,
        match k {
            34 => q(10),
            36 => r(1),
            _ => zero.clone(),
        }
    );
    assert_eq!(
        rcn.blackhole_burn,
        if k == 16 { zhu(101 * F) } else { zero.clone() }
    );
    let stats = totals(s);
    let (paid, got): (u128, u128) = match k {
        21 | 23 => (W as u128, W as u128),
        26 | 27 => (110_000_000, 110_000_000),
        33 => (2_100_000_000, 300_000_000),
        34..=36 => (0, 0),
        _ => {
            let fees = txs.len() as u128 * 100_000_000;
            (fees, fees)
        }
    };
    assert_eq!(stats.tx_fee_pay_total_238.uint(), paid);
    assert_eq!(stats.tx_fee_got_total_238.uint(), got);
    assert_eq!(stats.tx_fee_burn90_238.uint(), paid - got);
    assert_eq!(
        stats.blackhole_hac_burn_238.uint(),
        if k == 16 { 10_100_000_000 } else { 0 }
    );
    assert_eq!(
        stats.ast_vm_gas_burn_238.uint(),
        if k == 27 { 300_000 } else { 0 }
    );
    let receipts = o.step.receipts().unwrap();
    for (idx, t) in receipts.transactions.iter().enumerate() {
        let expected = if k == 27 && idx == 2 { 6 } else { 0 };
        assert_eq!((t.gas_used, t.gas_charged), (expected, expected));
    }
    if k == 26 || k == 27 {
        let burn = if k == 27 { 3000 } else { 0 };
        assert!(events(&o, 2).iter().any(
            |(_, e)| matches!(e,EventData::GasFee{escrow,refund,burned,..}
            if *escrow==zhu(73500)&&*refund==zhu(73500-burn)&&*burned==zhu(burn))
        ));
    }
    if k == 33 {
        let view = reader(s);
        let state = MintStateRead::wrap(&view);
        let title = state.diamond(&DiamondName::from(NAME)).unwrap().unwrap();
        assert_eq!(title.prev_engraved_height.uint(), H);
        assert_eq!(title.inscripts.as_list()[0].content.as_ref(), b"a");
        let t = state.get_mint_total().unwrap();
        assert_eq!(
            [
                t.diamond_engraved.uint(),
                t.dia_insc_push.uint(),
                t.dia_insc_live_diamond.uint()
            ],
            [1; 3]
        );
        failure(
            b.chain.block(s, &[push(b, P + 1)]),
            "height|wait|later|interval|inscri",
        );
    }
    if let Some(n) = match k {
        19 => Some(10_000_004u128),
        20 => Some(22_000_000),
        23 => Some(200_001),
        _ => None,
    } {
        let supply =
            mainnet::supply::calculate(h(k), &mainnet::params::reward_table(), &reader(s)).unwrap();
        assert_eq!(supply.reward, n * 10_000_000_000);
    }
    if matches!(k, 4 | 6 | 14 | 19 | 26 | 27 | 31 | 33) {
        b.exact(
            s,
            &[
                (b.aa, a.to_zhu_u64_exact().unwrap()),
                (b.bb, bb.to_zhu_u64_exact().unwrap()),
                (b.cc, d.to_zhu_u64_exact().unwrap()),
            ],
        );
    }
    if k == 36 {
        let t = signed(2, &[&b.a], &[], r(5), 0, P, vec![pay(b.aa, q(1))]);
        let other = g.admit(&b.chain, &p, &g.build(b.mm, &[t])).unwrap();
        assert_eq!(hac(&other.snapshot, b.mm), r(N + 5))
    }
}
fn sibling(b: &Book, g: &Gate, k: usize, p: &Snap, txs: &[Tx]) {
    let corrected = match k {
        1 | 2 | 3 | 10 | 11 | 17 | 18 => vec![txs[0].clone()],
        5 => txs[..999].to_vec(),
        7 | 8 => {
            let mut c = txs.to_vec();
            c[63] = y(b, P - 64, if k == 8 { 16353 } else { 16342 });
            if k == 8 {
                failure(
                    g.admit(&b.chain, p, &g.build(b.mm, &c)),
                    "transaction payload",
                );
                c[63] = y(b, P - 64, 16342);
            }
            c
        }
        9 => vec![txs[0].clone(), y(b, P - 1, 16384)],
        12 | 13 | 15 => {
            let mut later = gate(b, k);
            later.clock += 1;
            let out = later.admit(&b.chain, p, &later.build(b.mm, txs));
            if k == 12 {
                failure(out, "time");
            } else {
                out.unwrap();
            }
            return;
        }
        22 => items(b, 23),
        24 => vec![signed(
            2,
            &[&b.a],
            &[],
            A::unit238(W - 2),
            0,
            P,
            vec![pay(b.aa, A::mei(1))],
        )],
        25 => items(b, 26),
        28 => vec![txs[1].clone()],
        29 => vec![txs[0].clone(), x(b, P, 2 * F)],
        30 => vec![
            txs[0].clone(),
            signed(
                2,
                &[&b.miner],
                &[],
                zhu(F),
                0,
                P,
                vec![pay(b.cc, zhu(799 * F))],
            ),
        ],
        32 => txs.iter().rev().cloned().collect(),
        _ => unreachable!(),
    };
    g.admit(&b.chain, p, &g.build(b.mm, &corrected))
        .expect("corrected sibling");
}
#[test]
fn block_layout_and_settlement() {
    let b = Book::new();
    let rows = cases("BLK");
    assert_eq!(rows.len(), 36);
    for row in rows {
        let k = row[0][4..].parse().unwrap();
        verify(row[0], "BLOCK", || run(&b, k, row[8] == "ACCEPT"));
    }
    finish()
}
