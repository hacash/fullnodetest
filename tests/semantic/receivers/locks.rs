//! Retry settlement. Distinguish a handler reached before an unpaid charge
//! from a handler never entered, and the body result from base settlement.
use super::*;
use vmwire::rt::bytecode::instructions;

fn stop_site(log: &Report, r: &Row, n: u64) {
    let limit = r[7];
    if !matches!(limit, "TX" | "R") {
        return;
    }
    let unpaid = r[15].split('/').map(num).collect::<Vec<_>>();
    let unwind = if r[16] == "-" { 0 } else { num(r[16]) };
    let budget = num(r[3]);
    let before = log.used() as u64 - unwind;
    let short = before + unpaid.iter().sum::<u64>() > budget;
    assert_eq!(short, r[17] == "1", "TX boundary {} n={n}", r[0]);
    let resource = log.cost[1] as u64 + unpaid[1] > 6100;
    assert_eq!(resource, limit == "R", "first constraint {} n={n}", r[0]);
    let (entry, op) = r[8].split_once('.').unwrap();
    if entry == "edge" {
        assert_eq!(op, "F");
        assert_eq!(log.cost[3], 160);
        assert_eq!(log.frames.last().unwrap().returned, Some(Value::Bool(true)));
        return;
    }
    let exit = log.exit.as_ref().unwrap();
    // An unpaid base eliminates the reported entry delta. A settled base
    // after a failed instruction still gives a delta, even on a veto.
    assert_eq!(exit.gas.is_some(), unwind > 0);
    let frame = log.frames.last().unwrap();
    if op == "load" {
        assert!(r[22].ends_with('!'));
        assert_eq!(frame.code.last(), Some(&0xee));
        return;
    }
    if op == "base" {
        assert!(frame.returned.is_some());
        assert!(exit.returned.is_none());
        return;
    }
    let instruction = if let Some(site) = frame.sites.last().filter(|s| s.resumed.is_none()) {
        vmwire::rt::bytecode::decode_instruction(&frame.code, site.pc).unwrap()
    } else {
        instructions(&frame.code)
            .map(Result::unwrap)
            .find(|i| i.end() == frame.stopped_pc)
            .expect("unpaid instruction boundary")
    };
    let mnemonic = format!("{:?}", instruction.opcode);
    assert_eq!(
        mnemonic,
        if op == "defer" { "NTCTL" } else { op },
        "{} n={n}",
        r[0]
    );
    let base = if entry.starts_with('K') { 64 } else { 80 };
    assert_eq!(unwind, if before + base <= budget { base } else { 0 });
}

