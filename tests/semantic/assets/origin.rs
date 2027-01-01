//! Supplementary runs. The original journal is kept intact. Changing just
//! the submitted tail must leave the complete attempted overlay transcript,
//! the first error and the disposable local meter unchanged.
use super::*;
#[path = "../observer.rs"]
mod observer;

fn cut(c: &Chain, p: &Snap, txs: &[Tx]) -> (String, Vec<serde_json::Value>) {
    let (watched, tape) = observer::observe(p.clone());
    let b = c.candidate(p, txs);
    let decoded = c.engine.decode_block(b.bytes()).unwrap();
    let err = c
        .engine
        .execute_block(watched, &decoded, &c.engine.cap_strict())
        .err()
        .expect("expected failure before unentered suffix");
    (err.msg, tape.take())
}

// A HashMap flush can visit independent keys in different orders. Sort
// only contiguous writes, stably by key. No write crosses a read, save,
// commit, undo or delete, and same-key chronology remains byte exact.
fn ordered(mut tape: Vec<serde_json::Value>) -> Vec<serde_json::Value> {
    for run in tape.split_mut(|a| a[0] != "write") {
        run.sort_by(|a, b| a[1].as_str().unwrap().cmp(b[1].as_str().unwrap()));
    }
    tape
}

fn denied(c: &Chain, p: &Snap, txs: &[Tx], attempted: usize, why: &str) {
    assert!(attempted > 0 && attempted < txs.len());
    let (short, before) = cut(c, p, &txs[..attempted]);
    let (full, after) = cut(c, p, txs);
    let err = c
        .execute(p, txs)
        .err()
        .expect("expanded block should reject");
    stop(&err, why);
    assert_eq!(err, full);
    assert_eq!(full, short);
    assert_eq!(ordered(before), ordered(after.clone()));
    assert!(!after.iter().any(|a| a[0] == "freeze"));
    assert_eq!(
        after.iter().filter(|a| a[0] == "save" && a[1] == 0).count(),
        attempted + 1
    );
    let mut work = vec![];
    for j in 0..attempted {
        let old = meter::measure(c, p, &txs[..attempted], j);
        let new = meter::trace(c, p, txs, j);
        assert_eq!(old.cost, new.cost);
        assert_eq!(old.rebate, new.rebate);
        assert_eq!(new.error.is_some(), j + 1 == attempted);
        assert_eq!(old.error.is_some(), new.error.is_some());
        work.push((new.cost, new.rebate));
    }
    let bytes = txs
        .iter()
        .map(|t| hex::encode(t.bytes()))
        .collect::<Vec<_>>();
    note(format!(
        "TAIL {}",
        serde_json::json!({"attempted":attempted,"txs":bytes,"work":work,"events":after})
    ));
}

pub(crate) fn expanded(
    c: &Chain,
    p: &Snap,
    txs: &[Tx],
    order: &str,
    cuts: &str,
    end: usize,
    why: &str,
) {
    let mut parent = p.clone();
    for part in crate::pricing::group_ranges(order, cuts) {
        if part.end >= end {
            let attempted = end - part.start;
            denied(c, &parent, &txs[part], attempted, why);
            return;
        }
        parent = decide(c, &parent, &txs[part], "ACCEPT", "");
    }
    unreachable!("missing rejection")
}

