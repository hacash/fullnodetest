use super::*;

#[test]
fn exit_target_and_terminal_opcode() {
    let f = Fixture::new();
    verify("EDITION.IR-015", "BLOCK", || {
        let base = fund(&f.chain.parent(900_000), f.p, 10_000_000_000);
        for (n, last, code, reason) in [
            (1, END, 0, "-"),
            (1, NOP, 205, "error:CodeNotWithEnd"),
            (2, END, 206, "error:JumpOverflow"),
            (2, NOP, 206, "error:JumpOverflow"),
        ] {
            // Same six-byte input. One header byte determines whether the
            // identical jump crosses the final opcode or lands on it.
            let ir = bc![IRBLOCK, 0, n, IRLEAVE, 0, last];
            let tx = f.tx(850, 99, f.c(1), vec![ir_main(ir.clone())]);
            let cost = if code == 0 { [51, 0, 0, 0] } else { [0; 4] };
            let out = run(&f, &base, &[tx], "", &[Prediction::new(cost, reason)], true);
            let compiled = prepare(&ir, vmwire::rt::verify::VerifyEntryStack::Empty);
            let rep = &out.reports[0];
            if code == 0 {
                assert_eq!(compiled.unwrap(), bc![JMPSL, 0, 0, END]);
                assert_eq!(rep.frames[0].returned, Some(Value::Nil));
            } else {
                assert!(compiled.unwrap_err().contains(&reason[6..]));
                assert!(rep.frames.is_empty());
                let error = rep.error.as_ref().unwrap();
                assert_eq!(error.code, code);
                assert_eq!(error.origin, 5);
            }
            note(format!(
                "EDITION.IR-015 n={n} last={last:?} diagnostic={code}"
            ));
        }
        note(
            "The fourth candidate retains the frozen input. Its JumpOverflow (206) disagrees with the primary prediction CodeNotWithEnd (205).",
        );
    });
    finish();
}

fn value(v: u8) -> ContractUserFunc {
    no_args(1, bc![PU8, v, RET])
}
fn check(selector: u8, expected: u8) -> Vec<u8> {
    bc![
        PNIL, CALLEXT, 1, 0, 0, 0, selector, PU8, expected, EQ, AST, END
    ]
}

#[test]
fn same_revision_different_signed_children() {
    let f = Fixture::new();
    verify("EDITION.CODE-052", "BLOCK", || {
        let a = f.c(1);
        let lib = image(&[], &[], vec![], vec![value(0)]);
        let libraries = (4..23).map(|i| f.c(i)).collect::<Vec<_>>();
        let append = hook(2, bc![END]);
        let mut w = vec![];
        for i in 0..19 {
            w.extend(bc![PNIL, CALLEXTVIEW, i, 0, 0, 0, 1, POP]);
        }
        // Exchange the redundant twentieth peer lookup for authorization
        // and inert padding, keeping the original 613-byte edition size.
        w.extend(vec![NOP as u8; 8 - append.size()]);
        w.extend(bc![P0, RET]);
        let old = image(&[], &libraries, vec![append], vec![no_args(4, w.clone())]);
        let mut setup = (4..23).map(|i| f.deployment(i, &lib)).collect::<Vec<_>>();
        setup.push(f.deployment(1, &old));
        let start = f.setup(&[], &setup);
        check_record(&start, a, &old, &[], 0);
        let full = check(4, 0);
        let read = bc![PNIL, CALLEXT, 1, 0, 0, 0, 1, POP, END];
        let probe = f.tx(
            641,
            99,
            a,
            [&full, &read, &read, &full]
                .into_iter()
                .map(|b| main_raw(b.clone()))
                .collect(),
        );
        let mut previous = None;
        for v in [8, 3] {
            let edit = packet(1, vec![], vec![value(v)]);
            let next = edited(&old, &edit);
            assert_eq!(
                (next.metas.revision.uint(), next.size(), load(&next)),
                (1, 613, 42)
            );
            let digest = next.calc_edition().hash;
            if let Some(prev) = previous.replace(digest) {
                assert_ne!(prev, digest);
            }
            let tx = f.tx(640, 99, a, vec![update(a, edit.clone())]);
            let out = run(
                &f,
                &start,
                &[tx],
                "",
                &[Prediction::new([81, load(&old), 0, 0], "-").priced(edit.size() as u64)],
                true,
            );
            check_record(&out.snap, a, &next, &[], 0);
            let mut bill = Bill(48 * 4, load(&next) + 19 * load(&lib));
            for _ in 0..2 {
                bill.add(&full);
                bill.add(&w);
                bill.add(&bc![PU8, 0, RET].repeat(19));
                bill.add(&read);
                bill.add(&bc![PU8, v, RET]);
            }
            let reads = run(
                &f,
                &out.snap,
                &[probe.clone()],
                "",
                &[Prediction::new(bill.price(0, 0), "-")],
                true,
            );
            let report = &reads.reports[0];
            assert_eq!(sites(report, CALLEXTVIEW).len(), 38);
            let resumed = sites(report, CALLEXT)
                .into_iter()
                .map(|s| s.resumed.as_ref().unwrap().last().unwrap().clone())
                .collect::<Vec<_>>();
            assert_eq!(resumed, [0, v, v, 0].map(Value::U8));
            check_record(&reads.snap, a, &next, &[], 0);
            let fresh = f.tx(642, 99, a, vec![main_raw(check(1, v))]);
            let fresh = run(
                &f,
                &reads.snap,
                &[fresh],
                "",
                &[Prediction::new([80, 43, 0, 0], "-")],
                true,
            );
            assert_eq!(fresh.reports[0].frames[1].returned, Some(Value::U8(v)));
            check_record(&fresh.snap, a, &next, &[], 0);
            note(format!(
                "EDITION.CODE-052 revision=1 size=613 digest={} resumed={resumed:?} peer_calls=38 cold=42",
                hex::encode(digest.as_ref())
            ));
        }
        check_record(&start, a, &old, &[], 0);
        note(
            "Both edition changes are signed appends to the same unmodified revision zero. Only CODE-052's original disposable draft substitutes an edition during an active transaction.",
        );
    });
    finish();
}
