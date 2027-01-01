use super::*;

fn service(p: Address) -> Vec<u8> {
    let fail = bc![P1, RET];
    let ok = bc![P0, RET];
    let old_take = branch(
        bc![GET1, GET2, SUB, GET0, LT],
        fail.clone(),
        bc![PBUF, 1, b'k', GET1, GET0, SUB, SPUT, P0, RET],
    );
    let new_take = branch(
        bc![GET1, GET0, LT],
        fail.clone(),
        bc![PBUF, 1, b'm', GET1, GET0, SUB, SPUT, P0, RET],
    );
    let hold = branch(
        bc![GET1, P0, EQ],
        fail.clone(),
        branch(
            bc![GET2, P1, EQ],
            ok.clone(),
            bc![PBUF, 1, b'h', P1, SPUT, P0, RET],
        ),
    );
    let drop = branch(
        bc![GET2, P0, EQ],
        ok.clone(),
        bc![PBUF, 1, b'h', P0, SPUT, P0, RET],
    );
    let claim = branch(
        bc![GET2, P0, EQ],
        fail.clone(),
        bc![
            PBUF, 1, b'k', GET1, P1, SUB, SPUT, PBUF, 1, b'h', P0, SPUT, P0, RET
        ],
    );
    let old = branch(
        bc![
            POP, PBUF, 1, b'k', SGET, PUT, 1, PBUF, 1, b'h', SGET, PUT, 2, GET0, P2, LE
        ],
        old_take,
        branch(
            bc![GET0, P3, EQ],
            hold,
            branch(bc![GET0, PU8, 4, EQ], drop, claim),
        ),
    );
    let new = branch(
        bc![PUT, 1, GET0, P2, LE],
        new_take,
        branch(bc![GET0, PU8, 4, EQ], ok, fail),
    );
    let mut b = guard_payer(p);
    b.extend(bc![ALLOC, 3, PUT, 0, PBUF, 1, b'm', SGET, DUP, TNIL]);
    branch(b, old, new)
}
fn roll(profile: &str) -> Vec<u8> {
    let inner = branch(
        bc![PBUF, 1, b'h', SGET, P0, EQ],
        bc![P0, RET],
        bc![
            PBUF, 1, b'k', DUP, SGET, P1, SUB, SPUT, PBUF, 1, b'h', P0, SPUT, P1, RET
        ],
    );
    let fresh = bc![PBUF, 1, b'm', PBUF, 1, b'k', SGET, SPUT, P0, RET];
    let copy = match profile {
        "SAVE" => bc![PBUF, 1, b'm', GET0, SPUT, P0, RET],
        "CHECK" => branch(
            bc![PBUF, 1, b'm', GET0, SPUT, PBUF, 1, b'k', SGET, GET0, EQ],
            bc![P0, RET],
            bc![P1, RET],
        ),
        "LIVE" => fresh.clone(),
        _ => unreachable!(),
    };
    let outer = branch(
        bc![
            ALLOC, 1, PBUF, 1, b'k', SGET, PUT, 0, PU8, 9, CALL, 5, 0, 0, 0, 0, 3, P1, GT
        ],
        bc![P1, RET],
        branch(bc![P2, EQ], fresh, copy),
    );
    branch(bc![DUP, PU8, 9, EQ], inner, outer)
}

