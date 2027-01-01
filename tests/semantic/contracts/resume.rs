use super::*;

include!("tariff.rs");

#[test]
fn tariff_reentry_and_retry() {
    let f = Fixture::new();
    let images = rdr_images(&f);
    let parent = f.setup(&images, &[]);
    let table = rows(include_str!("../../../semantics/hvm/resume-reads.tsv"));
    let primary = cases("RDR");
    assert_eq!((table.len(), primary.len()), (69, 78));
    for row in &primary {
        verify(row[0], "BLOCK", || {
            let interval = table.iter().find(|r| row[15].starts_with(r[0])).unwrap();
            assert!(row[6].starts_with(interval[1]));
            rdr(
                &f,
                &parent,
                &images,
                interval,
                number_after(row[15], "y="),
                57,
                Some(row),
            );
        });
    }
    finish();
    for r in &table {
        verify(r[0], "BLOCK", || {
            for m in [57, 58, 99] {
                for y in [num(r[2]), num(r[3])] {
                    rdr(&f, &parent, &images, r, y, m, None);
                }
            }
        });
    }
    finish();
}

fn double_images(f: &Fixture, profile: &str) -> [ContractSto; 2] {
    let repeated = matches!(profile, "LEDGER" | "FULL" | "SUM");
    let lib = image(
        &[],
        &[],
        vec![],
        vec![
            u(3, false, bc![P1, RET]),
            u(
                5,
                false,
                bc![
                    if profile == "LOCAL" {
                        CALLSELF
                    } else {
                        CALLTHIS
                    },
                    0,
                    0,
                    0,
                    3,
                    RET
                ],
            ),
        ],
    );
    let mut add = bc![
        P1,
        LE,
        BRS,
        if repeated { 21 } else { 18 },
        P1,
        P1,
        SGET,
        P1,
        CALL,
        5,
        0,
        0,
        0,
        0,
        5,
        POP
    ];
    if repeated {
        add.extend(bc![POP, P1, SGET]);
    }
    add.extend(bc![
        P1, ADD, SPUT, P1, SGET, RET, P1, P1, SGET, P1, ADD, SPUT, P1, SGET, RET
    ]);
    let mut seal = match profile {
        "LEDGER" | "HOLD" | "REBASE" => bc![P1, SGET],
        "RECOVER" | "LOCAL" | "SUM" => bc![P2, SGET, P3, SGET, ADD],
        "OWNED" | "FULL" => bc![P2, SGET, P2, MUL, P3, SGET, ADD],
        _ => unreachable!(),
    };
    seal.extend(bc![P1, P3, SPUT, P2, P0, SPUT, P3, P0, SPUT, RET]);
    let a = image(
        &[],
        &[f.c(1)],
        vec![counters()],
        vec![
            u(1, true, bc![DUP, P2, SWAP, SPUT, CALLTHIS, 0, 0, 0, 3, RET]),
            u(2, true, bc![DUP, P3, SWAP, SPUT, CALLTHIS, 0, 0, 0, 3, RET]),
            u(3, false, add),
            u(4, true, seal),
        ],
    );
    assert_eq!(lib.size(), 59);
    assert!((178..=186).contains(&a.size()));
    [lib, a]
}
fn book(f: &Fixture, profile: &str, step: u8, m: u8) -> Tx {
    let named = matches!(profile, "OWNED" | "FULL");
    let mut b = Vec::new();
    let act = if step < 3 {
        threshold(
            &mut b,
            f.p,
            if step == 1 { 2_000_000 } else { 1_500_000 },
            10,
        );
        b.extend(bc![P2, CALLEXT, 1, 0, 0, 0, step, P3, GT, RET, PTRUE, RET]);
        s11(vec![
            main_raw(b),
            main_raw(bc![P1, CALLEXT, 1, 0, 0, 0, step, P3, GT, RET]),
        ])
    } else {
        threshold(&mut b, f.p, 750_000, if named { 11 } else { 10 });
        b.extend(bc![P0, CALLEXT, 1, 0, 0, 0, 4]);
        b.extend(if named {
            bc![PU8, 5]
        } else if profile == "REBASE" {
            bc![P2]
        } else {
            bc![P3]
        });
        b.extend(bc![NEQ, RET, PTRUE, RET]);
        main_raw(b)
    };
    f.tx(step as u64, m, f.c(2), vec![act])
}
fn double_trace(r: &Row, report: &meter::Report) {
    let frames = &report.frames;
    let votes: Vec<_> = frames
        .iter()
        .filter_map(|frame| match frame.returned {
            Some(Value::Bool(v)) => Some(v),
            _ => None,
        })
        .collect();
    let expected = match r[27] {
        "01" => vec![false],
        "02" => vec![true, false],
        "-" => vec![r[6] == "REJECT"],
        _ => unreachable!(),
    };
    assert_eq!(votes, expected);
    if r[2] == "3" {
        if r[25] == "-" {
            assert_eq!(frames.len(), 1);
        } else {
            assert_eq!(frames[1].returned, Some(Value::U8(num(r[25]))));
            for (site, n) in frames[1].sites.iter().rev().take(3).zip([0, 0, 3]) {
                assert_eq!(site.operands.last(), Some(&Value::U8(n)));
            }
        }
    } else {
        let quantities: Vec<_> = frames
            .iter()
            .filter(|v| v.code[0] == DUP as u8)
            .map(|frame| frame.initial.last().unwrap().clone())
            .collect();
        let expected = match (r[26], r[27]) {
            ("A", "02") => vec![Value::U8(1)],
            ("AL", "01") => vec![Value::U8(2)],
            ("AL", "02") => vec![Value::U8(2), Value::U8(1)],
            _ => unreachable!(),
        };
        assert_eq!(quantities, expected);
        if r[26] == "AL" {
            let inner = frames.iter().find(|frame| frame.code.len() == 6).unwrap();
            assert_eq!(
                inner.code[0],
                if r[19] == "SELF" { CALLSELF } else { CALLTHIS } as u8
            );
        }
        assert_eq!(
            frames
                .iter()
                .rfind(|v| v.code[0] == DUP as u8)
                .unwrap()
                .returned,
            Some(Value::U8(num(r[25])))
        );
    }
}