#[test]
fn signed_origin_net_tail() {
    let [p, c, f, m] = ["round P", "round C", "round F", "round M"].map(account);
    let chain = Chain::new(addr(&m));
    let a = addr(&p);
    let b = contract(&p, 5);
    let base = reg(
        &init(&chain, 900000, &[(&p, 100 * HAC)]),
        1025,
        a,
        6,
        &[(a, 6)],
    );
    let mut parents = HashMap::new();
    for prog in ["LEG", "TX", "TOTAL"] {
        for round in ["Floor", "Ceil", "HalfUp", "HalfEven", "Exact"] {
            parents.insert((prog, round), install(&base, b, &rounding(prog, round, a)));
        }
    }
    let release = main_src(&format!(
        "lib B = 1: {}\nvar q = B:quote()\nif q == 0 {{ return true }}\ntransfer_hac_to({},zhu_to_hac(q))\nreturn nil",
        b.to_readable(),
        fit_addr(addr(&c))
    ));
    let z = signed(
        3,
        &[&p],
        &[a, b.to_addr()],
        zhu(FEE),
        99,
        NOW - 1,
        vec![select(1, 1, vec![release, pay(addr(&f), zhu(1))])],
    );
    let deposit = |idx, parts: &[u64]| {
        tx(
            3,
            &[&p],
            zhu(FEE),
            99,
            idx,
            parts
                .iter()
                .map(|&q| payment(a, a, b.to_addr(), 1025, q))
                .collect(),
        )
    };

    let mut done = 0;
    for line in include_str!("../../../semantics/hvm/rounding.tsv")
        .lines()
        .skip(1)
    {
        let row = line.split('\t').collect::<Vec<_>>();
        let r = row.as_slice();
        if r[7] != "REJECT" || r[3] == "BLOCKS" {
            continue;
        }
        done += 1;
        verify(&format!("ORIGIN.{}", r[0]), "BLOCK", || {
            let parent = &parents[&(r[4], r[5])];
            let parts = counts(r[2]);
            assert_eq!(parts.iter().sum::<u64>(), 6);
            let mut payments = if r[3] == "ONE" {
                vec![deposit(1, &parts)]
            } else {
                parts
                    .iter()
                    .enumerate()
                    .map(|(j, &x)| deposit(j as u64, &[x]))
                    .collect()
            };

            payments.push(z.clone());
            let attempted = if r[3] == "ONE" { 1 } else { n(r, 6) as usize };
            denied(
                &chain,
                parent,
                &payments,
                attempted,
                "mul_div_exact|arithmetic",
            );
        });
    }
    assert_eq!(done, 140);
    finish();
}

// Prior setup has its own reward recipient. The extra cash sweep is setup
// only. No execution charge or closing amount is inferred from it.
pub(crate) fn deployed(
    early: &Chain,
    base: &Snap,
    p: &Account,
    nonce: u32,
    source: &str,
    mut first: Vec<Tx>,
    target: u64,
) -> Snap {
    let b = contract(p, nonce);
    let (code, ..) =
        vm::fitshc::compiler::compile_with_names(source, &[], &mainnet::params::address_policy())
            .unwrap();
    let image = code.into_sto();
    first.push(tx(
        3,
        &[p],
        zhu(FEE),
        99,
        71,
        vec![crate::rent::deployment(nonce, &image)],
    ));
    let funded = decide(early, base, &first, "ACCEPT", "");
    let sweep = zbal(&funded, addr(p)) - target - FEE;
    let out = decide(
        early,
        &funded,
        &[tx(
            2,
            &[p],
            zhu(FEE),
            0,
            72,
            vec![pay(early.miner, zhu(sweep))],
        )],
        "ACCEPT",
        "",
    );
    crate::pricing::check_image(&out, b, &image);
    status(&out, b, &[]);
    assert_eq!(zbal(&out, addr(p)), target);
    assert_eq!(zbal(&out, b.to_addr()), 0);
    out
}

