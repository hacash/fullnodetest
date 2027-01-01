//! Six grant policies, all permutations, all joins and cuts, and a fresh B.
use super::tickets::price;
use super::*;

pub(super) struct Grant<'a> {
    w: &'a World,
    profile: &'a str,
    lock: Vec<u8>,
    x: Address,
    pub(super) parent: Snap,
}
impl<'a> Grant<'a> {
    pub(super) fn new(w: &'a World, profile: &'a str) -> Self {
        let k = [raw("4026622215"), w.v.encode(), raw("a34624622201aaa3a1ee")].concat();
        assert_eq!(k.len(), 36);
        let lock = if profile == "PIN" {
            [raw("4027622203f80102a3e424"), k, raw("2aee")].concat()
        } else {
            k
        };
        let (x, _) = proof(&lock, 0xaa);
        let payable = [
            raw("4024622215"),
            addr(&w.i).encode(),
            raw("a2e40d"),
            raw("256226469628090142259738ee"),
            raw("25259625622203f80101a3ee"),
        ]
        .concat();
        let deferred = [
            raw("25289626972203f801"),
            vec![if profile == "VETO" { 3 } else { 4 }, 0xa2, 0xee],
        ]
        .concat();
        assert_eq!((payable.len(), deferred.len()), (54, 12));
        let base = w.parent(H, 100 * HAC, deferred, payable);
        let parent = fund(&fund(&base, x, 9 * HAC), addr(&w.i), 2 * HAC);
        Self {
            w,
            profile,
            lock,
            x,
            parent,
        }
    }
    fn tx(&self, op: u8, index: u64) -> Tx {
        self.tx_with(op, index, 57)
    }
    pub(super) fn tx_with(&self, op: u8, index: u64, m: u8) -> Tx {
        let w = self.w;
        if op == b'A' {
            return w.tx(m, index, Some(&w.i), vec![transfer(addr(&w.i), w.v, HAC)]);
        }
        let c = op == b'C';
        let mut actions = vec![];
        if !c || self.profile != "OMIT" {
            let witness = if c && self.profile == "TAG" {
                0xbb
            } else {
                0xaa
            };
            actions.push(proof(&self.lock, witness).1);
        }
        let g = guard(H, H + if self.profile == "LOOSE" { 2 } else { 1 });
        let t = transfer(self.x, w.v, if c { 3 * HAC } else { 2 * HAC });
        actions.push(one(vec![all(vec![g, t]), maincall(vec![0xef])]));
        w.tx(m, index, None, actions)
    }
    pub(super) fn check(&self, snap: &Snap, kept: &str) {
        let w = self.w;
        let mut status = vec![];
        if kept.contains(".q1.") {
            status.push((1, Value::U8(1)));
        }
        if !kept.contains(".rn.") {
            status.push((2, price(at(kept, ".r") as u8)));
        }
        w.status(snap, &status);
        for (a, label) in [(addr(&w.i), "I"), (self.x, "X"), (w.v, "V")] {
            assert_eq!(zbal(snap, a), at(kept, label) * HAC);
        }
    }
    pub(super) fn trace(&self, report: &Report, op: u8, effect: &str) {
        if op == b'A' {
            assert_eq!(effect, "grant");
            assert_eq!(puts(report), vec![(1, Value::U8(1))]);
            assert_eq!(report.frames.len(), 1);
            assert_eq!(sites(report, 9).count(), 0);
            return;
        }
        if effect == "noProof" {
            assert!(report.frames.is_empty());
            return;
        }
        let lock = &report.frames[0];
        assert_eq!(lock.code, self.lock);
        let Value::Tuple(t) = &lock.initial[0] else {
            panic!("missing witness")
        };
        let face = if op == b'B' { 2 } else { 3 };
        let witness = if self.profile == "TAG" && op == b'C' {
            0xbb
        } else {
            0xaa
        };
        assert_eq!(
            t.as_slice(),
            &[
                Value::Bytes(vec![witness]),
                Value::U16(14),
                Value::Address(self.w.v),
                price(face),
                Value::Nil
            ]
        );
        let refused = matches!(effect, "lockTag" | "lockFace");
        let drain = matches!(effect, "paid" | "stale" | "late" | "veto");
        assert_eq!(lock.returned, Some(Value::Bool(refused)));
        let mut writes = vec![];
        if !refused {
            writes.push((2, price(face)));
            assert_eq!(
                report.frames[1].returned,
                Some(Value::Bool(effect == "noGrant"))
            );
        }
        assert_eq!(sites(report, 9).count(), usize::from(!refused));
        let mut expected_gets = vec![];
        if !refused {
            expected_gets.push(if effect == "noGrant" {
                Value::Nil
            } else {
                Value::U8(1)
            });
        }
        if drain {
            writes.push((1, Value::Nil));
            expected_gets.push(price(face));
            assert_eq!(
                report.frames.last().unwrap().returned,
                Some(Value::Bool(effect == "veto"))
            );
        } else {
            assert_eq!(report.frames.last().unwrap().code, [0xef]);
        }
        assert_eq!(puts(report), writes);
        assert_eq!(
            sites(report, 0x97)
                .map(|(_, s)| reply(s).unwrap().clone())
                .collect::<Vec<_>>(),
            expected_gets
        );
    }
    fn probe(&self, head: &Snap, text: &str) {
        let args: Vec<_> = text.split(", ").collect();
        let effect = args[1];
        let mut cost = match effect {
            "noGrant" => [433, 66, 128, 160],
            "expired" => [433, 66, 136, 160],
            "late" | "paid" => [663, 68, 192, 120],
            _ => panic!("unknown next probe {text}"),
        };
        if self.profile == "PIN" {
            cost[0] += 8;
            cost[1] += 6;
        }
        let bill = Bill {
            cost,
            stop: "-",
            delta: 0,
            bitmap: if cost[3] == 160 { "02" } else { "03+01" },
        };
        assert_eq!(bill.gross(), at(text, "U="));
        let (after, reports) = self.w.run(head, &[self.tx(b'B', 10)], &[bill]);
        self.trace(&reports[0], b'B', effect);
        self.check(&after, args[3]);
        assert_eq!(after.bind().height, at(text, "at "));
    }
}

