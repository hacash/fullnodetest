use super::*;
use field::{AssetAmt, AssetSmelt, BytesW1, Fold64};
use protocol::{
    mainnet::asset::AssetCreate,
    transfer::{TransferAssetTo, TransferHacTo},
};
fn atoms(n: u64) -> AssetAmt {
    AssetAmt {
        serial: Fold64::from(1025).unwrap(),
        amount: Fold64::from(n).unwrap(),
    }
}
fn transfer(who: Address, n: u64) -> Action {
    Action::TransferAssetTo(TransferAssetTo::new(who.into(), atoms(n)))
}
fn coin(who: Address, n: u64) -> Action {
    Action::TransferHacTo(TransferHacTo::new(who.into(), zhu(n)))
}
fn burn(n: usize) -> Vec<u8> {
    bc![BURN, n >> 8, n]
}
fn filler(n: usize) -> Action {
    main_raw([burn(n), bc![END]].concat())
}
fn vote(v: bool) -> Vec<u8> {
    bc![if v { PTRUE } else { PFALSE }, RET]
}
fn work(n: usize, v: bool) -> Action {
    main_raw(
        [
            bc![P1, P1, P1, MULDIV, POP].repeat(n / 16),
            vec![NOP as u8; n % 16],
            vote(v),
        ]
        .concat(),
    )
}
fn global(n: usize, v: bool, prefix: usize) -> Action {
    let mut body = if prefix == 0 { vec![] } else { burn(prefix) };
    for i in 1..=n {
        body.extend(bc![PU8, i, P2, GPUT]);
    }
    body.extend(vote(v));
    main_raw(body)
}
fn logs(count: usize, d: usize, prefix: usize, v: bool) -> Action {
    let mut body = if prefix == 0 { vec![] } else { burn(prefix) };
    body.extend(bc![P1, P2, GPUT]);
    for _ in 0..count {
        body.extend(bc![P1, PBUFL, (d - 1) >> 8, d - 1]);
        body.extend(vec![0x5a; d - 1]);
        body.push(LOG1 as u8);
    }
    body.extend(vote(v));
    main_raw(body)
}
fn del(key: vmwire::rt::Bytecode, v: bool) -> Action {
    main_raw([bc![key, SDEL], vote(v)].concat())
}
fn visit(index: usize, v: bool) -> Action {
    main_raw([bc![PNIL, CALLEXT, index, 0, 0, 0, 1, POP], vote(v)].concat())
}
fn fixture(len: usize, size: usize) -> ContractSto {
    let mut body = bc![RET, IRBLOCKR, 0, len - 6, IRLEAVE, 0, P0];
    body.extend(vec![NOP as u8; len - 8]);
    body.push(P1 as u8);
    assert_eq!(body.len(), len);
    let fun = untyped(1, body, true);
    let make = |k| {
        image(
            &[],
            &[],
            vec![],
            vec![
                fun.clone(),
                u(2, false, [vec![NOP as u8; k], bc![P0, RET]].concat()),
            ],
        )
    };
    let record = make(size - make(0).size());
    assert_eq!(record.size(), size);
    record
}
fn cap(f: &Fixture, row: &Row) {
    let id = index(row[0]) + 1;
    let (b, e, d) = (
        addr(&account("asset holder B")),
        addr(&account("payee E")),
        addr(&f.other),
    );
    let p = || coin(e, 3);
    let q = || coin(d, 5);
    let pair = |first, second| {
        s11(vec![
            select(2, 2, vec![p(), first]),
            select(2, 2, vec![q(), second]),
        ])
    };
    let k = |action| s11(vec![select(2, 2, vec![p(), action]), q()]);
    let x = |n| transfer(b, n);
    let inline = |r, n| {
        let mut body = burn(r);
        put_literal(&mut body, &x(n).encode()[2..]);
        body.extend(bc![ACTION, 17, END]);
        main_raw(body)
    };
    let metadata = AssetSmelt {
        serial: atoms(100).serial,
        supply: atoms(100).amount,
        issuer: f.p,
        decimal: 0.into(),
        ticket: BytesW1::from(b"X".to_vec()).unwrap(),
        name: BytesW1::from(b"TokenX".to_vec()).unwrap(),
    };
    let issue = f.tx(
        721,
        99,
        f.c(1),
        vec![Action::AssetCreate(AssetCreate {
            metadata,
            protocol_cost: Amount::mei(8),
        })],
    );
    let mut setup = vec![issue];
    let available = if id <= 15 {
        number_after(row[6], "a=")
    } else {
        100
    };
    if available != 100 {
        setup.push(f.tx(722, 99, f.c(1), vec![x(100 - available)]));
    }
    let old = (39..=45).contains(&id);
    if old {
        setup.push(f.tx(
            723,
            99,
            f.c(1),
            vec![main_raw(bc![P1, P2, P1, SNEW, P2, P2, P1, SNEW, END])],
        ));
    }
    let images = if (24..=33).contains(&id) {
        vec![
            fixture(
                number_after(row[6], "l=") as usize,
                number_after(row[6], "r=") as usize
            );
            match id {
                32 => 20,
                33 => 21,
                27 | 28 => 2,
                _ => 1,
            }
        ]
    } else {
        vec![]
    };
    let base = fund(&f.setup(&images, &setup), f.p, 1_000_000_000);
    let mut second = None;
    let seq = row[7];
    let order = match id {
        1 => vec![p(), filler(6100), x(32)],
        2..=6 => vec![
            p(),
            inline(
                number_after(seq, "Y(") as usize,
                if matches!(id, 4 | 5) { 32 } else { 31 },
            ),
        ],
        7 => vec![p(), filler(5863), x(31)],
        8..=15 => vec![k(inline(number_after(seq, "Y(") as usize, 31))],
        16 => vec![p(), work(17959, false), q()],
        17..=23 => {
            let mut actions = vec![k(work(number_after(seq, "W(") as usize, true))];
            if matches!(id, 19 | 20) {
                actions.push(main_raw(bc![END]));
            }
            if matches!(id, 21 | 22) {
                actions.push(filler(6101));
            }
            if id == 23 {
                second = Some(vec![main_raw(bc![END]), p()]);
            }
            actions
        }
        24..=28 => vec![pair(
            visit(1, true),
            visit(if id >= 27 { 2 } else { 1 }, false),
        )],
        29 => {
            second = Some(vec![visit(1, false), q()]);
            vec![visit(1, false), p()]
        }
        30 | 31 => vec![
            filler(number_after(seq, "F(") as usize),
            pair(visit(1, true), visit(1, false)),
        ],
        32 | 33 => vec![pair(
            select(20, 20, (1..=20).map(|i| visit(i, i == 20)).collect()),
            visit(if id == 32 { 1 } else { 21 }, false),
        )],
        34..=38 => {
            let periods = number_after(seq, "N(");
            let n = match id {
                34 | 38 => 17,
                35 => 18,
                _ => 0,
            };
            let mut actions = vec![
                p(),
                main_raw(
                    [
                        bc![P1, P2, PU16, periods >> 8, periods, SNEW],
                        vec![NOP as u8; n],
                        bc![END],
                    ]
                    .concat(),
                ),
            ];
            if id == 38 {
                actions.push(x(31));
            }
            actions
        }
        39 => vec![pair(del(P1, true), del(P1, false))],
        40..=45 => {
            let mut a0 = vec![del(P1, false), k(del(P2, true))];
            let mut tail = vec![filler(number_after(seq, "F(") as usize), x(31)];
            if id == 43 {
                tail.reverse();
            }
            if id == 44 {
                second = Some(tail);
            } else {
                a0.extend(tail);
            }
            if id == 45 {
                second = Some(vec![del(P1, false)]);
            }
            a0
        }
        46..=51 => vec![pair(
            logs(7, 1200, 0, true),
            logs(
                1,
                if id >= 49 { 1201 } else { 1200 },
                match id {
                    50 => 533,
                    51 => 534,
                    _ => 0,
                },
                false,
            ),
        )],
        52 => vec![pair(global(40, true, 0), global(40, false, 0))],
        53..=55 => vec![k(global(
            41,
            false,
            match id {
                54 => 4707,
                55 => 4706,
                _ => 0,
            },
        ))],
        _ => unreachable!(),
    };
    let contracts = (1..=images.len())
        .map(|n| f.c(n as u32))
        .collect::<Vec<_>>();
    let tx = |serial, m, actions| {
        if contracts.is_empty() {
            f.tx(serial, m, f.c(1), actions)
        } else {
            f.multi(serial, m, &contracts, actions, false)
        }
    };
    // Signed neighboring parameters without a dedicated topic row. Run first,
    // independently, so the original meter and opening are unchanged.
    {
        let mut alternate = base.clone();
        let mut addresses = contracts.clone();
        let sibling = match id {
            5 => Some((vec![p(), inline(5854, 31)], [99, 6091, 0, 0], "-", -3)),
            7 => Some((vec![p(), filler(5816), x(31)], [50, 5816, 0, 234], "-", -3)),
            10 => Some((vec![k(inline(69, 31))], [98, 72, 0, 120], "TX", 0)),
            11 => Some((vec![k(inline(117, 31))], [50, 120, 0, 120], "TX", 0)),
            20 => Some((vec![k(work(17911, true))], [17961, 0, 0, 160], "-", -5)),
            22 => Some((
                vec![k(work(17958, true)), filler(1)],
                [18009, 1, 0, 160],
                "C",
                0,
            )),
            27 | 28 => Some((
                vec![pair(visit(1, true), visit(1, false))],
                [160, 34, 0, 240],
                "-",
                -5,
            )),
            30 => {
                addresses.push(f.c(2));
                alternate = fund(
                    &f.setup(&[images[0].clone(), images[0].clone()], &setup),
                    f.p,
                    1_000_000_000,
                );
                Some((
                    vec![filler(6066), pair(visit(1, true), visit(2, false))],
                    [203, 6100, 0, 240],
                    "R",
                    0,
                ))
            }
            33 => Some((
                vec![pair(
                    select(20, 20, (1..=20).map(|i| visit(i, i == 20)).collect()),
                    visit(20, false),
                )],
                [1680, 680, 0, 1040],
                "-",
                -5,
            )),
            36 | 37 => {
                let (n, price, reason, move_hac) = if id == 36 {
                    (5274, [116, 0, 111778, 0], "-", -3)
                } else {
                    (5280, [51, 0, 0, 0], "TX", 0)
                };
                Some((
                    vec![p(), main_raw(bc![P1, P2, PU16, n >> 8, n, SNEW, END])],
                    price,
                    reason,
                    move_hac,
                ))
            }
            42 => Some((
                vec![del(P1, false), k(del(P2, true)), filler(448), x(31)],
                [208, 448, 0, 394],
                "-",
                -5,
            )),
            53 => Some((vec![k(global(40, false, 0))], [530, 1360, 0, 120], "-", -3)),
            55 => Some((
                vec![k(global(40, false, 4706))],
                [531, 6066, 0, 120],
                "-",
                -3,
            )),
            _ => None,
        };
        if let Some((actions, cost, reason, movement)) = sibling {
            let m = number_after(row[6], "m=") as u8;
            let tx = if addresses.is_empty() {
                f.tx(726, m, f.c(1), actions)
            } else {
                f.multi(726, m, &addresses, actions, false)
            };
            let mut model = Prediction::new(cost, reason).movement(movement);
            if id == 42 {
                model.rebate = 1044;
            }
            note(format!(
                "CAP-{id:03} parameter sibling m={m} gas={cost:?} reason={reason}"
            ));
            let trial = run(f, &alternate, &[tx], "", &[model], true);
            assert_eq!(zbal(&trial.snap, d), if movement == -5 { 5 } else { 0 });
            assert_eq!(zbal(&trial.snap, e), if movement == -3 { 3 } else { 0 });
            if matches!(id, 5 | 7 | 42) {
                let before = CoreStateRead::wrap(&reader(&alternate))
                    .balance(&b)
                    .unwrap()
                    .unwrap_or_default();
                let after = CoreStateRead::wrap(&reader(&trial.snap))
                    .balance(&b)
                    .unwrap()
                    .unwrap();
                let quantity =
                    |v: &field::Balance| v.asset(atoms(1).serial).map_or(0, |a| a.amount.uint());
                assert_eq!(quantity(&after), quantity(&before) + 31);
            }
            if matches!(id, 36 | 37) {
                let key = [&[0xcd, 0][..], f.p.as_bytes(), &[1]].concat();
                let projected = (id == 36).then(|| {
                    hvm::state::ValueSto::new(900_000, Value::U8(2), 11_075_400, 0)
                        .unwrap()
                        .encode()
                });
                assert_eq!(trial.snap.get(&key).unwrap(), projected);
            }
            if id == 42 {
                assert_eq!(trial.gas, 6);
            }
            note(format!("CAP-{id:03} frozen candidate follows"));
        }
    }

    let mut txs = vec![tx(724, number_after(row[6], "m=") as u8, order)];
    if let Some(acts) = second {
        txs.push(tx(725, number_after(row[6], "|") as u8, acts));
    }
    let accepted = row[8] == "ACCEPT";
    let stop = if accepted {
        "-"
    } else {
        match id {
            3 | 5 | 13 | 15 | 22 | 31 | 54 => "R",
            18 | 20 | 21 => "C",
            33 => "error:OutOfLoadContract",
            37 => "error:storage gas limit exceeded",
            49 | 50 => "error:OutOfLogSize",
            53 | 55 => "error:OutOfGlobal",
            _ => "TX",
        }
    };
    let mut pred = Vec::new();
    for segment in row[12].split(" | ") {
        let (components, j) = segment.strip_prefix('(').unwrap().split_once(")+").unwrap();
        let mut parts = components.split(',').map(num::<i64>);
        let mut p = Prediction::new(
            [
                parts.next().unwrap(),
                parts.next().unwrap(),
                parts.next().unwrap(),
                num(j.split(' ').next().unwrap()),
            ],
            stop,
        );
        if segment.contains(" b=") {
            p.rebate = number_after(segment, " b=") as i64;
        }
        if accepted {
            assert_eq!(p.gas(), number_after(segment, "N="));
        }
        pred.push(p);
    }
    let has_p = accepted && matches!(id, 1 | 2 | 4 | 7 | 16 | 23 | 29 | 34);
    let has_q = accepted && !matches!(id, 1 | 2 | 4 | 7 | 34);
    pred[0].credit = -3 * i64::from(has_p) - 5 * i64::from(has_q);
    let out = run(f, &base, &txs, "J", &pred, true);
    assert_eq!(zbal(&out.snap, e), 3 * u64::from(has_p));
    assert_eq!(zbal(&out.snap, d), 5 * u64::from(has_q));
    if matches!(id, 24 | 26) {
        let len = if id == 24 { 20 } else { 21 };
        let methods = images[0].userfuncs.as_list();
        assert_eq!(images[0].size(), 128);
        assert_eq!(methods[0].code_stuff.data.as_ref().len(), len);
        let other = fixture(41 - len, 128);
        let filler = methods[1].code_stuff.data.as_ref().len();
        assert_eq!(
            filler + len,
            other.userfuncs.as_list()[1].code_stuff.data.as_ref().len() + 41 - len
        );
        let r = &out.reports[0];
        assert_eq!(r.frames.len(), 4);
        assert_eq!(r.frames[0].returned, Some(Value::Bool(true)));
        assert_eq!(r.frames[2].returned, Some(Value::Bool(false)));
        assert_eq!(r.frames[1].returned, Some(Value::U8(0)));
        assert_eq!(r.frames[3].returned, Some(Value::U8(0)));
        let demand = 432 + 2 * len.div_ceil(20) as i64;
        assert_eq!(r.used(), if id == 24 { demand } else { demand - 48 });
        assert_eq!(r.cost[1], 34);
        let mut checks = vec![];
        if id == 24 {
            checks.push(floor(d, 5, 0));
        }
        checks.push(visit(1, false));
        let tx = f.tx(727, 17, f.c(1), checks);
        let follow = run(
            f,
            &out.snap,
            &[tx],
            "",
            &[Prediction::new(
                [79 + len.div_ceil(20) as i64, 34, 0, 0],
                "-",
            )],
            true,
        );
        assert_eq!(
            follow.reports[0].frames[0].returned,
            Some(Value::Bool(false))
        );
        note(format!(
            "CAP-R04 activation bytes {len}, unused method {filler}, full demand={demand} opening=435"
        ));
    }
    let moved = match id {
        1 | 4 => 32,
        2 | 40 | 41 | 44 | 45 => 31,
        _ => 0,
    };
    for (account, balance) in [(f.p, available - moved), (b, 100 - available + moved)] {
        assert_eq!(
            CoreStateRead::wrap(&reader(&out.snap))
                .balance(&account)
                .unwrap()
                .unwrap_or_default()
                .asset(atoms(1).serial)
                .map_or(0, |a| a.amount.uint()),
            balance
        );
    }
    for key in 1u8..=2 {
        let raw = [&[0xcd, 0][..], f.p.as_bytes(), &[key]].concat();
        let record = if id == 34 && key == 1 {
            Some(hvm::state::ValueSto::new(900_000, Value::U8(2), 11_075_400, 0).unwrap())
        } else if old && (!accepted || key == 2) {
            Some(hvm::state::ValueSto::new(899_999, Value::U8(2), 2100, 0).unwrap())
        } else {
            None
        };
        assert_eq!(out.snap.get(&raw).unwrap(), record.map(|v| v.encode()));
    }
    for (c, image) in contracts.iter().zip(&images) {
        check_record(&out.snap, *c, image, &[], 0);
    }
    next_cap(f, id, &out.snap, b, e, d);
}
include!("cap_next.rs");
#[test]
fn limits() {
    let f = Fixture::new();
    for c in cases("CAP") {
        verify(c[0], "BLOCK", || cap(&f, &c));
    }
    finish();
}
