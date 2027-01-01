//! Two signed price alternatives. Each attempt registers the same callback.
use super::*;

const PREFIX: &str = "256240254696280901422203f80103a2e4";
const TAIL: &str = "2bee2aee";
const L: u64 = 1_000_000;
const U: u64 = 5_000_000_000;
const Q: u64 = 6_000_000;

fn window(p: Address, prefix: &str, checks: &str, jumps: &str) -> Vec<u8> {
    let mut code = raw(prefix);
    let jump = raw(jumps);
    assert_eq!(jump.len(), checks.len() + 1);
    code.push(jump[0]);
    for (c, j) in checks.bytes().zip(&jump[1..]) {
        if c != b'c' {
            code.extend(q(p));
        }
        match c {
            b'0'..=b'2' => code.extend([
                0x24 + c - b'0',
                6,
                0x21,
                0x33,
                if c == b'1' { 0xa7 } else { 0xa4 },
                0xe4,
            ]),
            b'c' => code.extend(raw("070427a3e4")),
            b'L' | b'U' => {
                code.extend([0x22, 8]);
                code.extend(if c == b'L' { L } else { U }.to_be_bytes());
                code.extend([0x33, if c == b'L' { 0xa4 } else { 0xa7 }, 0xe4]);
            }
            b's' => code.extend(raw("28062233a4e4")),
            _ => unreachable!(),
        }
        code.push(*j);
    }
    code.extend(raw(TAIL));
    code
}

fn til_policy(
    profile: &str,
) -> (
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    usize,
) {
    match profile {
        "AFTER" => ("LKUQ", "01", "422302", "2", "2102", 177),
        "COUNT" => ("LN", "0c1", "48292302", "2", "2102", 183),
        "DOUBLE" => ("QKQ", "LU", "502a02", "s", "2102", 191),
        "EARLY" => ("LKUQ", "012", "63442302", "2", "2102", 210),
        "HOLE" => ("LKU", "01", "422302", "2", "2102", 177),
        "INSERT" => ("LKULQ", "01", "422302", "2", "2102", 177),
        "LATE" => ("LKUQ", "0", "2102", "12", "422302", 177),
        "NEST" => ("LN", "01", "422302", "2", "2102", 177),
        "POINT" => ("LKTQ", "01", "422302", "2", "2102", 177),
        "SINGLE" => ("KQ", "LU", "502a02", "s", "2102", 191),
        "SWAP" => ("LKQU", "01", "422302", "2", "2102", 177),
        "ZERO" => ("KZAZ", "01", "422302", "2", "2102", 177),
        _ => panic!("unknown ticket profile {profile}"),
    }
}
fn limit(n: u64) -> Act {
    message(n.to_be_bytes())
}
fn prices(from: Address, to: Address, nested: bool) -> Act {
    let t2 = transfer(from, to, 2 * HAC);
    let t3 = transfer(from, to, 3 * HAC);
    let child = if nested {
        all(vec![limit(U), limit(Q), t2])
    } else {
        t2
    };
    let k = one(vec![child, t3]);
    assert_eq!(k.size(), if nested { 126 } else { 99 });
    k
}
fn til_actions(w: &World, tree: &str) -> Vec<Act> {
    tree.bytes()
        .map(|c| match c {
            b'K' | b'N' => prices(addr(&w.i), w.v, c == b'N'),
            b'L' => limit(L),
            b'Q' => limit(Q),
            b'T' => limit(Q + 1),
            b'U' => limit(U),
            b'Z' => limit(0),
            b'A' => limit(1),
            _ => unreachable!(),
        })
        .collect()
}
pub(super) fn price(n: u8) -> Value {
    Value::Bytes(vec![0xf8, 1, n])
}

