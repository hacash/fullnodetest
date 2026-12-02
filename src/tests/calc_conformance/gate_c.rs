use std::fs;
use std::path::PathBuf;

use super::common;

use vm::calc::container::{CODE_BASE, CalcContainer, CalcSegment};
use vm::calc::interp::{self, CalcAbort};
use vm::calc::{CalcAbort2, CalcFnObj, CalcHostConfig, CalcRunLimits};

fn r_type(f7: u32, rs2: u32, rs1: u32, f3: u32, rd: u32, op: u32) -> u32 {
    (f7 << 25) | (rs2 << 20) | (rs1 << 15) | (f3 << 12) | (rd << 7) | op
}
fn i_type(imm: i32, rs1: u32, f3: u32, rd: u32, op: u32) -> u32 {
    (((imm as u32) & 0xfff) << 20) | (rs1 << 15) | (f3 << 12) | (rd << 7) | op
}
fn s_type(imm: i32, rs2: u32, rs1: u32, f3: u32, op: u32) -> u32 {
    let imm = (imm as u32) & 0xfff;
    ((imm >> 5) << 25) | (rs2 << 20) | (rs1 << 15) | (f3 << 12) | ((imm & 0x1f) << 7) | op
}

fn addi(rd: u32, rs1: u32, imm: i32) -> u32 {
    i_type(imm, rs1, 0, rd, 0x13)
}
fn lui(rd: u32, imm20: u32) -> u32 {
    ((imm20 & 0xfffff) << 12) | (rd << 7) | 0x37
}
fn jalr(rs1: u32) -> u32 {
    i_type(0, rs1, 0, 0, 0x67)
}
fn ecall() -> u32 {
    0x00000073
}
fn sd(rs2: u32, rs1: u32, imm: i32) -> u32 {
    s_type(imm, rs2, rs1, 3, 0x23)
}
fn ld(rd: u32, rs1: u32, imm: i32) -> u32 {
    i_type(imm, rs1, 3, rd, 0x03)
}

fn andn(rd: u32, rs1: u32, rs2: u32) -> u32 {
    r_type(0b0100000, rs2, rs1, 0b111, rd, 0b0110011)
}

fn beq(rs1: u32, rs2: u32, imm: i32) -> u32 {
    let i = (imm as u32) & 0x1fff;
    ((i >> 12) << 31)
        | (((i >> 5) & 0x3f) << 25)
        | (rs2 << 20)
        | (rs1 << 15)
        | (0 << 12)
        | (((i >> 1) & 0xf) << 8)
        | (((i >> 11) & 1) << 7)
        | 0x63
}

fn li(reg: u32, imm: u64) -> Vec<u32> {
    let hi = ((imm as i64) as u32 as u64 + 0x800) >> 12;
    let lo = (imm as i64) as i32 - ((hi as i64) << 12) as i32;
    if hi == 0 {
        vec![addi(reg, 0, lo)]
    } else {
        vec![lui(reg, hi as u32), addi(reg, reg, lo)]
    }
}

fn words(v: Vec<u32>) -> Vec<u8> {
    v.iter().flat_map(|w| w.to_le_bytes()).collect()
}

fn code_container(
    profile: u8,
    mem_kib: u32,
    input_max: u16,
    output_max: u16,
    code: Vec<u8>,
) -> CalcContainer {
    let guest_end = CODE_BASE + code.len() as u64;
    let need = vm::calc::container::min_mem_kib_for(guest_end, input_max as u64, output_max as u64)
        .expect("matrix kernel fits the engine window");
    let mem_kib = mem_kib.max(need);
    CalcContainer::from_code(
        profile,
        mem_kib,
        CODE_BASE as u32,
        code,
        input_max,
        output_max,
    )
}

fn hole_container(entry_code: Vec<u8>, far_code: Vec<u8>) -> CalcContainer {
    let mut segs = vec![CalcSegment::rx(CODE_BASE as u32, entry_code)];
    if !far_code.is_empty() {
        segs.push(CalcSegment::rx(0x2000, far_code));
    }
    segs.sort_by_key(|s| s.vaddr);
    let guest_end = segs
        .iter()
        .map(|s| s.vaddr as u64 + s.data.len() as u64)
        .max()
        .unwrap();
    let mem_kib = vm::calc::container::min_mem_kib_for(guest_end, 0, 16)
        .expect("hole kernel fits the engine window");
    CalcContainer {
        profile: 0,
        mem_kib,
        entry: CODE_BASE as u32,
        segs,
        input_max: 0,
        output_max: 16,
    }
}

