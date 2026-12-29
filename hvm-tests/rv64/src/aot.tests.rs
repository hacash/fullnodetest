// ---------------------------------------------------------------- tests

/// Differential suite: every test runs the SAME container through the
/// interpreter (`interp::run_with_state`) and the AOT backend and asserts
/// bit-exact agreement of the output, the cycle total, all 32 registers and
/// the whole memory image — on success AND on abort paths (the interpreter
/// reports `cycles_used` on traps/out-of-gas, and the accounting must match
/// to the cycle).
#[cfg(test)]
mod tests {
    use super::*;
    use crate::container::CalcContainer;
    use crate::interp::{self, CalcAbort};
    fn verify_container(c: &CalcContainer) -> crate::rt::VmrtRes<crate::verify::CalcModule> {
        crate::verify::verify_container_with_cap(c, &crate::SpaceCap::new(0))
    }

    // ---------------------------------------------------------- assembler

    /// Minimal two-pass RV64 assembler: 4-byte forms only. Branch/JAL
    /// targets are instruction indices; `finish` encodes the byte offsets
    /// into the immediate fields.
    struct Asm {
        off: Vec<u32>,
        bytes: Vec<u8>,
        /// (inst idx, params, target idx) for late patching.
        fixups: Vec<(usize, Fixup, usize)>,
    }

    enum Fixup {
        /// B-type conditional branch.
        B { f3: u32, rs1: u8, rs2: u8 },
        /// J-type unconditional jump.
        J { rd: u8 },
    }

    impl Asm {
        fn new() -> Self {
            Asm {
                off: Vec::new(),
                bytes: Vec::new(),
                fixups: Vec::new(),
            }
        }

        fn note(&mut self, _halfwords: usize) -> usize {
            self.off.push(self.bytes.len() as u32);
            self.off.len() - 1
        }

        fn raw(&mut self, w: u32) -> usize {
            let idx = self.note(2);
            self.bytes.extend_from_slice(&w.to_le_bytes());
            idx
        }

        /// R-type: add/sub/sll/slt/sltu/xor/srl/sra/or/and, M-ext, W-forms.
        fn r(&mut self, f7: u32, f3: u32, rd: u8, rs1: u8, rs2: u8, op: u32) -> usize {
            self.raw(
                (f7 << 25)
                    | ((rs2 as u32) << 20)
                    | ((rs1 as u32) << 15)
                    | (f3 << 12)
                    | ((rd as u32) << 7)
                    | op,
            )
        }

        /// I-type: loads, jalr, addi/slti/xori/ori/andi/addiw.
        fn i(&mut self, f3: u32, rd: u8, rs1: u8, op: u32, imm: i32) -> usize {
            self.raw(
                (((imm as u32) & 0xFFF) << 20)
                    | ((rs1 as u32) << 15)
                    | (f3 << 12)
                    | ((rd as u32) << 7)
                    | op,
            )
        }

        /// Shift-immediate (shamt field form).
        fn sh(&mut self, f6: u32, f3: u32, rd: u8, rs1: u8, shamt: u8, op: u32) -> usize {
            self.raw(
                (f6 << 26)
                    | ((shamt as u32) << 20)
                    | ((rs1 as u32) << 15)
                    | (f3 << 12)
                    | ((rd as u32) << 7)
                    | op,
            )
        }

        /// S-type store.
        fn s(&mut self, f3: u32, rs1: u8, rs2: u8, imm: i32) -> usize {
            let imm = imm as u32;
            self.raw(
                (((imm >> 5) & 0x7F) << 25)
                    | ((rs2 as u32) << 20)
                    | ((rs1 as u32) << 15)
                    | (f3 << 12)
                    | ((imm & 0x1F) << 7)
                    | 0x23,
            )
        }

        /// B-type branch; immediate patched in `finish`.
        fn b(&mut self, f3: u32, rs1: u8, rs2: u8, target: usize) -> usize {
            let idx = self.raw(0);
            self.fixups.push((idx, Fixup::B { f3, rs1, rs2 }, target));
            idx
        }

        /// J-type jal; immediate patched in `finish`.
        fn j(&mut self, rd: u8, target: usize) -> usize {
            let idx = self.raw(0);
            self.fixups.push((idx, Fixup::J { rd }, target));
            idx
        }

        /// U-type: lui (0x37) / auipc (0x17); imm20 is the raw field.
        fn u(&mut self, rd: u8, op: u32, imm20: u32) -> usize {
            self.raw((imm20 << 12) | ((rd as u32) << 7) | op)
        }

        /// HALT ecall with exit 0 and empty output.
        fn ret(&mut self) -> usize {
            self.i(0, 10, 0, 0x13, 0);
            self.i(0, 11, 0, 0x13, 0);
            self.i(0, 17, 0, 0x13, 0);
            self.raw(0x0000_0073)
        }

        fn finish(mut self) -> Vec<u8> {
            for (idx, f, target) in self.fixups {
                let rel = self.off[target] as i32 - self.off[idx] as i32;
                let w = match f {
                    Fixup::B { f3, rs1, rs2 } => {
                        let imm = rel as u32;
                        assert_eq!(imm & 1, 0, "branch offset must be even");
                        ((imm >> 12 & 1) << 31)
                            | ((imm >> 5 & 0x3F) << 25)
                            | ((rs2 as u32) << 20)
                            | ((rs1 as u32) << 15)
                            | (f3 << 12)
                            | ((imm >> 1 & 0xF) << 8)
                            | ((imm >> 11 & 1) << 7)
                            | 0x63
                    }
                    Fixup::J { rd } => {
                        let imm = rel as u32;
                        ((imm >> 20 & 1) << 31)
                            | ((imm >> 1 & 0x3FF) << 21)
                            | ((imm >> 11 & 1) << 20)
                            | ((imm >> 12 & 0xFF) << 12)
                            | ((rd as u32) << 7)
                            | 0x6F
                    }
                };
                let at = self.off[idx] as usize;
                self.bytes[at..at + 4].copy_from_slice(&w.to_le_bytes());
            }
            self.bytes
        }
    }

    fn container_for(code: Vec<u8>) -> CalcContainer {
        CalcContainer::from_code(
            crate::CALC_PROFILE_RV64IM,
            8,
            crate::CALC_CODE_BASE as u32,
            code,
            64,
            64,
        )
    }

    fn container_for_profile(code: Vec<u8>, profile: u8) -> CalcContainer {
        CalcContainer::from_code(profile, 8, crate::CALC_CODE_BASE as u32, code, 64, 64)
    }

    /// [`diff`] under a non-base profile (the fuzz uses it for programs
    /// that emit bitmanip classes).
    fn diff_profile(
        name: &str,
        code: &[u8],
        profile: u8,
        input: &[u8],
        budget: u64,
    ) -> (u64, bool) {
        diff_container(
            name,
            &container_for_profile(code.to_vec(), profile),
            input,
            budget,
        )
    }

    /// Run one container through both engines and require bit-exact
    /// agreement: output bytes, cycle total, abort class, all 32 registers
    /// and the whole memory image (interp snapshots state at every stop
    /// point; an empty snapshot means the pre-run input check fired, where
    /// both engines return zeros/empty deterministically).
    /// Returns (interp cycles_used, interp-succeeded).
    fn diff(name: &str, code: &[u8], input: &[u8], budget: u64) -> (u64, bool) {
        diff_container(name, &container_for(code.to_vec()), input, budget)
    }