struct Offer {
    start: Snap,
    lib: ContractSto,
    images: [ContractSto; 3],
    edits: [ContractEdit; 2],
    hooks: [Vec<u8>; 2],
    roll: Vec<u8>,
    service: Vec<u8>,
    clamp: Vec<u8>,
}
impl Offer {
    fn new(f: &Fixture, profile: &str) -> Self {
        let lib = image(
            &[],
            &[],
            vec![],
            vec![
                u(2, false, bc![PU8, 9, RET]),
                u(3, false, bc![CALLTHIS, 0, 0, 0, 2, RET]),
            ],
        );
        let hooks = [1, 2].map(|vote| {
            let mut body = guard_payer(f.p);
            body.extend(bc![PU8, vote, CALLTHIS, 0, 0, 0, 2, P0, EQ]);
            branch(body, bc![END], bc![PTRUE, RET])
        });
        let roll = roll(profile);
        let service = service(f.p);
        let a = image(
            &[],
            &[f.c(1)],
            vec![
                hook(
                    0,
                    bc![PBUF, 1, b'k', P3, SPUT, PBUF, 1, b'h', P0, SPUT, END],
                ),
                hook(1, hooks[0].clone()),
                hook(2, hooks[1].clone()),
            ],
            vec![u(1, true, service.clone()), u(2, false, roll.clone())],
        );
        let mut clamp = guard_payer(f.p);
        clamp.extend(bc![
            ALLOC, 1, PBUF, 1, b'k', SGET, PUT, 0, PBUF, 1, b'm', SGET, GET0, GT
        ]);
        let clamp = branch(clamp, bc![PBUF, 1, b'm', GET0, SPUT, P0, RET], bc![P0, RET]);
        let func = no_args(4, clamp.clone());
        let edits = [
            packet(1, vec![], vec![u(2, false, bc![PU8, 9, RET]), func.clone()]),
            packet(1, vec![], vec![func]),
        ];
        let images = [a.clone(), edited(&a, &edits[0]), edited(&a, &edits[1])];
        let start = fund(&f.setup(&[lib.clone(), a], &[]), f.p, 100_000_000_000);
        Self {
            start,
            lib,
            images,
            edits,
            hooks,
            roll,
            service,
            clamp,
        }
    }
    fn edition(&self, n: &Row) -> &ContractSto {
        &self.images[match n[6] {
            "A0" => 0,
            "AC" => 1,
            "AJ" => 2,
            _ => unreachable!(),
        }]
    }
    fn transact(&self, f: &Fixture, from: &Snap, src: &Row, dst: &Row, r: &Row, log: bool) -> Snap {
        let a = f.c(2);
        let mut bill = Bill::default();
        let stop = match r[5] {
            "-" => "-",
            "revision" => "revision",
            "veto" => "Change",
            "CallNotExist" => "miss",
            _ => "Main",
        };
        let mut size = 0;
        let action = if matches!(r[2], "Change" | "Append") {
            let j = usize::from(r[2] == "Append");
            let edit = &self.edits[j];
            if src[6] == "A0" {
                size = edit.size() as u64;
                bill = Bill(80 + 17, load(&self.images[0]) + load(&self.lib) + 1);
                bill.path(&self.hooks[j], &[stop == "-"]);
                let mut decisions = vec![false, false, j == 1];
                if j == 0 && src[1] == "CHECK" {
                    decisions.push(src[8] == "0");
                }
                bill.path(&self.roll, &decisions);
                bill.path(&self.roll, &[true, src[8] == "0"]);
            }
            update(a, edit.clone())
        } else {
            bill = Bill(48, load(self.edition(src)));
            let arg = match r[2] {
                "Visit" => 1,
                "Pair" => 2,
                "Hold" => 3,
                "Drop" => 4,
                "Claim" => 5,
                "Clamp" => 0,
                _ => unreachable!(),
            };
            let mut body = if arg == 0 {
                bc![PNIL, CALLEXT, 1, 0, 0, 0, 4]
            } else {
                bc![PU8, arg, CALLEXT, 1, 0, 0, 0, 1]
            };
            bill.add(&body);
            let tail = bc![P1, EQ, RET];
            if stop != "miss" {
                bill.add(&tail);
                bill.1 += 1;
                if arg == 0 {
                    bill.path(&self.clamp, &[num::<u8>(src[9]) > num(src[7])]);
                } else {
                    let old = src[9] == "-";
                    let mut decisions = vec![old, arg <= 2];
                    if old {
                        bill.1 -= 1;
                    }
                    if arg <= 2 {
                        decisions.push(stop == "Main");
                    } else if !old {
                        decisions.push(arg == 4);
                    } else if arg == 3 {
                        decisions.extend([true, src[7] == "0"]);
                        if src[7] != "0" {
                            decisions.push(src[8] == "1");
                        }
                    } else {
                        decisions.extend([false, arg == 4, src[8] == "0"]);
                    }
                    bill.path(&self.service, &decisions);
                }
            }
            body.extend(tail);
            main_raw(body)
        };
        assert!(bill.0 >= num::<i64>(r[25]) && bill.1 >= num::<i64>(r[26]));
        let tx = f.tx(150 + from.bind().height - 899_999, 99, a, vec![action]);
        let p = Prediction::new(bill.price(num(r[27]), 0), stop).priced(size);
        let out = run(f, from, &[tx], "", &[p], log);
        let rep = &out.reports[0];
        let expected = r[16]
            .split('>')
            .filter(|s| s.contains(['?', '=']))
            .collect::<Vec<_>>();
        assert_eq!(key_trace(rep), expected);
        assert_eq!(sites(rep, SGET).len(), num::<usize>(r[22]));
        assert_eq!(sites(rep, SPUT).len(), num::<usize>(r[24]));
        if size > 0 {
            assert_eq!(rep.frames.len(), 4);
            assert_eq!(rep.frames[1].code, self.roll);
            assert_eq!(rep.frames[3].code, self.roll);
            assert_eq!(rep.frames[1].returned, Some(Value::U8(num(r[14]))));
            assert_eq!(rep.frames[3].returned, Some(Value::U8(num(r[11]))));
        } else if stop != "miss" && stop != "revision" {
            assert_eq!(rep.frames[1].returned, Some(Value::U8(num(r[14]))));
        }
        check_record(
            &out.snap,
            a,
            self.edition(dst),
            &ascii_status(b"khm", &dst[7..=9]),
            0,
        );
        check_record(&out.snap, f.c(1), &self.lib, &[], 0);
        assert_eq!(num::<i64>(src[10]) + num::<i64>(r[19]), num::<i64>(dst[10]));
        assert_eq!(num::<i64>(src[11]) + num::<i64>(r[20]), num::<i64>(dst[11]));
        out.snap
    }
}
#[test]
fn approval_graph() {
    let f = Fixture::new();
    let nodes = rows(include_str!("../../../semantics/hvm/upgrade-nodes.tsv"));
    let edges = rows(include_str!("../../../semantics/hvm/upgrade-edges.tsv"));
    let primary = cases("UPR");
    assert_eq!((nodes.len(), edges.len(), primary.len()), (96, 768, 73));
    let edge = |id: &str, op: &str| edges.iter().find(|e| e[1] == id && e[2] == op).unwrap();
    for profile in ["LIVE", "CHECK", "SAVE"] {
        let offer = Offer::new(&f, profile);
        if crate::stability::requested() {
            crate::stability::traverse(
                "UPR", profile, &nodes, &edges, offer.start.clone(),
                |s| s, |p, src, e, dst, _| offer.transact(&f, p, src, dst, e, true),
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
                let mut snap = offer.start.clone();
                let mut src = root;
                for op in witness.split(',').filter(|s| *s != "-") {
                    let e = edge(src[0], op);
                    let dst = &nodes[index(e[3])];
                    snap = offer.transact(&f, &snap, src, dst, e, false);
                    src = dst;
                }
                let e = &edges[index(row[15].split(',').next().unwrap())];
                assert_eq!(src[0], e[1]);
                assert_eq!(row[8], e[4]);
                assert_eq!(
                    row[9],
                    if e[5] == "-" {
                        e[16].to_owned()
                    } else {
                        format!("{} stop {}", e[16], e[5])
                    }
                );
                let dst = &nodes[index(e[3])];
                let out = offer.transact(&f, &snap, src, dst, e, true);
                let op = row[13].split(' ').nth(1).unwrap();
                let next = edge(dst[0], op);
                assert!(row[13].contains(next[3]));
                offer.transact(&f, &out, dst, &nodes[index(next[3])], next, false);
            });
        }
        finish();
        for src in nodes.iter().filter(|n| n[1] == profile) {
            let mut parent = offer.start.clone();
            verify(src[0], "BLOCK", || {
                let mut node = root;
                if src == root {
                    let setup = Offer::new(&f, profile);
                    assert_eq!(setup.start.bind().height, parent.bind().height);
                }
                for op in src[3].split(',').filter(|s| *s != "-") {
                    let transition = edge(node[0], op);
                    let dst = &nodes[index(transition[3])];
                    parent = offer.transact(&f, &parent, node, dst, transition, true);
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
                    offer.transact(&f, &parent, src, next, e, true);
                });
            }
        }
    }
    finish();
}

