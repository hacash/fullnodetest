//! Integrated FLOWY histories. Inputs are signed once per profile. Every
//! permutation starts on the same immutable snapshot of paid deployments.
use super::*;
struct Store {
    base: Snap,
    programs: [ContractSto; 3],
    edited: ContractSto,
    s: Address,
    orders: [Tx; 3],
}
fn shipping(selector: u8) -> ContractUserFunc {
    let mut body = bc![
        P2,
        SGET,
        TNIL,
        BRS,
        match selector {
            4 | 5 => 25,
            6 => 23,
            7 => 21,
            _ => unreachable!(),
        },
        PU8,
        5,
        SGET,
        TNIL,
        AST,
        PU8,
        5,
        P1
    ];
    if selector == 7 {
        body.extend(bc![CALLSELF, 0, 0, 0, 1]);
    } else {
        body.extend(bc![CALL, 5, 0, 0, 0, 0, if selector == 5 { 3 } else { 2 }]);
    }
    body.push(SPUT as u8);
    if selector <= 5 {
        body.extend(bc![P2, SGET, PBUF, 3, 0xf8, 1, 2, NEQ, RET]);
    } else {
        body.extend(bc![P3, SGET, PU8, 5, SGET, NEQ, RET]);
    }
    body.extend(bc![PTRUE, RET]);
    vote(selector, body)
}
impl Store {
    fn new(f: &Fixture, profile: &str) -> Self {
        let (l, u_addr, x) = (f.c(1), f.c(2), f.c(3));
        let library = image(
            &[],
            &[],
            vec![],
            vec![
                u(1, false, bc![P3, RET]),
                u(2, false, bc![CALLTHIS, 0, 0, 0, 1, RET]),
                u(3, false, bc![CALLSELF, 0, 0, 0, 1, RET]),
            ],
        );
        let parent = image(
            &[],
            &[l],
            vec![],
            vec![
                u(1, false, bc![P2, RET]),
                shipping(4),
                shipping(5),
                shipping(6),
                shipping(7),
            ],
        );
        let mut change = bc![PU8, 4, P1, CALLTHIS, 0, 0, 0, 1, SPUT];
        change.extend(match profile {
            "GUARD" | "ADD" => bc![P3, SGET, TNIL, NOT, PU8, 5, SGET, TNIL, AND, RET],
            "FREEZE" => bc![P3, SGET, TNIL, NOT, RET],
            _ => bc![PFALSE, RET],
        });
        let append = bc![PU8, 4, P1, CALLTHIS, 0, 0, 0, 1, P1, ADD, SPUT, PFALSE, RET];
        let defer = bc![
            P2,
            P1,
            SGET,
            SPUT,
            P3,
            P1,
            CALLTHIS,
            0,
            0,
            0,
            1,
            SPUT,
            P2,
            SGET,
            PBUF,
            3,
            0xf8,
            1,
            if profile == "LATE" { 1 } else { 2 },
            NEQ,
            RET
        ];
        let receiver = bc![
            P1, ITEMGET, P1, SWAP, SPUT, PNIL, NTCTL, 1, POP, P1, SGET, PBUF, 3, 0xf8, 1, 2, NEQ,
            RET
        ];
        let merchant = image(
            &[u_addr, l],
            &[],
            vec![
                hook(1, change),
                hook(2, append),
                hook(50, defer),
                hook(65, receiver),
            ],
            vec![],
        );
        assert_eq!(
            (library.size(), parent.size(), merchant.size()),
            (
                78,
                235,
                match profile {
                    "GUARD" | "ADD" => 166,
                    "FREEZE" => 161,
                    _ => 158,
                }
            )
        );
        let programs = [library, parent, merchant];
        let mut lock = bc![DUP, P2, ITEMGET];
        put_literal(&mut lock, x.to_addr().as_bytes());
        lock.extend(bc![NEQ, SWAP, P0, ITEMGET, PBUF, 1, 0xaa, NEQ, OR, RET]);
        assert_eq!(lock.len(), 36);
        let (s, proof) = script(lock, &[], if profile == "WITNESS" { 0xbb } else { 0xaa });
        let mut actions = Vec::new();
        if profile != "OMIT" {
            actions.push(proof);
        }
        let fallback = Action::TransferHacFrom(protocol::transfer::TransferHacFrom::new(
            field::AddrOrPtr::Addr(addr(&f.other)),
            zhu(1),
        ));
        actions.push(s11(vec![
            pay(s, x.to_addr(), 1),
            pay(s, x.to_addr(), 2),
            fallback,
        ]));
        let edit = packet(
            1,
            vec![],
            vec![u(if profile == "ADD" { 8 } else { 1 }, false, bc![P1, RET])],
        );
        assert_eq!(edit.size(), 26);
        let edited = edited(&programs[2], &edit);
        let shipment = match profile {
            "PARENT" => dispatch(7),
            "LIBSELF" => dispatch(5),
            "STRICT" => dispatch(6),
            "RETRY" => s11(vec![dispatch(6), dispatch(7)]),
            _ => dispatch(4),
        };
        let orders = [
            f.multi(10, 57, &[x], actions, profile != "NOSIG"),
            f.tx(11, 57, x, vec![update(x, edit)]),
            f.tx(12, 57, x, vec![shipment]),
        ];
        let mut base = f.setup(&programs, &[]);
        for (who, cash) in [
            (f.p, 10_000_000_000),
            (addr(&f.other), 100_000_000),
            (s, 900_000_000),
        ] {
            base = fund(&base, who, cash);
        }
        Self {
            base,
            programs,
            edited,
            s,
            orders,
        }
    }
}

