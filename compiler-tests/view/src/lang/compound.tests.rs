#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn item_fragment_roundtrips_all_arithmetic_ops() {
        for op in [Bytecode::ADD, Bytecode::SUB, Bytecode::MUL, Bytecode::DIV] {
            let raw = item_compound_raw(op).unwrap();
            assert_eq!(item_compound_op(&raw), Some(op));
            assert_eq!(assign_symbol(op).is_some(), true);
        }
        assert_eq!(item_compound_op(&[0u8; ITEM_COMPOUND_RAW_LEN]), None);
        assert_eq!(assign_symbol(Bytecode::ITEMSET), None);
    }

    #[test]
    fn local_fragment_is_high_slot_only() {
        assert_eq!(local_compound_raw(Bytecode::ADD, 63), None);
        let low = [
            Bytecode::GET as u8,
            63,
            Bytecode::SWAP as u8,
            Bytecode::ADD as u8,
            Bytecode::PUT as u8,
            63,
        ];
        assert_eq!(local_compound_parts(&low), None);
        assert_eq!(
            local_compound_parts(&local_compound_raw(Bytecode::ADD, 64).unwrap()),
            Some((64, Bytecode::ADD))
        );
        let raw = local_compound_raw(Bytecode::SUB, 200).unwrap();
        assert_eq!(local_compound_parts(&raw), Some((200, Bytecode::SUB)));
    }
}
