fn floor(who: Address, hac: u64, asset: u64) -> Action {
    let mut check =
        protocol::guard::BalanceFloor::new(who.into(), zhu(hac), 0.into(), Default::default());
    if asset > 0 {
        check.assets.push(atoms(asset)).unwrap();
    }
    Action::BalanceFloor(check)
}

// Each floor probe has a business leaf. In CAP-015 an independently
// funded signer sponsors the read so A's available balance is unchanged.
fn next_cap(f: &Fixture, id: usize, parent: &Snap, b: Address, e: Address, d: Address) {
    let mut serial = 730;
    let mut probe = |actions: Vec<Action>, price: Cost, reason: &'static str| {
        let mut pred = Prediction::new(price, reason);
        let mut head = parent.clone();
        let tx = if id == 15 {
            head = fund(parent, d, 100_000_000);
            pred.secondary = true;
            signed(3, &[&f.other], &[d], zhu(10_000), 99, NOW - 270, actions)
        } else {
            f.tx(serial, 99, f.c(1), actions)
        };
        note(format!("CAP next {serial}, gas={price:?} stop={reason}"));
        serial += 1;
        run(f, &head, &[tx], "", &[pred], true)
    };
    let mut check = |who, hac, x, ok| {
        probe(
            vec![floor(who, hac, x), main_raw(bc![END])],
            if ok { [49, 0, 0, 0] } else { [0; 4] },
            if ok { "-" } else { "error:lower than floor" },
        );
    };
    match id {
        1 | 2 | 4 | 41 => {
            let held = if matches!(id, 1 | 4) { 32 } else { 31 };
            check(b, 0, held, true);
            check(b, 0, held + 1, false);
        }
        15 => {
            check(f.p, 0, 31, true);
            check(b, 0, 69, true);
        }
        8 | 16 | 17 | 19 | 23 => {
            check(d, 5, 0, true);
            if matches!(id, 16 | 23) {
                check(e, 3, 0, true);
            } else {
                check(e, 1, 0, false);
            }
        }
        25 | 29 | 32 => {
            let cost = if id == 25 { 35 } else { 34 };
            let out = probe(vec![visit(1, false)], [80, cost, 0, 0], "-");
            assert_eq!(out.reports[0].frames[1].returned, Some(Value::U8(0)));
        }
        34 | 39 | 40 | 45 => {
            let (code, c, key, live) = if id == 34 {
                (bc![P1, SSTAT, POP, END], 83, 1, 11_075_379)
            } else {
                (bc![P1, SLOAD, TNIL, AST, P2, SSTAT, POP, END], 118, 2, 2058)
            };
            let raw = [&[0xcd, 0][..], f.p.as_bytes(), &[key]].concat();
            let out = probe(vec![main_raw(code)], [c, 0, 0, 0], "-");
            let projected = hvm::state::ValueSto::new(900_001, Value::U8(2), live, 0).unwrap();
            assert_eq!(out.snap.get(&raw).unwrap(), Some(projected.encode()));
            if id == 34 {
                let miss = probe(
                    vec![main_raw(bc![P1, P2, P1, SNEW, END])],
                    [115, 0, 0, 0],
                    "error:StorageKeyExists",
                );
                assert_eq!(miss.snap.get(&raw).unwrap(), parent.get(&raw).unwrap());
            }
        }
        35 => {
            let out = probe(
                vec![main_raw(bc![P1, P2, P1, SNEW, END])],
                [116, 0, 1045, 0],
                "-",
            );
            let raw = [&[0xcd, 0][..], f.p.as_bytes(), &[1]].concat();
            assert_eq!(
                out.snap.get(&raw).unwrap(),
                Some(
                    hvm::state::ValueSto::new(900_000, Value::U8(2), 2100, 0)
                        .unwrap()
                        .encode()
                )
            );
        }
        46 => {
            let out = probe(
                vec![
                    main_raw(bc![P1, GGET, TNIL, AST, END]),
                    logs(1, 1200, 0, false),
                ],
                [57 + 84, 72, 1200, 0],
                "-",
            );
            assert_eq!(sites(&out.reports[0], LOG1).len(), 1);
        }
        52 => {
            let out = probe(
                vec![global(40, false, 0)],
                [50 + 40 * 12, 40 * 34, 0, 0],
                "-",
            );
            assert_eq!(out.gas, 1890);
        }
        _ => (),
    }
}
