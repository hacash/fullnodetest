#[cfg(test)]
mod meta_tests {
    use super::*;

    fn parse(src: &str) -> Result<KernelMeta, String> {
        parse_kernel_meta(Path::new("kernel.rs"), src)
    }

    #[test]
    fn defaults_apply_when_no_header() {
        let m = parse("pub fn kernel(input: &[u8], out: &mut [u8]) -> usize { 0 }").unwrap();
        assert_eq!(m, KernelMeta::default());
        assert_eq!(m.profile, ProfileName::Rv64im);
        assert_eq!(m.profile_byte(), 0);
    }

    #[test]
    fn parses_all_keys_and_blank_lines() {
        let m = parse(
            "// fitshc: profile = rv64imb\n\n// some prose\n\n// fitshc: input_max = 64\n//   fitshc: output_max = 32\n//fitshc:mem_kib=16\n// fitshc: hash = true\n",
        )
        .unwrap();
        assert_eq!(m.profile, ProfileName::Rv64imb);
        assert_eq!(m.input_max, 64);
        assert_eq!(m.output_max, 32);
        assert_eq!(m.mem_kib, MemSpec::KiB(16));
        assert!(m.hash);
        assert_eq!(m.profile_byte(), 0b101);
        // Golden C8: the HASH profile's rejection lives at pack/verify
        // (`isa profile not admitted`), no meta-level pre-check anymore.
    }

    #[test]
    fn header_ends_at_first_code_line() {
        // A `// fitshc:` line after code must be ignored, not parsed.
        let m = parse(
            "pub fn kernel(_: &[u8], _: &mut [u8]) -> usize { 0 }\n// fitshc: profile = rv64im\n",
        )
        .unwrap();
        assert_eq!(m.profile, ProfileName::Rv64im);
    }

    #[test]
    fn legacy_calc_marker_is_a_directed_error() {
        // the pre-rename `// calc:` marker is rejected outright and the
        // error names the `// fitshc:` replacement (no compatibility window).
        let err = parse("// calc: profile = rv64im\n").unwrap_err();
        assert!(
            err.contains("legacy kernel metadata marker '// calc:'"),
            "{err}"
        );
        assert!(err.contains("write '// fitshc:'"), "{err}");
        assert!(err.contains("kernel.rs:1"), "{err}");

        // Any legacy line in the leading block errors, including one riding
        // below valid `// fitshc:` lines — and it carries the line number.
        let err = parse("// fitshc: profile = rv64im\n// calc: input_max = 8\n").unwrap_err();
        assert!(err.contains("legacy kernel metadata marker"), "{err}");
        assert!(err.contains("kernel.rs:2"), "{err}");

        // After the first code line the header is over: a legacy-shaped
        // comment stays inert prose (the directed error is header-scoped,
        // exactly like the old parser's ignore-after-code rule).
        let m = parse(
            "pub fn kernel(_: &[u8], _: &mut [u8]) -> usize { 0 }\n// calc: profile = rv64im\n",
        )
        .unwrap();
        assert_eq!(m, KernelMeta::default());
    }

    #[test]
    fn fitsh_body_meta_reads_the_fitshc_marker() {
        // Dual-parser check, inline-body front end: `function rv64im` body
        // metadata rides the same `// fitshc:` schema as the .rs kernels.
        let src = "contract K {\n    function rv64im f(data: bytes) -> bytes {\n        // fitshc: profile = rv64im\n        // fitshc: input_max = 128\n        return data\n    }\n}\n";
        let meta = fitsh_body_meta(Path::new("k.fitsh"), src, "f").unwrap();
        assert_eq!(meta.mode, crate::vm::ir::rv64::Rv64Mode::Im);
        assert_eq!(meta.input_max, 128);

        // The legacy marker inside an inline body is the same directed error.
        let src = "contract K {\n    function rv64im f(data: bytes) -> bytes {\n        // calc: profile = rv64im\n        return data\n    }\n}\n";
        let err = fitsh_body_meta(Path::new("k.fitsh"), src, "f").unwrap_err();
        assert!(
            err.contains("legacy kernel metadata marker '// calc:'"),
            "{err}"
        );
        assert!(err.contains("write '// fitshc:'"), "{err}");
        assert!(err.contains("k.fitsh:2"), "{err}");
    }

