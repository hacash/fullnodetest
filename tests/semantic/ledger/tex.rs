//! All 34 exchange cells, including FIFO title delivery after a segment.
//! Changes to a failed transaction for the continuation are explicitly
//! separated from the signed focal transaction.
use crate::{common::*, meter, s::*, validation::*};
use base::{CoreStateRead, TransferAsset as Asset};
use field::{AddrOrPtr as R, Address, Amount, DiamondName, DiamondNameListMax200};
use protocol::{
    receipt::{EventData as E, TexValue as TV},
    tex::{TexCell::*, TexCellExecute, TexCellRepeat},
    transfer::{TransferAssetFromTo, TransferHacdFromTo, TransferSatFromTo},
};
use sys::Account;
const AT: u64 = 802500;
const F: u64 = 1_000_000;
const X: u64 = 1025;
const Y: u64 = 1026;
fn name(i: u32) -> [u8; 6] {
    std::array::from_fn(|j| b"WTYUIAHXVMEKBSZN"[((i >> (4 * j)) & 15) as usize])
}
fn list(ids: &[u32]) -> DiamondNameListMax200 {
    DiamondNameListMax200::from(ids.iter().map(|&i| DiamondName::from(name(i))).collect()).unwrap()
}
fn send(x: Address, y: Address, ids: &[u32]) -> Act {
    Act::TransferHacdFromTo(TransferHacdFromTo::new(x.into(), y.into(), list(ids)))
}
fn proof(bank: &Book, p: &Snap, src: &Account, a: Act) -> Result<Snap, String> {
    let t = signed(2, &[&bank.witness, src], &[], zhu(1), 0, NOW - 77, vec![a]);
    bank.chain.block(p, &[t])
}
fn check_names(s: &Snap, who: Address, expected: &[u32]) {
    assert_eq!(bal(s, who).diamond.uint(), expected.len() as u64);
    let read = reader(s);
    let view = CoreStateRead::wrap(&read);
    let owned = view.diamond_owned(&who).unwrap();
    assert_eq!(
        owned.map(|r| r.names.as_ref().to_vec()),
        (!expected.is_empty()).then(|| expected
            .iter()
            .map(|&x| name(x))
            .collect::<Vec<_>>()
            .concat())
    );
    for &i in expected {
        let d = DiamondName::from(name(i));
        let item = view.diamond(&d).unwrap().unwrap();
        assert_eq!(item.status.uint(), 1);
        assert_eq!(item.address, who);
        assert_eq!(view.diamond_name(&i.into()).unwrap(), Some(d))
    }
}
fn seed(bank: &Book, k: usize, h: u64) -> Snap {
    let (m, a, b, w) = (bank.aa, bank.bb, bank.cc, bank.ww);
    let ah = match k {
        2 => 7,
        5 | 14 | 41..=43 => 1,
        12 | 38 => 3,
        20 | 37 | 40 => 2,
        _ => 0,
    };
    let bh = match k {
        3 => 4,
        6 => 7,
        _ => 0,
    };
    let mut p = bank.parent(h - u64::from(matches!(k, 22 | 23 | 28)));
    if k == 5 {
        p = fund(&p, m, 8)
    }
    if k == 10 {
        let mut pos = bal(&p, a);
        pos.hacash = Amount::coin(75, 239);
        p = put(&p, a, pos)
    }
    if ah > 0 {
        p = fund(&p, a, ah)
    }
    if bh > 0 {
        p = fund(&p, b, bh)
    }
    let count = match k {
        22 | 23 => 4,
        24 | 28 => 2,
        4 | 25..=31 | 39 => 1,
        32 => 201,
        33 => 400,
        _ => 0,
    };
    if count > 0 {
        p = title(&p, a, &(1..=count).map(name).collect::<Vec<_>>());
        if matches!(k, 22 | 23 | 28) {
            let give: &[u32] = if k == 22 { &[3, 4] } else { &[2] };
            let mut setup = vec![send(a, b, give)];
            // Removing b swaps in the last title. Put d back at the end.
            if k == 23 {
                setup.extend([send(a, w, &[4]), send(w, a, &[4])])
            }
            let tx = signed(
                2,
                &[&bank.witness, &bank.b],
                &[],
                zhu(1),
                0,
                NOW - 99,
                setup,
            );
            p = bank.chain.block(&p, &[tx]).unwrap();
            check_names(
                &p,
                a,
                match k {
                    22 => &[1, 2],
                    23 => &[1, 3, 4],
                    _ => &[1],
                },
            );
            check_names(&p, b, give)
        }
    }
    match k {
        13 => add_asset(&p, X, w, 1, &[(w, 1)]),
        15 => add_asset(&add_asset(&p, X, w, 3, &[(b, 3)]), Y, w, 3, &[(a, 3)]),
        16 | 17 => {
            for n in X..=1045 {
                p = add_asset(&p, n, w, 1, &[(if n == Y { b } else { a }, 1)])
            }
            p
        }
        18 | 19 => add_asset(&p, X, w, 3, &[(m, 3)]),
        31 => add_asset(&p, X, w, 1, &[(a, 1)]),
        44 => add_asset(&p, X, w, 2, &[(m, 2)]),
        _ => p,
    }
}
fn txs(bank: &Book, other: &Account, k: usize, fix: bool) -> Vec<Tx> {
    let (m, a, b, c) = (bank.aa, bank.bb, bank.cc, addr(other));
    let (km, ka, kb, kc) = (&bank.a, &bank.b, &bank.c, other);
    let aa = |cells| tex(ka, 1, cells);
    let bb = |cells| tex(kb, 1, cells);
    let cc = |cells| tex(kc, 1, cells);
    let ptr = R::from_ptr(0);
    let zp = |v| ZhuPay { haczhu: fold(v) };
    let zg = |v| ZhuGet { haczhu: fold(v) };
    let zto = |to, n| DirectedZhuPay {
        to,
        haczhu: fold(n),
    };
    let zin = |n| DirectedZhuGet {
        from: ptr,
        haczhu: fold(n),
    };
    let zmin = |n| CondZhuAtLeast { haczhu: fold(n) };
    let zeq = |n| CondZhuEq { haczhu: fold(n) };
    let dmin = |n| CondDiaActualAtLeast { diamond: fold(n) };
    let deq = |n| CondDiaActualEq { diamond: fold(n) };
    let dmax = |n| CondDiaActualAtMost { diamond: fold(n) };
    let pmin = |n| CondDiaProjectedAtLeast { diamond: fold(n) };
    let peq = |n| CondDiaProjectedEq { diamond: fold(n) };
    let pmax = |n| CondDiaProjectedAtMost { diamond: fold(n) };
    let dp = |ids: &[u32]| DiaPay {
        diamonds: list(ids),
    };
    let dg = |dianum| DiaGet { dianum };
    let dto = |to, n| DirectedDiaPay {
        to,
        diamonds: list(&[n]),
    };
    let din = |n| DirectedDiaGet {
        from: ptr,
        diamonds: list(&[n]),
    };
    let ap = |s, n| AssetPay { asset: asset(s, n) };
    let ag = |s, n| AssetGet { asset: asset(s, n) };
    let eq = |n| CondAssetEq { asset: asset(X, n) };
    let take = |from, n| DirectedAssetGet {
        from,
        asset: asset(X, n),
    };
    let give = |n| DirectedAssetPay {
        to: ptr,
        asset: asset(X, n),
    };
    let chain = |n: u32| CondChainIdEq { chainid: n.into() };
    let sh = |n| SatGet { satnum: fold(n) };
    let sp = |n| SatPay { satnum: fold(n) };
    let so = |n| DirectedSatPay {
        to: ptr,
        satnum: fold(n),
    };
    let si = |n| DirectedSatGet {
        from: ptr,
        satnum: fold(n),
    };
    let mut keys = vec![km];
    if k == 1 {
        keys.push(kb)
    }
    if k == 4 && !fix {
        keys.push(ka)
    }
    let budget = match k {
        15..=19 | 31 | 33..=43 => 70,
        44 if fix => 70,
        44 => 1,
        _ => 0,
    };
    let fee = match k {
        5 if fix => 9,
        5 => 10,
        _ => F,
    };
    let address_table = [m, b];
    let outer = |stamp, acts| {
        signed(
            3,
            &keys,
            if k == 20 { &address_table[..] } else { &[] },
            zhu(fee),
            budget,
            stamp,
            acts,
        )
    };
    let mut acts = match k {
        1 => vec![
            pay(a, zhu(7)),
            aa(vec![zp(7)]),
            bb(vec![zg(7)]),
            move_hac(b, c, zhu(7)),
        ],
        2 => {
            let mut v = vec![aa(vec![zp(7)]), pay(c, zhu(1)), bb(vec![zg(7)])];
            if fix {
                v.swap(1, 2)
            }
            v
        }
        3 => {
            let t1 = aa(vec![zg(4)]);
            let t2 = bb(vec![zp(4)]);
            if !fix {
                return vec![outer(NOW - 2, vec![t1]), outer(NOW - 1, vec![t2])];
            }
            vec![t1, t2]
        }
        4 => {
            let mut v = vec![aa(vec![dp(&[1])]), bb(vec![dg(1)])];
            if !fix {
                v.push(send(a, c, &[1]))
            }
            v
        }
        5 => vec![aa(vec![zp(1)]), tex(km, 1, vec![zg(1), zeq(9)])],
        6 => vec![aa(vec![zg(7), zto(c.into(), 5), zeq(2)]), bb(vec![zp(7)])],
        7 => {
            let mut v = vec![zp(3), zg(3)];
            if fix {
                v.reverse()
            }
            vec![aa(v)]
        }
        8 => vec![aa(vec![
            sh(4),
            CondSatAtLeast { satoshi: fold(4) },
            so(4),
            CondSatAtMost { satoshi: fold(0) },
            si(4),
            CondSatEq { satoshi: fold(4) },
            sp(4),
        ])],
        9 => vec![aa(if fix {
            vec![sh(3), so(3), si(3), sp(3)]
        } else {
            vec![sh(3), so(3), zin(3), zp(3)]
        })],
        10 => {
            let mut v = vec![
                zmin(7),
                CondZhuAtMost { haczhu: fold(8) },
                zeq(7),
                zto(b.into(), 1),
            ];
            if fix {
                v.remove(2);
            }
            vec![aa(v)]
        }
        11 => vec![aa(vec![
            CondHeightAtLeast { height: AT.into() },
            CondHeightAtMost { height: AT.into() },
            chain(0),
            zin(3),
        ])],
        12 => vec![aa(vec![
            zto(b.into(), 2),
            chain(u32::from(!fix)),
            CondHeightAtLeast {
                height: 1u64.into(),
            },
        ])],
        13 => vec![aa(vec![
            CondAssetAtLeast { asset: asset(X, 0) },
            CondAssetAtMost { asset: asset(X, 0) },
            eq(0),
        ])],
        14 => vec![aa(vec![eq(0), zto(b.into(), 1)])],
        15 => {
            let mut v = vec![aa(vec![ap(Y, 3), ag(X, 3)])];
            if fix {
                v.push(bb(vec![ap(X, 3), ag(Y, 3)]))
            }
            v
        }
        16 | 17 => {
            let mut v = vec![ap(X, 1), ag(Y, 1)];
            if k == 17 && !fix {
                v.reverse()
            }
            vec![aa(v), bb(vec![ap(Y, 1), ag(X, 1)])]
        }
        18 => vec![aa(vec![take(ptr, 3), give(2), eq(1)])],
        19 => vec![aa(vec![take(if fix { ptr } else { m.into() }, 3), give(2)])],
        20 => vec![aa(vec![zto(
            if fix { b.into() } else { R::from_ptr(1) },
            2,
        )])],
        21 => vec![tex(km, 1, vec![zto(if fix { a.into() } else { ptr }, 1)])],
        22 => vec![
            cc(vec![dg(3), deq(0), peq(3)]),
            aa(vec![dp(&[1, 2]), dmin(2), pmax(0)]),
            bb(vec![dp(&[3, 4]), dmax(2), peq(0)]),
            tex(km, 1, vec![dg(1)]),
        ],
        23 => vec![
            aa(vec![dp(&[1])]),
            bb(vec![dp(&[2])]),
            aa(vec![dp(&[3, 4])]),
            cc(vec![dg(3), dg(1)]),
        ],
        24 => vec![aa(vec![dp(&[1]), pmin(1), dg(1), deq(2), peq(2)])],
        25 => {
            let mut v = vec![dg(1), peq(1), deq(0)];
            if !fix {
                v.push(dto(c.into(), 1))
            }
            vec![aa(vec![dp(&[1])]), bb(v)]
        }
        26 => {
            let mut v = vec![dp(&[1]), dto(ptr, 1), pmax(0), peq(0), din(1)];
            if fix {
                v.remove(3);
                v.push(dg(1))
            }
            vec![aa(v)]
        }
        27 => vec![
            aa(vec![dp(&[1]), dto(ptr, 1), din(1), deq(1), peq(0)]),
            bb(vec![dg(1)]),
        ],
        28 => {
            let mut v = vec![dp(&[2]), dto(ptr, 2)];
            if fix {
                v.push(din(2))
            }
            vec![aa(vec![dp(&[1])]), bb(v), cc(vec![dg(2)])]
        }
        29 => {
            let mut v = vec![dp(&[1]), dg(1), dto(ptr, 1)];
            if fix {
                v.push(din(1))
            }
            vec![aa(v)]
        }
        30 => {
            let mut v = vec![dp(&[1]), dto(b.into(), 1)];
            if fix {
                v.remove(0);
            }
            vec![
                aa(v),
                bb(vec![dp(&[1])]),
                cc(vec![dg(if fix { 1 } else { 2 })]),
            ]
        }
        31 => {
            let mut v = vec![dp(&[1]), dto(ptr, 1), ap(X, 1)];
            if fix {
                v.push(ag(X, 1));
                v.push(din(1))
            }
            vec![aa(v), bb(vec![dg(1)])]
        }
        32 => vec![
            aa(vec![dp(&(1..=200).collect::<Vec<_>>()), dp(&[201])]),
            bb(if fix {
                vec![dg(200), dg(1)]
            } else {
                vec![dg(201)]
            }),
        ],
        33 => vec![
            tex(kb, 2, vec![dg(200), deq(0), pmin(200)]),
            aa(vec![
                dp(&(1..=200).collect::<Vec<_>>()),
                dp(&(201..=400).collect::<Vec<_>>()),
            ]),
        ],
        34 | 35 => vec![tex(
            kb,
            if k == 35 && !fix { 51 } else { 50 },
            vec![dg(200)],
        )],
        36 => {
            let mut v = vec![tex(ka, 50, vec![dg(200)])];
            if !fix {
                v.push(bb(vec![dg(1)]))
            }
            v
        }
        37 => {
            let mut v = vec![aa(vec![zmin(2)])];
            if !fix {
                v.push(tex(ka, 2, vec![zto(ptr, 1)]))
            }
            v
        }
        38 | 39 => {
            let raw = TexCellExecute::create_signed(
                a,
                if k == 38 {
                    vec![zto(ptr, 1)]
                } else {
                    vec![dto(ptr, 1), din(1)]
                },
                ka,
            )
            .unwrap();
            let repeat = TexCellRepeat {
                times: 2u16.into(),
                addr: a,
                cells: raw.cells.clone(),
                sign: raw.sign.clone(),
            };
            assert_eq!(repeat.sign_hash(), raw.get_sign_stuff());
            let mut v = vec![];
            if k == 38 || fix {
                v.push(Act::TexCellExecute(raw))
            }
            if k == 38 || !fix {
                v.push(Act::TexCellRepeat(repeat))
            }
            v
        }
        40 => vec![tex(
            ka,
            2,
            vec![if fix { zmin(1) } else { zeq(2) }, zto(ptr, 1)],
        )],
        41 | 42 => vec![
            tex(ka, 128, vec![zmin(1); 8]),
            tex(ka, if k == 42 && !fix { 2 } else { 1 }, vec![zeq(1)]),
        ],
        43 => vec![
            tex(ka, if fix { 199 } else { 200 }, vec![zmin(1)]),
            aa(vec![zeq(1)]),
        ],
        44 => vec![tex(ka, 2, vec![take(ptr, 1)])],
        _ => unreachable!(),
    };
    vec![outer(NOW - 1, std::mem::take(&mut acts))]
}
fn expected_error(k: usize) -> Option<&'static str> {
    Some(match k {
        2 => "segment|contiguous",
        3 | 9 => "coin settlement check failed",
        4 | 25 | 28 | 29 => {
            "not belong|not owner|not owned|not held|does not own|insufficient|owner mismatch"
        }
        5 | 7 => "insufficient",
        10 | 40 => "zhu check failed",
        12 => "chain id check failed",
        14 => "does not exist|not issued",
        15 | 31 => "asset <1025> settlement check failed",
        17 => "20|too many",
        19 => "direct get source",
        20 => "free pointer",
        21 => "authorizer itself",
        26 => "projected dia check failed",
        30 => "already recorded for settlement",
        32 => "diamond trs num cannot exceed 200",
        34 => "coin settlement check failed",
        35 | 36 => "10000",
        37 => "disabled|not enabled",
        39 => "named diamond cell cannot repeat",
        42 => "1024",
        43 => "200",
        44 => "gas",
        _ => return None,
    })
}
fn play(bank: &Book, other: &Account, k: usize) {
    let h = if k == 37 { 800000 } else { AT };
    let g = Gate::new(bank.mm, h, V - 302, V - 2, V);
    let p = g.bind(&seed(bank, k, h));
    let t = txs(bank, other, k, false);
    let result = g.admit(&bank.chain, &p, &g.build(bank.mm, &t));
    focal_block();
    let (m, a, b, c) = (bank.aa, bank.bb, bank.cc, addr(other));
    if let Some(why) = expected_error(k) {
        let first = failure(result, why);
        note(format!("Focal failure {first}. Sibling control follows."));
        for tx in &t {
            assert!(index(&p, tx).is_none())
        }
        let alt = if k == 14 {
            add_asset(&p, X, bank.ww, 1, &[(bank.ww, 1)])
        } else {
            p.clone()
        };
        let next = txs(bank, other, k, true);
        let control = g.admit(&bank.chain, &alt, &g.build(bank.mm, &next));
        if matches!(k, 34..=36) {
            failure(control, "coin settlement check failed");
            if k == 36 {
                let parent = title(&p, a, &[name(1)]);
                let ok = signed(
                    3,
                    &[&bank.a],
                    &[],
                    zhu(F),
                    0,
                    NOW - 11,
                    vec![
                        tex(
                            &bank.b,
                            1,
                            vec![DiaPay {
                                diamonds: list(&[1]),
                            }],
                        ),
                        tex(&bank.c, 1, vec![DiaGet { dianum: 1 }]),
                    ],
                );
                check_names(&bank.chain.block(&parent, &[ok]).unwrap(), b, &[1])
            }
            return;
        }
        let q = control.unwrap().snapshot;
        match k {
            2 => assert_eq!(zbal(&q, b), 7),
            3 => assert_eq!(zbal(&q, a), 4),
            4 | 25 | 31 => check_names(&q, b, &[1]),
            5 => assert_eq!(zbal(&q, m), 0),
            7 | 9 | 40 => assert_eq!(zbal(&q, a), 0),
            10 => assert_eq!(hac(&q, a), Amount::coin(65, 239)),
            12 | 14 | 20 => assert_eq!(zbal(&q, b), if k == 14 { 1 } else { 2 }),
            15 | 17 | 19 | 44 => assert_eq!(
                holding(&q, a, X),
                match k {
                    15 => 3,
                    17 => 0,
                    19 => 1,
                    _ => 2,
                }
            ),
            21 | 42 | 43 => assert_eq!(zbal(&q, a), 1),
            26 | 29 | 39 => check_names(&q, a, &[1]),
            28 => check_names(&q, c, &[1, 2]),
            30 => check_names(&q, c, &[1]),
            32 => check_names(&q, b, &(1..=201).collect::<Vec<_>>()),
            37 => assert_eq!(zbal(&q, a), 2),
            _ => unreachable!(),
        }
        match k {
            4 | 25 | 28 | 29 | 30 => {
                let next = proof(bank, &p, &bank.b, send(a, c, &[1])).unwrap();
                check_names(&next, c, &[1]);
                if k == 28 {
                    check_names(
                        &proof(bank, &p, &bank.c, send(b, c, &[2])).unwrap(),
                        c,
                        &[2],
                    );
                }
            }
            26 => {
                failure(
                    proof(bank, &p, &bank.a, send(m, c, &[1])),
                    expected_error(25).unwrap(),
                );
            }
            2 | 37 | 40 | 42 | 43 => {
                proof(bank, &p, &bank.b, from(a, zhu(zbal(&p, a)))).unwrap();
            }
            _ => (),
        }
        return;
    }
    let o = result.unwrap();
    inspect(bank, other, &p, &t, k, &o)
}
fn expected_events(k: usize, m: Address, a: Address, b: Address, c: Address) -> Vec<E> {
    let dir = |cell, from, to, asset| E::TexDirected {
        kind: 22,
        repeat: 0,
        cell,
        from,
        to,
        asset,
    };
    let book = |cell, owner, pay, value| E::TexEscrow {
        kind: 22,
        repeat: 0,
        cell,
        owner,
        pay,
        value,
    };
    let names = |v: &[u32]| Asset::Diamond(list(v));
    let title = |from, to, v: &[u32]| E::TexDelivery {
        from,
        to,
        asset: names(v),
    };
    let coins = |n| TV::Asset(Asset::Hac(zhu(n)));
    let units = |n| TV::Asset(Asset::Asset(asset(n, 1)));
    let get = |cell, who, n| book(cell, who, false, TV::DiamondCount(n));
    let give = |cell, who, ids: &[u32]| book(cell, who, true, TV::Asset(names(ids)));
    match k {
        1 => vec![book(0, a, true, coins(7)), book(0, b, false, coins(7))],
        6 => vec![
            book(0, a, false, coins(7)),
            dir(1, a, c, Asset::Hac(zhu(5))),
            book(0, b, true, coins(7)),
        ],
        8 => {
            let sat = Asset::Sat(4u64.into());
            vec![
                book(0, a, false, TV::Asset(sat.clone())),
                dir(2, a, m, sat.clone()),
                dir(4, m, a, sat.clone()),
                book(6, a, true, TV::Asset(sat)),
            ]
        }
        11 => vec![dir(3, m, a, Asset::Hac(zhu(3)))],
        13 | 41 => vec![],
        16 => vec![
            book(0, a, true, units(X)),
            book(1, a, false, units(Y)),
            book(0, b, true, units(Y)),
            book(1, b, false, units(X)),
        ],
        18 => vec![
            dir(0, m, a, Asset::Asset(asset(X, 3))),
            dir(1, a, m, Asset::Asset(asset(X, 2))),
        ],
        22 => vec![
            get(0, c, 3),
            give(0, a, &[1, 2]),
            give(0, b, &[3, 4]),
            get(0, m, 1),
            title(a, c, &[1, 2]),
            title(b, c, &[3]),
            title(b, m, &[4]),
        ],
        23 => vec![
            give(0, a, &[1]),
            give(0, b, &[2]),
            give(0, a, &[3, 4]),
            get(0, c, 3),
            get(1, c, 1),
            title(a, c, &[1]),
            title(b, c, &[2]),
            title(a, c, &[3]),
            title(a, c, &[4]),
        ],
        24 => vec![give(0, a, &[1]), get(2, a, 1), title(a, a, &[1])],
        27 => vec![
            give(0, a, &[1]),
            dir(1, a, m, names(&[1])),
            dir(2, m, a, names(&[1])),
            get(0, b, 1),
            title(a, b, &[1]),
        ],
        33 => {
            let x = (1..=200).collect::<Vec<_>>();
            let y = (201..=400).collect::<Vec<_>>();
            let draw = |repeat| E::TexEscrow {
                kind: 23,
                repeat,
                cell: 0,
                owner: b,
                pay: false,
                value: TV::DiamondCount(200),
            };
            vec![
                draw(0),
                draw(1),
                give(0, a, &x),
                give(1, a, &y),
                title(a, b, &x),
                title(a, b, &y),
            ]
        }
        38 => {
            let d = |kind, repeat| E::TexDirected {
                kind,
                repeat,
                cell: 0,
                from: a,
                to: m,
                asset: Asset::Hac(zhu(1)),
            };
            vec![d(22, 0), d(23, 0), d(23, 1)]
        }
        _ => unreachable!(),
    }
}
fn inspect(
    bank: &Book,
    other: &Account,
    p: &Snap,
    t: &[Tx],
    k: usize,
    o: &engine::receipts::ExecuteProduct,
) {
    let (m, a, b, c) = (bank.aa, bank.bb, bank.cc, addr(other));
    let s = &o.snapshot;
    let charges = match k {
        16 => 2322,
        18 => 1215,
        33 => 10,
        38 => 4,
        41 => 2159,
        _ => 0,
    };
    let budget = if charges > 0 { 15730 } else { 0 };
    let receipt = &o.step.receipts().unwrap().transactions[1];
    assert_eq!((receipt.gas_used, receipt.gas_charged), (charges, charges));
    let diagnostic = meter::measure(&bank.chain, p, t, 0);
    assert_eq!(diagnostic.cost, [0, 0, 0, charges]);
    let size = t[0].bytes().len() as u64;
    let cost = |n: u64| (n * (F * 100).max(size * 50000)).div_ceil(size);
    let paid = cost(charges as u64);
    let escrow = cost(budget);
    let stream = events(o, 1);
    let gas = stream
        .iter()
        .filter_map(|(_, e)| match e {
            E::GasFee {
                payer,
                escrow,
                refund,
                burned,
            } => Some((*payer, escrow.clone(), refund.clone(), burned.clone())),
            _ => None,
        })
        .collect::<Vec<_>>();
    let u = Amount::unit238;
    assert_eq!(
        gas,
        if budget == 0 {
            vec![]
        } else {
            vec![(m, u(escrow), u(escrow - paid), u(paid))]
        }
    );
    let transfers = stream
        .iter()
        .filter_map(|(_, e)| {
            matches!(
                e,
                E::TexDirected { .. } | E::TexDelivery { .. } | E::TexEscrow { .. }
            )
            .then_some(e.clone())
        })
        .collect::<Vec<_>>();
    assert_eq!(transfers, expected_events(k, m, a, b, c));
    if k == 1 {
        let kinds = stream
            .iter()
            .filter_map(|(_, e)| match e {
                E::Transfer { transfer } => Some(transfer.action_kind),
                E::TexEscrow { kind, .. } => Some(*kind),
                _ => None,
            })
            .collect::<Vec<_>>();
        assert_eq!(kinds, [1, 22, 22, 14])
    }
    let m_after = match k {
        1 => START - 7,
        11 => START - 3,
        38 => START + 3,
        _ => START,
    } - F;
    assert_eq!(hac(s, m), u(m_after * 100 - paid));
    assert_eq!(zbal(s, bank.mm), zbal(p, bank.mm) + reward(AT) * ONE + F);
    let balance = match k {
        1 => [0, 0, 7],
        6 => [2, 0, 5],
        11 => [3, 0, 0],
        41 => [1, 0, 0],
        _ => [0; 3],
    };
    assert_eq!([a, b, c].map(|who| zbal(s, who)), balance);
    let change = totals(s).ast_vm_gas_burn_238.uint() - totals(p).ast_vm_gas_burn_238.uint();
    assert_eq!(change, paid as u128);
    assert_eq!(
        recon(s).protocol_burn,
        recon(p).protocol_burn.add_exact(&u(paid)).unwrap()
    );
    note(format!(
        "charged={charges} bill={paid} u238 TX bytes={size} events={transfers:?}"
    ));
    bank.exact(s, &[(a, balance[0]), (b, balance[1]), (c, balance[2])]);
    let spend = |src, dst, n| {
        Act::TransferAssetFromTo(TransferAssetFromTo::new(
            R::Addr(src),
            R::Addr(dst),
            asset(n, 1),
        ))
    };
    match k {
        1 => {
            proof(bank, s, other, from(c, zhu(7))).unwrap();
        }
        6 | 41 => {
            proof(bank, s, &bank.b, from(a, zhu(balance[0]))).unwrap();
        }
        8 => {
            for signer in [&bank.a, &bank.b] {
                let x = addr(signer);
                assert_eq!(bal(s, x).satoshi.uint(), 0);
                failure(
                    proof(
                        bank,
                        s,
                        signer,
                        Act::TransferSatFromTo(TransferSatFromTo::new(
                            x.into(),
                            b.into(),
                            1u64.into(),
                        )),
                    ),
                    "insufficient",
                );
            }
        }
        11 => {
            let body = vec![tex(
                &bank.b,
                1,
                vec![
                    CondHeightAtLeast { height: AT.into() },
                    CondHeightAtMost { height: AT.into() },
                    CondChainIdEq {
                        chainid: 0u32.into(),
                    },
                    DirectedZhuGet {
                        from: R::from_ptr(0),
                        haczhu: fold(3),
                    },
                ],
            )];
            let probe = signed(3, &[&bank.a], &[], zhu(F), 0, NOW - 5, body);
            failure(bank.chain.block(s, &[probe]), "condition check failed");
        }
        13 => {
            assert!(bal(s, a).assets.as_list().is_empty());
            let mut q = s.clone();
            for n in 1026..=1045 {
                q = add_asset(
                    &q,
                    n,
                    bank.ww,
                    1,
                    &[(if n == 1045 { b } else { bank.ww }, 1)],
                )
            }
            let acts = (X..=1044).map(|n| spend(bank.ww, a, n)).collect();
            let probe = signed(2, &[&bank.witness], &[], zhu(10), 0, NOW - 5, acts);
            let r = bank.chain.block(&q, &[probe]).unwrap();
            assert_eq!(bal(&r, a).assets.as_list().len(), 20);
            let more = signed(
                2,
                &[&bank.witness, &bank.c],
                &[],
                zhu(10),
                0,
                NOW - 7,
                vec![spend(b, a, 1045)],
            );
            failure(bank.chain.block(&r, &[more]), "cannot exceed 20");
        }
        16 => {
            assert_eq!(
                bal(s, a).assets.as_list(),
                &(1027..=1045)
                    .chain([Y])
                    .map(|n| asset(n, 1))
                    .collect::<Vec<_>>()
            );
            assert_eq!(bal(s, b).assets.as_list(), &[asset(X, 1)]);
            failure(proof(bank, s, &bank.c, spend(b, a, X)), "cannot exceed 20");
        }
        18 => {
            assert_eq!([a, m].map(|x| holding(s, x, X)), [1, 2]);
            proof(bank, s, &bank.b, spend(a, b, X)).unwrap();
        }
        22 | 23 => {
            check_names(s, a, &[]);
            check_names(s, b, &[]);
            check_names(s, c, if k == 22 { &[1, 2, 3] } else { &[1, 2, 3, 4] });
            check_names(s, m, if k == 22 { &[4] } else { &[] });
            proof(
                bank,
                s,
                other,
                send(c, b, if k == 22 { &[3] } else { &[1, 2, 3] }),
            )
            .unwrap();
            if k == 22 {
                proof(bank, s, &bank.a, send(m, b, &[4])).unwrap();
            }
        }
        24 => {
            check_names(s, a, &[1, 2]);
            proof(bank, s, &bank.b, send(a, c, &[1])).unwrap();
        }
        27 | 33 => {
            check_names(s, a, &[]);
            check_names(
                s,
                b,
                &(1..=if k == 27 { 1 } else { 400 }).collect::<Vec<_>>(),
            );
            proof(
                bank,
                s,
                &bank.c,
                send(b, c, if k == 27 { &[1] } else { &[1, 400] }),
            )
            .unwrap();
        }
        38 => {
            failure(proof(bank, s, &bank.b, from(a, zhu(1))), "insufficient");
        }
        _ => unreachable!(),
    }
}
#[test]
fn signed_exchange() {
    let b = Book::new();
    let c = account("exchange C");
    for k in 1..=44 {
        verify(&format!("TEX-{k:03}"), "BLOCK", || play(&b, &c, k))
    }
    finish()
}

