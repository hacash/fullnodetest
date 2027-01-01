//! CBK. Reused witnesses, hook owners and deferred registrations.
use super::*;
use vmwire::rt::Bytecode::*;

fn quantities(r: &Row, i: usize) -> [u64; 6] {
    let mut s = r[12]
        .split("E(")
        .nth(i + 1)
        .unwrap()
        .split(')')
        .next()
        .unwrap()
        .split(',');
    std::array::from_fn(|_| num(s.next().unwrap()))
}
fn check_entries(r: &Row, i: usize, t: &Report) {
    let [m, w, h, d, a, j] = quantities(r, i);
    let n = |width| {
        t.frames
            .iter()
            .filter(|f| matches!(f.initial.as_slice(),[Value::Tuple(v)] if v.len()==width))
            .count() as u64
    };
    let main = t.frames.iter().filter(|f| f.initial.is_empty()).count() as u64;
    assert_eq!(n(5), w, "lock calls");
    assert_eq!(main, m, "Main calls");
    let hooks = n(2) + u64::from(r[0] == "CBK-055");
    assert_eq!(hooks, h, "hook calls");
    assert_eq!(sites(t, ACTION as u8).count() as u64, a);
    assert_eq!(t.cost[3], (40 * j) as i64);
    assert!(t.cost[0] >= (48 * m + 64 * w + 80 * (h + d) + 49 * a) as i64);
    assert!(t.cost[1] >= (6 * a) as i64);
}
fn batch(w: &World, r: &Row) {
    if matches!(r[0], "CBK-059" | "CBK-060") {
        controls::side("CBK-R08", r[0] == "CBK-060");
    }
    let p = at(r[7], "(") as usize;
    let n = at(r[7], ",") as usize;
    let b = drain::Batch::new(w, p, n);
    let actions = if r[7].starts_with("Batch") {
        vec![b.action()]
    } else {
        b.direct()
    };
    let stop = if n == 129 {
        "IntentCreationLimit"
    } else if r[8] == "REJECT" {
        "C"
    } else {
        "-"
    };
    let lp = if n == 129 { b.lp - 33 } else { b.lp };
    let bill = Bill {
        cost: [
            at(r[12], " C") as i64,
            (at(r[12], "resource ") + lp) as i64,
            0,
            0,
        ],
        delta: 0,
        bitmap: "-",
        stop,
    };
    let (head, logs) = w.run(&b.start, &[w.tx(99, 0, None, actions)], &[bill]);
    b.check(&head, u64::from(bill.accept()));
    let log = &logs[0];
    assert_eq!(ctl(log, 21).count(), n);
    assert_eq!(ctl(log, 1).count(), if n == 129 { 129 } else { 2 * p + n });
    let ends = log.frames.iter().filter(|f| f.code == bc![END]).count();
    let count = match r[0] {
        "CBK-062" => 145,
        "CBK-065" => 0,
        _ => 2 * p + n,
    };
    assert_eq!(ends, count);
    if matches!(r[0], "CBK-059" | "CBK-060") {
        let batch = r[0] == "CBK-059";
        assert_eq!((p, n, count), (8, 128, 144));
        assert_eq!(
            ctl(log, 21)
                .map(|call| intent_id(reply(call).unwrap()))
                .collect::<Vec<_>>(),
            (1..=128).collect::<Vec<_>>()
        );
        assert_eq!(ctl(log, 1).filter(|s| s.resumed.is_some()).count(), 144);
        let demand = 360 * 8 + 115 * 128 + if batch { 441 } else { 0 };
        let unpaid = demand - log.cost[0];
        assert_eq!(unpaid, if batch { 80 } else { 0 });
        let complete = count - (unpaid / 80) as usize;
        assert_eq!(complete, if batch { 143 } else { 144 });
        assert_eq!(log.frames.last().unwrap().code, bc![END]);
        note(format!(
            "144 END frames, {complete} bases settled, C demand {demand}, unpaid {unpaid}."
        ));
    }
    // Replenishment is a separate signed transaction with its own gas meter.
    if bill.accept() {
        let refill = w.tx(99, 8, None, b.pairs.iter().map(|p| pay(p.0, HAC)).collect());
        let probe = w.tx(99, 9, None, b.direct());
        let after = w.chain.block(&head, &[refill, probe]).unwrap();
        assert_eq!(zbal(&after, w.a(2)), 2 * HAC);
    } else {
        let retry = match r[0] {
            "CBK-059" => drain::Batch::new(w, p, n),
            "CBK-062" => drain::Batch::new(w, p, 125),
            _ => drain::Batch::new(w, p, n - 1),
        };
        let probe = w.tx(
            99,
            9,
            None,
            if matches!(r[0], "CBK-059" | "CBK-062") {
                retry.direct()
            } else {
                vec![retry.action()]
            },
        );
        let after = w.chain.block(&retry.start, &[probe]).unwrap();
        retry.check(&after, p as u64);
    }
}
fn proofs(w: &World, r: &Row, id: u64) {
    let list: Vec<_> = (1..=129)
        .map(|i| proof(&bc![PBUF, 1, i, POP, END], 0xaa))
        .collect();
    let s = list[0].0;
    let head = w.setup(
        &[image(vec![(65, bc![END])])],
        &[w.setup_tx(0, vec![pay(s, 9 * HAC)])],
    );
    let start = fund(&head, w.p, 100 * HAC);
    let mut acts: Vec<_> = list.iter().take(128).map(|p| p.1.clone()).collect();
    let m = maincall([send(s, w.v, HAC), send(s, w.v, 2 * HAC), bc![END]].concat());
    acts.push(m);
    if id != 51 {
        acts.push(list[if id == 52 { 128 } else { 0 }].1.clone());
    }
    let stop = if id == 51 { "-" } else { "W.cap" };
    let (after, reports) = w.run(
        &start,
        &[w.tx(99, 0, None, acts)],
        &[Bill::subtotal(stop, 0)],
    );
    check_entries(r, 0, &reports[0]);
    assert_eq!(zbal(&after, w.v), if id == 51 { 3 * HAC } else { 0 });
    let mut retry = vec![list[128].1.clone()];
    if id == 53 {
        retry = list.iter().take(127).map(|s| s.1.clone()).collect();
        retry.push(list[0].1.clone());
        w.run(
            &after,
            &[w.tx(99, 1, None, retry)],
            &[Bill::subtotal("W.duplicate", 0)],
        );
    } else {
        let funding = if id == 52 {
            let original = list
                .iter()
                .take(128)
                .map(|p| p.1.clone())
                .chain([maincall(
                    [send(s, w.v, HAC), send(s, w.v, 2 * HAC), bc![END]].concat(),
                )])
                .collect();
            w.run(
                &after,
                &[w.tx(99, 2, None, original)],
                &[Bill::subtotal("-", 0)],
            )
            .0
        } else {
            after.clone()
        };
        let next = w
            .run(
                &funding,
                &[w.tx(99, 1, None, retry)],
                &[Bill::subtotal("-", 0)],
            )
            .0;
        assert_eq!(zbal(&next, w.v), 3 * HAC);
        if id == 51 {
            let pay = || transfer(s, w.v, HAC);
            let wrong = w.tx(99, 3, None, vec![list[128].1.clone(), pay()]);
            w.run(&after, &[wrong], &[Bill::subtotal("W.lookup", 0)]);
            let full = w.tx(
                99,
                4,
                None,
                vec![list[128].1.clone(), list[0].1.clone(), pay()],
            );
            let (done, _) = w.run(&after, &[full], &[Bill::subtotal("-", 0)]);
            assert_eq!(zbal(&done, w.v), 4 * HAC);
        }
    }
}
fn cache(w: &World, r: &Row, id: u64) {
    let p = if id == 56 { 9 } else { 10 };
    let (s, proof) = proof(&bc![END], 0xaa);
    let mut imgs = vec![];
    let mut setup = vec![pay(s, 9 * HAC)];
    let mut load = vec![];
    for i in 0..p {
        let (x, y) = (w.a(2 * i + 1), w.a(2 * i + 2));
        imgs.push(image(vec![(55, bc![END]), (65, bc![END])]));
        imgs.push(if i == 0 {
            image(vec![
                (50, bc![PU8, b'd', P1, SPUT, END]),
                (65, bc![PNIL, NTCTL, 1, POP, END]),
            ])
        } else {
            image(vec![(65, bc![END])])
        });
        setup.push(pay(x, HAC));
        load.extend(send(x, y, HAC));
    }
    load.extend(bc![PTRUE, RET]);
    let z = w.a(2 * p + 1);
    let zz = w.a(2 * p + 2);
    imgs.extend([image(vec![(65, bc![END])]), image(vec![(65, bc![END])])]);
    let start = fund(&w.setup(&imgs, &[w.setup_tx(0, setup)]), w.p, 100 * HAC);
    let mut next = match id {
        54 => send(s, w.a(2), 2 * HAC),
        55 => send(s, z, 2 * HAC),
        _ => [
            send(s, z, HAC),
            send(s, zz, 2 * HAC),
            send(s, w.a(2), 3 * HAC),
        ]
        .concat(),
    };
    next.extend(bc![END]);
    let stop = if id == 55 { "OutOfLoadContract" } else { "-" };
    let tx = w.tx(
        99,
        0,
        None,
        vec![proof, one(vec![maincall(load), maincall(next)])],
    );
    let (after, reports) = w.run(&start, &[tx], &[Bill::subtotal(stop, 0).selected("02")]);
    check_entries(r, 0, &reports[0]);
    for i in 0..p {
        assert_eq!(zbal(&after, w.a(2 * i + 1)), HAC);
        let payment = if i != 0 || id == 55 {
            0
        } else if id == 54 {
            2
        } else {
            3
        };
        assert_eq!(zbal(&after, w.a(2 * i + 2)), payment * HAC);
    }
    assert_eq!(
        zbal(&after, s),
        if id == 55 {
            9
        } else if id == 54 {
            7
        } else {
            3
        } * HAC
    );
    if id == 56 {
        assert_eq!(zbal(&after, z), HAC);
        assert_eq!(zbal(&after, zz), 2 * HAC);
    }
    if id != 55 {
        state_is(&after, w.c(2), &[(b'd', Value::U8(1))]);
    }
}
#[test]
fn cbk_capacity() {
    let w = World::new("cbk-capacity");
    for r in cases("CBK").into_iter().skip(50) {
        verify(r[0], "BLOCK", || {
            let i = at(r[0], "CBK-");
            match i {
                51..=53 => proofs(&w, &r, i),
                54..=56 => cache(&w, &r, i),
                _ => batch(&w, &r),
            }
        })
    }
    finish();
}