pub struct MatrixOutcome {
    pub interp: String,
    pub aot: String,
    pub lockstep_result: Result<(), String>,
    pub cycles_used: u64,
    pub resource: i64,
}

pub fn three_run_container(c: &CalcContainer, input: &[u8], budget: u64) -> MatrixOutcome {
    let cap = &common::production_cap();
    let module =
        vm::calc::verify::verify_container_with_cap(c, cap).expect("matrix container verifies");
    let (ir, iregs, imem, _trace) = interp::run_with_state(&module, c, input, budget);
    let aot = vm::calc::aot::aot_compile(&module).expect("aot compiles");
    let (aout, aregs, amem) = aot.run_with_state(&module, c, input, budget);
    let aot_cycles = aout.cycles_used;

    let mut problems = Vec::new();
    let interp_desc = match &ir {
        Ok(run) => format!("ok:0 cycles={}", run.cycles_used),
        Err((CalcAbort::GuestExit(code), used)) => format!("ok:{code} cycles={used}"),
        Err((CalcAbort::Trap(t), used)) => format!("trap:{t} cycles={used}"),
        Err((a, used)) => format!("{a:?} cycles={used}"),
    };
    let aot_desc = match (&aout.output, aout.abort) {
        (Some(_), None) => format!("ok:{} cycles={}", aout.exit_code, aout.cycles_used),
        (None, Some(CalcAbort2::Trap)) if aout.exit_code != 0 => {
            format!("ok:{} cycles={}", aout.exit_code, aout.cycles_used)
        }
        (None, Some(a)) => format!("{a:?} cycles={}", aout.cycles_used),
        _ => "inconsistent".to_string(),
    };

    let norm = |s: &str| {
        s.split(" cycles=")
            .next()
            .unwrap_or("")
            .to_string()
            .replace(&format!("trap:{}", ""), "trap-class")
    };
    let norm_aot = match (&aout.output, aout.abort) {
        (Some(_), None) => format!("ok:{}", aout.exit_code),
        (None, Some(CalcAbort2::Trap)) if aout.exit_code != 0 => format!("ok:{}", aout.exit_code),
        (None, Some(a)) => format!("{a:?}"),
        _ => "inconsistent".to_string(),
    };
    let norm_interp = match &ir {
        Ok(_) => "ok:0".to_string(),
        Err((CalcAbort::GuestExit(_), _)) => format!("ok:{}", guest_exit_of(&ir)),
        Err((CalcAbort::Trap(_), _)) => "CalcAbort2::Trap".to_string(),
        Err((a, _)) => format!("{a:?}"),
    };
    if norm_interp != norm_aot {
        problems.push(format!(
            "stop class differs: interp={norm_interp} aot={norm_aot}"
        ));
    }
    let interp_cycles = match &ir {
        Ok(r) => r.cycles_used,
        Err((_, u)) => *u,
    };
    if interp_cycles != aot_cycles {
        problems.push(format!(
            "cycles differ: interp={interp_cycles} aot={}",
            aout.cycles_used
        ));
    }
    if iregs != aregs {
        let r = (0..32).find(|&i| iregs[i] != aregs[i]).unwrap();
        problems.push(format!("register x{r} differs"));
    }
    if imem != amem {
        let off = (0..imem.len().min(amem.len())).find(|&i| imem[i] != amem[i]);
        match off {
            Some(o) => problems.push(format!("memory differs at {o:#x}")),
            None => problems.push(format!(
                "memory length differs {} vs {}",
                imem.len(),
                amem.len()
            )),
        }
    }

    let obj = CalcFnObj::build(c.clone(), cap, CalcHostConfig::new()).expect("lockstep obj builds");
    let setup = 64 + c.mem_kib as u64 * 16;
    let exec = obj.run(
        input,
        CalcRunLimits {
            cycles: setup + budget,
            resource: -1,
            deadline: None,
        },
    );
    let lockstep_result = match (&exec.result, exec.exit_code) {
        (Ok(_), 0) => Ok(()),
        _ => Err(format!("{:?}", exec.result)),
    };
    MatrixOutcome {
        interp: interp_desc,
        aot: aot_desc,
        lockstep_result,
        cycles_used: exec.cycles_used,
        resource: exec.resource,
    }
    .checked(problems)
}

