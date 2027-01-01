use super::*;
use base::corestate::asset_key;
use field::{AssetAmt, AssetSmelt, BytesW1, Fold64, Uint1, Uint8, Uint12};
use protocol::{
    guard::BalanceFloor,
    mainnet::asset::AssetCreate,
    transfer::{TransferAssetFrom, TransferAssetFromTo, TransferAssetTo, TransferHacFrom},
};
const S: u64 = 1101;
const T: u64 = 1102;
const MAX: u64 = (1 << 61) - 1;
pub(super) fn fold(n: u64) -> Fold64 {
    Fold64::from(n).unwrap()
}
pub(super) fn atom(s: u64, q: u64) -> AssetAmt {
    AssetAmt {
        serial: fold(s),
        amount: fold(q),
    }
}
pub(super) fn floor(a: Address, s: u64, q: u64) -> Act {
    let mut f = BalanceFloor::new(
        a.into(),
        Amount::zero(),
        Default::default(),
        Default::default(),
    );
    f.assets.push(atom(s, q)).unwrap();
    Act::BalanceFloor(f)
}
pub(super) fn payment(p: Address, a: Address, b: Address, s: u64, q: u64) -> Act {
    let x = atom(s, q);
    if p == a {
        Act::TransferAssetTo(TransferAssetTo::new(b.into(), x))
    } else if p == b {
        Act::TransferAssetFrom(TransferAssetFrom::new(a.into(), x))
    } else {
        Act::TransferAssetFromTo(TransferAssetFromTo::new(a.into(), b.into(), x))
    }
}
pub(super) fn meta(s: u64, issuer: Address, q: u64) -> AssetSmelt {
    AssetSmelt {
        serial: fold(s),
        supply: fold(q),
        issuer,
        decimal: Uint1::from(2),
        ticket: BytesW1::from(b"TK".to_vec()).unwrap(),
        name: BytesW1::from(b"Token".to_vec()).unwrap(),
    }
}
pub(super) fn issue(m: AssetSmelt, fee: Amount) -> Act {
    Act::AssetCreate(AssetCreate {
        metadata: m,
        protocol_cost: fee,
    })
}
#[test]
fn hip20_issuance_transfers_and_slots() {
    let [a, b, c, d, m] = ["issuer A", "issuer B", "issuer C", "issuer D", "issuer M"].map(account);
    let chain = Chain::new(addr(&m));
    let earlier = Chain::new(addr(&account("previous issuance miner")));
    let sponsor = account("previous issuance payer");
    let [aa, bb, cc, dd] = [&a, &b, &c, &d].map(addr);
    let k = contract(&a, 1);
    let z = Address::default();
    row_test("ASSET", |i, row| {
        let h = match i {
            1 => 765431,
            2 => 765432,
            7 => 1599999,
            8 | 9 => 1600000,
            _ => 900000,
        };
        let price = if i == 9 { 5 } else { 8 };
        let init_a = match i {
            11 => 8,
            12 | 13 => 1,
            _ => 100,
        };
        let mut par = init(
            &chain,
            h - u64::from(matches!(i, 8 | 27 | 29..=32)),
            &[
                (&a, init_a * HAC),
                (&b, 100 * HAC),
                (&c, 100 * HAC),
                (&d, 100 * HAC),
            ],
        );
        if i == 17 {
            par = install(
                &par,
                k,
                "contract NoReceiver { function external version() -> u8 { return 1 } }",
            )
        }
        let original = match i {
            8 | 27 | 29 => vec![meta(S, bb, 100)],
            30 | 31 => (1025..=1044).map(|s| meta(s, bb, 1)).collect(),
            32 => (1025..=1042).map(|s| meta(s, bb, 1)).collect(),
            _ => vec![],
        };
        let mut held: Vec<(Address, u64, u64)> = vec![];
        if !original.is_empty() {
            let p = fund(&par, addr(&sponsor), 500 * HAC);
            let mut before = original
                .iter()
                .enumerate()
                .map(|(j, v)| {
                    if i != 29 {
                        held.push((bb, v.serial.uint(), v.supply.uint()));
                    }
                    tx(
                        2,
                        &[&sponsor],
                        Amount::mei(1),
                        0,
                        30 + j as u64,
                        vec![issue(v.clone(), Amount::mei(8))],
                    )
                })
                .collect::<Vec<_>>();
            if i == 29 {
                before.push(tx(
                    2,
                    &[&sponsor, &b],
                    Amount::mei(1),
                    0,
                    70,
                    vec![payment(addr(&sponsor), bb, z, S, 100)],
                ));
            }
            par = decide(&earlier, &p, &before, "ACCEPT", "");
            assert_eq!(mint(&par).created_asset.uint(), original.len() as u64);
            assert_eq!(
                mint(&par).asset_issue_burn_238.uint(),
                original.len() as u128 * 80_000_000_000
            );
            assert_eq!(
                counters(&par).blackhole_asset_burn_count.uint(),
                u64::from(i == 29)
            );
            assert_eq!(par.bind().height + 1, h);
        }
        let s = match i {
            1 | 2 => 1025,
            3 => 1024,
            4 => 135594,
            5 => 135593,
            8 | 9 => T,
            32 => 8192,
            _ => S,
        };
        let issuer = match i {
            8 | 29 => cc,
            9 | 11 | 19 | 28 => aa,
            17 => k.to_addr(),
            18 => z,
            _ => bb,
        };
        let q = match i {
            19 => MAX,
            20 | 29 => 1,
            21 => 0,
            _ => 100,
        };
        let mut first = meta(s, issuer, q);
        match i {
            19 => {
                first.decimal = Uint1::from(16);
                first.ticket = BytesW1::from(vec![32; 10]).unwrap();
                first.name = BytesW1::from(vec![126; 32]).unwrap()
            }
            20 => first.decimal = Uint1::from(17),
            21 => first.decimal = Uint1::from(0),
            22 => {
                first.ticket = BytesW1::from(vec![65]).unwrap();
                first.name = BytesW1::from(vec![65, 127]).unwrap()
            }
            _ => {}
        }
        let fee = if i == 10 {
            Amount::small(80, 247)
        } else {
            Amount::mei(price)
        };
        if i == 10 {
            assert_eq!(fee.encode(), [247, 1, 80])
        }
        let reg = || issue(first.clone(), fee.clone());
        let register = |s, a| issue(meta(s, a, 100), Amount::mei(8));
        let receive = || Act::TransferHacFrom(TransferHacFrom::new(dd.into(), Amount::mei(8)));
        let mut plan: Vec<(Vec<&Account>, Vec<Act>)> = match i {
            5 => vec![(vec![&a], vec![reg()]), (vec![&a], vec![register(S, bb)])],
            6 => vec![(vec![&a], vec![reg()]), (vec![&d], vec![register(S, cc)])],
            9 | 11 => vec![(
                vec![&a],
                vec![reg(), payment(aa, aa, bb, s, if i == 9 { 30 } else { 100 })],
            )],
            12 => vec![(vec![&a, &d], vec![receive(), reg()])],
            13 => vec![(vec![&a, &d], vec![reg(), receive()])],
            14 => vec![(vec![&a], vec![reg(), register(T, cc)])],
            15 => vec![(vec![&a], vec![select(1, 1, vec![reg()])])],
            16 => vec![(vec![&a], vec![reg(), payment(aa, bb, cc, s, 20)])],
            19 => vec![(
                vec![&a],
                vec![reg(), payment(aa, aa, bb, s, MAX - 1), floor(aa, s, 1)],
            )],
            20 => vec![(vec![&a], vec![reg(), floor(bb, s, 1)])],
            23 | 24 => vec![(
                vec![&a, &b],
                vec![
                    reg(),
                    payment(aa, bb, cc, s, 40),
                    floor(bb, s, if i == 23 { 60 } else { 61 }),
                ],
            )],
            25 => vec![
                (vec![&a], vec![reg()]),
                (vec![&c, &b], vec![payment(cc, bb, cc, s, 100)]),
                (vec![&c], vec![payment(cc, cc, dd, s, 100)]),
            ],
            26 => vec![
                (vec![&c, &b], vec![payment(cc, bb, cc, s, 100)]),
                (vec![&a], vec![reg()]),
            ],
            27 => vec![
                (vec![&b], vec![payment(bb, bb, cc, s, 80)]),
                (vec![&b], vec![payment(bb, bb, dd, s, 21)]),
            ],
            28 => vec![(
                vec![&a],
                vec![reg(), payment(aa, aa, z, s, 1), payment(aa, aa, z, s, 99)],
            )],
            29 => vec![(vec![&d], vec![reg()])],
            30 => vec![(vec![&b], vec![payment(bb, bb, cc, 1025, 1), reg()])],
            31 => vec![(vec![&b], vec![reg(), payment(bb, bb, cc, 1025, 1)])],
            32 => vec![
                (vec![&a], vec![reg()]),
                (vec![&a], vec![register(8191, bb)]),
                (
                    vec![&a, &b, &c],
                    vec![payment(aa, bb, cc, 8191, 1), payment(aa, cc, bb, 8191, 1)],
                ),
            ],
            _ => vec![(vec![&a], vec![reg()])],
        };
        if i == 23 {
            plan[0].1.push(floor(cc, s, 40))
        }
        let txs = plan
            .into_iter()
            .enumerate()
            .map(|(j, (p, acts))| {
                tx(
                    if i == 15 { 3 } else { 2 },
                    &p,
                    Amount::mei(1),
                    if i == 15 { 57 } else { 0 },
                    j as u64,
                    acts,
                )
            })
            .collect::<Vec<_>>();
        let reason = match i {
            1 => "not yet begun",
            3 => "less than 1025",
            4 => "serial overflow",
            6 | 29 => "already exists",
            8 | 10 => "protocol fee",
            11 | 13 => "insufficient|balance",
            14 | 15 => "scope|top|unique|ast|only once",
            16 => "sign",
            18 => "system address",
            20 => "decimal",
            21 => "supply",
            22 => "ascii",
            24 => "lower than floor",
            26 => "not registered|not exist|not found|not issued",
            27 => "insufficient|balance",
            31 => "cannot exceed 20",
            _ => "",
        };
        let (out, receipts) = verdict_with_receipts(&chain, &par, &txs, row[8], reason);
        let ok = row[8] == "ACCEPT";
        let mut registry = original.clone();
        let mut amounts = [init_a, 100, 100, 100];
        let (mut ordinary, mut discounted) = (0, 0);
        if ok {
            registry.push(first.clone());
            if i == 5 {
                registry.push(meta(S, bb, 100))
            }
            if i == 32 {
                registry.push(meta(8191, bb, 100))
            }
            match i {
                5 => {
                    held.extend([(bb, s, 100), (bb, S, 100)]);
                    amounts[0] -= 18;
                    ordinary = 2
                }
                9 | 19 => {
                    let sent = if i == 9 { 30 } else { MAX - 1 };
                    held.extend([(aa, s, q - sent), (bb, s, sent)]);
                    amounts[0] -= price + 1;
                    discounted = 1
                }
                12 => {
                    held.push((bb, s, 100));
                    amounts[0] = 0;
                    amounts[3] -= 8;
                    ordinary = 1
                }
                23 => {
                    held.extend([(bb, s, 60), (cc, s, 40)]);
                    amounts[0] -= 9;
                    discounted = 1
                }
                25 => {
                    held.push((dd, s, 100));
                    amounts[0] -= 9;
                    amounts[2] -= 2;
                    ordinary = 1;
                    discounted = 2
                }
                28 => {
                    amounts[0] -= 9;
                    discounted = 1
                }
                30 => {
                    held.remove(0);
                    held.extend([(cc, 1025, 1), (bb, s, 100)]);
                    amounts[1] -= 9;
                    discounted = 1
                }
                32 => {
                    held.extend([(bb, s, 100), (bb, 8191, 100)]);
                    amounts[0] -= 19;
                    ordinary = 2;
                    discounted = 1
                }
                _ => {
                    held.push((issuer, s, q));
                    amounts[0] -= 9;
                    ordinary = 1
                }
            }
        }
        let n = registry.len() - original.len();
        assert_eq!(
            business_events(&receipts),
            vec![MainnetEvent::AssetCreated; n]
        );
        assert_eq!(
            burns(&receipts, 16),
            vec![
                (
                    if i == 30 { bb } else { aa },
                    base::TransferAsset::Hac(Amount::mei(price))
                );
                n
            ]
        );
        let got = ordinary * HAC + discounted * (HAC / 10);
        let burned = n as u64 * price * HAC;
        assert_eq!(
            check_fees(&par, &out, (ordinary + discounted) * HAC, got, burned),
            0
        );
        assert_eq!(
            zbal(&out, chain.miner),
            if ok { reward(h) * HAC + got } else { 0 }
        );
        for (a, n) in [aa, bb, cc, dd].into_iter().zip(amounts) {
            assert_eq!(zbal(&out, a), n * HAC)
        }
        for a in [aa, bb, cc, dd, z, k.to_addr()] {
            let b = balance(&out, a);
            assert_eq!(
                b.assets.as_list(),
                &held
                    .iter()
                    .filter(|(owner, _, _)| *owner == a)
                    .map(|(_, s, q)| atom(*s, *q))
                    .collect::<Vec<_>>()
            );
            assert_eq!((b.diamond.uint(), b.satoshi.uint()), (0, 0));
        }
        let mut totals = mint(&par);
        totals.created_asset = Uint8::from(registry.len() as u64);
        totals.asset_issue_burn_238 =
            Uint12::from(totals.asset_issue_burn_238.uint() + burned as u128 * 100);
        assert_eq!(mint(&out), totals);
        assert_eq!(
            counters(&out).blackhole_asset_burn_count.uint(),
            counters(&par).blackhole_asset_burn_count.uint() + if i == 28 { 2 } else { 0 }
        );
        let m = reader(&out);
        let view = MintStateRead::wrap(&m);
        for r in &registry {
            assert_eq!(view.asset(&r.serial).unwrap().as_ref(), Some(r))
        }
        for j in [s, S, T, 8191, 8192] {
            assert_eq!(
                view.asset(&fold(j)).unwrap().as_ref(),
                registry.iter().find(|r| r.serial == fold(j))
            )
        }
        if i == 32 {
            assert_eq!(asset_key(&fold(8191)).len(), 3);
            assert_eq!(asset_key(&fold(8192)).len(), 4)
        }
        note(format!(
            "registered={n} serial={s} supply={q} holdings={}",
            held.len()
        ));
        if ok {
            let mut code = String::new();
            for r in &registry[original.len()..] {
                let j = r.serial.uint();
                code += &format!(
                    "assert asset_meta_require(asset_meta(u64_to_fold64({j})), {} as u64, {} as u64, {})\n",
                    r.decimal.uint(),
                    r.supply.uint(),
                    r.issuer.to_readable()
                );
                for who in [aa, bb, cc, dd, z, k.to_addr()] {
                    let n = held
                        .iter()
                        .find(|(owner, serial, _)| *owner == who && *serial == j)
                        .map_or(0, |r| r.2);
                    code += &format!(
                        "assert balance_fungible({},u64_to_fold64({j})) == ({n} as u64)\n",
                        fit_addr(who)
                    );
                }
            }
            probe(&chain, &out, &code)
        }
        // Each continuation forks the observed state. Failed candidates get
        // a minimal repair and accepted candidates get a spend boundary.
        let signed =
            |people: &[&Account], id, actions| tx(2, people, Amount::mei(1), 0, id, actions);
        let issue_now = |serial, to| {
            issue(
                meta(serial, to, 100),
                Amount::mei(reward(out.bind().height + 1)),
            )
        };
        let single = |v| signed(&[&a], 80, vec![v]);
        let try_block = |txs: Vec<Tx>| decide(&chain, &out, &txs, "ACCEPT", "");
        let quantity = |tip: &Snap, who, serial| books::amount(tip, who, serial);
        match i {
            1 | 3 | 4 => {
                let next = advance(&out, h + 1);
                let tip = decide(
                    &chain,
                    &next,
                    &txs,
                    if i == 3 { "REJECT" } else { "ACCEPT" },
                    "less than 1025",
                );
                assert_eq!(quantity(&tip, bb, s), if i == 3 { 0 } else { 100 });
                if i == 1 {
                    assert_eq!(tip.bind().height, 765432);
                    assert_eq!(
                        CoreStateRead::wrap(&reader(&tip)).asset(&fold(s)).unwrap(),
                        Some(first.clone())
                    );
                    assert_eq!(
                        mint(&tip).asset_issue_burn_238.uint()
                            - mint(&out).asset_issue_burn_238.uint(),
                        80_000_000_000
                    );
                }
            }
            2 | 5 | 9 | 12 | 23 | 25 => {
                let (who, to, q) = match i {
                    9 => (&b, cc, 30),
                    23 => (&c, dd, 40),
                    25 => (&d, bb, 100),
                    _ => (&b, cc, 100),
                };
                for serial in if i == 5 { vec![s, S] } else { vec![s] } {
                    let send = |n| {
                        signed(
                            &[who],
                            80,
                            vec![payment(addr(who), addr(who), to, serial, n)],
                        )
                    };
                    decide(
                        &chain,
                        &out,
                        &[send(q + 1)],
                        "REJECT",
                        "insufficient|balance",
                    );
                    let tip = try_block(vec![send(q)]);
                    assert_eq!(quantity(&tip, addr(who), serial), 0);
                    assert_eq!(quantity(&tip, to, serial), quantity(&out, to, serial) + q);
                }
            }
            6 => {
                let tip = try_block(vec![txs[1].clone()]);
                assert_eq!(quantity(&tip, cc, s), 100);
            }
            7 | 8 => {
                if i == 7 {
                    decide(
                        &chain,
                        &out,
                        &[single(register(T, cc))],
                        "REJECT",
                        "protocol fee",
                    );
                }
                let tip = try_block(vec![single(issue_now(T, cc))]);
                assert_eq!(quantity(&tip, cc, T), 100);
                assert_eq!(
                    mint(&tip).asset_issue_burn_238.uint() - mint(&out).asset_issue_burn_238.uint(),
                    50_000_000_000
                );
            }
            10 => {
                let canonical = Amount::mei(8);
                assert_eq!(canonical.encode(), [248, 1, 8]);
                assert_eq!(units(&fee, 238), units(&canonical, 238));
                let tip = try_block(vec![single(issue(first.clone(), canonical))]);
                assert_eq!(quantity(&tip, bb, s), 100);
                assert_eq!(
                    CoreStateRead::wrap(&reader(&tip)).asset(&fold(s)).unwrap(),
                    Some(first.clone())
                );
                assert_eq!(
                    mint(&tip).asset_issue_burn_238.uint() - mint(&out).asset_issue_burn_238.uint(),
                    80_000_000_000
                );
            }
            11 => {
                let tip = decide(&chain, &fund(&out, aa, 9 * HAC), &txs, "ACCEPT", "");
                assert_eq!(quantity(&tip, bb, s), 100);
                assert_eq!(zbal(&tip, aa), 0);
            }
            13 => {
                let tip = try_block(vec![signed(&[&a, &d], 80, vec![receive(), reg()])]);
                assert_eq!(quantity(&tip, bb, s), 100);
            }
            14 => {
                let tip = try_block(vec![
                    single(reg()),
                    signed(&[&a], 81, vec![register(T, cc)]),
                ]);
                assert_eq!(quantity(&tip, bb, s), 100);
                assert_eq!(quantity(&tip, cc, T), 100);
            }
            15 => {
                let tip = try_block(vec![tx(3, &[&a], Amount::mei(1), 57, 80, vec![reg()])]);
                assert_eq!(quantity(&tip, bb, s), 100);
            }
            16 | 24 => {
                let amount = if i == 16 { 20 } else { 40 };
                let tip = try_block(vec![signed(
                    &[&a, &b],
                    80,
                    vec![
                        reg(),
                        payment(aa, bb, cc, s, amount),
                        floor(bb, s, 100 - amount),
                    ],
                )]);
                assert_eq!(quantity(&tip, bb, s), 100 - amount);
                assert_eq!(quantity(&tip, cc, s), amount);
            }
            18 => {
                let tip = try_block(vec![
                    single(register(s, bb)),
                    signed(&[&b], 81, vec![payment(bb, bb, z, s, 100)]),
                ]);
                assert_eq!(quantity(&tip, z, s), 0);
                assert_eq!(quantity(&tip, bb, s), 0);
                assert_eq!(counters(&tip).blackhole_asset_burn_count.uint(), 1);
            }
            20..=22 => {
                let mut repaired = first.clone();
                match i {
                    20 => repaired.decimal = Uint1::from(16),
                    21 => repaired.supply = fold(1),
                    _ => repaired.name = BytesW1::from(vec![65, 126]).unwrap(),
                }
                let mut acts = vec![issue(repaired, Amount::mei(8))];
                if i == 20 {
                    acts.push(floor(bb, s, 1));
                }
                let tip = try_block(vec![signed(&[&a], 80, acts)]);
                assert_eq!(quantity(&tip, bb, s), if i == 22 { 100 } else { 1 });
            }
            26 => {
                let tip = try_block(vec![txs[1].clone(), txs[0].clone()]);
                assert_eq!(quantity(&tip, cc, s), 100);
            }
            27 => {
                let tip = try_block(vec![
                    txs[0].clone(),
                    signed(&[&b], 81, vec![payment(bb, bb, dd, s, 20)]),
                ]);
                assert!(balance(&tip, bb).asset(fold(s)).is_none());
                assert_eq!(quantity(&tip, dd, s), 20);
            }
            28 => {
                decide(
                    &chain,
                    &out,
                    &[single(register(s, bb))],
                    "REJECT",
                    "already exists",
                );
            }
            29 => probe(
                &chain,
                &out,
                &format!(
                    "assert asset_meta_require(asset_meta(u64_to_fold64({s})),2 as u64,100 as u64,{})",
                    bb.to_readable()
                ),
            ),
            30 => {
                decide(
                    &chain,
                    &out,
                    &[single(register(T, bb))],
                    "REJECT",
                    "cannot exceed 20",
                );
            }
            31 => {
                let tip = try_block(vec![signed(
                    &[&b],
                    80,
                    vec![payment(bb, bb, cc, 1025, 1), reg()],
                )]);
                assert_eq!(quantity(&tip, bb, s), 100);
                assert_eq!(quantity(&tip, cc, 1025), 1);
            }
            _ => {}
        }
    });
}