// Compare the actual host index and typed result, including the distinction
// between an absent response and a returned empty byte string.
pub(super) fn ticket_trace(w: &World, report: &Report, live: u64, reads: &str, second_order: bool) {
    let tokens: Vec<_> = reads.split('/').collect();
    assert_eq!(
        balances(report, w.p),
        vec![live; tokens.iter().filter(|s| s.ends_with(".P=y")).count()]
    );
    let mut lookups = sites(report, 6).filter(|(f, s)| f.code[s.pc + 1] != 3);
    let mut gets = sites(report, 0x97);
    for &token in &tokens {
        let Some((_, field)) = token.rsplit_once('.') else {
            continue;
        };
        if field.starts_with('i') || field.starts_with("single") {
            let (f, site) = lookups.next().expect("missing message read");
            if field.starts_with('i') {
                assert_eq!(f.code[site.pc + 1], 0x21);
                assert_eq!(
                    site.operands.last(),
                    Some(&Value::U8(field.as_bytes()[1] - b'0'))
                );
            } else {
                assert_eq!(f.code[site.pc + 1], 0x22);
                assert_eq!(site.operands.last(), Some(&Value::Nil));
            }
            let expected = field.split_once('=').map(|(_, value)| {
                Value::Bytes(match value {
                    "a" | "b" => value.as_bytes().to_vec(),
                    _ => num(value).to_be_bytes().to_vec(),
                })
            });
            assert_eq!(reply(site), expected.as_ref(), "{token}");
        }
        let expected = match field {
            "s2" => Some(price(2)),
            "s3" => Some(price(3)),
            "sn" | "an" => Some(Value::Nil),
            "a1" => Some(Value::U8(1)),
            "a0" => Some(Value::U8(0)),
            "eq3T" | "eq3F" if token.starts_with("D.r") => Some(price(token.as_bytes()[3] - b'0')),
            _ => None,
        };
        if let Some(value) = expected {
            let (_, site) = gets.next().expect("missing SGET");
            assert_eq!(reply(site), Some(&value), "{token}");
        }
    }
    assert!(lookups.next().is_none());
    assert!(gets.next().is_none());
    let counts: Vec<_> = sites(report, 7)
        .map(|(f, s)| (f.code[s.pc + 1], reply(s).cloned()))
        .collect();
    assert_eq!(
        counts,
        if reads.contains("count=1") {
            vec![(4, Some(Value::U8(1)))]
        } else {
            vec![]
        }
    );
    let retry = reads.contains("Y3.");
    let has_d = reads.contains("D.r");
    assert_eq!(sites(report, 9).count(), 1 + usize::from(retry));
    let records = puts(report);
    assert_eq!(records[0], (1, price(2)));
    if retry {
        assert_eq!(records[1], (1, price(3)));
    }
    if has_d {
        let stamp = if second_order {
            price(if retry { 3 } else { 2 })
        } else {
            Value::U8(1)
        };
        assert_eq!(records[1 + usize::from(retry)], (2, stamp));
    }
    if let Some((_, slot)) = reads.split_once("D.write.i0=") {
        assert_eq!(records.last().unwrap().0, slot.as_bytes()[0]);
    }
}

pub(super) fn til_program(w: &World, profile: &str, m: u8) -> (Tx, Vec<u8>, Vec<u8>, &'static str) {
    let (tree, yc, yj, dc, dj, size) = til_policy(profile);
    let payable = window(w.p, PREFIX, yc, yj);
    let deferred = window(w.p, "26259625972203f80103a2e4", dc, dj);
    assert_eq!(payable.len() + deferred.len() + 39, size);
    let tx = w.tx(m, 0, Some(&w.i), til_actions(w, tree));
    (tx, deferred, payable, tree)
}
fn til(r: &Row, y: u64, m: u8, height: u64, case: Option<&Row>) {
    let w = World::new(&format!("TIL/{}", r[1]));
    let (tx, deferred, payable, tree) = til_program(&w, r[1], m);
    let x = reserve(m) + y;
    let base = w.parent(height, x, deferred, payable);
    let parent = fund(&base, addr(&w.i), 5 * HAC);
    let bill = Bill::local(r, 6).selected(r[17]);
    assert_eq!(bill.gross(), num(r[18]));
    let (head, logs) = w.run(&parent, &[tx], &[bill]);
    ticket_trace(&w, &logs[0], y, r[13], false);
    let paid = at(r[11], "paid");
    assert_eq!(zbal(&head, addr(&w.i)), (5 - paid) * HAC);
    assert_eq!(zbal(&head, w.v), paid * HAC);
    if paid > 0 {
        w.status(&head, &[(1, price(paid as u8)), (2, Value::U8(1))]);
    } else {
        w.status(&head, &[]);
    }
    assert_eq!(r[12] == "MET", paid == 2);
    if let Some(row) = case {
        assert_eq!(row[7].replace(' ', ""), tree);
        assert_eq!(at(row[6], "P="), x);
        assert_eq!(row[8], r[4]);
        assert_eq!(at(row[12], " U"), bill.gross());
        assert!(row[10].contains(r[12]));
        w.check_primary(&head, row);
        w.probe(&head, &w.i);
    }
}

