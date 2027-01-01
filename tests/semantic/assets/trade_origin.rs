//! Funding and deployment controls for CLR-R01 and ATM-R01. Only setup
//! programs and setup signers differ from the original primary fixtures.
//! These contracts retain the setup arms after publication.
use super::*;
use crate::histories::{History, run_pair, sponsor};

fn deposit_program(atomic: bool, side_a: bool, source: String, donor: Address) -> String {
    let from = fit_addr(donor);
    let hac = if atomic {
        let (x, y) = if side_a { ("p", "d") } else { ("1", "2") };
        format!(
            r#"if other == {from} {{
            status_put("{x}",0 as u8)
            status_put("{y}",0 as u8)
            return nil
        }}"#
        )
    } else {
        String::new()
    };
    let mut src = source;
    if atomic {
        let header = "abstract PayableHAC(other:address,v:bytes){";
        assert_eq!(src.matches(header).count(), 1);
        src = src.replace(header, &format!("{header}\n{hac}\n"));
    }
    let extra = if !side_a {
        format!(
            "abstract PayableAsset(other:address,serial:u64,v:u64){{ assert other == {from}\nreturn nil }}"
        )
    } else if !atomic {
        format!(
            "abstract PayableHAC(other:address,v:bytes){{ assert other == {from}\nreturn nil }}"
        )
    } else {
        String::new()
    };
    src.replacen('{', &format!("{{\n{extra}\n"), 1)
}

fn ready(early: &Chain, p: &Account, programs: [String; 2], atomic: bool) -> Snap {
    let ua = account("opening cash donor");
    let ub = account("opening asset donor");
    let (ca, cb) = (contract(p, 1), contract(p, 2));
    let (aa, bb) = (ca.to_addr(), cb.to_addr());
    let before = init(
        early,
        899997,
        &[(p, 1000 * HAC), (&ua, 50 * HAC), (&ub, 100 * HAC)],
    );
    let mut setup = vec![];
    let mut images = vec![];
    for (j, program) in programs.into_iter().enumerate() {
        let donor = if j == 0 { &ua } else { &ub };
        let src = deposit_program(atomic, j == 0, program, addr(donor));
        let (code, ..) =
            vm::fitshc::compiler::compile_with_names(&src, &[], &mainnet::params::address_policy())
                .unwrap();
        let image = code.into_sto();
        setup.push(tx(
            3,
            &[p],
            zhu(FEE),
            99,
            50 + j as u64,
            vec![crate::rent::deployment(1 + j as u32, &image)],
        ));
        images.push(image);
    }
    let supply = if atomic { 2 } else { 6 };
    let mut payments = vec![tx(
        3,
        &[&ua],
        zhu(FEE),
        99,
        55,
        vec![pay(aa, Amount::mei(9))],
    )];
    if atomic {
        payments.push(tx(
            3,
            &[&ub],
            zhu(FEE),
            99,
            56,
            vec![pay(bb, Amount::mei(3))],
        ));
    }
    for (j, token) in ["X", "Y"]
        .into_iter()
        .take(if atomic { 2 } else { 1 })
        .enumerate()
    {
        let serial = 1025 + j as u64;
        let mut x = meta(serial, addr(&ub), supply);
        x.ticket = BytesW1::from(token.as_bytes().to_vec()).unwrap();
        x.name = BytesW1::from(format!("Token{token}").into_bytes()).unwrap();
        setup.push(tx(
            2,
            &[&ub],
            Amount::mei(1),
            0,
            52 + j as u64,
            vec![issue(x, Amount::mei(8))],
        ));
        payments.push(tx(
            3,
            &[&ub],
            zhu(FEE),
            99,
            57 + j as u64,
            vec![payment(addr(&ub), addr(&ub), bb, serial, supply)],
        ));
    }
    let born = decide(early, &before, &setup, "ACCEPT", "");
    let funded = decide(early, &born, &payments, "ACCEPT", "");
    for (i, _) in payments.iter().enumerate() {
        let r = meter::trace(early, &born, &payments, i);
        assert_eq!(r.frames.len(), 1);
        assert!(r.error.is_none());
        assert_eq!(r.cost[2], if atomic && i < 2 { 128 } else { 0 });
    }
    let sweep = |user: &Account, target, id| {
        tx(
            2,
            &[user],
            zhu(FEE),
            0,
            id,
            vec![pay(
                early.miner,
                zhu(zbal(&funded, addr(user)) - target - FEE),
            )],
        )
    };
    let out = decide(
        early,
        &funded,
        &[
            sweep(p, 100 * HAC, 60),
            sweep(&ua, 0, 61),
            sweep(&ub, 0, 62),
        ],
        "ACCEPT",
        "",
    );
    assert_eq!(out.bind().height, 899999);
    for (ctr, img) in [ca, cb].into_iter().zip(images.iter()) {
        crate::pricing::check_image(&out, ctr, img);
    }
    for (who, want) in [
        (addr(p), 100 * HAC),
        (aa, 9 * HAC),
        (bb, if atomic { 3 * HAC } else { 0 }),
        (addr(&ua), 0),
        (addr(&ub), 0),
    ] {
        assert_eq!(zbal(&out, who), want);
    }
    for (ctr, x, y) in [(ca, "p", "d"), (cb, "1", "2")] {
        if atomic {
            status(&out, ctr, &[(x, Value::U8(0)), (y, Value::U8(0))]);
        } else {
            status(&out, ctr, &[]);
        }
    }
    assert_eq!(amount(&out, bb, 1025), supply);
    assert_eq!(amount(&out, bb, 1026), if atomic { 2 } else { 0 });
    out
}