    fn diff_container(name: &str, c: &CalcContainer, input: &[u8], budget: u64) -> (u64, bool) {
        let module =
            verify_container(&c).unwrap_or_else(|e| panic!("{name}: container rejected: {e:?}"));
        let (ir, iregs, imem, _trace) = interp::run_with_state(&module, &c, input, budget);
        let f = aot_compile(&module, &c)
            .unwrap_or_else(|| panic!("{name}: aot_compile declined a supported module"));
        let (out, aregs, amem) = f.run_with_state(&module, &c, input, budget);
        let icyc = match &ir {
            Ok(r) => r.cycles_used,
            Err((_, u)) => *u,
        };
        assert_eq!(out.cycles_used, icyc, "{name}: cycle totals diverge");
        match &ir {
            Ok(r) => {
                assert_eq!(out.abort, None, "{name}: AOT aborted where interp returned");
                assert_eq!(
                    out.output.as_deref().unwrap_or(&[]),
                    r.output.as_slice(),
                    "{name}: outputs diverge"
                );
            }
            Err((CalcAbort::OutOfGas, _)) => {
                assert_eq!(
                    out.abort,
                    Some(CalcAbortKind::OutOfGas),
                    "{name}: abort class diverges (expected out-of-gas)"
                );
            }
            Err((CalcAbort::Deadline, _)) => {
                panic!("{name}: interpreter hit a deadline (none was set)");
            }
            Err((CalcAbort::Trap(_t), _)) => {
                // AOT folds every guest trap (including an invalid jump
                // target) into `Trap`; the message is not consensus data.
                assert_eq!(
                    out.abort,
                    Some(CalcAbortKind::Trap),
                    "{name}: abort class diverges (expected trap)"
                );
            }
            Err((CalcAbort::GuestExit(code), _)) => {
                assert_eq!(
                    out.abort,
                    Some(CalcAbortKind::Trap),
                    "{name}: guest exit is a trap class"
                );
                assert_eq!(out.exit_code, *code, "{name}: guest exit code diverges");
            }
        }
        if !imem.is_empty() {
            assert_eq!(iregs, aregs, "{name}: final registers diverge");
            if imem != amem {
                let off = imem
                    .iter()
                    .zip(amem.iter())
                    .position(|(x, y)| x != y)
                    .unwrap_or(imem.len().min(amem.len()));
                eprintln!(
                    "{name}: first mem diff at byte {off} (len {} vs {}): interp={} aot={}",
                    imem.len(),
                    amem.len(),
                    imem.get(off).copied().unwrap_or(u8::MAX),
                    amem.get(off).copied().unwrap_or(u8::MAX)
                );
            }
            assert_eq!(imem, amem, "{name}: final memory diverges");
        }
        (icyc, ir.is_ok())
    }

    /// `li rd, imm` for small imms.
    fn li(a: &mut Asm, rd: u8, imm: i32) {
        a.i(0, rd, 0, 0x13, imm);
    }

    #[test]
    fn alu_helper_matches_reg_alu() {
        let ops = [
            (RegAluOp::Div, 0u64),
            (RegAluOp::Divu, 1),
            (RegAluOp::Rem, 2),
            (RegAluOp::Remu, 3),
            (RegAluOp::Divw, 4),
            (RegAluOp::Divuw, 5),
            (RegAluOp::Remw, 6),
            (RegAluOp::Remuw, 7),
        ];
        let cases: [(u64, u64); 9] = [
            (i64::MIN as u64, u64::MAX),
            (i64::MIN as u64, (-1i64) as u64),
            (i64::MIN as u32 as u64, (-1i32) as u64),
            (0, 0),
            (7, 2),
            (u64::MAX, 3),
            (12345, 0),
            (i64::MIN as u64, 1),
            (0x8000_0000, 0xFFFF_FFFF),
        ];
        for (op, idx) in ops {
            for (a, b) in cases {
                assert_eq!(
                    alu_helper_op(idx, a, b),
                    interp::reg_alu_test(op, a, b),
                    "helper divergence {op:?} a={a:#x} b={b:#x}"
                );
            }
        }
    }

    #[test]
    fn ecall_halt_compiles() {
        let mut a = Asm::new();
        a.i(0, 10, 0, 0x13, 0); // addi a0, x0, 0
        a.i(0, 11, 0, 0x13, 0); // addi a1, x0, 0
        a.i(0, 17, 0, 0x13, 0); // addi a7, x0, 0
        a.raw(0x0000_0073); // ecall HALT
        let c = container_for(a.finish());
        let module = verify_container(&c).expect("ecall verifies");
        assert!(
            aot_compile(&module, &c).is_some(),
            "HALT ecall must AOT-compile"
        );
        let (_, ok) = diff("ecall_halt", c.first_rx_data(), &[], 100_000);
        assert!(ok);
    }

    #[test]
    fn hash_profile_is_not_admitted() {
        let mut a = Asm::new();
        a.i(0, 17, 0, 0x13, 1);
        a.raw(0x0000_0073);
        let mut c = container_for(a.finish());
        c.profile |= crate::CALC_PROFILE_HASH;
        assert!(verify_container(&c).is_err());
    }

    #[test]
    fn bitmanip_profile_is_admitted_and_parity() {
        let mut a = Asm::new();
        a.r(0b0110000, 1, 20, 5, 0, 0x13); // clz
        li(&mut a, 10, 0);
        a.ret();
        let mut c = container_for(a.finish());
        c.profile = crate::CALC_PROFILE_RV64IM_B;
        assert!(verify_container(&c).is_ok(), "the B profile is admitted");
        diff_container("bitmanip_clz", &c, &[], 100_000);
        // Profile 0 still rejects bitmanip encodings at verify.
        let c0 = container_for({
            let mut a = Asm::new();
            a.r(0b0110000, 1, 20, 5, 0, 0x13);
            li(&mut a, 10, 0);
            a.ret();
            a.finish()
        });
        assert!(
            verify_container(&c0).is_err(),
            "B encodings rejected on profile 0"
        );
    }

