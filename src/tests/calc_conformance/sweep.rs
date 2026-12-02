use vm::calc::container::{self, CalcContainer, CalcSegment, profile_has_compressed};
use vm::calc::decode::{self, Inst};
use vm::calc::interp;
use vm::calc::verify::CalcModule;

use super::common;
use super::golden::{golden32, ref_branch, ref_i, ref_load, ref_lui, ref_r, ref_store, ref_unary};
use super::ledger::c_name;

const BUDGET: u64 = 50_000_000;
const DATA_BASE: u32 = 0x10000;
const IN_MAX: u16 = 0xffff;
const OUT_MAX: u16 = 0xffff;

fn r_type(f7: u32, rs2: u32, rs1: u32, f3: u32, rd: u32, op: u32) -> u32 {
    (f7 << 25) | (rs2 << 20) | (rs1 << 15) | (f3 << 12) | (rd << 7) | op
}

fn i_type(imm: i64, rs1: u32, f3: u32, rd: u32, op: u32) -> u32 {
    (((imm as u32) & 0xfff) << 20) | (rs1 << 15) | (f3 << 12) | (rd << 7) | op
}

fn s_type(imm: i64, rs2: u32, rs1: u32, f3: u32, op: u32) -> u32 {
    let i = (imm as u32) & 0xfff;
    ((i >> 5) << 25) | (rs2 << 20) | (rs1 << 15) | (f3 << 12) | ((i & 0x1f) << 7) | op
}

fn b_type(imm: i64, rs2: u32, rs1: u32, f3: u32) -> u32 {
    let i = (imm as u32) & 0x1fff;
    (((i >> 12) & 1) << 31)
        | (((i >> 5) & 0x3f) << 25)
        | (rs2 << 20)
        | (rs1 << 15)
        | (f3 << 12)
        | (((i >> 1) & 0xf) << 8)
        | (((i >> 11) & 1) << 7)
        | 0b1100011
}

fn u_type(imm20: u32, rd: u32, op: u32) -> u32 {
    ((imm20 & 0xfffff) << 12) | (rd << 7) | op
}

fn j_type(imm: i64, rd: u32) -> u32 {
    let i = (imm as u32) & 0x1fffff;
    (((i >> 20) & 1) << 31)
        | (((i >> 1) & 0x3ff) << 21)
        | (((i >> 11) & 1) << 20)
        | (((i >> 12) & 0xff) << 12)
        | (rd << 7)
        | 0b1101111
}

fn li64(reg: u32, imm: u64) -> Vec<u32> {
    li64_with(reg, imm, if reg == 31 { 30 } else { 31 })
}

fn li64_with(reg: u32, imm: u64, scratch: u32) -> Vec<u32> {
    debug_assert!(scratch != reg);
    if imm <= 0x7ff || imm >= 0xffff_ffff_ffff_f800 {
        return vec![i_type(imm as i64, 0, 0, reg, 0b0010011)];
    }
    let lo32 = imm as u32;
    let hi32 = (imm >> 32) as u32;
    let build32 = |target: u32, v: u32| -> Vec<u32> {
        let h = v.wrapping_add(0x800) >> 12;
        let l = (((v << 20) as i32) >> 20) as i64;
        vec![
            u_type(h, target, 0b0110111),
            i_type(l, target, 0, target, 0b0011011),
        ]
    };

    if hi32 == 0 || (hi32 == 0xffff_ffff && lo32 >= 0x8000_0000) {
        return build32(reg, lo32);
    }
    let mut v = build32(reg, hi32);
    v.push(i_type(32, reg, 1, reg, 0b0010011));
    v.extend(build32(scratch, lo32));
    v.push(i_type(32, scratch, 1, scratch, 0b0010011));
    v.push(i_type(32, scratch, 5, scratch, 0b0010011));
    v.push(r_type(0, scratch, reg, 0, reg, 0b0110011));
    v
}

fn words(v: &[u32]) -> Vec<u8> {
    v.iter().flat_map(|w| w.to_le_bytes()).collect()
}

fn halt_seq() -> Vec<u32> {
    vec![
        i_type(0, 0, 0, 17, 0b0010011),
        i_type(0, 0, 0, 10, 0b0010011),
        i_type(0, 0, 0, 11, 0b0010011),
        0x00000073,
        j_type(0, 0),
    ]
}

fn c_q0(f3: u32, bits: u32) -> u16 {
    ((f3 << 13) | bits) as u16
}
fn c_q1(f3: u32, bits: u32) -> u16 {
    ((f3 << 13) | bits | 0b01) as u16
}
fn c_q2(f3: u32, bits: u32) -> u16 {
    ((f3 << 13) | bits | 0b10) as u16
}

fn c_addi4spn(rd3: u32, field: u32) -> u16 {
    c_q0(0b000, ((field & 0xff) << 5) | (rd3 << 2))
}
pub(crate) fn c_addi4spn_imm(field: u32) -> i64 {
    let f = field & 0xff;
    ((((f >> 6) & 3) << 4) | (((f >> 2) & 0xf) << 6) | (((f >> 1) & 1) << 2) | ((f & 1) << 3))
        as i64
}

fn c_lw_sw(f3: u32, rd3: u32, rs1_3: u32, v: u32) -> u16 {
    c_q0(
        f3,
        (((v >> 1) & 7) << 10) | (rs1_3 << 7) | ((v & 1) << 6) | (((v >> 4) & 1) << 5) | (rd3 << 2),
    )
}

fn c_ld_sd(f3: u32, rd3: u32, rs1_3: u32, v: u32) -> u16 {
    c_q0(
        f3,
        ((v & 7) << 10) | (rs1_3 << 7) | (((v >> 3) & 3) << 5) | (rd3 << 2),
    )
}

fn c_lwsp(rd5: u32, v: u32) -> u16 {
    c_q2(
        0b010,
        (((v >> 3) & 1) << 12) | (rd5 << 7) | ((v & 7) << 4) | (((v >> 4) & 3) << 2),
    )
}

fn c_ldsp(rd5: u32, v: u32) -> u16 {
    c_q2(
        0b011,
        ((v & 1) << 12) | (rd5 << 7) | (((v >> 1) & 3) << 5) | (((v >> 3) & 7) << 2),
    )
}
fn c_swsp(rs2_5: u32, v: u32) -> u16 {
    c_q2(
        0b110,
        ((v & 15) << 9) | (((v >> 4) & 3) << 7) | (rs2_5 << 2),
    )
}
fn c_sdsp(rs2_5: u32, v: u32) -> u16 {
    c_q2(
        0b111,
        ((v & 7) << 10) | (((v >> 3) & 7) << 7) | (rs2_5 << 2),
    )
}

fn c_imm6(f3: u32, rd5: u32, imm6: i64) -> u16 {
    let i = (imm6 as u32) & 0x3f;
    c_q1(f3, (((i >> 5) & 1) << 12) | (rd5 << 7) | ((i & 31) << 2))
}

fn c_addi16sp_from_bits(code_bits: u32) -> Option<i64> {
    let b = |i: u32| (code_bits >> i) & 1;
    let v = (b(0) << 5) | (b(4) << 4) | (b(3) << 3) | (b(2) << 2) | (b(5) << 1) | b(1);
    if v == 0 {
        return None;
    }
    let signed = if v & 0x20 != 0 {
        v as i64 - 64
    } else {
        v as i64
    };
    Some(signed << 4)
}

fn c_addi16sp(imm: i64) -> u16 {
    let v = ((imm >> 4) as u32) & 0x3f;
    c_q1(
        0b011,
        (((v >> 5) & 1) << 12)
            | (2 << 7)
            | ((v & 1) << 6)
            | (((v >> 2) & 1) << 5)
            | (((v >> 3) & 3) << 3)
            | (((v >> 1) & 1) << 2),
    )
}

fn c_slli(rd5: u32, sh6: u32) -> u16 {
    c_q2(
        0b000,
        (((sh6 >> 5) & 1) << 12) | (rd5 << 7) | ((sh6 & 31) << 2),
    )
}

