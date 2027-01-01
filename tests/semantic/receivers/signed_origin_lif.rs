//! Execute the actual next operation or sibling named in each LIF prediction.
//! All the branches of a case are independent, including opposite view results.
use super::*;

#[derive(Clone)]
struct Position {
    head: Snap,
    images: Vec<ContractSto>,
    serial: u64,
}

fn books(w: &World, b: &Booking, pos: &Position, expected: [u8; 3]) {
    let [a, y, r] = expected;
    let mut first = vec![];
    if a != 0 {
        first.push((X, Value::U8(a)));
    }
    if r != 0 {
        first.push((R, Value::U8(r)));
    }
    let mut second = vec![];
    if y != 0 {
        second.push((X, Value::U8(y)));
    }
    state_is(&pos.head, w.c(5), &first);
    state_is(&pos.head, w.c(6), &second);
    assert_eq!(zbal(&pos.head, w.a(5)), u64::from(a) * HAC);
    assert_eq!(zbal(&pos.head, w.a(6)), u64::from(y) * HAC);
    assert_eq!(zbal(&pos.head, b.script), u64::from(32 - a - y) * HAC);
    for (i, img) in pos.images.iter().enumerate() {
        check_image(&pos.head, w.c(i as u32 + 1), img);
    }
}

fn assemble(
    b: &Booking,
    w: &World,
    images: &mut [ContractSto],
    serial: u64,
    q: &str,
    short: bool,
) -> Tx {
    if q == "W M(a) K[M(b),M(d)]" {
        // LIF-020 drops only the repeated b. The K arm and d are still present.
        return w.tx(
            99,
            serial,
            None,
            vec![
                b.proof.clone(),
                b.booking(w, "a"),
                one(vec![b.booking(w, "b"), b.booking(w, "d")]),
            ],
        );
    }
    b.transaction(w, q, serial, short, images)
}

// Recreate every primary block in its original order, signed payload and
// placement. A rejected block leaves both the tip and the edit queue intact.
fn primary(w: &World, b: &Booking, row: &Row, origin: &Position) -> Position {
    let mut p = origin.clone();
    let n = at(row[0], "LIF-");
    for (requests, amounts) in row[7].split(" // ").zip(row[12].split(" // ")) {
        let mut images = p.images.clone();
        let mut txs = vec![];
        for q in requests.split(" / ") {
            txs.push(assemble(
                b,
                w,
                &mut images,
                p.serial,
                q,
                n == 58 && q.starts_with("W "),
            ));
            p.serial += 1;
        }
        let reject_block = amounts.starts_with("!(");
        let items = if reject_block {
            &amounts[2..amounts.len() - 1]
        } else {
            amounts
        };
        let items = items.split(" / ").collect::<Vec<_>>();
        let bills = items
            .iter()
            .enumerate()
            .map(|(i, t)| {
                let failed = reject_block && i + 1 == items.len();
                let delta = if t.contains('V') && !t.contains("V!") {
                    if t.contains('+') { -2 } else { -1 }
                } else {
                    0
                };
                Bill::subtotal(if failed { reject(n) } else { "-" }, delta)
            })
            .collect::<Vec<_>>();
        let (after, logs) = w.run(&p.head, &txs, &bills);
        for (item, t) in items.iter().zip(&logs) {
            verify_cost(item, t);
        }
        if !reject_block {
            p.images = images;
        }
        p.head = after;
    }
    p
}