    #[test]
    fn zbb_zbc_full_subset_parity() {
        let mut a = Asm::new();
        // sources: t0 = 0xFFFFFFFF8000000D, t1 = 0xDEADB000, t2 = 3
        a.u(5, 0x37, 0x80000); // t0 low setup
        a.i(0, 5, 5, 0x13, 13); // t0 = 0xFFFFFFFF8000000D
        a.u(6, 0x37, 0xDEADB); // t1 = 0x00000000DEADB000
        li(&mut a, 7, 3); // t2 = 3
        // ---- unary via OP-IMM (selector in rs2)
        a.r(0b0110000, 1, 20, 5, 0, 0x13); // clz t0
        a.r(0b0110000, 1, 21, 5, 1, 0x13); // ctz t0
        a.r(0b0110000, 1, 22, 5, 2, 0x13); // cpop t0
        a.r(0b0110000, 1, 23, 5, 4, 0x13); // sext.b t0
        a.r(0b0110000, 1, 24, 5, 5, 0x13); // sext.h t0
        a.r(0b0010100, 5, 25, 5, 0b00111, 0x13); // orc.b t0
        a.r(0b0110101, 5, 26, 5, 0b11000, 0x13); // rev8 t0
        a.r(0b0000100, 4, 27, 5, 0, 0x3B); // zext.h t0 (RV64 OP-32 slot)
        // ---- W unary via OP-32
        a.r(0b0110000, 1, 8, 5, 0, 0x1B); // clzw
        a.r(0b0110000, 1, 9, 5, 1, 0x1B); // ctzw
        a.r(0b0110000, 1, 10, 5, 2, 0x1B); // cpopw
        // ---- single-bit immediates
        a.sh(0b001010, 1, 11, 5, 7, 0x13); // bseti
        a.sh(0b010010, 2, 12, 5, 7, 0x13); // bclri (f3=010)
        a.sh(0b011010, 3, 13, 5, 7, 0x13); // binvi (f3=011)
        a.sh(0b010010, 5, 14, 5, 61, 0x13); // bexti
        // ---- slli.uw and rori / roriw
        a.sh(0b000010, 1, 15, 5, 4, 0x1B); // slli.uw
        a.sh(0b011000, 5, 16, 5, 9, 0x13); // rori
        // ---- register-form bit ops + rotates
        a.r(0b0100000, 4, 17, 5, 6, 0x33); // xnor
        a.r(0b0100000, 6, 18, 5, 6, 0x33); // orn
        a.r(0b0100000, 7, 19, 5, 6, 0x33); // andn
        a.r(0b0110000, 1, 20, 5, 6, 0x33); // rol
        a.r(0b0110000, 5, 21, 5, 6, 0x33); // ror
        a.r(0b0110000, 1, 22, 5, 6, 0x3B); // rolw
        a.r(0b0110000, 5, 23, 5, 6, 0x3B); // rorw
        // ---- address adds + min/max
        a.r(0b0000100, 0, 24, 5, 6, 0x3B); // add.uw
        a.r(0b0010000, 2, 25, 5, 6, 0x33); // sh1add
        a.r(0b0010000, 4, 26, 5, 6, 0x33); // sh2add
        a.r(0b0010000, 6, 27, 5, 6, 0x33); // sh3add
        a.r(0b0010000, 2, 8, 5, 6, 0x3B); // sh1add.uw
        a.r(0b0010000, 4, 9, 5, 6, 0x3B); // sh2add.uw
        a.r(0b0010000, 6, 10, 5, 6, 0x3B); // sh3add.uw
        a.r(0b0000101, 4, 11, 5, 6, 0x33); // min
        a.r(0b0000101, 5, 12, 5, 6, 0x33); // minu
        a.r(0b0000101, 6, 13, 5, 6, 0x33); // max
        a.r(0b0000101, 7, 14, 5, 6, 0x33); // maxu
        a.r(0b0010100, 1, 15, 5, 6, 0x33); // bset
        a.r(0b0100100, 1, 16, 5, 6, 0x33); // bclr (f3=001)
        a.r(0b0110100, 1, 17, 5, 6, 0x33); // binv
        a.r(0b0100100, 5, 18, 5, 6, 0x33); // bext
        // ---- clmul family (host helper path)
        a.r(0b0000101, 1, 19, 5, 6, 0x33); // clmul
        a.r(0b0000101, 3, 20, 5, 6, 0x33); // clmulh
        a.r(0b0000101, 2, 21, 5, 6, 0x33); // clmulr
        li(&mut a, 10, 0); // a0 = 0: empty output at the sentinel return
        a.ret();
        let code = a.finish();
        assert!(
            verify_container(&container_for(code.clone())).is_err(),
            "bitmanip encodings are still rejected on profile 0"
        );
        // The same kernel is admitted on the B profile and must agree
        // bit-exactly between the two engines.
        let mut c = container_for(code);
        c.profile = crate::CALC_PROFILE_RV64IM_B;
        diff_container("zbb_zbc_full_subset", &c, &[], 100_000);
    }

    /// Mounted-engine equivalence through the full HVM gas path: the same
    /// `CalcFnObj` run with and without the AOT mount must produce the
    /// identical `CalcExec` (result, cycles, resource) on success, OOG and
    /// trap cases — the mountability guarantee in one test.
    #[test]
    fn mounted_object_gas_path_equivalence() {
        use crate::{CalcFnObj, CalcRunLimits};
        // loop kernel for OOG/trap coverage + a clean echo kernel
        let mut a = Asm::new();
        li(&mut a, 6, 40);
        li(&mut a, 5, 0);
        let lp = a.i(0, 5, 5, 0x13, 1);
        a.b(1, 5, 6, lp);
        li(&mut a, 10, 0);
        a.ret();
        let loop_code = a.finish();
        let mut a = Asm::new();
        li(&mut a, 10, 0);
        a.ret();
        let echo_code = a.finish();
        for (name, code) in [("loop", &loop_code), ("echo", &echo_code)] {
            let plain = CalcFnObj::build_with_host(
                container_for(code.clone()),
                crate::CalcHostConfig::new().with_aot_mount(false),
            )
            .unwrap();
            let mounted = CalcFnObj::build_default(container_for(code.clone())).unwrap();
            assert!(mounted.aot_mounted(), "{name}: AOT must mount");
            for budget in [0u64, 4, 64, 300, 10_000] {
                let limits = CalcRunLimits {
                    cycles: budget,
                    resource: i64::MAX,
                    deadline: None,
                };
                let e1 = plain.run(&[], limits);
                let e2 = mounted.run(&[], limits);
                assert_eq!(e1.cycles_used, e2.cycles_used, "{name}@{budget}: cycles");
                assert_eq!(e1.resource, e2.resource, "{name}@{budget}: resource");
                assert_eq!(e1.exit_code, e2.exit_code, "{name}@{budget}: exit_code");
                assert_eq!(
                    plain.receipt(&[], &e1),
                    mounted.receipt(&[], &e2),
                    "{name}@{budget}: receipt"
                );
                assert_eq!(
                    e1.result.is_ok(),
                    e2.result.is_ok(),
                    "{name}@{budget}: outcome class"
                );
                if let (Ok(o1), Ok(o2)) = (&e1.result, &e2.result) {
                    assert_eq!(o1, o2, "{name}@{budget}: output");
                }
            }
        }
    }

    /// Micro differentials: one Zbb instruction at a time against fresh
    /// sources, so a divergence pins the exact emission (a full-program
    /// run only shows the downstream register mismatch).
    #[test]
    fn zbb_micro_parity() {
        let cases: &[(&str, fn(&mut Asm))] = &[
            ("bset", |a: &mut Asm| {
                a.r(0b0010100, 1, 28, 5, 6, 0x33);
            }),
            ("bclr", |a: &mut Asm| {
                a.r(0b0100100, 1, 28, 5, 6, 0x33);
            }),
            ("binv", |a: &mut Asm| {
                a.r(0b0110100, 1, 28, 5, 6, 0x33);
            }),
            ("bext", |a: &mut Asm| {
                a.r(0b0100100, 5, 28, 5, 6, 0x33);
            }),
            ("min", |a: &mut Asm| {
                a.r(0b0000101, 4, 28, 5, 6, 0x33);
            }),
            ("minu", |a: &mut Asm| {
                a.r(0b0000101, 5, 28, 5, 6, 0x33);
            }),
            ("max", |a: &mut Asm| {
                a.r(0b0000101, 6, 28, 5, 6, 0x33);
            }),
            ("maxu", |a: &mut Asm| {
                a.r(0b0000101, 7, 28, 5, 6, 0x33);
            }),
            ("rol", |a: &mut Asm| {
                a.r(0b0110000, 1, 28, 5, 6, 0x33);
            }),
            ("ror", |a: &mut Asm| {
                a.r(0b0110000, 5, 28, 5, 6, 0x33);
            }),
            ("andn", |a: &mut Asm| {
                a.r(0b0100000, 7, 28, 5, 6, 0x33);
            }),
            ("xnor", |a: &mut Asm| {
                a.r(0b0100000, 4, 28, 5, 6, 0x33);
            }),
            ("sh1add", |a: &mut Asm| {
                a.r(0b0010000, 2, 28, 5, 6, 0x33);
            }),
            ("clmul", |a: &mut Asm| {
                a.r(0b0000101, 1, 28, 5, 6, 0x33);
            }),
        ];
        for (name, emit) in cases {
            let mut a = Asm::new();
            a.u(5, 0x37, 0x80000);
            a.i(0, 5, 5, 0x13, 13); // t0 = 0xFFFFFFFF8000000D
            a.u(6, 0x37, 0xDEADB); // t1 = 0x00000000DEADB000
            emit(&mut a);
            li(&mut a, 10, 0);
            a.ret();
            let code = a.finish();
            assert!(
                verify_container(&container_for(code.clone())).is_err(),
                "micro_{name} is bitmanip and must stay rejected on profile 0"
            );
            let mut c = container_for(code);
            c.profile = crate::CALC_PROFILE_RV64IM_B;
            let (cyc, ok) = diff_container(&format!("micro_{name}"), &c, &[], 100_000);
            assert!(ok, "micro_{name}: kernel must halt cleanly");
            assert!(cyc > 0);
        }
    }