#[test]
fn signed_origin_net_deploy() {
    let [p, c, f, m] = ["round P", "round C", "round F", "round M"].map(account);
    let chain = Chain::new(addr(&m));
    let a = addr(&p);
    let b = contract(&p, 5);
    let release = main_src(&format!(
        "lib B = 1: {}\nvar q = B:quote()\nif q == 0 {{ return true }}\ntransfer_hac_to({},zhu_to_hac(q))\nreturn nil",
        b.to_readable(),
        fit_addr(addr(&c))
    ));
    let z = signed(
        3,
        &[&p],
        &[a, b.to_addr()],
        zhu(FEE),
        99,
        NOW - 1,
        vec![select(1, 1, vec![release, pay(addr(&f), zhu(1))])],
    );
    let deposit = |idx, parts: &[u64]| {
        tx(
            3,
            &[&p],
            zhu(FEE),
            99,
            idx,
            parts
                .iter()
                .map(|&q| payment(a, a, b.to_addr(), 1025, q))
                .collect(),
        )
    };

    let early = Chain::new(addr(&account("prior M")));
    let base = init(&early, 899998, &[(&p, 1000 * HAC)]);
    let mut x = meta(1025, a, 6);
    x.ticket = BytesW1::from(b"X".to_vec()).unwrap();
    x.name = BytesW1::from(b"TokenX".to_vec()).unwrap();
    for prog in ["LEG", "TX", "TOTAL"] {
        for round in ["Floor", "Ceil", "HalfUp", "HalfEven", "Exact"] {
            verify(&format!("ORIGIN.NET.{prog}.{round}"), "BLOCK", || {
                let create = tx(
                    2,
                    &[&p],
                    Amount::mei(1),
                    0,
                    70,
                    vec![issue(x.clone(), Amount::mei(8))],
                );
                let live = deployed(
                    &early,
                    &base,
                    &p,
                    5,
                    &rounding(prog, round, a),
                    vec![create],
                    100 * HAC,
                );
                assert_eq!(live.bind().height, 899999);
                for who in [&c, &f, &m] {
                    assert_eq!(zbal(&live, addr(who)), 0);
                }
                assert_eq!(amount(&live, a, 1025), 6);
                let paid = decide(&chain, &live, &[deposit(1, &[6]), z.clone()], "ACCEPT", "");
                status(&paid, b, &[("k", Value::U64(3))]);
                assert_eq!(amount(&paid, a, 1025), 0);
                assert_eq!(amount(&paid, b.to_addr(), 1025), 6);
                assert_eq!(zbal(&paid, addr(&c)), 3);
                assert_eq!(zbal(&paid, addr(&f)), 0);
            });
        }
    }
    finish();
}

#[test]
fn signed_origin_frc_deploy_and_open() {
    use crate::channels::{H, channel, key, opened};
    use field::AddrHac;
    use protocol::mainnet::channel::ChannelOpen;
    let early = Chain::new(addr(&account("prior M")));
    let [a, r, p, f, m] = [
        "fraction A",
        "fraction R",
        "fraction P",
        "fraction F",
        "fraction M",
    ]
    .map(account);

    let b = contract(&p, 1);
    let aa = addr(&a);
    let av = fit_addr(aa);

    for method in ["HOST", "SOFT", "CHECK", "FLOOR"] {
        for site in ["NOW", "FINAL"] {
            let logic = match method {
                "HOST" => format!("var q = balance_fungible({av}, u64_to_fold64(1))"),
                _ => {
                    let soft = if method == "SOFT" {
                        "if hac_is_exact_zhu(amt) == false { return true }"
                    } else {
                        ""
                    };
                    let cvt = if method == "FLOOR" {
                        "hac_to_zhu"
                    } else {
                        "hac_to_zhu_checked"
                    };
                    format!(
                        "var coins = balance_coin({av})\nassert buf_left(12,coins) == 0x000000000000000000000000\nvar amt = buf_left_drop(12,coins)\n{soft}\nvar q = {cvt}(amt) as u64"
                    )
                }
            };
            let read = format!("{logic}\nstatus_put(\"k\",q)\nreturn nil");
            let (mut immediate, mut deferred) = (read.as_str(), "return nil");
            if site == "FINAL" {
                immediate = "defer(nil)\nreturn nil";
                deferred = &read
            }
            let src = format!(
                "contract Quote {{
                abstract PayableHAC(sender:address,amtin:bytes){{
                    assert sender == {av}
                    assert amtin == 0xf80101
                    {immediate}
                }}
                abstract Deferred(){{ {deferred} }}
            }}"
            );

            for bill in ["COARSE", "FINE"] {
                verify(
                    &format!("ORIGIN.FRC.{method}.{site}.{bill}"),
                    "BLOCK",
                    || {
                        let base = init(&early, H - 2, &[(&p, 1000 * HAC), (&a, HAC)]);
                        let fee = HAC / 100;
                        let deployed =
                            deployed(&early, &base, &p, 1, &src, vec![], 100 * HAC + fee);
                        let x = if bill == "FINE" {
                            Amount::small(10, 247)
                        } else {
                            Amount::mei(1)
                        };
                        let o = Act::ChannelOpen(ChannelOpen {
                            channel_id: key(),
                            left_bill: AddrHac {
                                address: aa,
                                amount: x.clone(),
                            },
                            right_bill: AddrHac {
                                address: addr(&r),
                                amount: Amount::zero(),
                            },
                        });
                        let live = decide(
                            &early,
                            &deployed,
                            &[tx(2, &[&p, &a, &r], zhu(fee), 0, 73, vec![o])],
                            "ACCEPT",
                            "",
                        );
                        assert_eq!(live.bind().height, H);
                        let actual = channel(&live).unwrap();
                        assert_eq!(
                            actual.encode(),
                            opened(aa, addr(&r), x, Amount::zero(), H, 1).encode()
                        );
                        assert_eq!(
                            actual.left_bill.balance.hacash.encode(),
                            if bill == "FINE" {
                                [247, 1, 10]
                            } else {
                                [248, 1, 1]
                            }
                        );
                        assert_eq!(mint(&live).channel_deposit_238.uint(), 10_000_000_000);
                        assert_eq!(zbal(&live, addr(&p)), 100 * HAC);
                        for who in [&a, &r, &f, &m] {
                            assert_eq!(zbal(&live, addr(who)), 0);
                        }
                        status(&live, b, &[]);
                    },
                );
            }
        }
    }
    finish();
}
// The trade books require a prior Payable origin. Keep ordinary callbacks
// and their business predicates, add the setup arms, and bind all runs to
// the resulting signed publication. The setup accounts have no holdings left.
#[path = "trade_origin.rs"]
mod trade_origin;