/// Decode the actual signed bodies used in the 44 histories. An enum
/// declaration alone does not demonstrate presence in a submitted bundle.
#[test]
fn exchange_cell_inventory() {
    use base::types::TxProtocol;
    use field::{Decode, Encode};
    use protocol::tex::TexCell;
    use std::collections::{BTreeMap, BTreeSet};
    let b = Book::new();
    let c = account("exchange C");
    let mut observed: BTreeMap<_, (String, BTreeSet<usize>)> = BTreeMap::new();
    for i in 1..=44 {
        for tx in txs(&b, &c, i, false) {
            for a in tx.tx().actions() {
                let cells = match a {
                    Act::TexCellExecute(x) => x.cells.as_list(),
                    Act::TexCellRepeat(x) => x.cells.as_list(),
                    _ => continue,
                };
                for v in cells {
                    let id = v.cell_id();
                    let raw = v.encode();
                    assert_eq!(raw[0], id);
                    let (round, used) =
                        TexCell::decode(&raw, mainnet::params::address_policy().context()).unwrap();
                    assert_eq!(used, raw.len());
                    assert_eq!(round.encode(), raw);
                    assert_eq!(v.is_asset_transfer(), matches!(id, 7 | 8 | 35 | 36));
                    assert_eq!(v.is_named_diamond(), matches!(id, 5 | 33 | 34));
                    let variant = format!("{round:?}")
                        .split_whitespace()
                        .next()
                        .unwrap()
                        .to_owned();
                    let pair = observed
                        .entry(id)
                        .or_insert((variant.clone(), BTreeSet::new()));
                    assert_eq!(variant, pair.0);
                    pair.1.insert(i);
                }
            }
        }
    }
    for line in include_str!("../../../semantics/catalog/tex-cells.tsv")
        .lines()
        .skip(1)
    {
        let r = line.split('\t').collect::<Vec<_>>();
        let id = r[0].parse::<u8>().unwrap();
        verify(&format!("TEXCELL.{id}"), "CONFIG", || {
            let (name, rows) = observed.remove(&id).expect("cell absent from signed body");
            assert_eq!(name, r[1]);
            note(
                rows.iter()
                    .map(|k| format!("TEX-{k:03}"))
                    .collect::<Vec<_>>()
                    .join(","),
            );
        })
    }
    assert!(observed.is_empty());
    finish()
}