fn guest_exit_of(r: &Result<interp::CalcRun, (CalcAbort, u64)>) -> u64 {
    match r {
        Err((CalcAbort::GuestExit(c), _)) => *c,
        _ => 0,
    }
}

impl MatrixOutcome {
    fn checked(mut self, problems: Vec<String>) -> Self {
        if !problems.is_empty() {
            self.lockstep_result = self.lockstep_result.and(Err(format!(
                "interp/aot full-state mismatch: {}",
                problems.join("; ")
            )));
        }
        self
    }
}

fn expect_trap(out: &MatrixOutcome, ctx: &str) {
    assert!(
        out.interp.starts_with("trap:") || out.interp.contains("GuestExit"),
        "{ctx}: expected a Trap-class stop, got {} / aot {}",
        out.interp,
        out.aot
    );
    assert!(
        out.lockstep_result.is_err(),
        "{ctx}: lockstep must classify Trap"
    );
}

#[test]
fn matrix_decode_rejections() {
    let cap = common::production_cap();

    let c = code_container(
        0,
        4,
        0,
        16,
        words(vec![andn(1, 2, 3), addi(17, 0, 0), addi(10, 0, 0), ecall()]),
    );
    let err = format!(
        "{:?}",
        vm::calc::verify::verify_container_with_cap(&c, &cap)
            .err()
            .expect("andn on p0 must be rejected")
    );
    assert!(err.contains("bitmanip"), "andn on profile 0: {err}");

    let c = CalcContainer::from_code(
        0,
        vm::calc::container::min_mem_kib_for(CODE_BASE + 4, 0, 16).unwrap(),
        CODE_BASE as u32,
        vec![0x85, 0x00, 0x01, 0x00],
        0,
        16,
    );
    let err = format!(
        "{:?}",
        vm::calc::verify::verify_container_with_cap(&c, &cap)
            .err()
            .expect("compressed on p0 must be rejected")
    );
    assert!(err.contains("compressed"), "c.addi on profile 0: {err}");

    let c = code_container(
        4,
        4,
        0,
        16,
        words(vec![addi(17, 0, 0), addi(10, 0, 0), ecall()]),
    );
    let err = format!(
        "{:?}",
        vm::calc::verify::verify_container_with_cap(&c, &cap)
            .err()
            .expect("hash profile must be rejected")
    );
    assert!(err.to_lowercase().contains("profile"), "profile 4: {err}");

    for p in [0u8, 1, 2, 3] {
        let c = code_container(
            p,
            4,
            0,
            16,
            words(vec![0x0000_100f, addi(17, 0, 0), addi(10, 0, 0), ecall()]),
        );
        let err = format!(
            "{:?}",
            vm::calc::verify::verify_container_with_cap(&c, &cap)
                .err()
                .expect("fence.i must be rejected")
        );
        assert!(!err.is_empty());
    }

    let c = code_container(
        0,
        4,
        0,
        16,
        words(vec![r_type(0b0101010, 3, 2, 0, 1, 0x33), ecall()]),
    );
    assert!(
        vm::calc::verify::verify_container_with_cap(&c, &cap).is_err(),
        "illegal funct must be rejected"
    );
}

