//! Inline script spends with provisional reimbursement and a shared proof.
use super::*;
type Window = (u64, u64);
const USUAL: Window = (12_000, 21_000);
const STRICT: Window = (16_000, 19_500);
const ANY: Window = (0, 10_000_006_000);

fn piv_policy(name: &str) -> (&'static str, Window, Window, Window) {
    match name {
        "OFFER" => ("AF BG N", USUAL, ANY, ANY),
        "QUOTE" => ("AF BG N", ANY, USUAL, ANY),
        "PRIOR" => ("BG AF N", USUAL, ANY, ANY),
        "REVIEW" => ("AF BG N", USUAL, ANY, STRICT),
        "CHECK" => ("AF BG N", USUAL, STRICT, ANY),
        "EARLY" => ("FA GB N", USUAL, ANY, STRICT),
        "BOTH" => ("FA GB N", USUAL, STRICT, STRICT),
        "EXACT" => ("AF BG N", (0, 5999), ANY, (2000, 2000)),
        "PARK" => ("AF BG N Z", ANY, (300_000, 2_000_000), (305_000, 2_000_000)),
        "WIDE" => ("BG AF N", (4_294_967_296, 10_000_000_000), ANY, ANY),
        "BRIDGE" => ("BG AF N Z", (300_000, 53_700_000), ANY, ANY),
        "ADVANCE" => ("AF BG R", ANY, USUAL, ANY),
        "DIRECT" => ("AF BG T", USUAL, ANY, ANY),
        _ => panic!("unknown script policy {name}"),
    }
}

pub(super) struct Script {
    pub x: Address,
    lock: Vec<u8>,
    pub(super) y: Vec<u8>,
    pub(super) d: Vec<u8>,
}
impl Script {
    pub fn new(w: &World, profile: &str, paired: bool) -> Self {
        let (k, y, d, gate_y, gate_d, first) = if paired {
            let k = if matches!(profile, "BLOCK" | "REPLACE" | "FREEZE") {
                (4_294_967_296, 4_298_967_296)
            } else {
                (500_000, 4_500_000)
            };
            let any = (0, 10_000_002_000);
            let y = if profile == "EARLY" {
                (1_000_000, 2_500_000)
            } else {
                any
            };
            let d = if profile == "VETO" {
                (1_002_000, 2_502_000)
            } else {
                any
            };
            (
                k,
                y,
                d,
                matches!(profile, "ONCE" | "RIVAL" | "BLOCK" | "OMIT"),
                profile == "DRAIN",
                profile == "FREEZE",
            )
        } else {
            let (_, k, y, d) = piv_policy(profile);
            (k, y, d, false, false, false)
        };
        let test = |(lo, hi): Window| {
            [
                q(w.p),
                raw("402208"),
                lo.to_be_bytes().to_vec(),
                raw("33a4462208"),
                hi.to_be_bytes().to_vec(),
                raw("33a5a1"),
            ]
            .concat()
        };
        let lock = [
            raw("2662402215"),
            w.p.encode(),
            raw("a3462215"),
            w.v.encode(),
            raw("a3a0"),
            test(k),
            raw("a1ee"),
        ]
        .concat();
        let y = [
            raw("256225469628090142"),
            raw(if gate_y { "269738a8" } else { "" }),
            test(y),
            raw(if gate_y { "a1ee" } else { "ee" }),
        ]
        .concat();
        let d = [
            raw(if first {
                "269738a8e404"
            } else if gate_d {
                "269738a8"
            } else {
                ""
            }),
            raw("26259796"),
            test(d),
            raw(if gate_d { "a1ee" } else { "ee" }),
        ]
        .concat();
        assert_eq!(lock.len(), 108);
        assert_eq!(y.len(), if gate_y { 68 } else { 63 });
        assert_eq!(
            d.len(),
            if first {
                64
            } else if gate_d {
                63
            } else {
                58
            }
        );
        let (x, _) = proof(&lock, 0xaa);
        Self { x, lock, y, d }
    }
    pub fn parent(&self, w: &World, height: u64, p: u64, amount: u64) -> Snap {
        fund(
            &w.parent(height, p, self.d.clone(), self.y.clone()),
            self.x,
            amount,
        )
    }
    pub fn rsp_tx(&self, w: &World, profile: &str, step: u64, m: u8) -> Tx {
        let rival = step == 2 && matches!(profile, "BLOCK" | "REPLACE" | "FREEZE");
        let witness = if rival || (step == 2 && profile == "RIVAL") {
            0xbb
        } else {
            0xaa
        };
        let mut actions = vec![];
        if profile != "OMIT" || step == 1 {
            actions.push(proof(&self.lock, witness).1);
        }
        let t = transfer(self.x, w.v, if rival { 6000 } else { 8000 });
        actions.push(one(vec![
            all(vec![t, income(self.x, 2000)]),
            maincall(vec![0xef]),
        ]));
        w.tx(m, step, None, actions)
    }
    pub(super) fn piv_tx(&self, w: &World, profile: &str, m: u8) -> Tx {
        let child = |name: u8| match name {
            b'A' | b'B' | b'R' => income(self.x, face(name)),
            b'F' | b'G' | b'T' | b'N' => transfer(self.x, w.v, face(name)),
            b'Z' => maincall(vec![0xef]),
            _ => unreachable!(),
        };
        let choices = piv_policy(profile)
            .0
            .split_whitespace()
            .map(|choice| {
                if choice.len() == 1 {
                    child(choice.as_bytes()[0])
                } else {
                    all(choice.bytes().map(child).collect())
                }
            })
            .collect();
        w.tx(m, 0, None, vec![proof(&self.lock, 0xaa).1, one(choices)])
    }

