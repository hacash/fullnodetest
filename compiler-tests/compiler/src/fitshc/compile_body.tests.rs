#[cfg(test)]
use crate::ir::{encode_body, lower};

#[cfg(test)]
mod compile_body_tests {
    use super::*;
    use crate::lang::Tokenizer;

    #[test]
    fn all_body_targets_use_the_declared_entry_stack() {
        let policy = crate::test_address_policy();
        let tokens = Tokenizer::new(b"param { a } return a", policy.clone())
            .parse()
            .unwrap();
        for entry in [BodyEntry::Function, BodyEntry::MainCall] {
            let options = || BodyOptions {
                entry,
                ..BodyOptions::default()
            };
            let accepts = entry == BodyEntry::Function;
            for ircode in [true, false] {
                assert_eq!(
                    options().compile(tokens.clone(), ircode, &policy).is_ok(),
                    accepts
                );
            }
            assert_eq!(options().kernel(tokens.clone(), &policy).is_ok(), accepts);
        }
    }

    #[test]
    fn main_entry_cannot_borrow_an_argument_from_fragment_mode() {
        let policy = crate::test_address_policy();
        let hosts = vmwire::catalog::HostInterface::mainnet();
        let main = |source| crate::lang::bytecode_for(source, &policy, hosts, hosts.version());
        let pop = "bytecode { POP } end";
        assert!(crate::lang::lang_to_bytecode(pop, &policy).is_ok());
        assert!(main(pop).is_err());
        assert!(main("bytecode { P1 POP } end").is_ok());
    }

    #[test]
    fn parse_const_bytes_keeps_first_byte() {
        let parsed = crate::lang::parse_const_literal(
            Token::Bytes(vec![0x57, 0x54, 0x59]),
            None,
            &crate::test_address_policy(),
        )
        .unwrap()
        .node;
        let expected = crate::ir::push_bytes(&vec![0x57, 0x54, 0x59]).unwrap();
        assert_eq!(
            lower(&parsed).unwrap().serialize().unwrap(),
            lower(&expected).unwrap().serialize().unwrap()
        );
    }

    #[test]
    fn kernel_validation_has_the_same_bytecode_limits_and_diagnostics() {
        let tokens = vec![Token::Keyword(KwTy::Return), Token::Bytes(vec![0x44; 1281])];
        let kernel = BodyOptions::default()
            .kernel(tokens.clone(), &crate::test_address_policy())
            .err()
            .unwrap();
        let bytecode = BodyOptions::default()
            .bytecode(tokens, &crate::test_address_policy())
            .err()
            .unwrap();
        assert_ne!(kernel.code, 0, "expected a typed verifier error: {kernel}");
        assert_eq!((kernel.code, kernel.msg), (bytecode.code, bytecode.msg));
    }

    #[test]
    fn rejects_contract_lib_count_overflow() {
        let body_tokens = Tokenizer::new(b"return 1", crate::test_address_policy())
            .parse()
            .unwrap();
        let addr = Address::from_readable(
            "emqjNS9PscqdBpMtnC3Jfuc4mvZUPYTPS",
            crate::test_address_policy().context(),
        )
        .unwrap();
        let libs: Vec<_> = (0..=u8::MAX as usize)
            .map(|idx| (format!("L{}", idx), addr.clone()))
            .collect();
        let err = match compile_body(
            body_tokens,
            vec![],
            &libs,
            &[],
            true,
            &crate::test_address_policy(),
        ) {
            Ok(_) => panic!("compile_body should fail for overflowing lib count"),
            Err(err) => err,
        };
        assert!(err.to_string().contains("too many contract libs: max 255"));
    }

    #[test]
    fn manual_param_block_with_empty_signature_compiles() {
        let body_tokens =
            Tokenizer::new(b"param { a b }\nreturn a + b", crate::test_address_policy())
                .parse()
                .unwrap();
        let _ = compile_body(
            body_tokens,
            vec![],
            &[],
            &[],
            true,
            &crate::test_address_policy(),
        )
        .unwrap();
    }

    /// F2.11-4: a hand-written `param { .. }` block combined with
    /// declared typed parameters is a compile error — the param block IS
    /// the prelude, so both together would bind the names twice (the legal
    /// param-block form is the decompiled body's, which recompiles with an
    /// empty signature, as the test above pins).
    #[test]
    fn manual_param_block_with_typed_signature_is_an_error() {
        let body_tokens =
            Tokenizer::new(b"param { a b }\nreturn a + b", crate::test_address_policy())
                .parse()
                .unwrap();
        let err = match compile_body(
            body_tokens,
            vec![
                ("a".to_string(), ValueTy::U64),
                ("b".to_string(), ValueTy::U64),
            ],
            &[],
            &[],
            true,
            &crate::test_address_policy(),
        ) {
            Ok(_) => panic!("param block + typed signature must fail"),
            Err(e) => e.to_string(),
        };
        assert!(err.contains("hand-written `param { .. }` block"), "{err}");
    }