fn c_shift_q1(f2q1: u32, rd3: u32, sh6: u32) -> u16 {
    c_q1(
        0b100,
        (((sh6 >> 5) & 1) << 12) | (f2q1 << 10) | (rd3 << 7) | ((sh6 & 31) << 2),
    )
}
fn c_andi(rd3: u32, imm6: i64) -> u16 {
    let i = (imm6 as u32) & 0x3f;
    c_q1(
        0b100,
        (((i >> 5) & 1) << 12) | (0b10 << 10) | (rd3 << 7) | ((i & 31) << 2),
    )
}
fn c_reg_op(b12: u32, rd3: u32, f2: u32, rs3: u32) -> u16 {
    c_q1(
        0b100,
        (b12 << 12) | (0b11 << 10) | (rd3 << 7) | (f2 << 5) | (rs3 << 2),
    )
}
fn c_mv_add(b12: u32, rd3: u32, rs3: u32) -> u16 {
    c_q2(0b100, (b12 << 12) | (rd3 << 7) | (rs3 << 2))
}
fn c_jr_jalr(b12: u32, rd3: u32) -> u16 {
    c_q2(0b100, (b12 << 12) | (rd3 << 7))
}

fn c_jal(off: u32) -> u16 {
    c_q1(
        0b101,
        (((off >> 11) & 1) << 12)
            | (((off >> 4) & 1) << 11)
            | (((off >> 8) & 3) << 9)
            | (((off >> 10) & 1) << 8)
            | (((off >> 6) & 1) << 7)
            | (((off >> 7) & 1) << 6)
            | (((off >> 1) & 7) << 3)
            | (((off >> 5) & 1) << 2),
    )
}
fn c_branch(f3: u32, rd3: u32, off: u32) -> u16 {
    c_q1(
        f3,
        (((off >> 8) & 1) << 12)
            | (((off >> 3) & 3) << 10)
            | (((off >> 6) & 3) << 5)
            | (((off >> 1) & 3) << 3)
            | (((off >> 5) & 1) << 2)
            | (rd3 << 7),
    )
}

fn rvals() -> Vec<u64> {
    vec![
        0,
        1,
        2,
        3,
        5,
        7,
        8,
        15,
        16,
        31,
        32,
        33,
        63,
        64,
        65,
        127,
        128,
        255,
        256,
        0x7fff,
        0x8000,
        0xffff,
        0x10000,
        0x7fff_ffff,
        0x8000_0000,
        0xffff_ffff,
        0x1_0000_0000,
        0x7fff_ffff_ffff_ffff,
        0x8000_0000_0000_0000,
        0x8000_0000_0000_0001,
        0xffff_ffff_ffff_ffff,
        0xffff_ffff_ffff_fffe,
        0xdead_beef_dead_beef,
        0x0123_4567_89ab_cdef,
        0xfedc_ba98_7654_3210,
        0x5555_5555_5555_5555,
        0xaaaa_aaaa_aaaa_aaaa,
    ]
}

fn two_op_loop(op: u32) -> Vec<u32> {
    vec![
        i_type(4, 11, 0b101, 30, 0b0010011),
        i_type(0, 0, 0, 29, 0b0010011),
        b_type(36, 30, 29, 0b101),
        i_type(0, 10, 0b011, 5, 0b0000011),
        i_type(8, 10, 0b011, 6, 0b0000011),
        op,
        s_type(0, 7, 12, 0b011, 0b0100011),
        i_type(16, 10, 0, 10, 0b0010011),
        i_type(8, 12, 0, 12, 0b0010011),
        i_type(1, 29, 0, 29, 0b0010011),
        j_type(-32, 0),
    ]
    .into_iter()
    .chain(halt_seq())
    .collect()
}

fn one_op_loop(op: u32) -> Vec<u32> {
    vec![
        i_type(3, 11, 0b101, 30, 0b0010011),
        i_type(0, 0, 0, 29, 0b0010011),
        b_type(32, 30, 29, 0b101),
        i_type(0, 10, 0b011, 5, 0b0000011),
        op,
        s_type(0, 7, 12, 0b011, 0b0100011),
        i_type(8, 10, 0, 10, 0b0010011),
        i_type(8, 12, 0, 12, 0b0010011),
        i_type(1, 29, 0, 29, 0b0010011),
        j_type(-28, 0),
    ]
    .into_iter()
    .chain(halt_seq())
    .collect()
}

fn branch_loop(br: u32) -> Vec<u32> {
    vec![
        i_type(4, 11, 0b101, 30, 0b0010011),
        i_type(0, 0, 0, 29, 0b0010011),
        b_type(48, 30, 29, 0b101),
        i_type(0, 10, 0b011, 5, 0b0000011),
        i_type(8, 10, 0b011, 6, 0b0000011),
        br,
        s_type(0, 0, 12, 0b011, 0b0100011),
        j_type(12, 0),
        i_type(1, 0, 0, 28, 0b0010011),
        s_type(0, 28, 12, 0b011, 0b0100011),
        i_type(16, 10, 0, 10, 0b0010011),
        i_type(8, 12, 0, 12, 0b0010011),
        i_type(1, 29, 0, 29, 0b0010011),
        j_type(-44, 0),
    ]
    .into_iter()
    .chain(halt_seq())
    .collect()
}

fn load_kernel(op: u32) -> Vec<u32> {
    vec![
        i_type(3, 11, 0b101, 30, 0b0010011),
        i_type(0, 0, 0, 29, 0b0010011),
        b_type(32, 30, 29, 0b101),
        i_type(0, 10, 0b011, 5, 0b0000011),
        op,
        s_type(0, 6, 12, 0b011, 0b0100011),
        i_type(8, 10, 0, 10, 0b0010011),
        i_type(8, 12, 0, 12, 0b0010011),
        i_type(1, 29, 0, 29, 0b0010011),
        j_type(-28, 0),
    ]
    .into_iter()
    .chain(halt_seq())
    .collect()
}

fn store_kernel(op: u32) -> Vec<u32> {
    vec![
        i_type(4, 11, 0b101, 30, 0b0010011),
        i_type(0, 0, 0, 29, 0b0010011),
        b_type(28, 30, 29, 0b101),
        i_type(0, 10, 0b011, 5, 0b0000011),
        i_type(8, 10, 0b011, 6, 0b0000011),
        op,
        i_type(16, 10, 0, 10, 0b0010011),
        i_type(1, 29, 0, 29, 0b0010011),
        j_type(-24, 0),
    ]
    .into_iter()
    .chain(halt_seq())
    .collect()
}

struct TwoRun {
    layout: container::CalcLayout,
    imem: Vec<u8>,
    amem: Vec<u8>,
    iregs: [u64; 32],
    aregs: [u64; 32],
    ic: u64,
    ok: bool,
}

fn run_two(c: &CalcContainer, input: &[u8]) -> TwoRun {
    let module: CalcModule =
        match vm::calc::verify::verify_container_with_cap(c, &common::engine_cap()) {
            Ok(m) => m,
            Err(e) => {
                for seg in &c.segs {
                    if seg.flags & 1 == 0 {
                        continue;
                    }
                    let mut off = 0usize;
                    while off < seg.data.len() {
                        match decode::decode_at(&seg.data, off, c.profile) {
                            Ok((_, len)) => off += len as usize,
                            Err(_) => {
                                let w = u32::from_le_bytes([
                                    seg.data[off],
                                    seg.data.get(off + 1).copied().unwrap_or(0),
                                    seg.data.get(off + 2).copied().unwrap_or(0),
                                    seg.data.get(off + 3).copied().unwrap_or(0),
                                ]);
                                panic!(
                                    "verify failed ({e:?}) at seg {:#x}+{off:#x} word {w:#010x}",
                                    seg.vaddr
                                );
                            }
                        }
                    }
                }
                panic!("verify failed without a decode error: {e:?}");
            }
        };
    let (ir, iregs, imem, _trace) = interp::run_with_state(&module, c, input, BUDGET);
    let af = vm::calc::aot::aot_compile(&module).expect("aot compiles");
    let (aout, aregs, amem) = af.run_with_state(&module, c, input, BUDGET);
    let ok_i = matches!(&ir, Ok(_) | Err((interp::CalcAbort::GuestExit(0), _)));
    let ok_a = matches!(
        &aout,
        vm::calc::aot::AotOutcome {
            output: Some(_),
            abort: None,
            ..
        }
    );
    let ic = match &ir {
        Ok(r) => r.cycles_used,
        Err((_, u)) => *u,
    };
    assert_eq!(
        ok_i, ok_a,
        "stop class differs: interp ok={ok_i} aot ok={ok_a}"
    );
    assert_eq!(
        ic, aout.cycles_used,
        "cycles differ: interp={ic} aot={}",
        aout.cycles_used
    );
    if let Some(r) = (0..32).find(|&i| iregs[i] != aregs[i]) {
        panic!(
            "register x{r} differs: interp={:#x} aot={:#x}",
            iregs[r], aregs[r]
        );
    }
    assert_eq!(imem.len(), amem.len(), "mem len differs");
    if let Some(off) = (0..imem.len()).find(|&i| imem[i] != amem[i]) {
        panic!(
            "mem differs at {off:#x}: interp={:#02x} aot={:#02x}",
            imem[off], amem[off]
        );
    }
    TwoRun {
        layout: module.layout_snapshot(),
        imem,
        amem,
        iregs,
        aregs,
        ic,
        ok: ok_i,
    }
}

