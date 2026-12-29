#[cfg(test)]
mod runner_tests {
    use super::*;

    #[test]
    fn fragment_assert_reports_fragment_file_and_line() {
        let site = AssertSite {
            text: "assert x > 100".into(),
            file: "inc_frag.fitsh".into(),
            line: 2,
        };
        assert_eq!(
            site.render(),
            "inc_frag.fitsh:2: assert failed: assert x > 100"
        );
    }

    #[test]
    fn rewrite_emits_the_line_as_the_require_value() {
        use crate::vm::KwTy;
        use crate::vm::Token;
        use crate::vm::lang::Tokenizer;
        let src = "assert x == 1\n"; // line 1
        let (tokens, spans) = Tokenizer::new(src.as_bytes(), crate::test_address_policy())
            .parse_with_spans()
            .unwrap();
        let (out, _) = crate::vm::fitshc::call_body::rewrite_asserts(&tokens, &spans).unwrap();
        // Rewriter output: require <1>, x == 1 ..
        assert!(matches!(out[0], Token::Keyword(KwTy::Require)));
        assert_eq!(out[1], Token::Integer(1));
    }
}