#[test]
fn matrix_ecall_semantics() {
    let code = words(vec![
        addi(17, 0, 0),
        addi(10, 0, 0),
        addi(11, 0, 0),
        ecall(),
    ]);
    let c = code_container(0, 4, 0, 16, code);
    let out = three_run_container(&c, &[], 100_000);
    assert!(
        out.interp.starts_with("ok:0"),
        "HALT success: {}",
        out.interp
    );
    assert!(out.lockstep_result.is_ok());

    let code = words(vec![
        addi(17, 0, 0),
        addi(10, 0, 42),
        addi(11, 0, 0),
        ecall(),
    ]);
    let c = code_container(0, 4, 0, 16, code);
    let out = three_run_container(&c, &[], 100_000);
    assert!(
        out.interp.starts_with("ok:42"),
        "HALT nonzero: {}",
        out.interp
    );
    assert!(out.lockstep_result.is_err());

    for a7 in 1u64..=6 {
        let mut code = li(17, a7);
        code.extend([addi(10, 0, 0), ecall()]);
        let c = code_container(0, 4, 0, 16, words(code));
        let out = three_run_container(&c, &[], 100_000);
        expect_trap(&out, &format!("hash ecall a7={a7}"));
    }

    for p in [0u8, 2, 3] {
        let c = code_container(p, 4, 0, 16, words(vec![0x0010_0073]));
        let out = three_run_container(&c, &[], 100_000);
        expect_trap(&out, &format!("ebreak p{p}"));
        let c = code_container(p, 4, 0, 16, words(vec![0xC000_1073]));
        let out = three_run_container(&c, &[], 100_000);
        expect_trap(&out, &format!("unimp p{p}"));
    }

    for a7 in [16u64, 20, 31] {
        let mut code = li(17, a7);
        code.extend([ecall()]);
        let c = code_container(0, 4, 0, 16, words(code));
        let out = three_run_container(&c, &[], 100_000);
        expect_trap(&out, &format!("hint ecall a7={a7}"));
    }

    let mut code = li(17, 99);
    code.extend([ecall()]);
    let c = code_container(0, 4, 0, 16, words(code));
    let out = three_run_container(&c, &[], 100_000);
    expect_trap(&out, "unknown ecall a7=99");
}

#[test]
fn matrix_memory_permissions() {
    let code = words(vec![lui(5, 0x1), sd(0, 5, 0), addi(17, 0, 0), ecall()]);
    let c = code_container(0, 8, 0, 16, code);
    let out = three_run_container(&c, &[], 100_000);
    expect_trap(&out, "store to RX");

    let code1 = words(vec![
        lui(5, 0x1),
        addi(5, 5, 0x100),
        ld(6, 5, 0),
        addi(17, 0, 0),
        ecall(),
    ]);
    let c = hole_container(code1, words(vec![addi(17, 0, 0), ecall()]));
    let out = three_run_container(&c, &[], 100_000);
    expect_trap(&out, "load from hole");

    let code1 = words(vec![lui(5, 0x1), addi(5, 5, 0x180), jalr(5)]);
    let c = hole_container(code1, words(vec![addi(17, 0, 0), ecall()]));
    let out = three_run_container(&c, &[], 100_000);
    expect_trap(&out, "fetch from hole");

    let code1 = words(vec![
        lui(5, 0x1),
        addi(5, 5, 0x1a),
        ld(6, 5, 0),
        addi(17, 0, 0),
        addi(10, 0, 0),
        ecall(),
    ]);
    let c = hole_container(code1, words(vec![addi(17, 0, 0), ecall()]));
    let out = three_run_container(&c, &[], 100_000);
    expect_trap(&out, "misaligned load crossing RX into hole");

    let code = words(vec![
        addi(5, 2, -8),
        sd(0, 5, 3),
        ld(6, 5, 3),
        addi(17, 0, 0),
        addi(10, 0, 0),
        addi(11, 0, 0),
        ecall(),
    ]);
    let c = code_container(0, 8, 0, 16, code);
    let out = three_run_container(&c, &[], 100_000);
    assert!(
        out.interp.starts_with("ok:0"),
        "misaligned RW access: {}",
        out.interp
    );
    assert!(out.lockstep_result.is_ok());

    for (delta, want_trap, label) in [
        (-1024i32, false, "store inside the stack window"),
        (-2048, false, "store at stack_bottom (lowest mapped byte)"),
        (-2049, true, "store one byte into the guard band"),
        (-2304, true, "store 256 bytes into the guard band"),
    ] {
        let code = words(vec![
            lui(5, 0x1),
            addi(2, 2, delta),
            sd(5, 2, 0),
            addi(17, 0, 0),
            addi(10, 0, 0),
            addi(11, 0, 0),
            ecall(),
        ]);
        let c = code_container(0, 0, 0, 16, code);
        let out = three_run_container(&c, &[], 100_000);
        if want_trap {
            expect_trap(&out, label);
        } else {
            assert!(
                out.lockstep_result.is_ok(),
                "{label}: must run to HALT; {:?}",
                out.lockstep_result
            );
        }
    }

    let code = words(vec![
        addi(2, 2, -2049),
        ld(5, 2, 0),
        addi(17, 0, 0),
        addi(10, 0, 0),
        ecall(),
    ]);
    let c = code_container(0, 0, 0, 16, code);
    let out = three_run_container(&c, &[], 100_000);
    expect_trap(&out, "load from the guard band");
}

