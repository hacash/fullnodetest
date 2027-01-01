//! Ordered, signed payments. The opening positions, bodies and expected
//! balances below are separate transcriptions of the frozen PAY rules.
use crate::{common::*, s::*, validation::*};
use base::{CoreStateRead, action::TransferAsset};
use field::{AddrOrPtr as Ref, Address, Amount as A, AssetAmtW1, Encode, SatoshiAuto};
use protocol::{
    guard::BalanceFloor,
    receipt::EventData,
    transfer::{
        TransferHacFrom, TransferHacFromTo, TransferHacTo, TransferSatFrom, TransferSatFromTo,
        TransferSatTo,
    },
};
use sys::Account;
const K: u64 = 2_100_000_000_000_000;
const MAX: u128 = (1 << 80) - 1;
const X: u128 = 10u128.pow(24);
const H0: u64 = 810001;
fn reserved(j: u32) -> Address {
    let mut v = [0; 21];
    v[17..].copy_from_slice(&j.to_be_bytes());
    v.into()
}
fn dep(s: &Snap, a: Address, h: A, n: u64) -> Snap {
    let mut pos = bal(s, a);
    pos.hacash = h;
    pos.satoshi = SatoshiAuto::from_satoshi(&n.into()).unwrap();
    put(s, a, pos)
}
fn sat(s: &Snap, a: Address) -> u64 {
    bal(s, a).satoshi.uint()
}
fn satpay(x: Address, v: u64) -> Act {
    Act::TransferSatTo(TransferSatTo::new(x.into(), v.into()))
}
fn satfrom(x: Address, v: u64) -> Act {
    Act::TransferSatFrom(TransferSatFrom::new(x.into(), v.into()))
}
fn satmove(x: Address, y: Address, v: u64) -> Act {
    Act::TransferSatFromTo(TransferSatFromTo::new(x.into(), y.into(), v.into()))
}
fn bid(keys: &[&Account], list: &[Address], seq: u64, acts: Vec<Act>) -> Tx {
    signed(2, keys, list, A::mei(1), 0, NOW - 300 + seq, acts)
}
fn opening(bank: &Book, other: &Account, k: usize, q: u64, h: u64, fix: bool) -> Snap {
    let (m, a, b, c) = (bank.aa, bank.bb, bank.cc, addr(other));
    let mh = match k {
        1 | 4 | 11 | 19..=22 | 24 | 25 | 28 | 29 | 31..=47 | 50 => 1,
        2 | 26 | 27 | 30 => 2,
        3 => 7,
        5..=10 => 0,
        12..=18 => 9,
        23 => 5,
        _ => unreachable!(),
    };
    let (ah, an, bh, bn) = match k {
        1 => (7, 0, 2, 0),
        2 => (7, 0, 0, 0),
        4 => (4, 0, 0, 0),
        5 | 6 | 45 => (5, 0, 0, 0),
        7 => (6, 0, 0, 0),
        8..=10 => (9, 0, 0, 0),
        11 => (q, 0, 0, 0),
        19 | 20 | 46 | 47 => (2, 0, 0, 0),
        26 | 27 => (6, if k == 26 { 9 } else { 8 }, 0, 1),
        28 => (0, 32, 3, 31),
        32 => (0, K, 0, 0),
        33 => (0, 1, 0, K - u64::from(fix)),
        36 => (1, 0, if fix { 1 } else { 2 }, 0),
        39 => (1, 0, 1, 0),
        34..=43 => (1, 0, 0, 0),
        44 => (5, 9, 0, 0),
        50 => (3, q, 5, K - q),
        _ => (0, 0, 0, 0),
    };
    let mut p = fund(&bank.parent(h), m, mh * ONE);
    if ah + an > 0 {
        p = dep(&p, a, A::mei(ah), an)
    }
    if bh + bn > 0 {
        p = dep(&p, b, A::mei(bh), bn)
    }
    if k == 40 || k == 41 {
        p = dep(&p, b, A::coin_u128(MAX - 1, 224), 0)
    }
    if k == 7 {
        p = fund(&p, c, ONE)
    }
    p
}
fn build_txs(bank: &Book, other: &Account, k: usize, q: u64, fix: bool) -> Vec<Tx> {
    let (m, a, b, c, z) = (bank.aa, bank.bb, bank.cc, addr(other), reserved(0));
    let (km, ka, kb) = (&bank.a, &bank.b, &bank.c);
    let f = A::mei;
    let ptr = Ref::from_ptr;
    let r = Ref::Addr;
    let to = |p, n| Act::TransferHacTo(TransferHacTo::new(p, f(n)));
    let get = |p, n| Act::TransferHacFrom(TransferHacFrom::new(p, f(n)));
    let mv = |p, d, n| Act::TransferHacFromTo(TransferHacFromTo::new(p, d, f(n)));
    let x = A::coin(1, 224);
    let mut keys = vec![km];
    if matches!(k,1|4..=7|11|19|20|26..=29|32..=47|50) || k == 2 && fix {
        keys.push(ka)
    }
    if k == 1 || k == 11 || k == 41 && !fix {
        keys.push(kb)
    }
    if k == 11 {
        keys.push(other)
    }
    let list = match k {
        1 | 2 => vec![m, a, b],
        3 => vec![m, b],
        4 | 19 | 20 | 29 => vec![m, a],
        21 | 22 => vec![m],
        _ => vec![],
    };
    let acts = match k {
        1 => vec![
            get(ptr(1), 3),
            pay(b, f(2)),
            mv(r(a), ptr(2), 4),
            mv(ptr(2), ptr(0), 5),
        ],
        2 => vec![pay(b, f(1)), mv(ptr(1), ptr(2), 7)],
        3 => vec![mv(ptr(0), r(b), 3), to(ptr(1), 2), floor(b, f(5), 0)],
        4 => vec![from(a, f(2)), to(ptr(if fix { 1 } else { 2 }), 1)],
        5 | 6 => {
            let mut v = vec![from(a, f(5)), pay(b, f(4)), floor(m, f(1), 0)];
            if k == 6 && !fix {
                v.swap(0, 1)
            }
            v
        }
        7 => {
            let mut v = vec![
                bid(
                    &keys,
                    &[],
                    1,
                    vec![from(a, f(5)), pay(b, f(5)), floor(b, f(5), 0)],
                ),
                bid(&[other, ka], &[], 2, vec![move_hac(a, m, f(1))]),
            ];
            if fix {
                v.reverse()
            }
            return v;
        }
        8..=10 => {
            let first = bid(&[ka], &[], 1, vec![pay(b, f(8))]);
            let second = bid(
                &[kb],
                &[],
                2,
                vec![pay(c, f(if k == 8 || fix { 7 } else { 8 }))],
            );
            return match k {
                9 if fix => vec![first],
                10 => vec![second],
                _ => vec![first, second],
            };
        }
        11 => vec![
            move_hac(a, b, f(q)),
            move_hac(b, c, f(q)),
            move_hac(c, a, f(q)),
        ],
        12 => vec![
            floor(m, f(9), 0),
            pay(a, f(6)),
            floor(m, f(3), 0),
            pay(b, f(2)),
        ],
        13 => {
            let mut v = vec![floor(a, f(6), 0), pay(a, f(6))];
            if fix {
                v.reverse()
            }
            v
        }
        14..=17 => {
            let mut g = BalanceFloor::new(a.into(), f(6), 0u64.into(), 0u32.into());
            match k {
                14 => {
                    if !fix {
                        g.hacash = f(7)
                    }
                    g.satoshi = 1u64.into();
                    g.diamond = 1u32.into()
                }
                15 if !fix => g.hacash = A::zero(),
                16 => {
                    g.hacash = if fix {
                        A::zero()
                    } else {
                        A::from("-1:248").unwrap()
                    };
                    g.satoshi = 1u64.into()
                }
                17 if !fix => g.assets = AssetAmtW1::from(vec![asset(7, 1), asset(7, 2)]).unwrap(),
                _ => (),
            }
            vec![pay(a, f(6)), Act::BalanceFloor(g)]
        }
        18 => {
            let mut v = vec![floor(m, f(8), 0), floor(m, f(9), 0)];
            if fix {
                v.push(pay(a, f(1)))
            }
            v
        }
        19 | 20 => vec![
            mv(r(a), ptr(1), if fix { 2 } else { 3 }),
            move_hac(a, m, f(2)),
        ],
        21 | 22 => vec![to(ptr(0), u64::from(fix))],
        23 => vec![from(m, f(5)), pay(b, f(4))],
        24 => {
            let contract = contract_id(m, 2).to_addr();
            let target = if fix { m } else { contract };
            vec![move_hac(target, target, f(1))]
        }
        25 => vec![pay(if fix { m } else { a }, f(0))],
        26 => vec![
            satfrom(a, 4),
            satpay(b, 3),
            satmove(a, b, 5),
            move_hac(a, b, f(6)),
            floor(b, f(6), 9),
            floor(m, f(2), 1),
        ],
        27 => vec![
            satfrom(a, 4),
            satpay(b, 3),
            move_hac(a, b, f(6)),
            satmove(a, b, if fix { 4 } else { 5 }),
        ],
        28 => {
            return vec![
                bid(&keys, &[], 1, vec![satmove(a, b, 1), floor(b, f(3), 32)]),
                bid(&[kb], &[], 2, vec![satpay(c, 32)]),
            ];
        }
        29 => vec![Act::TransferSatFromTo(TransferSatFromTo::new(
            r(a),
            if fix { r(m) } else { ptr(1) },
            1u64.into(),
        ))],
        30 => vec![pay(a, f(1)), satpay(a, u64::from(fix))],
        31 => vec![satpay(a, K + u64::from(!fix))],
        32 => vec![satmove(a, b, K), floor(b, f(0), K)],
        33 => vec![satmove(a, b, 1)],
        34 => vec![move_hac(a, b, x.clone()), floor(b, x, 0)],
        35..=37 => vec![move_hac(
            a,
            b,
            A::coin(
                1,
                match (k, fix) {
                    (37, false) => 209,
                    (37, true) | (35, false) => 223,
                    _ => 224,
                },
            ),
        )],
        38 | 39 => {
            let w = A::from_unit_byte(223, 10u128.pow(25).to_be_bytes().to_vec()).unwrap();
            assert_eq!(w.tail_len(), 11);
            let mut v = vec![move_hac(a, b, if fix { f(1) } else { w })];
            if k == 39 {
                v.push(floor(b, A::small(20, 247), 0))
            }
            v
        }
        40 => vec![move_hac(a, b, x), floor(b, A::coin_u128(MAX, 224), 0)],
        41 => {
            let mut v = vec![move_hac(a, b, x.clone())];
            if !fix {
                v.extend([move_hac(a, b, x.clone()), move_hac(b, a, x)])
            }
            v
        }
        42 => vec![move_hac(a, z, A::small(6, 237)); 2],
        43 => vec![move_hac(a, z, A::small(12, 237))],
        44 => vec![move_hac(a, z, f(3)), satmove(a, z, 7)],
        45 => {
            let mut v = vec![move_hac(a, z, f(3))];
            if !fix {
                v.push(floor(z, f(1), 0))
            }
            v
        }
        46 => vec![move_hac(a, reserved(u32::MAX - u32::from(!fix)), f(1))],
        47 => vec![
            move_hac(a, reserved(u32::MAX), f(1)),
            floor(reserved(u32::MAX), f(1), 0),
        ],
        50 => vec![
            move_hac(a, b, f(2)),
            satmove(a, b, q),
            floor(b, f(7), K),
            floor(a, f(1), 0),
        ],
        _ => unreachable!(),
    };
    vec![bid(&keys, &list, 1, acts)]
}
fn reject(k: usize) -> Option<&'static str> {
    Some(match k {
        2 => "sign",
        4 => "index|pointer",
        6 | 7 | 9 | 10 | 20 | 27 => "insufficient",
        13 | 14 | 45 => "hacash|hac balance",
        15 => "floor is empty",
        16 => "negative",
        17 => "duplicated",
        18 => "guard",
        22 | 25 => "not positive",
        24 => "non-privkey address cannot transfer HAC to self",
        29 => "transfer to self",
        30 => "amount cannot be empty",
        31 | 33 => "exceeds max",
        35 | 36 | 38 | 41 => "size exceeds max",
        37 => "overflow",
        46 => "reserved|unknown",
        _ => return None,
    })
}
fn control(bank: &Book, other: &Account, k: usize, q: u64, h: u64, gate: &Gate, p: &Snap) {
    let txs = build_txs(bank, other, k, q, true);
    let alt = matches!(k, 33 | 36).then(|| gate.bind(&opening(bank, other, k, q, h, true)));
    let attempt = gate.admit(
        &bank.chain,
        alt.as_ref().unwrap_or(p),
        &gate.build(bank.mm, &txs),
    );
    match k {
        14 | 16 | 29..=31 => {
            let why = failure(attempt, "satoshi|SAT balance");
            assert!(
                why.contains("insufficient")
                    || why.contains("lower than floor")
                    || why.contains("not enough"),
                "{why}"
            )
        }
        37 => {
            failure(attempt, "size exceeds max");
        }
        _ => {
            let s = attempt.unwrap().snapshot;
            let (m, a, b) = (bank.aa, bank.bb, bank.cc);
            match k {
                2 => assert_eq!(zbal(&s, b), 8 * ONE),
                4 => assert_eq!([zbal(&s, m), zbal(&s, a)], [ONE, 3 * ONE]),
                6 => assert_eq!(zbal(&s, b), 4 * ONE),
                7 => assert_eq!(zbal(&s, b), 5 * ONE),
                9 => assert_eq!(zbal(&s, b), 8 * ONE),
                10 => assert_eq!(zbal(&s, addr(other)), 7 * ONE),
                13 | 15 | 17 => assert_eq!(zbal(&s, a), 6 * ONE),
                18 => assert_eq!(zbal(&s, m), 7 * ONE),
                20 => assert_eq!(zbal(&s, m), 2 * ONE),
                22 | 24 | 25 => assert_eq!(zbal(&s, m), 0),
                27 => assert_eq!(sat(&s, b), 8),
                33 => assert_eq!(sat(&s, b), K),
                35 | 36 => assert_eq!(hac(&s, a), A::coin_u128(X - 1, 224)),
                38 => assert_eq!(zbal(&s, b), ONE),
                41 => assert_eq!(hac(&s, b), A::coin_u128(MAX, 224)),
                45 => {
                    assert_eq!(zbal(&s, a), 2 * ONE);
                    assert_eq!(recon(&s).blackhole_burn, A::mei(3))
                }
                46 => assert_eq!(zbal(&s, reserved(u32::MAX)), ONE),
                _ => unreachable!(),
            }
        }
    }
}
fn transferred(k: usize, q: u64, bank: &Book, c: Address, out: &engine::receipts::ExecuteProduct) {
    let (m, a, b, z) = (bank.aa, bank.bb, bank.cc, reserved(0));
    let th = |n, x, y, v| (n, x, y, TransferAsset::Hac(A::mei(v)));
    let ts = |n, x, y, v: u64| (n, x, y, TransferAsset::Sat(v.into()));
    let tiny = (14, a, b, TransferAsset::Hac(A::small(1, 224)));
    let expected = match k {
        1 => vec![
            th(13, a, m, 3),
            th(1, m, b, 2),
            th(14, a, b, 4),
            th(14, b, m, 5),
        ],
        3 => vec![th(14, m, b, 3), th(1, m, b, 2)],
        5 => vec![th(13, a, m, 5), th(1, m, b, 4)],
        8 => vec![th(1, a, b, 8), th(1, b, c, 7)],
        11 => vec![th(14, a, b, q), th(14, b, c, q), th(14, c, a, q)],
        12 => vec![th(1, m, a, 6), th(1, m, b, 2)],
        19 => vec![th(14, a, m, 2)],
        21 => vec![],
        23 => vec![th(1, m, b, 4)],
        26 => vec![
            ts(11, a, m, 4),
            ts(10, m, b, 3),
            ts(12, a, b, 5),
            th(14, a, b, 6),
        ],
        28 => vec![ts(12, a, b, 1), ts(10, b, c, 32)],
        32 => vec![ts(12, a, b, K)],
        34 | 40 => vec![tiny],
        39 => vec![(
            14,
            a,
            b,
            TransferAsset::Hac(
                A::from_unit_byte(223, 10u128.pow(25).to_be_bytes().to_vec()).unwrap(),
            ),
        )],
        42 => vec![(14, a, z, TransferAsset::Hac(A::small(6, 237))); 2],
        43 => vec![(14, a, z, TransferAsset::Hac(A::small(12, 237)))],
        44 => vec![th(14, a, z, 3), ts(12, a, z, 7)],
        47 => vec![th(14, a, reserved(u32::MAX), 1)],
        50 => vec![th(14, a, b, 2), ts(12, a, b, q)],
        _ => unreachable!(),
    };
    let mut actual = vec![];
    for i in 1..out.step.receipts().unwrap().transactions.len() {
        for (_, e) in events(out, i) {
            match e {
                EventData::Transfer { transfer: t } => {
                    actual.push((false, t.action_kind, t.from, t.to, t.asset))
                }
                EventData::Burn { owner, asset, kind } => {
                    actual.push((true, kind, owner, z, asset))
                }
                _ => (),
            }
        }
        if matches!(k, 8 | 28) {
            assert_eq!(actual.len(), i)
        }
    }
    let mut golden = vec![];
    for (n, x, y, v) in expected {
        golden.push((false, n, x, y, v.clone()));
        if y == z {
            golden.push((true, n, x, y, v))
        }
    }
    assert_eq!(actual, golden)
}
fn next(bank: &Book, other: &Account, k: usize, q: u64, s: &Snap) {
    let (m, a, b, c, z) = (bank.aa, bank.bb, bank.cc, addr(other), reserved(0));
    let mut keys = vec![&bank.witness];
    let f = A::mei;
    let acts = match k {
        1 | 3 | 23 | 39 => {
            keys.push(&bank.c);
            vec![from(
                b,
                f(match k {
                    1 => 3,
                    3 => 5,
                    23 => 4,
                    _ => 2,
                }),
            )]
        }
        5 | 12 | 21 => {
            keys = vec![&bank.a, &bank.witness];
            vec![from(bank.ww, f(1)), pay(bank.ww, f(1))]
        }
        8 => {
            keys = vec![other];
            vec![pay(a, f(6))]
        }
        11 | 19 => {
            keys.push(&bank.b);
            vec![from(a, f(q))]
        }
        26 | 28 | 32 | 44 | 50 => {
            let who = match k {
                28 => other,
                44 => &bank.b,
                _ => &bank.c,
            };
            keys.push(who);
            let n = match k {
                26 => 9,
                28 => 32,
                32 => K,
                44 => 2,
                _ => q,
            };
            vec![satmove(addr(who), if k == 44 { b } else { a }, n)]
        }
        34 => {
            keys.push(&bank.c);
            vec![move_hac(b, a, A::small(1, 224)), floor(a, A::mei(1), 0)]
        }
        40 => {
            keys.push(&bank.b);
            vec![move_hac(a, b, A::small(1, 224))]
        }
        42 => vec![pay(z, A::mei(1)), floor(z, A::mei(1), 0)],
        43 => return,
        47 => vec![floor(reserved(u32::MAX), f(1), 0), pay(a, f(1))],
        _ => unreachable!(),
    };
    let out = bank.chain.block(s, &[bid(&keys, &[], 50, acts)]);
    match k {
        5 | 12 | 19 | 21 => {
            failure(out, "insufficient");
        }
        40 => {
            failure(out, "size exceeds max");
        }
        42 => {
            failure(out, "lower than floor");
        }
        _ => {
            let n = out.unwrap();
            match k {
                1 | 3 | 23 | 39 => assert_eq!(zbal(&n, b), 0),
                8 => assert_eq!(zbal(&n, c), 0),
                11 => assert_eq!(zbal(&n, a), 0),
                26 | 32 | 50 => {
                    assert_eq!(sat(&n, b), if k == 50 { K - q } else { 0 });
                    assert_eq!(
                        sat(&n, a),
                        match k {
                            26 => 9,
                            32 => K,
                            _ => q,
                        }
                    )
                }
                28 => assert_eq!(sat(&n, c), 0),
                34 => assert_eq!(hac(&n, a), f(1)),
                44 => {
                    assert_eq!(sat(&n, a), 0);
                    failure(
                        bank.chain
                            .block(s, &[bid(&keys, &[], 51, vec![satmove(a, b, 3)])]),
                        "insufficient",
                    );
                }
                47 => assert_eq!(zbal(&n, reserved(u32::MAX)), ONE),
                _ => unreachable!(),
            }
        }
    }
    let _ = m;
}
fn check(bank: &Book, other: &Account, k: usize, q: u64) {
    let (m, a, b, c, z) = (bank.aa, bank.bb, bank.cc, addr(other), reserved(0));
    let h = match k {
        19 | 21 | 25 => 199999,
        20 | 22 => 200000,
        _ => H0,
    };
    let mut g = Gate::new(bank.mm, h, V - 302, V - 2, V);
    let mut p = g.bind(&opening(bank, other, k, q, h, false));
    let parent_tx = bid(&[&bank.b], &[], 1, vec![pay(b, A::mei(8))]);
    if k == 10 {
        let first = g.build(bank.mm, &[parent_tx.clone()]);
        p = g.admit(&bank.chain, &p, &first).unwrap().snapshot;
        g = Gate::new(bank.mm, h + 1, V - 2, V + 298, V + 300);
        g.parent = first;
        assert_eq!(index(&p, &parent_tx), Some(h));
        assert_eq!(zbal(&p, b), 8 * ONE);
    }
    let txs = build_txs(bank, other, k, q, false);
    let block = g.build(bank.mm, &txs);
    let orig = [m, a, b, c, z].map(|x| p.get(&base::corestate::balance_key(&x)).unwrap());
    let result = g.admit(&bank.chain, &p, &block);
    focal_block();
    if let Some(what) = reject(k) {
        let reason = failure(result, what);
        if matches!(k, 6 | 7 | 9 | 10 | 13 | 14 | 20 | 27 | 45) {
            let who = match k {
                9 | 10 => b,
                13 | 14 | 20 | 27 => a,
                45 => z,
                _ => m,
            };
            assert!(reason.contains(&who.to_readable()), "{reason}")
        }
        for tx in &txs {
            assert_eq!(index(&p, tx), None)
        }
        assert_eq!(
            [m, a, b, c, z].map(|x| p.get(&base::corestate::balance_key(&x)).unwrap()),
            orig
        );
        if k == 10 {
            assert_eq!(index(&p, &parent_tx), Some(h))
        }
        assert_eq!(totals(&p).blackhole_hac_burn_238.uint(), 0);
        assert!(recon(&p).blackhole_burn.is_zero());
        note(format!(
            "Focal rejection {reason}. Corrected sibling follows."
        ));
        control(bank, other, k, q, h, &g, &p);
        return;
    }
    let out = result.unwrap();
    let s = &out.snapshot;
    transferred(k, q, bank, c, &out);
    let tx_count = txs.len() as u64;
    assert_eq!(zbal(s, bank.mm), (reward(h) + tx_count) * ONE);
    let total = totals(s);
    assert_eq!(
        total.tx_fee_pay_total_238.uint(),
        tx_count as u128 * 10_000_000_000
    );
    assert_eq!(
        total.tx_fee_got_total_238.uint(),
        tx_count as u128 * 10_000_000_000
    );
    let f = A::mei;
    let positions = match k {
        1 => [6, 0, 3, 0],
        3 => [1, 0, 5, 0],
        5 | 23 => [0, 0, 4, 0],
        8 => [0, 0, 0, 7],
        11 => [0, q, 0, 0],
        12 => [0, 6, 2, 0],
        19 => [2, 0, 0, 0],
        21 | 32 => [0; 4],
        26 => [1, 0, 6, 0],
        28 | 39 => [0, 0, 2, 0],
        44 => [0, 2, 0, 0],
        47 => [0, 1, 0, 0],
        50 => [0, 1, 7, 0],
        34 | 40 | 42 | 43 => [0; 4],
        _ => unreachable!(),
    };
    let mut expected = positions.map(f);
    if k == 34 || k == 40 {
        expected[1] = A::coin_u128(X - 1, 224);
        expected[2] = A::coin_u128(if k == 40 { MAX } else { 1 }, 224)
    }
    if k == 42 || k == 43 {
        expected[1] = A::coin(100_000_000_000 - 12, 237)
    }
    let holdings = [m, a, b, c].map(|x| hac(s, x));
    let numbers = [m, a, b, c].map(|x| sat(s, x));
    assert_eq!(holdings, expected);
    assert_eq!(
        numbers,
        match k {
            26 => [1, 0, 9, 0],
            28 => [0, 31, 0, 32],
            32 | 50 => [0, 0, K, 0],
            44 => [0, 2, 0, 0],
            _ => [0; 4],
        }
    );
    note(format!("q={q} M,A,B,C HAC={holdings:?} SAT={numbers:?}"));
    if k == 28 {
        let prefix = g
            .admit(&bank.chain, &p, &g.build(bank.mm, &txs[..1]))
            .unwrap();
        assert_eq!(
            [&p, &prefix.snapshot, s].map(|v| bal(v, b).satoshi.size()),
            [1, 2, 1]
        );
    }
    let burn = match k {
        42 | 43 => A::small(12, 237),
        44 => f(3),
        _ => f(0),
    };
    assert_eq!(recon(s).blackhole_burn, burn);
    assert_eq!(
        total.blackhole_hac_burn_238.uint(),
        match k {
            43 => 1,
            44 => 30_000_000_000,
            _ => 0,
        }
    );
    assert_eq!(total.blackhole_sat_burn.uint(), if k == 44 { 7 } else { 0 });
    if matches!(k, 42..=44) {
        assert_eq!(
            CoreStateRead::wrap(&reader(s))
                .balance(&z)
                .unwrap()
                .unwrap()
                .encode(),
            field::Balance::default().encode()
        );
        let silent = Chain {
            engine: engine::Engine::open(
                mainnet::Mainnet,
                engine::memstore::MemStorage::with_receipts(None),
            )
            .unwrap(),
            miner: bank.mm,
        };
        let quiet = g.admit(&silent, &p, &block).unwrap();
        assert!(quiet.step.receipts().is_none());
        assert_eq!(quiet.snapshot.id(), s.id());
        for (key, v) in out.step.delta().changes() {
            assert_eq!(quiet.snapshot.get(key).unwrap(), *v)
        }
    }
    if k == 47 {
        assert_eq!(hac(s, reserved(u32::MAX)), f(1))
    }
    if k == 40 {
        assert_eq!(hac(s, b).byte(), &vec![0xff; 10])
    }
    if k == 39 {
        assert_eq!(hac(s, b).encode(), f(2).encode())
    }
    if !matches!(k, 34 | 40 | 42 | 43) && (k != 50 || q == K) {
        bank.exact(
            s,
            &[m, a, b, c]
                .into_iter()
                .zip(positions.map(|n| n * ONE))
                .collect::<Vec<_>>(),
        )
    }
    next(bank, other, k, q, s)
}
#[test]
fn payment_prefixes() {
    let bank = Book::new();
    let other = account("payment-C");
    for k in (1..=47).chain([50]) {
        for q in if k == 11 {
            1..=100
        } else if k == 50 {
            K..=K
        } else {
            1..=1
        } {
            let mut id = format!("PAY-{k:03}");
            if k == 11 && q > 1 {
                id.push_str(&format!(".{q:03}"))
            }
            verify(&id, "BLOCK", || {
                check(&bank, &other, k, q);
                if k == 50 {
                    incomplete(
                        "Signed maximal s=K and separate partition witnesses. The algebraic argument covers all K inputs, physical block execution does not.",
                    )
                }
            });
        }
    }
    finish()
}

