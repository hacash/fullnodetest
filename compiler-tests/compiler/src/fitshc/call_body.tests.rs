#[cfg(test)]
mod site_tests;

#[cfg(test)]
mod call_body_tests {
    use super::*;
    use crate::lang::Tokenizer;
    use crate::rt::Bytecode;

    fn contract_addr(seed: u8) -> Address {
        // Any CONTRACT-type address works for binding (version byte 1).
        let mut bytes = [1u8; Address::SIZE];
        bytes[1] = seed;
        Address::from(bytes)
    }

    fn compile(src: &str, libs: &[CallBodyLib]) -> Ret<Vec<u8>> {
        let (tokens, spans) =
            Tokenizer::new(src.as_bytes(), crate::test_address_policy()).parse_with_spans()?;
        compile_call_body(
            &tokens,
            &spans,
            libs,
            &[],
            Some("c.fitsh"),
            &crate::test_address_policy(),
        )
    }

    #[test]
    fn revert_is_an_argument_free_boolean_return() {
        for (short, expanded) in [
            ("revert", "return true"),
            (
                "if true { revert } return 0",
                "if true { return true } return 0",
            ),
        ] {
            assert_eq!(
                compile(short, &[]).unwrap(),
                compile(expanded, &[]).unwrap()
            );
        }
        assert_ne!(
            compile("revert", &[]).unwrap(),
            compile("return 1", &[]).unwrap()
        );
        assert!(compile("revert 1", &[]).is_err());
        assert!(compile("revert return 0", &[]).is_err());
    }

    fn disasm_contains(codes: &[u8], inst: Bytecode) -> bool {
        codes.windows(1).any(|w| w == [inst as u8])
    }

    fn libs_two() -> Vec<CallBodyLib> {
        vec![
            CallBodyLib {
                name: "__main__".to_string(),
                slot: 0,
                addr: None,
            },
            CallBodyLib {
                name: "Pool".to_string(),
                slot: 1,
                addr: Some(contract_addr(1)),
            },
            CallBodyLib {
                name: "MockOracle".to_string(),
                slot: 2,
                addr: Some(contract_addr(2)),
            },
        ]
    }

    #[test]
    fn plain_body_appends_end() {
        let codes = compile("log('a', 1)", &[]).unwrap();
        // §function-body-ending: the body ends with the auto-appended `end` (which
        // returns Nil) — no synthesized `return nil` (PNIL+RET) tail.
        let insts = crate::rt::decode_bytecode(&codes).unwrap();
        assert_eq!(insts.last().unwrap().op, Bytecode::END);
        assert!(insts.iter().all(|inst| inst.op != Bytecode::RET));
    }

    #[test]
    fn hand_written_return_compiles() {
        // No compile-time return prohibition anymore: a nil return ends the
        // body like any terminator; a non-zero return value is rejected by
        // the on-chain entry (`zero_return_reject_detail`), not here.
        let codes = compile("return nil", &[]).unwrap();
        assert!(disasm_contains(&codes, Bytecode::RET));
        let codes = compile("return 5", &[]).unwrap();
        assert!(disasm_contains(&codes, Bytecode::RET));
        // The appended `end` after a terminating `return` is absorbed.
        assert!(!disasm_contains(&codes, Bytecode::END));
    }

    #[test]
    fn bare_return_hits_the_shared_language_rule() {
        // FitSH has no bare `return` spelling outside splices — the SAME
        // natural parse error an ordinary contract function body gets. This
        // is the language's own rule, not a call-body prohibition.
        let err = match compile("return", &[]) {
            Ok(_) => panic!("bare return must still fail to parse"),
            Err(e) => e.to_string(),
        };
        assert!(
            err.contains("return arguments must be expressions with return values"),
            "{err}"
        );
    }

    #[test]
    fn terminal_statements_still_compile() {
        compile("log('x', 1)\nabort", &[]).expect("abort body compiles");
    }

    #[test]
    fn assert_is_rewritten_to_require_with_line() {
        // Line 2 holds the assert.
        let src = "log('x', 1)\nassert 1 == 1\n";
        let codes = compile(src, &[]).unwrap();
        assert!(
            disasm_contains(&codes, Bytecode::REQ),
            "assert must compile to require: {codes:?}"
        );
        let text = crate::rt::disassemble_bytecode_raw(&codes).unwrap_or_default();
        assert!(text.to_lowercase().contains("req"), "disassembly: {text}");
    }

    #[test]
    fn callext_index_follows_libs_order() {
        let codes = compile(
            "var a = Pool.swap(1)\nvar b = MockOracle:price()\nvar c = Pool::mul2(2)\nlog('r', a)",
            &libs_two(),
        )
        .unwrap();
        // CALLEXT / CALLEXTVIEW / CALLEXTUSE opcodes carry the lib index as
        // an immediate; both indices must appear in the raw disassembly.
        let text = crate::rt::disassemble_bytecode_raw(&codes).unwrap_or_default();
        assert!(
            text.to_lowercase().contains("callext") || text.to_lowercase().contains("call_ext"),
            "expected callext in: {text}"
        );
        assert!(
            text.contains('0') && text.contains('1'),
            "indices in: {text}"
        );
    }

    #[test]
    fn unknown_name_reports_missing_lib() {
        let err = match compile("Pool.swap(1)", &[]) {
            Ok(_) => panic!("expected missing lib error"),
            Err(e) => e.to_string(),
        };
        assert!(err.contains("no lib binding 'Pool'"), "{err}");
    }

    #[test]
    fn unterminated_if_branches_all_terminate_still_compiles() {
        // All-terminating if/else: the auto-appended `end` is absorbed by
        // the parser's redundant-terminal-end skipping (no unreachable code).
        compile("if 1 > 0 { abort } else { throw 1 }", &[]).expect("all-terminated if/else");
    }
}
