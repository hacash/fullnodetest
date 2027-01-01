// The two topics share the constructor and call shape. No application
// selector, address list or byte offset is inferred from a runtime response.
fn tariff(p: Address, new: bool) -> Vec<u8> {
    let (low, high) = if new {
        (40_000_000, 700_000_000)
    } else {
        (600_000_000, 1_200_000_000)
    };
    let mut b = Vec::new();
    threshold(&mut b, p, low, 44);
    threshold(&mut b, p, high, 2);
    b.extend(bc![P3, RET, P2, RET, P1, RET]);
    assert_eq!(b.len(), 86);
    b
}
fn ship(kind: u8, exact: bool, live: bool) -> Vec<u8> {
    let mut b = if live {
        bc![P2, SGET, P0, LE, AST]
    } else {
        vec![]
    };
    b.extend(match kind {
        b'T' => bc![P2, P1, CALLTHIS, 0, 0, 0, 1, SPUT],
        b'S' => bc![P2, P1, CALLSELF, 0, 0, 0, 1, SPUT],
        b'K' => bc![P2, P1, SGET, SPUT],
        _ => unreachable!(),
    });
    b.extend(if exact {
        bc![P1, SGET, P2, SGET, NEQ, RET]
    } else {
        bc![P1, SGET, P0, LE, RET]
    });
    b
}

struct Merchant {
    parent: Snap,
    u: ContractSto,
    x: [ContractSto; 2],
    tx: [Tx; 3],
}

impl Merchant {
    fn setup(f: &Fixture, profile: &str, live: bool) -> Self {
        let mut funcs = vec![
            u(
                1,
                false,
                if live {
                    tariff(f.p, false)
                } else {
                    bc![P2, RET]
                },
            ),
            u(2, true, bc![P1, P1, CALLTHIS, 0, 0, 0, 1, SPUT, P0, RET]),
        ];
        if live {
            for (n, k) in b"TSKTSK".iter().enumerate() {
                funcs.push(vote(3 + n as u8, ship(*k, n >= 3, true)));
            }
        } else {
            let kind = match profile {
                "SELF" => b'S',
                "KEEP" => b'K',
                _ => b'T',
            };
            funcs.push(vote(3, ship(kind, profile == "EXACT", false)));
        }
        let parent_contract = image(&[], &[], vec![], funcs);
        let mut change = bc![P3, P1, CALLTHIS, 0, 0, 0, 1, SPUT];
        change.extend(match profile {
            "ADD" | "GUARD" => bc![P1, SGET, if live { P3 } else { P2 }, SGET, GT, RET],
            "REBASE" => bc![P1, P3, SGET, SPUT, PFALSE, RET],
            _ => bc![PFALSE, RET],
        });
        let append = bc![
            P3,
            P1,
            CALLTHIS,
            0,
            0,
            0,
            1,
            if live { P3 } else { P1 },
            ADD,
            SPUT,
            PFALSE,
            RET
        ];
        let observer = if live {
            u(9, true, peek())
        } else {
            u(4, true, bc![P1, CALLTHIS, 0, 0, 0, 1, RET])
        };
        let old = image(
            &[f.c(1)],
            &[],
            vec![counters(), hook(1, change), hook(2, append)],
            vec![observer],
        );
        let name = if profile != "ADD" {
            1
        } else if live {
            10
        } else {
            5
        };
        let edit = packet(
            1,
            vec![],
            vec![u(
                name,
                false,
                if live {
                    tariff(f.p, true)
                } else {
                    bc![P1, RET]
                },
            )],
        );
        let new = edited(&old, &edit);
        assert_eq!(edit.size(), if live { 110 } else { 26 });
        if live {
            assert_eq!(parent_contract.size(), 328);
            assert!(matches!((old.size(), new.size()), (121, 220) | (125, 224)));
        } else {
            assert_eq!(
                parent_contract.size(),
                match profile {
                    "EXACT" => 90,
                    "KEEP" => 85,
                    _ => 89,
                }
            );
            assert!(matches!((old.size(), new.size()), (119, 134) | (123, 138)));
            assert_eq!(
                hex::encode(edit.encode()),
                format!("000100000000000001000000{name:02x}00000000212000000225ee0000")
            );
        }
        let parent = f.setup(&[parent_contract.clone(), old.clone()], &[]);
        check_record(&parent, f.c(2), &old, &slots(&[0; 3]), 0);
        let c = if live {
            match profile {
                "LIVE" | "ADD" | "GUARD" => dispatch(3),
                "SELF" => dispatch(4),
                "HOLD" => dispatch(5),
                "STRICT" => dispatch(6),
                "REBASE" => dispatch(7),
                "RETRY" => s11(vec![dispatch(6), dispatch(7)]),
                "RESTORE" => s11(vec![dispatch(6), dispatch(8)]),
                _ => unreachable!(),
            }
        } else {
            dispatch(3)
        };
        let x = f.c(2);
        let tx = [
            f.tx(1, 57, x, vec![dispatch(2)]),
            f.tx(2, 57, x, vec![update(x, edit)]),
            f.tx(3, 57, x, vec![c]),
        ];
        if live {
            assert_eq!(tx[1].bytes().len(), 293);
        }
        Self {
            parent,
            u: parent_contract,
            x: [old, new],
            tx,
        }
    }

    fn check(&self, f: &Fixture, out: &ResultState, token: &str) {
        let version = usize::from(token.contains("X1."));
        let keys = digits(token, "QDG");
        check_record(&out.snap, f.c(1), &self.u, &[], 0);
        check_record(&out.snap, f.c(2), &self.x[version], &slots(&keys), 0);
    }
}
