//! Signed MainCall probes. Keep the opcode and its oracle in the same transaction.
//! A successful submit is only complete once its own receipt is mined.
use crate::testing::*;
use vmwire::rt::Bytecode::*;

// Write exact VM instructions without relying on compiler lowering or folding.
macro_rules! code {
    ($($op:tt)*) => { vec![$($op as u8),*] };
}

fn submit(description: &str, bytecode: Vec<u8>) -> TestStep {
    TestStep::CallContract {
        description: description.into(),
        password: "123457".into(),
        fee: "1:248".into(),
        gas_max: 255,
        bytecode,
    }
}

fn invoke(description: &str, contract: &str, body: &str) -> TestStep {
    TestStep::CallContractFitsh {
        description: description.into(),
        password: "123457".into(),
        fee: "1:248".into(),
        gas_max: 255,
        lib_bindings: vec![("Probe".into(), contract.into())],
        fit_body: body.into(),
    }
}

fn mine(steps: &mut Vec<TestStep>, step: TestStep) {
    steps.extend([
        step,
        TestStep::MintBlock {
            description: "Mine signed opcode transaction".into(),
        },
        TestStep::Verify {
            description: "Confirm the submitted transaction ID is mined".into(),
            assertion: Assertion::SubmittedTxMined { offset_from_end: 0 },
        },
    ]);
}

fn deploy(steps: &mut Vec<TestStep>, contract: &str) {
    mine(
        steps,
        TestStep::DeployContract {
            contract_name: contract.into(),
            description: format!("Deploy {contract}"),
            gas_max: Some(255),
        },
    );
}

fn reject(steps: &mut Vec<TestStep>, step: TestStep, error: &str) {
    steps.push(TestStep::ExpectStepFailure {
        description: format!("Require rejection with {error}"),
        error_contains: Some(error.into()),
        step: Box::new(step),
    });
}

fn case(
    registry: &mut TestRegistry,
    id: &str,
    title: &str,
    contracts: Vec<ContractSource>,
    steps: Vec<TestStep>,
) {
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            id,
            title,
            "Assert VM results inside a signed MainCall and confirm inclusion",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts,
        steps,
    }));
}