    pub fn check(&self, w: &World, head: &Snap, kept: &str) {
        let a = at(kept, "X");
        let b = at(kept, "V");
        assert_eq!(zbal(head, self.x), a);
        assert_eq!(zbal(head, w.v), b);
        let entries = kept
            .split('.')
            .skip(2)
            .filter(|f| !f.ends_with('-'))
            .map(|f| {
                (
                    if f.starts_with('r') { 1 } else { 2 },
                    Value::Bytes(raw(&f[1..])),
                )
            })
            .collect::<Vec<_>>();
        w.status(head, &entries);
    }

    pub fn trace(&self, w: &World, report: &Report, r: &Row, y: u64, paired: bool) {
        let reads = if paired { r[15] } else { r[13] };
        let expected = reads
            .split('/')
            .filter(|s| *s != "-")
            .map(|v| y + if v.contains("y+") { at(v, "y+") } else { 0 })
            .collect::<Vec<_>>();
        let actual = balances(report, w.p);
        note(format!("provisional P reads {actual:?}"));
        assert_eq!(actual, expected);
        let labels = reads.split('/').filter(|s| *s != "-");
        let mut writes = vec![];
        let mut registrations = 0;
        let mut seen = report.frames.iter().filter(|f| f.code != [0xef]);
        for label in labels {
            let f = seen.next().unwrap();
            let (name, suffix) = label.split_once('(').unwrap();
            let prefix = name.as_bytes()[0];
            let refusal = suffix.ends_with("lo") || suffix.ends_with("hi");
            let amount = if paired {
                if r[19] == "F" { 6000 } else { 8000 }
            } else {
                face(name.as_bytes()[1])
            };
            let received = Value::Bytes(zhu(amount).encode());
            match prefix {
                b'K' => {
                    assert_eq!(f.code, self.lock);
                    let Value::Tuple(tuple) = &f.initial[0] else {
                        panic!("missing lock tuple")
                    };
                    let debit = name.as_bytes()[1];
                    let to_main = matches!(debit, b'A' | b'B' | b'R');
                    let witness = if paired && r[20] == "bb" { 0xbb } else { 0xaa };
                    let amt = if paired && debit == b'A' {
                        2000
                    } else {
                        amount
                    };
                    assert_eq!(
                        tuple.as_slice(),
                        &[
                            Value::Bytes(vec![witness]),
                            Value::U16(if to_main { 13 } else { 14 }),
                            Value::Address(if to_main { w.p } else { w.v }),
                            Value::Bytes(zhu(amt).encode()),
                            Value::Nil
                        ]
                    );
                    assert_eq!(f.returned, Some(Value::Bool(refusal)));
                }
                b'Y' => {
                    assert_eq!(f.code, self.y);
                    registrations += 1;
                    writes.push((1, received));
                    let occupied = paired && r[25].contains("Ygetd=f");
                    assert_eq!(f.returned, Some(Value::Bool(refusal || occupied)));
                }
                b'D' => {
                    assert_eq!(f.code, self.d);
                    if !paired || !r[25].contains("skipCopy") {
                        writes.push((2, received));
                    }
                    let occupied = paired && r[1] == "DRAIN" && r[25].contains("Dgetd=f");
                    assert_eq!(f.returned, Some(Value::Bool(refusal || occupied)));
                }
                _ => unreachable!(),
            }
        }
        assert!(seen.next().is_none());
        assert_eq!(puts(report), writes);
        assert_eq!(sites(report, 9).count(), registrations);
        let fallback = if paired { r[13] == "Z" } else { r[16] == "Z" };
        assert_eq!(
            report.frames.iter().filter(|f| f.code == [0xef]).count(),
            usize::from(fallback)
        );
        if paired {
            let expected = r[25]
                .split('/')
                .filter(|s| s.contains("get"))
                .map(|s| {
                    let suffix = s.split_once('=').unwrap().1;
                    if suffix == "-" {
                        Value::Nil
                    } else {
                        Value::Bytes(raw(suffix))
                    }
                })
                .collect::<Vec<_>>();
            let actual = sites(report, 0x97)
                .map(|(_, s)| reply(s).unwrap().clone())
                .collect::<Vec<_>>();
            assert_eq!(actual, expected);
        }
    }
}