#[test]
fn matrix_gas_formulas() {
    let probe = code_container(
        0,
        0,
        0,
        16,
        words(vec![
            addi(17, 0, 0),
            addi(10, 0, 0),
            addi(11, 0, 0),
            ecall(),
        ]),
    );
    let base = probe.mem_kib;
    for mem_kib in [base, base + 8, base + 24] {
        let c = code_container(
            0,
            mem_kib,
            0,
            16,
            words(vec![
                addi(17, 0, 0),
                addi(10, 0, 0),
                addi(11, 0, 0),
                ecall(),
            ]),
        );
        let mem_kib = c.mem_kib;
        let out = three_run_container(&c, &[], 1_000_000);
        let setup = 64 + mem_kib as u64 * 16;

        assert_eq!(
            out.cycles_used,
            setup + 4,
            "setup formula for mem_kib={mem_kib}"
        );

        assert_eq!(
            out.resource,
            2 * mem_kib as i64,
            "resource formula for mem_kib={mem_kib}"
        );
    }

    let c = code_container(
        0,
        0,
        0,
        64,
        words(vec![
            addi(17, 0, 0),
            addi(10, 0, 0),
            addi(11, 0, 0),
            ecall(),
        ]),
    );
    let cap = common::production_cap();
    let obj = CalcFnObj::build(c.clone(), &cap, CalcHostConfig::new()).unwrap();

    let reservation = 4 + 2 * c.mem_kib as i64;
    let exec = obj.run(
        &[],
        CalcRunLimits {
            cycles: 1_000_000,
            resource: reservation - 1,
            deadline: None,
        },
    );
    assert!(matches!(exec.result, Err(CalcAbort2::OutOfResource)));
    assert_eq!(exec.cycles_used, 0, "OutOfResource is pre-flight: 0 cycles");
    let exec = obj.run(
        &[],
        CalcRunLimits {
            cycles: 1_000_000,
            resource: reservation,
            deadline: None,
        },
    );
    assert!(
        exec.result.is_ok(),
        "resource budget exactly at the reservation runs"
    );

    let code = words(vec![
        addi(5, 0, 1),
        addi(6, 0, 1),
        beq(0, 0, 8),
        addi(17, 0, 0),
        addi(10, 0, 0),
        addi(11, 0, 0),
        ecall(),
    ]);
    let c = code_container(0, 0, 0, 16, code);
    let mem_kib = c.mem_kib;
    let cap = common::production_cap();
    let obj = CalcFnObj::build(c.clone(), &cap, CalcHostConfig::new()).unwrap();
    let setup = 64 + mem_kib as u64 * 16;

    let full = obj.run(
        &[],
        CalcRunLimits {
            cycles: setup + 1000,
            resource: -1,
            deadline: None,
        },
    );
    let full_cycles = full.cycles_used;

    let starved = obj.run(
        &[],
        CalcRunLimits {
            cycles: setup + 3,
            resource: -1,
            deadline: None,
        },
    );
    match &starved.result {
        Err(CalcAbort2::OutOfGas) => {}
        other => panic!("expected OutOfGas, got {other:?}"),
    }
    assert_eq!(
        starved.cycles_used,
        setup + 3,
        "the unaffordable block charge is not counted"
    );
    assert!(full_cycles > starved.cycles_used);

    assert_eq!(vm::calc::CYCLES_PER_COMPUTE, 56);
}

use crate::testing::registry::SimpleTestCase;
use crate::testing::types::{
    ContractSource, ExpectedOutcome, TestCategory, TestMetadata, TestPriority, TestStep,
};

fn hex_container(c: &CalcContainer) -> String {
    hex::encode(c.encode().expect("container encodes"))
}

fn matrix_contract(name: &str, container_hex: &str) -> ContractSource {
    let src = format!(
        "pragma fitsh 1.0.0\n\ncontract {name} {{\n    \
         function rv64im go(data: bytes) -> bytes = 0x{container_hex}\n    \
         function external run(data: bytes) -> bytes {{\n        \
         return self::go(data)\n    }}\n}}\n"
    );
    ContractSource::new(name, &src)
}