#[test]
fn paired_projected_control() {
    let b = Book::new();
    verify("CONTROL.TEX-026", "BLOCK", || {
        let g = Gate::new(b.mm, AT, V - 302, V - 2, V);
        let p = g.bind(&seed(&b, 26, AT));
        for equal in [true, false] {
            let mut v = vec![
                DiaPay {
                    diamonds: list(&[1]),
                },
                DirectedDiaPay {
                    to: R::from_ptr(0),
                    diamonds: list(&[1]),
                },
                CondDiaProjectedAtMost { diamond: fold(0) },
            ];
            if equal {
                v.push(CondDiaProjectedEq { diamond: fold(0) })
            }
            v.push(DirectedDiaGet {
                from: R::from_ptr(0),
                diamonds: list(&[1]),
            });
            let tx = signed(
                3,
                &[&b.a],
                &[],
                zhu(F),
                0,
                NOW - 3,
                vec![tex(&b.b, 1, v), tex(&b.c, 1, vec![DiaGet { dianum: 1 }])],
            );
            let out = g.admit(&b.chain, &p, &g.build(b.mm, std::slice::from_ref(&tx)));
            if equal {
                let why = failure(out, expected_error(26).unwrap());
                check_names(&p, b.bb, &[1]);
                assert!(index(&p, &tx).is_none());
                note(format!("P=-1, equality refused before draw. {why}"));
            } else {
                let out = out.unwrap();
                let s = &out.snapshot;
                check_names(s, b.aa, &[]);
                check_names(s, b.bb, &[]);
                check_names(s, b.cc, &[1]);
                let events = events(&out, 1);
                assert_eq!(
                    events
                        .iter()
                        .filter(|(_, e)| matches!(e, E::TexDirected { .. }))
                        .count(),
                    2
                );
                assert!(
                    events
                        .iter()
                        .any(|(_, e)| matches!(e, E::TexDelivery { .. }))
                );
                let next = proof(&b, s, &b.c, send(b.cc, b.bb, &[1])).unwrap();
                check_names(&next, b.bb, &[1]);
                note(format!(
                    "P=-1, nonpositive alone permits draw and delivery. {events:?}"
                ));
            }
        }
    });
    finish()
}