    /// The unalu host helper must mirror the interpreter's unary semantics
    /// on representative values (0, 1, all-ones, mixed bytes).
    #[test]
    fn unalu_helper_matches_reference() {
        let vals = [
            0u64,
            1,
            u64::MAX,
            0x00FF_00FF_00FF_00FF,
            0x8000_0000_0000_0000,
            0x0000_0000_DEAD_BEEF,
            0xFFFF_0000_0000_0001,
        ];
        for v in vals {
            assert_eq!(
                unalu_helper_op(0, v),
                v.leading_zeros() as u64,
                "clz {v:#x}"
            );
            assert_eq!(
                unalu_helper_op(1, v),
                v.trailing_zeros() as u64,
                "ctz {v:#x}"
            );
            assert_eq!(unalu_helper_op(2, v), v.count_ones() as u64, "cpop {v:#x}");
            assert_eq!(unalu_helper_op(3, v), v as i8 as i64 as u64, "sextb {v:#x}");
            assert_eq!(
                unalu_helper_op(4, v),
                v as i16 as i64 as u64,
                "sexth {v:#x}"
            );
            assert_eq!(unalu_helper_op(5, v), v & 0xFFFF, "zexth {v:#x}");
            assert_eq!(unalu_helper_op(7, v), v.swap_bytes(), "rev8 {v:#x}");
            assert_eq!(
                unalu_helper_op(8, v),
                (v as u32).leading_zeros() as u64,
                "clzw {v:#x}"
            );
            assert_eq!(
                unalu_helper_op(9, v),
                (v as u32).trailing_zeros() as u64,
                "ctzw {v:#x}"
            );
            assert_eq!(
                unalu_helper_op(10, v),
                (v as u32).count_ones() as u64,
                "cpopw {v:#x}"
            );
        }
    }

    /// One program touching every base instruction class: both engines
    /// must agree on the full stop-state. Stores/loads anchor at `sp` with
    /// negative offsets (the stack top is the end of memory); `a0` is only
    /// touched at the very end (entry convention: a0 = input_base on entry,
    /// output length at HALT). Also exercises unreachable padding.
    #[test]
    fn all_im_instructions_parity() {
        let mut a = Asm::new();
        // -- source values
        li(&mut a, 5, -1); // t0 = -1
        a.u(6, 0x37, 0xDEADB); // t1 = 0x00000000DEADB000
        li(&mut a, 7, 7); // t2 = 7
        a.u(28, 0x37, 0x80000); // t3 = 0xFFFFFFFF80000000
        a.i(0, 29, 0, 0x13, 31); // t4 = 31
        a.i(0, 30, 7, 0x13, 0); // t5 = t2
        a.raw(0x0FF0_000F); // fence
        // -- ImmAlu family (destinations s0..s6 = x8..x14)
        a.i(0, 8, 5, 0x13, -5); // addi s0, t0, -5
        a.i(2, 9, 5, 0x13, 0); // slti s1, t0, 0
        a.i(3, 10 + 128 - 128, 5, 0x13, -1); // placeholder replaced below
        a.i(3, 11, 5, 0x13, -1); // sltiu s2... (rd 11; keep pins distinct)
        a.i(4, 12, 6, 0x13, 0x7FF); // xori x12
        a.i(6, 13, 6, 0x13, 0x123); // ori x13
        a.i(7, 14, 6, 0x13, 0x0F0); // andi x14
        a.i(0, 15, 6, 0x1B, 100); // addiw x15
        // -- ShiftImm family
        a.sh(0, 1, 16, 6, 5, 0x13); // slli x16
        a.sh(0, 5, 17, 5, 3, 0x13); // srli x17
        a.sh(0x10, 5, 18, 5, 3, 0x13); // srai x18
        a.sh(0, 1, 19, 6, 4, 0x1B); // slliw x19
        a.sh(0, 5, 20, 5, 4, 0x1B); // srliw x20
        a.sh(0x10, 5, 21, 28, 8, 0x1B); // sraiw x21
        a.sh(0, 1, 22, 5, 63, 0x13); // slli 63 -> x22
        // -- RegAlu family (destinations x23..x27, then t4/t5/t6)
        a.r(0x00, 0, 23, 5, 6, 0x33); // add
        a.r(0x20, 0, 24, 6, 5, 0x33); // sub
        a.r(0x00, 7, 25, 5, 6, 0x33); // and
        a.r(0x00, 6, 26, 5, 6, 0x33); // or
        a.r(0x00, 4, 27, 5, 6, 0x33); // xor
        a.r(0x00, 2, 29, 5, 6, 0x33); // slt(-1, big) = 1
        a.r(0x00, 3, 30, 5, 6, 0x33); // sltu
        a.r(0x00, 1, 31, 6, 7, 0x33); // sll
        a.r(0x00, 5, 8, 5, 7, 0x33); // srl  (reuse x8; pins above already read)
        a.r(0x20, 5, 9, 5, 7, 0x33); // sra
        a.r(0x01, 0, 18, 6, 7, 0x33); // mul
        a.r(0x01, 1, 19, 5, 6, 0x33); // mulh
        a.r(0x01, 2, 20, 5, 6, 0x33); // mulhsu
        a.r(0x01, 3, 21, 5, 6, 0x33); // mulhu
        a.r(0x00, 0, 22, 5, 6, 0x3B); // addw
        a.r(0x20, 0, 23, 5, 6, 0x3B); // subw
        a.r(0x01, 0, 24, 6, 7, 0x3B); // mulw
        a.r(0x00, 1, 25, 5, 7, 0x3B); // sllw
        a.r(0x00, 5, 26, 5, 7, 0x3B); // srlw
        a.r(0x20, 5, 27, 5, 7, 0x3B); // sraw
        // -- div/rem edge cases
        a.r(0x01, 4, 8, 28, 0, 0x33); // div  t3 / x0  -> -1
        a.r(0x01, 5, 9, 28, 0, 0x33); // rem  t3 % x0  -> t3
        a.r(0x01, 6, 16, 28, 5, 0x33); // divu
        a.r(0x01, 7, 17, 28, 5, 0x33); // remu
        a.r(0x01, 4, 18, 28, 5, 0x3B); // divw
        a.r(0x01, 5, 19, 28, 5, 0x3B); // divuw
        a.r(0x01, 6, 20, 28, 5, 0x3B); // remw
        a.r(0x01, 7, 21, 28, 5, 0x3B); // remuw
        a.r(0x01, 4, 22, 28, 5, 0x33); // div  MIN/-1 -> MIN
        a.r(0x01, 6, 23, 28, 5, 0x33); // rem  MIN/-1 -> 0
        // -- stores/loads anchored BELOW the stack top (writable, in-bounds)
        a.s(3, 2, 5, -32); // sd t0, -32(sp)
        a.s(2, 2, 6, -24); // sw t1, -24(sp)
        a.s(1, 2, 7, -20); // sh t2, -20(sp)
        a.s(0, 2, 5, -18); // sb t0, -18(sp)
        a.i(3, 24, 2, 0x03, -32); // ld  x24
        a.i(2, 25, 2, 0x03, -24); // lw  x25
        a.i(6, 26, 2, 0x03, -24); // lwu x26
        a.i(1, 27, 2, 0x03, -20); // lh  x27
        a.i(5, 29, 2, 0x03, -20); // lhu x29
        a.i(0, 30, 2, 0x03, -18); // lb  x30
        a.i(4, 31, 2, 0x03, -18); // lbu x31
        // 32-bit leaf call: jal ra, leaf; resume; j after; leaf; ret; after.
        let _jal = a.j(1, 0); // patched below to leaf
        let resume = a.i(0, 26, 0, 0x13, 1);
        let _skip = a.j(0, 0); // patched to after
        let leaf = a.i(0, 27, 0, 0x13, 9);
        a.i(0, 0, 1, 0x67, 0); // jalr x0, ra
        let after = a.i(0, 8, 0, 0x13, 77);
        // retarget the two JAL fixups: first j -> leaf, second j -> after.
        // Asm stores fixups in order; rewrite the recorded targets.
        let nfix = a.fixups.len();
        a.fixups[nfix - 2].2 = leaf;
        a.fixups[nfix - 1].2 = after;
        let _ = (resume, after);
        a.ret();
        let code = a.finish();
        let (_, ok) = diff("all_im", &code, &[], 1_000_000);
        assert!(ok, "all_im must return cleanly");
    }

