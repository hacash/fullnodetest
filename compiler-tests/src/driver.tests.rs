#[cfg(test)]
mod driver_tests {
    use super::*;
    use field::Address;

    fn lib() -> Vec<CallBodyLib> {
        let mut bytes = [1u8; Address::SIZE];
        bytes[5] = 9;
        vec![
            CallBodyLib {
                name: "__main__".to_string(),
                slot: 0,
                addr: None,
            },
            CallBodyLib {
                name: "Pool".to_string(),
                slot: 1,
                addr: Some(Address::from(bytes)),
            },
        ]
    }

    #[test]
    fn driver_compiles_and_returns_nil() {
        let codes = compile_driver(
            "Pool",
            "swap",
            "100",
            false,
            &lib(),
            "c.fitsh",
            &crate::test_address_policy(),
        )
        .unwrap_or_else(|e| panic!("{e}"));
        assert!(!codes.is_empty());
        let text = crate::vm::lang::asm::disassemble_bytecode_raw(&codes).unwrap_or_default();
        assert!(
            text.to_lowercase().contains("log") || text.to_lowercase().contains("callext"),
            "driver disassembly: {text}"
        );
    }

    #[test]
    fn multi_args_pass_through() {
        compile_driver(
            "Pool",
            "f",
            "1, 0x02, 3",
            false,
            &lib(),
            "c.fitsh",
            &crate::test_address_policy(),
        )
        .unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(split_args("1, 0x02, 3").len(), 3);
        assert!(split_args("").is_empty());
    }

    #[test]
    fn raw_selector_form() {
        compile_driver(
            "Pool",
            "0x11223344",
            "",
            false,
            &lib(),
            "c.fitsh",
            &crate::test_address_policy(),
        )
        .unwrap_or_else(|e| panic!("{e}"));
        assert!(normalize_selector("0x123").is_err());
        assert!(normalize_selector("0x1122334g").is_err());
        assert!(normalize_selector("bad name").is_err());
    }
}
