use super::*;

include!("merchant.rs");

fn edit_order(f: &Fixture, m: &Merchant, table: &[Row], row: &Row) {
    let fields: Vec<_> = row[5].split('|').collect();
    let (profile, order, cuts) = (fields[0], fields[1], fields[2]);
    let path: Vec<_> = table
        .iter()
        .filter(|r| r[1] == profile && r[2] == order && r[3] == cuts)
        .collect();
    let last = path.last().unwrap();
    assert!(row[15].starts_with(last[0]));
    let plan = path
        .iter()
        .map(|r| Prediction::new(costs(r, 11), r[10]).priced(if r[6] == "B" { 26 } else { 0 }))
        .collect::<Vec<_>>();
    let txs = order
        .bytes()
        .map(|letter| m.tx[usize::from(letter - b'A')].clone())
        .collect::<Vec<_>>();
    let start = fund(&m.parent, f.p, 10_000_000_000);
    let out = run(f, &start, &txs, cuts, &plan, true);
    check_primary(f, row, &out);
    assert_eq!(out.gas, number_after(row[12], "Keep "));
    for (trace, part) in out.reports.iter().zip(&path) {
        match part[6] {
            "A" => assert_eq!(trace.frames[0].returned, Some(Value::U8(0))),
            "B" => {
                assert_eq!(trace.frames[1].returned, Some(Value::U8(2)));
                assert_eq!(
                    trace.frames[0].returned,
                    Some(Value::Bool(part[9] == "REJECT"))
                );
            }
            "C" => {
                let write = trace.frames[1]
                    .sites
                    .iter()
                    .find(|s| trace.frames[1].code[s.pc] == SPUT as u8)
                    .unwrap();
                assert_eq!(
                    write.operands.last(),
                    Some(&Value::U8(number_after(part[19], "D=") as u8))
                );
                assert_eq!(
                    trace.frames[0].returned,
                    Some(Value::Bool(part[9] == "REJECT"))
                );
            }
            _ => unreachable!(),
        }
    }
    let token = if out.kept == 0 {
        path[0][7]
    } else {
        path[out.kept - 1][8]
    };
    assert!(row[10].contains(token));
    let status = token.split_once('.').unwrap().1;
    m.check(f, &out, status);
    let changed = status.starts_with("X1");
    let (q, load) = if !changed {
        (2, 68)
    } else if profile == "ADD" {
        (2, 69)
    } else {
        (1, 35)
    };
    f.probe(&out.snap, f.c(2), 4, q, [95, load, 0, 0]);
    let kept = &order[..out.kept];
    let promised = if !kept.contains('A') {
        0
    } else if kept.starts_with('B') && profile != "ADD" {
        1
    } else {
        2
    };
    let shipped = number_after(status, ".D");
    assert_eq!(number_after(status, ".O"), promised);
    assert_eq!(number_after(status, ".S"), shipped);
    assert_eq!(
        row[10].contains(" MET"),
        changed && promised > 0 && promised == shipped
    );
}

#[test]
fn edit_sequence() {
    let f = Fixture::new();
    let table = rows(include_str!("../../../semantics/hvm/edit-sequence.tsv"));
    let primary = cases("EDT");
    assert_eq!((primary.len(), table.len()), (72, 308));
    for profile in ["LIVE", "SELF", "EXACT", "GUARD", "KEEP", "ADD"] {
        let m = Merchant::setup(&f, profile, false);
        for row in primary
            .iter()
            .filter(|r| r[5].split('|').next() == Some(profile))
        {
            verify(row[0], "BLOCK", || edit_order(&f, &m, &table, row));
        }
    }
    finish();
    // Include the other placement and ordering variants from the local matrix.
    for profile in ["LIVE", "SELF", "EXACT", "GUARD", "KEEP", "ADD"] {
        let m = Merchant::setup(&f, profile, false);
        for first in table.iter().filter(|r| r[1] == profile && r[4] == "1") {
            let path: Vec<_> = table.iter().filter(|r| r[1..4] == first[1..4]).collect();
            for step in &path {
                verify(step[0], "BLOCK", || {
                    note(format!(
                        "Sequence {} {} {} focus step {}",
                        first[1], first[2], first[3], step[4]
                    ));
                    let pred = path
                        .iter()
                        .map(|r| {
                            Prediction::new(costs(r, 11), r[10]).priced(if r[6] == "B" {
                                26
                            } else {
                                0
                            })
                        })
                        .collect::<Vec<_>>();
                    let txs = first[2]
                        .bytes()
                        .map(|letter| m.tx[usize::from(letter - b'A')].clone())
                        .collect::<Vec<_>>();
                    let out = run(
                        &f,
                        &fund(&m.parent, f.p, 10_000_000_000),
                        &txs,
                        first[3],
                        &pred,
                        true,
                    );
                    let token = if out.kept == 0 {
                        first[7]
                    } else {
                        path[out.kept - 1][8]
                    };
                    m.check(&f, &out, token.split_once('.').unwrap().1);
                    let trace = &out.reports[num::<usize>(step[4]) - 1];
                    assert_eq!(trace.error.is_some(), step[9] == "REJECT");
                    assert_eq!(trace.cost, costs(step, 11));
                });
            }
        }
    }
    finish();
}