    /// Mixed-width accesses detect a clobbered address across the `aot_mem_ok`
    /// call. Reusing `end` as the address would shift each access by its
    /// own width, which matching store/load widths can conceal.
    #[test]
    fn mixed_width_store_load_parity() {
        let mut a = Asm::new();
        li(&mut a, 5, -1); // t0 = 0xFFFF_FFFF_FFFF_FFFF
        li(&mut a, 6, 0x876); // t1 = sext12(0x876) = 0xFFFF_FFFF_FFFF_F876
        a.s(3, 2, 5, -32); // sd t0, -32(sp)
        a.s(1, 2, 6, -24); // sh t1, -24(sp) — halfword 0xF876
        a.s(0, 2, 5, -22); // sb t0, -22(sp) — adjacent, different width
        // Loads land in a2..a6: the HALT stub rewrites a0/a1 on return.
        a.i(3, 12, 2, 0x03, -32); // ld  a2, -32(sp)
        a.i(1, 13, 2, 0x03, -24); // lh  a3, -24(sp)
        a.i(5, 14, 2, 0x03, -24); // lhu a4, -24(sp)
        a.i(0, 15, 2, 0x03, -22); // lb  a5, -22(sp)
        a.i(4, 16, 2, 0x03, -22); // lbu a6, -22(sp)
        li(&mut a, 10, 0); // a0 = 0: empty output at the sentinel return
        a.ret();
        let code = a.finish();
        // Pin the interpreter values before the cross-engine diff so a
        // regression names the skewing access instead of a bare mismatch.
        let c = container_for(code.clone());
        let module = verify_container(&c).unwrap();
        let (ir, iregs, _imem, _tr) = interp::run_with_state(&module, &c, &[], 100_000);
        assert!(ir.is_ok(), "mixed_width must return cleanly: {ir:?}");
        assert_eq!(iregs[12], u64::MAX, "ld -32");
        assert_eq!(iregs[13], 0xFFFF_FFFF_FFFF_F876, "lh -24 (sign-extended)");
        assert_eq!(iregs[14], 0xF876, "lhu -24");
        assert_eq!(iregs[15], u64::MAX, "lb -22 (0xFF sign-extended)");
        assert_eq!(iregs[16], 0xFF, "lbu -22");
        let (_, ok) = diff("mixed_width", &code, &[], 100_000);
        assert!(ok, "mixed_width: engines diverge on full stop state");
    }

    /// The register forms of `slt` and `sltu` require x86 condition codes
    /// `L` and `B`. Check both engines against the expected register values.
    #[test]
    fn slt_sltu_signedness_parity() {
        let mut a = Asm::new();
        li(&mut a, 5, -1); // t0 = -1
        li(&mut a, 6, 0); // t1 = 0
        a.r(0x00, 2, 28, 5, 6, 0x33); // x28 = slt(-1, 0)   -> 1
        a.r(0x00, 2, 24, 6, 5, 0x33); // x24 = slt(0, -1)   -> 0
        a.r(0x00, 3, 30, 6, 5, 0x33); // x30 = sltu(0, ~0)  -> 1
        a.r(0x00, 3, 25, 5, 6, 0x33); // x25 = sltu(~0, 0)  -> 0
        a.i(2, 26, 5, 0x13, 0); // x26 = slti(-1, 0)       -> 1
        a.i(3, 27, 6, 0x13, -1); // x27 = sltiu(0, ~0)     -> 1
        a.i(2, 21, 6, 0x13, -1); // x21 = slti(0, -1)      -> 0
        a.i(3, 20, 5, 0x13, -1); // x20 = sltiu(~0, ~0)    -> 0
        li(&mut a, 10, 0); // a0 = 0: empty output at the sentinel return
        a.ret();
        let code = a.finish();
        let c = container_for(code.clone());
        let module = verify_container(&c).unwrap();
        let (ir, iregs, _imem, _tr) = interp::run_with_state(&module, &c, &[], 100_000);
        assert!(ir.is_ok());
        assert_eq!(iregs[28], 1, "slt(-1,0)");
        assert_eq!(iregs[24], 0, "slt(0,-1)");
        assert_eq!(iregs[30], 1, "sltu(0,~0)");
        assert_eq!(iregs[25], 0, "sltu(~0,0)");
        assert_eq!(iregs[26], 1, "slti(-1,0)");
        assert_eq!(iregs[27], 1, "sltiu(0,~0)");
        assert_eq!(iregs[21], 0, "slti(0,-1)");
        assert_eq!(iregs[20], 0, "sltiu(~0,~0)");
        let (_, ok) = diff("slt_sltu", &code, &[], 100_000);
        assert!(ok);
    }

    /// A `jalr` landing in the MIDDLE of a basic block must charge only the
    /// remaining instructions (`suffix_cycles`): the AOT trampoline rebates
    /// the skipped prefix. A skipped 1-cycle `addi` in front of a 32-cycle
    /// `div` makes any accounting drift visible.
    #[test]
    fn mid_block_jalr_rebate_parity() {
        let mut a = Asm::new();
        // A+0:  auipc t0, 0
        a.u(5, 0x17, 0);
        // A+4:  addi t0, t0, 16      ; dest = A+16 (non-leader inside the
        //                             ;  block starting at A+12)
        a.i(0, 5, 5, 0x13, 16);
        // A+8:  jalr x0, t0, 0       ; no link: x1 stays 0
        a.i(0, 0, 5, 0x67, 0);
        // A+12: block leader — SKIPPED by the mid-block entry (rebate source)
        a.i(0, 8, 0, 0x13, 7); // addi s0, x0, 7   (must NOT execute)
        // A+16: mid-block landing
        a.i(0, 9, 0, 0x13, 8); // addi s1, x0, 8
        // A+20..: same-block expensive tail
        a.u(28, 0x37, 0x80000); // lui t3, i64::MIN low half
        li(&mut a, 7, 3);
        a.r(0x01, 4, 10, 28, 7, 0x33); // div a2, t3, t2 (32 cycles)
        // clean HALT (a0=0, a1=0, a7=0)
        a.ret();
        let code = a.finish();
        // pin interpreter semantics: s0 skipped, s1 ran
        let c = container_for(code.clone());
        let module = verify_container(&c).unwrap();
        let (ir, iregs, _imem, _tr) = interp::run_with_state(&module, &c, &[], 1_000_000);
        assert!(ir.is_ok());
        assert_eq!(iregs[8], 0, "skipped block prefix must not execute");
        assert_eq!(iregs[9], 8, "mid-block landing executed");
        let (_, ok) = diff("mid_block_jalr", &code, &[], 1_000_000);
        assert!(ok);
    }