const K: u8 = b'k';
const X: u8 = b'x';
const Y: u8 = b'y';
const Z: u8 = b'z';
const V: u8 = b'v';
const D: u8 = b'd';
const R: u8 = b'r';

fn count_image(sum: bool) -> (Vec<u8>, ContractSto) {
    let mut read = bc![PU8, K, SGET];
    read.extend(zero_if_absent());
    let mut body = digit(1);
    body.extend(read.clone());
    body.extend(bc![ADD, PU8, K, SWAP, SPUT, END]);
    let mut recv = image(vec![(65, body)]);
    let mut lock = digit(3);
    if sum {
        read.extend(bc![RET]);
        recv = functions(recv, vec![user(1, vec![], Some(ValueTy::U8), read)]);
        lock.extend(bc![PNIL, CALLEXTVIEW, 0, 0, 0, 0, 1, P1, ADD, NEQ, RET]);
    } else {
        lock.extend(bc![PU8, K, MGET]);
        lock.extend(zero_if_absent());
        lock.extend(bc![P1, ADD, DUP, PU8, K, SWAP, MPUT, NEQ, RET]);
    }
    (lock, recv)
}
fn inherited(w: &World, repeat: bool) -> Vec<ContractSto> {
    let mut help = bc![PU8, V, SGET];
    help.extend(zero_if_absent());
    help.extend(bc![PU8, 10, MUL, ADD, PU8, V, SWAP, SPUT]);
    for (rd, wr) in [(GGET, GPUT), (MGET, MPUT)] {
        help.extend(bc![PU8, K, rd]);
        help.extend(zero_if_absent());
        help.extend(bc![P1, ADD, DUP, PU8, K, SWAP, wr]);
        if rd == GGET {
            help.extend(bc![POP]);
        }
    }
    help.extend(bc![RET]);
    let lib = functions(
        image(vec![]),
        vec![user(1, vec![ValueTy::U8], Some(ValueTy::U8), help)],
    );
    let mut permit = digit(1);
    permit.extend(bc![CALL, 5, 0, 0, 0, 0, 1]);
    if !repeat {
        permit.extend(bc![P1, NEQ, BRS, 4]);
    }
    permit.extend(bc![PNIL, NTCTL, 1, POP, END]);
    let payable = [
        item(0),
        address_literal(addr(&w.n)),
        bc![NEQ, BRS, 1, END],
        permit.clone(),
    ]
    .concat();
    let d = bc![
        PU8, K, GGET, DUP, PU8, 10, MUL, PU8, K, MGET, ADD, PU8, D, SWAP, SPUT, P1, SUB, PU8, K,
        SWAP, GPUT, END
    ];
    let mut q = image(vec![(50, d), (55, permit), (65, payable)]);
    q.library = ContractAddrListW1::from(vec![w.c(1)]).unwrap();
    let mut sub = image(vec![]);
    sub.inherit = ContractAddrListW1::from(vec![w.c(2), w.c(1)]).unwrap();
    vec![lib, q, sub.clone(), sub]
}
fn bindings(i: u64, follow: bool) -> (Vec<u8>, ContractSto, ContractSto) {
    let cur = bc![PNIL, NTCTL, 2, POP];
    let nil = bc![PNIL, NTCTL, 1, POP];
    let empty = bc![PNIL, NTCTL, 23, POP];
    let mut lock = vec![];
    if matches!(i, 18 | 19) {
        lock.extend(bc![PNIL, NTCTL, 26, AST]);
    }
    if i == 18 {
        lock.extend(empty.clone());
    }
    lock.extend(bc![END]);
    let mut a = match i {
        16 if follow => [
            when_amount(1, 1, cur.clone()),
            when_amount(1, 2, cur.clone()),
            when_amount(1, 3, nil.clone()),
        ]
        .concat(),
        16 | 19 => cur.clone(),
        17 | 18 => [
            when_amount(1, 1, cur.clone()),
            when_amount(1, 2, cur.clone()),
            when_amount(1, 3, nil.clone()),
        ]
        .concat(),
        21 => [
            when_amount(1, 2, bc![PBUF, 1, X, NTCTL, 24, POP]),
            cur.clone(),
        ]
        .concat(),
        23 if follow => [nil.clone(), bc![PBUF, 1, X, NTCTL, 21, NTCTL, 1, POP]].concat(),
        23 => nil.clone(),
        24 => [empty, nil.clone()].concat(),
        _ => vec![],
    };
    let mut b = match i {
        18 | 19 => when_amount(1, 2, cur.clone()),
        20 if follow => [
            when_amount(1, 1, nil.clone()),
            when_amount(1, 2, cur.clone()),
        ]
        .concat(),
        20 | 22 => nil.clone(),
        24 => [
            when_amount(1, 1, cur),
            when_amount(1, 2, [bc![PBUF, 1, X, NTCTL, 29, AST], nil].concat()),
        ]
        .concat(),
        _ => vec![],
    };
    a.extend(bc![END]);
    b.extend(bc![END]);
    let d = if matches!(i, 18 | 24) {
        bc![
            NTENV, 1, POP, PNIL, NTCTL, 26, NOT, BRS, 4, PNIL, NTCTL, 28, POP, END
        ]
    } else {
        bc![PNIL, NTCTL, 26, POP, END]
    };
    let methods = || {
        let mut fs = vec![user(
            1,
            vec![ValueTy::Bytes],
            Some(ValueTy::Handle),
            bc![NTCTL, 21, RET],
        )];
        if i == 23 {
            fs.push(user(
                2,
                vec![],
                None,
                bc![PBUF, 1, X, NTCTL, 21, NTCTL, 1, POP, END],
            ));
        }
        fs
    };
    (
        lock,
        functions(
            image(vec![(50, d.clone()), (55, a), (65, bc![END])]),
            methods(),
        ),
        functions(image(vec![(50, d), (65, b)]), methods()),
    )
}
fn trip(i: u64, follow: bool) -> (ContractSto, ContractSto) {
    let use_x = bc![PBUF, 1, X, NTCTL, 24, POP];
    let mut permit = when_amount(1, 1, open_kind(X, K, 4, true));
    permit.extend(when_amount(1, 3, open_kind(Y, K, 6, true)));
    let mut pay = when_amount(1, 2, open_kind(Z, K, 7, true));
    if i >= 33 {
        permit.extend(when_amount(1, 5, open_kind(Y, K, 9, true)));
        permit.extend(when_amount(
            1,
            6,
            [
                use_x.clone(),
                if follow && i == 36 {
                    bc![PU8, K, NTCTL, 38, POP]
                } else {
                    bc![PNIL, NTCTL, 2, POP]
                },
            ]
            .concat(),
        ));
        permit.extend(when_amount(
            1,
            7,
            [
                use_x.clone(),
                bc![PNIL, NTCTL, 30, POP],
                open_kind(X, K, 2, true),
            ]
            .concat(),
        ));
        pay.extend(when_amount(1, 4, open_kind(Z, K, 8, true)));
    }
    permit.extend(bc![END]);
    pay.extend(bc![END]);
    let receipt = bc![
        PNIL,
        NTCTL,
        28,
        PU8,
        K,
        NTCTL,
        if follow && i == 26 { 38 } else { 41 },
        SPUT
    ];
    let mut da = vec![];
    if matches!(i, 28 | 29) {
        da.extend(bc![PU8, K, MGET]);
        da.extend(zero_if_absent());
        da.extend(bc![P1, ADD, DUP, PU8, K, SWAP, MPUT]);
        if i == 29 {
            da.extend(unless_skip(bc![P2, EQ], use_x.clone()));
        } else {
            da.extend(bc![POP]);
        }
    }
    da.extend(receipt.clone());
    let mut db = receipt;
    if (25..=29).contains(&i) {
        let mut body = use_x;
        match i {
            25 => body.extend(packed_put(K, 9, 52)),
            26 => body.extend(bc![PU8, K, NTCTL, 55, POP]),
            27..=29 => {
                body.extend(bc![PU8, K, NTCTL, 60, POP]);
                if i >= 28 {
                    // Reopening does not push or register the fresh handle.
                    body.extend(bc![
                        PBUF, 1, X, PU8, K, PU8, 9, P2, PACKLIST, P2, PACKTUPLE, NTCTL, 22, POP
                    ]);
                }
            }
            _ => unreachable!(),
        }
        body.extend(bc![PNIL, NTCTL, 25, POP]);
        da.extend(unless_skip(bc![PBUF, 1, Y, NTCTL, 29], body));
    }
    if i == 30 {
        db.extend(bc![PTRUE, RET]);
    } else if i == 32 && !follow {
        db.extend(bc![PNIL, NTCTL, 1, POP, END]);
    } else {
        db.extend(bc![END]);
    }
    if i == 31 && !follow {
        da.extend(bc![PBUF, 1, X, NTCTL, 29, RET]);
    } else {
        da.extend(bc![END]);
    }
    (
        image(vec![(50, da), (55, permit), (65, bc![END])]),
        image(vec![(50, db), (65, pay)]),
    )
}
fn rent(i: u64) -> (Vec<u8>, ContractSto, ContractSto) {
    let mut lock = vec![];
    if i >= 47 {
        lock.extend(when_amount(3, 3, bc![PU8, R, P3, P1, SNEW]));
        lock.extend(when_amount(3, 5, bc![PU8, R, SDEL]));
    }
    lock.extend(bc![END]);
    let mut a = when_amount(1, 4, bc![PNIL, NTCTL, 1, POP]);
    a.extend(bc![END]);
    let mut b = vec![];
    for n in 1..=5 {
        let mut body = if n % 2 == 0 {
            bc![PU8, R, SDEL]
        } else {
            bc![PU8, R, PU8, n, PU8, if n == 5 { 2 } else { 1 }, SNEW]
        };
        if n == 3 || (n == 5 && i != 49) {
            body.extend(bc![PNIL, NTCTL, 1, POP]);
        }
        b.extend(when_amount(1, n, body));
    }
    b.extend(bc![END]);
    let db = match i {
        45 => bc![END],
        46 => bc![PU8, R, SDEL, PTRUE, RET],
        _ => bc![PU8, R, SDEL, END],
    };
    (
        lock,
        image(vec![(50, bc![END]), (55, a), (65, bc![END])]),
        if i == 45 {
            functions(
                image(vec![(50, db), (65, b)]),
                vec![user(1, vec![], None, bc![PU8, R, SSTAT, POP, END])],
            )
        } else {
            image(vec![(50, db), (65, b)])
        },
    )
}