fn handoff_trace(r: &Row, report: &meter::Report, y: u64) {
    let reads = sites(report, ACTVIEW);
    let balance = if r[2] == "2" {
        y.saturating_sub(550_000_000)
    } else {
        y
    };
    assert_eq!(
        reads.len(),
        r[15].matches("y<").count() + r[15].matches("y-550000000<").count()
            - usize::from(r[2] == "2")
    );
    for read in reads {
        assert_eq!(
            read.resumed.as_ref().unwrap().last(),
            Some(&Value::U64(balance))
        );
    }
    let expected: Vec<_> = r[15]
        .split('>')
        .filter_map(|piece| {
            let item = piece.strip_prefix("put")?;
            let key = match &item[..1] {
                "Q" => 1,
                "D" => 2,
                "G" => 3,
                _ => unreachable!(),
            };
            Some((key, Value::U8(num(&item[1..2]))))
        })
        .collect();
    assert_eq!(writes(report), expected, "{}", r[0]);
    if r[2] == "3" {
        let dispatches = report
            .frames
            .iter()
            .filter(|v| v.code.starts_with(&bc![P2, SGET, P0, LE, AST]))
            .collect::<Vec<_>>();
        assert_eq!(dispatches.len(), expected.len());
        for (dispatch, attempt) in dispatches.iter().zip(r[15].split('/')) {
            assert_eq!(
                dispatch.sites[0].resumed.as_ref().unwrap().last(),
                Some(&Value::U8(0))
            );
            assert_eq!(
                dispatch.returned,
                Some(Value::Bool(attempt.contains(">true>")))
            );
        }
    }
}

