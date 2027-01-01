use super::*;

struct Evolution {
    start: Snap,
    providers: [ContractSto; 2],
    libraries: [ContractSto; 3],
    issuers: [ContractSto; 2],
    d: ContractEdit,
    u: ContractEdit,
    repair: ContractEdit,
}
fn init(value: u8) -> ContractAbstCall {
    hook(0, bc![PU8, b'k', PU8, value, SPUT, END])
}
fn unit(premium: bool) -> ContractUserFunc {
    let mut body = bc![PU8, b'k', SGET];
    if premium {
        body.extend(bc![P2, ADD]);
    }
    body.push(RET as u8);
    no_args(1, body)
}
fn peek_unit(live: bool) -> ContractUserFunc {
    no_args(
        2,
        if live {
            bc![PNIL, CALL, 8, 0, 0, 0, 0, 1, RET]
        } else {
            bc![PNIL, CALLSELFVIEW, 0, 0, 0, 1, RET]
        },
    )
}
impl Evolution {
    fn setup(f: &Fixture, profile: &str) -> Self {
        let vacant = matches!(profile, "Vacant" | "Sealed");
        let providers = [false, true].map(|q| {
            let mut methods = if vacant { vec![] } else { vec![unit(q)] };
            // Initialize Q via a signed call so only R supplies a constructor.
            let hooks = if q {
                methods.push(no_args(8, bc![PU8, b'k', PU8, 4, SPUT, P0, RET]));
                vec![]
            } else {
                vec![init(3)]
            };
            image(&[], &[], hooks, methods)
        });
        let l = image(
            &[],
            &[],
            vec![init(5), hook(1, bc![END])],
            vec![unit(false), peek_unit(false)],
        );
        let d = packet(
            1,
            if profile == "Sealed" {
                vec![hook(1, bc![PTRUE, RET])]
            } else {
                vec![]
            },
            vec![peek_unit(true)],
        );
        let repair = packet(2, vec![], vec![peek_unit(false)]);
        let l1 = edited(&l, &d);
        let l2 = edited(&l1, &repair);
        let quote = no_args(3, bc![PNIL, CALLUSEVIEW, 0, 0, 0, 0, 2, RET]);
        let copy = no_args(
            4,
            bc![
                PU8,
                b'm',
                SGET,
                DUP,
                TNIL,
                BRS,
                1,
                RET,
                POP,
                PNIL,
                CALLSELFVIEW,
                0,
                0,
                0,
                3,
                DUP,
                PU8,
                b'm',
                SWAP,
                SPUT,
                RET
            ],
        );
        let mut stamp = bc![PNIL, CALLSELFVIEW, 0, 0, 0, 3, DUP, PU8, b'a', SWAP, SPUT];
        stamp.extend(if profile == "Strict" {
            bc![PU8, 9, EQ, BRS, 1, END, PTRUE, RET]
        } else {
            bc![POP, END]
        });
        let parents = if matches!(profile, "Lenient" | "Strict") {
            [f.c(2), f.c(1)]
        } else {
            [f.c(1), f.c(2)]
        };
        let issuer = image(
            &parents,
            &[f.c(3)],
            vec![init(7), hook(1, stamp.clone()), hook(2, stamp)],
            vec![quote, copy],
        );
        let u = packet(1, vec![], vec![unit(false)]);
        let a1 = edited(&issuer, &u);
        let root = f.setup(
            &[
                providers[0].clone(),
                providers[1].clone(),
                l.clone(),
                issuer.clone(),
            ],
            &[f.tx(
                31,
                99,
                f.c(2),
                vec![main_raw(bc![PNIL, CALLEXT, 1, 0, 0, 0, 8, POP, END])],
            )],
        );
        Self {
            start: fund(&root, f.p, 100_000_000_000),
            providers,
            libraries: [l, l1, l2],
            issuers: [issuer, a1],
            d,
            u,
            repair,
        }
    }