    fn compile_bytes(src: &[u8]) -> Vec<u8> {
        let tokens = Tokenizer::new(src, crate::test_address_policy())
            .parse()
            .unwrap();
        match compile_body(
            tokens,
            vec![],
            &[],
            &[],
            false,
            &crate::test_address_policy(),
        )
        .unwrap()
        {
            (_, CompiledCode::Bytecode(bts), _) => bts,
            _ => unreachable!(),
        }
    }

    /// A body relying on the auto-appended `end` and the same body with the
    /// terminator hand-written must compile to identical bytecode — the
    /// appended token is absorbed whenever a terminal statement is present.
    #[test]
    fn auto_end_byte_identical_with_hand_written_terminal() {
        let pairs: Vec<(&[u8], &[u8])> = vec![
            (b"return 1", b"return 1 end"),
            (b"self._check()", b"self._check() end"),
            (b"end", b"end end"),
            (b"end", b"end end end"),
            (b"abort", b"abort end"),
            (b"throw 1", b"throw 1 end"),
            (b"require 1001, true", b"require 1001, true end"),
            (b"var z = 1", b"var z = 1 end"),
        ];
        for (auto_body, manual_body) in pairs {
            assert_eq!(
                compile_bytes(auto_body),
                compile_bytes(manual_body),
                "auto-appended end vs hand-written: {:?} vs {:?}",
                String::from_utf8_lossy(auto_body),
                String::from_utf8_lossy(manual_body),
            );
        }
    }

    /// Decompile → recompile must be a stable fixed point for bodies whose
    /// trailing `end` was auto-appended: the decompiler prints it as an
    /// explicit `end` statement, which reparses to the identical IR node.
    #[test]
    fn decompile_recompile_roundtrip_converges_with_auto_end() {
        use crate::lang::format_ircode_to_lang;
        let args = vec![("x".to_string(), ValueTy::U32)];
        let bodies: Vec<&[u8]> = vec![
            b"self._check()",
            b"self._check() end",
            b"return x",
            b"return x end",
            b"var z = x + 1",
            b"while x > 0 { x = x - 1 }",
            b"if x > 0 { return 1 }",
            b"",
            b"end",
        ];
        for body in bodies {
            let label = String::from_utf8_lossy(body).to_string();
            let tokens = Tokenizer::new(body, crate::test_address_policy())
                .parse()
                .unwrap();
            let (irnodes, _, mut smap) = compile_body(
                tokens,
                args.clone(),
                &[],
                &[],
                true,
                &crate::test_address_policy(),
            )
            .unwrap_or_else(|e| panic!("body {:?} failed to compile: {}", label, e));
            let mut ircodes = encode_body(&irnodes)
                .unwrap_or_else(|e| panic!("body {:?} failed to serialize: {}", label, e));
            let mut converged = false;
            for _ in 0..3 {
                let text =
                    format_ircode_to_lang(&ircodes, Some(&smap), &crate::test_address_policy())
                        .unwrap_or_else(|e| panic!("body {:?} failed to decompile: {}", label, e));
                // Decompiled text is self-contained (it carries a `param { .. }`
                // prelude line), so recompilation must not re-inject args.
                let tokens = Tokenizer::new(text.as_bytes(), crate::test_address_policy())
                    .parse()
                    .unwrap();
                let (irnodes, _, next_smap) = compile_body(
                    tokens,
                    vec![],
                    &[],
                    &[],
                    true,
                    &crate::test_address_policy(),
                )
                .unwrap_or_else(|e| panic!("body {:?} recompile failed: {}", label, e));
                let next = encode_body(&irnodes)
                    .unwrap_or_else(|e| panic!("body {:?} failed to serialize: {}", label, e));
                if next == ircodes {
                    converged = true;
                    break;
                }
                ircodes = next;
                smap = next_smap;
            }
            assert!(
                converged,
                "decompile/recompile did not converge for body {:?}",
                label
            );
        }
    }
}

#[cfg(test)]
pub(crate) fn compile_body_with_structs_for_tests(
    body_tokens: Vec<Token>,
    structs: &StructEnv,
) -> Ret<(IRNodeArray, CompiledCode, SourceMap)> {
    BodyOptions {
        structs: Some(structs),
        ..Default::default()
    }
    .compile(body_tokens, false, &crate::test_address_policy())
    .map(CompiledBody::into_parts)
}
