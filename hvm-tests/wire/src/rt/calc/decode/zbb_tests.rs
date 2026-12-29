use super::*;

fn r_word(f7: u32, f3: u32, rd: u8, rs1: u8, rs2: u8, opcode: u32) -> u32 {
    (f7 << 25)
        | ((rs2 as u32) << 20)
        | ((rs1 as u32) << 15)
        | (f3 << 12)
        | ((rd as u32) << 7)
        | opcode
}
fn sh_word(f6: u32, f3: u32, rd: u8, rs1: u8, shamt: u32, opcode: u32) -> u32 {
    (f6 << 26) | (shamt << 20) | ((rs1 as u32) << 15) | (f3 << 12) | ((rd as u32) << 7) | opcode
}

fn dec(w: u32) -> Inst {
    decode_32(w).unwrap().0
}

#[test]
fn zbb_register_ops_decode() {
    let op = 0b0110011u32;
    for (f7, f3, want) in [
        (0b0100000u32, 0b100u32, RegAluOp::Xnor),
        (0b0100000, 0b110, RegAluOp::Orn),
        (0b0100000, 0b111, RegAluOp::Andn),
        (0b0110000, 0b001, RegAluOp::Rol),
        (0b0110000, 0b101, RegAluOp::Ror),
        (0b0000101, 0b001, RegAluOp::Clmul),
        (0b0000101, 0b010, RegAluOp::Clmulr),
        (0b0000101, 0b011, RegAluOp::Clmulh),
        (0b0000101, 0b100, RegAluOp::Min),
        (0b0000101, 0b101, RegAluOp::Minu),
        (0b0000101, 0b110, RegAluOp::Max),
        (0b0000101, 0b111, RegAluOp::Maxu),
        (0b0010000, 0b010, RegAluOp::Sh1add),
        (0b0010000, 0b100, RegAluOp::Sh2add),
        (0b0010000, 0b110, RegAluOp::Sh3add),
        (0b0100100, 0b001, RegAluOp::Bclr),
        (0b0100100, 0b101, RegAluOp::Bext),
        (0b0010100, 0b001, RegAluOp::Bset),
        (0b0110100, 0b001, RegAluOp::Binv),
    ] {
        assert_eq!(
            dec(r_word(f7, f3, 3, 4, 5, op)),
            Inst::RegAlu {
                op: want,
                rd: 3,
                rs1: 4,
                rs2: 5
            },
            "f7={f7:07b} f3={f3:03b}"
        );
    }
    // OP-32 W forms.
    for (f7, f3, want) in [
        (0b0000100u32, 0b000u32, RegAluOp::Adduw),
        (0b0110000, 0b001, RegAluOp::Rolw),
        (0b0110000, 0b101, RegAluOp::Rorw),
        (0b0010000, 0b010, RegAluOp::Sh1adduw),
        (0b0010000, 0b100, RegAluOp::Sh2adduw),
        (0b0010000, 0b110, RegAluOp::Sh3adduw),
    ] {
        assert_eq!(
            dec(r_word(f7, f3, 3, 4, 5, 0b0111011)),
            Inst::RegAlu {
                op: want,
                rd: 3,
                rs1: 4,
                rs2: 5
            },
            "op32 f7={f7:07b} f3={f3:03b}"
        );
    }
}

#[test]
fn zexth_lives_in_op32_on_rv64() {
    // RV64 form (OP-32): the only legal encoding (llvm-mc-verified).
    let w = r_word(0b0000100, 0b100, 3, 4, 0, 0b0111011);
    assert_eq!(
        dec(w),
        Inst::UnAlu {
            op: UnAluOp::Zexth,
            rd: 3,
            rs1: 4
        }
    );
    // rs2 != 0 stays reserved.
    let w_bad = r_word(0b0000100, 0b100, 3, 4, 1, 0b0111011);
    assert!(decode_32(w_bad).is_err());
    // The RV32-only OP form is illegal on RV64.
    let w_rv32 = r_word(0b0000100, 0b100, 3, 4, 0, 0b0110011);
    assert!(decode_32(w_rv32).is_err());
}

