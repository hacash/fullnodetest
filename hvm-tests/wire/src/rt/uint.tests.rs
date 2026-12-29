#[cfg(all(test, feature = "program"))]
mod tests {
    use super::*;
    use Bytecode::*;

    #[test]
    fn binary_operations_at_every_width() {
        for (op, expected) in [
            (ADD, 9),
            (SUB, 3),
            (MUL, 18),
            (DIV, 2),
            (MOD, 0),
            (POW, 216),
            (MAX, 6),
            (MIN, 3),
            (ABSDIFF, 3),
            (DIVUP, 2),
            (DIVEXACT, 2),
            (BAND, 2),
            (BOR, 7),
            (BXOR, 5),
            (BSHL, 48),
            (BSHR, 0),
            (GT, 1),
            (LT, 0),
            (GE, 1),
            (LE, 0),
            (EQ, 0),
            (NEQ, 1),
        ] {
            assert!(width_rule(op).is_some());
            for bits in [8, 16, 32, 64, 128] {
                assert_eq!(evaluate(op, bits, 6, 3), Some(expected), "{op:?} {bits}");
            }
        }
    }

    #[test]
    fn checked_integer_vectors() {
        assert_eq!(width_rule(BSHL), Some(WidthRule::Left));
        assert_eq!(width_rule(ADD), Some(WidthRule::Common));
        assert_eq!(width_rule(LT), Some(WidthRule::Boolean));
        assert_eq!(width_rule(CAT), None);
        assert_eq!(common_type(ValueTy::U64, ValueTy::U8), Some(ValueTy::U64));
        assert_eq!(common_type(ValueTy::Bool, ValueTy::U8), None);
        for (bits, max) in [
            (8, u8::MAX as u128),
            (16, u16::MAX as u128),
            (32, u32::MAX as u128),
            (64, u64::MAX as u128),
            (128, u128::MAX),
        ] {
            assert_eq!(natural_type(max).uint_bits(), Some(bits as u16));
            assert_eq!(evaluate(BSHL, bits, max, 1), Some(max - 1));
            assert_eq!(evaluate(BSHR, bits, max, u128::from(bits - 1)), Some(1));
            for op in [BSHL, BSHR] {
                assert_eq!(evaluate(op, bits, 1, u128::from(bits)), None);
                assert_eq!(evaluate(op, bits, 1, 1u128 << 64), None);
            }
            assert_eq!(evaluate(ADD, bits, max, 1), None);
            assert_eq!(evaluate(SUB, bits, 0, 1), None);
            assert_eq!(evaluate(MUL, bits, max, 2), None);
            assert_eq!(evaluate(DIV, bits, max, 0), None);
            assert_eq!(evaluate(MOD, bits, max, 0), None);
            assert_eq!(evaluate(POW, bits, 0, 0), Some(1));
            assert_eq!(evaluate(BXOR, bits, max, 1), Some(max - 1));
            assert_eq!(evaluate(DIVUP, bits, 7, 3), Some(3));
            assert_eq!(evaluate(DIVEXACT, bits, 7, 3), None);
            assert_eq!(evaluate(NEQ, bits, max, 0), Some(1));
        }
        assert_eq!(evaluate(POW, 128, 1, 1u128 << 32), None);
        assert_eq!(evaluate(BSHL, 8, 129, 1), Some(2));
        assert_eq!(evaluate(BSHL, 16, 129, 1), Some(258));
        assert_eq!(evaluate(ADD, 7, 0, 0), None);
        assert_eq!(evaluate(ADD, 8, 0, 256), None);
        assert_eq!(evaluate(CAT, 8, 1, 2), None);
    }
}