#[test]
fn double_reservations() {
    let f = Fixture::new();
    let table = rows(include_str!("../../../semantics/hvm/double-reuse.tsv"));
    let primary = cases("DBL");
    assert_eq!((table.len(), primary.len()), (106, 82));
    for profile in [
        "LEDGER", "HOLD", "REBASE", "RECOVER", "OWNED", "LOCAL", "FULL", "SUM",
    ] {
        let images = double_images(&f, profile);
        let parent = f.setup(&images, &[]);
        check_record(&parent, f.c(2), &images[1], &slots(&[0; 3]), 0);
        for row in primary
            .iter()
            .filter(|r| r[5].split('|').next() == Some(profile))
        {
            verify(row[0], "BLOCK", || {
                let meters: [u8; 3] = row[6]
                    .split_once("m=")
                    .unwrap()
                    .1
                    .split(',')
                    .next()
                    .unwrap()
                    .split('-')
                    .map(num)
                    .collect::<Vec<_>>()
                    .try_into()
                    .unwrap();
                let (pred, path) = live_plan(&table, row, meters);
                let txs: Vec<_> = meters
                    .into_iter()
                    .enumerate()
                    .map(|(i, m)| book(&f, profile, i as u8 + 1, m))
                    .collect();
                let start = fund(&parent, f.p, number_after(row[6], "P="));
                let out = run(
                    &f,
                    &start,
                    &txs,
                    row[5].rsplit('|').next().unwrap(),
                    &pred,
                    true,
                );
                for (r, trace) in path.iter().zip(&out.reports) {
                    double_trace(r, trace);
                }
                check_primary(&f, row, &out);
                assert_eq!(number_after(row[12], "Published U="), out.gas);
                let reserve: u64 = meters[..out.kept].iter().map(|&m| budget(m)).sum();
                assert_eq!(number_after(row[12], "refund "), 500 * (reserve - out.gas));
                let kept = if out.kept == 0 {
                    "K0.A0.B0"
                } else {
                    path[out.kept - 1][16]
                };
                assert!(row[10].contains(kept));
                assert_eq!(
                    row[10].contains(" MET"),
                    out.kept == 3 && path[2][23] == "21"
                );
                check_record(&out.snap, f.c(1), &images[0], &[], 0);
                check_record(
                    &out.snap,
                    f.c(2),
                    &images[1],
                    &slots(&digits(kept, "KAB")),
                    0,
                );
            });
        }
    }
    finish();
    // Local cases vary the opening balance independently of prior bookings.
    for profile in [
        "LEDGER", "HOLD", "REBASE", "RECOVER", "OWNED", "LOCAL", "FULL", "SUM",
    ] {
        let images = double_images(&f, profile);
        let parent = f.setup(&images, &[]);
        for r in table.iter().filter(|r| r[1] == profile) {
            verify(r[0], "MODEL", || {
                note(format!(
                    "Conditional one-step status {} at y={} and {}",
                    r[3], r[4], r[5]
                ));
                let before = if r[3] == "ROOT" {
                    "K0.A0.B0"
                } else {
                    table
                        .iter()
                        .find(|prev| prev[1] == profile && prev[14] == r[3] && prev[6] == "ACCEPT")
                        .unwrap()[16]
                };
                let opening = seed_status(&parent, f.c(2), &slots(&digits(before, "KAB")));
                for y in [num::<u64>(r[4]), num(r[5])] {
                    let start = fund(&opening, f.p, y + 500 * budget(57));
                    let tx = book(&f, profile, num(r[2]), 57);
                    let out = run(
                        &f,
                        &start,
                        &[tx],
                        "",
                        &[Prediction::new(costs(r, 8), r[7])],
                        true,
                    );
                    double_trace(r, &out.reports[0]);
                    check_record(
                        &out.snap,
                        f.c(2),
                        &images[1],
                        &slots(&digits(r[16], "KAB")),
                        0,
                    );
                }
            });
        }
    }
    finish();
}

