use super::*;

// Start with U8(2) already on the stack. A lawful statement preserves it.
// In the expression form the root discards the list result exactly once.
// The common suffix asserts the original U8(2) and ends with no residue.
fn list_case(f: &Fixture, form: vmwire::rt::Bytecode, label: &str) {
    let result = form == IRLISTR;
    let (count, part, accept) = match label {
        // A nonempty body avoids the special parse rule for empty expressions.
        "V1" => (1, bc![NOP], !result),
        "V2" => (1, bc![P1], result),
        "V3" => (2, bc![P1, P1], false),
        "V4.0" => (2, bc![IRBYTECODE, 0, 1, POP, P2], false),
        "V4.1" => (3, bc![IRBYTECODE, 0, 1, POP, P2, P1], false),
        "LEAVE.0" | "LEAVE.1" => {
            let depth = u8::from(label.ends_with('1'));
            (
                2,
                bc![IRLEAVE, depth, if result { P1 } else { NOP }],
                depth == 0,
            )
        }
        _ => unreachable!(),
    };
    let jump = label.starts_with("LEAVE.");
    let mut code = bc![IRBYTECODE, 0, 1, P2];
    if jump {
        code.extend(bc![IRBLOCK, 0, 2]);
    }
    code.extend(bc![form, 0, count]);
    code.extend(part);
    if jump {
        code.push(NOP as u8);
    }
    code.extend(bc![IRBYTECODE, 0, 3, P2, EQ, AST, END]);
    let mut lowered = bc![P2];
    if jump {
        // The terminal NOP and the list tail are skipped. IRLISTR also
        // skips its implicit POP while leaving the surrounding statement.
        lowered.extend(bc![JMPSL, 0, if result { 3 } else { 2 }]);
        if result {
            lowered.extend(bc![P1, POP])
        } else {
            lowered.push(NOP as u8)
        }
        lowered.push(NOP as u8);
    } else if result {
        lowered.extend(bc![P1, POP]);
    } else {
        lowered.push(NOP as u8);
    }
    lowered.extend(bc![P2, EQ, AST, END]);
    let base = fund(
        &fund(&f.chain.parent(900_000), f.p, 100 * HAC),
        addr(&f.other),
        HAC,
    );
    let dynamic = if result && !jump { 2 } else { 1 };
    let predicted = if accept {
        Prediction::new(
            [48 + code.len().div_ceil(20) as i64 + 6 + dynamic, 1, 0, 0],
            "-",
        )
    } else {
        Prediction::new(
            [0; 4],
            if jump {
                "error:InstInvalid"
            } else {
                "error:StackError"
            },
        )
    };
    let tx = f.multi(904, 99, &[], vec![ir_main(code)], false);
    let out = run(f, &base, &[tx], "", &[predicted], true);
    focal_block();
    let report = &out.reports[0];
    if accept {
        assert_eq!(report.frames.len(), 1);
        assert_eq!(report.frames[0].code, lowered);
        assert_eq!(report.frames[0].returned, Some(Value::Nil));
    } else {
        assert!(report.frames.is_empty());
    }

    let expected = 100 * HAC
        - if accept {
            10_000 + 500 * predicted.gas()
        } else {
            0
        };
    for displacement in [0, 1] {
        let mut check = bc![PBUF, 22];
        check.extend(f.p.as_bytes());
        check.extend(bc![1, ACTVIEW, 3]);
        put_literal(&mut check, &(expected + displacement).to_be_bytes());
        check.extend(bc![CU64, EQ, AST, END]);
        let read = signed(
            3,
            &[&f.other],
            &[],
            zhu(10_000),
            99,
            NOW - 7,
            vec![main_raw(check)],
        );
        let trial = f.chain.block(&out.snap, std::slice::from_ref(&read));
        if displacement == 0 {
            assert_eq!(
                indexed(&trial.unwrap(), &read),
                Some(out.snap.bind().height + 1)
            );
        } else {
            assert!(trial.err().unwrap().contains("ThrowAbort(652)"));
        }
        assert_eq!(indexed(&out.snap, &read), None);
    }
}

#[test]
fn list_contracts() {
    let f = Fixture::new();
    for form in [IRLIST, IRLISTR] {
        for label in ["V1", "V2", "V3", "V4.0", "V4.1", "LEAVE.0", "LEAVE.1"] {
            verify(&format!("BASELINE.{label}.{form:?}"), "BLOCK", || {
                list_case(&f, form, label)
            });
        }
    }
    finish()
}