fn flow_cost(profile: &str, op: u8, prefix: &str) -> Cost {
    let q = prefix.contains('A') && profile != "WITNESS";
    let d = prefix.contains('C');
    let shadow = prefix.contains('B') && profile != "ADD";
    match op {
        b'A' => match profile {
            "NOSIG" => [0; 4],
            "OMIT" => [0, 0, 0, 40],
            "WITNESS" => [158, 28, 0, 120],
            _ => [1247, if shadow { 93 } else { 129 }, 544, 80],
        },
        b'B' => match profile {
            "GUARD" => [365, 71, 64 + 8 * i64::from(q) + 8 * i64::from(d), 0],
            "FREEZE" => [297, 71, 64 + 8 * i64::from(q), 0],
            "ADD" => [233, 71, 64, 0],
            _ => [230, 71, 64, 0],
        },
        b'C' => match profile {
            "RETRY" if !q => [288, 71, 0, 80],
            _ if !q => [144, 71, 0, 0],
            "PARENT" => [484, 72, 104, 0],
            "LIBSELF" => [445, 107, 112, 0],
            "STRICT" => [515, 106, 104, 0],
            "RETRY" if prefix == "AB" => [999, 107, 208, 80],
            "RETRY" => [515, 106, 104, 40],
            _ => [451, 107, 112, 0],
        },
        _ => unreachable!(),
    }
}