fn lock_case(r: &Row, n: u64, case: Option<&Row>) {
    let w = World::new(&format!("LMR/{}", r[1]));
    let profile = r[1];
    note(format!("{} {profile} m={} n={n}", r[0], r[2]));
    let m = num(r[2]) as u8;
    let (stamp, x, y, d, veto) = match profile {
        "LOCK" => (true, 1, 3, 6, false),
        "PAY" => (true, 3, 1, 6, false),
        "GROUP" => (true, 3, 3, 6, false),
        "BARE" => (false, 3, 3, 6, false),
        "LATE" => (true, 3, 3, 6, true),
        "WIDE" => (true, 3, 3, 7, false),
        "RESCUE" => (true, 3, 2, 6, false),
        "UNUSED" => (true, 3, 2, 7, false),
        _ => unreachable!(),
    };
    let label = if d == 6 {
        b"PAID02".to_vec()
    } else {
        b"PAID002".to_vec()
    };
    let lock = [
        raw(if stamp { "252674" } else { "" }),
        raw("27622203f801"),
        vec![x, 0xa2, 0xee],
    ]
    .concat();
    let payable = [raw("2809014225622203f801"), vec![y, 0xa2, 0xee]].concat();
    let deferred = [
        vec![0x25, 0x22, d],
        label.clone(),
        vec![0x96, if veto { 0x2a } else { 0x2b }, 0xee],
    ]
    .concat();
    assert_eq!(39 + payable.len() + deferred.len(), 58 + d as usize);
    let (script, witness) = proof(&lock, 0xaa);
    let base = w.parent(H, 100 * HAC, deferred.clone(), payable.clone());
    let parent = fund(&base, script, 9 * HAC);
    let burn = maincall([vec![0xfd], (n as u16).to_be_bytes().to_vec(), vec![0xef]].concat());
    let t1 = transfer(script, w.v, HAC);
    let t2 = transfer(script, w.v, 2 * HAC);
    let tx = w.tx(
        m,
        0,
        None,
        vec![
            burn,
            witness,
            one(vec![all(vec![t1, guard(H + 1, 0)]), t2, pay(w.o, 1)]),
        ],
    );
    let mut cost = vector(r, 9);
    cost[1] += n as i64;
    let fallback = r[14] == "F1";
    let paid = matches!(r[14], "PAY6" | "PAY7");
    let bill = Bill {
        cost,
        delta: -i64::from(fallback),
        stop: if r[7] == "LOGIC" { "D.status" } else { r[7] },
        bitmap: if fallback { "04" } else { "02" },
    };
    assert_eq!(bill.accept(), r[6] == "ACCEPT");
    assert_eq!(reserve(m), PRICE * num(r[3]));
    let (head, logs) = w.run(&parent, &[tx], &[bill]);
    let log = &logs[0];
    stop_site(log, r, n);
    let mut k = String::new();
    let mut y = String::new();
    let mut stamps = String::new();
    let mut registrations = String::new();
    let mut cache = vec![];
    for f in log.frames.iter().skip(1) {
        if f.code == deferred {
            cache.push("D".to_string());
            assert_eq!(r[24], "2");
            continue;
        }
        let is_k = f.code == lock;
        if !is_k {
            assert_eq!(f.code, payable);
        }
        let Value::Tuple(body) = &f.initial[0] else {
            panic!("payment tuple missing")
        };
        let Value::Bytes(amt) = &body.as_slice()[if is_k { 3 } else { 1 }] else {
            panic!("amount missing")
        };
        let num = char::from(b'0' + amt[2]);
        let name = format!("{}{num}", if is_k { "K" } else { "Y" });
        if !is_k {
            cache.push(name.clone());
        }
        for site in &f.sites {
            match f.code[site.pc] {
                0x74 => stamps.push(num),
                9 => registrations.push(num),
                _ => (),
            }
        }
        if let Some(Value::Bool(result)) = f.returned {
            if r[8] != format!("{name}.base") {
                let votes = if is_k { &mut k } else { &mut y };
                votes.push(num);
                votes.push(if result { 't' } else { 'f' });
            }
        }
    }
    if r[8].ends_with(".load") {
        cache.push(format!("{}!", &r[8][..2]));
    }
    for (result, index) in [
        (k, 18),
        (y, 19),
        (stamps, 21),
        (cache.join("/"), 22),
        (registrations, 23),
    ] {
        assert_eq!(
            result,
            r[index].trim_matches('-'),
            "{} n={n} col={index}",
            r[0]
        );
    }
    let receipt = vec![(1, Value::Bytes(label))];
    if r[25] == "-" {
        assert!(puts(log).is_empty());
    } else {
        assert_eq!(puts(log), receipt);
    }
    assert_eq!(log.cost[2] > 0, r[25] == "paid");
    w.status(&head, if paid { &receipt } else { &[] });
    assert_eq!(zbal(&head, script), if paid { 7 * HAC } else { 9 * HAC });
    assert_eq!(zbal(&head, w.v), if paid { 2 * HAC } else { 0 });
    assert_eq!(zbal(&head, w.o), u64::from(fallback));
    if let Some(row) = case {
        assert_eq!(at(row[6], "m="), m as u64);
        assert_eq!(at(row[7], "Main("), n);
        assert_eq!(at(row[12], "U="), bill.gross());
        assert_eq!(row[8], r[6]);
        if bill.accept() {
            w.check_primary(&head, row);
        }
    }
}

#[test]
fn lmr_retry_meter() {
    let rows = table(include_str!("../../../semantics/hvm/lock-meter.tsv"));
    let primary = cases("LMR");
    assert_eq!((rows.len(), primary.len()), (541, 81));
    for row in &primary {
        verify(row[0], "BLOCK", || {
            let r = rows.iter().find(|r| row[15].starts_with(r[0])).unwrap();
            let n = at(row[15], "n=");
            assert!((num(r[4])..=num(r[5])).contains(&n));
            lock_case(r, n, Some(row));
            let next = row[13];
            let profile = next
                .strip_prefix("Sibling ")
                .unwrap()
                .split(',')
                .next()
                .unwrap();
            let (m, n) = (at(next, "m="), at(next, "n="));
            let comparison = rows
                .iter()
                .find(|r| r[1] == profile && num(r[2]) == m && (num(r[4])..=num(r[5])).contains(&n))
                .unwrap();
            assert_eq!(next.split_once(" gives ").unwrap().1, comparison[14]);
            lock_case(comparison, n, None);
        });
    }
    let mut next = 0;
    let mut total = 0;
    // Endpoints by default. Opt into every n without changing any expected row.
    let full = std::env::var_os("SEMANTIC_FULL_LMR").is_some();
    for r in &rows {
        assert_eq!(num(r[4]), next);
        next = (num(r[5]) + 1) % 6101;
        total += num(r[5]) - num(r[4]) + 1;
        verify(r[0], "BLOCK", || {
            if full {
                for n in num(r[4])..=num(r[5]) {
                    lock_case(r, n, None);
                }
            } else {
                for n in endpoints(r, 4) {
                    lock_case(r, n, None);
                }
            }
        });
    }
    assert_eq!((next, total), (0, 146424));
    finish();
}
