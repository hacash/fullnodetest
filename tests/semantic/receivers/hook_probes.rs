//! Continuations run on sibling forks. A probe never funds the primary or
//! contributes to its gas, miner balance, ordinary fees or publication state.
use super::*;

fn apply(w: &World, head: &Snap, actions: Vec<Act>, stop: &'static str, delta: i64) -> Snap {
    let tx = w.tx(99, 21, None, actions);
    w.run(head, &[tx], &[Bill::subtotal(stop, delta)]).0
}
fn spend(w: &World, head: &Snap, from: Address, amount: u64) {
    let start = zbal(head, from);
    let next = apply(w, head, vec![transfer(from, w.o, amount)], "-", 0);
    assert_eq!(zbal(&next, from), start - amount);
    assert_eq!(zbal(&next, w.o), zbal(head, w.o) + amount);
}
pub(super) fn typed(w: &World, head: &Snap, i: u64, to: Address, qty: u64, list: &[DiamondName]) {
    note(format!("HOOK-{i:03} independent spend after H"));
    match i {
        3 => spend(w, head, to, 3 * HAC),
        4 | 14 => {
            let next = apply(
                w,
                head,
                vec![Act::TransferSatFromTo(TransferSatFromTo::new(
                    to.into(),
                    w.o.into(),
                    qty.into(),
                ))],
                "-",
                0,
            );
            assert_eq!(quantity(&next, w.o).satoshi.uint(), qty);
            assert_eq!(quantity(&next, to).satoshi.uint(), 0);
        }
        5 | 15 | 21 => {
            let names = if i == 5 {
                list.to_vec()
            } else {
                vec![*list.last().unwrap()]
            };
            let action = Act::TransferHacdFromTo(TransferHacdFromTo::new(
                to.into(),
                w.o.into(),
                DiamondNameListMax200::from(names.clone()).unwrap(),
            ));
            let next = apply(w, head, vec![action], "-", 0);
            assert_eq!(quantity(&next, w.o).diamond.uint(), names.len() as u64);
            assert_eq!(
                quantity(&next, to).diamond.uint(),
                (list.len() - names.len()) as u64
            );
            let ledger = reader(&next);
            let core = CoreStateRead::wrap(&ledger);
            assert_eq!(
                core.diamond_owned(&w.o).unwrap().unwrap().names.as_ref(),
                names.iter().flat_map(|d| d.encode()).collect::<Vec<_>>()
            );
            for name in names {
                assert_eq!(core.diamond(&name).unwrap().unwrap().address, w.o);
            }
        }
        6 => {
            let retry = Act::TransferHacdSingleTo(TransferHacdSingleTo::new(list[0], w.o.into()));
            let error = w
                .chain
                .block(head, &[w.tx(99, 21, None, vec![retry])])
                .err()
                .unwrap();
            assert!(
                error.contains("does not belong") || error.contains("insufficient"),
                "{error}"
            );
            assert_eq!(quantity(head, to).diamond.uint(), 1);
        }
        7 | 16 => {
            let mut actions = vec![];
            if i == 16 {
                apply(w, head, vec![asset(to, w.o)], "W.lookup", 0);
                let (destination, proof) = proof(&bc![P3, POP, END], 0xab);
                assert_eq!(destination, to);
                actions.push(proof);
            } else {
                let over = Act::TransferAssetFromTo(TransferAssetFromTo::new(
                    to.into(),
                    w.o.into(),
                    AssetAmt {
                        serial: fold(1025),
                        amount: fold(4),
                    },
                ));
                apply(w, head, vec![over], "FUND", 0);
            }
            actions.push(asset(to, w.o));
            let next = apply(w, head, actions, "-", 0);
            assert_eq!(asset_balance(&next, to, 1025), 0);
            assert_eq!(asset_balance(&next, w.o, 1025), 3);
        }
        _ => unreachable!(),
    }
}

