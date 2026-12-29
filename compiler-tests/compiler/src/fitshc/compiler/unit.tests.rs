#[cfg(test)]
mod tests {
    use super::*;

    fn prepared(code: &str, only: Option<Flavor>) -> CompilationUnit {
        let (tokens, _) = Tokenizer::new(code.as_bytes(), crate::test_address_policy())
            .parse_with_spans()
            .unwrap();
        CompilationUnit::prepare(
            None,
            LoadedCompile {
                tokens,
                spans: vec![],
                files: vec![],
                file_lines: vec![],
                only,
                header_checks_enabled: false,
            },
        )
        .unwrap()
    }

    #[test]
    fn dual_stream_matches_independent_flavor_selection() {
        let code =
            "contract D { function debug f() { return 1 } function release f() { return 2 } }";
        let debug = prepared(code, Some(Flavor::Debug));
        let release = prepared(code, Some(Flavor::Release));
        let unit = prepared(code, None);
        assert_ne!(debug.tokens, release.tokens);
        assert_eq!(unit.tokens, [debug.tokens, release.tokens].concat());
        assert_eq!(unit.spans.len(), unit.tokens.len());
        assert_eq!(unit.spans, [debug.spans, release.spans].concat());
    }

    #[test]
    fn one_index_serves_mixed_declarations_without_leaking_local_structs() {
        use crate::lang::syntax::GuardLevel;
        let unit=prepared("struct Shared { x:u8 }
            contract A { struct Left { a:u64 } function debug d() { return 1 } function rv64im ka(v:Left) -> bytes { return v }
            function external plain() -> bytes }
            contract B { struct Right { b:u32 } function rv64im kb(v:Right) -> bytes { return v } }",None);
        assert!(unit.second.is_some());
        let bodies = unit.bodyless_functions().unwrap();
        assert_eq!(bodies.len(), 2);
        assert_eq!(bodies[0].name, "plain");
        let requests = unit.calc_requests().unwrap();
        assert_eq!(
            requests.iter().map(|r| r.name.as_str()).collect::<Vec<_>>(),
            ["ka", "kb", "ka", "kb"]
        );
        for (kernel, local, foreign) in [("kb", "Right", "Left"), ("ka", "Left", "Right")] {
            let env = unit.kernel_env(kernel, GuardLevel::L3).unwrap();
            assert!(env.schemas.contains_key("Shared") && env.schemas.contains_key(local));
            assert!(!env.schemas.contains_key(foreign));
            assert_eq!(env.param_l1.len(), 1);
        }
    }
}