fn initial_mem(c: &CalcContainer, layout: &container::CalcLayout, input: &[u8]) -> Vec<u8> {
    let mut m = vec![0u8; layout.mem_len as usize];
    c.load_into(&mut m);
    let ib = layout.input_base as usize;
    m[ib..ib + input.len()].copy_from_slice(input);
    m
}

fn assert_golden(c: &CalcContainer, input: &[u8], run: &TwoRun, effects: impl FnOnce(&mut [u8])) {
    assert_golden_ctx(c, input, run, "sweep", effects)
}

fn assert_golden_ctx(
    c: &CalcContainer,
    input: &[u8],
    run: &TwoRun,
    ctx: &str,
    effects: impl FnOnce(&mut [u8]),
) {
    let mut g = initial_mem(c, &run.layout, input);
    effects(&mut g);
    let diff =
        |m: &[u8], g: &[u8]| -> Option<usize> { (0..m.len().min(g.len())).find(|&i| m[i] != g[i]) };
    if let Some(off) = diff(&run.imem, &g) {
        panic!(
            "[{ctx}] interp memory != golden at {off:#x} (mem_len={}); imem={:#04x} golden={:#04x}; region: {}",
            g.len(),
            run.imem[off],
            g[off],
            describe_region(&run.layout, off as u64)
        );
    }
    if let Some(off) = diff(&run.amem, &g) {
        panic!(
            "[{ctx}] aot memory != golden at {off:#x}; amem={:#04x} golden={:#04x}; region: {}",
            run.amem[off],
            g[off],
            describe_region(&run.layout, off as u64)
        );
    }
}

fn describe_region(l: &container::CalcLayout, off: u64) -> String {
    let ob = l.output_base;
    let ib = l.input_base;
    if off >= ob && off < ob + l.output_max {
        format!("output slot {} (case {})", (off - ob) / 8, (off - ob) / 8)
    } else if off >= ib {
        format!("input region +{:#x}", off - ib)
    } else {
        format!("code/data/stack @{off:#x}")
    }
}

fn code_container(profile: u8, code: Vec<u8>) -> CalcContainer {
    let guest_end = container::CODE_BASE + code.len() as u64;
    let mem_kib = container::min_mem_kib_for(guest_end, IN_MAX as u64, OUT_MAX as u64)
        .expect("kernel fits the engine window");
    CalcContainer::from_code(
        profile,
        mem_kib,
        container::CODE_BASE as u32,
        code,
        IN_MAX,
        OUT_MAX,
    )
}

fn code_data_container(profile: u8, code: Vec<u8>, data: Vec<u8>) -> CalcContainer {
    let data_len = data.len() as u32;
    let guest_end = (DATA_BASE + data_len) as u64;
    let mem_kib = container::min_mem_kib_for(guest_end, IN_MAX as u64, OUT_MAX as u64)
        .expect("kernel fits the engine window");
    CalcContainer {
        profile,
        mem_kib,
        entry: container::CODE_BASE as u32,
        segs: vec![
            CalcSegment::rx(container::CODE_BASE as u32, code),
            CalcSegment::rw(DATA_BASE, data, data_len),
        ],
        input_max: IN_MAX,
        output_max: OUT_MAX,
    }
}

fn pair_input(pairs: &[(u64, u64)]) -> Vec<u8> {
    let mut v = Vec::with_capacity(pairs.len() * 16);
    for (a, b) in pairs {
        v.extend_from_slice(&a.to_le_bytes());
        v.extend_from_slice(&b.to_le_bytes());
    }
    v
}

fn store_out_slot(g: &mut [u8], layout: &container::CalcLayout, i: usize, want: u64) {
    let off = layout.output_base as usize + i * 8;
    g[off..off + 8].copy_from_slice(&want.to_le_bytes());
}

const R_FORMS: &[(&str, u32, u32, u32)] = &[
    ("add", 0b0110011, 0b000, 0b0000000),
    ("sub", 0b0110011, 0b000, 0b0100000),
    ("sll", 0b0110011, 0b001, 0b0000000),
    ("slt", 0b0110011, 0b010, 0b0000000),
    ("sltu", 0b0110011, 0b011, 0b0000000),
    ("xor", 0b0110011, 0b100, 0b0000000),
    ("srl", 0b0110011, 0b101, 0b0000000),
    ("sra", 0b0110011, 0b101, 0b0100000),
    ("or", 0b0110011, 0b110, 0b0000000),
    ("and", 0b0110011, 0b111, 0b0000000),
    ("mul", 0b0110011, 0b000, 0b0000001),
    ("mulh", 0b0110011, 0b001, 0b0000001),
    ("mulhsu", 0b0110011, 0b010, 0b0000001),
    ("mulhu", 0b0110011, 0b011, 0b0000001),
    ("div", 0b0110011, 0b100, 0b0000001),
    ("divu", 0b0110011, 0b101, 0b0000001),
    ("rem", 0b0110011, 0b110, 0b0000001),
    ("remu", 0b0110011, 0b111, 0b0000001),
    ("addw", 0b0111011, 0b000, 0b0000000),
    ("subw", 0b0111011, 0b000, 0b0100000),
    ("sllw", 0b0111011, 0b001, 0b0000000),
    ("srlw", 0b0111011, 0b101, 0b0000000),
    ("sraw", 0b0111011, 0b101, 0b0100000),
    ("mulw", 0b0111011, 0b000, 0b0000001),
    ("divw", 0b0111011, 0b100, 0b0000001),
    ("divuw", 0b0111011, 0b101, 0b0000001),
    ("remw", 0b0111011, 0b110, 0b0000001),
    ("remuw", 0b0111011, 0b111, 0b0000001),
    ("sh1add", 0b0110011, 0b010, 0b0010000),
    ("sh2add", 0b0110011, 0b100, 0b0010000),
    ("sh3add", 0b0110011, 0b110, 0b0010000),
    ("add.uw", 0b0111011, 0b000, 0b0000100),
    ("sh1add.uw", 0b0111011, 0b010, 0b0010000),
    ("sh2add.uw", 0b0111011, 0b100, 0b0010000),
    ("sh3add.uw", 0b0111011, 0b110, 0b0010000),
    ("andn", 0b0110011, 0b111, 0b0100000),
    ("orn", 0b0110011, 0b110, 0b0100000),
    ("xnor", 0b0110011, 0b100, 0b0100000),
    ("rol", 0b0110011, 0b001, 0b0110000),
    ("ror", 0b0110011, 0b101, 0b0110000),
    ("rolw", 0b0111011, 0b001, 0b0110000),
    ("rorw", 0b0111011, 0b101, 0b0110000),
    ("min", 0b0110011, 0b100, 0b0000101),
    ("minu", 0b0110011, 0b101, 0b0000101),
    ("max", 0b0110011, 0b110, 0b0000101),
    ("maxu", 0b0110011, 0b111, 0b0000101),
    ("clmul", 0b0110011, 0b001, 0b0000101),
    ("clmulh", 0b0110011, 0b011, 0b0000101),
    ("clmulr", 0b0110011, 0b010, 0b0000101),
    ("bset", 0b0110011, 0b001, 0b0010100),
    ("bclr", 0b0110011, 0b001, 0b0100100),
    ("binv", 0b0110011, 0b001, 0b0110100),
    ("bext", 0b0110011, 0b101, 0b0100100),
];

