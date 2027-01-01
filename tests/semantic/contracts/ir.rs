use super::*;
use rv64::{
    CalcAbortKind, CalcFnObj, CalcRunLimits,
    container::{CODE_BASE, CalcContainer},
};
use vmwire::rt::verify::VerifyEntryStack::Empty;

fn loop_body(id: usize) -> (Vec<u8>, i64, i64) {
    let (rounds, exit, j) = if id == 18 {
        (4, 9, 2)
    } else if id == 19 {
        (2, 9, 0)
    } else {
        (2, 2, 0)
    };
    let mut code = bc![
        IRBYTECODE, 0, 8, ALLOC, 2, P0, PUT, 0, P0, PUT, 1, AST, EQ, IRBLOCKR, 0, 2, IRWHILE, LT,
        GET0, PU8, 4, IRBLOCK, 0, 4, PUT, 0, ADD, GET0, P1, IRIF, EQ, GET0, P1, IRCONTINUE, NOP,
        IRIF, EQ, GET0, P2
    ];
    code.extend(match id {
        18 => bc![IRLEAVE, 0],
        19 => bc![IRBREAK],
        20 => bc![IRLEAVE, 1, GET0],
        _ => unreachable!(),
    });
    code.extend(bc![
        NOP,
        PUT,
        1,
        ADD,
        GET1,
        P1,
        PU8,
        9,
        if exit == 9 { PU8 } else { P2 }
    ]);
    if exit == 9 {
        code.push(9);
    }
    code.extend(bc![AST, EQ, GET1, if j == 0 { P0 } else { P2 }, END]);
    let conditions = if id == 18 { 5 } else { 2 };
    let mut c = 5 + 10 + 6 * conditions;
    let mut r = 12 + 3 + conditions;
    for i in 1..=rounds {
        c += 5 + 6;
        r += 2 + 2;
        if i == 1 {
            c += 1;
            continue;
        }
        c += 2 + 6;
        r += 2;
        if i == 2 {
            c += 1;
            if id == 20 {
                c += 1;
                r += 1;
            }
            if id != 18 {
                break;
            }
        } else {
            c += 2 + 5;
            r += 2;
        }
        c += 1;
    }
    if id != 20 {
        c += 1;
    }
    (code, c, r)
}
fn structure(f: &Fixture, id: usize) {
    let mut c = 2;
    let mut r = 0;
    let mut err = "-";
    let code = match id {
        1 | 2 => {
            let mut v = bc![RET, IRBLOCKR, 0, 13 + id, IRLEAVE, 0, P0];
            v.extend(vec![NOP as u8; 11 + id]);
            v.push(P1 as u8);
            c = 3;
            v
        }
        3 | 4 => {
            if id == 4 {
                err = "error:IRNodeOverDepth";
            }
            let mut v = bc![IRBLOCK, 0, 1].repeat(29 + id);
            v.extend(bc![IRLEAVE, 28 + id, END]);
            v
        }
        5 => {
            err = "error:InstInvalid";
            bc![
                IRBLOCK, 0, 1, IRWHILE, PFALSE, IRLIST, 0, 2, IRLEAVE, 1, NOP, END
            ]
        }
        6 => {
            err = "error:CodeOverflow";
            bc![RET, IRBLOCKR, 0, 2, IRBLOCK, 0, 1, IRLEAVE, 1]
        }
        7 => {
            err = "error:InstInvalid";
            bc![RET, IRBLOCKR, 0, 1, IRIFR, PTRUE, P0, IRLEAVE, 0, P0]
        }
        8 => {
            err = "error:InstInvalid";
            bc![IRBLOCK, 0, 2, IRLEAVE, 0, IRBYTECODE, 0, 2, 0xf9, 0, END]
        }
        9 => bc![IRBLOCK, 0, 2, IRLEAVE, 0, PU8, 249, END],
        10 => {
            c = 10;
            r = 1;
            bc![
                AST, EQ, ADD, P1, IRBLOCKR, 0, 2, IRBLOCK, 0, 2, IRLEAVE, 1, P2, ABT, P0, P3, END
            ]
        }
        11 => {
            err = "error:StackError";
            bc![
                AST, EQ, ADD, P1, IRBLOCKR, 0, 3, IRBYTECODE, 0, 1, POP, IRLEAVE, 0, P2, P0, P3,
                END
            ]
        }
        12 => {
            err = "error:StackError";
            bc![
                IRBLOCK, 0, 1, IRIF, PTRUE, IRLEAVE, 0, IRBYTECODE, 0, 1, P1, END
            ]
        }
        13 => {
            err = "error:JumpInDataSeg";
            bc![
                IRBLOCK, 0, 3, IRBYTECODE, 0, 3, JMPSL, 0, 1, PU8, 7, IRLEAVE, 0, END
            ]
        }
        14 => {
            err = "error:StackError";
            bc![
                IRBYTECODE, 0, 3, JMPSL, 0, 1, IRBLOCK, 0, 3, NOP, IRLEAVE, 0, NOP, END
            ]
        }
        15 => {
            note(
                "IR-015 corrected precedence. PC 4 equals the body length. JumpOverflow (206) at PC 0 precedes the frozen CodeNotWithEnd (205) prediction.",
            );
            err = "error:JumpOverflow";
            bc![IRBLOCK, 0, 2, IRLEAVE, 0, NOP]
        }
        16 | 17 => {
            if id == 17 {
                err = "error:CodeTooLong";
            }
            let mut v = bc![IRBLOCK];
            v.extend((8191_u16 + (id == 17) as u16).to_be_bytes());
            v.extend(bc![IRLEAVE, 0]);
            v.extend(vec![P0 as u8; 8189]);
            v.extend(vec![NOP as u8; id - 15]);
            v.push(END as u8);
            v
        }
        18..=20 => {
            let (v, x, y) = loop_body(id);
            c = x;
            r = y;
            v
        }
        21 => {
            c = 7;
            bc![
                RET, IRBLOCKR, 0, 2, IRIF, PFALSE, IRLEAVE, 0, P1, IRBLOCK, 0, 2, IRLEAVE, 0, ABT,
                P0
            ]
        }
        _ => unreachable!(),
    };
    let base = fund(&f.chain.parent(900_000), f.p, 10_000_000_000);
    let tx = f.tx(850, 99, f.c(1), vec![ir_main(code.clone())]);
    let gas = if err == "-" {
        [48 + code.len().div_ceil(20) as i64 + c, r, 0, 0]
    } else {
        [0; 4]
    };
    if id == 14 {
        // IR-R03 isolates the target displacement. Both destinations are
        // instruction starts. Only PC 3 enters through the tracked boundary.
        let mut control = code.clone();
        assert_eq!(control[5], 1);
        control[5] = 0;
        let compiled = prepare(&control, Empty).unwrap();
        assert_eq!(compiled, bc![JMPSL, 0, 0, NOP, JMPSL, 0, 1, NOP, END]);
        let sibling = f.tx(850, 99, f.c(1), vec![ir_main(control)]);
        let result = run(
            f,
            &base,
            &[sibling],
            "",
            &[Prediction::new([53, 0, 0, 0], "-")],
            true,
        );
        assert_eq!(result.reports[0].frames[0].code, compiled);
        assert_eq!(result.reports[0].frames[0].returned, Some(Value::Nil));
        note("IR-R03 +0 to PC 3 admitted with an empty result, followed by frozen +1 to PC 4");
    }
    if id == 15 {
        // Isolate the two diagnostics with independent siblings. These
        // probes leave the frozen no-END candidate untouched.
        let mut terminated = code.clone();
        terminated.push(END as u8);
        let controls = [
            (terminated, [51, 0, 0, 0], "-"),
            (bc![IRBLOCK, 0, 1, NOP], [0; 4], "error:CodeNotWithEnd"),
        ];
        for (i, (body, price, reason)) in controls.into_iter().enumerate() {
            let probe = f.tx(851 + i as u64, 99, f.c(1), vec![ir_main(body)]);
            run(
                f,
                &base,
                &[probe],
                "",
                &[Prediction::new(price, reason)],
                true,
            );
        }
        note(
            "Two sibling controls precede the frozen candidate. Adding END makes the jump target legal. Removing the exit alone reaches CodeNotWithEnd. In hvm/codegen/src/exits.rs, graph construction checks a jump to the function end before terminal-opcode verification.",
        );
    }
    let out = run(f, &base, &[tx], "", &[Prediction::new(gas, err)], true);
    let compiled = prepare(&code, Empty);
    if id == 15 {
        let report = &out.reports[0];
        assert!(report.frames.is_empty());
        let error = report.error.as_ref().unwrap();
        assert_eq!((error.origin, error.code), (5, 206));
        assert!(compiled.as_ref().unwrap_err().contains("JumpOverflow"));
    }
    assert_eq!(compiled.is_ok(), err == "-");
    if let Ok(bytes) = compiled {
        let fr = &out.reports[0].frames[0];
        assert_eq!(fr.code, bytes);
        match id {
            1 | 2 => {
                assert_eq!(&bytes[..4], &bc![P0, JMPSL, 0, 13 + id]);
                assert_eq!(fr.returned, Some(Value::U8(0)));
            }
            3 => assert_eq!(bytes, bc![JMPSL, 0, 0, END]),
            9 => assert_eq!(bytes, bc![JMPSL, 0, 3, PU8, 249, POP, END]),
            16 => {
                assert_eq!(bytes.len(), 16_383);
                assert_eq!(&bytes[..3], &bc![JMPSL, 63, 251]);
            }
            21 => assert_eq!(fr.returned, Some(Value::U8(0))),
            _ => (),
        }
    }
    if !matches!(id, 14 | 15) {
        next_ir(f, id, &out.snap, code, c, r);
    }
}