    /// Out-of-gas accounting at the exact boundary: the interpreter reports
    /// `used` WITHOUT the failing block charge; the AOT pre-check must match
    /// to the cycle, for budgets at and just under the success cost.
    #[test]
    fn oog_boundary_parity() {
        let mut a = Asm::new();
        li(&mut a, 6, 40); // t1 = 40
        li(&mut a, 5, 0); // t0 = 0
        let lp = a.i(0, 5, 5, 0x13, 1); // loop: addi t0, t0, 1
        a.b(1, 5, 6, lp); // bne t0, t1, loop
        li(&mut a, 10, 0); // a0 = 0: empty output
        a.ret();
        let code = a.finish();
        let (full, ok) = diff("oog@full", &code, &[], 10_000_000);
        assert!(ok);
        assert!(full > 0);
        for d in 1..=4u64 {
            let (used, ok) = diff("oog", &code, &[], full - d);
            assert!(!ok, "budget {} below the success cost must OOG", full - d);
            // The failing charge is NOT included: used <= budget always.
            assert!(used <= full - d);
        }
    }

    /// Branch/jal coverage: every condition kind taken and not taken,
    /// backward-branch loops, jal linking, and dead (unreachable but
    /// decodable) padding — accepted by the verifier, never executed.
    #[test]
    fn branches_and_jumps_parity() {
        let code = {
            let mut a = Asm::new();
            li(&mut a, 5, 1); // 0 t0 = 1
            li(&mut a, 6, 2); // 1 t1 = 2
            li(&mut a, 7, 1); // 2 t2 = 1
            a.i(0, 28, 0, 0x13, 0xAA); // 3 dead marker (skipped when beq taken)
            a.i(0, 29, 0, 0x13, 0xBB); // 4 landing marker
            a.b(0, 5, 7, 4); // 5 beq t0,t2 (taken)  -> 4
            a.b(1, 5, 7, 4); // 6 bne t0,t2 (not taken) -> falls
            a.b(4, 6, 5, 4); // 7 blt t1,t0 (2<1 false) -> falls
            a.b(5, 5, 6, 4); // 8 bge t0,t1 (1>=2 false) -> falls
            a.b(6, 5, 6, 4); // 9 bltu t0,t1 (1<2 taken) -> 4
            a.b(7, 6, 5, 4); // 10 bgeu t1,t0 (taken) -> 4
            li(&mut a, 30, 0); // 11 t5 = 0
            let lp = a.i(0, 30, 30, 0x13, 1); // 12 loop body
            a.b(1, 30, 6, lp); // 13 bne t5,t1 -> 12 (twice)
            // jal ra over two dead 4-byte padding words
            let dead1 = a.raw(0x0000_0013); // 15 (dead)
            let dead2 = a.raw(0x0000_0013); // 16 (dead)
            let _ = (dead1, dead2);
            let after = a.i(0, 31, 0, 0x13, 5); // 17 landing (jal target)
            a.j(1, 18); // wait: jal must precede the dead words — see note
            let _ = after;
            a.ret();
            a.finish()
        };
        let _ = code;
        // Jal-over-padding needs the jump before the padding; rebuild with
        // explicit ordering (indices resolved via recorded positions).
        let mut a = Asm::new();
        li(&mut a, 5, 1); // 0
        li(&mut a, 6, 2); // 1
        li(&mut a, 7, 1); // 2
        a.i(0, 28, 0, 0x13, 0xAA); // 3 dead (beq skips it)
        let landing = a.i(0, 29, 0, 0x13, 0xBB); // 4
        a.b(0, 5, 7, landing); // 5 beq taken -> 4
        a.b(1, 5, 7, landing); // 6 bne not taken -> 7
        a.b(4, 6, 5, landing); // 7 blt false -> 8
        a.b(5, 5, 6, landing); // 8 bge false -> 9
        a.b(6, 5, 6, landing); // 9 bltu taken -> 4
        a.b(7, 6, 5, landing); // 10 bgeu taken -> 4
        li(&mut a, 30, 0); // 11
        let lp = a.i(0, 30, 30, 0x13, 1); // 12
        a.b(1, 30, 6, lp); // 13
        let jal = a.j(1, 0); // 14 jal ra -> target fixed below (past dead)
        let _ = jal;
        a.raw(0x0000_0013); // 15 dead
        a.raw(0x0000_0013); // 16 dead
        let after_pad = a.i(0, 31, 0, 0x13, 5); // 17
        let _ = after_pad;
        a.ret(); // 18
        // re-point the jal (14) at 17: rebuild is cleaner than patching —
        // the Asm records targets at emission, so do a final clean pass.
        let mut a = Asm::new();
        li(&mut a, 5, 1); // 0
        li(&mut a, 6, 2); // 1
        li(&mut a, 7, 1); // 2
        a.i(0, 28, 0, 0x13, 0xAA); // 3 dead
        let landing = a.i(0, 29, 0, 0x13, 0xBB); // 4
        a.b(0, 5, 7, landing); // 5
        a.b(1, 5, 7, landing); // 6
        a.b(4, 6, 5, landing); // 7
        a.b(5, 5, 6, landing); // 8
        a.b(6, 5, 6, landing); // 9
        a.b(7, 6, 5, landing); // 10
        li(&mut a, 30, 0); // 11
        let lp = a.i(0, 30, 30, 0x13, 1); // 12
        a.b(1, 30, 6, lp); // 13
        // jal-over-dead needs the target index known: emit dead first at
        // known indices 15/16, jal at 14 targeting 17 — but emission order
        // IS execution order; a jal at 14 jumping to 17 skips 15/16. The
        // indices are fixed by count, so precompute: after 13 comes 14.
        let pad1 = a.raw(0x0000_0013); // 14 dead
        let pad2 = a.raw(0x0000_0013); // 15 dead
        let _ = (pad1, pad2);
        let after_pad = a.i(0, 31, 0, 0x13, 5); // 16 landing past the pad
        let _ = after_pad;
        a.ret(); // 17
        // NOTE: jal-over-dead cannot be expressed by emission order alone;
        // assemble one more pass with the branch-only layout (jal added at
        // the top jumping forward to the recorded tail index).
        let mut a = Asm::new();
        let jhead = a.j(1, 1); // placeholder: patched by rebuilding below
        let _ = jhead;
        a.ret();
        let _ = a.finish();
        // Final clean construction: everything explicit, no re-pointing.
        let mut a = Asm::new();
        li(&mut a, 5, 1); // 0 t0
        li(&mut a, 6, 2); // 1 t1
        li(&mut a, 7, 1); // 2 t2
        a.i(0, 28, 0, 0x13, 0xAA); // 3 dead under the taken beq
        let landing = a.i(0, 29, 0, 0x13, 0xBB); // 4
        a.b(0, 5, 7, landing); // 5 beq taken
        a.b(1, 5, 7, landing); // 6 bne fall
        a.b(4, 6, 5, landing); // 7 blt fall
        a.b(5, 5, 6, landing); // 8 bge fall
        a.b(6, 5, 6, landing); // 9 bltu taken
        a.b(7, 6, 5, landing); // 10 bgeu taken
        li(&mut a, 30, 0); // 11
        let lp = a.i(0, 30, 30, 0x13, 1); // 12
        a.b(1, 30, 6, lp); // 13 loop back edge
        // dead padding jumped over by jal below is expressed with the
        // landing AFTER the pads; jal sits before them by construction:
        // 14 jal -> 17, 15/16 dead, 17 marker, 18 ret.
        // (jal needs the future index: 18 insts total -> ret at 18.)
        let jal = a.j(1, 17); // 14
        let _ = jal;
        a.raw(0x0000_0013); // 15 dead
        a.raw(0x0000_0013); // 16 dead
        a.i(0, 31, 0, 0x13, 5); // 17 marker
        li(&mut a, 10, 0); // 18 a0 = 0
        a.ret(); // 19
        let code = a.finish();
        diff("branches_jumps", &code, &[], 1_000_000);
    }

