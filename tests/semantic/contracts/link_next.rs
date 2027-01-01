// Exercise the next column on the surviving head. Each alternative starts
// there independently. Expected answers here constrain the planner as well
// as the node, including the original unsigned scalar width after a splice.
fn next_link(f: &Fixture, w: &World, parent: &Snap) {
    let mut probes = 0;
    let mut ask = |op: &str, stop: &'static str, returns: &[Value]| {
        let mut next = w.clone();
        let mut plan = Plan::new();
        let actions = if op.starts_with("U(") {
            vec![plan.revise(&mut next, op)]
        } else if op == "T" {
            plan.remit(&mut next, f)
        } else if op == "D(A) with Q" {
            plan.stop = "error:must be update-locked";
            vec![install(5, &setup_image(1, &w.addr, A), vec![])]
        } else {
            vec![plan.main(&mut next, op)]
        };
        assert_eq!(plan.stop, stop, "continuation {op}");
        assert_eq!(plan.ret, returns, "continuation {op}");
        match w.id {
            17 => assert!(plan.writes.contains(&(b'p', U8(31)))),
            22 => assert_eq!(plan.writes, [(b'h', U8(3)), (b'p', U8(21))]),
            57 => assert_eq!(plan.writes, [(b'h', U8(2)), (b'p', U8(31))]),
            59 | 63 => assert_eq!(next.delivered, w.delivered + 300_000_000),
            61 => assert_eq!(next.fallback, w.fallback + 11),
            _ => (),
        }
        let secondary = op.starts_with("N ") || op == "C" || op.starts_with("C(");
        let payer = if secondary { &f.other } else { &f.payer };
        let list = [addr(payer)]
            .into_iter()
            .chain(w.addr.iter().map(|c| c.to_addr()))
            .collect::<Vec<_>>();
        let tx = signed(3, &[payer], &list, zhu(10_000), 99, NOW - 20, actions);
        let mut pred = Prediction::new(plan.bill.price(plan.s, plan.j), stop)
            .priced(plan.bytes)
            .movement(plan.credit);
        pred.secondary = secondary;
        note(format!(
            "continuation {op} stop={stop} loads={} returns={returns:?}",
            plan.cold
        ));
        let out = run(f, parent, &[tx], "", &[pred], true);
        check_plan(&plan, &out.reports[0], 0);
        if stop == "-" {
            next.check(f, &out.snap);
        } else {
            assert_eq!(out.snap.id(), parent.id());
            w.check(f, &out.snap);
        }
        probes += 1;
    };
    const CAST: &str = "error:CallArgvTypeFail";
    const HIDDEN: &str = "error:CallNotExternal";
    match w.id {
        1 => ask("U(Q,+g)", "-", &[]),
        2 => ask("D(A) with Q", "error:must be update-locked", &[]),
        3 | 4 | 23 | 27 | 29 | 35 => ask("B", "-", &[U8(11)]),
        5 => ask("A.su", "-", &[U8(11)]),
        7 => ask("B", "-", &[U8(21)]),
        8 | 11 | 20 | 43 => ask("A.th", "-", &[U8(31)]),
        9 | 12 => ask("A.th", "-", &[U8(21)]),
        10 => ask("N B", "-", &[U8(31)]),
        13 => ask("U(A,d+e)", "-", &[]),
        14 => ask("A.n", "-", &[U8(31)]),
        15 | 46 => ask("A.sh", "-", &[U8(11)]),
        16 | 18 => ask("B", "-", &[U8(31)]),
        17 | 58 => ask("U(A,a)", "-", &[]),
        19 => ask("Main[B,C]", "-", &[U8(31), U8(31)]),
        21 => ask("C", "-", &[U8(31)]),
        22 => ask("U(A,b)", "-", &[]),
        24 | 26 => ask("U(A,c)", "Change", &[]),
        28 | 37 => ask("C", "-", &[U8(21)]),
        31 => ask("C(256)", CAST, &[]),
        32 | 36 => ask("B(255)", HIDDEN, &[]),
        33 => {
            ask("A.th(256)", CAST, &[]);
            ask("A.sh(256)", "-", &[U8(11)]);
        }
        34 => ask("C(256)", "-", &[U8(21)]),
        38 => {
            ask("B", HIDDEN, &[]);
            ask("C", "-", &[U8(21)]);
        }
        39..=41 => ask("B.g", "-", &[U8(7)]),
        42 => ask("U(A,e)", CAST, &[]),
        44 => ask("V(A.v)", "-", &[U8(11)]),
        45 => ask("UseView(A.v)", "-", &[U8(31)]),
        47 => ask("C", "error:OutOfCallDepth", &[]),
        48 => ask("Main[Set(L,22),B,C]", "-", &[Value::Nil, U8(22), U8(22)]),
        49 => ask("A.cut(228)", CAST, &[]),
        50 | 53 => ask("A.cut(227)", "-", &[U8(255)]),
        51 => ask("A.cut(231)", "-", &[U16(259)]),
        52 => ask("A.cut(256)", "-", &[U16(284)]),
        54 => ask("A.cut(249)", CAST, &[]),
        55 => ask("A.cut(250)", "-", &[U16(257)]),
        57 => ask("U(A,c)", "-", &[]),
        59 | 61 | 63 => ask("T", "-", &[]),
        // The other six continuations are observations of the state itself.
        6 | 25 | 56 | 60 | 62 | 64 => w.check(f, parent),
        _ => unreachable!(),
    };
    if probes != 0 {
        note(format!("CONTINUATIONS={probes}"));
    }
}