const I_FORMS: &[&str] = &[
    "addi", "slti", "sltiu", "xori", "ori", "andi", "addiw", "bseti", "bclri", "binvi", "bexti",
];

fn i_enc(name: &str, imm: i64) -> u32 {
    i_enc_rr(name, imm, 5, 7)
}

fn i_enc_rr(name: &str, imm: i64, rs1: u32, rd: u32) -> u32 {
    match name {
        "addi" => i_type(imm, rs1, 0b000, rd, 0b0010011),
        "slti" => i_type(imm, rs1, 0b010, rd, 0b0010011),
        "sltiu" => i_type(imm, rs1, 0b011, rd, 0b0010011),
        "xori" => i_type(imm, rs1, 0b100, rd, 0b0010011),
        "ori" => i_type(imm, rs1, 0b110, rd, 0b0010011),
        "andi" => i_type(imm, rs1, 0b111, rd, 0b0010011),
        "addiw" => i_type(imm, rs1, 0b000, rd, 0b0011011),
        "bseti" => i_type((0b001010 << 6) | (imm & 0x3f), rs1, 0b001, rd, 0b0010011),
        "bclri" => i_type((0b010010 << 6) | (imm & 0x3f), rs1, 0b001, rd, 0b0010011),
        "binvi" => i_type((0b011010 << 6) | (imm & 0x3f), rs1, 0b001, rd, 0b0010011),
        "bexti" => i_type((0b010010 << 6) | (imm & 0x3f), rs1, 0b101, rd, 0b0010011),
        _ => panic!("i_enc: {name}"),
    }
}

fn shift_imm_enc(name: &str, sh: u32) -> u32 {
    match name {
        "slli" => i_type(sh as i64, 5, 0b001, 7, 0b0010011),
        "srli" => i_type(sh as i64, 5, 0b101, 7, 0b0010011),
        "srai" => i_type(((0b010000 << 6) | sh) as i64, 5, 0b101, 7, 0b0010011),
        "rori" => i_type(((0b011000 << 6) | sh) as i64, 5, 0b101, 7, 0b0010011),
        "slliw" => i_type(sh as i64, 5, 0b001, 7, 0b0011011),
        "srliw" => i_type(sh as i64, 5, 0b101, 7, 0b0011011),
        "sraiw" => i_type(((0b010000 << 6) | sh) as i64, 5, 0b101, 7, 0b0011011),
        "roriw" => i_type(((0b011000 << 6) | sh) as i64, 5, 0b101, 7, 0b0011011),
        "slli.uw" => i_type(((0b000010 << 6) | sh) as i64, 5, 0b001, 7, 0b0011011),
        _ => panic!("shift_imm_enc: {name}"),
    }
}

fn unary_enc(name: &str, rs1: u32) -> u32 {
    match name {
        "clz" => i_type((0b011000 << 6) | 0, rs1, 0b001, 7, 0b0010011),
        "ctz" => i_type((0b011000 << 6) | 1, rs1, 0b001, 7, 0b0010011),
        "cpop" => i_type((0b011000 << 6) | 2, rs1, 0b001, 7, 0b0010011),
        "clzw" => i_type((0b011000 << 6) | 0, rs1, 0b001, 7, 0b0011011),
        "ctzw" => i_type((0b011000 << 6) | 1, rs1, 0b001, 7, 0b0011011),
        "cpopw" => i_type((0b011000 << 6) | 2, rs1, 0b001, 7, 0b0011011),
        "sext.b" => i_type((0b011000 << 6) | 4, rs1, 0b001, 7, 0b0010011),
        "sext.h" => i_type((0b011000 << 6) | 5, rs1, 0b001, 7, 0b0010011),
        "orc.b" => i_type((0b001010 << 6) | 7, rs1, 0b101, 7, 0b0010011),
        "rev8" => i_type((0b0110101 << 5) | 0b11000, rs1, 0b101, 7, 0b0010011),
        "zext.h" => r_type(0b0000100, 0, rs1, 0b100, 7, 0b0111011),
        _ => panic!("unary_enc: {name}"),
    }
}

const BR_FORMS: &[(&str, u32)] = &[
    ("beq", 0b000),
    ("bne", 0b001),
    ("blt", 0b100),
    ("bge", 0b101),
    ("bltu", 0b110),
    ("bgeu", 0b111),
];

const LOAD_FORMS: &[(&str, u32)] = &[
    ("lb", 0b000),
    ("lh", 0b001),
    ("lw", 0b010),
    ("ld", 0b011),
    ("lbu", 0b100),
    ("lhu", 0b101),
    ("lwu", 0b110),
];

const STORE_FORMS: &[(&str, u32)] = &[("sb", 0b000), ("sh", 0b001), ("sw", 0b010), ("sd", 0b011)];

#[test]
fn sweep_r_forms_all_pairs() {
    let vals = rvals();
    let mut pairs = Vec::new();
    for a in &vals {
        for b in &vals {
            pairs.push((*a, *b));
        }
    }
    let input = pair_input(&pairs);
    assert!(input.len() <= IN_MAX as usize);
    for (name, op, f3, f7) in R_FORMS {
        let code = words(&two_op_loop(r_type(*f7, 6, 5, *f3, 7, *op)));
        let c = code_container(3, code);
        let run = run_two(&c, &input);
        assert_golden_ctx(&c, &input, &run, name, |g| {
            for (i, (a, b)) in pairs.iter().enumerate() {
                store_out_slot(g, &run.layout, i, ref_r(name, *a, *b));
            }
        });
    }
}

#[test]
fn sweep_i_forms_imm_classes() {
    let vals = rvals();
    let mut pairs = Vec::new();
    for a in &vals {
        for b in &vals {
            pairs.push((*a, *b));
        }
    }

    let input: Vec<u8> = pairs.iter().flat_map(|(a, _)| a.to_le_bytes()).collect();
    let imms: Vec<i64> = vec![
        0, 1, -1, 0x7ff, -0x800, 0x400, -0x400, 31, 32, 63, -63, -64, 0x155, -0x155,
    ];
    for name in I_FORMS {
        for imm in &imms {
            let code = words(&one_op_loop(i_enc(name, *imm)));
            let c = code_container(3, code);
            let run = run_two(&c, &input);
            assert_golden_ctx(&c, &input, &run, &format!("{name}/{imm}"), |g| {
                for (i, (a, _)) in pairs.iter().enumerate() {
                    store_out_slot(g, &run.layout, i, ref_i(name, *a, *imm));
                }
            });
        }
    }
}

#[test]
fn sweep_shift_imm_full_shamt() {
    let plan: Vec<(&str, Vec<u32>)> = vec![
        ("slli", (0..64).collect()),
        ("srli", (0..64).collect()),
        ("srai", (0..64).collect()),
        ("rori", (0..64).collect()),
        ("slli.uw", (0..64).collect()),
        ("slliw", (0..32).collect()),
        ("srliw", (0..32).collect()),
        ("sraiw", (0..32).collect()),
        ("roriw", (0..32).collect()),
    ];
    let vals: Vec<u64> = vec![
        0,
        1,
        0x7fff_ffff,
        0x8000_0000_0000_0000,
        0xffff_ffff_ffff_ffff,
        0xdead_beef_dead_beef,
        0x0123_4567_89ab_cdef,
        3,
    ];
    let pairs: Vec<(u64, u64)> = vals.iter().map(|v| (*v, 0)).collect();

    let input: Vec<u8> = pairs.iter().flat_map(|(a, _)| a.to_le_bytes()).collect();
    for (name, shamts) in &plan {
        for sh in shamts {
            let code = words(&one_op_loop(shift_imm_enc(name, *sh)));
            let c = code_container(3, code);
            let run = run_two(&c, &input);
            assert_golden_ctx(&c, &input, &run, &format!("{name}/{sh}"), |g| {
                for (i, (a, _)) in pairs.iter().enumerate() {
                    store_out_slot(g, &run.layout, i, ref_i(name, *a, *sh as i64));
                }
            });
        }
    }
}