fn next(w: &World, b: &Booking, row: &Row, root: &Position) {
    let n = at(row[0], "LIF-");
    let tip = primary(w, b, row, root);
    let branch = |base: &'static str,
                  sequence: &'static str,
                  endpoint: [u8; 3],
                  payment: &'static str,
                  stop: &'static str| {
        note(format!("NEXT {base} {sequence}"));
        let mut p = match base {
            "TIP" => tip.clone(),
            "ROOT" => root.clone(),
            _ => unreachable!(),
        };
        let before = (zbal(&p.head, addr(&w.i)), zbal(&p.head, w.o));
        let mut views = 0;
        let mut hits = [0usize; 4];
        let groups = sequence.split(" // ").collect::<Vec<_>>();
        for (j, group) in groups.iter().enumerate() {
            let mut images = p.images.clone();
            let mut txs = vec![];
            let mut bills = vec![];
            let requests = group.split(" / ").collect::<Vec<_>>();
            for (i, q) in requests.iter().enumerate() {
                let tx = assemble(b, w, &mut images, p.serial, q, false);
                p.serial += 1;
                let delta = if q.starts_with("V(") {
                    views += 1;
                    match payment {
                        "C" => -1,
                        "F" => -2,
                        _ => panic!("missing payment"),
                    }
                } else {
                    0
                };
                txs.push(tx);
                let last = j + 1 == groups.len() && i + 1 == requests.len();
                bills.push(Bill::subtotal(if last { stop } else { "-" }, delta));
            }
            let (after, logs) = w.run(&p.head, &txs, &bills);
            if bills.last().unwrap().accept() {
                p.images = images;
            }
            p.head = after;
            for t in logs {
                for f in &t.frames {
                    if f.code.starts_with(&bc![PBUF, 45]) {
                        hits[0] += 1;
                    }
                    if let [Value::Tuple(v)] = f.initial.as_slice() {
                        match v.len() {
                            5 => hits[1] += 1,
                            2 => hits[2] += 1,
                            _ => (),
                        }
                    }
                }
                hits[3] += ctl(&t, 41).count();
            }
        }
        note(format!("COUNTS {hits:?}"));
        match n {
            10 | 11 => assert_eq!(hits, [1, 3, 3, 3]),
            15 => assert_eq!(hits, [4, 6, 6, 2]),
            17 => assert_eq!(hits, [5, 7, 4, 2]),
            _ => (),
        }
        assert_eq!(views, usize::from(payment != "-"));
        assert_eq!(
            zbal(&p.head, addr(&w.i)),
            before.0 + u64::from(payment == "C")
        );
        assert_eq!(zbal(&p.head, w.o), before.1 + 2 * u64::from(payment == "F"));
        books(w, b, &p, endpoint);
    };
    let booking = [4, 2, 32];
    let reverse = [4, 2, 23];
    let upgraded = [8, 4, 36];
    let small = [5, 4, 6];
    let empty = [0, 0, 0];
    match n {
        1 => branch("TIP", "V(4,2,32)", booking, "C", "-"),
        2 => branch("TIP", "V(4,2,32)", reverse, "F", "-"),
        3 => {
            branch("TIP", "V(4,2,2)", [4, 2, 2], "C", "-");
            branch("TIP", "V(4,2,23)", [4, 2, 2], "F", "-");
        }
        4 | 10 | 11 => branch("ROOT", "W M(abc)", booking, "-", "-"),
        5 => branch("TIP", "V(0,0,0)", empty, "C", "-"),
        6 => branch("TIP", "W M(acb)", reverse, "-", "-"),
        7 => branch("TIP", "V(3,2,0)", [3, 2, 0], "C", "-"),
        8 => {
            branch("TIP", "V(4,2,2)", [4, 2, 2], "C", "-");
            branch("ROOT", "W M(cab) // V(4,2,2)", [4, 2, 2], "C", "-");
        }
        9 => branch("TIP", "V(0,2,0) / W M(ab)", [1, 4, 2], "C", "-"),
        12 => {
            branch("TIP", "X", reverse, "-", "Change.true");
            branch("ROOT", "T // X", booking, "-", "-");
        }
        13 => branch("TIP", "V(1,4,4)", [1, 4, 4], "C", "-"),
        14 => branch("TIP", "V(5,4,32)", [5, 4, 32], "C", "-"),
        15 => branch("ROOT", "T[5]", [1, 4, 4], "-", "-"),
        16 | 23 => branch("TIP", "V(1,2,2)", [1, 2, 2], "C", "-"),
        17 => branch("ROOT", "U4 / T", [1, 2, 2], "-", "-"),
        18 => branch("TIP", "T", booking, "-", "-"),
        19 => branch("TIP", "U6 / T", booking, "-", "-"),
        20 => branch("TIP", "W M(a) K[M(b),M(d)]", [1, 2, 2], "-", "-"),
        21 => branch(
            "TIP",
            "U6 // W M(a) K[M(bb),M(d),M(b)]",
            [1, 2, 2],
            "-",
            "IntentAlreadyOpen",
        ),
        22 => branch("TIP", "U4 / W M(ab)", [1, 2, 2], "-", "-"),
        24 => branch("TIP", "V(4,2,32)", [1, 4, 4], "F", "-"),
        25 => branch("TIP", "V!(4,2,32)", booking, "-", "-"),
        26 => branch("TIP", "T / V!(4,2,32)", booking, "-", "-"),
        27 => branch("TIP", "T+ / V!(4,2,23)", reverse, "-", "-"),
        28 => {
            // Check both the tip at H and a placement after T inside H.
            branch("TIP", "V(4,2,32)", booking, "C", "-");
            branch("ROOT", "T / V(4,2,32)", booking, "C", "-");
        }
        29 => branch("TIP", "V(4,2,32)", [8, 4, 32], "F", "-"),
        30 => branch("TIP", "X", [4, 4, 32], "-", "-"),
        31 | 32 => branch("TIP", "T / X", booking, "-", "-"),
        33 => branch("TIP", "Y", [0, 2, 0], "-", "-"),
        34 => branch("TIP", "W M(ab) / Y", [1, 2, 2], "-", "-"),
        35 => branch("TIP", "T", [8, 4, 32], "-", "-"),
        36 => branch("TIP", "Y // T", booking, "-", "D.true"),
        37 | 45 => branch("TIP", "V(8,4,32)", upgraded, "F", "-"),
        38 => branch("TIP", "V(8,4,36)", [8, 4, 63], "F", "-"),
        39 => branch("TIP", "V(5,6,4)", [5, 6, 8], "F", "-"),
        40 | 52 => branch("TIP", "V!(5,4,6)", small, "-", "-"),
        41 | 55 => branch("TIP", "X", booking, "-", "-"),
        42 => branch("TIP", "U6 / T / X", [9, 8, 32], "-", "-"),
        43 => branch("TIP", "T", upgraded, "-", "-"),
        44 => {
            branch("TIP", "X // T", [8, 4, 32], "-", "D.true");
            branch("TIP", "X // Z+ / T", [12, 6, 36], "-", "-");
        }
        46 => branch("TIP", "V!(9,6,36)", [9, 6, 36], "-", "-"),
        47 => branch("TIP", "T / V!(6,6,6)", [6, 6, 6], "-", "-"),
        48 => branch("TIP", "Z+ / T", upgraded, "-", "-"),
        49 => branch("TIP", "T", booking, "-", "D.true"),
        50 => branch("TIP", "X / T", upgraded, "-", "-"),
        51 => {
            branch("TIP", "V!(0,0,0)", empty, "-", "-");
            branch("TIP", "X", empty, "-", "Change.true");
        }
        53 => branch("TIP", "W M(a) K[M(bc),M(d)]", upgraded, "-", "-"),
        54 => branch("TIP", "W M(a) K[M(bc),M(d)]", [8, 4, 32], "-", "-"),
        56 => branch("TIP", "U4 / T", [5, 4, 2], "-", "-"),
        57 => branch("TIP", "W M(a) W K[M(bc),M(d)]", empty, "-", "W.duplicate"),
        58 => branch("TIP", "W K[All[K[K[M(ab)]],H1],M(d)]", small, "-", "-"),
        59 => branch("TIP", "V(5,4,6)", small, "C", "-"),
        60 => {
            branch("TIP", "U6 / Ycap // T", booking, "-", "D.true");
            branch("TIP", "U6 / Ycap // X / T", upgraded, "-", "-");
        }
        _ => unreachable!(),
    }
}

#[test]
fn signed_origin_lif_next() {
    let w = World::new("lif");
    let b = Booking::new(&w);
    let root = Position {
        head: b.start.clone(),
        images: b.images.clone(),
        serial: 0,
    };
    for row in cases("LIF") {
        verify(&format!("ORIGIN.NEXT.{}", row[0]), "BLOCK", || {
            next(&w, &b, &row, &root)
        });
    }
    finish();
}
