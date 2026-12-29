#[cfg(test)]
mod tests {
    use super::*;

    /// Nibble wire layout: `(u64) -> (u64, bytes)` and `(u64) -> ()` shapes.
    #[test]
    fn nibble_wire_layout() {
        let t = FuncArgvTypes::from_types(Some(ValueTy::U64), vec![ValueTy::U64, ValueTy::U128])
            .unwrap();
        // typnum: high nibble U64(5), low nibble count 2 -> 0x52; define:
        // U64(5)<<4 | U128(6) -> 0x56.
        let wire = t.encode();
        assert_eq!(wire, vec![0x52, 0x56]);

        let t = FuncArgvTypes::from_types(Some(ValueTy::U64), vec![]).unwrap();
        assert_eq!(t.encode(), vec![0x50]);

        let t = FuncArgvTypes::from_types(None, vec![ValueTy::Bytes]).unwrap();
        assert_eq!(t.encode(), vec![0x01, 0x80]);
    }

    /// Round-trips through the wire.
    #[test]
    fn decode_roundtrip() {
        for (out, params) in [
            (None, vec![]),
            (Some(ValueTy::U64), vec![]),
            (Some(ValueTy::U64), vec![ValueTy::U64]),
            (None, vec![ValueTy::Bytes, ValueTy::U8, ValueTy::U64]),
        ] {
            let t = FuncArgvTypes::from_types(out, params.clone()).unwrap();
            let wire = t.encode();
            let (back, used) = FuncArgvTypes::decode(&wire, ()).unwrap();
            assert_eq!(used, wire.len());
            assert_eq!(back.encode(), wire);
            assert_eq!(back.output_type().unwrap(), out);
            assert_eq!(back.param_types().unwrap(), params);
        }
    }

    /// Constraint rules: Nil/Tuple params rejected, Nil output rejected,
    /// more than 15 params rejected.
    #[test]
    fn constraint_rules() {
        assert!(FuncArgvTypes::from_types(None, vec![ValueTy::Nil]).is_err());
        assert!(FuncArgvTypes::from_types(None, vec![ValueTy::Tuple]).is_err());
        assert!(FuncArgvTypes::from_types(Some(ValueTy::Nil), vec![]).is_err());
        let many: Vec<ValueTy> = (0..16).map(|_| ValueTy::U64).collect();
        assert!(FuncArgvTypes::from_types(Some(ValueTy::U64), many).is_err());
    }
}
