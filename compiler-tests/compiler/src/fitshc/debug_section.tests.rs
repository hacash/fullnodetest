#[cfg(test)]
mod debug_section_tests {
    use super::super::compiler::{
        LoadedCompile, compile_with_rv64im, compile_with_rv64im_and_tests_at,
        compile_with_rv64im_flavor_loaded,
    };

    const SRC: &str = r#"pragma fitsh 1.0.0

contract Pool {
    function swap(n: u64) -> u64 {
        return n + 1
    }
}

debug basic {
    account alice = "alice-pass"

    function one() {
        assert Pool:swap(1) == 2
    }
}

include "tests/extra.fitsh"

debug empty { }
"#;

    #[test]
    fn extracts_sections_and_includes() {
        let (_, tests, _) = compile_with_rv64im_and_tests_at(
            Some("c.fitsh"),
            SRC,
            &[],
            &[],
            &[],
            &[],
            &crate::test_address_policy(),
        )
        .unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(tests.contract_name.as_deref(), Some("Pool"));
        let names: Vec<&str> = tests.sections.iter().map(|s| s.name.as_str()).collect();
        assert_eq!(names, ["basic", "empty"]);
        let basic = &tests.sections[0];
        assert!(
            basic.body_text.contains("account alice = \"alice-pass\""),
            "body: {:?}",
            basic.body_text
        );
        assert!(
            basic.body_text.starts_with("account") && basic.body_text.trim_end().ends_with('}'),
            "body must be cut from first token to before the closing brace: {:?}",
            basic.body_text
        );
        assert_eq!(basic.header_line, 9);
        assert_eq!(basic.body_start_line, 10);
        assert_eq!(tests.sections[1].body_text.trim(), "");
        assert_eq!(tests.includes.len(), 1);
        assert_eq!(tests.includes[0].path, "tests/extra.fitsh");
    }

    /// The release artifact must be byte-identical to the same source with
    /// the debug sections and include lines removed.
    #[test]
    fn artifact_is_byte_identical_to_stripped_source() {
        let stripped = r#"pragma fitsh 1.0.0

contract Pool {
    function swap(n: u64) -> u64 {
        return n + 1
    }
}

"#;
        let with_tests = compile_with_rv64im(SRC, &[], &crate::test_address_policy())
            .unwrap_or_else(|e| panic!("{e}"));
        let without = compile_with_rv64im(stripped, &[], &crate::test_address_policy())
            .unwrap_or_else(|e| panic!("{e}"));
        let a = with_tests.0.into_sto();
        let b = without.0.into_sto();
        assert_eq!(
            field::Encode::encode(&a),
            field::Encode::encode(&b),
            "debug sections must not affect the compiled contract"
        );
    }

    #[test]
    fn tests_only_file_needs_the_tests_entry() {
        let src = "pragma fitsh 1.0.0\ndebug only {\n    function t() { }\n}\n";
        assert!(
            compile_with_rv64im(src, &[], &crate::test_address_policy()).is_err(),
            "legacy entry must keep requiring a contract"
        );
        let (_, tests, _) = compile_with_rv64im_and_tests_at(
            Some("tests/x.fitsh"),
            src,
            &[],
            &[],
            &[],
            &[],
            &crate::test_address_policy(),
        )
        .unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(tests.contract_name, None);
        assert_eq!(tests.sections.len(), 1);
    }