#[test]
fn inherited_handoff() {
    let f = Fixture::new();
    let table = rows(include_str!("../../../semantics/hvm/owner-reuse.tsv"));
    let primary = cases("HND");
    assert_eq!((table.len(), primary.len()), (363, 80));
    let profiles = [
        "LIVE", "SELF", "STRICT", "GUARD", "ADD", "HOLD", "REBASE", "RETRY", "RESTORE",
    ];
    for profile in profiles {
        let m = Merchant::setup(&f, profile, true);
        for row in primary
            .iter()
            .filter(|r| r[5].split('|').next() == Some(profile))
        {
            verify(row[0], "BLOCK", || {
                let (plan, path) = live_plan(&table, row, [57; 3]);
                let x = number_after(row[6], "P=");
                let parent = fund(&m.parent, f.p, x);
                let cuts = row[5].split('|').nth(1).unwrap();
                let out = run(&f, &parent, &m.tx, cuts, &plan, true);
                check_primary(&f, row, &out);
                let mut cash = x;
                for ((r, pred), trace) in path.iter().zip(&plan).zip(&out.reports) {
                    handoff_trace(r, trace, cash - budget(57) * 500);
                    if pred.success() {
                        cash -= 500 * pred.gas() + 10_000 + pred.price_bytes * 5_000_000;
                    }
                }
                let kept = if out.kept == 0 {
                    "X0.Q0.D0.G0"
                } else {
                    path[out.kept - 1][16]
                };
                m.check(&f, &out, kept);
                assert!(row[10].contains(kept));
                assert_eq!(number_after(row[12], "keep "), out.gas);
                assert_eq!(
                    number_after(row[12], "refund "),
                    (budget(57) * out.kept as u64 - out.gas) * 500
                );
                let promised = 1
                    + u64::from(x >= 3_263_500 + 600_000_000)
                    + u64::from(x >= 3_263_500 + 1_200_000_000);
                let delivery = number_after(kept, ".D");
                assert_eq!(
                    row[10].contains(" MET"),
                    out.kept == 3 && delivery == promised
                );
                let readback = (10 * number_after(kept, ".Q") + delivery) as u8;
                f.probe(
                    &out.snap,
                    f.c(2),
                    9,
                    readback,
                    [213, if out.kept > 1 { 36 } else { 34 }, 16, 0],
                );
            });
        }
    }
    finish();
    for profile in profiles {
        let m = Merchant::setup(&f, profile, true);
        for r in table.iter().filter(|r| r[1] == profile) {
            verify(r[0], "MODEL", || {
                note(format!(
                    "Conditional one-step status {} at y={} and {}",
                    r[3], r[4], r[5]
                ));
                let before = if r[3] == "ROOT" {
                    "X0.Q0.D0.G0"
                } else {
                    table
                        .iter()
                        .find(|prev| prev[1] == profile && prev[14] == r[3] && prev[6] == "ACCEPT")
                        .unwrap()[16]
                };
                let mut parent = seed_status(&m.parent, f.c(2), &slots(&digits(before, "QDG")));
                if before.starts_with("X1") {
                    parent = seed_image(&parent, f.c(2), &m.x[1]);
                }
                let i = num::<usize>(r[2]) - 1;
                let pred = Prediction::new(costs(r, 8), r[7]).priced(if i == 1 { 110 } else { 0 });
                for y in [num::<u64>(r[4]), num(r[5])] {
                    let start = fund(&parent, f.p, y + 500 * budget(57));
                    let out = run(&f, &start, &m.tx[i..=i], "", &[pred], true);
                    handoff_trace(r, &out.reports[0], y);
                    m.check(&f, &out, r[16]);
                }
            });
        }
    }
    finish();
}

fn handoff_funding(all: bool) {
    use base::types::TxProtocol;
    let f = Fixture::new();
    let table = rows(include_str!("../../../semantics/hvm/owner-reuse.tsv"));
    for profile in [
        "LIVE", "SELF", "STRICT", "GUARD", "ADD", "HOLD", "REBASE", "RETRY", "RESTORE",
    ] {
        if !all && profile != "LIVE" {
            continue;
        }
        let merchant = Merchant::setup(&f, profile, true);
        crate::shared::run(
            "HND",
            profile,
            &f.chain,
            &merchant.parent,
            &f.payer,
            &table,
            |i, m| {
                f.tx(
                    i as u64,
                    m,
                    f.c(2),
                    merchant.tx[i - 1].tx().actions().to_vec(),
                )
            },
            |s, kept| {
                let data = kept.map_or("X0.Q0.D0.G0", |r| r[16]);
                check_record(s, f.c(1), &merchant.u, &[], 0);
                check_record(
                    s,
                    f.c(2),
                    &merchant.x[usize::from(data.starts_with("X1."))],
                    &slots(&digits(data, "QDG")),
                    0,
                )
            },
            |r, y, report| handoff_trace(r, report, y),
            all,
        )
    }
}
#[test]
fn sample_shared_handoff() {
    handoff_funding(false)
}
#[test]
#[cfg_attr(
    debug_assertions,
    ignore = "All shared HND vertices, credits and cuts run in release"
)]
fn full_shared_handoff() {
    handoff_funding(true)
}

#[test]
fn signed_origin_merchants() {
    let f = Fixture::new();
    for topic in ["HND", "EDT"] {
        let primary = cases(topic);
        let profiles = primary.iter().map(|r| r[5].split('|').next().unwrap())
            .collect::<std::collections::BTreeSet<_>>();
        for profile in profiles {
            verify(&format!("ORIGIN.{topic}.{profile}"), "BLOCK", || {
                let model = Merchant::setup(&f, profile, topic == "HND");
                for row in primary.iter().filter(|r| r[5].split('|').next() == Some(profile)) {
                    let x = if topic == "HND" { number_after(row[6], "P=") } else { 10_000_000_000 };
                    let p = fund(&model.parent, f.p, x);
                    let root = publication::digest(&publication::materialize(&p));
                    note(format!("ROOT {} {root}", row[0]));
                }
            });
        }
    }
    finish();
}