#[test]
fn sweep_unary_forms() {
    let vals = rvals();
    let input: Vec<u8> = vals.iter().flat_map(|v| v.to_le_bytes()).collect();
    for name in [
        "clz", "ctz", "cpop", "clzw", "ctzw", "cpopw", "sext.b", "sext.h", "orc.b", "rev8",
        "zext.h",
    ] {
        let code = words(&one_op_loop(unary_enc(name, 5)));
        let c = code_container(3, code);
        let run = run_two(&c, &input);
        assert_golden_ctx(&c, &input, &run, name, |g| {
            for (i, a) in vals.iter().enumerate() {
                store_out_slot(g, &run.layout, i, ref_unary(name, *a));
            }
        });
    }
}

#[test]
fn sweep_lui_auipc() {
    let imms: Vec<u32> = vec![0, 1, 0x7ffff, 0x80000, 0xfffff, 0x12345, 0xabcde];
    for imm in &imms {
        let mut w = vec![
            i_type(0, 12, 0, 28, 0b0010011),
            u_type(*imm, 7, 0b0110111),
            s_type(0, 7, 28, 0b011, 0b0100011),
        ];
        w.extend(halt_seq());
        let c = code_container(3, words(&w));
        let run = run_two(&c, &[]);
        assert_golden(&c, &[], &run, |g| {
            store_out_slot(g, &run.layout, 0, ref_lui(*imm))
        });

        let mut w = vec![
            i_type(0, 12, 0, 28, 0b0010011),
            u_type(*imm, 7, 0b0010111),
            s_type(0, 7, 28, 0b011, 0b0100011),
        ];
        w.extend(halt_seq());
        let c = code_container(3, words(&w));
        let run = run_two(&c, &[]);
        let want = (container::CODE_BASE + 4).wrapping_add(ref_lui(*imm));
        assert_golden(&c, &[], &run, |g| store_out_slot(g, &run.layout, 0, want));
    }
}

#[test]
fn sweep_branches() {
    let vals: Vec<u64> = vec![
        0,
        1,
        2,
        3,
        7,
        8,
        63,
        64,
        0x7fff_ffff_ffff_ffff,
        0x8000_0000_0000_0000,
        0x8000_0000_0000_0001,
        0xffff_ffff_ffff_ffff,
        0xdead_beef_dead_beef,
        0x0123_4567_89ab_cdef,
        0xfedc_ba98_7654_3210,
        0x5555_5555_5555_5555,
        0xaaaa_aaaa_aaaa_aaaa,
    ];
    let mut pairs = Vec::new();
    for a in &vals {
        for b in &vals {
            pairs.push((*a, *b));
        }
    }
    let input = pair_input(&pairs);
    for (name, f3) in BR_FORMS {
        let code = words(&branch_loop(b_type(12, 6, 5, *f3)));
        let c = code_container(3, code);
        let run = run_two(&c, &input);
        assert_golden(&c, &input, &run, |g| {
            for (i, (a, b)) in pairs.iter().enumerate() {
                store_out_slot(g, &run.layout, i, ref_branch(name, *a, *b));
            }
        });
    }
}

#[test]
fn sweep_jal_jalr() {
    let code = words(&[
        i_type(0, 12, 0, 28, 0b0010011),
        j_type(8, 5),
        s_type(0, 0, 28, 0b011, 0b0100011),
        s_type(0, 5, 28, 0b011, 0b0100011),
        i_type(0, 0, 0, 17, 0b0010011),
        i_type(0, 0, 0, 10, 0b0010011),
        i_type(0, 0, 0, 11, 0b0010011),
        0x00000073,
        j_type(0, 0),
    ]);
    let c = code_container(3, code);
    let run = run_two(&c, &[]);
    assert_golden(&c, &[], &run, |g| {
        store_out_slot(g, &run.layout, 0, container::CODE_BASE + 8);
    });

    for imm in [12i64, 13] {
        let code = words(&[
            i_type(0, 12, 0, 28, 0b0010011),
            u_type(0, 5, 0b0010111),
            i_type(imm, 5, 0b000, 6, 0b1100111),
            s_type(0, 0, 28, 0b011, 0b0100011),
            s_type(0, 6, 28, 0b011, 0b0100011),
            i_type(0, 0, 0, 17, 0b0010011),
            i_type(0, 0, 0, 10, 0b0010011),
            i_type(0, 0, 0, 11, 0b0010011),
            0x00000073,
            j_type(0, 0),
        ]);
        let c = code_container(3, code);
        let run = run_two(&c, &[]);
        assert_golden(&c, &[], &run, |g| {
            store_out_slot(g, &run.layout, 0, container::CODE_BASE + 12);
        });
    }
}

fn data_pattern() -> Vec<u8> {
    (0..512u32)
        .map(|i| {
            if i % 9 == 0 {
                0xff
            } else if i % 7 == 0 {
                0x80
            } else {
                (i * 7 + 3) as u8
            }
        })
        .collect()
}

#[test]
fn sweep_loads() {
    let pattern = data_pattern();

    let mut input = Vec::new();
    let mut offs = Vec::new();
    for o in 0..=16usize {
        input.extend_from_slice(&((DATA_BASE as u64) + o as u64).to_le_bytes());
        offs.push(o);
    }
    for (name, f3) in LOAD_FORMS {
        let op = i_type(0, 5, *f3, 6, 0b0000011);
        let code = words(&load_kernel(op));
        let c = code_data_container(3, code, pattern.clone());
        let run = run_two(&c, &input);
        assert_golden(&c, &input, &run, |g| {
            for (i, o) in offs.iter().enumerate() {
                store_out_slot(g, &run.layout, i, ref_load(name, &pattern, *o));
            }
        });
    }
}

#[test]
fn sweep_stores() {
    let pattern = data_pattern();
    let mut input = Vec::new();
    let mut cases = Vec::new();
    let vals: Vec<u64> = vec![
        0,
        1,
        0x7f,
        0x80,
        0xff,
        0x1234_5678_9abc_def0,
        0x8000_0000_0000_0000,
        0xffff_ffff_ffff_ffff,
    ];
    for o in 0..=8usize {
        for v in &vals {
            input.extend_from_slice(&((DATA_BASE as u64) + o as u64).to_le_bytes());
            input.extend_from_slice(&v.to_le_bytes());
            cases.push((o, *v));
        }
    }
    for (name, f3) in STORE_FORMS {
        let op = s_type(0, 6, 5, *f3, 0b0100011);
        let code = words(&store_kernel(op));
        let c = code_data_container(3, code, pattern.clone());
        let run = run_two(&c, &input);
        assert_golden(&c, &input, &run, |g| {
            for (o, v) in &cases {
                ref_store(name, *v, g, DATA_BASE as usize + o);
            }
        });
    }
}

#[test]
fn sweep_ecall_a7_full() {
    for a7 in 0u64..=255 {
        let code = words(&[
            i_type(a7 as i64, 0, 0, 17, 0b0010011),
            i_type(0, 0, 0, 10, 0b0010011),
            i_type(0, 0, 0, 11, 0b0010011),
            0x00000073,
            j_type(0, 0),
        ]);
        let c = code_container(3, code);
        let run = run_two(&c, &[]);
        assert_eq!(run.ok, a7 == 0, "a7={a7}: success class wrong");
        if a7 > 0 {}
    }
}

#[test]
fn sweep_fence_pred_succ() {
    let mut cases = Vec::new();
    let mut code = vec![i_type(0, 12, 0, 28, 0b0010011)];
    for fm in 0..4u32 {
        for pred in 0..16u32 {
            for succ in 0..16u32 {
                let w =
                    ((fm & 0x7) << 28) | ((pred & 0xf) << 24) | ((succ & 0xf) << 20) | 0x0000000f;
                code.push(w);
                cases.push(fm * 256 + pred * 16 + succ);
            }
        }
    }
    assert_eq!(cases.len(), 4 * 16 * 16);
    code.extend(halt_seq());
    let c = code_container(3, words(&code));
    let run = run_two(&c, &[]);
    assert_golden(&c, &[], &run, |_g| {});
}

