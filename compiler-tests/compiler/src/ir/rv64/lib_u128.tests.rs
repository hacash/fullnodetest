#[cfg(test)]
mod a9_mul_routine_tests {
    //! A9 verification: the shared u128 multiply routine (the merged
    //! emit_u128_mul / emit_u128_mul_keep body) must agree with the
    //! interpreter's `<u128>::checked_mul` on every input — values AND the
    //! 90 overflow face — through the real pipeline (Lower → finish →
    //! consensus verify → calc run) in all three modes, with the gate
    //! forced ON and two sites per kernel (the amortized shape).

    use super::*;
    use crate::calc::container::{
        CALC_PROFILE_RV64IM, CALC_PROFILE_RV64IMC, CODE_BASE, CalcContainer,
    };
    use crate::calc::verify::verify_container_with_cap;
    use crate::rt::SpaceCap;
    use ::rv64::interp::{CalcAbort, run};
    use std::collections::HashMap;

    const CYCLES: u64 = 20_000_000;

    /// Build/verify/run a kernel whose body multiplies consecutive 16-byte
    /// (D, B) records; gate forced ON. `Ok` = halt output; `Err(code)` =
    /// guest exit (90 = the checked_mul overflow face).
    fn run_mul_kernel(mode: Rv64Mode, input: &[u8], out_len: usize) -> Result<Vec<u8>, u64> {
        let mut long_ids = std::collections::HashSet::new();
        let mut wide_ids = std::collections::HashSet::new();
        let code = loop {
            let lists = ListPlanData::default();
            let nilp = NilPlan {
                tracked: vec![],
                occ: HashMap::new(),
                tag_bytes: false,
            };
            let mut lw = Lower::new_mode_arena_bank(
                &[],
                &[],
                mode,
                ARENA_SIZE,
                8,
                WebPlan {
                    banked: vec![],
                    homes: vec![],
                    init_zero: vec![],
                    segs_debug: vec![],
                    no_split_debug: vec![],
                },
                None,
                &[],
                &nilp,
                &lists,
                &[],
                &[],
                true, // the mul routine shares the divmod frame workspace
                false,
                0,
                None,
                false,
                (false, false, false, true, false, false, false, false), // A9 gate forced ON
            );
            lw.asm.long_branch_ids = long_ids.clone();
            lw.asm.wide_c_ids = wide_ids.clone();
            lw.asm.addi(S0, SP, -(lw.frame_bytes as i32));
            lw.asm.mv(S2, A0);
            lw.asm.mv(S3, 12);
            // one mul site per 32-byte record: two u128 mul sites per case
            // (d·b, then the aliased square d·d — the POW aliasing shape)
            let n = input.len() / 32;
            for i in 0..n {
                let in_off = (i as i32) * 32;
                let dlo = lw.push_vreg();
                lw.asm.ld(dlo, S2, in_off);
                let dhi = lw.push_vreg();
                lw.asm.ld(dhi, S2, in_off + 8);
                let blo = lw.push_vreg();
                lw.asm.ld(blo, S2, in_off + 16);
                let bhi = lw.push_vreg();
                lw.asm.ld(bhi, S2, in_off + 24);
                lw.pop_vreg();
                lw.pop_vreg();
                lw.pop_vreg();
                lw.pop_vreg();
                lw.emit_u128_mul(dlo, dhi, blo, bhi);
                // the mul call lands the product IN the d pair (in-place
                // contract) — the caller pushes the result pair (the
                // pop/push handback usually recycles d's registers, so
                // the mvs elide)
                let out_lo = lw.push_vreg();
                let out_hi = lw.push_vreg();
                if out_lo != dlo {
                    lw.asm.mv(out_lo, dlo);
                }
                if out_hi != dhi {
                    lw.asm.mv(out_hi, dhi);
                }
                let hi = lw.pop_vreg();
                let lo = lw.pop_vreg();
                let out_off = (i as i32) * 16;
                lw.asm.sd(loc_reg(lo), S3, out_off);
                lw.asm.sd(loc_reg(hi), S3, out_off + 8);
            }
            lw.asm.addi(A0, ZERO, 0);
            lw.asm.li(A1, out_len as u64);
            lw.asm.li(A7, 0);
            lw.asm.ecall();
            if let Some(l) = lw.mul128_lbl {
                lw.asm.place(l);
                lw.emit_mul128_routine();
            }
            lw.asm.place(lw.fault_arith);
            lw.asm.li(A0, EXIT_ARITH);
            lw.asm.jal_(ZERO, lw.trap_label);
            lw.asm.place(lw.trap_label);
            lw.asm.addi(A1, ZERO, 0);
            lw.asm.li(A7, 0);
            lw.asm.ecall();
            match lw.asm.finish() {
                Ok(code) => break code,
                Err(FinishErr::BranchOverflow(sites)) => {
                    let before = long_ids.len();
                    long_ids.extend(sites);
                    if long_ids.len() == before {
                        panic!("a9 test kernel: branch relaxation did not converge");
                    }
                }
                Err(FinishErr::WideCOverflow(sites)) => {
                    let before = wide_ids.len();
                    wide_ids.extend(sites);
                    if wide_ids.len() == before {
                        panic!("a9 test kernel: c-slot relaxation did not converge");
                    }
                }
                Err(FinishErr::Msg(m)) => panic!("a9 test kernel did not assemble: {m}"),
            }
        };
        let profile = match mode {
            Rv64Mode::Im => CALC_PROFILE_RV64IM,
            _ => CALC_PROFILE_RV64IMC,
        };
        let c = CalcContainer::from_code(
            profile,
            16,
            CODE_BASE as u32,
            code,
            input.len().min(u16::MAX as usize) as u16,
            out_len.min(u16::MAX as usize) as u16,
        );
        let module = verify_container_with_cap(&c, &SpaceCap::new(0))
            .unwrap_or_else(|e| panic!("consensus verify rejected the a9 test kernel: {e}"));
        match run(&module, &c, input, CYCLES, None) {
            Ok(r) => Ok(r.output),
            Err((CalcAbort::GuestExit(code), _)) => Err(code),
            Err((a, _)) => panic!("a9 test kernel aborted: {a:?}"),
        }
    }