fn correct_signature(w: &World, head: &Snap, actions: Vec<Act>, delta: i64) -> (Snap, Vec<Report>) {
    let guard = Act::RequiredSigners(
        protocol::guard::RequiredSigners::create_by_addrs(vec![addr(&w.i)]).unwrap(),
    );
    let tx = w.tx(
        99,
        22,
        Some(&w.i),
        std::iter::once(guard).chain(actions).collect(),
    );
    w.run(head, &[tx], &[Bill::subtotal("-", delta)])
}
fn tuples(t: &Report) -> Vec<Vec<Value>> {
    t.frames
        .iter()
        .filter_map(|f| match &f.initial[..] {
            [Value::Tuple(v)] => Some(v.to_vec()),
            _ => None,
        })
        .collect()
}
pub(super) fn regular(
    w: &World,
    head: &Snap,
    i: u64,
    b: Address,
    s: Address,
    mut witness: Act,
    reps: &[Report],
) {
    let t = &reps[0];
    let (u, a) = (addr(&w.i), w.v);
    let calls = |id| {
        sites(t, ACTION as u8)
            .filter(|(f, site)| f.code[site.pc + 1] == id)
            .count()
    };
    let hac = |to, n| vec![Value::Address(to), Value::Bytes(zhu(n * HAC).encode())];
    let mv = |to, n| maincall([inline(to, n), bc![END]].concat());
    let sig = |t: &Report| {
        sites(t, ACTVIEW as u8)
            .filter_map(|(f, s)| (f.code[s.pc + 1] == 10).then(|| reply(s).cloned()))
            .collect::<Vec<_>>()
    };
    note(format!(
        "HOOK-{i:03} typed frames {:?}, surviving head {}, following checks on independent forks",
        tuples(t),
        head.bind().height
    ));
    match i {
        1 | 13 | 31 => {
            apply(w, head, vec![income(s, HAC)], "W.lookup", 0);
            if i == 31 {
                assert_eq!(puts(t), [(K, Value::U8(3)), (K, Value::U8(2))]);
                state_is(head, w.c(2), &[(K, Value::U8(2))]);
            } else {
                let next = apply(w, head, vec![witness, income(s, HAC)], "-", HAC as i64);
                assert_eq!(zbal(&next, s), zbal(head, s) - HAC);
            }
        }
        2 => {
            let next = apply(w, head, vec![pay(b, 3 * HAC)], "-", -3 * (HAC as i64));
            assert_eq!(zbal(&next, b), 3 * HAC);
        }
        8 | 9 => {
            w.status(head, &[]);
            assert_eq!(t.frames.len(), usize::from(i == 9));
            if i == 9 {
                assert_eq!(puts(t), [(K, Value::U8(1))]);
                assert_eq!(asset_balance(head, a, 1025), 9);
                assert_eq!(asset_balance(head, b, 1025), 0);
            } else {
                let sender = functions(
                    image(vec![(55, bc![END]), (65, bc![END])]),
                    vec![user(55, vec![], None, bc![END])],
                );
                let receiver = image(vec![(65, bc![END])]);
                let start = w.setup(&[sender, receiver], &[w.setup_tx(0, vec![pay(a, 9 * HAC)])]);
                let next = apply(
                    w,
                    &start,
                    vec![one(vec![transfer(a, b, 3 * HAC), pay(w.o, HAC)])],
                    "-",
                    0,
                );
                assert_eq!(
                    (zbal(&next, a), zbal(&next, b), zbal(&next, w.o)),
                    (6 * HAC, 3 * HAC, 0)
                );
                note(
                    "Independent deployment with the reserved Permit alongside the ordinary namesake.",
                );
            }
        }
        10 => {
            assert_eq!(t.frames.len(), 1);
            assert_eq!(zbal(head, s), 9 * HAC);
            let receiver = image(vec![(65, bc![END])]);
            let deploy = Act::ContractDeploy(vmwire::contract::ContractDeploy {
                protocol_cost: zhu((receiver.size() as u64 + 64) * 5_000_000),
                nonce: 2u32.into(),
                contract: receiver,
                marks: Default::default(),
                construct_argv: Default::default(),
            });
            let made = apply(w, head, vec![deploy], "-", 0);
            let paid = apply(w, &made, vec![witness, transfer(s, b, 3 * HAC)], "-", 0);
            assert_eq!((zbal(&paid, s), zbal(&paid, b)), (6 * HAC, 3 * HAC));
            note("Signed deployment of B, then re-present W and retry the original transfer.");
        }
        11 => {
            let funded = apply(w, head, vec![pay(s, HAC)], "-", -(HAC as i64));
            apply(w, &funded, vec![transfer(s, b, 3 * HAC)], "W.lookup", 0);
        }
        12 => assert_eq!(zbal(head, a), 9 * HAC),
        17 => {
            let next = apply(w, head, vec![witness, transfer(s, b, 3 * HAC)], "-", 0);
            assert_eq!(zbal(&next, b), 3 * HAC);
            assert_eq!(zbal(&next, s), 6 * HAC);
        }
        18 => {
            assert_eq!(reps.len(), 2);
            assert_eq!(reps[0].frames.len(), 1);
            assert!(reps[1].frames.is_empty());
            assert_eq!(zbal(head, s), 9 * HAC);
        }
        19 => {
            apply(
                w,
                head,
                vec![sibling(true, true).1, pay(w.o, HAC)],
                "-",
                -(HAC as i64),
            );
        }
        20 => {
            let (address, correct) = sibling(false, false);
            assert_eq!(s, address);
            let next = apply(w, head, vec![correct, income(s, HAC)], "-", HAC as i64);
            assert_eq!(zbal(&next, s), 8 * HAC);
        }
        22 | 23 | 24 => {
            if i == 23 {
                assert_eq!(zbal(head, s), 9 * HAC);
            }
            if i == 22 || i == 24 {
                let Act::P2SHScriptProve(req) = &mut witness else {
                    unreachable!()
                };
                req.argvkey = BytesW2::from(vec![0xaa; if i == 22 { 1280 } else { 1 }]).unwrap();
            }
            if i == 24 {
                assert_eq!(t.frames[0].returned, Some(Value::Bool(true)));
                let next = apply(w, head, vec![witness, income(s, HAC)], "-", HAC as i64);
                assert_eq!(zbal(&next, s), 8 * HAC);
            } else {
                apply(
                    w,
                    head,
                    vec![witness, one(vec![pay(w.o, HAC)])],
                    "-",
                    -(HAC as i64),
                );
            }
        }
        25 => {
            let returns = t
                .frames
                .iter()
                .map(|f| f.returned.clone().unwrap())
                .collect::<Vec<_>>();
            assert_eq!(
                returns,
                [
                    Value::Bool(false),
                    Value::U128(0),
                    Value::Address(Address::default()),
                    Value::Bytes(vec![])
                ]
            );
            spend(w, head, b, 2 * HAC);
        }
        26 => {
            assert_eq!(t.frames.len(), 1);
            assert_eq!(puts(t), [(K, Value::U8(1))]);
        }
        27 | 28 => {
            assert_eq!(asset_balance(head, a, 1025), 9);
            assert_eq!(asset_balance(head, b, 1025), 0);
            assert_eq!(t.frames.len(), 2);
            state_is(head, w.c(2), &[]);
            assert_eq!(t.cost[3], if i == 27 { 80 } else { 40 });
            if i == 27 {
                assert_eq!(puts(t), [(K, Value::U8(1)), (K, Value::U8(2))]);
            } else {
                let sender = image(vec![(58, bc![END])]);
                let receiver = image(vec![(68, bc![PTRUE, RET])]);
                let start = w.setup(&[sender, receiver], &[issue(w, a, 1025, 9)]);
                let select = one(vec![asset(a, b), pay(w.o, HAC)]);
                let next = apply(w, &start, vec![select], "-", -(HAC as i64));
                assert_eq!(
                    (asset_balance(&next, a, 1025), asset_balance(&next, b, 1025)),
                    (9, 0)
                );
                assert_eq!(zbal(&next, w.o), HAC);
                note("An independent Payable returning Bool true permits the fallback.");
            }
        }
        29 => {
            assert!(matches!(t.frames[0].returned, Some(Value::Tuple(_))));
            let (zero, proof) = proof(&bc![PBUF, 2, 0, 0, RET], 0xaa);
            let funded = apply(w, head, vec![pay(zero, 9 * HAC)], "-", -9 * HAC as i64);
            let next = apply(
                w,
                &funded,
                vec![proof, one(vec![income(zero, 3 * HAC), pay(w.o, HAC)])],
                "-",
                3 * HAC as i64,
            );
            assert_eq!((zbal(&next, zero), zbal(&next, w.o)), (6 * HAC, 0));
            note("All-zero Bytes on a freshly funded lock approve the first arm.");
        }
        30 | 52 => {
            assert_eq!((zbal(head, w.o), zbal(head, b)), (0, 0));
            assert_eq!(t.frames.len(), if i == 52 { 2 } else { 1 });
            if i == 52 {
                assert_eq!(t.cost[3], 40);
                assert_eq!(ctl(t, 1).count(), 1);
            }
        }
        32 => {
            assert_eq!(calls(1), 1);
            assert_eq!(calls(14), 1);
            assert_eq!(puts(t), [(K, Value::U8(1))]);
            assert_eq!(tuples(t), [hac(b, 3), hac(a, 3)]);
        }
        33 => {
            assert_eq!(tuples(t), [hac(b, 3), hac(a, 3), hac(u, 2)]);
            assert_eq!(calls(14), 2);
            let order = t.frames[0]
                .sites
                .iter()
                .map(|s| s.ordinal)
                .collect::<Vec<_>>();
            let write = sites(t, SPUT as u8).next().unwrap().1.ordinal;
            let read = sites(t, SGET as u8).next().unwrap().1.ordinal;
            assert!(order[0] < write && write < order[1] && order[1] < read);
            assert_eq!(reads(t), [(K, Value::U8(1))]);
            spend(w, head, b, HAC);
        }
        34..=36 => {
            assert!(!t.error.as_ref().unwrap().msg.contains("OutOfCallDepth"));
            assert_eq!(t.frames.len(), if i == 35 { 1 } else { 2 });
            assert_eq!((zbal(head, b), zbal(head, u)), (0, 0));
            let target = if i == 36 { b } else { u };
            let amount = if i == 36 { 3 * HAC } else { HAC };
            let next = apply(w, head, vec![mv(target, amount)], "-", -(amount as i64));
            assert_eq!(zbal(&next, target), amount);
        }
        37 => {
            let tx = w.tx(
                99,
                23,
                None,
                vec![maincall([send(a, u, HAC), bc![END]].concat())],
            );
            let (next, reports) = w.run(head, &[tx], &[Bill::subtotal("-", 0)]);
            assert_eq!(reports[0].frames.len(), 2);
            assert_eq!(tuples(&reports[0]), [hac(u, 1)]);
            assert_eq!((zbal(&next, a), zbal(&next, u)), (8 * HAC, HAC));
            note("At one active entry, Main can request A to U and run Permit.");
        }
        38 => {
            assert_eq!(tuples(t), [hac(u, 3)]);
            assert_eq!(
                sites(t, ACTVIEW as u8)
                    .filter(|(f, s)| f.code[s.pc + 1] == 9)
                    .map(|(_, s)| reply(s))
                    .collect::<Vec<_>>(),
                [Some(&Value::Bool(true))]
            );
            spend(w, head, b, 3 * HAC);
        }
        39 => {
            assert_eq!(t.frames.len(), 1);
            assert_eq!(calls(14), 1);
            let (next, _) = correct_signature(
                w,
                head,
                vec![maincall([send(u, b, 3 * HAC), bc![END]].concat())],
                0,
            );
            assert_eq!((zbal(&next, u), zbal(&next, b)), (6 * HAC, 3 * HAC));
        }
        40 => {
            assert_eq!(sig(t), [Some(Value::U8(1))]);
            let (next, logs) =
                correct_signature(w, head, vec![witness, income(s, 3 * HAC)], 3 * (HAC as i64));
            assert_eq!(sig(&logs[0]), [Some(Value::U8(2))]);
            assert_eq!(zbal(&next, s), 6 * HAC);
        }
        41 => assert_eq!(reads(t), [(K, Value::U8(7))]),
        42 | 43 => {
            assert_eq!(t.frames.len(), if i == 42 { 1 } else { 2 });
            assert_eq!(zbal(head, s), 9 * HAC);
            w.status(head, &[]);
            if i == 43 {
                assert_eq!(puts(t), [(K, Value::U8(7))]);
            }
        }
        44 => {
            assert_eq!(t.frames.len(), 2);
            let receiver = functions(
                image(vec![(65, bc![PNIL, CALLSELF, 0, 0, 0, 2, POP, END])]),
                vec![user(2, vec![], None, bc![PU8, K, SGET, TNIL, AST, END])],
            );
            let start = w.setup(&[image(vec![]), receiver], &[]);
            let next = apply(w, &start, vec![pay(b, 3 * HAC)], "-", -3 * HAC as i64);
            assert_eq!(zbal(&next, b), 3 * HAC);
            state_is(&next, w.c(2), &[]);
            note("A second deployment keeps the read local and can receive.");
        }
        45 | 46 | 47 => {
            assert_eq!(zbal(head, b), if i == 46 { 0 } else { 3 * HAC });
            if i == 46 {
                assert_eq!(t.frames.len(), 1);
                let mut reversed = image(vec![]);
                reversed.inherit = ContractAddrListW1::from(vec![w.c(2)]).unwrap();
                let deploy = Act::ContractDeploy(vmwire::contract::ContractDeploy {
                    protocol_cost: zhu((reversed.size() as u64 + 64) * 5_000_000),
                    nonce: 4u32.into(),
                    contract: reversed,
                    marks: Default::default(),
                    construct_argv: Default::default(),
                });
                let made = apply(w, head, vec![deploy], "-", 0);
                let paid = apply(
                    w,
                    &made,
                    vec![one(vec![pay(w.a(4), 3 * HAC), pay(w.o, HAC)])],
                    "-",
                    -3 * (HAC as i64),
                );
                assert_eq!(zbal(&paid, w.a(4)), 3 * HAC);
                assert_eq!(zbal(&paid, w.o), HAC);
            }
        }
        48 | 49 => {
            assert_eq!(ctl(t, 26).next().and_then(reply), Some(&Value::Bool(true)));
            if i == 48 {
                assert_eq!(ctl(t, 55).next().and_then(reply), Some(&Value::U8(3)));
                let tx = signed(
                    3,
                    &[&w.sponsor],
                    &[w.p, a],
                    zhu(FEE),
                    99,
                    NOW - 9,
                    vec![maincall(bc![PNIL, CALLEXT, 1, 0, 0, 0, 1, POP, END])],
                );
                let (_, traces) = w.run(head, &[tx], &[Bill::subtotal("-", 0)]);
                assert_eq!(
                    intent_id(ctl(&traces[0], 21).next().and_then(reply).unwrap()),
                    1
                );
            } else {
                assert_eq!(zbal(head, a), 9 * HAC);
            }
        }
        50 | 51 => {
            assert_eq!(ctl(t, 1).count(), 2);
            assert_eq!(puts(t).len(), if i == 50 { 2 } else { 1 });
            if i == 51 {
                apply(w, head, vec![transfer(b, w.o, 2 * HAC + 1)], "FUND", 0);
                spend(w, head, b, 2 * HAC);
            }
        }
        _ => unreachable!(),
    }
}