fn face(name: u8) -> u64 {
    match name {
        b'A' => 6000,
        b'B' | b'R' => 2000,
        b'F' => 4000,
        b'G' | b'T' => 8000,
        b'N' => 10_000,
        _ => unreachable!(),
    }
}
fn piv(r: &Row, y: u64, height: u64, m: u8, primary: Option<&Row>) {
    let w = World::new(&format!("PIV/{}", r[1]));
    let script = Script::new(&w, r[1], false);
    note(format!("{} m={m} y={y}", r[0]));
    let parent = script.parent(&w, height, y + reserve(m), 20_000);
    let bill = Bill::local(r, 6).selected(r[17]);
    let (head, logs) = w.run(&parent, &[script.piv_tx(&w, r[1], m)], &[bill]);
    script.trace(&w, &logs[0], r, y, false);
    script.check(&w, &head, r[14]);
    assert_eq!(
        r[12] == "MET",
        bill.accept() && zbal(&head, w.v) == 8000 && bill.delta == 2000
    );
    assert_eq!(bill.gross(), num(r[25]));
    if let Some(row) = primary {
        assert_eq!(at(row[6], "P="), y + reserve(m));
        assert_eq!(r[4], row[8]);
        assert_eq!(at(row[12], "U="), bill.gross());
        assert!(row[10].contains(r[14]));
        w.check_primary(&head, row);
    }
}
#[test]
fn piv_script_windows() {
    let rows = table(include_str!("../../../semantics/hvm/script-reads.tsv"));
    let primary = cases("PIV");
    assert_eq!((rows.len(), primary.len()), (83, 83));
    for row in &primary {
        verify(row[0], "BLOCK", || {
            let r = rows.iter().find(|r| row[15].starts_with(r[0])).unwrap();
            let y = at(row[15], "y=");
            assert!((num(r[2])..=num(r[3])).contains(&y));
            piv(r, y, H, 57, Some(row));
            let next = row[13];
            let other_y = at(next, "y=");
            let other = &rows[at(next, "LOCKR-") as usize - 1];
            assert_eq!(other[1], r[1]);
            assert!((num(other[2])..=num(other[3])).contains(&other_y));
            assert!(next.contains(if other[4] == "ACCEPT" {
                other[11]
            } else {
                other[5]
            }));
            assert_eq!(at(next, "U="), num(other[25]));
            let m = if next.starts_with("Same x") {
                let m = at(next, "m=") as u8;
                assert_eq!(reserve(m) + other_y, reserve(57) + y);
                m
            } else {
                57
            };
            piv(other, other_y, H, m, None);
        });
    }
    for r in &rows {
        verify(r[0], "BLOCK", || {
            for y in endpoints(r, 2) {
                for (h, m) in [(H, 57), (H + 1, 58), (H + 1, 99)] {
                    piv(r, y, h, m, None);
                }
            }
        });
    }
    finish();
}