#[test]
fn sweep_x0_and_register_fields() {
    let a: u64 = 0x0123_4567_89ab_cdef;
    let b: u64 = 0xfedc_ba98_7654_3210;

    let combos: Vec<(u32, u32, u32)> = vec![
        (0, 5, 6),
        (7, 0, 6),
        (7, 5, 0),
        (1, 8, 15),
        (16, 31, 8),
        (31, 16, 9),
        (8, 1, 16),
        (15, 31, 1),
    ];
    for (name, op, f3, f7) in R_FORMS {
        let mut code = vec![i_type(0, 12, 0, 28, 0b0010011)];
        let mut expected = Vec::new();
        let mut slot = 0usize;
        for (rd, rs1, rs2) in &combos {
            let mut pre = Vec::new();

            let scratch = [30u32, 27, 26, 25, 24, 23]
                .into_iter()
                .find(|c| c != rd && c != rs1 && c != rs2)
                .unwrap();
            if *rs1 != 0 {
                pre.extend(li64_with(*rs1, a, scratch));
            }
            if *rs2 != 0 && rs2 != rs1 {
                pre.extend(li64_with(*rs2, b, scratch));
            }
            code.extend(pre);
            code.push(r_type(*f7, *rs2, *rs1, *f3, *rd, *op));
            if *rd != 0 {
                code.push(s_type(0, *rd, 28, 0b011, 0b0100011));
                let va = if *rs1 == 0 { 0 } else { a };
                let vb = if *rs2 == 0 { 0 } else { b };
                expected.push(ref_r(name, va, vb));
                code.push(i_type(8, 28, 0, 28, 0b0010011));
                slot += 1;
            }
        }
        code.extend(halt_seq());
        let c = code_container(3, words(&code));
        let run = run_two(&c, &[]);
        assert_golden(&c, &[], &run, |g| {
            for (i, want) in expected.iter().enumerate() {
                store_out_slot(g, &run.layout, i, *want);
            }
        });
    }

    for name in I_FORMS {
        let mut code = vec![i_type(0, 12, 0, 28, 0b0010011)];
        let mut expected = Vec::new();
        for (rs1, rd) in [(0u32, 7u32), (5, 0), (5, 7), (16, 31), (31, 16)] {
            if rs1 != 0 {
                code.extend(li64(rs1, a));
            }
            code.push(i_enc_rr(name, 0x155, rs1, rd));
            if rd != 0 {
                code.push(s_type(0, rd, 28, 0b011, 0b0100011));
                expected.push(ref_i(name, if rs1 == 0 { 0 } else { a }, 0x155));
                code.push(i_type(8, 28, 0, 28, 0b0010011));
            }
        }
        code.extend(halt_seq());
        let c = code_container(3, words(&code));
        let run = run_two(&c, &[]);
        assert_golden(&c, &[], &run, |g| {
            for (i, want) in expected.iter().enumerate() {
                store_out_slot(g, &run.layout, i, *want);
            }
        });
    }
}

fn c_case_prelude() -> Vec<u32> {
    vec![i_type(0, 12, 0, 28, 0b0010011)]
}

fn push_half(code: &mut Vec<u32>, h: u16) {
    code.push((0x0001u32 << 16) | (h as u32));
}

#[test]
fn sweep_c_addi4spn_full_imm_field() {
    let mut code = c_case_prelude();
    let mut expected = Vec::new();
    for field in 0..256u32 {
        if field == 0 {
            continue;
        }
        for d in [0u32, 1, 5] {
            push_half(&mut code, c_addi4spn(d, field));
            code.push(s_type(0, 8 + d, 28, 0b011, 0b0100011));
            expected.push(0u64);
            code.push(i_type(8, 28, 0, 28, 0b0010011));
        }
    }
    code.extend(halt_seq());
    let c = code_container(3, words(&code));
    let run = run_two(&c, &[]);
    let n = expected.len();
    assert_golden(&c, &[], &run, |g| {
        let mut i = 0usize;
        for field in 0..256u32 {
            if field == 0 {
                continue;
            }
            for d in [0u32, 1, 5] {
                let want = (run.layout.stack_top as i64 + c_addi4spn_imm(field)) as u64;
                store_out_slot(g, &run.layout, i, want);
                i += 1;
            }
        }
        assert_eq!(i, n);
    });
}

#[test]
fn sweep_c_arith_imm_fields() {
    let a: u64 = 0x0123_4567_89ab_cdef;
    let mut code = c_case_prelude();
    for imm6 in -32i64..=31 {
        code.extend(li64(8, a));
        push_half(&mut code, c_imm6(0b000, 8, imm6));
        code.push(s_type(0, 8, 28, 0b011, 0b0100011));
        code.push(i_type(8, 28, 0, 28, 0b0010011));

        push_half(&mut code, c_imm6(0b010, 9, imm6));
        code.push(s_type(0, 9, 28, 0b011, 0b0100011));
        code.push(i_type(8, 28, 0, 28, 0b0010011));

        code.extend(li64(10, a));
        push_half(&mut code, c_imm6(0b001, 10, imm6));
        code.push(s_type(0, 10, 28, 0b011, 0b0100011));
        code.push(i_type(8, 28, 0, 28, 0b0010011));
    }

    for field in -32i64..=31 {
        if field == 0 {
            continue;
        }
        code.extend(li64(11, a));
        push_half(&mut code, c_imm6(0b011, 11, field));
        code.push(s_type(0, 11, 28, 0b011, 0b0100011));
        code.push(i_type(8, 28, 0, 28, 0b0010011));
    }

    code.push(i_type(0, 2, 0, 9, 0b0010011));
    for code_bits in 0..64u32 {
        let Some(k) = c_addi16sp_from_bits(code_bits) else {
            continue;
        };
        push_half(&mut code, c_addi16sp(k));
        code.push(s_type(0, 2, 28, 0b011, 0b0100011));
        code.push(i_type(0, 9, 0, 2, 0b0010011));
        code.push(i_type(8, 28, 0, 28, 0b0010011));
    }

    for sh in 0..64u32 {
        code.extend(li64(12, a));
        push_half(&mut code, c_slli(12, sh));
        code.push(s_type(0, 12, 28, 0b011, 0b0100011));
        code.push(i_type(8, 28, 0, 28, 0b0010011));
        code.extend(li64(12, a));
        push_half(&mut code, c_shift_q1(0b01, 4, sh));
        code.push(s_type(0, 12, 28, 0b011, 0b0100011));
        code.push(i_type(8, 28, 0, 28, 0b0010011));
    }
    for imm6 in -32i64..=31 {
        code.extend(li64(12, a));
        push_half(&mut code, c_andi(4, imm6));
        code.push(s_type(0, 12, 28, 0b011, 0b0100011));
        code.push(i_type(8, 28, 0, 28, 0b0010011));
    }
    code.extend(halt_seq());
    let c = code_container(3, words(&code));
    let run = run_two(&c, &[]);
    assert_golden(&c, &[], &run, |g| {
        let mut i = 0usize;
        for imm6 in -32i64..=31 {
            let want = a.wrapping_add(imm6 as u64);
            store_out_slot(g, &run.layout, i, want);
            i += 1;

            store_out_slot(g, &run.layout, i, imm6 as u64);
            i += 1;

            store_out_slot(g, &run.layout, i, sx32_of(a.wrapping_add(imm6 as u64)));
            i += 1;
        }
        for field in -32i64..=31 {
            if field == 0 {
                continue;
            }

            let v = (((field as u64) & 0x3f) << 12) as u64;
            let want = (((v << 46) as i64) >> 46) as u64;
            store_out_slot(g, &run.layout, i, want);
            i += 1;
        }
        let sp = run.layout.stack_top;
        for code_bits in 0..64u32 {
            let Some(k) = c_addi16sp_from_bits(code_bits) else {
                continue;
            };
            let want = (sp as i64 + k) as u64;
            store_out_slot(g, &run.layout, i, want);
            i += 1;
        }
        for sh in 0..64u32 {
            store_out_slot(g, &run.layout, i, a.wrapping_shl(sh));
            i += 1;
            store_out_slot(g, &run.layout, i, ((a as i64).wrapping_shr(sh)) as u64);
            i += 1;
        }
        for imm6 in -32i64..=31 {
            store_out_slot(g, &run.layout, i, a & (imm6 as u64));
            i += 1;
        }
    });
}

