#[cfg(test)]
mod fmt_raw_identifier_tests {
    use super::format_source;

    /// §7.3.1: raw identifiers survive the formatter verbatim (escape kept,
    /// idempotent), including keyword-named names and selector positions.
    #[test]
    fn raw_identifiers_format_verbatim_and_idempotent() {
        let src = "pragma fitsh 1.0.0\ncontract C {\n    function `release`(n: u64) -> u64 {\n        var `debug` = n\n        return self.`release`(`debug`)\n    }\n}\n";
        let once = format_source(src, false).expect("formats");
        let twice = format_source(&once, false).expect("re-formats");
        assert_eq!(once, twice, "fmt is idempotent on raw identifiers");
        for piece in [
            "function `release`(n: u64) -> u64",
            "var `debug` = n",
            "self.`release`(`debug`)",
        ] {
            assert!(once.contains(piece), "missing {piece:?} in:\n{once}");
        }
    }

    /// An unclosed raw identifier answers the directed lexical error (same
    /// wording family as the vm tokenizer).
    #[test]
    fn unclosed_raw_identifier_is_a_directed_error() {
        let err = format_source(
            "pragma fitsh 1.0.0\ncontract C { function `release() { } }\n",
            false,
        )
        .expect_err("unclosed backtick must fail");
        assert!(err.contains("raw identifier format invalid"), "{err}");
    }
}