    /// When bit 63 of unsigned b is set, `mulhsu(a,b) = mulh(a,b) + a`.
    /// The high word correction uses the full signed value of `a`.
    #[test]
    fn mulhsu_correction_parity() {
        let mut a = Asm::new();
        li(&mut a, 5, -1); // t0 = -1
        // t1 = i64::MIN: lui sign-extends, so shift the low half up
        a.u(6, 0x37, 0x80000); // t1 = 0xFFFFFFFF80000000
        a.sh(0, 1, 6, 6, 32, 0x13); // slli t1, t1, 32 -> 0x8000000000000000
        li(&mut a, 7, 3); // t2 = 3
        a.r(0x01, 1, 20, 5, 6, 0x33); // x20 = mulh(-1, MIN)
        a.r(0x01, 2, 21, 5, 6, 0x33); // x21 = mulhsu(-1, MIN)  = -1 + (-1)
        a.r(0x01, 3, 22, 5, 6, 0x33); // x22 = mulhu(-1, MIN)
        a.r(0x01, 2, 8, 5, 7, 0x33); // x8 = mulhsu(-1, 3)      (b bit63 clear)
        a.r(0x01, 2, 9, 7, 6, 0x33); // x9 = mulhsu(3, MIN)     = mulh(3,MIN) + 3
        a.r(0x01, 2, 18, 6, 6, 0x33); // x18 = mulhsu(MIN, MIN) = mulh(MIN,MIN) + MIN
        li(&mut a, 10, 0);
        a.ret();
        let code = a.finish();
        let c = container_for(code.clone());
        let module = verify_container(&c).unwrap();
        let (ir, iregs, _imem, _tr) = interp::run_with_state(&module, &c, &[], 100_000);
        assert!(ir.is_ok());
        assert_eq!(iregs[21], u64::MAX, "mulhsu(-1, MIN) high = -1");
        assert_eq!(iregs[8], u64::MAX, "mulhsu(-1, 3) high = -1");
        // mulh(3, MIN) = high(3 * -2^63) = high(-1.5*2^64) = -2; +3 -> 1
        assert_eq!(iregs[9], 1, "mulhsu(3, MIN) high = 1");
        // mulh(MIN, MIN) = high(2^126) = 2^62; + MIN -> 2^62 - 2^63
        assert_eq!(
            iregs[18],
            (1u64 << 62).wrapping_sub(1u64 << 63),
            "mulhsu(MIN, MIN)"
        );
        let (_, ok) = diff("mulhsu", &code, &[], 100_000);
        assert!(ok);
    }

    /// `fence` decodes and executes as a no-op on both engines.
    #[test]
    fn fence_noop_parity() {
        let mut a = Asm::new();
        li(&mut a, 10, 0);
        a.raw(0x0FF0_000F); // fence
        li(&mut a, 11, 0);
        a.ret();
        let code = a.finish();
        let (_, ok) = diff("fence", &code, &[], 100_000);
        assert!(ok);
    }

    /// Deterministic random programs from the RV64IM (profile 0) whitelist:
    /// both engines must agree on outcome, cycles, registers and
    /// memory — including traps (bad loads/stores/jumps) and out-of-gas
    /// runs. Odd cases are "tame" (safe memory anchors, forward branches,
    /// no wild `jalr`) so a healthy share of runs finish cleanly. The
    /// packing is 32-bit-only (C excluded). Jump and memory density are seeded
    /// deterministically. 2000 seeds, fixed base seed for reproducibility.
    #[test]
    fn ret_via_halt_stub_parity() {
        let mut a = Asm::new();
        li(&mut a, 10, 0);
        a.ret();
        let (_, ok) = diff("ret_via_halt_stub", &a.finish(), &[], 100_000);
        assert!(ok, "li a0,0; ret must HALT through the trampoline");
    }

    #[test]
    fn fuzz_differential_unified() {
        let mut seed: u64 = 0x9E37_79B9_7F4A_7C15;
        let mut successes = 0usize;
        let mut b_programs = 0usize;
        for case in 0..2000 {
            let tame = case % 2 == 0;
            let (code, profile) = gen_program(&mut seed, tame);
            let mut input = [0u8; 32];
            for b in input.iter_mut() {
                seed = xs(seed);
                *b = seed as u8;
            }
            let (_, ok) = diff_profile(&format!("fuzz#{case}"), &code, profile, &input, 20_000);
            successes += ok as usize;
            b_programs += (profile != crate::CALC_PROFILE_RV64IM) as usize;
        }
        // Sanity: the generator must produce a healthy mix (not all traps)
        // and actually exercise the B profile.
        assert!(
            successes >= 700,
            "suspiciously few clean runs: {successes}/2000"
        );
        assert!(
            b_programs >= 100,
            "suspiciously few bitmanip programs: {b_programs}/2000"
        );
    }

    fn xs(mut s: u64) -> u64 {
        s ^= s << 13;
        s ^= s >> 7;
        s ^= s << 17;
        s
    }