#[test]
fn paired_payment_controls() {
    let bank = Book::new();
    let (m, a, b) = (bank.aa, bank.bb, bank.cc);
    verify("CONTROL.PAY-017", "BLOCK", || {
        use protocol::mainnet::asset::AssetCreate;
        use protocol::transfer::TransferAssetTo;
        let g = Gate::new(bank.mm, H0 - 1, V - 602, V - 302, V);
        let issue = Act::AssetCreate(AssetCreate {
            metadata: crate::era_issuance::metadata(1025, bank.ww),
            protocol_cost: A::mei(8),
        });
        let give = Act::TransferAssetTo(TransferAssetTo::new(a.into(), asset(1025, 3)));
        let t = bid(&[&bank.witness], &[], 66, vec![issue, give]);
        let setup = g.build(bank.mm, &[t]);
        let initial = g.bind(&fund(&bank.parent(H0 - 1), m, 9 * ONE));
        let p = g.admit(&bank.chain, &initial, &setup).unwrap().snapshot;
        assert_eq!(holding(&p, a, 1025), 3);
        assert_eq!(holding(&p, bank.ww, 1025), 97);
        let mut at = Gate::new(bank.mm, H0, V - 302, V - 2, V);
        at.parent = setup;
        for duplicate in [true, false] {
            let mut check = BalanceFloor::new(a.into(), A::mei(6), 0u64.into(), 0u32.into());
            let list = if duplicate {
                vec![asset(1025, 1), asset(1025, 2)]
            } else {
                vec![asset(1025, 3)]
            };
            check.assets = AssetAmtW1::from(list).unwrap();
            let tx = bid(
                &[&bank.a],
                &[],
                67,
                vec![pay(a, A::mei(6)), Act::BalanceFloor(check)],
            );
            let out = at.admit(
                &bank.chain,
                &p,
                &at.build(bank.mm, std::slice::from_ref(&tx)),
            );
            if duplicate {
                failure(out, "duplicated");
                assert_eq!(index(&p, &tx), None);
                assert_eq!(zbal(&p, a), 0);
            } else {
                let s = out.unwrap().snapshot;
                assert_eq!(holding(&s, a, 1025), 3);
                assert_eq!(index(&s, &tx), Some(H0));
                bank.exact(&s, &[(a, 6 * ONE), (m, 2 * ONE)]);
            }
        }
    });
    verify("CONTROL.PAY-024", "BLOCK", || {
        use vmwire::rt::Bytecode::*;
        let nonce = 240;
        let c = contract_id(bank.ww, nonce).to_addr();
        let mut program = vec![];
        // Both tentative postings must be visible inside Permit.
        for (who, want) in [(c, ONE), (b, ONE)] {
            program.extend([PBUF as u8, 22]);
            program.extend(who.encode());
            program.extend([1, ACTVIEW as u8, 3, PBUF as u8, 8]);
            program.extend(want.to_be_bytes());
            program.extend([CU64 as u8, EQ as u8, AST as u8]);
        }
        program.push(END as u8);
        let body = image(vec![hook(55, program.clone()), hook(65, vec![END as u8])]);
        let (p, stored) = bank.install(&bank.parent(H0 - 2), nonce, &body);
        assert_eq!(stored, c);
        let deposit = signed(
            3,
            &[&bank.a],
            &[],
            zhu(10000),
            99,
            NOW - 80,
            vec![pay(c, A::mei(2))],
        );
        let p = bank.chain.block(&p, &[deposit]).unwrap();
        assert_eq!(zbal(&p, c), 2 * ONE);
        for to in [c, b] {
            let tx = signed(
                3,
                &[&bank.a],
                &[],
                zhu(10000),
                99,
                NOW - 70,
                vec![move_hac(c, to, A::mei(1))],
            );
            let out = bank.chain.execute(&p, std::slice::from_ref(&tx));
            let diag = crate::meter::trace(&bank.chain, &p, std::slice::from_ref(&tx), 0);
            assert_eq!(diag.frames.len(), usize::from(to != c));
            note(format!(
                "permit={} gas={:?} frames={:?}",
                to != c,
                diag.cost,
                diag.frames
            ));
            if to == c {
                failure(out, "non-privkey address cannot transfer HAC to self");
                assert_eq!(index(&p, &tx), None);
            } else {
                let s = out.unwrap().snapshot;
                assert_eq!(diag.frames[0].code, program);
                assert_eq!(index(&s, &tx), Some(H0));
                bank.exact(&s, &[(c, ONE), (b, ONE)]);
            }
        }
    });
    verify("CONTROL.PAY-032", "MODEL", || {
        let p = dep(&fund(&bank.parent(H0), m, ONE), a, A::zero(), K);
        let tx = bid(
            &[&bank.a, &bank.b],
            &[],
            22,
            vec![satmove(a, b, K), floor(b, A::zero(), K)],
        );
        let s = bank.chain.block(&p, &[tx]).unwrap();
        assert_eq!([a, b].map(|who| sat(&s, who)), [0, K]);
        for q in [K, K - 1] {
            let mut v = vec![satmove(b, a, q), floor(a, A::zero(), q)];
            if q != K {
                v.push(floor(b, A::zero(), 1))
            }
            let tx = bid(&[&bank.witness, &bank.c], &[], 23, v);
            let end = bank.chain.block(&s, &[tx]).unwrap();
            assert_eq!([a, b].map(|who| sat(&end, who)), [q, K - q]);
            assert_eq!(sat(&s, b), K);
        }
    });
    verify("CONTROL.PAY-040", "BLOCK", || {
        let source = account("pay width independent two HAC");
        let src = addr(&source);
        let p = fund(
            &fund(&fund(&bank.parent(H0 - 1), m, ONE), src, 2 * ONE),
            a,
            ONE,
        );
        let grant = bid(
            &[&bank.witness, &source],
            &[],
            31,
            vec![move_hac(src, b, A::coin_u128(MAX - 1, 224))],
        );
        let p = bank.chain.block(&p, &[grant]).unwrap();
        assert_eq!(hac(&p, src), A::coin_u128(791074180385370825293826, 224));
        let x = A::coin(1, 224);
        let send = move_hac(a, b, x.clone());
        let back = move_hac(b, a, x);
        let first = bid(&[&bank.a, &bank.b], &[], 32, vec![send.clone()]);
        let head = bank.chain.block(&p, &[first]).unwrap();
        assert_eq!(hac(&head, b).byte(), &vec![0xff; 10]);
        assert_eq!(hac(&head, a), A::coin_u128(X - 1, 224));
        let twice = bid(
            &[&bank.a, &bank.b],
            &[],
            32,
            vec![send.clone(), send.clone()],
        );
        let final_tx = bid(
            &[&bank.a, &bank.b, &bank.c],
            &[],
            32,
            vec![send.clone(), send, back],
        );
        for tx in [twice, final_tx.clone()] {
            failure(
                bank.chain.block(&p, std::slice::from_ref(&tx)),
                "size exceeds max",
            );
            assert_eq!(index(&p, &tx), None);
            assert_eq!(hac(&p, b), A::coin_u128(MAX - 1, 224));
        }
        let compact = fund(&p, b, ONE);
        let out = bank.chain.block(&compact, &[final_tx]).unwrap();
        assert_eq!(hac(&out, a), A::coin_u128(X - 1, 224));
        assert_eq!(hac(&out, b), A::coin_u128(X + 1, 224));
        note(
            "The second receipt already fails without the future return. Compact 1 HAC opening allows both and the return.",
        );
    });
    finish()
}
