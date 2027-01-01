// Change only the indicated operand, suffix or envelope, retaining the
// signed parent selected by the first attempt. A failed assertion consumes
// the AST instruction but never the following END.
fn next_ir(f: &Fixture, id: usize, parent: &Snap, mut code: Vec<u8>, c: i64, r: i64) {
    let mut expected = Value::Nil;
    let mut invalid = false;
    let mut reason = "-";
    let len = code.len();
    let gas = match id {
        1 | 2 => {
            if id == 1 {
                code[3] += 1;
                code.insert(len - 1, NOP as u8);
            } else {
                code[3] -= 1;
                code.remove(len - 2);
            }
            expected = Value::U8(0);
            (3, 0)
        }
        3 => {
            code[len - 2] = 32;
            invalid = true;
            reason = "error:InstInvalid";
            (0, 0)
        }
        4 => {
            code[len - 2] = 31;
            code.drain(..3);
            (2, 0)
        }
        5 => {
            code[9] = 0;
            (4, 0)
        }
        6 => {
            code.extend(bc![P0, P1]);
            expected = Value::U8(0);
            (3, 0)
        }
        7 => {
            code.truncate(7);
            code.extend(bc![IRBLOCKR, 0, 2, IRLEAVE, 0, P0, P1]);
            expected = Value::U8(0);
            (5, 0)
        }
        8 => {
            code.truncate(5);
            code.extend(bc![IRBYTECODE, 0, 1, 0xfe, END]);
            (2, 0)
        }
        9 => {
            code.truncate(5);
            code.extend(bc![IRBYTECODE, 0, 2, 0xf9, 0, END]);
            invalid = true;
            reason = "error:InstInvalid";
            (0, 0)
        }
        10 => {
            code[len - 2] = P2 as u8;
            reason = "error:ThrowAbort";
            (c - 1, r)
        }
        11 => {
            code[6] = 2;
            code.drain(7..11);
            (10, 1)
        }
        12 => {
            code.truncate(7);
            code.extend(bc![IRBYTECODE, 0, 2, P1, POP, END]);
            (5, 0)
        }
        13 => {
            code[8] = 0;
            (5, 0)
        }
        16 => {
            code[1..3].copy_from_slice(&8192u16.to_be_bytes());
            code.insert(len - 1, NOP as u8);
            invalid = true;
            reason = "error:CodeTooLong";
            (0, 0)
        }
        17 => {
            code[1..3].copy_from_slice(&8191u16.to_be_bytes());
            code.remove(len - 2);
            (2, 0)
        }
        18 => {
            code[len - 2] = P0 as u8;
            reason = "error:ThrowAbort";
            (c - 1, r)
        }
        19 | 20 => {
            let at = len - 5;
            if id == 19 {
                code.splice(at - 2..at, bc![P2]);
            } else {
                code.splice(at - 1..at, bc![PU8, 9]);
            }
            reason = "error:ThrowAbort";
            (c - 6, r - 2)
        }
        21 => {
            code[5] = PTRUE as u8;
            expected = Value::U8(1);
            reason = "Main";
            (6, 0)
        }
        _ => unreachable!(),
    };
    let compiled = prepare(&code, Empty);
    assert_eq!(
        compiled.is_err(),
        invalid,
        "continuation admission {compiled:?}"
    );
    let price = if invalid {
        [0; 4]
    } else {
        [48 + ir_overhead(&code) + gas.0, gas.1, 0, 0]
    };
    let tx = f.tx(853, 99, f.c(1), vec![ir_main(code)]);
    note(format!("IR-{id:03} next {price:?} {reason}"));
    let out = run(
        f,
        parent,
        &[tx],
        "",
        &[Prediction::new(price, reason)],
        true,
    );
    if let Ok(bytes) = compiled {
        let frame = &out.reports[0].frames[0];
        assert_eq!(frame.code, bytes);
        if reason == "error:ThrowAbort" {
            assert_eq!(frame.returned, None);
        } else {
            assert_eq!(frame.returned, Some(expected));
        }
    }
}