pub fn register(registry: &mut TestRegistry) {
    register_fin(registry);
    register_calls(registry);
    let programs = [
        (
            "CHOP.JUMP",
            "Absolute and relative branches, taken and fallthrough",
            code![
                // Absolute targets 8 and 20 select 2, fallthrough selects 1.
                PFALSE BRL 0 8 P1 JMPL 0 9 P2 P1 EQ AST
                PTRUE BRL 0 20 P1 JMPL 0 21 P2 P2 EQ AST
                // Relative targets skip P1 and the two-byte jump.
                PFALSE BRS 3 P1 JMPS 1 P2 P1 EQ AST
                PTRUE BRS 3 P1 JMPS 1 P2 P2 EQ AST
                P0 RET
            ],
            code![JMPS 7 END],
            "ItrErr(JumpOverflow,",
        ),
        (
            "CHOP.STACK",
            "Preserve and reorder distinct stack sentinels",
            code![
                P3 DUP P3 EQ AST P3 EQ AST
                P1 P2 DUPN 2 P2 EQ AST P1 EQ AST P2 EQ AST P1 EQ AST
                P1 P2 P3 POPN 2 P1 EQ AST
                P1 P2 P3 ROLL 2 P1 EQ AST P3 EQ AST P2 EQ AST
                P1 P2 SWAP P1 EQ AST P2 EQ AST
                P1 P2 P3 REV 3 P1 EQ AST P2 EQ AST P3 EQ AST
                PU8 250 INC 5 DUP TIS 2 AST PU8 255 EQ AST
                PU8 5 DEC 5 P0 EQ AST
                P0 RET
            ],
            code![PU8 255 INC 1 RET],
            "Arithmetic(521): checked_add failed for 255 and 1",
        ),
        (
            "CHOP.LOCAL",
            "XLG and XOP select the intended local slots",
            code![
                // XLG: high three bits choose AND, OR, EQ, NE, GT, GE, LT, LE.
                ALLOC 64 PTRUE PUT 0 PFALSE PUT 31
                PFALSE XLG 0 NOT AST PTRUE XLG 63 AST
                P1 PUT 0 P3 PUT 31
                P3 XLG 95 AST P3 XLG 96 AST
                P2 XLG 159 AST P3 XLG 191 AST
                P2 XLG 192 AST P1 XLG 224 AST
                GET 0 P1 EQ AST GET 31 P3 EQ AST
                // XOP: high two bits choose ADD, SUB, MUL, DIV.
                PU8 12 PUT 63 P2 XOP 63 GET 63 PU8 14 EQ AST
                P3 XOP 127 GET 63 PU8 11 EQ AST
                P3 XOP 191 GET 63 PU8 33 EQ AST
                P3 XOP 255 GET 63 PU8 11 EQ AST
                GET 31 P3 EQ AST P0 RET
            ],
            code![ALLOC 31 P1 XLG 95 RET],
            "OutOfStack(402)",
        ),
        (
            "CHOP.BYTES",
            "Byte join, tail slicing and overwrite preserve exact bytes",
            code![
                PBUF 1 b'A' PNBUF PBUF 2 b'B' b'C' JOIN 3
                DUP PBUF 3 b'A' b'B' b'C' EQ AST
                DUP RIGHT 2 PBUF 2 b'B' b'C' EQ AST
                DUP RDROP 2 PBUF 1 b'A' EQ AST
                P1 PBUF 1 b'X' BUFSET PBUF 3 b'A' b'X' b'C' EQ AST
                P0 RET
            ],
            code![PBUF 1 b'A' P1 PBUF 1 b'X' BUFSET RET],
            "StackError(422): bufset buf overflow",
        ),
        (
            "CHOP.LIST",
            "Tuple conversion, list mutation and independent clone",
            code![
                NEWLIST DUP TLIST AST DUP TMAP NOT AST
                P2 APPEND P0 P1 INSERT
                DUP CLONE P1 P3 ITEMSET
                DUP P1 ITEMGET P3 EQ AST
                DUP TAKEFIRST P1 EQ AST LENGTH P1 EQ AST
                DUP P1 ITEMGET P2 EQ AST
                P0 REMOVE DUP LENGTH P1 EQ AST CLEAR LENGTH P0 EQ AST
                PBUF 1 b'a' PBUF 2 b'b' b'c' P2 PACKTUPLE
                DUP TID PU8 13 EQ AST TUPLE2LIST DUP TLIST AST
                ITEMCAT PBUF 3 b'a' b'b' b'c' EQ AST
                P0 RET
            ],
            code![NEWLIST P0 P3 ITEMSET RET],
            "CompoNoFindItem(516)",
        ),
        (
            "CHOP.MAP",
            "Merged map keys and values follow canonical key order",
            code![
                NEWMAP DUP TMAP AST DUP TLIST NOT AST
                PBUF 1 b'b' P2 INSERT
                NEWMAP PBUF 1 b'a' P1 INSERT MERGE
                DUP KEYS ITEMCAT PBUF 2 b'a' b'b' EQ AST
                DUP VALUES DUP P0 ITEMGET P1 EQ AST P1 ITEMGET P2 EQ AST
                PBUF 1 b'b' REMOVE LENGTH P1 EQ AST
                P0 RET
            ],
            code![NEWMAP P1 P2 INSERT NEWMAP P1 P3 INSERT MERGE RET],
            "CompoPackError(515): duplicate key in merge",
        ),
        (
            "CHOP.HEAP",
            "Short and long heap offsets with big-endian integer reads",
            code![
                HGROW 1 PU16 0x12 0x34 HWRITEX 6
                HREADU 0x43 PU16 0x12 0x34 EQ AST
                HGROW 1 PBUF 4 0x12 0x34 0x56 0x78 HWRITEXL 1 0
                // u32 segment 64 begins at byte 256.
                HREADUL 0x40 0x40 DUP TIS 4 AST PBUF 4 0x12 0x34 0x56 0x78 CU32 EQ AST
                HREADU 6 PU8 0x12 EQ AST HREADU 7 PU8 0x34 EQ AST
                HREADUL 1 3 PU8 0x78 EQ AST HREADUL 1 4 P0 EQ AST
                P0 RET
            ],
            code![HGROW 1 HREADUL 1 0 RET],
            "HeapError(424): read overflow",
        ),
        (
            "CHOP.MATH",
            "Bit operations, modular products and integer rounding",
            code![
                PU8 128 P3 BSHR PU8 16 EQ AST P3 P2 BSHL PU8 12 EQ AST
                PU8 0x5a PU8 0x33 BXOR PU8 0x69 EQ AST
                P3 PU8 4 POW PU8 81 EQ AST
                PU8 17 SQRT PU8 4 EQ AST PU8 17 SQRTUP PU8 5 EQ AST
                P1 P3 MAX P3 EQ AST P1 P2 P3 CLAMP P2 EQ AST
                P1 PU8 8 ABSDIFF PU8 7 EQ AST
                PU8 250 PU8 240 PU8 11 ADDMOD PU8 6 EQ AST
                PU8 250 PU8 239 PU8 11 MULMOD PU8 9 EQ AST
                PU8 10 P3 DIVUP PU8 4 EQ AST PU8 12 P3 DIVEXACT PU8 4 EQ AST
                P0 RET
            ],
            code![PU8 10 P3 DIVEXACT RET],
            "Arithmetic(521): arithmetic div_exact_op check failed with U8(10) and U8(3)",
        ),
    ];
    for (id, title, program, invalid, expected_error) in programs {
        let mut steps = Vec::new();
        mine(&mut steps, submit(title, program));
        reject(
            &mut steps,
            submit("Reject invalid operand", invalid),
            expected_error,
        );
        case(registry, id, title, vec![], steps);
    }
}