// Confirmed initial records.
#[test]
fn signed_origin_gate() {
    let [a, b] = ["gate A", "gate B"].map(account);
    let (aa, bb) = (addr(&a), addr(&b));
    let historical = Chain::new(addr(&account("prior gate miner")));
    let issuer = account("prior gate sponsor");

    for b in 0..=2 {
        verify(&format!("ORIGIN.GAT.{b}"), "BLOCK", || {
            let par = init(&historical, 899999, &[(&issuer, 100 * HAC)]);
            let mut actions = vec![issue(meta(1025, aa, 100), Amount::mei(8))];
            let mut signers = vec![&issuer];
            if b != 0 {
                actions.push(payment(addr(&issuer), aa, bb, 1025, b));
                signers.push(&a);
            }
            let tip = decide(
                &historical,
                &par,
                &[tx(2, &signers, Amount::mei(1), 0, 79, actions)],
                "ACCEPT",
                "",
            );
            assert_eq!(amount(&tip, aa, 1025), 100 - b);
            assert_eq!(amount(&tip, bb, 1025), b);
        });
    }

    finish();
}

#[test]
fn signed_origin_auxiliary_programs() {
    let early = Chain::new(addr(&account("prior M")));
    for (label, identity, h, index, src, target) in [
        (
            "ASSET-017",
            "issuer A",
            900000,
            1,
            "contract NoReceiver { function external version() -> u8 { return 1 } }".to_string(),
            100 * HAC,
        ),
        (
            "INS-031",
            "insc F",
            1_000_000,
            31,
            format!(
                "contract Depth {{ function external write() -> u8 {{ {} return 0 }} }}",
                crate::inscriptions::host_edit(1)
            ),
            1000 * HAC,
        ),
    ] {
        verify(&format!("ORIGIN.{label}"), "BLOCK", || {
            let owner = account(identity);
            let base = init(&early, h - 2, &[(&owner, target + 1000 * HAC)]);
            deployed(&early, &base, &owner, index, &src, vec![], target);
        });
    }
    finish();
}

