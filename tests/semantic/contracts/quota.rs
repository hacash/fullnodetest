use super::*;

fn take(key: u8, ordinary: bool) -> Vec<u8> {
    let mut ok = bc![P1, SUB, PU8, key, SWAP, SPUT];
    ok.extend(if ordinary {
        bc![P0, RET]
    } else {
        bc![PFALSE, RET]
    });
    branch(
        bc![PU8, key, SGET, DUP, P0, EQ],
        if ordinary {
            bc![P1, RET]
        } else {
            bc![PTRUE, RET]
        },
        ok,
    )
}

fn reserve(profile: &str) -> Vec<u8> {
    let inner = branch(
        bc![PNIL, NTCTL, 1, POP, PU8, 10, EQ],
        take(b'k', true),
        take(b'g', true),
    );
    let fail = bc![PU8, b'e', P1, SPUT, P1, RET];
    let mut outer = bc![
        ALLOC,
        1,
        PU8,
        b'k',
        SGET,
        PUT,
        0,
        PU8,
        5,
        EQ,
        PU8,
        if profile == "CROSS" { 10 } else { 11 },
        PU8,
        10,
        CHOOSE,
        CALL,
        5,
        0,
        0,
        0,
        0,
        2,
        P1,
        EQ
    ];
    let mut second = if profile == "SAVE" {
        bc![GET0]
    } else {
        bc![PU8, b'k', SGET]
    };
    second.extend(bc![DUP, P0, EQ]);
    let debit = branch(
        second,
        fail.clone(),
        bc![P1, SUB, PU8, b'k', SWAP, SPUT, P0, RET],
    );
    outer = branch(outer, fail, debit);
    branch(bc![DUP, PU8, 10, GE], inner, outer)
}
fn park(p: Address) -> Vec<u8> {
    let mut guard = guard_payer(p);
    guard.extend(bc![
        ALLOC, 2, PUT, 0, PU8, b'k', SGET, PUT, 1, PU8, b'h', SGET, GET0, EQ
    ]);
    let hold = branch(
        bc![GET1, P0, EQ],
        bc![P1, RET],
        bc![PU8, b'k', GET1, P1, SUB, SPUT, PU8, b'h', P1, SPUT, P0, RET],
    );
    let free = bc![PU8, b'k', GET1, P1, ADD, SPUT, PU8, b'h', P0, SPUT, P0, RET];
    branch(guard, bc![P0, RET], branch(bc![GET0, P1, EQ], hold, free))
}
fn checkout(p: Address) -> Vec<u8> {
    let mut menu = bc![PTRUE, RET];
    for price in (2..=6).rev() {
        let mut process = if price <= 3 {
            let mut b = bc![PNIL, NTCTL, 1, POP, PU8, b'e', SGET, P0, EQ, AST];
            b.extend(take(if price == 2 { b'k' } else { b'g' }, false));
            b
        } else {
            let mut b = bc![PU8, price, CALLTHIS, 0, 0, 0, 1];
            b.extend(if price == 6 {
                bc![POP, PFALSE, RET]
            } else {
                bc![P1, EQ, RET]
            });
            b
        };
        process.insert(0, POP as u8);
        menu = branch(bc![DUP, PBUF, 3, 0xf8, 1, price, EQ], process, menu);
    }
    let mut body = Vec::new();
    assert_item(&mut body, P0, p.as_bytes());
    body.extend(bc![P1, ITEMGET]);
    body.extend(menu);
    body
}

