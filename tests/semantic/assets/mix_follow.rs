//! Follow the named holder after the exchange. Except for a stated repair,
//! spending starts on the observed head. The fee sponsor has no other rights.
use super::*;
use protocol::transfer::TransferHacFrom;

pub(super) fn follow(
    i: usize,
    c: &Chain,
    p: &Snap,
    out: &Snap,
    parties: [&Account; 4],
    main: &[Act],
    txs: &[Tx],
) {
    let [a, b, d, m] = parties;
    let [aa, bb, cc, mm] = parties.map(addr);
    if matches!(i, 4 | 11 | 15) {
        comparison(i, c, p, parties, main);
    }
    let sponsor = account("MIX independent continuation sponsor");
    let payer = addr(&sponsor);
    let tip = fund(out, payer, FULL);
    let yes = |base: &Snap, txs: &[Tx]| submit(c, base, txs, "ACCEPT", "").0;
    let no = |base: &Snap, t: Tx, why: &str| {
        let (q, bills) = submit(c, base, &[t], "REJECT", why);
        assert_eq!(q.id(), base.id());
        assert!(bills.is_empty());
    };
    let hand = |who: &Account, k: u32| {
        t3(
            &[&sponsor, who],
            56,
            FEE,
            60,
            vec![send(addr(who), payer, k)],
        )
    };
    let spend_diamond = |who: &Account, k: u32| {
        let new = yes(&tip, &[hand(who, k)]);
        rights(&tip, &new, payer, &[k]);
        assert_eq!(
            balance(&new, addr(who)).diamond.uint() + 1,
            balance(&tip, addr(who)).diamond.uint()
        );
    };
    let asset_tx = |who: &Account, s, q| {
        t3(
            &[&sponsor, who],
            56,
            FEE,
            61,
            vec![payment(payer, addr(who), payer, s, q)],
        )
    };
    let spend = |who: &Account, s, q| {
        let new = yes(&tip, &[asset_tx(who, s, q)]);
        assert_eq!(amount(&new, payer, s), q);
        assert_eq!(amount(&new, addr(who), s) + q, amount(&tip, addr(who), s));
    };
    let zhu_tx = |who: &Account, z| {
        t3(
            &[&sponsor, who],
            56,
            FEE,
            62,
            vec![Act::TransferHacFrom(TransferHacFrom::new(
                addr(who).into(),
                zhu(z),
            ))],
        )
    };
    let spend_zhu = |who: &Account, z| {
        let new = yes(&tip, &[zhu_tx(who, z)]);
        assert_eq!(zbal(&tip, addr(who)), zbal(&new, addr(who)) + z);
    };
    let retry =
        |parent: &Snap, actions: Vec<Act>, gas, fee| yes(parent, &[t3(&[m], gas, fee, 0, actions)]);
    let sell_both = |who: &Account| {
        let new = yes(
            &tip,
            &[t3(
                &[&sponsor],
                56,
                FEE,
                63,
                vec![
                    trade(who, vec![names(&[1, 2])]),
                    trade(&sponsor, vec![diamonds(2)]),
                ],
            )],
        );
        rights(&tip, &new, payer, &[1, 2]);
        rights(&tip, &new, addr(who), &[]);
    };
    let first_slot = |who: &Account, k: u32| {
        let src = format!(
            "assert hacd_owner_addrs(0x01 ++ \"{}\") == ({} as bytes)\nreturn nil",
            name(k).to_readable(),
            fit_addr(addr(who))
        );
        yes(&tip, &[t3(&[&sponsor], 75, FEE, 65, vec![main_src(&src)])]);
    };
    let available = |who: &Account, s, q| assert_eq!(amount(out, addr(who), s), q);
    let append = |at: u64, owner: &Account, seq: u64| {
        let par = advance(out, at);
        let t = t2(owner, seq, vec![push_one(1, b'p')]);
        (par, t)
    };
    let cooldown = |owner: &Account, h: u64| {
        let (earlier, bad) = append(h - 1, owner, 80);
        no(&earlier, bad, "height|interval|200");
        let (eligible, good) = append(h, owner, 81);
        let new = yes(&eligible, &[good]);
        let stone = read(&new, 1);
        assert_eq!(stone.address, addr(owner));
        assert_eq!(stone.prev_engraved_height.uint(), h);
        assert_eq!(stone.inscripts.as_list().last(), Some(&content(1, b"p")));
    };
    let close = || t3(&[m, a, b], 56, FEE, 70, vec![req(&[a, b]), ch::close()]);
    note(format!(
        "MIX-{i:03} named continuation starts at observed height {}",
        out.bind().height
    ));
    match i {
        1 => {
            let new = yes(
                &tip,
                &[t3(
                    &[&sponsor, b],
                    56,
                    FEE,
                    60,
                    vec![send(bb, payer, 1), payment(payer, bb, payer, X, 4)],
                )],
            );
            rights(&tip, &new, payer, &[1]);
            assert_eq!((amount(&new, bb, X), amount(&new, payer, X)), (0, 4));
        }
        2 => {
            spend_diamond(b, 2);
            no(&tip, hand(b, 1), "owner|belong|diamond");
        }
        3 | 5 => {
            available(b, Y, 3);
            spend(b, Y, 3);
        }
        4 | 8 => sell_both(a),
        6 => {
            let mut ordered = main.to_vec();
            ordered.swap(2, 3);
            let q = retry(p, ordered, 56, FEE);
            rights(p, &q, bb, &[4, 1]);
            rights(p, &q, cc, &[2]);
            assert_eq!(amount(&q, bb, X), 4);
        }
        7 => spend_diamond(a, 1),
        9 => spend_zhu(b, 5),
        10 => {
            let sibling = fund(p, mm, zbal(p, mm) + 5);
            let q = retry(&sibling, main.to_vec(), 56, FEE);
            assert_eq!(
                (amount(&q, aa, Y), amount(&q, bb, X), zbal(&q, bb)),
                (2, 3, 5)
            );
        }
        11 => assert_eq!(list(out, aa)[0], (Y, 2)),
        12 => {
            available(b, Y, 2);
            spend(b, Y, 2);
        }
        13 => {
            spend_zhu(b, 1856505);
            no(&tip, zhu_tx(b, 1856506), "insufficient");
        }
        14 => no(
            &fund(p, mm, zbal(p, mm) - 1),
            txs[0].clone(),
            "condition|zhu",
        ),
        15 => {
            spend(a, Y, 1);
            no(&tip, asset_tx(a, Y, 2), "insufficient");
        }
        16 => spend(b, X, Q - 1),
        17 => {
            let q = retry(
                p,
                vec![
                    trade(a, vec![sell(X, Q), get(X, 1), get(Y, 1)]),
                    main[1].clone(),
                ],
                56,
                FEE,
            );
            assert_eq!(
                (amount(&q, aa, X), amount(&q, aa, Y), amount(&q, bb, X)),
                (1, 1, Q - 1)
            );
        }
        18 | 24 => {
            let (source, recipient, s) = if i == 18 { (b, a, X) } else { (a, b, Y) };
            let receive = || payment(payer, addr(source), addr(recipient), s, 1);
            no(
                &tip,
                t3(&[&sponsor, source], 56, FEE, 64, vec![receive()]),
                "20",
            );
            let new = yes(
                &tip,
                &[t3(
                    &[&sponsor, source, recipient],
                    56,
                    FEE,
                    65,
                    vec![payment(payer, addr(recipient), payer, 1027, 1), receive()],
                )],
            );
            assert_eq!(amount(&new, addr(recipient), s), 1);
            assert_eq!(list(&new, addr(recipient)).len(), 20);
        }
        19 => {
            assert_eq!(list(out, aa).len(), 20);
            available(a, X, 2);
            spend(a, X, 2);
        }
        20 => {
            let q = yes(
                out,
                &[t3(
                    &[m],
                    56,
                    FEE,
                    65,
                    vec![trade(a, vec![CondAssetEq { asset: atom(X, 0) }])],
                )],
            );
            assert_eq!(amount(&q, aa, X), 0);
        }
        21 => {
            spend(a, X, 1);
            spend(b, Y, 1);
        }
        22 => {
            spend(b, X, 6);
            spend_diamond(a, 3);
        }
        23 | 25 => {
            let q = yes(out, &[t2(m, 66, vec![launch(aa)])]);
            assert_eq!(amount(&q, aa, X), 6);
        }
        26 => {
            spend_diamond(a, 3);
            no(out, t2(m, 66, vec![launch(aa)]), "already|exist");
        }
        27 => {
            let q = retry(
                p,
                vec![
                    main[2].clone(),
                    main[0].clone(),
                    main[1].clone(),
                    main[3].clone(),
                ],
                56,
                FEE,
            );
            rights(p, &q, aa, &[3]);
            assert_eq!(amount(&q, bb, X), 6);
        }
        28 => no(&tip, asset_tx(b, X, 1), "insufficient"),
        29 => {
            spend_diamond(a, 2);
            no(&tip, asset_tx(a, Y, 2), "insufficient");
        }
        30 => {
            available(a, X, 4);
            rights(p, out, aa, &[1, 2]);
            first_slot(a, 1);
        }
        31 => {
            available(b, X, 4);
            rights(p, out, bb, &[1, 2]);
            sell_both(b);
        }
        32 => {
            let q = retry(p, main.to_vec(), 44, FEE);
            assert_eq!(amount(&q, aa, X), 4);
            rights(p, &q, aa, &[1, 2]);
        }
        33 => spend(a, Y, 3),
        34 => {
            let l = bundle(
                a,
                vec![
                    get(X, 2),
                    sell(Y, 1),
                    diamonds(1),
                    CondDiaProjectedAtMost { diamond: fold(2) },
                ],
                2,
            );
            let q = retry(p, vec![l, main[1].clone()], 56, FEE);
            assert_eq!(amount(&q, aa, X), 4);
            rights(p, &q, aa, &[1, 2]);
        }
        35 => sell_both(b),
        36 => {
            let q = yes(out, &txs[1..]);
            assert_eq!((amount(&q, aa, X), amount(&q, bb, X)), (3, 3));
        }
        37 => no(
            out,
            t3(&[m], 56, FEE, 2, main.to_vec()),
            "insufficient|balance",
        ),
        38 => {
            let q = yes(out, &[t3(&[m], 56, 20000, 1, main.to_vec())]);
            assert_eq!((amount(&q, aa, Y), amount(&q, bb, X)), (4, 6));
        }
        39 => {
            let mut acts = main.to_vec();
            acts.push(payment(mm, aa, Address::default(), Y, 1));
            let q = yes(out, &[txs[0].clone(), t3(&[m, a], 56, FEE, 1, acts)]);
            assert_eq!(amount(&q, aa, Y), 3);
            assert_eq!(
                counters(&q).blackhole_asset_burn_count.uint(),
                counters(p).blackhole_asset_burn_count.uint() + 1
            );
        }
        40 => no(
            out,
            t3(&[m], 1, FEE, 1, vec![maincall(vec![0xef])]),
            "insufficient",
        ),
        41 => {
            let q = retry(p, main.to_vec(), 44, 166000);
            assert_eq!(zbal(&q, mm), 0);
        }
        42 | 43 => first_slot(a, if i == 42 { 5 } else { 4 }),
        44 | 45 => {
            let owned = if i == 44 { 2 } else { 1 };
            spend_diamond(a, owned);
            no(&tip, hand(a, 3 - owned), "owner|belong|diamond");
        }
        46 | 48 => {
            assert_eq!(
                read(out, 3).inscripts.as_list().last(),
                Some(&content(1, b"z"))
            );
            no(
                out,
                t2(b, 79, vec![push_one(1, b'p')]),
                "height|interval|200",
            );
            cooldown(b, H + 200);
        }
        47 | 49 | 50 => {
            assert_eq!(read(out, 1), primary(aa, H - 200, vec![content(1, b"z")]));
            assert_eq!(read(out, 3).inscripts.length(), 10);
            spend_diamond(a, 1);
        }
        51 => cooldown(a, H + 200),
        52 => cooldown(a, H + 400),
        53 => {
            let q = yes(p, &[txs[0].clone(), close()]);
            assert_eq!(ch::channel(&q).unwrap().close_height.uint(), H);
            assert_eq!(
                mint(&q).channel_interest_238,
                mint(out).channel_interest_238
            );
            assert_eq!(zbal(&q, bb), 300300000);
        }
        54 => {
            let q = yes(&advance(p, H + 1), txs);
            assert_eq!((amount(&q, aa, X), zbal(&q, aa)), (1, 0));
            assert_eq!(ch::channel(&q).unwrap().open_height.uint(), H + 1);
        }
        55 | 57 => {
            available(b, X, 1);
            let q = yes(out, &[close()]);
            assert_eq!((zbal(&q, aa), zbal(&q, bb)), (200200000, 100100000));
            assert_eq!(ch::channel(&q).unwrap().reuse_version.uint(), 1);
        }
        56 => no(out, close(), "open|closed"),
        58 => no(&tip, zhu_tx(b, 1), "insufficient"),
        59 => {
            spend_zhu(b, 300300);
            no(&tip, zhu_tx(b, 300301), "insufficient");
        }
        60 => {
            let q = yes(
                out,
                &[t3(
                    &[m, a, b],
                    56,
                    FEE,
                    1,
                    vec![
                        req(&[a, b]),
                        ch::close(),
                        trade(b, vec![zp(300300000), get(X, 1)]),
                        trade(a, vec![zg(300300000), sell(X, 1)]),
                    ],
                )],
            );
            assert_eq!(q.bind().height, H + 10000);
            assert_eq!((zbal(&q, bb), amount(&q, bb, X)), (300300, 1));
        }
        _ => unreachable!(),
    }
    let _ = d;
}

