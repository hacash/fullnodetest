//! Cross-domain exchange. Rebuild the header at the frozen wall-clock inputs.
//! All makers authenticate their own ordered cells independently of outer signers.
use super::{
    books::*,
    channels::{self as ch, H},
    diamonds::*,
    issuance::*,
    *,
};
use base::{TransferAsset, types::BlockBuilder};
use engine::BlockHasher;
use field::{AddrHac, AddrOrPtr, BytesW1, DiamondNumber, WireAmount};
use protocol::{
    guard::BalanceFloor,
    mainnet::{
        channel::ChannelOpen,
        inscription::{HacdInscMove, HacdInscPush},
    },
    tex::{TexCell, TexCell::*, TexCellExecute, TexCellRepeat},
};
#[path = "mix_follow.rs"]
mod mix_follow;
const X: u64 = 1025;
const Y: u64 = 1026;
const Q: u64 = (1 << 61) - 1;
const STAMP: u64 = 1899999000;
const CLOCK: u64 = 1900000000;
const FULL: u64 = 100 * HAC;
fn bundle(m: &Account, cells: Vec<TexCell>, count: u32) -> Act {
    let e = TexCellExecute::create_signed(addr(m), cells, m).unwrap();
    if count == 1 {
        Act::TexCellExecute(e)
    } else {
        Act::TexCellRepeat(TexCellRepeat::from_signed(&e, count.try_into().unwrap()).unwrap())
    }
}
fn trade(m: &Account, cells: Vec<TexCell>) -> Act {
    bundle(m, cells, 1)
}
fn get(s: u64, q: u64) -> TexCell {
    AssetGet { asset: atom(s, q) }
}
fn sell(s: u64, q: u64) -> TexCell {
    AssetPay { asset: atom(s, q) }
}
fn names(ids: &[u32]) -> TexCell {
    DiaPay {
        diamonds: batch(ids),
    }
}
fn diamonds(q: u32) -> TexCell {
    DiaGet { dianum: q }
}
fn zeq(q: u64) -> TexCell {
    CondZhuEq { haczhu: fold(q) }
}
fn zp(q: u64) -> TexCell {
    ZhuPay { haczhu: fold(q) }
}
fn zg(q: u64) -> TexCell {
    ZhuGet { haczhu: fold(q) }
}
fn floor_all(a: Address, z: u64, d: u32, assets: &[(u64, u64)]) -> Act {
    let mut f = BalanceFloor::new(a.into(), zhu(z), Default::default(), DiamondNumber::from(d));
    for &(s, q) in assets {
        f.assets.push(atom(s, q)).unwrap()
    }
    Act::BalanceFloor(f)
}
fn launch(aa: Address) -> Act {
    let mut x = meta(X, aa, 6);
    x.ticket = BytesW1::from(vec![b'X']).unwrap();
    x.name = BytesW1::from(b"TokenX".to_vec()).unwrap();
    issue(x, zhu(8 * HAC))
}
fn push_one(n: u32, ch: u8) -> Act {
    Act::HacdInscPush(HacdInscPush {
        diamonds: batch(&[n]),
        protocol_cost: WireAmount::from_amount(Amount::zero()),
        engraved_type: 1.into(),
        engraved_content: BytesW1::from(vec![ch]).unwrap(),
    })
}
fn create_inscriptions(
    a: &Account,
    c: &Account,
    m: &Account,
    issuer: &Account,
    b: &Account,
) -> Snap {
    let earlier = Chain::new(addr(issuer));
    let initial = init(
        &earlier,
        H - 2000,
        &[(a, FULL + FEE), (c, FULL + FEE * 10), (m, FULL), (b, FULL)],
    );
    let mut p = seed(&initial, &[(addr(a), &[1]), (addr(c), &[3])], &[]);
    for i in 0..10 {
        p = advance(&p, H - 2000 + 200 * i);
        let mut txs = vec![tx(
            2,
            &[c],
            zhu(FEE),
            0,
            i,
            vec![push_one(3, b'0' + i as u8)],
        )];
        if i == 9 {
            txs.push(tx(2, &[a], zhu(FEE), 0, 10, vec![push_one(1, b'z')]))
        }
        p = decide(&earlier, &p, &txs, "ACCEPT", "");
    }
    reg(&advance(&p, H), X, addr(b), 1, &[(addr(b), 1)])
}
fn t3(signers: &[&Account], gas: u8, fee: u64, offset: u64, acts: Vec<Act>) -> Tx {
    signed(3, signers, &[], zhu(fee), gas, STAMP + offset, acts)
}
fn t2(main: &Account, id: u64, acts: Vec<Act>) -> Tx {
    signed(2, &[main], &[], zhu(FEE), 0, STAMP + id, acts)
}
fn submit(c: &Chain, p: &Snap, txs: &[Tx], expect: &str, reason: &str) -> (Snap, Vec<TxReceipt>) {
    let header = c.candidate(p, txs);
    let mut builder = BlockBuilder::new(header.block().header.clone());
    let h = p.bind().height + 1;
    let time = CLOCK - 2 + u64::from(h > H);
    assert!(time < CLOCK);
    builder.set_timestamp(time);
    for t in &header.block().txs {
        builder.push_transaction(t.clone()).unwrap()
    }
    builder.update_mrklroot();
    let block = builder
        .finalize(
            mainnet::X16rs::HASH,
            mainnet::params::address_policy().context(),
        )
        .unwrap();
    let id = |s: &Snap, t: &Tx| {
        CoreStateRead::wrap(&reader(s))
            .tx_exist(&t.id())
            .unwrap()
            .map(|h| h.uint())
    };
    match c.run(p, &block) {
        Ok(out) => {
            audit::base_bill(c.miner, p, &out.snapshot, txs, out.step.receipts().unwrap());
            assert_eq!(expect, "ACCEPT");
            for t in txs {
                assert_eq!(id(p, t), None);
                assert_eq!(id(&out.snapshot, t), Some(h))
            }
            (
                out.snapshot,
                out.step.receipts().unwrap().transactions[1..].to_vec(),
            )
        }
        Err(e) => {
            assert_eq!(expect, "REJECT", "{e}");
            stop(&e, reason);
            (p.clone(), vec![])
        }
    }
}
fn list(s: &Snap, a: Address) -> Vec<(u64, u64)> {
    balance(s, a)
        .assets
        .as_list()
        .iter()
        .map(|x| (x.serial.uint(), x.amount.uint()))
        .collect()
}
fn delivery(rs: &[TxReceipt], want: &[(Address, Address, &[u32])]) {
    let found = events(rs)
        .into_iter()
        .filter_map(|e| match e {
            EventData::TexDelivery {
                from,
                to,
                asset: TransferAsset::Diamond(ns),
            } => Some((from, to, ns)),
            _ => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(
        found,
        want.iter()
            .map(|&(from, to, list)| (from, to, batch(list)))
            .collect::<Vec<_>>()
    );
}
fn failure(i: usize) -> &'static str {
    match i {
        3 => "sat",
        4 | 35 => "coin settlement",
        5 | 21 => "asset <1025> settlement",
        6 => "segment|consecutive|contiguous|tex",
        7 | 8 => "diamond|hacd",
        10 | 41 | 54 => "insufficient|balance|not enough",
        12 => "same|self|equal",
        17 => "overflow|fold|exceed|too large",
        19 | 23 => "asset|limit",
        25 | 26 => "already|exist",
        27 => "asset|registered",
        31..=33 => "gas",
        34 => "projected|condition|diamond",
        36 | 38 => "exist|duplicate",
        39 | 47 | 57 => "sign",
        49 => "fee|cost",
        50 | 51 => "200|height|interval",
        55 | 60 => "floor",
        _ => "",
    }
}
#[test]
fn composite_exchange() {
    let [a0, b0, c, m0, miner, prior] =
        ["MIX A", "MIX B", "MIX C", "MIX M", "MIX miner", "MIX prior"].map(account);
    let chain = Chain::new(addr(&miner));
    let historical = std::cell::OnceCell::new();
    rows("MIX", |i, r| {
        let a = &a0;
        let b = if i == 11 { a } else { &b0 };
        let m = match i {
            12 | 13 => b,
            14 => a,
            _ => &m0,
        };
        let [aa, bb, cc, mm] = [a, b, &c, m].map(addr);
        let o = Address::default();
        let at = AddrOrPtr::from_ptr(0);
        let mut p = init(
            &chain,
            H,
            &[(a, FULL), (b, FULL), (&c, FULL), (m, FULL), (&miner, FULL)],
        );
        let mut sign = vec![m];
        let mut before = vec![];
        let mut after = vec![];
        let mut jump = 0;
        let mut gas = 56;
        let mut fee = FEE;
        let mut actions = vec![];
        match i {
            1..=8 => {
                p = fund(&fund(&fund(&p, aa, 7), bb, 0), cc, 0);
                p = reg(&reg(&p, X, aa, 4, &[(aa, 4)]), Y, bb, 3, &[(bb, 3)]);
                p = seed(&p, &[(aa, &[1, 2]), (bb, &[4])], &[]);
                let mut first = vec![
                    get(Y, 3),
                    sell(X, 4),
                    zp(7),
                    names(&[1, 2]),
                    CondDiaProjectedEq { diamond: fold(0) },
                    SatGet { satnum: fold(3) },
                    DirectedSatPay {
                        to: at,
                        satnum: fold(3),
                    },
                ];
                if i == 8 {
                    first.push(DirectedDiaPay {
                        to: at,
                        diamonds: batch(&[2]),
                    })
                }
                let alpha = trade(a, first);
                let beta = trade(
                    b,
                    vec![
                        get(X, if i == 4 || i == 5 { 3 } else { 4 }),
                        sell(Y, if i == 5 { 2 } else { 3 }),
                        zg(if i == 4 { 4 } else { 5 }),
                        diamonds(1),
                        CondDiaActualEq { diamond: fold(1) },
                        CondDiaProjectedEq { diamond: fold(2) },
                        DirectedSatGet {
                            from: at,
                            satnum: fold(3),
                        },
                        SatPay { satnum: fold(3) },
                    ],
                );
                let gamma = trade(
                    &c,
                    vec![
                        zg(2),
                        diamonds(1),
                        CondDiaActualEq { diamond: fold(0) },
                        CondDiaProjectedEq { diamond: fold(1) },
                    ],
                );
                let f = floor_all(bb, 5, 2, &[(X, 4)]);
                actions = match i {
                    2 => vec![gamma, alpha, beta, f],
                    3 => vec![gamma, beta, alpha, f],
                    6 => vec![alpha, beta, f, gamma],
                    7 => {
                        sign.push(b);
                        vec![alpha, gamma, beta, f, send(bb, cc, 1)]
                    }
                    _ => vec![alpha, beta, gamma, f],
                };
            }
            9..=14 | 36..=41 => {
                let twice = (36..=39).contains(&i);
                let multiplier = if twice { 2 } else { 1 };
                p = fund(&p, aa, 5 * multiplier);
                if bb != aa {
                    p = fund(&p, bb, 0)
                }
                p = fund(
                    &p,
                    mm,
                    match i {
                        14 => 3050005,
                        36..=39 => FULL,
                        40 | 41 => 1354000,
                        _ => 3050000,
                    },
                );
                p = reg(
                    &reg(&p, X, aa, 3 * multiplier, &[(aa, 3 * multiplier)]),
                    Y,
                    bb,
                    2 * multiplier,
                    &[(bb, 2 * multiplier)],
                );
                let u = trade(
                    a,
                    vec![
                        get(Y, 2),
                        sell(X, 3),
                        if i == 14 {
                            zeq(5)
                        } else {
                            DirectedZhuPay {
                                to: at,
                                haczhu: fold(5),
                            }
                        },
                    ],
                );
                let v = trade(
                    b,
                    vec![
                        sell(Y, 2),
                        get(X, 3),
                        if i == 13 {
                            zeq(5)
                        } else {
                            DirectedZhuGet {
                                from: at,
                                haczhu: fold(5),
                            }
                        },
                    ],
                );
                actions = if i == 10 { vec![v, u] } else { vec![u, v] };
                if twice {
                    let mut dup = actions.clone();
                    if i == 39 {
                        dup.push(payment(mm, aa, o, Y, 1))
                    }
                    after.push(t3(
                        &[m],
                        gas,
                        if i == 39 { FEE } else { 20000 },
                        u64::from(i == 37 || i == 39),
                        dup,
                    ));
                    if i == 38 {
                        jump = 1
                    }
                }
                if i >= 40 {
                    gas = 44;
                    fee = 166000 + (i - 40) as u64
                }
            }
            15..=21 => {
                let x = match i {
                    16 => Q - 1,
                    17 => Q,
                    19 => 2,
                    _ => 1,
                };
                p = reg(&reg(&p, X, aa, x, &[(aa, x)]), Y, bb, 1, &[(bb, 1)]);
                if matches!(i, 18 | 19) {
                    for s in 1027..=1045 {
                        p = reg(&p, s, aa, 1, &[(aa, 1)])
                    }
                }
                let (left, right) = if i >= 20 {
                    before.push(t2(a, 0, vec![payment(aa, aa, o, X, 1)]));
                    let mut rhs = vec![sell(Y, 1)];
                    if i == 20 {
                        rhs.insert(0, sell(X, 1))
                    }
                    (
                        vec![
                            get(X, 1),
                            DirectedAssetPay {
                                to: bb.into(),
                                asset: atom(X, 1),
                            },
                            get(Y, 1),
                        ],
                        rhs,
                    )
                } else {
                    let large = matches!(i, 16 | 17);
                    let mut lhs = vec![get(X, 1)];
                    if i != 17 {
                        lhs.push(CondAssetEq {
                            asset: atom(X, if large { Q } else { x + 1 }),
                        })
                    }
                    lhs.extend([sell(X, if large { Q } else { 2 }), get(Y, 1)]);
                    (lhs, vec![get(X, if large { Q - 1 } else { 1 }), sell(Y, 1)])
                };
                actions = vec![trade(a, left), trade(b, right)]
            }
            22..=28 => {
                p = reg(&p, Y, bb, 1, &[(bb, 1)]);
                if matches!(i, 23 | 24) {
                    for s in 1027..=1045 {
                        p = reg(&p, s, bb, 1, &[(bb, 1)])
                    }
                }
                p = seed(&p, &[(bb, &[3])], &[]);
                let left = trade(a, vec![sell(X, 6), get(Y, 1), diamonds(1)]);
                let mut cells = vec![get(X, 6), sell(Y, 1), names(&[3])];
                if i == 24 {
                    cells.swap(0, 1)
                }
                let right = trade(b, cells);
                let f = floor_all(aa, 0, 1, &[(Y, 1)]);
                actions = if i == 27 {
                    vec![left, right, launch(aa), f]
                } else {
                    vec![launch(aa), left, right, f]
                };
                if i == 25 || i == 26 {
                    after.push(t2(b, 1, vec![payment(bb, bb, o, X, 6)]));
                    after.push(t2(m, 2, vec![launch(aa)]));
                    if i == 26 {
                        jump = 1
                    }
                }
                if i == 28 {
                    sign.push(b);
                    actions.push(payment(mm, bb, o, X, 6))
                }
            }
            29..=35 => {
                p = reg(&reg(&p, Y, aa, 3, &[(aa, 3)]), X, bb, 4, &[(bb, 4)]);
                p = seed(&p, &[(bb, &[1, 2])], &[]);
                gas = match i {
                    29 | 31 => 44,
                    32 | 33 => 43,
                    _ => 56,
                };
                let cells = vec![
                    get(X, 2),
                    sell(Y, 1),
                    diamonds(1),
                    CondDiaProjectedAtMost {
                        diamond: fold(if i == 35 { 3 } else { 2 }),
                    },
                ];
                let k = trade(b, vec![sell(X, 4), get(Y, 2), names(&[1, 2])]);
                if i == 30 || i == 31 {
                    actions.push(trade(a, cells.clone()));
                    actions.push(trade(a, cells))
                } else {
                    actions.push(bundle(a, cells, if i >= 34 { 3 } else { 2 }))
                }
                if i == 33 {
                    actions.insert(0, k)
                } else {
                    actions.push(k)
                }
                if i <= 31 {
                    actions.push(floor_all(aa, 0, 2, &[(X, 4), (Y, 1)]))
                }
            }
            42..=45 => {
                p = reg(&p, X, bb, 1, &[(bb, 1)]);
                p = seed(&p, &[(aa, &[1, 2, 3, 4, 5]), (bb, &[6])], &[]);
                let mut left = vec![names(&[2]), names(&[1]), get(X, 1)];
                if i >= 44 {
                    left.push(diamonds(1))
                }
                let right = match i {
                    42 => vec![sell(X, 1), diamonds(2)],
                    43 => vec![sell(X, 1), diamonds(1), diamonds(1)],
                    _ => vec![sell(X, 1), diamonds(1)],
                };
                let (u, v) = (trade(a, left), trade(b, right));
                actions = if i == 45 { vec![v, u] } else { vec![u, v] };
            }
            46..=52 => {
                p = fund(
                    historical.get_or_init(|| create_inscriptions(a, &c, m, &prior, b)),
                    addr(&miner),
                    FULL,
                );
                let owners = if matches!(i, 47 | 48) {
                    vec![a, &c]
                } else {
                    vec![b, &c]
                };
                sign.extend(&owners);
                let e = trade(a, vec![names(&[1]), get(X, 1)]);
                let f = trade(b, vec![sell(X, 1), diamonds(1)]);
                let mv = Act::HacdInscMove(HacdInscMove {
                    from_diamond: name(1),
                    to_diamond: name(3),
                    index: 0.into(),
                    protocol_cost: Amount::coin(if i == 49 { 19 } else { 20 }, 246),
                });
                actions = if i == 48 {
                    vec![req(&owners), mv, e, f]
                } else {
                    vec![req(&owners), e, f, mv]
                };
                if i >= 50 {
                    after.push(t2(b, 1, vec![one(aa, 1)]));
                    after.push(t2(a, 2, vec![push_one(1, b'n')]));
                    jump = match i {
                        51 => 199,
                        52 => 200,
                        _ => 0,
                    };
                }
            }
            53..=60 => {
                let k = ch::opened(
                    aa,
                    bb,
                    zhu(2 * HAC),
                    zhu(HAC),
                    H - if i == 54 { 9999 } else { 10000 },
                    1,
                );
                p = reg(
                    &ch::load(&fund(&fund(&p, aa, 0), bb, 0), &k, 3 * HAC as u128 * 100),
                    X,
                    bb,
                    1,
                    &[(bb, 1)],
                );
                let left = trade(a, vec![zp(200200000), get(X, 1)]);
                let right = trade(b, vec![zg(200200000), sell(X, 1)]);
                let floor = floor_all(bb, 300300000, 0, &[]);
                let op = Act::ChannelOpen(ChannelOpen {
                    channel_id: ch::key(),
                    left_bill: AddrHac {
                        address: aa,
                        amount: Amount::zero(),
                    },
                    right_bill: AddrHac {
                        address: bb,
                        amount: zhu(300300000),
                    },
                });
                actions = vec![ch::close(), left, right, floor, op];
                if i == 55 {
                    actions.swap(3, 4)
                }
                sign.extend([a, b]);
                if i >= 56 {
                    let owners = if i == 57 { vec![b] } else { vec![a, b] };
                    let mut signed = vec![m];
                    signed.extend(&owners);
                    let mut reverse = vec![
                        req(&owners),
                        ch::close(),
                        trade(b, vec![zp(300300000), get(X, 1)]),
                        trade(a, vec![zg(300300000), sell(X, 1)]),
                    ];
                    if i == 60 {
                        reverse.push(floor_all(bb, 300301, 0, &[(X, 1)]))
                    }
                    after.push(t3(&signed, 56, FEE, 1, reverse));
                    if i >= 58 {
                        jump = if i == 58 { 9999 } else { 10000 }
                    }
                }
            }
            _ => unreachable!(),
        }
        let main = t3(&sign, gas, fee, before.len() as u64, actions.clone());
        if matches!(i, 36..=38) {
            assert_eq!(main.id() == after[0].id(), i != 37);
            assert_ne!(main.hash(), after[0].hash())
        }
        before.push(main);
        before.extend(after);
        let end = if jump == 0 {
            before.len()
        } else {
            before.len() - 1
        };
        let why = failure(i);
        let (mut out, mut rc) = submit(
            &chain,
            &p,
            &before[..end],
            if jump == 0 { r[8] } else { "ACCEPT" },
            why,
        );
        let mut attempted = 0;
        for j in 0..end {
            let (used, failed) = measure(&chain, &p, &before[..end], j);
            attempted += used;
            if failed {
                break;
            }
        }
        if jump > 0 {
            let par = advance(&out, H + jump);
            let (tip, bills) = submit(&chain, &par, &before[end..], r[8], why);
            attempted += measure(&chain, &par, &before[end..], 0).0;
            out = tip;
            rc.extend(bills)
        }
        let expected = match i {
            1 | 2 | 4 | 5 | 7 => 2664,
            8 => 2745,
            9 | 11 | 40 | 41 => 2376,
            12 => 1188,
            13 | 14 => 2367,
            15 | 18 => 2394,
            16 => 2583,
            20 => 2547,
            21 => 2511,
            22 | 24..=26 | 31 | 42 => 2430,
            23 => 1197,
            28 => 2853,
            29 => 2637,
            30 => 3717,
            32 => 1350,
            33 => 1287,
            34 => 1485,
            35 => 2772,
            36 | 38 | 39 => 2376,
            37 => 4752,
            43..=45 => 2466,
            46 | 48 | 50..=52 => 2520,
            47 | 49 => 2358,
            53 | 55 | 57 => 2340,
            56 | 58..=60 => 4680,
            _ => 0,
        };
        assert_eq!(attempted, expected, "attempted gas");
        verify_result(i, &p, &out, &rc, chain.miner, aa, bb, cc, mm, fee);
        mix_follow::follow(i, &chain, &p, &out, [a, b, &c, m], &actions, &before);
    })
}
fn verify_result(
    i: usize,
    p: &Snap,
    out: &Snap,
    rc: &[TxReceipt],
    miner: Address,
    a: Address,
    b: Address,
    c: Address,
    m: Address,
    fee: u64,
) {
    let paid = if rc.is_empty() {
        0
    } else {
        fee + (rc.len() as u64 - 1) * FEE + if i == 37 { FEE } else { 0 }
    };
    let got = paid - if matches!(i, 20 | 26 | 52) { 9000 } else { 0 };
    let extra = if rc.is_empty() {
        0
    } else {
        match i {
            22..=28 => 8 * HAC,
            46..=52 => HAC / 5,
            _ => 0,
        }
    };
    let gas = check_fees(p, out, paid, got, extra);
    assert_eq!(
        gas,
        rc.iter().map(|r| r.gas_charged as u64).sum::<u64>() * PRICE
    );
    let blocks = if rc.is_empty() {
        0
    } else if matches!(i, 52 | 58 | 59) {
        2
    } else {
        1
    };
    assert_eq!(zbal(out, miner), FULL + blocks * 8 * HAC + got);
    if rc.is_empty() {
        assert_eq!(mint(out), mint(p));
        for who in [a, b, c, m] {
            assert_eq!(balance(out, who), balance(p, who))
        }
        assert_eq!(ch::channel(out), ch::channel(p));
        return;
    }
    let burned = matches!(i, 20 | 26 | 28);
    assert_eq!(
        counters(out).blackhole_asset_burn_count.uint()
            - counters(p).blackhole_asset_burn_count.uint(),
        u64::from(burned)
    );
    let other_payers = match i {
        20 | 26 => FEE,
        51 => FEE,
        52 => 2 * FEE,
        _ => 0,
    };
    let credit = if i == 13 { 5 } else { 0 };
    let debit = if i == 14 { 5 } else { 0 };
    assert_eq!(
        zbal(out, m),
        zbal(p, m) + credit + other_payers - debit - gas - paid - extra
    );
    let cash = |who, q| assert_eq!(zbal(out, who), q);
    for who in [a, b, c, m] {
        assert_eq!(balance(out, who).satoshi.uint(), 0)
    }
    let j = (1027..=1045).map(|s| (s, 1)).collect::<Vec<_>>();
    match i {
        1 | 2 => {
            assert_eq!(list(out, a), vec![(Y, 3)]);
            assert_eq!(list(out, b), vec![(X, 4)]);
            cash(a, 0);
            cash(b, 5);
            cash(c, 2);
            let (one, two) = if i == 1 { (b, c) } else { (c, b) };
            rights(p, out, a, &[]);
            rights(p, out, b, &[4, i as u32]);
            rights(p, out, c, &[3 - i as u32]);
            delivery(rc, &[(a, one, &[1]), (a, two, &[2])])
        }
        9 | 11 | 13 | 14 | 40 => {
            if i == 11 {
                assert_eq!(list(out, a), vec![(Y, 2), (X, 3)]);
                cash(a, 5)
            } else {
                assert_eq!(list(out, a), vec![(Y, 2)]);
                assert_eq!(list(out, b), vec![(X, 3)]);
                if a != m {
                    cash(a, 0)
                }
                if b != m {
                    cash(b, 5)
                }
            }
            cash(
                m,
                match i {
                    13 => 1856505,
                    14 => 1856500,
                    40 => 0,
                    _ => 1852000,
                },
            )
        }
        15 | 16 | 18 | 20 => {
            let mut owned = if i == 18 { j } else { vec![] };
            owned.push((Y, 1));
            assert_eq!(list(out, a), owned);
            let n = if i == 16 { Q - 1 } else { 1 };
            assert_eq!(amount(out, b, X), if i == 20 { 0 } else { n });
            assert_eq!(
                CoreStateRead::wrap(&reader(out))
                    .asset(&fold(X))
                    .unwrap()
                    .unwrap()
                    .supply
                    .uint(),
                n
            );
            if i == 20 {
                cash(a, FULL - FEE)
            }
        }
        22 | 24 | 26 | 28 => {
            assert_eq!(list(out, a), vec![(Y, 1)]);
            let mut owned = if i == 24 { j } else { vec![] };
            if !burned {
                owned.push((X, 6))
            }
            assert_eq!(list(out, b), owned);
            let Act::AssetCreate(creation) = launch(a) else {
                unreachable!()
            };
            assert_eq!(
                CoreStateRead::wrap(&reader(out))
                    .asset(&fold(X))
                    .unwrap()
                    .unwrap(),
                creation.metadata
            );
            assert_eq!(
                mint(out).created_asset.uint(),
                mint(p).created_asset.uint() + 1
            );
            assert_eq!(
                mint(out).asset_issue_burn_238.uint(),
                mint(p).asset_issue_burn_238.uint() + 80_000_000_000
            );
            rights(p, out, a, &[3]);
            rights(p, out, b, &[]);
            delivery(rc, &[(b, a, &[3])]);
            cash(b, FULL - if i == 26 { FEE } else { 0 })
        }
        29 | 30 => {
            assert_eq!(list(out, a), vec![(Y, 1), (X, 4)]);
            assert_eq!(list(out, b), vec![(Y, 2)]);
            rights(p, out, a, &[1, 2]);
            rights(p, out, b, &[]);
            delivery(rc, &[(b, a, &[1]), (b, a, &[2])]);
            let rounds = events(rc)
                .into_iter()
                .filter_map(|e| match e {
                    EventData::TexEscrow {
                        owner,
                        cell,
                        repeat,
                        ..
                    } if owner == a => Some((cell, repeat)),
                    _ => None,
                })
                .collect::<Vec<_>>();
            let r = if i == 29 { 1 } else { 0 };
            assert_eq!(rounds, vec![(0, 0), (1, 0), (2, 0), (0, r), (1, r), (2, r)])
        }
        37 => {
            cash(a, 0);
            cash(b, 10);
            assert_eq!(list(out, a), vec![(Y, 4)]);
            assert_eq!(list(out, b), vec![(X, 6)])
        }
        38 => {
            cash(a, 5);
            cash(b, 5);
            for who in [a, b] {
                assert_eq!(amount(out, who, X), 3);
                assert_eq!(amount(out, who, Y), 2)
            }
        }
        42..=45 => {
            assert_eq!(list(out, a), vec![(X, 1)]);
            assert!(list(out, b).is_empty());
            rights(
                p,
                out,
                a,
                match i {
                    42 => &[5, 4, 3],
                    43 => &[4, 5, 3],
                    44 => &[5, 2, 3, 4],
                    _ => &[1, 5, 3, 4],
                },
            );
            rights(
                p,
                out,
                b,
                match i {
                    42 | 43 => &[6, 2, 1],
                    44 => &[6, 1],
                    _ => &[6, 2],
                },
            );
            if i == 42 {
                delivery(rc, &[(a, b, &[2, 1])])
            } else {
                delivery(
                    rc,
                    &[
                        (a, if i == 44 { a } else { b }, &[2]),
                        (a, if i == 45 { a } else { b }, &[1]),
                    ],
                )
            }
        }
        46 | 48 | 51 | 52 => {
            let back = i >= 51;
            rights(p, out, a, if back { &[1] } else { &[] });
            rights(p, out, b, if back { &[] } else { &[1] });
            rights(p, out, c, &[3]);
            let new = i == 52;
            let first = primary(
                if back { a } else { b },
                if new { H + 200 } else { H },
                if new { vec![content(1, b"n")] } else { vec![] },
            );
            let mut data = (b'0'..=b'9')
                .map(|ch| content(1, &[ch]))
                .collect::<Vec<_>>();
            data.push(content(1, b"z"));
            assert_eq!(read(out, 1), first);
            assert_eq!(read(out, 3), primary(c, H, data));
            assert_eq!(amount(out, a, X), 1);
            assert_eq!(amount(out, b, X), 0);
            let t = mint(out);
            assert_eq!(t.dia_insc_move.uint(), 1);
            assert_eq!(t.dia_insc_live_diamond.uint(), 1 + u64::from(new));
            assert_eq!(t.dia_insc_push.uint(), 11 + u64::from(new));
            assert_eq!(t.diamond_engraved.uint(), 11 + u64::from(new));
            assert_eq!(t.diamond_insc_burn_238.uint(), 2_000_000_000);
            cash(a, FULL - if new { FEE } else { 0 });
            cash(b, FULL - if back { FEE } else { 0 });
            delivery(rc, &[(a, b, &[1])])
        }
        53 | 56 | 58 | 59 | 60 => {
            let closed = matches!(i, 56 | 58 | 59);
            let k = ch::opened(a, b, Amount::zero(), zhu(300300000), H, 2);
            assert_eq!(
                ch::channel(out),
                Some(if closed {
                    ch::closed(k, out.bind().height)
                } else {
                    k
                })
            );
            assert_eq!(amount(out, a, X), u64::from(!closed));
            assert_eq!(amount(out, b, X), u64::from(closed));
            cash(a, if closed { 300300000 } else { 0 });
            cash(b, if i == 59 { 300300 } else { 0 });
            let totals = mint(out);
            assert_eq!(totals.channel_open_total.uint(), 2);
            assert_eq!(totals.channel_close_total.uint(), 1 + u64::from(closed));
            assert_eq!(totals.opening_channel.uint(), u64::from(!closed));
            assert_eq!(
                totals.channel_deposit_238.uint(),
                if closed { 0 } else { 30030000000 }
            );
            assert_eq!(
                totals.channel_closed_hac_volume_238.uint(),
                if closed { 60030000000 } else { 30000000000 }
            );
            assert_eq!(
                totals.channel_interest_238.uint(),
                if i == 59 { 60030000 } else { 30000000 }
            )
        }
        _ => unreachable!(),
    }
}

// The frozen validation clock applies to draft replay too. Check every prefix
// against that clock before measuring the next transaction on its own draft.
fn measure(c: &Chain, p: &Snap, txs: &[Tx], i: usize) -> (i64, bool) {
    use base::{ExecSession, GasMeter, types::Transaction};
    use engine::{ExecutionConfig, TrialOutcome};
    let hdr = c.candidate(p, txs);
    let mut trial = c
        .engine
        .begin_candidate_trial(p.clone(), &hdr.block().txs[0], CLOCK)
        .unwrap();
    for tx in &txs[..i] {
        assert!(matches!(
            trial.try_tx(tx).unwrap(),
            TrialOutcome::Applied(_)
        ));
    }
    let Transaction::Standard(body) = txs[i].tx() else {
        unreachable!()
    };
    trial
        .with_draft(&txs[i], 56, None, |ledger, _, ext| {
            let mut gas = GasMeter::unstarted();
            let err = protocol::exec::execute_standard_with_rules(
                body,
                &mut ExecSession::new(ledger, &mut gas, ext),
                mainnet::Mainnet.tx_rules(),
                Some(i + 1),
            )
            .err();
            note(format!(
                "mix index={} attempted={} error={err:?}",
                i + 1,
                gas.used()
            ));
            Ok((gas.used(), err.is_some()))
        })
        .unwrap()
}