    fn limbs128(v: u128) -> Vec<u8> {
        let mut b = (v as u64).to_le_bytes().to_vec();
        b.extend_from_slice(&((v >> 64) as u64).to_le_bytes());
        b
    }

    fn out128(b: &[u8]) -> u128 {
        (u64::from_le_bytes(b[0..8].try_into().unwrap()) as u128)
            | ((u64::from_le_bytes(b[8..16].try_into().unwrap()) as u128) << 64)
    }

    /// Deterministic splitmix64 (the a6 corpus generator).
    struct Rng(u64);
    impl Rng {
        fn next(&mut self) -> u64 {
            self.0 = self.0.wrapping_add(0x9E3779B97F4A7C15);
            let mut z = self.0;
            z = (z ^ (z >> 30)).wrapping_mul(0xBF58476D1CE4E5B9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94D049BB133111EB);
            z ^ (z >> 31)
        }
        fn u128(&mut self) -> u128 {
            ((self.next() as u128) << 64) | (self.next() as u128)
        }
    }

    const BATCH: usize = 64;

    #[test]
    fn a9_mul_routine_matches_interpreter() {
        // boundaries around the overflow seam + random pairs; the batched
        // kernel must not fault (any 90 exit kills the whole batch), so
        // the overflowing cases run one per kernel for the 90 face
        let mut cases: Vec<(u128, u128)> = vec![
            (0, 0),
            (0, u128::MAX),
            (1, u128::MAX),
            (u128::MAX, 1),
            ((1u128 << 64) - 1, (1u128 << 64) - 1), // 2^128 − 2^65 + 1 fits
            ((1u128 << 64) - 1, (1u128 << 64)),     // 2^128 − 2^64 fits
            ((1u128 << 127), 1),                    // fits
            (1u128 << 64, 0),                       // 2^64 · 0 fits
            ((1u128 << 64) + 1, (1u128 << 63)),     // 2^127 + 2^63 fits
        ];
        let mut rng = Rng(0xA9_0001);
        for _ in 0..4000 {
            cases.push((rng.u128(), rng.u128()));
        }
        let overflow_cases: Vec<(u128, u128)> = vec![
            (u128::MAX, 2),                 // → 90
            (1u128 << 64, 1u128 << 64),     // 2^128 → 90
            ((1u128 << 127), (1u128 << 1)), // → 90
            ((1u128 << 127) + 1, 3),        // → 90
            (u128::MAX, u128::MAX),         // → 90
        ];
        let safe: Vec<(u128, u128)> = cases
            .into_iter()
            .filter(|&(d, b)| d.checked_mul(b).is_some())
            .collect();
        for &mode in &[Rv64Mode::Im, Rv64Mode::Imc, Rv64Mode::ImcRemap] {
            for chunk in safe.chunks(BATCH) {
                let mut input = Vec::new();
                for &(d, b) in chunk {
                    input.extend(limbs128(d));
                    input.extend(limbs128(b));
                }
                let out_len = chunk.len() * 16;
                let out = run_mul_kernel(mode, &input, out_len)
                    .unwrap_or_else(|c| panic!("must not fault mode {mode:?} exit {c}"));
                for (i, &(d, b)) in chunk.iter().enumerate() {
                    assert_eq!(
                        out128(&out[i * 16..i * 16 + 16]),
                        d.checked_mul(b).unwrap(),
                        "product mismatch d={d} b={b} mode {mode:?}"
                    );
                }
            }
            // the 90 face: one overflowing pair per kernel
            for &(d, b) in &overflow_cases {
                let mut input = limbs128(d);
                input.extend(limbs128(b));
                let got = run_mul_kernel(mode, &input, 16);
                assert_eq!(
                    got,
                    Err(90),
                    "overflow must exit 90 d={d} b={b} mode {mode:?}"
                );
            }
        }
    }