pub(super) fn bill(r: &Row) -> Bill {
    let bitmap = match r[18] {
        "grant" | "noProof" => "-",
        "paid" | "stale" | "late" | "veto" => "03+01",
        _ => "02",
    };
    let cost = vector(r, 11);
    assert_eq!(r[15], "0");
    Bill {
        cost,
        delta: 0,
        stop: r[10],
        bitmap,
    }
}

fn history(rows: &[Row], primary: Option<&Row>) -> (bool, bool) {
    let (profile, order, cuts) = (rows[0][1], rows[0][2], rows[0][3]);
    let w = World::new(&format!("SGX/{profile}"));
    let grant = Grant::new(&w, profile);
    let heights = [
        H,
        H + u64::from(cuts.starts_with('C')),
        H + cuts.matches('C').count() as u64,
    ];
    let txs = order
        .bytes()
        .enumerate()
        .map(|(i, op)| grant.tx(op, i as u64))
        .collect::<Vec<_>>();
    let mut head = grant.parent.clone();
    let mut retained = 0usize;
    let mut gross = 0;
    let mut confirmed = rows[0][7];
    grant.check(&head, confirmed);
    for group in rows.chunk_by(|a, b| a[5] == b[5]) {
        let start = retained;
        let height = num(group[0][5]);
        assert_eq!(height, head.bind().height + 1);
        let count = heights.iter().filter(|h| **h == height).count();
        let bills = group.iter().map(bill).collect::<Vec<_>>();
        let (after, reports) = w.run(&head, &txs[start..start + count], &bills);
        for (i, (r, log)) in group.iter().zip(&reports).enumerate() {
            assert_eq!(num(r[4]), (start + i + 1) as u64);
            assert_eq!(r[7], if i == 0 { confirmed } else { group[i - 1][8] });
            assert_eq!(r[6].as_bytes(), &order.as_bytes()[start + i..start + i + 1]);
            grant.trace(log, order.as_bytes()[start + i], r[18]);
        }
        if bills.last().unwrap().accept() {
            retained += count;
            gross += bills.iter().map(|b| b.gross()).sum::<u64>();
            confirmed = group.last().unwrap()[8];
        }
        grant.check(&after, confirmed);
        head = after;
    }
    for (index, tx) in txs.iter().enumerate() {
        let actual = CoreStateRead::wrap(&reader(&head))
            .tx_exist(&tx.id())
            .unwrap()
            .map(|h| h.uint());
        assert_eq!(actual, (index < retained).then_some(heights[index]));
    }
    let accepted = retained == 3;
    let met = confirmed.ends_with(".a1b2c0l0o0");
    if let Some(row) = primary {
        assert!(row[7].starts_with(&format!("{order} {cuts} ")));
        assert!(row[10].contains(confirmed));
        assert_eq!(at(row[10], "Head "), head.bind().height);
        assert_eq!(row[10].contains("MET"), met);
        assert_eq!(row[8] == "ACCEPT", accepted);
        assert_eq!(at(row[12], "retained U="), gross);
        assert_eq!(
            at(row[12], "refund "),
            reserve(57) * retained as u64 - gross * PRICE
        );
        w.check_primary(&head, row);
        grant.probe(&head, row[13]);
    }
    (accepted, met)
}

#[test]
fn sgx_every_order_and_cut() {
    let steps = table(include_str!("../../../semantics/hvm/grant-sequence.tsv"));
    let primary = cases("SGX");
    assert_eq!((steps.len(), primary.len()), (404, 74));
    let mut totals = [0; 4];
    for group in steps.chunk_by(|a, b| a[1..4] == b[1..4]) {
        let terminal = group.last().unwrap()[0];
        let row = primary.iter().find(|row| row[15].starts_with(terminal));
        let check = || {
            note(group.iter().map(|r| r[0]).collect::<Vec<_>>().join(","));
            let (accepted, met) = history(group, row);
            totals[0] += 1;
            totals[1] += usize::from(accepted);
            totals[2] += usize::from(met);
            totals[3] += usize::from(row.is_some());
        };
        if let Some(row) = row {
            verify(row[0], "BLOCK", check);
        } else {
            verify(terminal, "BLOCK", check);
        }
    }
    finish();
    assert_eq!(totals, [144, 113, 43, 74]);
}