fn sx32_of(v: u64) -> u64 {
    v as u32 as i32 as i64 as u64
}

#[test]
fn sweep_c_reg_reg_ops() {
    let pairs: Vec<(u64, u64)> = vec![
        (0x0123_4567_89ab_cdef, 0xfedc_ba98_7654_3210),
        (7, 3),
        (0, 5),
        (0xffff_ffff_ffff_ffff, 0x8000_0000_0000_0000),
    ];
    let forms: Vec<(&str, u32, u32)> = vec![
        ("sub", 0, 0b00),
        ("xor", 0, 0b01),
        ("or", 0, 0b10),
        ("and", 0, 0b11),
        ("subw", 1, 0b00),
        ("addw", 1, 0b01),
    ];
    let mut code = c_case_prelude();
    for (a, b) in &pairs {
        for (name, b12, f2) in &forms {
            for rd3 in 0..8u32 {
                for rs3 in 0..8u32 {
                    code.extend(li64(8 + rd3, *a));
                    if 8 + rs3 != 8 + rd3 {
                        code.extend(li64(8 + rs3, *b));
                    }
                    push_half(&mut code, c_reg_op(*b12, rd3, *f2, rs3));
                    code.push(s_type(0, 8 + rd3, 28, 0b011, 0b0100011));
                    code.push(i_type(8, 28, 0, 28, 0b0010011));
                }
            }
        }
    }
    code.extend(halt_seq());
    let c = code_container(3, words(&code));
    let run = run_two(&c, &[]);
    assert_golden(&c, &[], &run, |g| {
        let mut i = 0usize;
        for (a, b) in &pairs {
            for (name, _, _) in &forms {
                for rd3 in 0..8u32 {
                    for rs3 in 0..8u32 {
                        let bb = if 8 + rs3 == 8 + rd3 { *a } else { *b };
                        store_out_slot(g, &run.layout, i, ref_r(name, *a, bb));
                        i += 1;
                    }
                }
            }
        }
    });
}

#[test]
fn sweep_c_mv_add_jr_jalr() {
    let a: u64 = 0x0123_4567_89ab_cdef;
    let b: u64 = 0x0000_00ff_00ff_00ff;
    let mut code = c_case_prelude();
    let mut expected: Vec<u64> = Vec::new();

    let regs: [u32; 8] = [8, 9, 10, 11, 12, 13, 14, 15];
    for b12 in 0..2u32 {
        for &rd5 in &regs {
            for &rs5 in &regs {
                if rd5 == rs5 {
                    continue;
                }
                code.extend(li64(rd5, a));
                code.extend(li64(rs5, b));
                push_half(&mut code, c_mv_add(b12, rd5, rs5));
                code.push(s_type(0, rd5, 28, 0b011, 0b0100011));
                code.push(i_type(8, 28, 0, 28, 0b0010011));
                expected.push(if b12 == 0 { b } else { a.wrapping_add(b) });
            }
        }
    }

    push_half(&mut code, c_jal(8));
    code.push(s_type(0, 0, 28, 0b011, 0b0100011));
    code.push(i_type(1, 0, 0, 29, 0b0010011));
    code.push(s_type(0, 29, 28, 0b011, 0b0100011));
    code.push(i_type(8, 28, 0, 28, 0b0010011));
    expected.push(1);

    let k = code.len() as u64 * 4;
    code.push(u_type(0, 9, 0b0010111));
    code.push(i_type(16, 9, 0, 9, 0b0010011));
    push_half(&mut code, c_jr_jalr(0, 9));
    code.push(s_type(0, 0, 28, 0b011, 0b0100011));
    code.push(s_type(0, 29, 28, 0b011, 0b0100011));
    code.push(i_type(8, 28, 0, 28, 0b0010011));
    let _ = k;
    expected.push(1);

    let j = code.len() as u64 * 4;
    code.push(u_type(0, 9, 0b0010111));
    code.push(i_type(16, 9, 0, 9, 0b0010011));
    push_half(&mut code, c_jr_jalr(1, 9));
    code.push(s_type(0, 0, 28, 0b011, 0b0100011));
    code.push(s_type(0, 1, 28, 0b011, 0b0100011));
    code.push(i_type(8, 28, 0, 28, 0b0010011));
    expected.push(container::CODE_BASE + j + 8 + 2);

    push_half(&mut code, 0x0001);
    code.push(s_type(0, 29, 28, 0b011, 0b0100011));
    code.push(i_type(8, 28, 0, 28, 0b0010011));
    expected.push(1);
    code.extend(halt_seq());
    let c = code_container(3, words(&code));
    let run = run_two(&c, &[]);
    assert_golden(&c, &[], &run, |g| {
        for (i, want) in expected.iter().enumerate() {
            store_out_slot(g, &run.layout, i, *want);
        }
    });
}

#[test]
fn sweep_c_branch_forms() {
    let vals: Vec<u64> = vec![
        0,
        1,
        7,
        0xffff_ffff_ffff_ffff,
        0x8000_0000_0000_0000,
        0x7fff_ffff_ffff_ffff,
        0x0123_4567_89ab_cdef,
        0xfedc_ba98_7654_3210,
    ];
    let mut code = c_case_prelude();
    let mut expected = Vec::new();
    for (f3, name) in [(0b110u32, "beq"), (0b111u32, "bnez")] {
        for v in &vals {
            code.extend(li64(9, *v));

            push_half(&mut code, c_branch(f3, 1, 12));
            code.push(s_type(0, 0, 28, 0b011, 0b0100011));
            code.push(j_type(12, 0));
            code.push(i_type(1, 0, 0, 29, 0b0010011));
            code.push(s_type(0, 29, 28, 0b011, 0b0100011));
            code.push(i_type(8, 28, 0, 28, 0b0010011));
            let taken = if name == "beq" { *v == 0 } else { *v != 0 };
            expected.push(taken as u64);
        }
    }
    code.extend(halt_seq());
    let c = code_container(3, words(&code));
    let run = run_two(&c, &[]);
    assert_golden(&c, &[], &run, |g| {
        for (i, want) in expected.iter().enumerate() {
            store_out_slot(g, &run.layout, i, *want);
        }
    });
}

#[test]
fn sweep_c_load_store_offsets() {
    let pattern = data_pattern();

    for base_off in [0u64, 1] {
        let mut code = c_case_prelude();
        code.extend(li64(9, DATA_BASE as u64 + base_off));
        let mut load_cases = Vec::new();
        for v in 0..32u32 {
            push_half(&mut code, c_lw_sw(0b010, 0, 1, v));
            code.push(s_type(0, 8, 28, 0b011, 0b0100011));
            code.push(i_type(8, 28, 0, 28, 0b0010011));
            load_cases.push(("lw", (v * 4) as usize));
        }
        for v in 0..32u32 {
            push_half(&mut code, c_ld_sd(0b011, 0, 1, v));
            code.push(s_type(0, 8, 28, 0b011, 0b0100011));
            code.push(i_type(8, 28, 0, 28, 0b0010011));
            load_cases.push(("ld", (v * 8) as usize));
        }

        let val: u64 = 0x1234_5678_9abc_def0;
        code.extend(li64(8, val));
        let mut store_cases = Vec::new();
        for v in 0..32u32 {
            push_half(&mut code, c_lw_sw(0b110, 0, 1, v));
            store_cases.push(("sw", (v * 4) as usize));
        }
        for v in 0..32u32 {
            push_half(&mut code, c_ld_sd(0b111, 0, 1, v));
            store_cases.push(("sd", (v * 8) as usize));
        }
        code.extend(halt_seq());
        let c = code_data_container(3, words(&code), pattern.clone());
        let run = run_two(&c, &[]);
        assert_golden(&c, &[], &run, |g| {
            for (i, (form, off)) in load_cases.iter().enumerate() {
                let rel = base_off as usize + off;
                store_out_slot(g, &run.layout, i, ref_load(form, &pattern, rel));
            }
            let n = load_cases.len();
            for (j, (form, off)) in store_cases.iter().enumerate() {
                let rel = base_off as usize + off;
                ref_store(form, val, g, DATA_BASE as usize + rel);
                let _ = j;
                let _ = n;
            }
        });
    }
}