    #[test]
    fn a9_gate_label_laziness() {
        // gate OFF: a site stays inline — no label, no routine
        let nilp = NilPlan {
            tracked: vec![],
            occ: HashMap::new(),
            tag_bytes: false,
        };
        let lists = ListPlanData::default();
        let mut lw = Lower::new_mode_arena_bank(
            &[],
            &[],
            Rv64Mode::Im,
            ARENA_SIZE,
            8,
            WebPlan {
                banked: vec![],
                homes: vec![],
                init_zero: vec![],
                segs_debug: vec![],
                no_split_debug: vec![],
            },
            None,
            &[],
            &nilp,
            &lists,
            &[],
            &[],
            true,
            false,
            0,
            None,
            false,
            (false, false, false, false, false, false, false, false),
        );
        lw.asm.addi(S0, SP, -(lw.frame_bytes as i32));
        lw.emit_u128_mul(5, 6, 7, 8);
        assert!(lw.mul128_lbl.is_none(), "gate OFF must stay inline");
        // gate ON: the site stages through the routine label
        let mut lw = Lower::new_mode_arena_bank(
            &[],
            &[],
            Rv64Mode::Im,
            ARENA_SIZE,
            8,
            WebPlan {
                banked: vec![],
                homes: vec![],
                init_zero: vec![],
                segs_debug: vec![],
                no_split_debug: vec![],
            },
            None,
            &[],
            &nilp,
            &lists,
            &[],
            &[],
            true,
            false,
            0,
            None,
            false,
            (false, false, false, true, false, false, false, false),
        );
        lw.asm.addi(S0, SP, -(lw.frame_bytes as i32));
        lw.emit_u128_mul(5, 6, 7, 8);
        assert!(
            lw.mul128_lbl.is_some(),
            "gate ON must stage through the routine"
        );
        // mul_keep rides the same routine
        lw.emit_u128_mul_keep(5, 6, 7, 8);
        assert!(lw.mul128_lbl.is_some());
    }
}