include!("ir_next.rs");

fn ir_overhead(code: &[u8]) -> i64 {
    code.len().div_ceil(20) as i64
}
fn effects(f: &Fixture, id: usize) {
    if id == 28 {
        note("IR-028 sibling changes Ext.View to Use.Pure, matching IR-026");
        effects(f, 26);
        note("IR-028 frozen invocation");
    }
    let (lib, c) = (f.c(1), f.c(2));
    let dest = addr(&f.other);
    let d1 = pay(f.p, dest, 1);
    let write = bc![PBUF, 1, b'k', PU8, 7, SPUT, P1, PU8, 7, LOG1];
    let mut body = bc![IRBYTECODE, 0, write.len()];
    body.extend(&write);
    let truth = matches!(id, 22 | 23 | 27 | 29);
    let target = if truth {
        PTRUE
    } else if id == 24 {
        P1
    } else {
        PFALSE
    };
    let callee = bc![RET, IRBLOCKR, 0, 2, IRLEAVE, 0, target, P0];
    let library = image(&[], &[], vec![], vec![untyped(1, callee.clone(), true)]);
    let mut bill = Bill::default();
    bill.add(&write);
    let mut hooks = vec![];
    let mut funcs = vec![];
    let arg = bc![
        if id == 28 { CALLEXTVIEW } else { CALLUSEPURE },
        0,
        0,
        0,
        0,
        1,
        PNIL
    ];
    if id == 29 {
        body.extend(bc![RET, IRBLOCKR, 0, 2, IRLEAVE, 0]);
        body.extend(&arg);
        body.push(PFALSE as u8);
    } else {
        body.extend(bc![RET, IRBLOCKR, 0, 2, IRBLOCK, 0, 2, IRLEAVE, 1]);
        if id < 26 {
            body.push(target as u8);
        } else {
            body.extend(&arg);
        }
        body.extend(bc![ABT, P0]);
    }
    bill.0 += ir_overhead(&body);
    if id < 26 {
        bill.0 += 3;
        funcs.push(untyped(1, body, true));
        if id == 25 {
            funcs.push(untyped(
                2,
                bc![AST, TNIL, SGET, PBUF, 1, b'k', RET, PFALSE],
                true,
            ));
        }
    } else {
        hooks.push(ir_hook(if id == 29 { 0 } else { 65 }, body));
        bill.0 += 80
            + 1
            + if id == 28 {
                20
            } else {
                12 + 2 + 3 + ir_overhead(&callee)
            };
        if id != 28 {
            bill.1 += load(&library);
        }
    }
    let image = image(&[], &[lib], hooks, funcs);
    bill.1 += load(&image);
    let images = if id == 29 {
        vec![library]
    } else {
        vec![library, image.clone()]
    };
    let base = f.setup(&images, &[]);
    let mut j = 0;
    let tx = if id == 29 {
        f.deployment(2, &image)
    } else {
        let main = |selector: u8| ir_main(bc![RET, CALLEXT, 1, 0, 0, 0, selector, PNIL]);
        let action = match id {
            22 => {
                bill.0 += 48 + 1 + 1 + 24 + 2;
                ir_main(bc![AST, CALLEXT, 1, 0, 0, 0, 1, PNIL, END])
            }
            23 | 24 => {
                j = if id == 23 { 80 } else { 40 };
                bill.0 += 48 + 1 + 1 + 24 + 1;
                s11(vec![main(1), d1])
            }
            25 => {
                j = 160;
                bill.0 += 2 * (48 + 1 + 1 + 24 + 1) + 48 + 1 + 2 + 1 + 1 + 64 + 1 + 1 + 2;
                bill.1 += 1;
                s11(vec![
                    select(2, 2, vec![main(1), ir_main(bc![RET, PTRUE])]),
                    main(2),
                ])
            }
            _ => {
                j = if id == 27 { 80 } else { 40 };
                s11(vec![pay(f.p, c.to_addr(), 2), d1])
            }
        };
        f.tx(854, 99, c, vec![action])
    };
    let stop = match id {
        24 => "Main",
        28 => "CallInAbst",
        29 => "error:Construct return error code 1",
        _ => "-",
    };
    let d = u64::from(matches!(id, 23 | 27)) * 100_000_000;
    let bal = u64::from(id == 26) * 200_000_000;
    let pred = Prediction::new(bill.price(66, j), stop).movement(-((d + bal) as i64));
    if id == 29 {
        // The C constructor, nonce and signed transaction stay identical.
        // Only the already installed library's scalar differs.
        let mut alternate = images[0].clone();
        let mut code = callee.clone();
        assert_eq!(code[6], PTRUE as u8);
        code[6] = PFALSE as u8;
        alternate.userfuncs.as_mut()[0] = untyped(1, code, true);
        let other = f.setup(std::slice::from_ref(&alternate), &[]);
        let yes = Prediction::new(bill.price(66, 0), "-").deployment(&image);
        let sibling = run(f, &other, std::slice::from_ref(&tx), "", &[yes], true);
        assert_eq!(
            sibling.reports[0].frames[0].returned,
            Some(Value::Bool(false))
        );
        check_record(&sibling.snap, c, &image, &[(b'k', Value::U8(7))], 0);
        check_record(&sibling.snap, lib, &alternate, &[], 0);
        note(
            "IR-029 successful constructor sibling, then unchanged transaction on the frozen opening",
        );
    }
    let out = run(f, &base, &[tx], "", &[pred], true);
    check_record(&out.snap, lib, &images[0], &[], 0);
    let report = &out.reports[0];
    assert_eq!(sites(report, LOG1).len(), 1);
    if matches!(id, 23 | 24) {
        let scalar = if id == 23 {
            Value::Bool(true)
        } else {
            Value::U8(1)
        };
        assert_eq!(report.frames[0].returned, Some(scalar.clone()));
        assert_eq!(report.frames[1].returned, Some(scalar));
        assert_eq!(report.cost[3], if id == 23 { 80 } else { 40 });
        let attempted = sites(report, SPUT);
        assert_eq!(attempted.len(), 1);
        assert_eq!(
            attempted[0].operands,
            [Value::Nil, Value::Bytes(vec![b'k']), Value::U8(7)]
        );
        note(format!(
            "IR-R06 propagated {:?}, destination={} paid edges={}",
            report.frames[0].returned,
            d,
            report.cost[3] / 40
        ));
    }
    if id == 25 {
        assert_eq!(
            sites(report, SGET)[0].resumed.as_ref().unwrap().last(),
            Some(&Value::Nil)
        );
        let tx = f.tx(
            855,
            99,
            c,
            vec![ir_main(bc![RET, CALLEXT, 1, 0, 0, 0, 2, PNIL])],
        );
        let result = run(
            f,
            &out.snap,
            &[tx],
            "",
            &[Prediction::new(
                [
                    48 + 1 + 1 + 24 + 1 + 1 + 1 + 64 + 1 + 1 + 2,
                    load(&image) + 1,
                    0,
                    0,
                ],
                "-",
            )],
            true,
        );
        assert_eq!(
            sites(&result.reports[0], SGET)[0]
                .resumed
                .as_ref()
                .unwrap()
                .last(),
            Some(&Value::Nil)
        );
    }
    assert_eq!(zbal(&out.snap, dest), d);
    if id == 29 {
        assert!(
            VMStateRead::wrap(&reader(&out.snap))
                .contract(&c)
                .unwrap()
                .is_none()
        );
    } else {
        let kv = if matches!(id, 22 | 26) {
            vec![(b'k', Value::U8(7))]
        } else {
            vec![]
        };
        check_record(&out.snap, c, &image, &kv, bal);
    }
}

