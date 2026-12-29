#[cfg(test)]
mod zbb_semantics_tests {
    use super::*;

    #[test]
    fn rotate_ops_match_rust_reference() {
        let a = 0x1000_0000_0000_0008u64;
        assert_eq!(reg_alu_test(RegAluOp::Rol, a, 4), a.rotate_left(4));
        assert_eq!(reg_alu_test(RegAluOp::Ror, a, 4), a.rotate_right(4));
        assert_eq!(reg_alu_test(RegAluOp::Rol, a, 0), a);
        assert_eq!(reg_alu_test(RegAluOp::Ror, a, 64), a); // 64 & 63 == 0
        let w = 0xFFFF_FFF0_8000_0001u64;
        assert_eq!(
            reg_alu_test(RegAluOp::Rolw, w, 4),
            ((w as u32).rotate_left(4)) as u32 as i32 as i64 as u64
        );
        assert_eq!(
            reg_alu_test(RegAluOp::Rorw, w, 37),
            ((w as u32).rotate_right(37 & 31)) as u32 as i32 as i64 as u64
        );
    }

    #[test]
    fn logic_and_minmax_ops() {
        let a = 0xF0F0_AAAA_0000_1234u64;
        let b = 0x0FF0_5555_FFFF_DCBAu64;
        assert_eq!(reg_alu_test(RegAluOp::Andn, a, b), a & !b);
        assert_eq!(reg_alu_test(RegAluOp::Orn, a, b), a | !b);
        assert_eq!(reg_alu_test(RegAluOp::Xnor, a, b), !(a ^ b));
        assert_eq!(reg_alu_test(RegAluOp::Min, u64::MAX, 1), u64::MAX); // -1 < 1
        assert_eq!(reg_alu_test(RegAluOp::Minu, u64::MAX, 1), 1);
        assert_eq!(reg_alu_test(RegAluOp::Max, u64::MAX, 1), 1);
        assert_eq!(reg_alu_test(RegAluOp::Maxu, u64::MAX, 1), u64::MAX);
        assert_eq!(reg_alu_test(RegAluOp::Adduw, 0xFFFF_0000_0000_0005, 3), 8);
        assert_eq!(reg_alu_test(RegAluOp::Sh1add, 3, 5), 11);
        assert_eq!(
            reg_alu_test(RegAluOp::Sh3adduw, 0xFFFF_FFFF, 1),
            34_359_738_361
        );
    }

    #[test]
    fn single_bit_ops() {
        let a = 0x8000_0000_0000_0000u64;
        assert_eq!(reg_alu_test(RegAluOp::Bset, 0, 63), 1u64 << 63);
        assert_eq!(reg_alu_test(RegAluOp::Bclr, a, 63), 0);
        assert_eq!(reg_alu_test(RegAluOp::Binv, a, 63), 0);
        assert_eq!(reg_alu_test(RegAluOp::Bext, a, 63), 1);
        assert_eq!(reg_alu_test(RegAluOp::Bext, a, 0), 0);
        // Shift amounts mask to 63.
        assert_eq!(reg_alu_test(RegAluOp::Bset, 0, 64), 1); // 64 & 63 == 0
    }

    #[test]
    fn clmul_family_matches_reference() {
        // clmul(0b1011, 0b1101) = 0b1111111: (x^3+x+1)(x^3+x^2+1) over GF(2).
        assert_eq!(reg_alu_test(RegAluOp::Clmul, 0b1011, 0b1101), 0b1111111);
        let (a, b) = (0xDEAD_BEEF_CAFE_F00Du64, 0x1234_5678_9ABC_DEF0u64);
        let p = clmul128(a, b);
        assert_eq!(reg_alu_test(RegAluOp::Clmul, a, b), p as u64);
        assert_eq!(reg_alu_test(RegAluOp::Clmulh, a, b), (p >> 64) as u64);
        assert_eq!(reg_alu_test(RegAluOp::Clmulr, a, b), (p >> 63) as u64);
        // Low bit sanity: clmul(x, 1) == x; the product of x and 1 fits in
        // 64 bits, so the high half is 0 while clmulr keeps bit 63.
        assert_eq!(reg_alu_test(RegAluOp::Clmul, a, 1), a);
        assert_eq!(reg_alu_test(RegAluOp::Clmulh, a, 1), 0);
        assert_eq!(reg_alu_test(RegAluOp::Clmulr, a, 1), a >> 63);
        // Commutativity of the carryless product.
        assert_eq!(clmul128(a, b), clmul128(b, a));
    }
}