#[cfg(test)]
mod a6_divmod_tests {
    //! A6 verification: the shared u128 divmod routine's two-stage form
    //! (hardware divu/remu stage 1 + 64-iteration stage 2) must be
    //! bit-identical to the old 128-iteration shift loop on every input,
    //! with the 90 fault face per-input identical (exactly V == 0).
    //!
    //! Two layers:
    //! 1. `a6_divmod_models_agree` — faithful register-level Rust models
    //!    of BOTH routine versions (including the wrap-carry decision and
    //!    the wrapping 128-bit pair arithmetic), diffed against each other
    //!    and against Rust's native u128 division (the interpreter's own
    //!    `<u128>::checked_div/rem` ground truth) over ≥10^5 random plus
    //!    boundary inputs.
    //! 2. `a6_divmod_routine_matches_interpreter` — the REAL emitted
    //!    routine through the full pipeline (Lower → finish → consensus
    //!    verify → calc run) in all three modes, all three call shapes
    //!    (`emit_u128_divmod_qr` = DIVUP/DIVEXACT, `emit_u128_divmod`
    //!    q/r = DIV/MOD and the MULMOD/ADDMOD mod_pass), 10^4 random plus
    //!    boundary cases, and the V == 0 → exit 90 face.

    use super::*;
    use crate::calc::container::{
        CALC_PROFILE_RV64IM, CALC_PROFILE_RV64IMC, CODE_BASE, CalcContainer,
    };
    use crate::calc::verify::verify_container_with_cap;
    use crate::rt::SpaceCap;
    use ::rv64::interp::{CalcAbort, run};
    use std::collections::HashMap;

    const CYCLES: u64 = 20_000_000;

    /* ---- register-level models ---- */

    /// The PRE-A6 routine: 128-iteration restoring shift loop with the
    /// wrap-carry decision, simulated with the machine's wrapping u64
    /// pair arithmetic (`None` = the fault-90 path).
    fn model_old_loop(d: u128, v: u128) -> Option<(u128, u128)> {
        if v == 0 {
            return None;
        }
        let mut dd = d;
        let mut rem: u128 = 0;
        let mut q: u128 = 0;
        for _ in 0..128 {
            let carry = rem >> 127; // msb before the doubling
            rem = rem.wrapping_shl(1) | (dd >> 127);
            dd <<= 1;
            q <<= 1; // q ≤ D/V < 2^128 — never overflows
            if carry == 1 || rem >= v {
                rem = rem.wrapping_sub(v);
                q |= 1;
            }
        }
        Some((q, rem))
    }

    /// The A6 routine: stage 1 (divu/remu or trivial, consuming dhi) +
    /// stage 2 (the 64-iteration shared loop over dlo with rem = a1:T2),
    /// simulated with the machine's wrapping u64 arithmetic.
    fn model_new_routine(d: u128, v: u128) -> Option<(u128, u128)> {
        if v == 0 {
            return None;
        }
        let dlo = d as u64;
        let dhi = (d >> 64) as u64;
        let vlo = v as u64;
        let vhi = (v >> 64) as u64;
        // stage 1
        let (q_hi, r1) = if vhi == 0 {
            (dhi / vlo, dhi % vlo)
        } else {
            (0u64, dhi)
        };
        // stage 2
        let mut a1: u64 = 0; // rem hi
        let mut t2: u64 = r1; // rem lo
        let mut t1: u64 = dlo; // shifting dividend low half
        let mut q_lo: u64 = 0;
        for _ in 0..64 {
            let carry = a1 >> 63;
            let t2_msb = t2 >> 63;
            a1 = (a1 << 1) | t2_msb;
            let t1_msb = t1 >> 63;
            t2 = t2.wrapping_shl(1) | t1_msb;
            t1 <<= 1;
            q_lo <<= 1; // q_lo = N'/V < 2^64 — never overflows
            if carry != 0 || (a1 == vhi && t2 >= vlo) || (a1 != vhi && vhi < a1) {
                let borrow = (t2 < vlo) as u64;
                t2 = t2.wrapping_sub(vlo);
                a1 = a1.wrapping_sub(vhi).wrapping_sub(borrow);
                q_lo |= 1;
            }
        }
        Some((
            ((q_hi as u128) << 64) | q_lo as u128,
            ((a1 as u128) << 64) | t2 as u128,
        ))
    }

    /* ---- case corpus (deterministic) ---- */

