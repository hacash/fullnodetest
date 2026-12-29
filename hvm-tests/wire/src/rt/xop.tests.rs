#[cfg(test)]
mod tests {
    use super::*;

    /// The mark packing is CONSENSUS WIRE (the immediate byte of every
    /// XLG/XOP site).
    #[test]
    fn local_marks_select_the_matching_stack_instruction() {
        use crate::rt::Bytecode::*;
        for (code, op) in [ADD, SUB, MUL, DIV].into_iter().enumerate() {
            let (local, slot) = decode_local_operand_mark((code as u8) << 6 | 63);
            assert_eq!((local.bytecode(), slot), (op, 63));
        }
        for (code, op) in [AND, OR, EQ, NEQ, GT, GE, LT, LE].into_iter().enumerate() {
            let (local, slot) = decode_local_logic_mark((code as u8) << 5 | 31);
            assert_eq!((local.bytecode(), slot), (op, 31));
        }
    }

    #[test]
    fn mark_packing_matches_the_old_layout() {
        assert_eq!(
            encode_local_operand_mark(LxOp::Add, 3).unwrap(),
            0b00_000011
        );
        assert_eq!(
            encode_local_operand_mark(LxOp::Div, 63).unwrap(),
            0b11_111111
        );
        assert!(encode_local_operand_mark(LxOp::Add, 64).is_err());
        assert_eq!(encode_local_logic_mark(LxLg::Le, 5).unwrap(), 0b111_00101);
        assert!(encode_local_logic_mark(LxLg::And, 32).is_err());
        let (op, idx) = decode_local_operand_mark(0b10_010101);
        assert_eq!(op, LxOp::Mul);
        assert_eq!(idx, 0b010101);
        let (lg, idx) = decode_local_logic_mark(0b101_00101);
        assert_eq!(lg, LxLg::Ge);
        assert_eq!(idx, 0b00101);
    }
}