fn flow(f: &Fixture, store: &Store, r: &Row) {
    let (profile, order, cuts) = (r[1], r[2], r[3]);
    let txs = order
        .bytes()
        .map(|letter| store.orders[(letter - b'A') as usize].clone())
        .collect::<Vec<_>>();
    let attempted = r[8].split('+').count();
    let mut plan = vec![];
    for (i, op) in order.bytes().take(attempted).enumerate() {
        let site = if i + 1 == attempted { r[6] } else { "-" };
        let price = if op == b'B' { 26 } else { 0 };
        let change = i64::from(op == b'A' && profile == "WITNESS");
        let pred = Prediction::new(flow_cost(profile, op, &order[..i]), site)
            .priced(price)
            .movement(change);
        assert_eq!(pred.gas(), num::<u64>(r[8].split('+').nth(i).unwrap()));
        plan.push(pred);
    }
    let out = run(f, &store.base, &txs, cuts, &plan, true);
    let published = &order[..out.kept];
    let merchant = f.c(3);
    let money = |n| Value::Bytes(vec![0xf8, 1, n]);
    for (i, (op, rep)) in order.bytes().zip(&out.reports).enumerate() {
        let prefix = &order[..i];
        let shadow = prefix.contains('B') && profile != "ADD";
        let trace = writes(rep);
        let quote = if shadow { 1 } else { 2 };
        match op {
            b'A' => match profile {
                "NOSIG" | "OMIT" => assert!(rep.frames.is_empty()),
                "WITNESS" => {
                    assert!(trace.is_empty());
                    assert_eq!(rep.frames.len(), 2);
                    for lock in &rep.frames {
                        assert_eq!(lock.returned, Some(Value::Bool(true)));
                    }
                }
                _ => {
                    assert_eq!(
                        trace,
                        vec![
                            (1, money(1)),
                            (1, money(2)),
                            (2, money(2)),
                            (3, Value::U8(quote))
                        ]
                    );
                    assert_eq!(sites(rep, NTCTL).len(), 2);
                    let returns = rep
                        .frames
                        .iter()
                        .take(5)
                        .map(|v| v.returned.clone().unwrap())
                        .collect::<Vec<_>>();
                    assert_eq!(
                        returns,
                        [false, true, false, false, profile == "LATE"].map(Value::Bool)
                    );
                }
            },
            b'B' => assert_eq!(
                trace,
                vec![(4, Value::U8(if profile == "ADD" { 3 } else { 2 }))]
            ),
            b'C' => {
                let expected = if !prefix.contains('A') || profile == "WITNESS" {
                    vec![]
                } else {
                    match profile {
                        "PARENT" => vec![2],
                        "LIBSELF" => vec![3],
                        "RETRY" if prefix == "AB" => vec![1, 2],
                        _ => vec![quote],
                    }
                };
                assert_eq!(
                    trace,
                    expected
                        .into_iter()
                        .map(|n| (5, Value::U8(n)))
                        .collect::<Vec<_>>()
                );
            }
            _ => unreachable!(),
        }
    }
    let installed = published.contains('B');
    let mut kv = Vec::new();
    for (i, cell) in r[12..=16].iter().enumerate() {
        if *cell != "-" {
            kv.push((
                i as u8 + 1,
                if i < 2 {
                    Value::Bytes(hex::decode(cell).unwrap())
                } else {
                    Value::U8(num(cell))
                },
            ));
        }
    }
    for n in 1..=2 {
        check_record(&out.snap, f.c(n), &store.programs[n as usize - 1], &[], 0);
    }
    check_record(
        &out.snap,
        merchant,
        if installed {
            &store.edited
        } else {
            &store.programs[2]
        },
        &kv,
        num(r[18]),
    );
    for (who, index) in [
        (store.s, 17),
        (addr(&f.other), 19),
        (f.p, 20),
        (f.chain.miner, 21),
    ] {
        assert_eq!(zbal(&out.snap, who), num::<u64>(r[index]));
    }
    let mut ids = vec![];
    for (op, tx) in order.chars().zip(&txs) {
        if let Some(h) = indexed(&out.snap, tx) {
            ids.push(format!("{op}@{h}"));
        }
    }
    assert_eq!(
        if ids.is_empty() {
            "-".to_owned()
        } else {
            ids.join("+")
        },
        r[9]
    );
    assert_eq!(out.snap.bind().height, num::<u64>(r[10]));
    assert_eq!(installed, r[11] == "X1");
    assert_eq!(out.kept == 3, r[4] == "ACCEPT");
    let promise: u64 = if !published.contains('A') || profile == "WITNESS" {
        0
    } else if published.starts_with('B') && profile != "ADD" {
        1
    } else {
        2
    };
    let sent = if r[16] == "-" { 0 } else { num::<u64>(r[16]) };
    let fees = out.kept as u64 * 10_000;
    let totals = [
        promise,
        sent,
        promise.saturating_sub(sent),
        sent.saturating_sub(promise),
        out.reports.iter().map(|rep| rep.used() as u64).sum(),
        out.gas,
        500 * out.gas,
        500 * (budget(57) * out.kept as u64 - out.gas),
        fees,
        130_000_000 * u64::from(installed),
    ];
    for (actual, col) in totals.into_iter().zip(&r[22..=31]) {
        assert_eq!(actual, num::<u64>(col));
    }
    assert_eq!(r[5] == "MET", promise > 0 && promise == sent);
}

#[test]
fn script_payment_to_inherited_dispatch() {
    let f = Fixture::new();
    let table = rows(include_str!("../../../semantics/review/continuity.tsv"));
    assert_eq!(table.len(), 288);
    for group in table.chunks_exact(24) {
        let store = Store::new(&f, group[0][1]);
        for row in group {
            verify(row[0], "BLOCK", || flow(&f, &store, row));
        }
    }
    finish();
}