#[test]
fn slliw_imm_high_bits_must_be_zero() {
    // legal: slliw x28, x5, 8 (funct7 = 0, 5-bit shamt)
    let legal = sh_word(0b000000, 0b001, 28, 5, 8, 0b0011011);
    assert!(matches!(
        dec(legal),
        Inst::ShiftImm {
            word: true,
            shamt: 8,
            ..
        }
    ));
    // bit 25 set (imm[11:5] != 0): reserved on RV64 -> rejected.
    let reserved = legal | (1 << 25);
    assert!(decode_32(reserved).is_err());
}

#[test]
fn zbb_unary_and_imm_ops_decode() {
    let op_imm = 0b0010011u32;
    // clz/ctz/cpop/sext.b/sext.h via the rs2 selector.
    for (rs2, want) in [
        (0u32, UnAluOp::Clz),
        (1, UnAluOp::Ctz),
        (2, UnAluOp::Cpop),
        (4, UnAluOp::Sextb),
        (5, UnAluOp::Sexth),
    ] {
        let w = r_word(0b0110000, 0b001, 3, 4, rs2 as u8, op_imm);
        assert_eq!(
            dec(w),
            Inst::UnAlu {
                op: want,
                rd: 3,
                rs1: 4
            }
        );
    }
    // orc.b / rev8 fixed-encoding unaries.
    assert_eq!(
        dec(r_word(0b0010100, 0b101, 3, 4, 0b00111, op_imm)),
        Inst::UnAlu {
            op: UnAluOp::Orcb,
            rd: 3,
            rs1: 4
        }
    );
    assert_eq!(
        dec(r_word(0b0110101, 0b101, 3, 4, 0b11000, op_imm)),
        Inst::UnAlu {
            op: UnAluOp::Rev8,
            rd: 3,
            rs1: 4
        }
    );
    // bseti/bclri/binvi/bexti (6-bit shamt includes bit 25).
    for (f6, want) in [
        (0b001010u32, BitImmOp::Set),
        (0b010010, BitImmOp::Clr),
        (0b011010, BitImmOp::Inv),
    ] {
        let w = sh_word(f6, 0b001, 3, 4, 0b10_0001, op_imm);
        assert_eq!(
            dec(w),
            Inst::BitImm {
                op: want,
                rd: 3,
                rs1: 4,
                shamt: 33
            }
        );
    }
    assert_eq!(
        dec(sh_word(0b010010, 0b101, 3, 4, 33, op_imm)),
        Inst::BitImm {
            op: BitImmOp::Ext,
            rd: 3,
            rs1: 4,
            shamt: 33
        }
    );
    // rori (6-bit) / roriw (5-bit).
    assert_eq!(
        dec(sh_word(0b011000, 0b101, 3, 4, 33, op_imm)),
        Inst::ShiftImm {
            kind: ShiftKind::Ror,
            rd: 3,
            rs1: 4,
            shamt: 33,
            word: false
        }
    );
    assert_eq!(
        dec(r_word(0b0110000, 0b101, 3, 4, 0, 0b0011011)),
        Inst::ShiftImm {
            kind: ShiftKind::Ror,
            rd: 3,
            rs1: 4,
            shamt: 0,
            word: true
        }
    );
    // clzw/ctzw/cpopw and slli.uw.
    for (rs2, want) in [
        (0u32, UnAluOp::Clzw),
        (1, UnAluOp::Ctzw),
        (2, UnAluOp::Cpopw),
    ] {
        let w = r_word(0b0110000, 0b001, 3, 4, rs2 as u8, 0b0011011);
        assert_eq!(
            dec(w),
            Inst::UnAlu {
                op: want,
                rd: 3,
                rs1: 4
            }
        );
    }
    assert_eq!(
        dec(sh_word(0b000010, 0b001, 3, 4, 33, 0b0011011)),
        Inst::Slliuw {
            rd: 3,
            rs1: 4,
            shamt: 33
        }
    );
}

#[test]
fn fence_decodes_but_fence_i_rejected() {
    assert_eq!(dec(0x0FF0_000F), Inst::Fence);
    // fence.i: funct3 = 1 (Zifencei) stays outside the whitelist.
    assert!(decode_32(0x0000_100F).is_err());
}

#[test]
fn reserved_zbb_selectors_rejected() {
    // clz table with rs2 = 3 (reserved).
    assert!(decode_32(r_word(0b0110000, 0b001, 3, 4, 3, 0b0010011)).is_err());
    // clz table with funct7 bit 25 set (reserved).
    assert!(decode_32(r_word(0b0110001, 0b001, 3, 4, 0, 0b0010011)).is_err());
}