    /// Deterministic splitmix64.
    struct Rng(u64);
    impl Rng {
        fn next(&mut self) -> u64 {
            self.0 = self.0.wrapping_add(0x9E3779B97F4A7C15);
            let mut z = self.0;
            z = (z ^ (z >> 30)).wrapping_mul(0xBF58476D1CE4E5B9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94D049BB133111EB);
            z ^ (z >> 31)
        }
        fn u128(&mut self) -> u128 {
            ((self.next() as u128) << 64) | (self.next() as u128)
        }
    }

    fn pack(hi: u64, lo: u64) -> u128 {
        ((hi as u128) << 64) | lo as u128
    }

    /// Interesting u64 halves: the fast/slow-path decision boundaries.
    fn halves() -> Vec<u64> {
        vec![
            0,
            1,
            2,
            3,
            5,
            63,
            64,
            65,
            0xFF,
            0x1_0000,
            0xFFFF_FFFF,
            1u64 << 32,
            (1u64 << 32) - 1,
            (1u64 << 32) + 1,
            (1u64 << 63) - 1,
            1u64 << 63,
            (1u64 << 63) + 1,
            u64::MAX - 1,
            u64::MAX,
        ]
    }

    /// Boundary corpus: VHI == 0 cross products (dhi vs vlo equality,
    /// dhi = vlo−1/+1, dlo extremes), VHI != 0 crosses, 2^64-ish
    /// divisors, all-F, zero dividend/divisor corners.
    fn boundary_cases() -> Vec<(u128, u128)> {
        let hs = halves();
        let mut cases: Vec<(u128, u128)> = Vec::new();
        // fast path (VHI == 0): full cross of dhi × dlo × vlo
        for &vlo in &hs {
            if vlo == 0 {
                // V == 0 → the 90 face (kept in the corpus for the model
                // layer; the e2e layer splits them out)
                cases.push((0, 0));
                cases.push((u128::MAX, 0));
                continue;
            }
            for &dhi in &hs {
                for &dlo in &hs {
                    cases.push((pack(dhi, dlo), pack(0, vlo)));
                }
            }
            // the would-have-faulted region: dhi around and above vlo
            for &dlo in &hs {
                for k in 0..3u64 {
                    cases.push((pack(vlo.wrapping_add(k), dlo), pack(0, vlo)));
                    cases.push((pack(vlo.wrapping_sub(k + 1), dlo), pack(0, vlo)));
                    cases.push((pack(vlo.wrapping_mul(2).wrapping_add(k), dlo), pack(0, vlo)));
                }
            }
        }
        // slow path (VHI != 0): crosses with fixed extreme dividends
        let divs = [
            0u128,
            1,
            2,
            u64::MAX as u128,
            1u128 << 64,
            (1u128 << 64) + 1,
            u128::MAX - 1,
            u128::MAX,
        ];
        for &vhi in &hs {
            for &vlo in &hs {
                if vhi == 0 && vlo == 0 {
                    continue;
                }
                for &d in &divs {
                    cases.push((d, pack(vhi, vlo)));
                }
                cases.push((pack(vhi, vlo), pack(vhi, vlo))); // D == V → q = 1
                cases.push((pack(vhi, vlo).wrapping_sub(1), pack(vhi, vlo)));
                cases.push((pack(vhi, vlo).wrapping_add(1), pack(vhi, vlo)));
            }
        }
        cases
    }

    /// Random corpus biased at the fast/slow seam: V < 2^64 (fast), V with
    /// the high half set (slow), and the dhi ≥ vlo quotient-≥-2^64 region.
    fn random_cases(n: usize, seed: u64) -> Vec<(u128, u128)> {
        let mut rng = Rng(seed);
        let mut out = Vec::with_capacity(n);
        for _ in 0..n {
            let d = rng.u128();
            let v = match rng.next() % 10 {
                0..=5 => rng.next() as u128,                  // fast path
                6..=7 => ((rng.next() as u128) << 64).max(1), // power-of-2-ish slow
                _ => rng.u128().max(1),                       // general slow
            };
            let d = if rng.next() % 4 == 0 && v < 1u128 << 64 {
                // hammer dhi ≥ vlo (quotient ≥ 2^64 — must NOT fault)
                pack(rng.next(), ((d as u64) ^ rng.next()) | (v as u64))
            } else {
                d
            };
            out.push((d, v.max(1)));
        }
        out
    }

