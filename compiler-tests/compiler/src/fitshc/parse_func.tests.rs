#[cfg(test)]
mod parse_func_tests {
    use super::*;
    use crate::lang::Tokenizer;

    fn parse_sig(src: &str) -> Ret<(Func, SourceMap, String)> {
        let tokens = Tokenizer::new(src.as_bytes(), crate::test_address_policy()).parse()?;
        let mut state = ParseState::new(tokens);
        parse_function(&mut state, true, &crate::test_address_policy())
    }

    #[test]
    fn parse_function_rejects_unknown_argument_type() {
        let err = match parse_sig("function probe(a: u256) { return a }") {
            Ok(_) => panic!("expected unknown type error"),
            Err(err) => err,
        };
        assert!(err.to_string().contains("unknown type"), "{}", err);
    }

    #[test]
    fn parse_function_rejects_unknown_return_type() {
        let err = match parse_sig("function probe() -> uint { return 1 }") {
            Ok(_) => panic!("expected unknown type error"),
            Err(err) => err,
        };
        assert!(err.to_string().contains("unknown return type"), "{}", err);
    }

    fn assemble_body(src: &str) -> Ret<Vec<u8>> {
        let tokens = Tokenizer::new(src.as_bytes(), crate::test_address_policy()).parse()?;
        raw_bytecode_function(&tokens, Default::default())
    }

    fn compiled_bytecode(src: &str) -> Ret<Vec<u8>> {
        let (func, _, _) = parse_sig(src)?;
        let sto = crate::contract::Contract::new().func(func).into_sto();
        Ok(sto.userfuncs[0].code_stuff.data.to_vec())
    }

    #[test]
    fn raw_bytecode_function_accepts_machine_bytes_and_mnemonics() {
        let machine = assemble_body("0x1200e85fde5d").unwrap();
        let raw_mnemonic = assemble_body("CODE_CALL 0 0xe85fde5d").unwrap();
        let readable_mnemonic = assemble_body("code_call 0, 0xe85fde5d").unwrap();
        let expected = vec![0x12, 0x00, 0xe8, 0x5f, 0xde, 0x5d];

        assert_eq!(machine, expected);
        assert_eq!(raw_mnemonic, expected);
        assert_eq!(readable_mnemonic, expected);
    }

    #[test]
    fn bytecode_function_parses_direct_assembly_body() {
        let expected = vec![0x12, 0x00, 0xe8, 0x5f, 0xde, 0x5d];
        assert_eq!(
            compiled_bytecode("function bytecode open() { CODE_CALL 0 0xe85fde5d }").unwrap(),
            expected
        );
        assert_eq!(
            compiled_bytecode("function bytecode open() { 0x1200e85fde5d }").unwrap(),
            expected
        );
    }

    /// §7.3 / task m2-scanfix: keyword tokens inside a `bytecode` body
    /// render their SOURCE spelling into the assembly word stream. The
    /// generic `call` form carries three keyword words — effect, target,
    /// and the `call` mnemonic itself — and the `self` target used to
    /// render as "self_" (Debug-name snake_case), failing assembly with
    /// `unknown call target self_`. The raw-identifier spelling of the
    /// same words must assemble to the same bytes.
    #[test]
    fn asm_body_keyword_words_render_source_spellings() {
        let keyword_form =
            compiled_bytecode("function bytecode open() { call edit self 0x11223344 }")
                .expect("keyword-spelled asm call assembles");
        let raw_form =
            compiled_bytecode("function bytecode open() { call edit `self` 0x11223344 }")
                .expect("raw-identifier-spelled asm call assembles");
        assert_eq!(
            keyword_form, raw_form,
            "the escaped and bare keyword target words must be the same bytes"
        );
        // The compound call mnemonics are single keyword words too — the
        // old snake_case rendering ("call_self_view") was an unknown word.
        let _ = compiled_bytecode("function bytecode open() { callselfview 0x11223344 }")
            .expect("compound call mnemonic keyword assembles");
    }

    #[test]
    fn ircode_modifier_still_emits_ir_node_code() {
        let (func, _, _) =
            parse_sig("function ircode probe(value: u64) -> u64 { return value }").unwrap();
        let sto = crate::contract::Contract::new().func(func).into_sto();
        let code_stuff = &sto.userfuncs[0].code_stuff;

        assert!(matches!(
            code_stuff.parse_conf().unwrap().code_type(),
            crate::rt::CodeType::IRNode
        ));
        assert!(!code_stuff.data.is_empty());
    }
}

#[cfg(test)]
#[path = "diagnostics/parse_func.rs"]
mod diagnostic_tests;
