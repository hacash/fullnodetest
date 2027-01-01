//! Twelve MODEL histories from semantics/hvm/LIBRARY.md.
use super::*;

fn library(f: &Fixture, id: usize) {
    let [q, r, l, b] = [1, 2, 3, 4].map(|n| f.c(n));
    let recipient = addr(&f.other);
    let old_veto = matches!(id, 5 | 6);
    let append = id == 4;
    let late = id == 12;
    let has_update = matches!(id, 2..=6 | 8 | 10 | 11);
    let update_first = has_update && !matches!(id, 2 | 6);
    let delivered = matches!(id, 1 | 2 | 4 | 6 | 12);
    let fallback = matches!(id, 3 | 8);
    let drive = bc![PU8, b'k', PU8, 7, SPUT, PNIL, NTCTL, 1, POP, END];
    let mut drain = bc![PU8, b'd', PU8, 8, SPUT];
    drain.extend(if late { bc![PTRUE, RET] } else { bc![END] });
    let set = u(9, true, bc![PU8, b'k', SWAP, SPUT, P0, RET]);
    let setup = |who, x| {
        f.tx(
            301 + x as u64,
            99,
            who,
            vec![main_raw(bc![PU8, x, CALLEXT, 1, 0, 0, 0, 9, POP, END])],
        )
    };
    let change = if old_veto { bc![PTRUE, RET] } else { bc![END] };
    let records = [
        image(
            &[],
            &[],
            vec![],
            vec![no_args(1, bc![P1, RET]), set.clone()],
        ),
        image(&[], &[], vec![hook(65, drive.clone())], vec![set]),
        image(
            &[q],
            &[],
            vec![hook(1, change.clone()), hook(2, bc![END])],
            vec![],
        ),
        image(&[r], &[], vec![hook(50, drain.clone())], vec![]),
    ];
    let root = f.setup(&records, &[setup(q, 31), setup(r, 27)]);
    let edit = packet(
        1,
        vec![],
        vec![no_args(if append { 2 } else { 1 }, bc![P2, RET])],
    );
    let next = edited(&records[2], &edit);
    let u = f.tx(413, 99, l, vec![update(l, edit.clone())]);
    let price_u = Prediction::new(
        [if old_veto { 82 } else { 81 }, load(&records[2]), 0, 0],
        if old_veto { "Change" } else { "-" },
    )
    .priced(edit.size() as u64);
    let op = match id {
        7 | 8 => CALLUSEVIEW,
        10 | 11 => CALLEXT,
        _ => CALLEXTVIEW,
    };
    let mut lock = bc![PNIL, op, 0, 0, 0, 0, 1];
    if id != 9 {
        lock.extend(bc![P1, NEQ]);
    }
    lock.push(RET as u8);
    let (s, w) = script(lock.clone(), &[l], 0xaa);
    let base = fund(&root, s, 900_000_000);
    let body = payment_body(Some(s), b.to_addr(), 3);
    let soft = Action::TransferHacTo(protocol::transfer::TransferHacTo::new(
        recipient.into(),
        zhu(11),
    ));
    let t = f.tx(415, 99, b, vec![w, s11(vec![main_raw(body.clone()), soft])]);
    let stop = match id {
        7 => "miss",
        9 => "error:return error code 1",
        10 | 11 => "error:CallOtherInP2sh",
        12 => "Deferred",
        _ => "-",
    };
    let mut price = Bill(112, 0);
    price.add(if delivered {
        &body
    } else {
        through(&body, ACTION)
    });
    if !matches!(id, 10 | 11) {
        price.1 += load(if update_first { &next } else { &records[2] });
    }
    if matches!(id, 7 | 10 | 11) {
        price.add(through(&lock, op));
    } else {
        price.add(&lock);
        price.0 += 2;
        if !update_first || append {
            price.1 += load(&records[0]);
        }
    }
    if delivered {
        price.0 += 160;
        price.1 += load(&records[1]) + load(&records[3]);
        price.add(&drive);
        price.add(&drain);
    }
    let price_t = Prediction::new(
        price.price(
            if delivered { 128 } else { 0 },
            if fallback { 80 } else { 40 },
        ),
        stop,
    )
    .movement(if fallback { -11 } else { 0 });
    let (txs, pred) = if !has_update {
        (vec![t], vec![price_t])
    } else if update_first {
        (
            vec![u, t],
            if id == 5 {
                vec![price_u]
            } else {
                vec![price_u, price_t]
            },
        )
    } else {
        (vec![t, u], vec![price_t, price_u])
    };
    let out = run(
        f,
        &base,
        &txs,
        if id == 11 { "S" } else { "J" },
        &pred,
        true,
    );
    let (committed, version) = match id {
        1 => (true, false),
        2 | 4 => (true, true),
        3 | 8 | 11 => (false, true),
        _ => (false, false),
    };
    let keys = if committed {
        vec![(b'k', Value::U8(7)), (b'd', Value::U8(8))]
    } else {
        vec![]
    };
    check_record(&out.snap, q, &records[0], &[(b'k', Value::U8(31))], 0);
    check_record(&out.snap, r, &records[1], &[(b'k', Value::U8(27))], 0);
    check_record(
        &out.snap,
        l,
        if version { &next } else { &records[2] },
        &[],
        0,
    );
    check_record(
        &out.snap,
        b,
        &records[3],
        &keys,
        if committed { 300_000_000 } else { 0 },
    );
    assert_eq!(
        zbal(&out.snap, s),
        if committed { 600_000_000 } else { 900_000_000 }
    );
    assert_eq!(zbal(&out.snap, recipient), if fallback { 11 } else { 0 });
    if id != 5 {
        let report = &out.reports[usize::from(update_first)];
        assert_eq!(
            writes(report),
            if delivered {
                vec![(b'k', Value::U8(7)), (b'd', Value::U8(8))]
            } else {
                vec![]
            }
        );
        assert_eq!(sites(report, NTCTL).len(), usize::from(delivered));
    }
    let expected = if version && !append { 2 } else { 1 };
    let probe = f.tx(
        419,
        99,
        l,
        vec![main_raw(bc![
            PNIL,
            CALLEXTVIEW,
            1,
            0,
            0,
            0,
            1,
            PU8,
            expected,
            EQ,
            AST,
            END
        ])],
    );
    let read = f.chain.block(&out.snap, &[probe]).unwrap();
    assert_eq!(zbal(&read, recipient), zbal(&out.snap, recipient));
}
#[test]
fn inherited_quotes() {
    let f = Fixture::new();
    for id in 1..=12 {
        verify(&format!("L{id:02}"), "BLOCK", || library(&f, id));
    }
    finish();
}