    #[test]
    fn a6_divmod_models_agree() {
        let mut cases = boundary_cases();
        cases.extend(random_cases(100_000, 0xA6_0001));
        assert!(cases.len() >= 100_000);
        for &(d, v) in &cases {
            let native = if v == 0 { None } else { Some((d / v, d % v)) };
            assert_eq!(
                model_old_loop(d, v),
                native,
                "old shift loop diverged from native division at d={d:#034x} v={v:#034x}"
            );
            assert_eq!(
                model_new_routine(d, v),
                native,
                "new two-stage routine diverged from native division at d={d:#034x} v={v:#034x}"
            );
        }
    }

    /* ---- end-to-end differential through the real pipeline ---- */

    fn limbs128(v: u128) -> Vec<u8> {
        let mut b = (v as u64).to_le_bytes().to_vec();
        b.extend_from_slice(&((v >> 64) as u64).to_le_bytes());
        b
    }

    fn out128(b: &[u8]) -> u128 {
        (u64::from_le_bytes(b[0..8].try_into().unwrap()) as u128)
            | ((u64::from_le_bytes(b[8..16].try_into().unwrap()) as u128) << 64)
    }

    /// Build/verify/run a synthetic kernel whose body emits one divmod
    /// call per case (all three call shapes) — the same pipeline the
    /// production lowering uses. `Ok` = halt output; `Err(code)` = guest
    /// exit (90 = fault_arith).
    fn run_kernel_out(
        mode: Rv64Mode,
        input: &[u8],
        out_len: usize,
        body: impl Fn(&mut Lower),
    ) -> Result<Vec<u8>, u64> {
        let mut long_ids = std::collections::HashSet::new();
        let mut wide_ids = std::collections::HashSet::new();
        let code = loop {
            let lists = ListPlanData::default();
            let nilp = NilPlan {
                tracked: vec![],
                occ: HashMap::new(),
                tag_bytes: false,
            };
            let mut lw = Lower::new_mode_arena_bank(
                &[],
                &[],
                mode,
                ARENA_SIZE,
                8,
                WebPlan {
                    banked: vec![],
                    homes: vec![],
                    init_zero: vec![],
                    segs_debug: vec![],
                    no_split_debug: vec![],
                },
                None,
                &[],
                &nilp,
                &lists,
                &[],
                &[],
                true, // needs_divmod — reserve the routine workspace
                false,
                0,
                None,
                false,
                (false, false, false, false, false, false, false, false),
            );
            lw.asm.long_branch_ids = long_ids.clone();
            lw.asm.wide_c_ids = wide_ids.clone();
            // frame base + IO shadows (S2 = input base, S3 = output base —
            // the same roles the real prologue gives them)
            lw.asm.addi(S0, SP, -(lw.frame_bytes as i32));
            lw.asm.mv(S2, A0);
            lw.asm.mv(S3, 12);
            body(&mut lw);
            // success halt: a0 = 0 (exit code), a1 = out_len, a7 = 0
            lw.asm.addi(A0, ZERO, 0);
            lw.asm.li(A1, out_len as u64);
            lw.asm.li(A7, 0);
            lw.asm.ecall();
            // the shared u128 divmod routine, then the fault thunks + trap
            // epilogue (the exact epilogue shape of the production
            // lowering — exit 90 rides A0 through the shared trap ecall)
            if let Some(l) = lw.divmod_lbl {
                lw.asm.place(l);
                lw.emit_divmod_routine();
            }
            lw.asm.place(lw.fault_arith);
            lw.asm.li(A0, EXIT_ARITH);
            lw.asm.jal_(ZERO, lw.trap_label);
            lw.asm.place(lw.trap_label);
            lw.asm.addi(A1, ZERO, 0);
            lw.asm.li(A7, 0);
            lw.asm.ecall();
            match lw.asm.finish() {
                Ok(code) => break code,
                Err(FinishErr::BranchOverflow(sites)) => {
                    let before = long_ids.len();
                    long_ids.extend(sites);
                    if long_ids.len() == before {
                        panic!("a6 test kernel: branch relaxation did not converge");
                    }
                }
                Err(FinishErr::WideCOverflow(sites)) => {
                    let before = wide_ids.len();
                    wide_ids.extend(sites);
                    if wide_ids.len() == before {
                        panic!("a6 test kernel: c-slot relaxation did not converge");
                    }
                }
                Err(FinishErr::Msg(m)) => panic!("a6 test kernel did not assemble: {m}"),
            }
        };
        let profile = match mode {
            Rv64Mode::Im => CALC_PROFILE_RV64IM,
            _ => CALC_PROFILE_RV64IMC,
        };
        let c = CalcContainer::from_code(
            profile,
            16,
            CODE_BASE as u32,
            code,
            input.len().min(u16::MAX as usize) as u16,
            out_len.min(u16::MAX as usize) as u16,
        );
        let module = verify_container_with_cap(&c, &SpaceCap::new(0))
            .unwrap_or_else(|e| panic!("consensus verify rejected the a6 test kernel: {e}"));
        match run(&module, &c, input, CYCLES, None) {
            Ok(r) => Ok(r.output),
            Err((CalcAbort::GuestExit(code), _)) => Err(code),
            Err((a, _)) => panic!("a6 test kernel aborted: {a:?}"),
        }
    }