struct Club {
    start: Snap,
    images: [ContractSto; 2],
    cashier: Vec<u8>,
    reserve: Vec<u8>,
    park: Vec<u8>,
    drain: Vec<u8>,
}
impl Club {
    fn new(f: &Fixture, profile: &str) -> Self {
        let bridge = u(2, true, bc![CALLTHIS, 0, 0, 0, 1, RET]);
        let library = image(
            &[],
            &[],
            vec![],
            vec![u(1, false, bc![PU8, 99, RET]), bridge],
        );
        let cashier = checkout(f.p);
        let reserve = reserve(profile);
        let park = park(f.p);
        let drain = bc![PU8, b'e', SGET, P1, EQ, RET];
        let init = bc![
            PU8, b'k', PU8, 4, SPUT, PU8, b'g', P2, SPUT, PU8, b'h', P0, SPUT, PU8, b'e', P0, SPUT,
            END
        ];
        let a = image(
            &[],
            &[f.c(1)],
            vec![
                hook(0, init),
                hook(50, drain.clone()),
                hook(65, cashier.clone()),
            ],
            vec![u(1, false, reserve.clone()), u(3, true, park.clone())],
        );
        let images = [library, a];
        let start = fund(&f.setup(&images, &[]), f.p, 100_000_000_000);
        Self {
            start,
            images,
            cashier,
            reserve,
            park,
            drain,
        }
    }
    fn transact(&self, f: &Fixture, from: &Snap, src: &Row, dst: &Row, r: &Row, log: bool) -> Snap {
        let a = f.c(2);
        let mut bill = Bill(0, load(&self.images[1]));
        let mut actions = Vec::new();
        let stop = if r[4] == "ACCEPT" {
            "-"
        } else {
            match r[5] {
                "deferred" => "Deferred",
                "minimum" => "Select.min1",
                "refuse" if r[6] == "noFree" => "Main",
                "refuse" => "Payable",
                _ => unreachable!(),
            }
        };
        if r[7] == "-" {
            let hold = r[2] == "Hold";
            let body = bc![
                if hold { P1 } else { P0 },
                CALLEXT,
                1,
                0,
                0,
                0,
                3,
                P1,
                EQ,
                RET
            ];
            actions.push(main_raw(body.clone()));
            bill.add(&body);
            bill.0 += 48;
            bill.1 += 1;
            let mut choices = vec![r[5] == "unchanged"];
            if r[5] != "unchanged" {
                choices.push(hold);
                if hold {
                    choices.push(r[6] == "noFree");
                }
            }
            bill.path(&self.park, &choices);
        } else {
            let bundle = matches!(r[2], "Twin" | "Duo" | "Night");
            let mut attempts = Vec::new();
            for (i, price) in r[7].split('/').map(num::<u8>).enumerate() {
                let body = payment_body(None, a.to_addr(), price);
                let refusal = r[15 + i] == "true";
                bill.0 += 48 + 80;
                bill.1 += 1;
                bill.add(if refusal {
                    &body[..body.len() - 1]
                } else {
                    &body
                });
                let mut menu = vec![false; price as usize - 2];
                menu.push(true);
                if price <= 3 {
                    menu.push(refusal);
                }
                bill.path(&self.cashier, &menu);
                if price >= 4 {
                    let mut outer = vec![false, r[12] == "1"];
                    if r[12] == "0" {
                        outer.push(r[13] == "0");
                    }
                    bill.path(&self.reserve, &outer);
                    bill.0 += 17;
                    bill.1 += load(&self.images[0]);
                    bill.path(&self.reserve, &[true, r[10] == "k", r[11] == "0"]);
                }
                attempts.push(main_raw(body));
            }
            if bundle {
                if attempts.len() == 1 {
                    attempts.push(main_raw(payment_body(None, a.to_addr(), 2)));
                }
                actions.push(s11(attempts));
            } else {
                actions = attempts;
            }
            if r[25] == "1" {
                bill.0 += 80;
                bill.add(&self.drain);
            }
        }
        assert!(bill.0 >= num::<i64>(r[29]) && bill.1 >= num::<i64>(r[30]));
        let tx = f.tx(60 + (from.bind().height - 899_999), 99, a, actions);
        let p = Prediction::new(bill.price(num(r[31]), num(r[32])), stop)
            .movement(-100_000_000 * num::<i64>(r[20]));
        let out = run(f, from, &[tx], "", &[p], log);
        let rep = &out.reports[0];
        let expected = r[19]
            .split(['>', '/'])
            .filter(|s| *s != "D")
            .collect::<Vec<_>>();
        assert_eq!(key_trace(rep), expected);
        assert_eq!(sites(rep, NTCTL).len(), num::<usize>(r[24]));
        assert_eq!(sites(rep, SGET).len(), num::<usize>(r[26]));
        assert_eq!(sites(rep, SPUT).len(), num::<usize>(r[27]));
        if r[10] != "-" {
            let nested = rep
                .frames
                .iter()
                .filter(|fr| fr.code == self.reserve)
                .collect::<Vec<_>>();
            assert_eq!(nested.len(), 2);
            assert_eq!(nested[1].returned, Some(Value::U8(num(r[12]))));
            assert_eq!(nested[0].returned, Some(Value::U8(num(r[14]))));
        }
        check_record(
            &out.snap,
            a,
            &self.images[1],
            &ascii_status(b"kghe", &dst[6..=9]),
            100_000_000 * num::<u64>(dst[10]),
        );
        check_record(&out.snap, f.c(1), &self.images[0], &[], 0);
        let (visits, guest) = match (r[5], r[2]) {
            ("single", "Guest") => (0, 1),
            ("single" | "replace", _) => (1, 0),
            ("full", "Duo") => (1, 1),
            ("full", _) => (2, 0),
            _ => (0, 0),
        };
        let x = num::<u64>(src[11]) + visits;
        let y = num::<u64>(src[12]) + guest;
        assert_eq!((x, y), (num(dst[11]), num(dst[12])));
        assert_eq!(dst[5] == "1", x <= 4 && y <= 2);
        assert_eq!(dst[4] == "1", x == 4 && y == 2);
        out.snap
    }
}

