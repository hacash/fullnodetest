//! Counterfactuals from review/controls.tsv. Both sides retain the same actors,
//! heights and initial quantities. A changed lock has its own funded address.
use super::*;
use vmwire::rt::Bytecode::*;

pub(super) fn side(key: &str, right: bool) {
    let row = table(include_str!("../../../semantics/review/controls.tsv"))
        .into_iter()
        .find(|r| r[0] == key)
        .unwrap();
    note(format!(
        "CONTROL {} {} {}: {}",
        row[0],
        row[1],
        if right { "RIGHT" } else { "LEFT" },
        row[if right { 5 } else { 4 }]
    ));
}

pub(super) fn hook(w: &World, i: u64) {
    match i {
        10 => {
            let [pass, refuse] = [false, true].map(|refuse| lock_vote(w, refuse));
            assert_eq!(
                pass - refuse,
                80,
                "missing contract still attempts receiver entry"
            );
            note(format!(
                "entry compute after the two-instruction lock: {} vs {}",
                pass - 2,
                refuse - 2
            ));
        }
        34 => resumed(w),
        43 => script_memory(w),
        48 => {
            for consume in [false, true] {
                stale_handle(w, consume);
            }
        }
        _ => (),
    }
}

fn lock_vote(w: &World, refuse: bool) -> i64 {
    side("HOOK-R01", refuse);
    let b = w.a(2);
    let (s, witness) = proof(&bc![if refuse { PTRUE } else { PFALSE }, RET], 0xaa);
    let p = w.setup(&[], &[w.setup_tx(1, vec![pay(s, 9 * HAC)])]);
    let send = || transfer(s, b, 3 * HAC);
    let lone = w.tx(99, 0, None, vec![witness.clone(), send()]);
    let stop = if refuse {
        "lock.true"
    } else {
        "NotFindContract"
    };
    let (head, logs) = w.run(&p, &[lone], &[Bill::subtotal(stop, 0)]);
    let log = &logs[0];
    assert_eq!(log.cost[0], if refuse { 66 } else { 146 });
    assert_eq!(log.frames.len(), 1);
    proof_fields(&log.frames[0], b, 3 * HAC);
    assert_eq!(log.frames[0].returned, Some(Value::Bool(refuse)));
    assert_eq!(zbal(&head, s), 9 * HAC);
    assert_eq!(zbal(&head, b), 0);
    // Same failed parent, now with the explicitly recoverable alternative.
    let alt = w.tx(99, 1, None, vec![witness, one(vec![send(), pay(w.o, HAC)])]);
    let bill = if refuse {
        Bill::subtotal("-", -(HAC as i64)).selected("02")
    } else {
        Bill::subtotal(stop, 0)
    };
    let (next, retries) = w.run(&head, &[alt], &[bill]);
    assert_eq!(retries[0].cost[0], log.cost[0]);
    assert_eq!(retries[0].cost[3], if refuse { 80 } else { 40 });
    assert_eq!(zbal(&next, w.o), HAC * u64::from(refuse));
    assert_eq!((zbal(&next, s), zbal(&next, b)), (9 * HAC, 0));
    log.cost[0]
}

fn resumed(w: &World) {
    // HOOK-034 supplies the left side with ACTION in the Payable frame.
    side("HOOK-R05", true);
    let (b, u) = (w.a(2), addr(&w.i));
    let p = w.setup(
        &[image(vec![]), image(vec![(55, bc![END]), (65, bc![END])])],
        &[],
    );
    let body = [inline(b, 3 * HAC), send(b, u, HAC), bc![END]].concat();
    let tx = w.tx(99, 0, None, vec![maincall(body)]);
    let (head, logs) = w.run(&p, &[tx], &[Bill::subtotal("-", -3 * HAC as i64)]);
    let t = &logs[0];
    assert_eq!(t.frames.len(), 3);
    assert!(
        sites(t, ACTION as u8).all(|(f, s)| std::ptr::eq(f, &t.frames[0]) && s.resumed.is_some())
    );
    assert_eq!(sites(t, ACTION as u8).count(), 2);
    for (frame, a, n) in [(&t.frames[1], w.p, 3), (&t.frames[2], u, 1)] {
        let [Value::Tuple(args)] = frame.initial.as_slice() else {
            panic!("missing HAC hook")
        };
        assert_eq!(
            args.as_slice(),
            [Value::Address(a), Value::Bytes(zhu(n * HAC).encode())]
        );
    }
    assert_eq!((zbal(&head, b), zbal(&head, u)), (2 * HAC, HAC));
    note("Both actions in Main. Payable(M,3), Permit(U,1), B=2 and U=1 HAC.");
}