fn approval_layouts(all: crate::s::layouts::Mode) {
    let f = Fixture::new();
    for profile in ["LIVE", "CHECK", "SAVE"] {
        let offer = Offer::new(&f, profile);
        let c = f.c(2);
        crate::s::layouts::survey(
            "UPR",
            profile,
            &f.chain,
            &offer.start,
            f.p,
            None,
            |op, serial| {
                let action = match op {
                    "Change" | "Append" => {
                        update(c, offer.edits[usize::from(op == "Append")].clone())
                    }
                    "Clamp" => main_raw(bc![PNIL, CALLEXT, 1, 0, 0, 0, 4, P1, EQ, RET]),
                    name => {
                        let idx = match name {
                            "Visit" => 1,
                            "Pair" => 2,
                            "Hold" => 3,
                            "Drop" => 4,
                            "Claim" => 5,
                            _ => unreachable!(),
                        };
                        main_raw(bc![PU8, idx, CALLEXT, 1, 0, 0, 0, 1, P1, EQ, RET])
                    }
                };
                f.tx(300 + serial, 99, c, vec![action])
            },
            |snap, node| {
                check_record(
                    snap,
                    c,
                    offer.edition(node),
                    &ascii_status(b"khm", &node[7..=9]),
                    0,
                );
                check_record(snap, f.c(1), &offer.lib, &[], 0)
            },
            all,
        );
    }
}
#[test]
fn sample_approval_cuts() {
    approval_layouts(crate::s::layouts::Mode::Triples(false))
}
#[test]
#[cfg_attr(
    debug_assertions,
    ignore = "All 49152 signed UPR schedules run in release"
)]
fn signed_approval_cuts() {
    approval_layouts(crate::s::layouts::Mode::Triples(true))
}

#[test]
fn sample_approval_width() {
    approval_layouts(crate::s::layouts::Mode::Widths {
        sample: true,
        lane: 0,
        lanes: 1,
    })
}

#[test]
#[cfg_attr(
    debug_assertions,
    ignore = "All qualified permutations execute in release mode"
)]
fn full_approval_width_0() {
    approval_layouts(crate::s::layouts::Mode::Widths {
        sample: false,
        lane: 0,
        lanes: 1,
    })
}