    #[test]
    fn rejects_unknown_duplicate_and_malformed() {
        assert!(
            parse("// fitshc: turbo = 1\n")
                .unwrap_err()
                .contains("unknown")
        );
        assert!(
            parse("// fitshc: profile = rv64im\n// fitshc: profile = rv64imc\n")
                .unwrap_err()
                .contains("duplicate")
        );
        assert!(
            parse("// fitshc: profile = avx512\n")
                .unwrap_err()
                .contains("unknown profile")
        );
        assert!(
            parse("// fitshc: input_max = big\n")
                .unwrap_err()
                .contains("input_max")
        );
        assert!(
            parse("// fitshc: output_max = 0\n")
                .unwrap_err()
                .contains("output_max")
        );
        assert!(
            parse("// fitshc: mem_kib = soon\n")
                .unwrap_err()
                .contains("mem_kib")
        );
        assert!(
            parse("// fitshc: hash = maybe\n")
                .unwrap_err()
                .contains("hash")
        );
        assert!(
            parse("// fitshc: broken\n")
                .unwrap_err()
                .contains("malformed")
        );
    }

    #[test]
    fn errors_carry_file_and_line() {
        let err = parse_kernel_meta(
            Path::new("/x/hash.rs"),
            "// fitshc: profile = rv64imc\n// fitshc: turbo = 1\n",
        )
        .unwrap_err();
        assert!(err.contains("/x/hash.rs:2"), "{err}");
    }

    #[test]
    fn block_comment_license_header_is_skipped() {
        let src = "/*\n * Copyright (c) 2026 nobody\n * SPDX-License-Identifier: MIT\n */\n// fitshc: profile = rv64imb\npub fn kernel(_: &[u8], _: &mut [u8]) -> usize { 0 }\n";
        let m = parse(src).unwrap();
        assert_eq!(m.profile, ProfileName::Rv64imb);
        // Single-line block comment + same-line close.
        let m2 = parse("/* header */\n// fitshc: input_max = 8\npub fn kernel(_: &[u8], _: &mut [u8]) -> usize { 0 }").unwrap();
        assert_eq!(m2.input_max, 8);
        assert_eq!(m2.profile, ProfileName::Rv64im);
    }

    #[test]
    fn infer_kernel_has_input_matches_both_shapes() {
        assert_eq!(
            infer_kernel_has_input(
                "// fitshc: profile = rv64im\npub fn hash(input: &[u8], out: &mut [u8]) -> usize { 0 }",
                "hash"
            )
            .unwrap(),
            true
        );
        assert_eq!(
            infer_kernel_has_input("pub fn tick( out : & mut [u8] ) -> usize { 0 }", "tick")
                .unwrap(),
            false
        );
        // `_input: &[u8]` counts as the input form (name is arbitrary).
        assert_eq!(
            infer_kernel_has_input(
                "pub fn hash(_input: &[u8], out: &mut [u8]) -> usize { 0 }",
                "hash"
            )
            .unwrap(),
            true
        );
        // Prefixed names must not match (`fn hashing` is not `fn hash`).
        assert!(
            infer_kernel_has_input(
                "pub fn hashing(input: &[u8], out: &mut [u8]) -> usize { 0 }",
                "hash"
            )
            .is_err()
        );
        // Wrong shapes error with the expected signatures.
        let err = infer_kernel_has_input("pub fn hash(x: u32) -> u32 { x }", "hash").unwrap_err();
        assert!(err.contains("input: &[u8]"), "{err}");
        assert!(infer_kernel_has_input("pub fn other() {}", "hash").is_err());
    }

    #[test]
    fn infer_ignores_fn_mentions_in_comments_and_literals() {
        // A doc comment before the real definition must not shadow it.
        let src = "/// Usage: `fn hash()` is not this one.\n\
                   // fn hash(x: u32)\n\
                   /* fn hash(y: u32) */\n\
                   const NOTE: &str = \"fn hash(z: u32)\";\n\
                   pub fn hash(input: &[u8], out: &mut [u8]) -> usize { 0 }";
        assert_eq!(infer_kernel_has_input(src, "hash").unwrap(), true);

        // Raw strings and char literals are skipped too.
        let src = "const A: &str = r#\"fn hash(q: u32)\"#;\n\
                   const B: char = 'f';\n\
                   pub fn tick(out: &mut [u8]) -> usize { 0 }";
        assert_eq!(infer_kernel_has_input(src, "tick").unwrap(), false);

        // Truncated input must not panic (used to index past `fn`).
        for src in ["fn", "fn hash", "pub fn hash(", "/* fn hash", "'"] {
            assert!(infer_kernel_has_input(src, "hash").is_err(), "{src:?}");
        }
    }
}
