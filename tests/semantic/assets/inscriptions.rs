use super::{diamonds::*, *};
use field::{BlockHeight, BytesW1, DiamondInscript, Uint1, Uint8, Uint12, WireAmount};
use protocol::{guard::HeightScope, mainnet::inscription::*};
const H: u64 = 1_000_000;
#[path = "width.rs"]
mod width;
pub fn edit(n: u32, index: u8, q: u64, entry: DiamondInscript) -> Act {
    Act::HacdInscEdit(HacdInscEdit {
        diamond: name(n),
        index: Uint1::from(index),
        protocol_cost: if q == 10 {
            Amount::small(10, 246)
        } else {
            Amount::coin(q, 246)
        },
        engraved_type: entry.engraved_type,
        engraved_content: entry.content,
    })
}
pub fn host_edit(n: u32) -> String {
    format!(
        "hacd_insc_edit(\"{}\", 0 as u8, 0xf6010a, 1 as u8, 0x026f6b)\n",
        name(n).to_readable()
    )
}
fn push(ids: &[u32], q: u64) -> Act {
    Act::HacdInscPush(HacdInscPush {
        diamonds: batch(ids),
        protocol_cost: WireAmount::from_amount(Amount::coin(q, 246)),
        engraved_type: Uint1::from(1),
        engraved_content: BytesW1::from(b"ok".to_vec()).unwrap(),
    })
}
fn clean(ids: &[u32], q: u64) -> Act {
    Act::HacdInscClean(HacdInscClean {
        diamonds: batch(ids),
        protocol_cost: Amount::coin(q, 246),
    })
}
fn drop_entry(index: u8) -> Act {
    Act::HacdInscDrop(HacdInscDrop {
        diamond: name(1),
        index: Uint1::from(index),
        protocol_cost: Amount::coin(20, 246),
    })
}
fn move_entry(index: u8, q: u64) -> Act {
    Act::HacdInscMove(HacdInscMove {
        from_diamond: name(1),
        to_diamond: name(2),
        index: Uint1::from(index),
        protocol_cost: Amount::coin(q, 246),
    })
}