// Register via independent sponsorship. The marker, prior rewards and
// treasury are deliberately outside the subsequent business experiment.
fn issued(
    early: &Chain,
    height: u64,
    items: &[(u64, Address, u64)],
    more: &[(&Account, u64)],
) -> Snap {
    let payer = account("serial sponsor");
    let base = fund(&init(early, height, more), addr(&payer), 500 * HAC);
    let txs = items
        .iter()
        .enumerate()
        .map(|(j, &(serial, who, q))| {
            let mut m = meta(serial, who, q);
            if matches!(serial, 1025 | 1026) {
                let symbol = if serial == 1025 { "X" } else { "Y" };
                m.ticket = BytesW1::from(symbol.as_bytes().to_vec()).unwrap();
                m.name = BytesW1::from(format!("Token{symbol}").into_bytes()).unwrap();
            }
            tx(
                2,
                &[&payer],
                Amount::mei(1),
                0,
                10 + j as u64,
                vec![issue(m, Amount::mei(8))],
            )
        })
        .collect::<Vec<_>>();
    let out = decide(early, &base, &txs, "ACCEPT", "");
    assert_eq!(mint(&out).created_asset.uint(), items.len() as u64);
    for &(s, who, q) in items {
        assert_eq!(amount(&out, who, s), q);
    }
    out
}

#[test]
fn signed_origin_registry() {
    use crate::channels::{H, channel, key, opened};
    use field::AddrHac;
    use protocol::mainnet::channel::ChannelOpen;
    let early = Chain::new(addr(&account("prior M")));
    for (topic, identity, supply) in [("RBT", "RBT A", 100), ("RDM", "RDM I", 5)] {
        verify(&format!("ORIGIN.{topic}"), "BLOCK", || {
            issued(
                &early,
                899799,
                &[(1025, addr(&account(identity)), supply)],
                &[],
            );
        });
    }
    let [a, b, p] = ["MIX A", "MIX B", "MIX prior"].map(account);
    let (aa, bb) = (addr(&a), addr(&b));
    let max = (1u64 << 61) - 1;
    // Unique original tables by issuer, serial, supply, width, occupancy and K age.
    for i in [1, 9, 11, 15, 16, 17, 18, 19, 22, 23, 29, 36, 42, 53, 54] {
        verify(&format!("ORIGIN.MIX.{i:03}"), "BLOCK", || {
            let mut items = match i {
                1 => vec![(1025, aa, 4), (1026, bb, 3)],
                9 | 11 => vec![(1025, aa, 3), (1026, if i == 11 { aa } else { bb }, 2)],
                15..=19 => vec![
                    (
                        1025,
                        aa,
                        match i {
                            16 => max - 1,
                            17 => max,
                            19 => 2,
                            _ => 1,
                        },
                    ),
                    (1026, bb, 1),
                ],
                22 | 23 => vec![(1026, bb, 1)],
                29 => vec![(1026, aa, 3), (1025, bb, 4)],
                36 => vec![(1025, aa, 6), (1026, bb, 4)],
                42 | 53 | 54 => vec![(1025, bb, 1)],
                _ => unreachable!(),
            };
            if matches!(i, 18 | 19 | 23) {
                items.extend((1027..=1045).map(|s| (s, if i == 23 { bb } else { aa }, 1)));
            }
            if i <= 42 {
                issued(&early, H - 1, &items, &[]);
                return;
            }
            let h = H - if i == 54 { 9999 } else { 10000 };
            let tip = issued(
                &early,
                h - 1,
                &items,
                &[(&a, 2 * HAC), (&b, HAC), (&p, HAC)],
            );
            let left = zhu(2 * HAC);
            let right = zhu(HAC);
            let o = Act::ChannelOpen(ChannelOpen {
                channel_id: key(),
                left_bill: AddrHac {
                    address: aa,
                    amount: left.clone(),
                },
                right_bill: AddrHac {
                    address: bb,
                    amount: right.clone(),
                },
            });
            let op = tx(2, &[&p, &a, &b], zhu(HAC / 100), 0, 75, vec![o]);
            let round = decide(&early, &tip, &[op], "ACCEPT", "");
            assert_eq!(
                channel(&round).unwrap().encode(),
                opened(aa, bb, left, right, h, 1).encode()
            );
            assert_eq!(zbal(&round, aa) + zbal(&round, bb), 0);
            assert_eq!(amount(&round, bb, 1025), 1);
        });
    }
    finish();
}