#[test]
fn til_messages_and_audits() {
    let rows = table(include_str!("../../../semantics/hvm/message-reads.tsv"));
    let primary = cases("TIL");
    assert_eq!((rows.len(), primary.len()), (38, 74));
    for row in &primary {
        verify(row[0], "BLOCK", || {
            let local = rows.iter().find(|r| row[15].starts_with(r[0])).unwrap();
            let y = at(row[15], "y=");
            assert!(endpoints(local, 2).contains(&y));
            til(local, y, 57, H, Some(row));
        });
    }
    for local in &rows {
        verify(local[0], "BLOCK", || {
            for y in endpoints(local, 2) {
                for (height, m) in [(H, 58), (H, 99), (H + 1, 57), (H + 1, 58), (H + 1, 99)] {
                    til(local, y, m, height, None);
                }
            }
        });
    }
    finish();
}

pub(super) fn rid_program(w: &World, profile: &str) -> (Vec<u8>, Vec<u8>) {
    let (jump, gate, len) = match profile {
        "HOLD" => (0x4a, "2406219738a8e444", 248),
        "RELAY" => (0x50, "26974038e4082203f80102a2e442", 254),
        "GHOST" => (0x42, "", 204),
        "ECHO" | "VETO" => (0x42, "", 202),
        "FRESH" | "CLASH" | "ADVISE" | "PIN" => (0x42, "", 240),
        _ => panic!("unknown repeat profile {profile}"),
    };
    let y = [
        raw(PREFIX),
        vec![jump],
        raw(gate),
        q(w.p),
        raw("25062133a4e423"),
        q(w.p),
        raw("27062133a7e402"),
        raw(TAIL),
    ]
    .concat();
    let (lookup, retail, gate, both) = match profile {
        "GHOST" => ("2697", 0x3b, "4038e4082203f80102a2e421", false),
        "ECHO" => ("24062197", 0x37, "4038e40425a2e421", false),
        "VETO" => ("24062197", 0x37, "4038e40425a2e428", false),
        _ => ("2697", 0x5f, "4038e4082203f80102a2e423", true),
    };
    let mut d = [
        raw(lookup),
        raw("2597402646962203f80103a2e4"),
        vec![retail],
        raw(gate),
        q(w.p),
    ]
    .concat();
    if both {
        d.extend(raw("26062133a4e42be122"));
        d.extend(q(w.p));
        d.extend(raw("2004062133a4e407"));
    } else {
        d.extend(raw("26062133a4e407"));
    }
    d.extend(raw("24062125962bee2406212496"));
    d.push(if matches!(profile, "ADVISE" | "ECHO") {
        0x2b
    } else {
        0x2a
    });
    d.extend(raw("ee2bee"));
    assert_eq!(39 + d.len() + y.len(), len);
    (d, y)
}
pub(super) fn rid_tx(w: &World, profile: &str, step: u64, m: u8) -> Tx {
    let (buyer, slot, terms) = if step == 1 {
        (&w.i, b'a', [L, 4 * L, 8 * L, Q])
    } else {
        let slot = if matches!(profile, "CLASH" | "HOLD" | "ECHO" | "VETO") {
            b'a'
        } else {
            b'b'
        };
        let ceiling = if matches!(profile, "PIN" | "RELAY") {
            Q + 1
        } else {
            9 * L
        };
        let audit = if profile == "ADVISE" { 2_500_000 } else { Q };
        (&w.n, slot, [2 * L, 3 * L, ceiling, audit])
    };
    let [min, base, max, repeat] = terms;
    let tx = w.tx(
        m,
        step,
        Some(buyer),
        vec![
            message(vec![slot]),
            limit(min),
            prices(addr(buyer), w.v, false),
            limit(base),
            limit(max),
            limit(repeat),
        ],
    );
    assert_eq!(tx.bytes().len(), 377);
    tx
}
pub(super) fn rid_trace(w: &World, r: &Row, live: u64, report: &Report) {
    ticket_trace(w, report, live, r[15], true);
    let writes = puts(report);
    if r[15].contains("D.write") {
        let vote = if r[7] == "D.status" || r[13].ends_with('F') {
            0
        } else {
            1
        };
        assert_eq!(writes.last().unwrap().1, Value::U8(vote));
    }
}