fn script_memory(w: &World) {
    // HOOK-043 supplies the left side, where Use.Edit cannot supply a
    // contract storage owner for S. Both variants use library slot zero.
    side("HOOK-R06", true);
    let key = b'k';
    let body = bc![
        PU8, key, MGET, TNIL, AST, PU8, key, PU8, 7, MPUT, PU8, key, MGET, PU8, 7, NEQ, RET
    ];
    let lib = functions(
        image(vec![]),
        vec![user(1, vec![], Some(ValueTy::Bool), body)],
    );
    let lock = bc![PNIL, CALL, 5, 0, 0, 0, 0, 1, RET];
    let (s, proof) = proof_with(&lock, &[w.c(1)], 0xaa);
    let p = w.setup(&[lib], &[w.setup_tx(0, vec![pay(s, 9 * HAC)])]);
    let mut head = p;
    for i in 0..2 {
        let tx = w.tx(99, i, None, vec![proof.clone(), income(s, 3 * HAC)]);
        let (next, logs) = w.run(&head, &[tx], &[Bill::subtotal("-", 3 * HAC as i64)]);
        let t = &logs[0];
        assert_eq!(t.frames.len(), 2);
        assert_eq!(t.frames[1].returned, Some(Value::Bool(false)));
        assert_eq!(
            sites(t, MGET as u8)
                .map(|(_, s)| reply(s).cloned())
                .collect::<Vec<_>>(),
            [Some(Value::Nil), Some(Value::U8(7))]
        );
        assert_eq!(sites(t, MPUT as u8).count(), 1);
        assert!(puts(t).is_empty());
        w.status(&next, &[]);
        assert_eq!(zbal(&next, s), (6 - 3 * i) * HAC);
        head = next;
    }
    note("Each signed spend reads Nil before MPUT and 7 afterward. No persistent key at L.");
}

fn stale_handle(w: &World, consume: bool) {
    side("HOOK-R07", consume);
    let (a, b) = (w.a(1), w.a(2));
    let new = [
        bc![PBUF, 1, b'q', NTCTL, 21, DUP, NTCTL, 23, POP],
        packed_put(b'x', 3, 48),
        bc![RET],
    ]
    .concat();
    let permit = bc![
        PU8,
        b'x',
        NTCTL,
        if consume { 60 } else { 55 },
        P3,
        EQ,
        AST,
        END
    ];
    let inspect = bc![NTCTL, 27, POP, PNIL, NTCTL, 28, PBUF, 1, b'q', NEQ, RET];
    let sender = functions(
        image(vec![(55, permit), (65, bc![END])]),
        vec![
            user(1, vec![], Some(ValueTy::Handle), new),
            user(2, vec![ValueTy::Handle], Some(ValueTy::Bool), inspect),
        ],
    );
    let receiver = image(vec![(65, bc![PNIL, NTCTL, 26, AST, END])]);
    let p = w.setup(&[sender, receiver], &[w.setup_tx(0, vec![pay(a, 9 * HAC)])]);
    let main = [
        bc![
            ALLOC, 1, PNIL, CALLEXT, 1, 0, 0, 0, 1, DUP, PUT, 0, NTCTL, 23, POP
        ],
        send(a, b, 3 * HAC),
        bc![GET0, CALLEXT, 1, 0, 0, 0, 2, RET],
    ]
    .concat();
    let tx = extra_tx(w, a, &[], 1, vec![maincall(main)]);
    let stop = if consume { "IntentNotFound" } else { "-" };
    let (head, logs) = w.run(&p, &[tx], &[Bill::subtotal(stop, 0)]);
    let t = &logs[0];
    assert_eq!(intent_id(ctl(t, 21).next().and_then(reply).unwrap()), 1);
    let take = ctl(t, if consume { 60 } else { 55 }).next().unwrap();
    assert_eq!(reply(take), Some(&Value::U8(3)));
    let seen = ctl(t, 26).next().unwrap();
    let own = ctl(t, 27).next().unwrap();
    let kind = ctl(t, 28).next().unwrap();
    assert!(
        take.ordinal < seen.ordinal && seen.ordinal < own.ordinal && own.ordinal < kind.ordinal
    );
    assert_eq!(reply(seen), Some(&Value::Bool(true)));
    assert_eq!(intent_id(own.operands.last().unwrap()), 1);
    assert_eq!(reply(own), Some(&Value::Bool(!consume)));
    assert_eq!(
        reply(kind).cloned(),
        (!consume).then_some(Value::Bytes(vec![b'q']))
    );
    assert_eq!(
        (zbal(&head, a), zbal(&head, b)),
        if consume {
            (9 * HAC, 0)
        } else {
            (6 * HAC, 3 * HAC)
        }
    );
    note(format!(
        "A handle 1, B.bound=true, A.live={}, A.kind={:?}",
        !consume,
        reply(kind)
    ));
}