    /// One `emit_u128_divmod_qr` site (the DIVUP/DIVEXACT shape): reads a
    /// 32-byte (D, V) record, writes a 32-byte (q, r) record.
    fn qr_site(lw: &mut Lower, in_off: i32, out_off: i32) {
        let dlo = lw.push_vreg();
        lw.asm.ld(dlo, S2, in_off);
        let dhi = lw.push_vreg();
        lw.asm.ld(dhi, S2, in_off + 8);
        let vlo = lw.push_vreg();
        lw.asm.ld(vlo, S2, in_off + 16);
        let vhi = lw.push_vreg();
        lw.asm.ld(vhi, S2, in_off + 24);
        lw.pop_vreg();
        lw.pop_vreg();
        lw.pop_vreg();
        lw.pop_vreg();
        lw.emit_u128_divmod_qr(dlo, dhi, vlo, vhi).unwrap();
        let rmhi = loc_reg(lw.pop_vreg());
        let rmlo = loc_reg(lw.pop_vreg());
        let qhi = loc_reg(lw.pop_vreg());
        let qlo = loc_reg(lw.pop_vreg());
        lw.asm.sd(qlo, S3, out_off);
        lw.asm.sd(qhi, S3, out_off + 8);
        lw.asm.sd(rmlo, S3, out_off + 16);
        lw.asm.sd(rmhi, S3, out_off + 24);
    }

    /// One `emit_u128_divmod` site (the DIV/MOD and MULMOD/ADDMOD
    /// mod_pass shape): 32-byte (D, V) in, 16-byte `want_mod ? r : q` out.
    fn divmod_site(lw: &mut Lower, want_mod: bool, in_off: i32, out_off: i32) {
        let dlo = lw.push_vreg();
        lw.asm.ld(dlo, S2, in_off);
        let dhi = lw.push_vreg();
        lw.asm.ld(dhi, S2, in_off + 8);
        let vlo = lw.push_vreg();
        lw.asm.ld(vlo, S2, in_off + 16);
        let vhi = lw.push_vreg();
        lw.asm.ld(vhi, S2, in_off + 24);
        lw.pop_vreg();
        lw.pop_vreg();
        lw.pop_vreg();
        lw.pop_vreg();
        lw.emit_u128_divmod(want_mod, dlo, dhi, vlo, vhi).unwrap();
        let hi = loc_reg(lw.pop_vreg());
        let lo = loc_reg(lw.pop_vreg());
        lw.asm.sd(lo, S3, out_off);
        lw.asm.sd(hi, S3, out_off + 8);
    }

    /// Sites per kernel: the raw `ld`/`sd` immediates over the record
    /// window must stay inside the i-type ±2047-byte range.
    const BATCH: usize = 64;