    #[test]
    fn sim_addrlist_accepts_bare_names_and_overrides() {
        use field::Address;
        let src =
            "pragma fitsh 1.0.0\ncontract Pool {\n    library [AmmBase]\n    inherit [Base]\n}\n";
        // Normal build: missing address is an error.
        let err = match compile_with_rv64im(src, &[], &crate::test_address_policy()) {
            Ok(_) => panic!("expected missing-address error"),
            Err(e) => e.to_string(),
        };
        assert!(err.contains("no address for library 'AmmBase'"), "{err}");
        // Simulation pass 1: placeholders, unresolved names recorded.
        let (_, tests, _) = compile_with_rv64im_and_tests_at(
            Some("c.fitsh"),
            src,
            &[],
            &[],
            &[],
            &[],
            &crate::test_address_policy(),
        )
        .unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(
            tests.unresolved_addrs,
            vec![
                ("library".to_string(), "AmmBase".to_string()),
                ("inherit".to_string(), "Base".to_string()),
            ]
        );
        // Pass 2 with overrides: no unresolved left, compiles.
        let mut bytes = [1u8; Address::SIZE];
        bytes[9] = 7;
        let amm = Address::from(bytes);
        let (_, tests2, _) = compile_with_rv64im_and_tests_at(
            Some("c.fitsh"),
            src,
            &[],
            &[],
            &[],
            &[("AmmBase".to_string(), amm), ("Base".to_string(), amm)],
            &crate::test_address_policy(),
        )
        .unwrap_or_else(|e| panic!("{e}"));
        assert!(tests2.unresolved_addrs.is_empty());
    }

    #[test]
    fn source_colon_address_compiles_as_inline_slot() {
        let src = "pragma fitsh 1.0.0\ncontract Pool {\n    library [AmmBase: Qo9NqVzymnbkpEw2SwxEtmXbwrMYhbis9]\n}\n";
        let (_, tests, _) = compile_with_rv64im_and_tests_at(
            Some("c.fitsh"),
            src,
            &[],
            &[],
            &[],
            &[],
            &crate::test_address_policy(),
        )
        .unwrap_or_else(|e| panic!("{e}"));
        // The inline address is a concrete source-level default: nothing is
        // left unresolved for the runner to fill in.
        assert!(
            tests.unresolved_addrs.is_empty(),
            "{:?}",
            tests.unresolved_addrs
        );
    }

    #[test]
    fn duplicate_section_name_is_an_error() {
        let src = "pragma fitsh 1.0.0\ncontract C { }\ndebug a { }\ndebug a { }\n";
        let err = match compile_with_rv64im_and_tests_at(
            Some("c.fitsh"),
            src,
            &[],
            &[],
            &[],
            &[],
            &crate::test_address_policy(),
        ) {
            Ok(_) => panic!("expected duplicate section error"),
            Err(e) => e.to_string(),
        };
        assert!(err.contains("duplicate debug section 'a'"), "{err}");
    }

    #[test]
    fn unclosed_section_is_an_error() {
        let src = "pragma fitsh 1.0.0\ncontract C { }\ndebug a {\n    test t { }\n";
        let err = match compile_with_rv64im_and_tests_at(
            Some("c.fitsh"),
            src,
            &[],
            &[],
            &[],
            &[],
            &crate::test_address_policy(),
        ) {
            Ok(_) => panic!("expected unclosed section error"),
            Err(e) => e.to_string(),
        };
        assert!(err.contains("not closed"), "{err}");
    }