fn comparison(i: usize, chain: &Chain, p: &Snap, parties: [&Account; 4], main: &[Act]) {
    let [a, b, _, m] = parties;
    let (aa, bb) = (addr(a), addr(b));
    let at = AddrOrPtr::from_ptr(0);
    let trial = |acts| t3(&[m], 56, FEE, 0, acts);
    if i == 4 {
        let beta = trade(
            b,
            vec![
                get(X, 3),
                sell(Y, 3),
                zg(5),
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
        let mut altered = main.to_vec();
        altered[1] = beta;
        let txs = [trial(altered)];
        let (q, rs) = submit(chain, p, &txs, "REJECT", "asset <1025> settlement");
        assert_eq!(measure(chain, p, &txs, 0), (2664, true));
        assert!(rs.is_empty());
        rights(p, &q, aa, &[1, 2]);
        rights(p, &q, bb, &[4]);
        // Balance the X leg and recover the signed SAT sequence from the receipts.
        let left = trade(
            a,
            vec![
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
            ],
        );
        let right = trade(
            b,
            vec![
                get(X, 4),
                sell(Y, 3),
                zg(5),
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
        let (q, rs) = submit(
            chain,
            p,
            &[trial(vec![left, right, main[2].clone(), main[3].clone()])],
            "ACCEPT",
            "",
        );
        assert_eq!(balance(&q, addr(m)).satoshi.uint(), 0);
        let paired = events(&rs)
            .into_iter()
            .filter_map(|e| match e {
                EventData::TexDirected {
                    from,
                    to,
                    asset: TransferAsset::Sat(n),
                    ..
                } => Some((from, to, n.uint())),
                _ => None,
            })
            .collect::<Vec<_>>();
        assert_eq!(paired, vec![(aa, addr(m), 3), (addr(m), bb, 3)]);
        note(
            "MIX-004 control Z fully cleared, X residual remains. Signed solvent control confirms +3/-3 SAT via ordered directed movements.",
        );
        return;
    }
    let (actions, cost) = if i == 11 {
        let direct = trade(
            a,
            vec![
                sell(X, 3),
                DirectedZhuPay {
                    to: at,
                    haczhu: fold(5),
                },
            ],
        );
        let draw = trade(
            b,
            vec![
                get(X, 3),
                DirectedZhuGet {
                    from: at,
                    haczhu: fold(5),
                },
            ],
        );
        (vec![direct, draw], 2304)
    } else {
        (
            vec![trade(a, vec![sell(X, 1), get(Y, 1)]), main[1].clone()],
            2322,
        )
    };
    let (q, rs) = submit(chain, p, &[trial(actions)], "ACCEPT", "");
    assert_eq!(rs[0].gas_used, cost);
    if i == 11 {
        assert_eq!(list(&q, aa), vec![(Y, 2), (X, 3)]);
        let first = trade(
            a,
            vec![
                get(Y, 2),
                CondAssetEq { asset: atom(Y, 4) },
                sell(X, 3),
                DirectedZhuPay {
                    to: at,
                    haczhu: fold(5),
                },
            ],
        );
        let (guarded, _) = submit(
            chain,
            p,
            &[trial(vec![first, main[1].clone()])],
            "ACCEPT",
            "",
        );
        assert_eq!(list(&guarded, aa), list(&q, aa));
        assert_eq!(
            CoreStateRead::wrap(&reader(&guarded))
                .asset(&fold(Y))
                .unwrap()
                .unwrap()
                .supply
                .uint(),
            2
        );
    } else {
        assert_eq!(list(&q, aa), vec![(Y, 1)]);
        assert_eq!(list(&q, bb), vec![(X, 1)]);
        assert_eq!(
            CoreStateRead::wrap(&reader(&q))
                .asset(&fold(X))
                .unwrap()
                .unwrap()
                .supply
                .uint(),
            1
        );
    }
    note(format!(
        "MIX-{i:03} shorter signed control uses {cost} gas, same closing asset order and holdings."
    ));
}