fn history(w: &World, r: &Row, i: u64, follow: bool) {
    if follow {
        note(format!("{} signed continuation: {}", r[0], r[13]));
    }
    if matches!(i, 28 | 29) {
        controls::side("CBK-R04", i == 29);
    }
    let mut libs = vec![];
    let (mut lock, mut images) = (bc![END], vec![]);
    match i {
        1..=9 => {
            let sum = matches!(i, 5 | 6);
            let (l, b) = count_image(sum);
            lock = l;
            images.extend([image(vec![(55, bc![END]), (65, bc![END])]), b]);
            if sum {
                libs.push(w.c(2));
            }
        }
        10..=15 => images = inherited(w, i == 14 && !follow),
        16..=24 => {
            let (l, a, b) = bindings(i, follow);
            lock = l;
            images.extend([a, b]);
        }
        25..=42 => {
            let (a, b) = trip(i, follow);
            images.extend([a, b]);
        }
        _ => {
            let (l, a, b) = rent(i);
            lock = l;
            images.extend([a, b]);
        }
    }
    let (s, proof) = proof_with(&lock, &libs, 0xaa);
    let na = images.len() as u32 - 1;
    let (a, b) = (w.a(na), w.a(na + 1));
    let start = fund(
        &w.setup(
            &images,
            &[w.setup_tx(0, vec![pay(a, 9 * HAC), pay(s, 9 * HAC)])],
        ),
        w.p,
        100 * HAC,
    );
    let f = || pay(w.o, HAC);
    let g = || guard(H + 1, 0);
    let m = |actions: &str| {
        let mut body = vec![];
        for op in actions.trim_end_matches('!').split_whitespace() {
            match op {
                "+Ax" | "+Ay" | "+Bx" | "+By" => body.extend(bc![
                    PBUF,
                    1,
                    op.as_bytes()[2],
                    CALLEXT,
                    if op.as_bytes()[1] == b'A' { 1 } else { 2 },
                    0,
                    0,
                    0,
                    1,
                    NTCTL,
                    23,
                    POP
                ]),
                "-" => body.extend(bc![PNIL, NTCTL, 25, POP]),
                "empty" => body.extend(bc![PNIL, NTCTL, 23, POP]),
                "helper" => body.extend(bc![PNIL, CALLEXT, 1, 0, 0, 0, 2, POP]),
                _ => {
                    let from = match op.as_bytes()[0] {
                        b'S' => s,
                        b'A' => a,
                        b'B' => b,
                        _ => unreachable!(),
                    };
                    let to = if op.starts_with("A>S") {
                        s
                    } else if from == b {
                        a
                    } else {
                        b
                    };
                    let amount = (op.as_bytes().last().unwrap() - b'0') as u64;
                    body.extend(send(from, to, amount * HAC));
                }
            }
        }
        body.extend(if actions.ends_with('!') {
            bc![PTRUE, RET]
        } else {
            bc![END]
        });
        maincall(body)
    };
    let alt = |m| one(vec![m, f()]);
    if follow {
        let tx = |serial, acts| {
            signed(
                3,
                &[&w.sponsor],
                &[w.p, a, b],
                zhu(FEE),
                99,
                NOW - 30 + serial,
                acts,
            )
        };
        let mut acts = if matches!(i, 6 | 14 | 19 | 20 | 23 | 26 | 31 | 32 | 35 | 36 | 38 | 41) {
            vec![proof]
        } else {
            vec![]
        };
        if i >= 33 {
            acts.push(m("A1"));
        }
        let order = match i {
            6 => alt(m("S1 A2 S4")),
            14 => alt(m("S3 B2")),
            16 => alt(m("+Ax A1 +Ay A2 - A3")),
            19 | 20 => alt(m("+Ax A1 +By S2")),
            21 => m("+Ax A1"),
            22 => alt(transfer(a, b, 2 * HAC)),
            23 => alt(m("A1 S2")),
            26 | 31 | 32 => alt(m("A1 S2 A3")),
            35 => {
                acts.push(m("S2"));
                one(vec![m("A3!"), m("A5")])
            }
            36 => one(vec![all(vec![m("A7"), g()]), m("A6")]),
            38 => alt(all(vec![m("A7"), g()])),
            41 => alt(branch(m("S2"), m("A5"), m("S4"))),
            _ => unreachable!(),
        };
        acts.push(order);
        let bill = Bill::subtotal("-", if i == 38 { -(HAC as i64) } else { 0 });
        let (out, reports) = w.run(&start, &[tx(0, acts)], &[bill]);
        let t = &reports[0];
        assert_eq!(zbal(&out, w.o), if i == 38 { HAC } else { 0 });
        let flags = ctl(t, 26).filter_map(reply).cloned().collect::<Vec<_>>();
        use Value::{Bool, U8};
        match i {
            6 => state_is(&out, w.c(2), &[(K, U8(7))]),
            14 => {
                state_is(&out, w.c(3), &[(V, U8(2)), (D, U8(31))]);
                state_is(&out, w.c(4), &[(V, U8(32)), (D, U8(22))]);
            }
            16 => assert_eq!(flags, [Bool(false), Bool(true), Bool(true)]),
            19 => assert_eq!(flags, [Bool(true), Bool(true), Bool(true)]),
            20 | 23 => assert_eq!(flags, [Bool(true), Bool(false)]),
            21 => {
                assert_eq!(flags, [Bool(true)]);
                let (again, logs) = w.run(&out, &[tx(1, vec![m("+Ax A1")])], &[bill]);
                for trace in [t, &logs[0]] {
                    assert_eq!(intent_id(ctl(trace, 21).next().and_then(reply).unwrap()), 1);
                }
                assert_eq!(zbal(&again, b), 2 * HAC);
            }
            22 => assert_eq!(flags, [Bool(false)]),
            26 => {
                assert_eq!(ctl(t, 38).last().and_then(reply), Some(&Value::Nil));
                assert_eq!(
                    ctl(t, 28).last().and_then(reply),
                    Some(&Value::Bytes(vec![X]))
                );
            }
            31 | 32 => {
                state_is(&out, w.c(1), &[(X, U8(4)), (Y, U8(6))]);
                state_is(&out, w.c(2), &[(Z, U8(7))]);
            }
            35 | 41 => {
                state_is(&out, w.c(1), &[(X, U8(4)), (Y, U8(9))]);
                state_is(&out, w.c(2), &[(Z, U8(7))]);
            }
            36 | 38 => {
                if i == 36 {
                    assert_eq!(ctl(t, 38).last().and_then(reply), Some(&U8(4)));
                }
                state_is(&out, w.c(1), &[(X, U8(4))]);
            }
            _ => unreachable!(),
        }
        return;
    }
    let mut tx1 = if matches!(i,1..=12|14|15|18..=20|23..=50) {
        vec![proof.clone()]
    } else {
        vec![]
    };
    if (33..=42).contains(&i) {
        tx1.push(m("A1"));
    }
    if i >= 43 {
        tx1.push(m("A1 A2"));
    }
    let last = match i {
        1 => m("S1 A2 S2"),
        2 => alt(m("S1 A2 S1")),
        3 => {
            tx1.push(m("S1 A2"));
            one(vec![m("S1"), m("S2")])
        }
        4 => m("S1 A>S2 S2"),
        5 => m("S1 A2 S4"),
        6 => alt(m("S1 A2 S2")),
        7..=10 => m("S1 A2"),
        11 => m("A2 S1"),
        12 => m("S3 B2"),
        13 => m("A3 B2"),
        14 => alt(m("S3 B2")),
        15 => one(vec![m("A2 S1!"), m("S1 A2")]),
        16 => alt(m("+Ax A1 +Ay A2 - A3")),
        17 => m("+Ax A1 +Ay A2 empty A3"),
        18 => m("+Ax A1 +By S2 - A3"),
        19 => alt(m("+Ax A1 S2")),
        20 => alt(m("+Ax A1 +By S2")),
        21 => {
            tx1.push(m("+Ax A1"));
            alt(m("A2"))
        }
        22 => {
            tx1.push(m("empty A1"));
            alt(transfer(a, b, 2 * HAC))
        }
        23 => alt(m("A1 S2 helper")),
        24 => m("+Bx S1 A2"),
        25..=32 => alt(m("A1 S2 A3")),
        33 => one(vec![all(vec![m("S2 A3"), g()]), m("S4 A5")]),
        34 => alt(all(vec![m("S2"), one(vec![m("A3!"), m("A5")])])),
        35 => {
            tx1.push(m("S2"));
            one(vec![m("A3!"), m("S4 A5")])
        }
        36..=38 => one(vec![
            all(vec![m("A7"), g()]),
            m(["A6", "S4 A5", "A7"][(i - 36) as usize]),
        ]),
        39 => branch(all(vec![m("S2 A3"), g()]), f(), m("S4 A5")),
        40 => one(vec![branch(m("S2"), m("A3!"), m("A5")), m("S4 A5")]),
        41 => alt(branch(m("S2"), m("S4"), m("A5"))),
        42 => alt(branch(m("S2"), m("A5"), m("S4"))),
        43 => m("S3 A4"),
        44 => one(vec![m("S3 A4!"), m("S5")]),
        45 => one(vec![all(vec![m("S3"), m("A4"), g()]), m("S5")]),
        46 => one(vec![m("S3 A4"), m("S5")]),
        47 => one(vec![m("S3!"), m("S5")]),
        48 => alt(m("S3 A4 S5")),
        49 => m("S3 A4 S5"),
        50 => alt(m("S3 S5")),
        _ => unreachable!(),
    };
    tx1.push(last);
    let tx = if (16..=24).contains(&i) {
        signed(3, &[&w.sponsor], &[w.p, a, b], zhu(FEE), 99, NOW - 30, tx1)
    } else {
        w.tx(99, 0, None, tx1)
    };
    let stop = match i {
        8 | 9 => "W.lookup",
        14 | 16 | 19..=23 | 32 | 36 | 48 => "DeferredError",
        26 => "IntentMissingKey",
        27 | 28 | 38 => "IntentNotFound",
        30 | 31 | 46 => "D.true",
        35 | 41 => "IntentAlreadyOpen",
        50 => "StorageKeyExists",
        _ => "-",
    };
    assert_eq!(r[8] == "ACCEPT", stop == "-");
    let delta = if matches!(i, 2 | 6) { -(HAC as i64) } else { 0 };
    let (head, logs) = if matches!(i, 7..=9) {
        let tx2 = w.tx(
            99,
            1,
            None,
            if i == 7 {
                vec![proof.clone(), m("S1")]
            } else {
                vec![alt(m("S1"))]
            },
        );
        let bills = [Bill::subtotal("-", 0), Bill::subtotal(stop, 0)];
        if i == 9 {
            let (mid, mut logs) = w.run(&start, &[tx], &bills[..1]);
            let (end, tail) = w.run(&mid, &[tx2], &bills[1..]);
            logs.extend(tail);
            (end, logs)
        } else {
            w.run(&start, &[tx, tx2], &bills)
        }
    } else {
        let rebate = if i >= 43 { at(r[12], " b") as i64 } else { 0 };
        w.run_rebates(&start, &[tx], &[Bill::subtotal(stop, delta)], &[rebate])
    };
    for (index, t) in logs.iter().enumerate() {
        check_entries(r, index, t);
    }
    if i >= 43 {
        assert_eq!(logs[0].cost[2], at(r[12], " S") as i64);
    }
    if (25..=31).contains(&i) {
        assert_eq!(logs[0].cost[2], at(r[12], "SPUT S") as i64);
    }
    if matches!(i, 28 | 29) {
        let t = &logs[0];
        let ids = |op| {
            ctl(t, op)
                .map(|s| intent_id(reply(s).unwrap()))
                .collect::<Vec<_>>()
        };
        assert_eq!(ids(21), [1, 2, 3]);
        assert_eq!(ids(22), [4]);
        assert_eq!(ctl(t, 2).filter(|s| s.resumed.is_some()).count(), 3);
        assert_eq!(ctl(t, 1).count(), 0);
        assert_eq!(ctl(t, 60).next().and_then(reply), Some(&Value::U8(4)));
        assert_eq!(
            sites(t, MPUT as u8)
                .map(|(_, s)| s.operands.last().cloned())
                .collect::<Vec<_>>(),
            [Some(Value::U8(1)), Some(Value::U8(2))]
        );
        let kinds = ctl(t, 28).map(|s| reply(s).cloned()).collect::<Vec<_>>();
        let kind = |x| Some(Value::Bytes(vec![x]));
        assert_eq!(
            kinds,
            [kind(Y), kind(Z), if i == 29 { kind(X) } else { None }]
        );
        let mut expected = vec![(Y, Value::U8(6)), (Z, Value::U8(7))];
        if i == 29 {
            expected.push((X, Value::U8(9)));
        }
        assert_eq!(puts(t), expected);
        assert_eq!(ctl(t, 24).count(), if i == 29 { 2 } else { 1 });
        note(format!(
            "IDs 1,2,3 registered, x reopened as 4. A memory counter 1 then 2. Kinds {kinds:?} and writes {expected:?}"
        ));
    }
    if (16..=24).contains(&i) {
        let bound: Vec<_> = ctl(&logs[0], 26).map(|s| reply(s).cloned()).collect();
        assert_eq!(
            bound.len() as u64,
            quantities(r, 0)[3] + u64::from(matches!(i, 18 | 19))
        );
    }
    if matches!(i, 18 | 24) {
        let t = &logs[0];
        let owners = sites(t, NTENV as u8)
            .map(|(_, s)| reply(s).unwrap().clone())
            .collect::<Vec<_>>();
        assert_eq!(
            owners,
            if i == 18 { [a, b, a] } else { [b, a, b] }.map(Value::Address)
        );
        let kinds = ctl(t, 28).filter_map(reply).cloned().collect::<Vec<_>>();
        let names = if i == 18 { vec![Y, X] } else { vec![X] };
        assert_eq!(
            kinds,
            names
                .into_iter()
                .map(|k| Value::Bytes(vec![k]))
                .collect::<Vec<_>>()
        );
    }
    for (who, tag, initial) in [(a, "A", 9), (b, "B", 0), (s, "S", 9), (w.o, "U", 0)] {
        let mut amount = initial;
        for (ch, sign) in [("−", -1), ("+", 1)] {
            let key = format!("{tag}{ch}");
            if r[10].contains(&key) {
                amount += sign * at(r[10], &key) as i64;
            }
        }
        assert_eq!(zbal(&head, who), amount as u64 * HAC, "{tag}");
    }
    for (n, tag) in [(na, "A"), (na + 1, "B")] {
        let mut keys = vec![];
        for key in [K, V, D, X, Y, Z] {
            let marker = format!("{tag}.{}=", key as char);
            if r[10].contains(&marker) {
                keys.push((key, Value::U8(at(r[10], &marker) as u8)));
            }
        }
        state_is(&head, w.c(n), &keys);
    }
    if na == 3 {
        state_is(&head, w.c(1), &[]);
        state_is(&head, w.c(2), &[]);
    }
    if matches!(i, 1 | 7 | 9) {
        let after = w
            .chain
            .block(&head, &[w.tx(99, 8, None, vec![proof.clone(), m("S1")])])
            .unwrap();
        state_is(
            &after,
            w.c(na + 1),
            &[(K, Value::U8(at(r[10], "B.k=") as u8 + 1))],
        );
    }
    if i == 17 {
        let again = w.tx(99, 8, None, vec![transfer(a, b, 3 * HAC)]);
        let (out, logs) = w.run(&head, &[again], &[Bill::subtotal("-", 0)]);
        assert_eq!(
            ctl(&logs[0], 26).next().and_then(reply),
            Some(&Value::Bool(false))
        );
        assert_eq!(zbal(&out, b), 9 * HAC);
    }
    if i == 43 {
        let again = w.tx(99, 8, None, vec![proof.clone(), transfer(s, b, 3 * HAC)]);
        let (out, logs) = w.run_rebates(&head, &[again], &[Bill::subtotal("-", 0)], &[1045]);
        assert_eq!(sites(&logs[0], SNEW as u8).count(), 1);
        assert_eq!(zbal(&out, b), 13 * HAC);
    }
    if i == 45 {
        let again = extra_tx(
            w,
            b,
            &[],
            8,
            vec![maincall(bc![PNIL, CALLEXT, 1, 0, 0, 0, 1, POP, END])],
        );
        let (_, logs) = w.run(&head, &[again], &[Bill::subtotal("-", 0)]);
        let result = sites(&logs[0], SSTAT as u8)
            .next()
            .and_then(|(_, s)| reply(s))
            .unwrap();
        let Value::Tuple(times) = result else {
            panic!("storage stat {result:?}")
        };
        assert_eq!(times.as_slice()[0], Value::U64(199));
    }
    if i >= 43 {
        for payer in [b, s] {
            let policy = mainnet::params::address_policy();
            let key = state::VMState::skey(&payer, &Value::U8(R), 64, &policy).unwrap();
            let lease = state::VMStateRead::wrap(&reader(&head))
                .ctrtkvdb(&key)
                .unwrap();
            if payer == b && i == 45 {
                let rec = lease.unwrap();
                assert_eq!(rec.charge.uint(), H);
                assert_eq!(rec.data, Value::U8(5));
                assert_eq!(rec.live_credit.uint(), 4200);
                assert_eq!(rec.recover_credit.uint(), 0);
            } else {
                assert!(lease.is_none());
            }
        }
    }
}

#[test]
fn cbk_nested_callbacks() {
    let w = World::new("cbk-epochs");
    for r in cases("CBK").into_iter().take(50) {
        verify(r[0], "BLOCK", || {
            let i = at(r[0], "CBK-");
            history(&w, &r, i, false);
            if matches!(i, 6 | 14 | 16 | 19..=23 | 26 | 31 | 32 | 35 | 36 | 38 | 41) {
                history(&w, &r, i, true);
            }
        });
    }
    finish();
}