    fn record(&self, label: &str) -> &ContractSto {
        match label {
            "R0" => &self.providers[0],
            "Q0" => &self.providers[1],
            "A0" => &self.issuers[0],
            "A1" => &self.issuers[1],
            "L0" => &self.libraries[0],
            "L1" => &self.libraries[1],
            "L2" => &self.libraries[2],
            _ => unreachable!(),
        }
    }
    fn check(&self, f: &Fixture, snap: &Snap, node: &Row) {
        for (i, value) in [3, 4].into_iter().enumerate() {
            check_record(
                snap,
                f.c(i as u32 + 1),
                &self.providers[i],
                &[(b'k', Value::U8(value))],
                0,
            );
        }
        check_record(
            snap,
            f.c(3),
            &self.libraries[num::<usize>(node[7])],
            &[(b'k', Value::U8(5))],
            0,
        );
        check_record(
            snap,
            f.c(4),
            &self.issuers[num::<usize>(node[6])],
            &ascii_status(b"kam", &node[8..=10]),
            0,
        );
    }
    fn action(&self, f: &Fixture, serial: u64, op: u8) -> Tx {
        let a = f.c(4);
        let l = f.c(3);
        let (owner, act) = match op {
            b'D' => (l, update(l, self.d.clone())),
            b'F' => (l, update(l, self.repair.clone())),
            b'U' => (a, update(a, self.u.clone())),
            b'M' => (a, main_raw(bc![PNIL, CALLEXT, 1, 0, 0, 0, 4, POP, END])),
            b'V' => (
                a,
                main_raw(bc![
                    PNIL,
                    CALLEXTVIEW,
                    1,
                    0,
                    0,
                    0,
                    3,
                    PU8,
                    7,
                    NEQ,
                    BRS,
                    1,
                    END,
                    PTRUE,
                    RET
                ]),
            ),
            _ => unreachable!(),
        };
        f.tx(serial, 99, owner, vec![act])
    }
    fn predict(&self, src: &Row, edge: &Row, i: usize, op: u8) -> Prediction<'static> {
        let end = i + 1 == edge[5].len();
        let stop = match if end { edge[8] } else { "-" } {
            "-" => "-",
            "D revision" | "U revision" | "F revision" => "revision",
            "F veto" | "U veto" => "Change",
            "U miss" | "V miss" | "M miss" => "miss",
            "V mismatch" => "Main",
            _ => unreachable!(),
        };
        if stop == "revision" {
            return Prediction::new([0; 4], stop);
        }
        let cold = edge[9].split('/').nth(i).unwrap();
        let loads: i64 = cold.split('.').map(|id| load(self.record(id))).sum();
        let bytes = match op {
            b'D' => self.d.size(),
            b'U' => self.u.size(),
            b'F' => self.repair.size(),
            _ => 0,
        };
        let entry = num::<i64>(edge[12].split('/').nth(i).unwrap());
        let storage = num::<i64>(edge[13].split('/').nth(i).unwrap());
        // quote wrapper, peek and unit. A miss stops before either RET.
        let quote = if stop == "miss" {
            13 + 25
        } else {
            14 + if cold.contains("L1") { 26 } else { 12 }
                + 66
                + 3 * i64::from(cold.ends_with("Q0"))
        };
        let (local, r) = match op {
            b'D' | b'F' => (if stop == "Change" { 2 } else { 1 }, 0),
            b'U' if stop == "miss" => (11 + quote, 0),
            b'U' => {
                let strict = src[1] == "Strict";
                let vote = if strict {
                    6 + i64::from(stop == "Change")
                } else {
                    2
                };
                (11 + quote + 131 + vote, 3 + i64::from(strict))
            }
            b'V' if stop == "miss" => (21 + quote, 0),
            b'V' => (21 + quote + 6 + i64::from(stop == "Main"), 1),
            b'M' if src[10] != "-" => (27 + 70, 1),
            b'M' if stop == "miss" => (25 + 81 + quote, 0),
            b'M' => (27 + 81 + quote + 132, 3),
            _ => unreachable!(),
        };
        Prediction::new([entry + local, loads + r, storage, 0], stop).priced(bytes as u64)
    }
    fn execute(&self, f: &Fixture, parent: &Snap, nodes: &[Row], edge: &Row, log: bool) -> Snap {
        let src = &nodes[index(edge[1])];
        let dst = &nodes[index(edge[3])];
        let first = 20 + (parent.bind().height - 899_999) * 4;
        let txs = edge[2]
            .bytes()
            .enumerate()
            .map(|(i, op)| self.action(f, first + i as u64, op))
            .collect::<Vec<_>>();
        let plan = edge[5]
            .bytes()
            .enumerate()
            .map(|(i, op)| self.predict(src, edge, i, op))
            .collect::<Vec<_>>();
        let out = run(f, parent, &txs, "JJ", &plan, log);
        assert_eq!(out.kept, num::<usize>(edge[17]));
        assert_eq!(out.kept != 0, edge[4] == "ACCEPT");
        self.check(f, &out.snap, dst);
        for (report, local) in out.reports.iter().zip(edge[11].split('/')) {
            let expected = local
                .split('+')
                .filter_map(|s| {
                    let (k, n) = s.split_once('=')?;
                    Some((k.as_bytes()[0], Value::U8(num(n))))
                })
                .collect::<Vec<_>>();
            assert_eq!(writes(report), expected);
        }
        let clean = dst[11] == "7" && matches!(dst[10], "7" | "-");
        assert_eq!(dst[5] == "1", src[5] == "1" && clean);
        assert_eq!(
            dst[4] == "1",
            dst[6] == "1" && dst[7] != "0" && dst[11] == "7" && dst[10] == "7"
        );
        out.snap
    }
}
#[test]
fn upgrade_continuity() {
    let f = Fixture::new();
    let nodes = rows(include_str!("../../../semantics/hvm/evolution-nodes.tsv"));
    let edges = rows(include_str!("../../../semantics/hvm/evolution-edges.tsv"));
    let primary = cases("EVO");
    assert_eq!((nodes.len(), edges.len(), primary.len()), (78, 624, 72));
    for profile in ["Aligned", "Lenient", "Strict", "Vacant", "Sealed"] {
        let model = Evolution::setup(&f, profile);
        if crate::stability::requested() {
            crate::stability::traverse(
                "EVO",
                profile,
                &nodes,
                &edges,
                model.start.clone(),
                |s| s,
                |p, _, e, _, _| model.execute(&f, p, &nodes, e, true),
            );
            continue;
        }
        let first = nodes
            .iter()
            .find(|n| n[1] == profile && n[2] == "1")
            .unwrap();
        for node in nodes.iter().filter(|n| n[1] == profile) {
            // Replay the published witness, without inserting a probe in it.
            let mut source = first[0];
            let mut parent = model.start.clone();
            verify(node[0], "BLOCK", || {
                if node == first {
                    let setup = Evolution::setup(&f, profile);
                    model.check(&f, &setup.start, node);
                }
                for request in node[3].split(',').filter(|t| *t != "-") {
                    let step = edges
                        .iter()
                        .find(|e| e[1] == source && e[2] == request)
                        .unwrap();
                    parent = model.execute(&f, &parent, &nodes, step, true);
                    source = step[3];
                }
                assert_eq!(source, node[0]);
                model.check(&f, &parent, node);
            });
            for edge in edges.iter().filter(|e| e[1] == node[0]) {
                let row = primary.iter().find(|r| r[15].starts_with(edge[0]));
                projection(row, edge[0], || {
                    if let Some(r) = row {
                        assert_eq!(r[8], edge[4]);
                        assert_eq!(r[7].replace(" / ", ""), edge[2]);
                    }
                    note(format!(
                        "{} {} via {} -> {}",
                        node[0], edge[2], node[3], edge[3]
                    ));
                    model.execute(&f, &parent, &nodes, edge, true);
                });
            }
        }
    }
    finish();
}