fn selected(topic: &str, rows: &str, run: impl Fn(&[&str])) {
    let mut seen = cases(topic)
        .into_iter()
        .map(|r| (r[15].split(',').next().unwrap(), r[0]))
        .collect::<HashMap<_, _>>();
    assert_eq!(seen.len(), if topic == "ATM" { 68 } else { 80 });
    for line in rows.lines().skip(1) {
        let r = line.split(char::from(9)).collect::<Vec<_>>();
        let Some(primary) = seen.remove(r[0]) else {
            continue;
        };
        verify(&format!("ORIGIN.{primary}"), "BLOCK", || {
            run(&r);
        });
    }
    assert!(seen.is_empty());
    finish();
}

#[test]
fn signed_origin_clearing() {
    let early = Chain::new(addr(&account("prior M")));
    let [p, f, m] = ["credit P", "credit F", "credit M"].map(account);
    let chain = Chain::new(addr(&m));
    let ca = contract(&p, 1);
    let cb = contract(&p, 2);
    let (aa, bb, pp) = (ca.to_addr(), cb.to_addr(), addr(&p));

    let mut parents = HashMap::new();
    for a in 1..=2 {
        for b in 1..=2 {
            verify(&format!("ORIGIN.CLR.A{a}B{b}"), "BLOCK", || {
                let tip = ready(
                    &early,
                    &p,
                    [
                        clearing_contract(true, pp, bb, a),
                        clearing_contract(false, pp, aa, b),
                    ],
                    false,
                );
                parents.insert((a, b), tip);
            });
        }
    }
    finish();
    let hac = |lots| pair_hac(aa, bb, Amount::mei(lots * 3));
    let asset = |lots| payment(pp, bb, aa, 1025, lots * 2);
    let create = |id, tag, mode, action| {
        tx(
            3,
            &[&p],
            zhu(FEE),
            99,
            id,
            vec![
                msg(&[tag, mode]),
                select(1, 1, vec![action, pay(addr(&f), zhu(1))]),
            ],
        )
    };
    selected(
        "CLR",
        include_str!("../../../semantics/hvm/clearing.tsv"),
        |r| {
            let parent = &parents[&(n(r, 5), n(r, 6))];
            let hx = r[1] == "HX";
            let (first, second) = if hx {
                (hac(n(r, 3)), asset(n(r, 4)))
            } else {
                (asset(n(r, 4)), hac(n(r, 3)))
            };
            let tag = if hx { 19 } else { 14 };
            let vote = match r[7] {
                "ok" => 0,
                "permit" => 1,
                "payable" => 2,
                "number" => 3,
                _ => unreachable!(),
            };
            let cut = r[2] == "CUT";
            let txs = if r[2] == "JOIN" {
                vec![create(1, tag, vote, select(2, 2, vec![first, second]))]
            } else {
                let mut txs = vec![create(1, tag, vote, first)];
                if !cut || !r[14].starts_with("T1.") {
                    txs.push(create(2, tag, vote, second))
                }
                txs
            };
            let why = if r[14].ends_with('!') {
                "fault|abort|return|payable"
            } else {
                "deferred|revert|return"
            };
            let History {
                out,
                receipts,
                reports,
            } = run_pair(&chain, parent, &txs, cut, r[15], why, 0);
            assert_eq!(receipts.len() as u64, n(r, 17));
            sponsor(&chain, parent, &out, pp, &receipts, n(r, 18), n(r, 23), 0);
            assert_eq!(zbal(&out, addr(&f)), n(r, 23));
            for (j, ctr) in [ca, cb].into_iter().enumerate() {
                assert_eq!(zbal(&out, ctr.to_addr()), n(r, 19 + 2 * j) * HAC);
                assert_eq!(amount(&out, ctr.to_addr(), 1025), n(r, 20 + 2 * j));
                status(
                    &out,
                    ctr,
                    &[
                        ("h", byte(r[24])),
                        ("x", byte(r[25])),
                        ("w", byte(r[26 + j])),
                    ],
                );
            }
            let paid = zbal(&out, bb) / (3 * HAC);
            let shipped = amount(&out, aa, 1025) / 2;
            assert_eq!(paid.min(shipped), n(r, 28));
            assert_eq!(paid.saturating_sub(shipped) * 2, n(r, 29));
            assert_eq!(shipped.saturating_sub(paid) * 3, n(r, 30));
            let sum = |idx: usize| reports.iter().map(|t| t.cost[idx] as u64).sum::<u64>();
            let vectors = |idx: usize| counts(r[idx]).into_iter().sum::<u64>();
            assert_eq!(sum(2), vectors(43));
            assert_eq!(sum(3), vectors(44) + vectors(45));
            assert_eq!(
                reports.iter().map(|t| t.frames.len() as u64).sum::<u64>(),
                vectors(37) + vectors(39)
            );
            assert!(sum(0) >= vectors(41));
            assert!(sum(1) >= vectors(42));
            assert_eq!(
                reports
                    .iter()
                    .take(receipts.len())
                    .map(|t| t.cost[2] as u64)
                    .sum::<u64>(),
                n(r, 46)
            );
            let probe = match r[33] {
                "read" => return,
                "HX1" => create(3, 19, 0, select(2, 2, vec![hac(1), asset(1)])),
                s if s.starts_with('X') => create(3, 19, 0, asset(counts(s)[0])),
                s => create(3, 14, 0, hac(counts(s)[0])),
            };
            let tip = decide(&chain, &out, &[probe], "ACCEPT", "");
            let z = n(r, 34);
            assert_eq!(zbal(&tip, aa), (9 - 3 * z) * HAC);
            assert_eq!(amount(&tip, aa, 1025), 2 * z);
            for (j, ctr) in [ca, cb].into_iter().enumerate() {
                status(
                    &tip,
                    ctr,
                    &[
                        ("h", Value::U8(z as u8)),
                        ("x", Value::U8(z as u8)),
                        ("w", byte(r[35 + j])),
                    ],
                )
            }
        },
    );
}