#[test]
fn matrix_chain_rules() {
    let mut runner = super::gate_b::chain_runner();

    let c = code_container(
        0,
        4,
        0,
        16,
        words(vec![
            addi(17, 0, 0),
            addi(10, 0, 7),
            addi(11, 0, 0),
            ecall(),
        ]),
    );
    let hexc = hex_container(&c);
    let key = "CalcConfMatrixHalt7";
    let case = SimpleTestCase {
        metadata: TestMetadata::new(
            "CALC.MATRIX.HALT7",
            "halt-nonzero on chain",
            "kernel exits 7: sandbox errors, maincall tx rejected",
            TestCategory::EdgeCase,
            ExpectedOutcome::Success,
            TestPriority::P0,
        ),
        steps: vec![
            TestStep::DeployContract {
                contract_name: key.to_string(),
                description: "deploy halt-7 kernel".into(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "mine deploy".into(),
            },
            TestStep::SandboxCall {
                description: "sandbox pure call sees the trap".into(),
                contract_key: key.to_string(),
                function: "run".into(),
                params: "0x:bytes".to_string(),
            },
        ],
        contracts: vec![matrix_contract(key, &hexc)],
    };
    let res = runner.run_single(&case);

    let sandbox_output = res
        .steps
        .iter()
        .map(|s| s.output.as_str())
        .collect::<Vec<_>>()
        .join(" | ");
    assert!(
        sandbox_output.to_lowercase().contains("fail")
            || sandbox_output.contains("error")
            || !res.steps.iter().all(|s| s.success),
        "halt-7 sandbox must error, got: {sandbox_output}"
    );

    let c = code_container(
        0,
        4,
        0,
        16,
        words(vec![
            addi(17, 0, 0),
            addi(10, 0, 0),
            addi(11, 0, 0),
            ecall(),
        ]),
    );
    let hexc = hex_container(&c);
    let key = "CalcConfMatrixInputOver";
    let case = SimpleTestCase {
        metadata: TestMetadata::new(
            "CALC.MATRIX.INPUTMAX",
            "input over input_max",
            "1-byte input into input_max=0 kernel: 0-cycle trap",
            TestCategory::EdgeCase,
            ExpectedOutcome::Success,
            TestPriority::P0,
        ),
        steps: vec![
            TestStep::DeployContract {
                contract_name: key.to_string(),
                description: "deploy input_max=0 kernel".into(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "mine deploy".into(),
            },
            TestStep::ExpectStepFailure {
                description: "oversized input traps pre-flight".into(),
                error_contains: None,
                step: Box::new(TestStep::SandboxCall {
                    description: "1-byte input".into(),
                    contract_key: key.to_string(),
                    function: "run".into(),
                    params: "0x11:bytes".to_string(),
                }),
            },
        ],
        contracts: vec![matrix_contract(key, &hexc)],
    };
    let res = runner.run_single(&case);
    assert!(res.success, "input-over case: {:?}", res.error_message);

    let c = code_container(
        0,
        4,
        0,
        2000,
        words(vec![
            addi(17, 0, 0),
            addi(10, 0, 0),
            addi(11, 0, 0),
            ecall(),
        ]),
    );
    let hexc = hex_container(&c);
    let over = matrix_contract("CalcConfOutputOver", &hexc);
    let compiled = vm::fitshc::compile(&crate::testing::contracts::normalize_fitsh_source(
        &over.fitsh_code,
    ));
    // BUILD-TEST-PLAN WP2 (§3): the fitsh compiler performs no chain admission
    // (chain resources are verified independently by the chain, see
    // `vm::contract::verify_userfunc_code`). output_max=2000 > value_size=1280
    // therefore *compiles*; the acceptance item is that the simulated chain
    // still rejects the deploy.
    assert!(
        compiled.is_ok(),
        "WP2: the compiler must not enforce chain caps: {:?}",
        compiled.err()
    );
    let reject_case = SimpleTestCase {
        metadata: TestMetadata::new(
            "CALC.MATRIX.OUTPUTOVER",
            "output_max over value_size deploys rejected",
            "over-cap kernel passes fitsh admission (WP2) but the chain rejects the deploy",
            TestCategory::EdgeCase,
            ExpectedOutcome::Success,
            TestPriority::P0,
        ),
        steps: vec![TestStep::ExpectStepFailure {
            description: "over-cap kernel deploy is rejected on chain".into(),
            error_contains: None,
            step: Box::new(TestStep::DeployContract {
                contract_name: "CalcConfOutputOver".to_string(),
                description: "deploy output_max=2000 kernel".into(),
                gas_max: None,
            }),
        }],
        contracts: vec![over],
    };
    let res = runner.run_single(&reject_case);
    assert!(
        res.success,
        "over-cap deploy must be rejected on chain: {:?}",
        res.error_message
    );

    let bad = "pragma fitsh 1.0.0\n\ncontract T {\n    function external rv64im go(data: bytes) -> bytes = 0x00000000\n}\n";
    assert!(vm::fitshc::compile(&crate::testing::contracts::normalize_fitsh_source(bad)).is_err());

    let consistent = code_container(
        0,
        4,
        0,
        16,
        words(vec![
            addi(17, 0, 0),
            addi(10, 0, 0),
            addi(11, 0, 0),
            ecall(),
        ]),
    );
    let out = three_run_container(&consistent, &[], 100_000);
    assert!(out.lockstep_result.is_ok());
}

#[test]
fn matrix_chain_gas_accounting() {
    let mut runner = super::gate_b::chain_runner();

    fn div(rd: u32, rs1: u32, rs2: u32) -> u32 {
        r_type(1, rs2, rs1, 0b100, rd, 0x33)
    }

    fn kernel_cycles(n_tail: u32, div_not_addi: bool) -> Vec<u8> {
        let mut body: Vec<u32> = Vec::new();
        for _ in 0..10 {
            body.push(addi(5, 5, 1));
        }
        for _ in 0..n_tail {
            body.push(if div_not_addi {
                div(6, 5, 5)
            } else {
                addi(5, 5, 1)
            });
        }
        body.extend([addi(17, 0, 0), addi(10, 0, 0), addi(11, 0, 0), ecall()]);
        words(body)
    }

    fn kernel_run(
        runner: &mut crate::testing::runner::TestRunner,
        n_tail: u32,
        div_not_addi: bool,
        tag: &str,
    ) -> (u64, i64) {
        let c = code_container(0, 8, 0, 16, kernel_cycles(n_tail, div_not_addi));
        let hexc = hex_container(&c);
        let key = format!("CalcConfMatrixGas{tag}");
        let case = SimpleTestCase {
            metadata: TestMetadata::new(
                &format!("CALC.MATRIX.GAS.{tag}"),
                "chain gas rate",
                "sandbox compute buckets",
                TestCategory::EdgeCase,
                ExpectedOutcome::Success,
                TestPriority::P0,
            ),
            steps: vec![
                TestStep::DeployContract {
                    contract_name: key.clone(),
                    description: format!("deploy gas kernel {tag}").into(),
                    gas_max: None,
                },
                TestStep::MintBlock {
                    description: "mine deploy".into(),
                },
                TestStep::SandboxCall {
                    description: format!("pure call {tag}").into(),
                    contract_key: key.clone(),
                    function: "run".into(),
                    params: "0x:bytes".to_string(),
                },
            ],
            contracts: vec![matrix_contract(&key, &hexc)],
        };
        let res = runner.run_single(&case);
        assert!(res.success, "gas case {tag}: {:?}", res.error_message);
        let step = res.steps.last().expect("sandbox step");
        (
            step.vm_gas_compute.expect("compute bucket"),
            step.vm_gas_resource.expect("resource bucket") as i64,
        )
    }

    let (comp_a, res_a) = kernel_run(&mut runner, 112, false, "A");
    let (comp_b, res_b) = kernel_run(&mut runner, 112, true, "B");
    eprintln!(
        "chain gas: addi kernel compute={comp_a} resource={res_a}; div kernel compute={comp_b} resource={res_b}"
    );
    assert_eq!(
        comp_b - comp_a,
        22,
        "1232 added engine cycles == exactly 22 compute at CYCLES_PER_COMPUTE=56"
    );
    assert_eq!(
        res_a, res_b,
        "resource dimension does not scale with cycles (same-size kernels)"
    );
}

#[test]
fn matrix_report_fragment() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/calc-conformance");
    fs::create_dir_all(&dir).expect("dir");
    fs::write(dir.join("gate-c-matrix.txt"), "gate C matrix executed\n").expect("write");
}