#[test]
fn sweep_c_sp_load_store_offsets() {
    let pattern = vec![0u8; 2048];
    let mut code = c_case_prelude();
    code.extend(li64(9, DATA_BASE as u64 + 512));
    code.push(i_type(0, 9, 0, 2, 0b0010011));
    let fill: u64 = 0xa5a5_5aa5_a55a_5aa5;

    for v in 0..64u32 {
        code.extend(li64(8, fill));
        code.push(s_type((v * 8) as i64, 8, 9, 0b011, 0b0100011));
    }
    let v10: u64 = 0x00f1_f2f3_f4f5_f6f7;
    code.extend(li64(10, v10));

    for v in 0..64u32 {
        push_half(&mut code, c_swsp(10, v));
    }

    for v in 0..64u32 {
        push_half(&mut code, c_sdsp(10, v));
    }

    code.push(i_type(0, 9, 0, 2, 0b0010011));
    for v in 0..64u32 {
        push_half(&mut code, c_lwsp(8, v));
        code.push(s_type(0, 8, 28, 0b011, 0b0100011));
        code.push(i_type(8, 28, 0, 28, 0b0010011));
    }
    for v in 0..64u32 {
        push_half(&mut code, c_ldsp(8, v));
        code.push(s_type(0, 8, 28, 0b011, 0b0100011));
        code.push(i_type(8, 28, 0, 28, 0b0010011));
    }
    code.extend(halt_seq());
    let c = code_data_container(3, words(&code), pattern);
    let run = run_two(&c, &[]);
    assert_golden(&c, &[], &run, |g| {
        let base = DATA_BASE as usize + 512;

        for v in 0..64usize {
            g[base + v * 4..base + v * 4 + 4].copy_from_slice(&(v10 as u32).to_le_bytes());
        }

        for v in 0..64usize {
            g[base + v * 8..base + v * 8 + 8].copy_from_slice(&v10.to_le_bytes());
        }

        let mut i = 0usize;
        for v in 0..64usize {
            let mut b = [0u8; 4];
            b.copy_from_slice(&g[base + v * 4..base + v * 4 + 4]);
            store_out_slot(g, &run.layout, i, sx32_of(u32::from_le_bytes(b) as u64));
            i += 1;
        }
        for v in 0..64usize {
            let mut b = [0u8; 8];
            b.copy_from_slice(&g[base + v * 8..base + v * 8 + 8]);
            store_out_slot(g, &run.layout, i, u64::from_le_bytes(b));
            i += 1;
        }
    });
}

#[test]
fn sweep16_decode_full() {
    use super::golden::{DecodeKind16, golden16_kind};
    let mut failures: Vec<String> = Vec::new();
    let mut policy: Vec<String> = Vec::new();
    for h in 0u16..=u16::MAX {
        if h & 0b11 == 0b11 {
            continue;
        }
        let mut code = [0u8; 8];
        code[0..2].copy_from_slice(&h.to_le_bytes());
        for profile in [0u8, 2, 3] {
            let vm = decode::decode_at(&code, 0, profile);
            let vm_is_trap = matches!(&vm, Ok((Inst::Trap, _)));
            let vm_name = match &vm {
                Ok((inst, len)) if !vm_is_trap => {
                    assert_eq!(*len, 2, "{h:#06x}: compressed must decode len 2");
                    Some(*inst)
                }
                _ => None,
            };
            let gold = if profile_has_compressed(profile) {
                golden16_kind(h)
            } else {
                DecodeKind16::Invalid
            };
            let tag = format!("{h:#06x} p{profile}");
            match (vm_name, vm_is_trap, gold) {
                (Some(inst), _, DecodeKind16::Form(name)) => {
                    let vm_name = c_name(h);
                    if vm_name != name {
                        failures.push(format!(
                            "{tag}: vm form {vm_name} ({inst:?}) vs spec {name}"
                        ));
                    }
                }
                (Some(inst), _, DecodeKind16::Trap) | (Some(inst), _, DecodeKind16::Invalid) => {
                    failures.push(format!(
                        "{tag}: vm executes a form ({inst:?}) the spec does not define"
                    ));
                }

                (None, true, DecodeKind16::Trap) | (None, true, DecodeKind16::Invalid) => {}
                (None, true, DecodeKind16::Form(name)) => {
                    failures.push(format!("{tag}: vm traps on spec form {name}"));
                }

                (None, false, DecodeKind16::Invalid) => {}
                (None, false, DecodeKind16::Trap) => {
                    failures.push(format!(
                        "{tag}: vm rejects an encoding whose spec semantics is a trap"
                    ));
                }
                (None, false, DecodeKind16::Form(name)) => {
                    policy.push(format!("{tag}: spec-valid {name} refused at admission"));
                }
                _ => unreachable!(),
            }
            if failures.len() > 32 {
                break;
            }
        }
        if failures.len() > 32 {
            break;
        }
    }

    let mut classes: std::collections::BTreeMap<&str, usize> = Default::default();
    for p in &policy {
        let form = p
            .split("spec-valid ")
            .nth(1)
            .unwrap_or("?")
            .split(' ')
            .next()
            .unwrap_or("?");
        *classes.entry(form).or_default() += 1;
    }
    eprintln!(
        "C decode sweep: {} admission-policy refusals (spec-valid HINT/edge encodings), classes {classes:?}",
        policy.len()
    );
    assert!(
        failures.is_empty(),
        "C decode sweep failures ({}):\n{}",
        failures.len(),
        failures.join("\n")
    );
}

#[test]
#[ignore = "release-only: full 2^32 decode sweep — cargo test --release -- --ignored sweep32"]
fn sweep32_decode_full() {
    let mism = std::sync::Mutex::new(Vec::<String>::new());
    const WORKERS: u64 = 16;
    std::thread::scope(|s| {
        for w in 0..WORKERS {
            let mism = &mism;
            s.spawn(move || {
                let mut code = [0u8; 8];
                let lo = w << 28;
                let hi = lo + (1 << 28);
                for w32 in lo..hi {
                    let word = w32 as u32;

                    if word & 0b11 != 0b11 {
                        continue;
                    }
                    code[0..4].copy_from_slice(&word.to_le_bytes());
                    for profile in [0u8, 3u8] {
                        let vm_ok = decode::decode_at(&code, 0, profile).is_ok();
                        let gold = golden32(word).filter(|n| profile_admits32(n, profile));
                        if vm_ok != gold.is_some() {
                            let mut m = mism.lock().unwrap();
                            if m.len() < 32 {
                                m.push(format!(
                                    "{word:#010x} p{profile}: vm_ok={vm_ok} golden={gold:?}"
                                ));
                            }
                        }
                    }
                }
            });
        }
    });
    let m = mism.into_inner().unwrap();
    assert!(
        m.is_empty(),
        "32-bit decode sweep mismatches ({} shown):\n{}",
        m.len(),
        m.join("\n")
    );
}

fn profile_admits32(name: &str, profile: u8) -> bool {
    const B_FORMS: &[&str] = &[
        "add.uw",
        "sh1add",
        "sh2add",
        "sh3add",
        "sh1add.uw",
        "sh2add.uw",
        "sh3add.uw",
        "slli.uw",
        "andn",
        "orn",
        "xnor",
        "rol",
        "ror",
        "rolw",
        "rorw",
        "min",
        "minu",
        "max",
        "maxu",
        "clz",
        "ctz",
        "cpop",
        "sext.b",
        "sext.h",
        "zext.h",
        "orc.b",
        "rev8",
        "clzw",
        "ctzw",
        "cpopw",
        "rori",
        "roriw",
        "bset",
        "bclr",
        "binv",
        "bext",
        "bseti",
        "bclri",
        "binvi",
        "bexti",
        "clmul",
        "clmulh",
        "clmulr",
    ];
    if B_FORMS.contains(&name) {
        return profile & 1 != 0;
    }
    true
}