#[test]
fn inscriptions_and_ordered_edits() {
    let [a, b, f, m] = ["insc A", "insc B", "insc F", "insc M"].map(account);
    let ch = Chain::new(addr(&m));
    let history = Chain::new(addr(&account("prior inscription miner")));
    let [aa, bb] = [&a, &b].map(addr);
    row_test("INS", |i, row| {
        let sizes: &[usize] = match i {
            1 => &[0, 9, 10, 39, 40, 99, 100, 199],
            2 => &[9, 10, 40],
            3 => &[9, 200],
            4 => &[9],
            5 | 6 => &[0, 10],
            7 | 17 => &[0],
            8 => &[2, 40],
            9 => &[2, 0],
            12 | 13 => &[3],
            14 => &[200],
            16 => &[1, 0],
            22 | 23 => &[1, 0],
            24 => &[3, 40],
            25 => &[1, 200],
            26 => &[1, 10],
            28 | 29 => &[2, 10],
            _ => &[1],
        };
        let mut left = vec![];
        let mut right = vec![];
        let mut data = vec![];
        for (j, &size) in sizes.iter().enumerate() {
            let n = (j + 1) as u32;
            if (j == 0 && matches!(i, 11 | 30 | 31)) || (j == 1 && matches!(i, 22..=25)) {
                right.push(n)
            } else {
                left.push(n)
            }
            let h = if size == 0 {
                0
            } else {
                H - match (i, j) {
                    (5, 1) => 199,
                    (8, 0) | (29, 1) => 1,
                    _ => 200,
                }
            };
            let ch = b"xyzuvwjk"[j] as char;
            let entries = (0..size)
                .map(|k| content(1, format!("{ch}{k}").as_bytes()))
                .collect::<Vec<_>>();
            data.push((n, h, entries))
        }
        // The opening list is built with authentic, dated pushes, one per
        // existing entry at the minimum historical price. Seed only the
        // prior normal diamond rights and the required opening liquidity.
        let mut actions = std::collections::BTreeMap::<u64, Vec<Tx>>::new();
        let mut costs = [0u64; 2];
        let mut earlier_burn = 0;
        for (n, h, entries) in &data {
            let party = usize::from(right.contains(n));
            let who = [&a, &b][party];
            for (idx, entry) in entries.iter().enumerate() {
                let height = h - (entries.len() - 1 - idx) as u64 * 200;
                let q = match idx {
                    0..=9 => 0,
                    10..=39 => 20,
                    40..=99 => 50,
                    _ => 100,
                };
                earlier_burn += q * 1_000_000;
                costs[party] += HAC + q * 1_000_000;
                let op = Act::HacdInscPush(HacdInscPush {
                    diamonds: batch(&[*n]),
                    protocol_cost: WireAmount::from_amount(Amount::coin(q, 246)),
                    engraved_type: entry.engraved_type,
                    engraved_content: entry.content.clone(),
                });
                actions.entry(height).or_default().push(signed(
                    2,
                    &[who],
                    &[],
                    Amount::mei(1),
                    0,
                    NOW - 100000 + height - (H - 40000),
                    vec![op],
                ));
            }
        }
        let first = actions.keys().next().copied().unwrap_or(H);
        let parent = init(
            &history,
            first,
            &[
                (&a, 1000 * HAC + costs[0]),
                (&b, 1000 * HAC + costs[1]),
                (&f, 1000 * HAC),
            ],
        );
        let mut p = seed(&parent, &[(aa, &left), (bb, &right)], &[]);
        for (height, ops) in actions {
            p = decide(&history, &advance(&p, height), &ops, "ACCEPT", "");
        }
        p = advance(&p, H);
        assert_eq!(
            mint(&p).diamond_insc_burn_238.uint(),
            earlier_burn as u128 * 100
        );
        assert_eq!(
            mint(&p).dia_insc_push.uint(),
            sizes.iter().sum::<usize>() as u64
        );
        for who in [aa, bb] {
            assert_eq!(zbal(&p, who), 1000 * HAC)
        }
        for (n, h, entries) in &data {
            assert_eq!(
                read(&p, *n),
                primary(if left.contains(n) { aa } else { bb }, *h, entries.clone())
            );
        }
        let replace = || edit(1, 0, 10, content(1, b"ok"));
        let transfer = || one(bb, 1);
        let all = (1..=sizes.len() as u32).collect::<Vec<_>>();
        let ty3 = matches!(i,18..=20|22..=25|27..=31);
        let payer = if matches!(i, 11 | 22..=25 | 30 | 31) {
            &f
        } else {
            &a
        };
        let mut sign = vec![payer];
        if matches!(i, 22..=25) {
            sign.push(&a)
        }
        if matches!(i, 11 | 18 | 19 | 22 | 24 | 25 | 30 | 31) {
            sign.push(&b)
        }
        let mut acts = match i {
            1..=6 => vec![push(&all, [340, 69, 200, 7, 20, 20][i - 1])],
            7 => vec![push(&all, 0), clean(&all, 1000), push(&all, 0)],
            8 | 9 => vec![clean(&all, 2000)],
            10 => vec![drop_entry(0), push(&all, 0)],
            11 => vec![drop_entry(0)],
            12 => vec![drop_entry(1)],
            13 => vec![drop_entry(1), edit(1, 2, 10, content(1, b"ok"))],
            14 => vec![edit(1, 199, 10, content(1, b"ok"))],
            15 | 16 => vec![edit(
                1,
                0,
                10,
                content(if i == 15 { 100 } else { 101 }, &[0; 64]),
            )],
            17 => vec![Act::HacdInscPush(HacdInscPush {
                diamonds: batch(&[1]),
                protocol_cost: WireAmount::from_amount(Amount::zero()),
                engraved_type: Uint1::from(101),
                engraved_content: BytesW1::from(vec![0; 65]).unwrap(),
            })],
            18 => vec![transfer(), push(&all, 0)],
            19 | 20 => vec![transfer(), replace()],
            21 => vec![replace(), transfer()],
            22..=26 => vec![move_entry(
                u8::from(i == 24),
                match i {
                    24 => 50,
                    25 => 100,
                    26 => 20,
                    _ => 0,
                },
            )],
            27 => vec![select(1, 1, vec![replace(), drop_entry(0)])],
            28 => vec![select(
                1,
                1,
                vec![
                    select(
                        2,
                        2,
                        vec![
                            move_entry(0, 20),
                            Act::HeightScope(HeightScope::new(
                                BlockHeight::from(H + 1),
                                BlockHeight::default(),
                            )),
                        ],
                    ),
                    replace(),
                ],
            )],
            29 => vec![select(1, 1, vec![move_entry(0, 20), replace()])],
            30 => vec![main_src(&(host_edit(1) + "return nil"))],
            31 => {
                let k = contract(&f, 31);
                p = install(
                    &p,
                    k,
                    &format!(
                        "contract Depth {{ function external write() -> u8 {{ {} return 0 }} }}",
                        host_edit(1)
                    ),
                );
                vec![main_src(&format!(
                    "lib D = 1: {}\nreturn D.write()",
                    k.to_readable()
                ))]
            }
            32 => vec![edit(1, 0, 65537, content(1, b"ok"))],
            _ => unreachable!(),
        };
        if ty3 && sign.len() > 1 {
            acts.insert(0, req(&sign[1..]))
        }
        let fee = if ty3 { FEE } else { HAC };
        let list = if i == 31 {
            vec![addr(payer), contract(&f, 31).to_addr()]
        } else {
            vec![]
        };
        let mut txs = vec![signed(
            if ty3 { 3 } else { 2 },
            &sign,
            &list,
            zhu(fee),
            if ty3 { 99 } else { 0 },
            NOW - 10,
            acts,
        )];
        if i == 21 {
            txs.push(tx(2, &[&b], Amount::mei(1), 0, 1, vec![push(&[1], 0)]))
        }
        let why = match i {
            2 => "cost expected",
            3 => "maximum inscriptions",
            5 | 10 | 21 | 29 => "cooldown",
            9 => "cannot find any inscriptions|no inscription",
            13 => "index",
            15 => "readable",
            17 => "cannot exceed 64",
            18 => "owner|belong",
            20 | 23 => "sign",
            25 => "full",
            27 => "top|scope|ast",
            31 => "actdisabled|disabled",
            32 => "amount size",
            _ => "",
        };
        let verdict = if i == 32 {
            incomplete(
                "INS-R09 open width policy. A mantissa-only cap accepts and burns 655.37 HAC. A wire-size cap rejects with zero effects.",
            );
            // The running implementation selects the whole-encoding branch.
            // FORK-013..033 test that observation. The policy stays open.
            "REJECT"
        } else {
            row[8]
        };
        let (out, receipts) = verdict_with_receipts(&ch, &p, &txs, verdict, why);
        if verdict == "REJECT" {
            for &(n, _, _) in &data {
                assert_eq!(read(&out, n), read(&p, n))
            }
            assert_eq!(mint(&p), mint(&out));
            assert_eq!(check_fees(&p, &out, 0, 0, 0), 0);
            let attempt = |actor: &Account, op| tx(2, &[actor], Amount::mei(1), 0, 80, vec![op]);
            let mut src = String::new();
            for (n, _, list) in &data {
                let id = name(*n).to_readable();
                src += &format!("assert hacd_insc_num(\"{id}\") == {}\n", list.len());
                if !list.is_empty() {
                    src += &format!(
                        "assert hacd_insc_get(\"{id}\",0 as u8) == {}\n",
                        literal(list[0].content.as_ref())
                    );
                }
            }
            probe(&ch, &out, &src);

            if i == 13 {
                let dropped = decide(&ch, &p, &[attempt(&a, drop_entry(1))], "ACCEPT", "");
                let old = vec![content(1, b"x0"), content(1, b"x2")];
                assert_eq!(read(&dropped, 1), primary(aa, H, old.clone()));
                let candidate = |index| attempt(&a, edit(1, index, 10, content(1, b"ok")));
                let at = advance(&dropped, H + 200);
                let fail = decide(&ch, &at, &[candidate(2)], "REJECT", "index");
                assert_eq!(read(&fail, 1), primary(aa, H, old));
                assert_eq!(mint(&fail), mint(&dropped));
                let changed = decide(&ch, &at, &[candidate(1)], "ACCEPT", "");
                assert_eq!(
                    read(&changed, 1),
                    primary(aa, H + 200, vec![content(1, b"x0"), content(1, b"ok")])
                );
                assert_eq!(zbal(&at, aa) - zbal(&changed, aa), HAC + HAC / 10);
                assert_eq!(mint(&changed).dia_insc_edit.uint(), 1);
                assert_eq!(check_fees(&at, &changed, HAC, HAC / 10, HAC / 10), 0);
                decide(
                    &ch,
                    &advance(&changed, H + 399),
                    &[candidate(0)],
                    "REJECT",
                    "cooldown",
                );
                decide(
                    &ch,
                    &advance(&changed, H + 400),
                    &[candidate(0)],
                    "ACCEPT",
                    "",
                );
                // Same-block attempts isolate the independent cooldown.
                decide(
                    &ch,
                    &p,
                    &[tx(
                        2,
                        &[&a],
                        Amount::mei(1),
                        0,
                        81,
                        vec![drop_entry(1), edit(1, 1, 10, content(1, b"ok"))],
                    )],
                    "REJECT",
                    "cooldown",
                );
                note(
                    "INS-013 control, both edits start at the same H+200 parent after signed stable removal.",
                );
            }
            match i {
                2 | 5 => {
                    let next = decide(
                        &ch,
                        &advance(&p, H + 1),
                        &[attempt(&a, push(&all, if i == 2 { 70 } else { 20 }))],
                        "ACCEPT",
                        "",
                    );
                    for (idx, &size) in sizes.iter().enumerate() {
                        assert_eq!(read(&next, idx as u32 + 1).inscripts.length(), size + 1);
                    }
                }
                3 | 9 => {
                    decide(&ch, &p, &[attempt(&a, push(&[1], 0))], "ACCEPT", "");
                }
                10 | 13 | 15 | 18 | 21 | 27 | 29 => {
                    decide(&ch, &p, &[attempt(&a, replace())], "ACCEPT", "");
                }
                17 => {
                    let op = Act::HacdInscPush(HacdInscPush {
                        diamonds: batch(&[1]),
                        protocol_cost: WireAmount::from_amount(Amount::zero()),
                        engraved_type: Uint1::from(101),
                        engraved_content: BytesW1::from(vec![0; 64]).unwrap(),
                    });
                    decide(&ch, &p, &[attempt(&a, op)], "ACCEPT", "");
                }
                20 => {
                    decide(
                        &ch,
                        &p,
                        &[tx(
                            3,
                            &[&a, &b],
                            zhu(FEE),
                            99,
                            80,
                            vec![req(&[&b]), transfer(), replace()],
                        )],
                        "ACCEPT",
                        "",
                    );
                }
                23 => {
                    decide(
                        &ch,
                        &p,
                        &[tx(
                            3,
                            &[&f, &a, &b],
                            zhu(FEE),
                            99,
                            80,
                            vec![req(&[&a, &b]), move_entry(0, 0)],
                        )],
                        "ACCEPT",
                        "",
                    );
                }
                25 => {
                    decide(&ch, &p, &[attempt(&a, replace())], "ACCEPT", "");
                }
                31 => {
                    decide(
                        &ch,
                        &p,
                        &[tx(
                            3,
                            &[&f, &b],
                            zhu(FEE),
                            99,
                            80,
                            vec![req(&[&b]), main_src(&(host_edit(1) + "return nil"))],
                        )],
                        "ACCEPT",
                        "",
                    );
                }
                32 => {
                    let edit_at = |q| attempt(&a, edit(1, 0, q, content(1, b"ok")));
                    assert_eq!(Amount::coin(65535, 246).size(), 4);
                    assert_eq!(Amount::coin(65536, 246).size(), 5);
                    let max = decide(&ch, &p, &[edit_at(65535)], "ACCEPT", "");
                    assert_eq!(zbal(&max, aa), 1000 * HAC - HAC - 65535 * 1_000_000);
                    decide(&ch, &p, &[edit_at(65536)], "REJECT", "amount size");
                    decide(&ch, &advance(&out, H + 1), &[edit_at(10)], "ACCEPT", "");
                }
                _ => unreachable!(),
            }
            return;
        }
        let mut t = mint(&p);
        let add =
            |field: &mut Uint8, by: i64| *field = Uint8::from((field.uint() as i64 + by) as u64);
        let mut expected = vec![];
        let q;
        let paid_kind;
        let v = content(1, b"ok");
        match i {
            1 | 4 | 6 | 7 => {
                let calls = if i == 7 { 2 } else { 1 };
                for (_, h, entries) in &mut data {
                    if entries.is_empty() {
                        add(&mut t.dia_insc_live_diamond, 1)
                    }
                    entries.push(v.clone());
                    *h = H;
                }
                add(&mut t.diamond_engraved, calls);
                add(
                    &mut t.dia_insc_push,
                    if i == 7 { 2 } else { data.len() as i64 },
                );
                if i == 7 {
                    add(&mut t.dia_insc_clean, 1);
                    add(&mut t.dia_insc_drop, 1);
                    expected.extend([32, 33, 32]);
                    q = 1000;
                    paid_kind = 33
                } else {
                    expected.push(32);
                    q = match i {
                        1 => 340,
                        4 => 7,
                        _ => 20,
                    };
                    paid_kind = 32
                }
            }
            8 => {
                for (_, h, e) in &mut data {
                    e.clear();
                    *h = 0
                }
                add(&mut t.dia_insc_clean, 1);
                add(&mut t.dia_insc_drop, 42);
                add(&mut t.dia_insc_live_diamond, -2);
                expected.push(33);
                q = 2000;
                paid_kind = 33
            }
            11 | 12 => {
                data[0].1 = H;
                data[0].2.remove(usize::from(i == 12));
                add(&mut t.dia_insc_drop, 1);
                if i == 11 {
                    add(&mut t.dia_insc_live_diamond, -1)
                }
                expected.push(36);
                q = 20;
                paid_kind = 36
            }
            14 | 16 | 19 | 28 | 30 | 32 => {
                data[0].1 = H;
                data[0].2[if i == 14 { 199 } else { 0 }] =
                    if i == 16 { content(101, &[0; 64]) } else { v };
                if i == 19 {
                    left.clear();
                    right.push(1)
                }
                add(&mut t.dia_insc_edit, 1);
                expected.push(34);
                q = if i == 32 { 65537 } else { 10 };
                paid_kind = 34;
            }
            22 | 24 | 26 => {
                data[0].1 = H;
                data[1].1 = H;
                let moved = data[0].2.remove(usize::from(i == 24));
                data[1].2.push(moved);
                add(&mut t.dia_insc_move, 1);
                if i == 26 {
                    add(&mut t.dia_insc_live_diamond, -1)
                }
                expected.push(35);
                q = match i {
                    24 => 50,
                    26 => 20,
                    _ => 0,
                };
                paid_kind = 35
            }
            _ => unreachable!(),
        }
        t.diamond_insc_burn_238 =
            Uint12::from(t.diamond_insc_burn_238.uint() + q as u128 * 100_000_000);
        assert_eq!(mint(&out), t);
        let ev = business_events(&receipts);
        let actual = ev
            .iter()
            .map(|x| match x {
                MainnetEvent::InscriptionPush => 32,
                MainnetEvent::InscriptionClean(clean) => {
                    assert_eq!(clean.removed.uint(), if i == 8 { 42 } else { 1 });
                    33
                }
                MainnetEvent::InscriptionDrop(d) => {
                    assert_eq!(d.owner, if i == 11 { bb } else { aa });
                    36
                }
                MainnetEvent::InscriptionMove(m) => {
                    assert_eq!(m.from_owner, aa);
                    assert_eq!(m.to_owner, if i == 26 { aa } else { bb });
                    assert_eq!(m.target_index.uint() as usize, sizes[1]);
                    assert_eq!(&m.inscription, data[1].2.last().unwrap());
                    35
                }
                MainnetEvent::InscriptionEdit(e) => {
                    assert_eq!(e.payer, addr(payer));
                    assert_eq!(e.owner, if right.contains(&1) { bb } else { aa });
                    assert_eq!(e.diamond, name(1));
                    assert_eq!(e.inscription, data[0].2[e.index.uint() as usize]);
                    34
                }
                _ => unreachable!(),
            })
            .collect::<Vec<_>>();
        assert_eq!(actual, expected);
        for kind in 32..=36 {
            let amounts = burns(&receipts, kind);
            if q > 0 && kind == paid_kind {
                assert!(
                    matches!(&amounts[..],[(who,base::TransferAsset::Hac(v))] if *who==addr(payer)&&units(v,246)==q as u128)
                )
            } else {
                assert!(amounts.is_empty())
            }
        }
        let got = if ty3 { fee } else { fee / 10 };
        let burn = q * 1_000_000;
        let gas = check_fees(&p, &out, fee, got, burn);
        if ty3 {
            let surcharge = match i {
                19 | 30 => 144,
                22 => 153,
                24 => 162,
                28 => 160 + 162 + 144,
                _ => unreachable!(),
            };
            let measured = meter::measure(&ch, &p, &txs, 0);
            note(format!("meter={:?}", measured.cost));
            assert!(measured.error.is_none());
            assert_eq!(receipts[0].gas_used, measured.used());
            if i == 30 {
                assert!(receipts[0].gas_used >= surcharge)
            } else {
                assert_eq!(receipts[0].gas_used, surcharge)
            }
            assert_eq!(gas, PRICE * receipts[0].gas_charged as u64);
        } else {
            assert_eq!(gas, 0)
        }
        assert_eq!(zbal(&out, ch.miner), 8 * HAC + got);
        for who in [aa, bb, addr(&f)] {
            assert_eq!(
                zbal(&out, who),
                1000 * HAC
                    - if who == addr(payer) {
                        fee + gas + burn
                    } else {
                        0
                    }
            )
        }
        rights(&p, &out, aa, &left);
        rights(&p, &out, bb, &right);
        let mut src = list_check(aa, &left) + &list_check(bb, &right);
        for (n, h, entries) in data {
            let owner = if left.contains(&n) { aa } else { bb };
            let id = name(n).to_readable();
            src += &format!("assert hacd_insc_num(\"{id}\") == {}\n", entries.len());
            if let Some(entry) = entries.last() {
                src += &format!(
                    "assert hacd_insc_get(\"{id}\",{} as u8) == {}\n",
                    entries.len() - 1,
                    literal(entry.content.as_ref())
                );
            }
            assert_eq!(read(&out, n), primary(owner, h, entries))
        }
        probe(&ch, &out, &src);
        let retry = |delay: u64, who: &[&Account], op, expected, why| {
            decide(
                &ch,
                &advance(&out, H + delay),
                &[tx(2, who, Amount::mei(1), 0, 81, vec![op])],
                expected,
                why,
            )
        };
        match i {
            1 | 14 => {
                retry(
                    200,
                    &[&a],
                    push(&[if i == 1 { 8 } else { 1 }], 100),
                    "REJECT",
                    "maximum inscriptions",
                );
            }
            4 => {
                retry(200, &[&a], push(&[1], 19), "REJECT", "cost expected");
                retry(200, &[&a], push(&[1], 20), "ACCEPT", "");
            }
            6 => {
                for key in [1, 2] {
                    retry(199, &[&a], push(&[key], 20), "REJECT", "cooldown");
                }
            }
            7 | 11 | 26 => {
                retry(
                    if i == 11 { 199 } else { 1 },
                    &[if i == 11 { &b } else { &a }],
                    push(&[1], 0),
                    "REJECT",
                    "cooldown",
                );
            }
            8 => {
                retry(1, &[&a], push(&[1, 2], 0), "ACCEPT", "");
            }
            12 => {
                retry(200, &[&a], edit(1, 1, 10, content(1, b"ok")), "ACCEPT", "");
            }
            16 => {
                let moved = retry(200, &[&a], move_entry(0, 0), "ACCEPT", "");
                assert_eq!(
                    read(&moved, 2),
                    primary(aa, H + 200, vec![content(101, &[0; 64])])
                );
            }
            19 => {
                retry(200, &[&b], push(&[1], 0), "ACCEPT", "");
            }
            22 => {
                retry(1, &[&a], push(&[1], 0), "REJECT", "cooldown");
                retry(1, &[&b], push(&[2], 0), "REJECT", "cooldown");
            }
            24 => {
                let movement = Act::HacdInscMove(HacdInscMove {
                    from_diamond: name(2),
                    to_diamond: name(1),
                    index: Uint1::from(40),
                    protocol_cost: Amount::zero(),
                });
                let next = retry(200, &[&a, &b], movement, "ACCEPT", "");
                assert_eq!(read(&next, 1).inscripts.as_list()[2], content(1, b"x1"));
            }
            28 => {
                retry(1, &[&a], push(&[2], 20), "ACCEPT", "");
            }
            30 => {
                retry(1, &[&b], replace(), "REJECT", "cooldown");
            }
            _ => {}
        }
    });
}