#[test]
fn quota_graph() {
    let f = Fixture::new();
    let nodes = rows(include_str!("../../../semantics/hvm/quota-nodes.tsv"));
    let edges = rows(include_str!("../../../semantics/hvm/quota-edges.tsv"));
    let primary = cases("RQA");
    assert_eq!((nodes.len(), edges.len(), primary.len()), (276, 1932, 74));
    let edge = |id: &str, op: &str| edges.iter().find(|e| e[1] == id && e[2] == op).unwrap();
    for profile in ["FRESH", "SAVE", "CROSS"] {
        let club = Club::new(&f, profile);
        if crate::stability::requested() {
            crate::stability::traverse(
                "RQA", profile, &nodes, &edges, club.start.clone(),
                |s| s, |p, src, e, dst, _| club.transact(&f, p, src, dst, e, true),
            );
            continue;
        }
        let root = nodes
            .iter()
            .find(|n| n[1] == profile && n[2] == "1")
            .unwrap();
        for row in primary.iter().filter(|row| row[5].starts_with(profile)) {
            verify(row[0], "BLOCK", || {
                let witness = row[6]
                    .split_once("via ")
                    .unwrap()
                    .1
                    .split('.')
                    .next()
                    .unwrap();
                let mut snap = club.start.clone();
                let mut src = root;
                for op in witness.split(',').filter(|s| *s != "start") {
                    let e = edge(src[0], op);
                    let dst = &nodes[index(e[3])];
                    snap = club.transact(&f, &snap, src, dst, e, false);
                    src = dst;
                }
                let e = &edges[index(row[15].split(',').next().unwrap())];
                assert_eq!(src[0], e[1]);
                assert_eq!(row[8], e[4]);
                let dst = &nodes[index(e[3])];
                let out = club.transact(&f, &snap, src, dst, e, true);
                let op = row[13]
                    .strip_prefix("Next block ")
                    .or_else(|| row[13].strip_prefix("Sibling "))
                    .unwrap()
                    .split(' ')
                    .next()
                    .unwrap();
                let next = edge(dst[0], op);
                assert!(row[13].contains(next[3]));
                club.transact(&f, &out, dst, &nodes[index(next[3])], next, false);
            });
        }
        finish();
        for src in nodes.iter().filter(|n| n[1] == profile) {
            let mut parent = club.start.clone();
            verify(src[0], "BLOCK", || {
                let mut node = root;
                if src == root {
                    let setup = Club::new(&f, profile);
                    assert_eq!(setup.start.bind().height, parent.bind().height);
                }
                for op in src[3].split(',').filter(|s| *s != "-") {
                    let transition = edge(node[0], op);
                    let dst = &nodes[index(transition[3])];
                    parent = club.transact(&f, &parent, node, dst, transition, true);
                    node = dst;
                }
                assert_eq!(node[0], src[0]);
                note(format!("{} via {}", src[0], src[3]));
            });
            for e in edges.iter().filter(|e| e[1] == src[0]) {
                let next = &nodes[index(e[3])];
                verify(e[0], "BLOCK", || {
                    note(format!(
                        "{} via {}: {} -> {}",
                        src[0], src[3], e[2], next[0]
                    ));
                    club.transact(&f, &parent, src, next, e, true);
                });
            }
        }
    }
    finish();
}
