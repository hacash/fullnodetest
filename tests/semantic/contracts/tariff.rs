fn rdr_images(f: &Fixture) -> [ContractSto; 2] {
    let bridge = |target| bc![CALLTHIS, 0, 0, 0, target, RET];
    let lib = image(
        &[],
        &[],
        vec![],
        vec![
            u(5, false, bridge(7)),
            u(6, false, bridge(8)),
            u(7, false, bc![P3, RET]),
            u(8, false, bc![P3, RET]),
        ],
    );
    let send = |selector, refresh, bridge| {
        let mut b = bc![
            P2, SGET, P0, LE, AST, P2, P1, SGET, P1, CALL, 5, 0, 0, 0, 0, bridge, POP
        ];
        if refresh {
            b.extend(bc![POP, P1, SGET]);
        }
        b.extend(bc![
            DUP, P0, LE, BRS, 4, SPUT, P2, SGET, RET, POP, POP, P0, RET
        ]);
        assert_eq!(b.len(), if refresh { 33 } else { 30 });
        u(selector, true, b)
    };
    let tariff = |selector, levels: [u64; 3]| {
        let mut b = bc![P1];
        for (level, skip) in levels.into_iter().zip([92, 48, 4]) {
            threshold(&mut b, f.p, level, skip);
        }
        for op in [P3, P2, P1, P0] {
            b.extend(bc![op, SPUT, P0, RET]);
        }
        assert_eq!(b.len(), 137);
        u(selector, false, b)
    };
    let a = image(
        &[],
        &[f.c(1)],
        vec![hook(0, bc![P1, P1, SPUT, P2, P0, SPUT, END])],
        vec![
            send(1, true, 5),
            send(2, false, 5),
            send(3, true, 6),
            send(4, false, 6),
            tariff(7, [10_000, 250_000, 3_500_000]),
            tariff(8, [100_000, 4_000_000, 56_000_000]),
            u(9, true, peek()),
        ],
    );
    assert_eq!((lib.size(), a.size()), (93, 560));
    [lib, a]
}
fn rdr_order(profile: &str) -> [&'static str; 2] {
    match profile {
        "CACHED" => ["aKF", "bRE"],
        "DIRECT" => ["aRE", "bRE"],
        "FLEX" => ["aRE", "bRF"],
        "HIDDEN" => ["aKE", "bRE"],
        "OPEN" => ["aRF", "bRE"],
        "REVERSE" => ["bRE", "aRE"],
        "RIGID" => ["aRE", "bKE"],
        "STALE" => ["aRE", "bKF"],
        "STOP1" => ["aRX", "bRE"],
        "STOP2" => ["aRE", "bRX"],
        "SWAP" => ["bRE", "aRX"],
        _ => panic!("unknown tariff"),
    }
}
fn rdr_main(order: &str) -> Action {
    let selector = match &order[..2] {
        "aR" => 1,
        "aK" => 2,
        "bR" => 3,
        "bK" => 4,
        _ => unreachable!(),
    };
    let mut body = bc![P1, CALLEXT, 1, 0, 0, 0, selector];
    body.extend(match &order[2..] {
        "E" => bc![P2, NEQ, RET],
        "F" => bc![P0, LE, RET],
        "X" => bc![DUP, P2, GT, BRS, 3, P2, NEQ, RET, POP, P1, RET],
        _ => unreachable!(),
    });
    main_raw(body)
}
fn rdr(
    f: &Fixture,
    parent: &Snap,
    images: &[ContractSto; 2],
    r: &Row,
    y: u64,
    m: u8,
    primary: Option<&Row>,
) {
    assert!((num(r[2])..=num(r[3])).contains(&y));
    let order = rdr_order(r[1]);
    let p = y + 500 * budget(m);
    let tx = f.tx(
        1,
        m,
        f.c(2),
        vec![s11(order.iter().map(|child| rdr_main(child)).collect())],
    );
    assert_eq!(
        tx.bytes().len(),
        if order.iter().any(|a| a.ends_with('X')) {
            204
        } else {
            196
        }
    );
    let plan = Prediction::new(costs(r, 6), r[5]);
    assert_eq!(plan.gas(), num::<u64>(r[19]));
    let out = run(f, &fund(parent, f.p, p), &[tx], "", &[plan], true);
    let frames = &out.reports[0].frames;
    let votes: Vec<_> = r[16].split('/').collect();
    assert_eq!(frames.len(), votes.len() * 4);
    for (attempt, expected) in votes.iter().enumerate() {
        let group = &frames[attempt * 4..attempt * 4 + 4];
        let q = if order[attempt].starts_with('a') {
            [10_000, 250_000, 3_500_000]
        } else {
            [100_000, 4_000_000, 56_000_000]
        }
        .into_iter()
        .filter(|t| y >= *t)
        .count() as u8;
        let dispatch = if order[attempt].contains('K') { 1 } else { q };
        let vote = match *expected {
            "T" => Value::Bool(true),
            "F" => Value::Bool(false),
            "U1" => Value::U8(1),
            _ => unreachable!(),
        };
        assert_eq!(group[0].returned, Some(vote));
        assert_eq!(group[1].returned, Some(Value::U8(dispatch)));
        assert_eq!(group[2].returned, Some(Value::U8(0)));
        assert_eq!(group[3].returned, Some(Value::U8(0)));
        let reads = &group[1].sites;
        assert_eq!(
            reads[0].resumed.as_ref().unwrap().last(),
            Some(&Value::U8(0))
        );
        assert_eq!(
            reads[1].resumed.as_ref().unwrap().last(),
            Some(&Value::U8(1))
        );
        let tariff = &group[3].sites;
        assert_eq!(tariff.len(), usize::from(q.min(2)) + 2);
        for read in &tariff[..tariff.len() - 1] {
            assert_eq!(read.resumed.as_ref().unwrap().last(), Some(&Value::U64(y)));
        }
        assert_eq!(tariff.last().unwrap().operands.last(), Some(&Value::U8(q)));
    }
    let q = number_after(r[14], ".Q") as u8;
    let d = number_after(r[14], ".D") as u8;
    check_record(&out.snap, f.c(1), &images[0], &[], 0);
    check_record(&out.snap, f.c(2), &images[1], &slots(&[q, d]), 0);
    assert_eq!(r[12] == "MET", d == 2);
    if let Some(row) = primary {
        assert_eq!(row[7], format!("S11[{},{}]", order[0], order[1]));
        assert_eq!(number_after(row[6], "P="), p);
        check_primary(f, row, &out);
        f.probe(&out.snap, f.c(2), 9, 10 * q + d, [213, 41, 16, 0]);
    }
}