fn double_funding(all: bool) {
    let f = Fixture::new();
    let table = rows(include_str!("../../../semantics/hvm/double-reuse.tsv"));
    for profile in [
        "LEDGER", "HOLD", "REBASE", "RECOVER", "OWNED", "LOCAL", "FULL", "SUM",
    ] {
        if !all && profile != "LEDGER" {
            continue;
        }
        let images = double_images(&f, profile);
        let start = f.setup(&images, &[]);
        crate::shared::run(
            "DBL",
            profile,
            &f.chain,
            &start,
            &f.payer,
            &table,
            |i, m| book(&f, profile, i as u8, m),
            |s, kept| {
                let data = kept.map_or("K0.A0.B0", |r| r[16]);
                check_record(s, f.c(2), &images[1], &slots(&digits(data, "KAB")), 0)
            },
            |r, _, report| double_trace(r, report),
            all,
        )
    }
}
#[test]
fn sample_shared_double() {
    double_funding(false)
}
#[test]
#[cfg_attr(
    debug_assertions,
    ignore = "All shared DBL vertices, credits and cuts run in release"
)]
fn full_shared_double() {
    double_funding(true)
}

#[test]
fn signed_origin_bookings() {
    let f = Fixture::new();
    let record = |p: &Snap, row: &Row| {
        let funded = fund(p, f.p, number_after(row[6], "P="));
        let root = publication::digest(&publication::materialize(&funded));
        note(format!("ROOT {} {root}", row[0]));
    };
    verify("ORIGIN.RDR", "BLOCK", || {
        let parent = f.setup(&rdr_images(&f), &[]);
        for row in cases("RDR") {
            record(&parent, &row);
        }
    });
    let primary = cases("DBL");
    for profile in [
        "LEDGER", "HOLD", "REBASE", "RECOVER", "OWNED", "LOCAL", "FULL", "SUM",
    ] {
        verify(&format!("ORIGIN.DBL.{profile}"), "BLOCK", || {
            let parent = f.setup(&double_images(&f, profile), &[]);
            for row in primary.iter().filter(|r| r[5].split('|').next() == Some(profile)) {
                record(&parent, row);
            }
        });
    }
    finish();
}