fn rv64(f: &Fixture, id: usize) {
    if matches!(id, 30 | 32 | 33 | 34) {
        note(format!("IR-{id:03} sibling before the frozen invocation"));
        kernel_case(f, id, true);
        note(format!("IR-{id:03} frozen invocation"));
    }
    kernel_case(f, id, false);
}
fn kernel_case(f: &Fixture, id: usize, control: bool) {
    let n = if id == 32 && !control { 18 } else { 17 };
    let output = if matches!(id, 34 | 36) { 17 } else { 16 };
    let trap = id == 33 && !control;
    let code = [
        if trap { 0x00100513u32 } else { 0x00000513 },
        0x01000593,
        0x00000893,
        0x00000073,
    ]
    .into_iter()
    .flat_map(u32::to_le_bytes)
    .collect::<Vec<_>>();
    if id == 34 && !control {
        let short = CalcFnObj::build_default(CalcContainer::from_code(
            0,
            8,
            CODE_BASE as u32,
            code.clone(),
            17,
            16,
        ))
        .unwrap();
        let result = short.run(
            &[0; 17],
            CalcRunLimits {
                cycles: 56 * 200,
                resource: 19,
                deadline: None,
            },
        );
        assert_eq!(result.result, Ok(vec![0; 16]));
        assert_eq!((result.cycles_used, result.resource), (196, 19));
        note("IR-034 short declared cap at r=19 completes the same kernel");
    }
    let kernel = CalcContainer::from_code(0, 8, CODE_BASE as u32, code, 17, output);
    let typed = FuncArgvTypes::from_types(Some(ValueTy::Bytes), vec![ValueTy::Bytes]).unwrap();
    let mut k = untyped(1, kernel.encode().unwrap(), false);
    k.pmdf = typed.clone();
    k.code_stuff.conf = 2.into();
    k.fncnf = [0].into();
    let mut body = bc![
        IRBYTECODE, 0, 4, ALLOC, 1, PUT, 0, RET, IRBLOCKR, 0, 2, IRLEAVE, 0
    ];
    if id == 30 {
        body.extend(bc![
            PBUF,
            0,
            if control { CALLSELFPURE } else { CALLSELFVIEW },
            0,
            0,
            0,
            1
        ]);
        put_literal(&mut body, &[0; 17]);
    } else {
        body.extend(bc![CALLSELFPURE, 0, 0, 0, 1, GET0, PBUF, 0]);
    }
    let mut wrapper = untyped(2, body.clone(), true);
    wrapper.pmdf = typed;
    let contract = image(&[], &[], vec![], vec![k, wrapper]);
    if id == 30 {
        let base = fund(&f.chain.parent(900_000), f.p, 100_000_000_000);
        if control {
            let out = run(
                f,
                &base,
                &[f.deployment(1, &contract)],
                "",
                &[Prediction::new([0; 4], "-").deployment(&contract)],
                true,
            );
            check_record(&out.snap, f.c(1), &contract, &[], 0);
            return;
        }
        run(
            f,
            &base,
            &[f.deployment(1, &contract)],
            "",
            &[Prediction::new([0; 4], "error:requires pure call")],
            true,
        );
        return;
    }
    let np = vec![0; n];
    let calc = CalcFnObj::build_default(kernel).unwrap();
    let mut resource = match id {
        34 if control => 20,
        34 | 35 => 19,
        36 => 39,
        _ => 500,
    };
    let count = if matches!(id, 31 | 36) { 2 } else { 1 };
    for _ in 0..count {
        let g = 500;
        let c = if id == 35 { 3 } else { 200 };
        let reserve = 18 + if output == 16 { 1 } else { 2 };
        let result = calc.run(
            &np,
            CalcRunLimits {
                cycles: 56 * c.min(g - reserve),
                resource,
                deadline: None,
            },
        );
        note(format!("call r={resource} result={:?}", result));
        if id == 35 {
            let four = calc.run(
                &np,
                CalcRunLimits {
                    cycles: 56 * 4,
                    resource,
                    deadline: None,
                },
            );
            assert_eq!(four.result, Ok(vec![0; 16]));
            assert_eq!((four.cycles_used, four.resource), (196, 19));
            note("IR-035 isolated 4c control completes the kernel before wrapper settlement");
        }
        if id == 33 {
            assert_eq!(result.exit_code, u64::from(trap));
            note(format!(
                "IR-R08 HALT={} actual={} maximum=19, abort settlement remains OPEN",
                result.exit_code, result.resource
            ));
        }
        if control {
            assert_eq!(result.result, Ok(vec![0; 16]));
            assert_eq!((result.cycles_used, result.resource), (196, 19));
            continue;
        }
        let expected = match id {
            32 | 33 => Err(CalcAbortKind::Trap),
            34 => Err(CalcAbortKind::OutOfResource),
            35 => Err(CalcAbortKind::OutOfGas),
            _ => Ok(vec![0; 16]),
        };
        assert_eq!(result.result, expected);
        assert_eq!(
            result.cycles_used,
            match id {
                32 | 34 => 0,
                35 => 192,
                _ => 196,
            }
        );
        assert_eq!(
            result.resource,
            match id {
                32 | 34 => 0,
                33 | 35 => 18,
                _ => 19,
            }
        );
        resource -= result.resource;
    }

    let c = f.c(1);
    let parent = f.setup(std::slice::from_ref(&contract), &[]);
    let mut main = bc![RET, CALLEXT, 1, 0, 0, 0, 2];
    put_literal(&mut main, &np);
    let before_c = ir_overhead(&main) + 1 + 24 + ir_overhead(&body) + 2 + 1 + 10;
    let before_r = load(&contract) + 8;
    if matches!(id, 34 | 35) {
        // Keep the signed wrapper and the production action/dispatcher.
        // Only its artificial remaining budgets belong in the draft.
        let request = ir_main(main.clone());
        let tx = f.tx(857, 99, c, vec![request.clone()]);
        let Action::ContractMainCall(req) = request else {
            unreachable!()
        };
        let trial = f
            .chain
            .engine
            .begin_trial(parent.clone(), Some(f.chain.miner), NOW)
            .unwrap();
        trial
            .with_draft(&tx, 99, None, |ledger, _, _| {
                let limits = hvm::gas::GasExtra::new(
                    900_000,
                    before_c + if id == 34 { 200 } else { 3 },
                    before_r + if control { 20 } else { 19 },
                    111_911,
                );
                let cfg = hvm::HvmConfig::bind(
                    vmwire::rt::SpaceCap::new(900_000),
                    limits,
                    vmwire::rt::GasTable::new(900_000),
                    hvm::HostTable::bind_standard(Action::host_fn)?,
                    hvm::Builtin,
                    ledger.params(),
                    ledger.env().address_policy.clone(),
                )?;
                let mut ext = hvm::HvmTx::new(cfg);
                let spy = ext.observe();
                let mut gas = base::GasMeter::new(500 + before_c + before_r);
                let attempt =
                    hvm::action::main_call(&req, ledger, base::Gas::new(&mut gas), &mut ext);
                let g = spy.take().gas;
                if control {
                    attempt.unwrap();
                    assert_eq!(
                        (g.compute, g.resource, g.storage),
                        (before_c + 4 + 3 + 48, before_r + 19, 0)
                    );
                    note(format!(
                        "IR-R09 g=500 c=200 r=20 signed draft {} actual 4c 19r, declared model 20r",
                        hex::encode(tx.bytes())
                    ));
                    return Ok(());
                }
                let err = attempt.unwrap_err();
                note(format!(
                    "MODEL signed Main wire={} draft c={} r={} error={err}",
                    hex::encode(tx.bytes()),
                    g.compute,
                    g.resource
                ));
                assert!(
                    err.msg.contains(if id == 34 {
                        "calc resource budget exhausted"
                    } else {
                        "compute gas limit exceeded"
                    }),
                    "{err}"
                );
                assert_eq!(
                    (g.compute, g.resource, g.storage),
                    (before_c + if id == 34 { 48 } else { 0 }, before_r, 0)
                );
                Ok(())
            })
            .unwrap();
        return;
    }
    let mut calls = if id == 31 || id == 36 {
        vec![ir_main(main.clone()), ir_main(main.clone())]
    } else {
        vec![s11(vec![
            ir_main(main.clone()),
            pay(f.p, addr(&f.other), 1),
        ])]
    };
    let mut bill = Bill(0, load(&contract));
    if id == 36 {
        // The second Main spends 8R before its kernel. Leave 39+8R
        // before the first kernel in a strict signed transaction.
        let pad = 6100 - before_r - 39 - 8;
        calls.insert(0, main_raw(bc![BURN, pad >> 8, pad, END]));
        bill.0 += 50;
        bill.1 += pad;
        incomplete(
            "OPEN policy D09. Reserving 20 and settling 19 leaves room for the second kernel. Charging 20 would stop its admission. The signed run checks the actual-output implementation.",
        );
    }
    let tx = f.tx(857, 99, c, calls);
    for _ in 0..count {
        bill.0 += 48 + ir_overhead(&main) + 1 + 24 + ir_overhead(&body) + 2 + 1 + 10;
        bill.1 += 1 + 5 + 1 + 1;
        if id != 32 || control {
            bill.0 += 4;
            bill.1 += if trap { 18 } else { 19 };
        }
        if count == 2 || control {
            bill.0 += 3;
        }
    }
    let stop = if count == 2 || control {
        "-"
    } else {
        "error:CalcTrap"
    };
    let out = run(
        f,
        &parent,
        &[tx],
        "",
        &[Prediction::new(
            bill.price(0, if count == 2 { 0 } else { 40 }),
            stop,
        )],
        true,
    );
    if matches!(id, 32 | 33) {
        assert_eq!(zbal(&out.snap, addr(&f.other)), 0);
        assert_eq!(out.reports[0].cost[3], 40);
        if control {
            assert_eq!(
                out.reports[0].frames[0].returned,
                Some(Value::Bytes(vec![0; 16]))
            );
        }
    }
    if id == 31 {
        let tx = f.tx(858, 99, c, vec![ir_main(main)]);
        let result = run(
            f,
            &out.snap,
            &[tx],
            "",
            &[Prediction::new(
                [before_c + 4 + 3 + 48, before_r + 19, 0, 0],
                "-",
            )],
            true,
        );
        assert_eq!(
            result.reports[0].frames[0].returned,
            Some(Value::Bytes(vec![0; 16]))
        );
    }
    if count == 2 {
        assert_eq!(
            out.reports[0]
                .frames
                .iter()
                .filter(|fr| fr.returned == Some(Value::Bytes(vec![0; 16])))
                .count(),
            4
        );
    }
}
#[test]
fn structured() {
    let f = Fixture::new();
    for c in cases("IR") {
        let id = index(c[0]) + 1;
        verify(
            c[0],
            if matches!(id, 34 | 35) {
                "MODEL"
            } else {
                "BLOCK"
            },
            || match id {
                1..=21 => structure(&f, id),
                22..=29 => effects(&f, id),
                _ => rv64(&f, id),
            },
        );
    }
    finish();
}

#[path = "reservations.rs"]
mod reservations;
