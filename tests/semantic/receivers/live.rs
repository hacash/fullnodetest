//! Live balances inside nested ACTION, including a suspended Main's saved operand.
use super::*;

pub(super) fn program(w: &World, profile: &str, m: u8) -> (Tx, Vec<u8>, Vec<u8>) {
    let fields: Vec<_> = profile.split('-').collect();
    let h = num(fields[2]) as u8;
    let debit = |amount: u64| {
        [
            vec![0x22, 24],
            w.v.encode(),
            zhu(amount).encode(),
            vec![0, 1],
        ]
        .concat()
    };
    assert_eq!(zhu(60).encode(), raw("f10106"));
    assert_eq!(zhu(8).encode(), raw("f00108"));
    let z = maincall([q(w.p), raw("42ef")].concat());
    let mut big = [q(w.p), raw("210050a4e43b")].concat();
    if fields[1] == "SAVED" {
        big.extend(q(w.p));
    }
    big.extend(debit(60));
    if fields[1] != "SAVED" {
        big.extend(q(w.p));
    }
    big.extend([
        0x21,
        0,
        if fields[1] == "HOLD" { 72 } else { 60 },
        0xa4,
        0xee,
        0x2a,
        0xee,
    ]);
    let little = [q(w.p), raw("210014a4e41d"), debit(8), raw("ef2aee")].concat();
    let payable = [raw("28090142"), q(w.p), raw("210028a4ee")].concat();
    let deferred = [
        vec![0x25],
        q(w.p),
        vec![0x96],
        q(w.p),
        vec![0x21, 0, h, 0xa4, 0xee],
    ]
    .concat();
    assert_eq!((payable.len(), deferred.len()), (35, 59));
    let t = pay(w.o, 12);
    let choice = one(vec![maincall(big), maincall(little)]);
    let tx = w.tx(
        m,
        0,
        None,
        match fields[0] {
            "FIRST" => vec![z, t, choice],
            "LAST" => vec![z, choice, t],
            _ => unreachable!(),
        },
    );
    (tx, deferred, payable)
}
pub(super) fn trace(w: &World, r: &Row, report: &Report, y: u64) -> Vec<(u8, Value)> {
    let value = |s: &str| y - s.split_once('-').map_or(0, |(_, n)| num(n));
    let expected = r[13].split('>').map(value).collect::<Vec<_>>();
    let actual = balances(report, w.p);
    note(format!("live P reads {actual:?}"));
    assert_eq!(actual, expected);
    let attempted = sites(report, 0)
        .map(|(_, s)| s.operands.last().unwrap().clone())
        .collect::<Vec<_>>();
    let mut obligations = vec![];
    for amount in [60, 8] {
        if r[13].contains(&format!("Y{amount}=")) {
            obligations.push(Value::Bytes([w.v.encode(), zhu(amount).encode()].concat()));
        }
    }
    assert_eq!(attempted, obligations);
    assert_eq!(sites(report, 9).count(), attempted.len());
    let writes = if r[20] == "-" {
        vec![]
    } else {
        vec![(1, Value::U64(value(r[20])))]
    };
    assert_eq!(puts(report), writes);
    writes
}
fn booking(r: &Row, y: u64, height: u64, m: u8, primary: Option<&Row>) {
    let w = World::new(&format!("LIV/{}", r[1]));
    let (tx, deferred, payable) = program(&w, r[1], m);
    let x = reserve(m) + y;
    let parent = w.parent(height, x, deferred, payable);
    let bill = Bill::local(r, 6).selected(match r[19] {
        "M" => "01",
        "F" => "02",
        _ => "-",
    });
    let (head, logs) = w.run(&parent, &[tx], &[bill]);
    let report = &logs[0];
    let writes = trace(&w, r, report, y);
    let size = at(r[14], "A");
    let delivery = at(r[14], "U");
    assert_eq!(zbal(&head, w.v), size);
    assert_eq!(zbal(&head, w.o), delivery);
    assert_eq!(
        r[12] == "MET",
        size != 0 && size == num(r[22]) && delivery == 12
    );
    w.status(&head, if bill.accept() { &writes } else { &[] });
    if let Some(row) = primary {
        assert_eq!(at(row[6], "P="), x);
        assert_eq!(r[4], row[8]);
        assert_eq!(at(row[12], "="), bill.gross());
        w.check_primary(&head, row);
        // An independent small-budget signed Main asks the chain to verify both
        // surviving credits. The private status record is read again below.
        let check = |a, n: u64| {
            maincall([q(a), raw("2208"), n.to_be_bytes().to_vec(), raw("33a3ee")].concat())
        };
        let probe = w.tx(40, 10, None, vec![check(w.v, size), check(w.o, delivery)]);
        let next = w.chain.block(&head, &[probe]).unwrap();
        assert_eq!(next.bind().height, at(row[13], "at "));
        w.status(&next, if bill.accept() { &writes } else { &[] });
    }
}

#[test]
fn liv_prepaid_bookings() {
    let rows = table(include_str!("../../../semantics/hvm/live-reads.tsv"));
    let primary = cases("LIV");
    assert_eq!((rows.len(), primary.len()), (96, 100));
    for row in &primary {
        verify(row[0], "BLOCK", || {
            let r = rows.iter().find(|r| row[15].starts_with(r[0])).unwrap();
            let y = at(row[15], "y=");
            assert!((num(r[2])..=num(r[3])).contains(&y));
            booking(r, y, H, 57, Some(row));
        });
    }
    for r in &rows {
        verify(r[0], "BLOCK", || {
            for y in endpoints(r, 2) {
                for (height, m) in [(H, 57), (H + 1, 58), (H + 1, 99)] {
                    booking(r, y, height, m, None);
                }
            }
        });
    }
    finish();
}