fn register_fin(registry: &mut TestRegistry) {
    // Reuse the contract's independently pinned expected values. Group by
    // family so a failing receipt identifies the affected arithmetic group.
    const CONTRACT: &str = "FinMathTest";
    let mut steps = vec![];
    deploy(&mut steps, CONTRACT);
    for (family, functions) in [
        (
            "FIN2",
            &[
                "fin2_div_policies",
                "fin2_div_boundaries",
                "fin2_sqrt_mul",
                "fin2_quantize",
                "fin2_sat",
            ][..],
        ),
        (
            "FIN3",
            &[
                "fin3_mul_div_policies",
                "fin3_mul_div_wide",
                "fin3_scaled_div",
                "fin3_dev_scaled",
                "fin3_mul_shr",
                "fin3_scaled_add_sub",
                "fin3_den_add_sub",
                "fin3_u64_mad",
            ][..],
        ),
        (
            "FIN4",
            &[
                "fin4_mul_add_div_policies",
                "fin4_mul_sub_div_policies",
                "fin4_mul3_div_policies",
                "fin4_wavg2",
                "fin4_lerp",
            ][..],
        ),
        (
            "FINP3/FINP4/FINPOW3",
            &[
                "finp_abs_diff_lte",
                "finp_within_bps",
                "finp_cross_mul",
                "finp_rpow",
            ][..],
        ),
    ] {
        let mut body = String::new();
        for function in functions {
            body.push_str(&format!("assert Probe.{function}() == (1 as u64)\n"));
        }
        body.push_str("return 0");
        mine(&mut steps, invoke(family, CONTRACT, &body));
    }
    // FIN4 ids 8,9: (9*8-6)/4 = 16.5 distinguishes half-up from half-even.
    mine(
        &mut steps,
        submit(
            "FIN4 subtraction midpoint",
            code![
                PU8 9 PU8 8 PU8 6 PU8 4 FIN4 8 PU8 17 EQ AST
                PU8 9 PU8 8 PU8 6 PU8 4 FIN4 9 PU8 16 EQ AST P0 RET
            ],
        ),
    );
    for (function, reason) in [
        ("fin2_err_div_exact_remainder", "div_exact"),
        ("fin2_err_quantize_ceil_width", "quantize_ceil"),
        ("fin3_err_mul_div_quotient_wide", "mul_div_floor"),
        ("fin4_err_mul_sub_div_underflow", "mul_sub_div_floor"),
        ("finp_err_within_bps_zero_ref", "within_bps"),
        ("finp_err_rpow_zero_base", "rpow_half_up"),
    ] {
        reject(
            &mut steps,
            invoke(function, CONTRACT, &format!("Probe.{function}()\nreturn 0")),
            &format!("Arithmetic(521): arithmetic {reason} check failed"),
        );
    }
    case(
        registry,
        "CHOP.FIN",
        "FIN families and arithmetic rejections",
        vec![make_contract_source(CONTRACT, &fin_math_contract())],
        steps,
    );
}