    /// Splice span-sidecar pin (corpus C2a BUG-2): after the include loader
    /// splices a fragment, the sidecar spans keep the ENTRY's original lines
    /// while `code` is the spliced text with a net line delta. The old
    /// bounds derivation mapped those spans through the spliced text's line
    /// starts and inverted the bounds (`section body bounds inverted`),
    /// masking the section's real error. Bounds now come from a token-exact
    /// re-tokenization of `code`, so the section extracts with byte-exact
    /// text while the sidecar keeps the original spans for diagnostics.
    #[test]
    fn spliced_line_shift_keeps_body_bounds_extractable() {
        use crate::lang::Tokenizer;
        // The spliced text exactly as include.rs leaves it: the section's
        // one-line `include "frag_a"` became two fragment lines plus the
        // include line's indentation remnant, so every entry token after the
        // splice sits one line LOWER than its original span says.
        let code = "pragma fitsh 1.0.0\ndebug inccyc {\n    \n\n    function root_y() { test.height() }\n}\n";
        let (tokens, mut spans) = Tokenizer::new(code.as_bytes(), crate::test_address_policy())
            .parse_with_spans()
            .unwrap();
        // Rewrite the sidecar to the entry's ORIGINAL numbering: the lines
        // after the splice point shift up by one line number.
        for s in &mut spans {
            if s.line >= 4 {
                s.line -= 1;
            }
        }
        let fc = compile_with_rv64im_flavor_loaded(
            Some("cyc2.test.fitsh"),
            code,
            LoadedCompile {
                files: vec!["cyc2.test.fitsh".to_string()],
                file_lines: vec![vec![
                    "pragma fitsh 1.0.0".to_string(),
                    "debug inccyc {".to_string(),
                    "    include \"frag_a.fitsh\"".to_string(),
                    "    function root_y() { test.height() }".to_string(),
                    "}".to_string(),
                ]],
                tokens,
                spans,
                only: None,
                header_checks_enabled: false,
            },
            &[],
            &[],
            &[],
            true,
            &[],
            false,
            crate::lang::syntax::GuardLevel::L2,
            false,
            &[],
            &crate::test_address_policy(),
        )
        .unwrap_or_else(|e| panic!("the spliced section must extract: {e}"));
        let sec = &fc.tests_debug.sections[0];
        assert_eq!(sec.name, "inccyc");
        assert!(
            sec.body_text.starts_with("function root_y"),
            "byte-exact body text: {:?}",
            sec.body_text
        );
        assert!(
            !sec.body_tokens.is_empty(),
            "the section body tokens carry the parse"
        );
        assert_eq!(
            sec.body_spans[0].line, 4,
            "the sidecar keeps the entry's original spans"
        );
    }

    /// The marker-shifted fallback degrades instead of erroring: when flavor
    /// markers make the parsed stream differ from a fresh tokenization AND
    /// the sidecar spans cannot address the text in order, the section's
    /// `body_text` empties (the documented pretokenized mode) while
    /// `body_tokens` keep the parse — never the bogus `bounds inverted`
    /// error.
    #[test]
    fn marker_shifted_fallback_degrades_body_text_instead_of_erroring() {
        use crate::lang::Tokenizer;
        let code = "pragma fitsh 1.0.0\ncontract C {\nfunction f() -> u64 { debug log('x', 1) return 1 }\n}\ndebug s {\n    function root_y() { }\n}\n";
        let (tokens, mut spans) = Tokenizer::new(code.as_bytes(), crate::test_address_policy())
            .parse_with_spans()
            .unwrap();
        // Sidecar spans that cannot address `code` in order: the body's
        // first token maps deeper into its line than the closing brace that
        // follows it. With the `debug` marker present the parsed stream is
        // not token-identical to `code`, so the exact-bounds path cannot
        // fire and the original mapping runs — it used to hard-error
        // `bounds inverted` here.
        let last = spans.len() - 1;
        for (i, s) in spans.iter_mut().enumerate() {
            if i == last {
                s.line = 6;
                s.col = 1;
            } else if s.line >= 5 {
                s.line = 6;
                s.col = 20;
            }
        }
        let fc = compile_with_rv64im_flavor_loaded(
            Some("m.test.fitsh"),
            code,
            LoadedCompile {
                files: vec!["m.test.fitsh".to_string()],
                file_lines: vec![vec![]],
                tokens,
                spans,
                only: None,
                header_checks_enabled: false,
            },
            &[],
            &[],
            &[],
            false,
            &[],
            false,
            crate::lang::syntax::GuardLevel::L2,
            false,
            &[],
            &crate::test_address_policy(),
        )
        .unwrap_or_else(|e| panic!("a non-addressable sidecar must degrade, not error: {e}"));
        let sec = &fc.tests_debug.sections[0];
        assert_eq!(sec.name, "s");
        assert!(
            sec.body_text.is_empty(),
            "degraded mode empties body_text: {:?}",
            sec.body_text
        );
        assert!(
            !sec.body_tokens.is_empty(),
            "body_tokens still carry the parse"
        );
    }
}