#[test]
fn signed_origin_orders() {
    let early = Chain::new(addr(&account("prior M")));
    let [p, f, m] = ["orders P", "orders F", "orders M"].map(account);
    let chain = Chain::new(addr(&m));
    let ca = contract(&p, 1);
    let cb = contract(&p, 2);
    let (aa, bb, pp) = (ca.to_addr(), cb.to_addr(), addr(&p));

    let mut compiled = HashMap::new();
    for profile in ["PAIR", "ITEM", "POOL", "STALE"] {
        verify(&format!("ORIGIN.ATM.{profile}"), "BLOCK", || {
            let tip = ready(
                &early,
                &p,
                [
                    order_contract(true, profile, pp, bb),
                    order_contract(false, profile, pp, aa),
                ],
                true,
            );
            compiled.insert(profile, tip);
        });
    }
    finish();
    let nodes = include_str!("../../../semantics/hvm/atomic-nodes.tsv")
        .lines()
        .skip(1)
        .map(|s| s.split('\t').collect::<Vec<_>>())
        .collect::<Vec<_>>();
    let node = |id: &str| &nodes[serial(id) - 1];
    let create = |op: &str, id: u64| {
        let i = op.as_bytes()[1] - b'0';
        let h = pair_hac(aa, bb, Amount::mei(3));
        let x = payment(pp, bb, aa, 1024 + i as u64, 1);
        let r = pair_hac(bb, aa, Amount::mei(3));
        let mut list = match op.as_bytes()[0] {
            b'H' => vec![h],
            b'X' => vec![x],
            b'R' => vec![r],
            _ => vec![
                select(2, 2, if i == 1 { vec![h, x] } else { vec![x, h] }),
                r,
            ],
        };
        list.push(pay(addr(&f), zhu(1)));
        tx(
            3,
            &[&p],
            zhu(FEE),
            99,
            id,
            vec![msg(&[i]), select(1, 1, list)],
        )
    };
    let check = |out: &Snap, node: &[&str]| {
        status(out, ca, &[("p", byte(node[6])), ("d", byte(node[7]))]);
        status(out, cb, &[("1", byte(node[8])), ("2", byte(node[9]))]);
        for (i, who) in [aa, bb].into_iter().enumerate() {
            assert_eq!(zbal(out, who), n(node, 10 + i) * HAC);
            for j in 0..2 {
                assert_eq!(amount(out, who, 1025 + j as u64), n(node, 12 + i * 2 + j))
            }
        }
    };

    let witness = |source: &[&str]| {
        let mut par = compiled[source[1]].clone();
        let mut ledger = Orders::default();
        if source[3] != "-" {
            for (i, op) in source[3].split(',').enumerate() {
                let child = decide(&chain, &par, &[create(op, i as u64)], "ACCEPT", "");
                ledger = ledger.advance(&par, &child, aa, bb, op);
                par = child;
            }
        }
        check(&par, source);
        ledger.verify(source);
        (par, ledger)
    };

    selected(
        "ATM",
        include_str!("../../../semantics/hvm/atomic-edges.tsv"),
        |r| {
            let (par, ledger) = witness(node(r[1]));
            let t = create(r[2], 90);
            let (out, rs) = verdict_with_receipts(
                &chain,
                &par,
                std::slice::from_ref(&t),
                r[4],
                "deferred|revert|return",
            );
            check(&out, node(r[3]));
            ledger.advance(&par, &out, aa, bb, r[2]).verify(node(r[3]));
            assert_eq!(zbal(&out, addr(&f)) - zbal(&par, addr(&f)), n(r, 15));
            let report = meter::trace(&chain, &par, &[t], 0);
            meter_note(&report);
            assert_eq!(report.frames.len() as u64 * 80, n(r, 17));
            atomic_path(&report, r, &rs);
            assert_eq!(report.cost[2] as u64, n(r, 20));
            assert_eq!(report.cost[3] as u64, n(r, 16) * 40 + n(r, 22));
            assert_eq!(report.error.is_some(), r[4] == "REJECT");
            let fees = rs.len() as u64 * FEE;
            let gas = check_fees(&par, &out, fees, fees, 0);
            assert_eq!(zbal(&par, pp) - zbal(&out, pp), gas + fees + n(r, 15));
            assert_eq!(
                zbal(&out, chain.miner) - zbal(&par, chain.miner),
                fees + rs.len() as u64 * 8 * HAC
            );
            if let Some(ev) = rs.first() {
                assert_eq!(ev.gas_used, report.used());
                assert_eq!(gas, ev.gas_charged as u64 * PRICE)
            }
            // Exercise the named successor on the actual focal tip, including
            // the unchanged source following an unsuccessful deferred check.
            for (primary, follow) in audit::atomic_successors(r) {
                let t = create(follow[2], 91);
                let (next, paid) =
                    verdict_with_receipts(&chain, &out, &[t], follow[4], "deferred|revert|return");
                let target = node(follow[3]);
                check(&next, target);
                ledger
                    .advance(&par, &out, aa, bb, r[2])
                    .advance(&out, &next, aa, bb, follow[2])
                    .verify(target);
                assert_eq!(zbal(&next, addr(&f)) - zbal(&out, addr(&f)), n(&follow, 15));
                let fee = FEE * paid.len() as u64;
                let burnt = check_fees(&out, &next, fee, fee, 0);
                assert_eq!(
                    burnt,
                    PRICE * paid.iter().map(|e| e.gas_charged as u64).sum::<u64>()
                );
                note(format!(
                    "{primary} signed continuation {} -> {}",
                    follow[0], target[0]
                ));
            }
        },
    )
}