    #[test]
    fn a6_divmod_routine_matches_interpreter() {
        let mut cases: Vec<(u128, u128)> = boundary_cases();
        cases.retain(|&(_, v)| v != 0); // the 90 face has its own test
        cases.extend(random_cases(10_000, 0xA6_0002));
        for &mode in &[Rv64Mode::Im, Rv64Mode::Imc, Rv64Mode::ImcRemap] {
            for chunk in cases.chunks(BATCH) {
                let mut input = Vec::new();
                for &(d, v) in chunk {
                    input.extend(limbs128(d));
                    input.extend(limbs128(v));
                }
                let out_len = chunk.len() * 32;
                let out = run_kernel_out(mode, &input, out_len, |lw| {
                    for (i, _) in chunk.iter().enumerate() {
                        qr_site(lw, (i as i32) * 32, (i as i32) * 32);
                    }
                })
                .unwrap_or_else(|c| panic!("routine must not fault (exit {c}) mode {mode:?}"));
                for (i, &(d, v)) in chunk.iter().enumerate() {
                    let (q, r) = (d / v, d % v);
                    assert_eq!(
                        out128(&out[i * 32..i * 32 + 16]),
                        q,
                        "q mismatch d={d:#034x} v={v:#034x} mode {mode:?}"
                    );
                    assert_eq!(
                        out128(&out[i * 32 + 16..i * 32 + 32]),
                        r,
                        "r mismatch d={d:#034x} v={v:#034x} mode {mode:?}"
                    );
                }
            }
            // the DIV/MOD + mod_pass call shapes on a boundary + random
            // subset (the shape reuse of MULMOD/ADDMOD/DIV/MOD)
            let mut shape_cases: Vec<(u128, u128)> = boundary_cases()
                .into_iter()
                .filter(|&(_, v)| v != 0)
                .collect();
            shape_cases.extend(random_cases(1_000, 0xA6_0003));
            for chunk in shape_cases.chunks(BATCH) {
                let mut input = Vec::new();
                for &(d, v) in chunk {
                    input.extend(limbs128(d));
                    input.extend(limbs128(v));
                }
                let out_len = chunk.len() * 32;
                let out = run_kernel_out(mode, &input, out_len, |lw| {
                    for (i, _) in chunk.iter().enumerate() {
                        // q site then r site — two routine calls per case
                        divmod_site(lw, false, (i as i32) * 32, (i as i32) * 32);
                        divmod_site(lw, true, (i as i32) * 32, (i as i32) * 32 + 16);
                    }
                })
                .unwrap_or_else(|c| panic!("routine must not fault (exit {c}) mode {mode:?}"));
                for (i, &(d, v)) in chunk.iter().enumerate() {
                    assert_eq!(
                        out128(&out[i * 32..i * 32 + 16]),
                        d / v,
                        "DIV shape {mode:?}"
                    );
                    assert_eq!(
                        out128(&out[i * 32 + 16..i * 32 + 32]),
                        d % v,
                        "MOD shape {mode:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn a6_divmod_zero_divisor_is_90() {
        // V == 0 (both halves) → the routine's only fault, in every mode,
        // with the DIV/MOD/DIVUP shapes and extreme dividends
        for &mode in &[Rv64Mode::Im, Rv64Mode::Imc, Rv64Mode::ImcRemap] {
            for d in [0u128, 1, u64::MAX as u128, 1u128 << 64, u128::MAX] {
                let mut input = limbs128(d);
                input.extend(limbs128(0));
                for (name, body) in [
                    (
                        "qr",
                        &(|lw: &mut Lower| qr_site(lw, 0, 0)) as &dyn Fn(&mut Lower),
                    ),
                    ("div", &|lw: &mut Lower| divmod_site(lw, false, 0, 0)),
                    ("mod", &|lw: &mut Lower| divmod_site(lw, true, 0, 0)),
                ] {
                    let got = run_kernel_out(mode, &input, 32, |lw| body(lw));
                    assert_eq!(
                        got,
                        Err(90),
                        "zero divisor must exit 90 (shape {name}, d={d}, mode {mode:?})"
                    );
                }
            }
        }
    }
}