fn register_calls(registry: &mut TestRegistry) {
    let mut steps = vec![];
    for amount in [1u16, 6099] {
        let [hi, lo] = amount.to_be_bytes();
        mine(
            &mut steps,
            submit(
                &format!("BURN {amount} preserves stack"),
                code![
                    PU8 42 BURN hi lo PU8 42 EQ AST P0 RET
                ],
            ),
        );
        // This is a separate check of the submission estimate. Both programs
        // also assert the operand independently and require mined receipts.
        steps.push(if amount == 1 {
            TestStep::StoreLastVmGas {
                description: "Remember small BURN estimate".into(),
                variable: "small".into(),
            }
        } else {
            TestStep::Verify {
                description: "Larger BURN increases the estimated gas".into(),
                assertion: Assertion::GasUsedGreaterThanVar {
                    variable: "small".into(),
                },
            }
        });
    }
    // The complete program has one resource unit in addition to BURN.
    // Test the exact 6100-unit simulation ceiling and the first rejected program.
    let [hi, lo] = 6100u16.to_be_bytes();
    reject(
        &mut steps,
        submit(
            "BURN one beyond resource limit",
            code![
                PU8 42 BURN hi lo PU8 42 EQ AST P0 RET
            ],
        ),
        "OutOfGas(401): resource gas limit exceeded: used 6101 > limit 6100",
    );
    case(
        registry,
        "CHOP.BURN",
        "BURN operand preservation and relative gas",
        vec![],
        steps,
    );

    let library = simple_contract(
        "ChopLibrary",
        r#"
        function external ircode write_marker() -> u64 {
            storage_edit("marker", 77 as u64)
            return 77
        }
        function external ircode read_marker() -> u64 {
            var v = storage_load("marker")
            if v is nil { return 99 }
            return v
        }
    "#,
    );
    let owner = simple_contract(
        "ChopOwner",
        r#"
        library [Lib: {{ChopLibrary}}]
        function external ircode seed() -> u64 {
            storage_new("marker", 37 as u64, 100)
            return 37
        }
        function external ircode touch() -> u64 {
            storage_edit("marker", 84 as u64)
            return 84
        }
        function external ircode forbidden_write() -> u64 {
            return calluseview Lib::write_marker()
        }
        function external ircode inspect() -> u64 {
            var local = calluseview Lib::read_marker()
            var remote = Lib:read_marker()
            assert remote == (99 as u64)
            return local
        }
    "#,
    );
    let mut steps = vec![];
    deploy(&mut steps, "ChopLibrary");
    deploy(&mut steps, "ChopOwner");
    let call = |desc: &str, body: &str| invoke(desc, "ChopOwner", body);
    mine(
        &mut steps,
        call("Seed owner storage", "assert Probe.seed() == 37\nreturn 0"),
    );
    let read = "assert Probe.inspect() == 37\nreturn 0";
    mine(
        &mut steps,
        call(
            "Use view reads caller storage, external view reads library storage",
            read,
        ),
    );
    reject(
        &mut steps,
        call(
            "Use view cannot write caller storage",
            "Probe.forbidden_write()\nreturn 0",
        ),
        "InstDisabled(222)",
    );
    mine(&mut steps, call("Read after denied write", read));
    for (opcode, error) in [
        ("PU8 73 ERR", "ThrowAbort(652): VM return failed: 73"),
        ("ABT", "ThrowAbort(652): VM return failed: nil"),
        ("NT END", "InstNeverTouch(224)"),
    ] {
        let body = format!("Probe.touch()\nbytecode {{ {opcode} }}");
        reject(&mut steps, call(opcode, &body), error);
        mine(
            &mut steps,
            call(&format!("Storage unchanged after {opcode}"), read),
        );
    }
    mine(
        &mut steps,
        call(
            "Commit the same mutation without an abort",
            "assert Probe.touch() == 84\nreturn 0",
        ),
    );
    mine(
        &mut steps,
        call(
            "Read committed mutation",
            "assert Probe.inspect() == 84\nreturn 0",
        ),
    );
    case(
        registry,
        "CHOP.CALL",
        "CALLUSEVIEW and state after ERR, ABT, NT",
        vec![
            make_contract_source("ChopLibrary", &library),
            make_contract_source("ChopOwner", &owner),
        ],
        steps,
    );
}