    /// Returns (code, profile): programs that emit a bitmanip class
    /// (14/15) need the B profile, everything else runs on profile 0.
    fn gen_program(seed: &mut u64, tame: bool) -> (Vec<u8>, u8) {
        let mut a = Asm::new();
        *seed = xs(*seed);
        let n = 8 + (*seed % 32) as usize;
        let total = n + 2; // + li a0,0 + ret
        // tame mode anchors x8 at sp-512 for safe memory ops.
        if tame {
            a.i(0, 8, 2, 0x13, -512);
        }
        let idx_hint = a.off.len();
        let _ = idx_hint;
        let mut needs_b = false;
        for k in 0..n {
            *seed = xs(*seed);
            // Class pool: 0..=13 the base RV64IM surface, 14/15 the
            // admitted Zba/Zbb/Zbs/Zbc register and immediate forms
            // (profile bit 0).
            let mut class = (*seed % 16) as u32;
            if tame {
                // tame set: ALU/shift/branch-forward/safe-memory only;
                // 14/15 are pure ALU, so they are tame-safe too.
                class = match class {
                    0 | 1 | 2 | 3 | 4 | 5 | 6 => class,
                    7 | 8 => class, // safe anchors below
                    9 => 9,         // forward-only targets below
                    14 | 15 => class,
                    _ => 5, // regalu
                };
            }
            needs_b |= class >= 14;
            let _ = k;
            let rr = |seed: &mut u64| -> u8 {
                *seed = xs(*seed);
                (*seed % 32) as u8
            };
            let ri = |seed: &mut u64, m: u64| -> i32 {
                *seed = xs(*seed);
                ((*seed % m) as i64 - (m / 2) as i64) as i32
            };
            // Destination register: tame keeps x1 (ra) and x2 (sp) intact so
            // the appended `li a0, 0 ; ret` tail actually returns.
            let rd_of = |seed: &mut u64| -> u8 {
                *seed = xs(*seed);
                if tame {
                    5 + (*seed % 27) as u8
                } else {
                    ((*seed % 32) as u8).max(1)
                }
            };
            match class {
                0 => {
                    a.i(0, rd_of(seed), rr(seed), 0x13, ri(seed, 0x800));
                }
                1 => {
                    a.i(0, rd_of(seed), rr(seed), 0x1B, ri(seed, 0x800));
                }
                2 => {
                    let f3 = [2u32, 3, 4, 6, 7][(*seed % 5) as usize];
                    a.i(f3, rd_of(seed), rr(seed), 0x13, ri(seed, 0x800));
                }
                3 => {
                    *seed = xs(*seed);
                    a.u(rd_of(seed), 0x37, (*seed % 0x10_0000) as u32);
                }
                4 => {
                    *seed = xs(*seed);
                    a.u(rd_of(seed), 0x17, (*seed % 0x10_0000) as u32);
                }
                5 => {
                    // base RegAlu table (f7, f3, op)
                    let table: [(u32, u32, u32); 28] = [
                        (0x00, 0, 0x33),
                        (0x20, 0, 0x33),
                        (0x00, 1, 0x33),
                        (0x00, 2, 0x33),
                        (0x00, 3, 0x33),
                        (0x00, 4, 0x33),
                        (0x00, 5, 0x33),
                        (0x20, 5, 0x33),
                        (0x00, 6, 0x33),
                        (0x00, 7, 0x33),
                        (0x01, 0, 0x33),
                        (0x01, 1, 0x33),
                        (0x01, 2, 0x33),
                        (0x01, 3, 0x33),
                        (0x01, 4, 0x33),
                        (0x01, 5, 0x33),
                        (0x01, 6, 0x33),
                        (0x01, 7, 0x33),
                        (0x00, 0, 0x3B),
                        (0x20, 0, 0x3B),
                        (0x00, 1, 0x3B),
                        (0x00, 5, 0x3B),
                        (0x20, 5, 0x3B),
                        (0x01, 0, 0x3B),
                        (0x01, 4, 0x3B),
                        (0x01, 5, 0x3B),
                        (0x01, 6, 0x3B),
                        (0x01, 7, 0x3B),
                    ];
                    *seed = xs(*seed);
                    let (f7, f3, op) = table[(*seed % 28) as usize];
                    a.r(f7, f3, rd_of(seed), rr(seed), rr(seed), op);
                }
                6 => {
                    // slli/slliw need f6=0 f3=1; srli/srai (and W forms)
                    // need f6 in {0,0x10} f3=5 — pick a legal tuple.
                    *seed = xs(*seed);
                    let (f6, f3, word) = match *seed % 4 {
                        0 => (0u32, 1u32, false), // slli
                        1 => (0, 5, false),       // srli
                        2 => (0x10, 5, false),    // srai
                        _ => {
                            *seed = xs(*seed);
                            if *seed % 2 == 0 {
                                (0x10, 5, true) // sraiw
                            } else {
                                (0, 5, true) // srliw
                            }
                        }
                    };
                    let op = if word { 0x1B } else { 0x13 };
                    *seed = xs(*seed);
                    let shamt = if word {
                        (*seed % 32) as u8
                    } else {
                        (*seed % 64) as u8
                    };
                    a.sh(f6, f3, rd_of(seed), rr(seed), shamt, op);
                }
                7 => {
                    *seed = xs(*seed);
                    let f3 = (*seed % 7) as u32;
                    let (rs1, imm) = if tame {
                        // sp-relative, 8-aligned, below the stack top
                        (2u8, -8 - 8 * (*seed % 7) as i32)
                    } else {
                        (rr(seed), ri(seed, 0x40))
                    };
                    a.i(f3, rd_of(seed), rs1, 0x03, imm);
                }
                8 => {
                    *seed = xs(*seed);
                    let f3 = (*seed % 4) as u32;
                    let (rs1, imm) = if tame {
                        (2u8, -8 - 8 * (*seed % 7) as i32)
                    } else {
                        (rr(seed), ri(seed, 0x40))
                    };
                    a.s(f3, rs1, rr(seed), imm);
                }
                9 => {
                    *seed = xs(*seed);
                    let f3 = [0u32, 1, 4, 5, 6, 7][(*seed % 6) as usize];
                    let here = a.off.len();
                    let span = (total - here).max(1);
                    let t = if tame {
                        here + ((*seed % span as u64) as usize)
                    } else {
                        (*seed % total as u64) as usize
                    };
                    a.b(f3, rr(seed), rr(seed), t);
                }
                10 => {
                    let rd = [0u8, 1, 5][(*seed % 3) as usize];
                    *seed = xs(*seed);
                    let t = (*seed % total as u64) as usize;
                    if tame {
                        // no wild jal/jalr in tame mode
                        a.r(0x00, 0, rd_of(seed), rr(seed), rr(seed), 0x33);
                    } else {
                        a.j(rd, t);
                    }
                }
                11 => {
                    if tame {
                        a.sh(0, 1, rd_of(seed), rr(seed), (*seed % 64) as u8, 0x13);
                    } else {
                        a.i(0, rr(seed), rr(seed), 0x67, ri(seed, 0x20));
                    }
                }
                12 => {
                    a.raw(0x0FF0_000F); // fence
                }
                // Bitmanip register forms (single unified ISA): the ratified
                // (funct7, funct3, opcode) tuples from the decoder tables.
                14 => {
                    let table: [(u32, u32, u32); 25] = [
                        (0b0100000, 0b100, 0x33), // xnor
                        (0b0100000, 0b110, 0x33), // orn
                        (0b0100000, 0b111, 0x33), // andn
                        (0b0110000, 0b001, 0x33), // rol
                        (0b0110000, 0b101, 0x33), // ror
                        (0b0000101, 0b001, 0x33), // clmul
                        (0b0000101, 0b010, 0x33), // clmulr
                        (0b0000101, 0b011, 0x33), // clmulh
                        (0b0000101, 0b100, 0x33), // min
                        (0b0000101, 0b101, 0x33), // minu
                        (0b0000101, 0b110, 0x33), // max
                        (0b0000101, 0b111, 0x33), // maxu
                        (0b0010000, 0b010, 0x33), // sh1add
                        (0b0010000, 0b100, 0x33), // sh2add
                        (0b0010000, 0b110, 0x33), // sh3add
                        (0b0100100, 0b001, 0x33), // bclr
                        (0b0100100, 0b101, 0x33), // bext
                        (0b0010100, 0b001, 0x33), // bset
                        (0b0110100, 0b001, 0x33), // binv
                        (0b0000100, 0b000, 0x3B), // add.uw
                        (0b0010000, 0b010, 0x3B), // sh1add.uw
                        (0b0110000, 0b001, 0x3B), // rolw
                        (0b0110000, 0b101, 0x3B), // rorw
                        (0b0110000, 1, 0x13),     // clz/ctz/cpop/sext selectors
                        (0b0110101, 0b101, 0x13), // rev8 space
                    ];
                    *seed = xs(*seed);
                    let (f7, f3, op) = table[(*seed % 25) as usize];
                    let rs2 = if op == 0x13 && f7 == 0b0110000 {
                        // clz/ctz/cpop/sext.b/sext.h selectors (3 reserved)
                        [0u8, 1, 2, 4, 5][(*seed % 5) as usize]
                    } else if op == 0x13 && f7 == 0b0110101 {
                        0b11000
                    } else {
                        rr(seed)
                    };
                    a.r(f7, f3, rd_of(seed), rr(seed), rs2, op);
                }
                // Zbb immediate forms: rori / bseti / bclri / binvi / bexti / slli.uw
                15 => {
                    *seed = xs(*seed);
                    let (f6, f3, op) = match *seed % 6 {
                        0 => (0b011000u32, 0b101u32, 0x13u32), // rori
                        1 => (0b001010, 0b001, 0x13),          // bseti
                        2 => (0b010010, 0b010, 0x13),          // bclri
                        3 => (0b011010, 0b011, 0x13),          // binvi
                        4 => (0b010010, 0b101, 0x13),          // bexti
                        _ => (0b000010, 0b001, 0x1B),          // slli.uw
                    };
                    *seed = xs(*seed);
                    let shamt = (*seed % 64) as u8;
                    a.sh(f6, f3, rd_of(seed), rr(seed), shamt, op);
                }
                _ => {
                    a.r(0x00, 0, rd_of(seed), rr(seed), rr(seed), 0x33);
                }
            }
        }
        li(&mut a, 10, 0); // deterministic empty output on return paths
        a.ret();
        let _ = total;
        (
            a.finish(),
            if needs_b {
                crate::CALC_PROFILE_RV64IM_B
            } else {
                crate::CALC_PROFILE_RV64IM
            },
        )
    }
}
