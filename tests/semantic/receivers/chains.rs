//! CHAIN. Revision order, transfer authorization, main reentry and inherited
//! finalization. Actual update and payment are separate signed transactions.
use super::*;
use vmwire::rt::Bytecode::*;
const K: u8 = b'k';
const D: u8 = b'd';
const P: u8 = b'p';
fn tail(site: &str, variant: &str) -> Vec<u8> {
    if variant == format!("{site}.true") {
        bc![PTRUE, RET]
    } else if variant == format!("{site}.one") {
        bc![P1, RET]
    } else {
        bc![END]
    }
}
fn read_method() -> ContractUserFunc {
    user(9, vec![ValueTy::Bytes], None, bc![SGET, RET])
}
fn run(w: &World, r: &Row) {
    let (timing, script, via_main, v) = (r[1], r[2] == "S", r[3] == "MAIN", r[4]);
    let (a, b) = (w.a(3), w.a(4));
    let script_check = [
        require_item(0, address_literal(b)),
        require_item(1, literal(&zhu(3 * HAC).encode())),
        bc![PFALSE, RET],
    ]
    .concat();
    let child = [inline(w.o, HAC), bc![END]].concat();
    let mut script_lock = verify_lock(b, 3 * HAC);
    script_lock.extend(bc![
        DUP, P2, ITEMGET, SWAP, P3, ITEMGET, P2, PACKTUPLE, CALL, 5, 0, 0, 0, 0, 1, NOT, AST
    ]);
    script_lock.extend(tail("auth", v));
    let (s, witness) = proof_with(&script_lock, &[w.c(1)], 0xaa);
    let x = if script { s } else { a };
    let store = bc![PBUF, 1, K, SWAP, SPUT, END];
    let l = functions(
        image(vec![(0, bc![PBUF, 1, K, PU8, 77, SPUT, END])]),
        vec![
            user(
                1,
                vec![ValueTy::Address, ValueTy::Bytes],
                Some(ValueTy::Bool),
                script_check,
            ),
            user(2, vec![ValueTy::U8], None, store.clone()),
            user(3, vec![], None, child.clone()),
            user(4, vec![], None, bc![END]),
            read_method(),
        ],
    );
    let qb = [bc![PBUF, 1, D, PBUF, 1, K, SGET, SPUT], tail("B.defer", v)].concat();
    let q_parent = functions(
        image(vec![
            (0, bc![PBUF, 1, D, PU8, 88, SPUT, END]),
            (50, qb.clone()),
        ]),
        vec![read_method()],
    );
    let checks = || {
        [
            q(x),
            u64_literal(6 * HAC),
            bc![EQ, AST],
            q(b),
            u64_literal(3 * HAC),
            bc![EQ, AST],
        ]
        .concat()
    };
    let permit = [
        require_item(0, address_literal(b)),
        require_item(1, literal(&zhu(3 * HAC).encode())),
        checks(),
        bc![PBUF, 1, P, PU8, 7, SPUT, PNIL, NTCTL, 1, POP],
        tail("auth", v),
    ]
    .concat();
    let ad = [bc![PBUF, 1, D, PU8, 33, SPUT], tail("A.defer", v)].concat();
    let actor = functions(
        image(vec![(50, ad.clone()), (55, permit.clone()), (65, bc![END])]),
        vec![read_method()],
    );
    let pay_body = |value: u8| {
        let mut body = [
            require_item(0, address_literal(x)),
            require_item(1, literal(&zhu(3 * HAC).encode())),
            checks(),
            bc![PU8, value, CALL, 5, 0, 0, 0, 0, 2, POP, PNIL, NTCTL, 1, POP],
        ]
        .concat();
        if v == "pay.ext" {
            body.extend(bc![PNIL, CALLEXTVIEW, 0, 0, 0, 0, 4, POP]);
        }
        if v == "pay.action" {
            body.extend(inline(w.o, HAC));
        }
        body.extend(tail("pay", v));
        body
    };
    let change = bc![PNIL, POP, END];
    let mut receiver = functions(
        image(vec![(0, bc![END]), (1, change.clone()), (65, pay_body(11))]),
        vec![read_method()],
    );
    receiver.library = ContractAddrListW1::from(vec![w.c(1)]).unwrap();
    receiver.inherit = ContractAddrListW1::from(vec![w.c(2)]).unwrap();
    let before = w.setup_at(
        &[l, q_parent, actor, receiver.clone()],
        &[w.setup_tx(0, vec![pay(x, 9 * HAC)])],
        H - 1 - u64::from(timing == "U|T"),
    );
    let start = fund(&before, w.p, 100 * HAC);
    state_is(&start, w.c(1), &[(K, Value::U8(77))]);
    state_is(&start, w.c(2), &[(D, Value::U8(88))]);
    for n in [3, 4] {
        state_is(&start, w.c(n), &[]);
    }
    let edit_action = edit(b, 1, vec![(65, pay_body(22))], vec![]);
    let u = w.tx(99, 0, None, vec![edit_action.clone()]);
    let mut actions = vec![];
    if script {
        actions.push(witness);
    }
    let mut main = send(x, b, 3 * HAC);
    if v == "main.child.action" {
        main.extend(bc![PNIL, CALLEXT, 1, 0, 0, 0, 3, POP]);
    }
    main.extend(tail("main", v));
    let first = if via_main {
        maincall(main.clone())
    } else {
        transfer(x, b, 3 * HAC)
    };
    actions.push(one(vec![first, pay(w.o, 11)]));
    let tx = signed(
        3,
        &[&w.sponsor],
        &[w.p, w.v],
        zhu(FEE),
        99,
        NOW - 29,
        actions,
    );
    let upgrade = Bill::subtotal("-", 0);
    let stop = match r[7] {
        "U8(1) entry Fault" => "code.1",
        "Deferred Fault" if v == "B.defer.one" => "code.1",
        "Deferred Fault" => "D.true",
        "ActDisabled" | "CallInAbst" => r[7],
        _ => "-",
    };
    let mut payment = Bill::subtotal(stop, -(num(r[11]) as i64)).selected(if r[11] == "11" {
        "02"
    } else {
        "01"
    });
    assert_eq!(payment.accept(), r[5] == "ACCEPT");
    payment.cost[3] = num(r[23]) as i64;
    let checkpoints = matches!(r[0], "CHAIN-038" | "CHAIN-043" | "CHAIN-044" | "CHAIN-131")
        .then(|| checkpoints::capture(w, &start, &u, &tx, timing == "U|T"));
    let (head, t, approval) = match timing {
        "U/T" => {
            let (h, mut reports) = w.run(&start, &[u, tx], &[upgrade, payment]);
            (h, reports.pop().unwrap(), reports.pop())
        }
        "T/U" => {
            let mut bills = vec![payment];
            if payment.accept() {
                bills.push(upgrade);
            }
            let (h, mut reports) = w.run(&start, &[tx, u], &bills);
            (h, reports.remove(0), reports.pop())
        }
        "U|T" => {
            let (prior, mut approvals) = w.run(&start, &[u], &[upgrade]);
            let (h, mut reports) = w.run(&prior, &[tx], &[payment]);
            (h, reports.pop().unwrap(), approvals.pop())
        }
        _ => unreachable!(),
    };
    assert_eq!(80 * u64::from(approval.is_some()), num(r[24]));
    if let Some(g) = approval {
        assert_eq!(g.frames[0].code, change);
        assert!(g.cost[0] >= 80);
    }
    if r[8] == "1" {
        merge(&mut receiver, &edit_action);
    }
    check_image(&head, w.c(4), &receiver);
    assert_eq!(
        [x, b, w.o].map(|a| zbal(&head, a)),
        [num(r[9]) * HAC, num(r[10]) * HAC, num(r[11])]
    );
    let entry = |key: u8, k: usize| {
        if r[k] == "∅" {
            None
        } else {
            Some((key, Value::U8(num(r[k]) as u8)))
        }
    };
    let bs = vec![entry(K, 12), entry(D, 13)]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>();
    let as_ = vec![entry(P, 14), entry(D, 15)]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>();
    state_is(&head, w.c(1), &[(K, Value::U8(77))]);
    state_is(&head, w.c(2), &[(D, Value::U8(88))]);
    state_is(&head, w.c(3), &as_);
    state_is(&head, w.c(4), &bs);
    let count = |body: &Vec<u8>| t.frames.iter().filter(|f| &f.code == body).count() as u64;
    let tag = if timing == "T/U" { 11 } else { 22 };
    let current = pay_body(tag);
    assert_eq!(count(&main), num(r[19]));
    assert_eq!(count(&script_lock), num(r[20]));
    if script {
        proof_fields(
            t.frames.iter().find(|f| f.code == script_lock).unwrap(),
            b,
            3 * HAC,
        );
    }
    let hooks = count(&permit) + count(&current) + count(&qb) + count(&ad);
    assert_eq!(hooks, num(r[21]));
    assert_eq!(count(&store), count(&current));
    assert_eq!(count(&child), u64::from(v == "main.child.action"));
    assert_eq!(
        48 * count(&main) + 64 * count(&script_lock) + 80 * hooks,
        num(r[22])
    );
    assert!(t.cost[0] >= num(r[22]) as i64);
    assert_eq!(num(r[16]) * 40, num(r[23]));
    assert_eq!(ctl(&t, 1).count() as u64, count(&permit) + count(&current));
    let mut local = vec![];
    for (body, key, value) in [
        (&permit, P, 7),
        (&current, K, tag),
        (&qb, D, tag),
        (&ad, D, 33),
    ] {
        if count(body) > 0 {
            local.push((key, Value::U8(value)));
        }
    }
    assert_eq!(puts(&t), local);
    if let Some(points) = checkpoints {
        checkpoints::check(w, r[0], points, &head, &t);
    }
    note(format!(
        "revision used {}, provisional {local:?}, reached {hooks} reserved entries",
        u8::from(tag == 22)
    ));
    let mut code = vec![];
    let mut expected = vec![];
    for (index, keys, status) in [
        (1, vec![K], vec![(K, Value::U8(77))]),
        (2, vec![D], vec![(D, Value::U8(88))]),
        (3, vec![P, D], as_),
        (4, vec![K, D], bs),
    ] {
        for key in keys {
            code.extend(bc![PBUF, 1, key, CALLEXTVIEW, index, 0, 0, 0, 9, POP]);
            let read = status
                .iter()
                .find(|(k, _)| *k == key)
                .map_or(Value::Nil, |(_, v)| v.clone());
            expected.push((key, read));
        }
    }
    code.push(END as u8);
    let probe = signed(
        3,
        &[&w.sponsor],
        &[w.p, w.v, w.a(2), a, b],
        zhu(FEE),
        99,
        NOW - 3,
        vec![maincall(code)],
    );
    let (_, reports) = w.run(&head, &[probe], &[Bill::subtotal("-", 0)]);
    assert_eq!(reads(&reports[0]), expected);
    if script {
        w.run(
            &head,
            &[w.tx(99, 10, None, vec![transfer(s, b, HAC)])],
            &[Bill::subtotal("W.lookup", 0)],
        );
    }
}
#[test]
fn chains_upgrade_order() {
    let w = World::new("chain");
    let rows = table(include_str!("../../../semantics/hvm/chains.tsv"));
    assert_eq!(rows.len(), 132);
    for r in rows {
        verify(r[0], "BLOCK", || run(&w, &r));
    }
    finish();
}
