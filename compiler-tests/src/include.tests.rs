#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("fitshc-include-{}-{tag}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn write(dir: &Path, name: &str, text: &str) -> PathBuf {
        let p = dir.join(name);
        std::fs::write(&p, text).unwrap();
        p
    }

    #[test]
    fn byte_ranges_keep_original_file_and_spelling_after_include() {
        let dir = tmp("source_ranges");
        let lib = r#"// 中文注释
function helper() -> bytes { return "abc" }"#;
        let source = "pragma fitsh 1.0.0\r\ncontract App { include \"Lib.fitsh\" function ping() -> u64 { return 10u64 } }";
        write(&dir, "Lib.fitsh", lib);
        let entry = write(&dir, "App.fitsh", source);
        let unit = load_source(&entry, source, &crate::test_address_policy()).unwrap();
        let slices: Vec<_> = unit
            .spans
            .iter()
            .map(|s| {
                let text = if s.file == 0 { source } else { lib };
                (s.file, &text[s.byte_range().unwrap()])
            })
            .collect();
        assert!(slices.contains(&(1, "helper")));
        assert!(slices.contains(&(1, r#""abc""#)));
        assert!(slices.contains(&(0, "10u64")));
    }

    #[test]
    fn splices_contract_include_and_strips_pragma() {
        let dir = tmp("splice");
        write(
            &dir,
            "Lib.fitsh",
            "pragma fitsh 1.0.0\nfunction helper() -> u64 { return 1 }\n",
        );
        let entry = write(
            &dir,
            "App.fitsh",
            "pragma fitsh 1.0.0\ncontract App {\n    include \"Lib.fitsh\"\n}\n",
        );
        let src = std::fs::read_to_string(&entry).unwrap();
        let (out, files) = expand_includes(&entry, &src, &crate::test_address_policy()).unwrap();
        assert!(out.contains("function helper()"), "{out}");
        assert!(!out.contains("include \"Lib.fitsh\""), "{out}");
        assert!(
            !out.contains("pragma fitsh 1.0.0\nfunction helper"),
            "{out}"
        );
        assert_eq!(files.len(), 1);
    }

    #[test]
    fn expands_debug_section_include_with_its_own_lines() {
        let dir = tmp("debug-inc");
        write(&dir, "frag.fitsh", "function root_ok() { assert true }\n");
        let entry = write(
            &dir,
            "t.test.fitsh",
            "pragma fitsh 1.0.0\ndebug S {\n    include \"frag.fitsh\"\n}\n",
        );
        let src = std::fs::read_to_string(&entry).unwrap();
        let loaded = load_source(&entry, &src, &crate::test_address_policy()).unwrap();
        assert!(
            loaded.text.contains("function root_ok()"),
            "{}",
            loaded.text
        );
        assert!(
            !loaded.text.contains("include \"frag.fitsh\""),
            "{}",
            loaded.text
        );
        assert!(loaded.includes.iter().any(|p| p.ends_with("frag.fitsh")));
        let frag = loaded
            .spans
            .iter()
            .zip(loaded.tokens.iter())
            .find(|(_, t)| matches!(t, Token::Identifier(w) if w == "root_ok"))
            .map(|(s, _)| *s)
            .expect("root_ok token");
        assert_eq!(frag.line, 1, "included token keeps the fragment line");
        assert_ne!(frag.file, 0);
        assert!(loaded.files[frag.file as usize].ends_with("frag.fitsh"));
    }

    #[test]
    fn strips_only_the_pragma_fitsh_directive() {
        let dir = tmp("pragma-exact");
        // `pragma_x` is an ordinary identifier, not the directive: the line
        // must survive the splice (it used to be swallowed whole, so the
        // definition below reported "not found: pragma_x").
        write(
            &dir,
            "Lib.fitsh",
            "pragma_x = 7\nfunction helper() -> u64 { return 1 }\n",
        );
        let entry = write(
            &dir,
            "App.fitsh",
            "pragma fitsh 1.0.0\ncontract App {\n    include \"Lib.fitsh\"\n}\n",
        );
        let src = std::fs::read_to_string(&entry).unwrap();
        let (out, _) = expand_includes(&entry, &src, &crate::test_address_policy()).unwrap();
        assert!(out.contains("pragma_x = 7"), "{out}");

        // Same for a non-directive token glued to `pragma`.
        write(
            &dir,
            "Pxy.fitsh",
            "pragmaXYZ fitsh 1.0.0\nfunction p() -> u64 { return 2 }\n",
        );
        let entry = write(
            &dir,
            "App2.fitsh",
            "pragma fitsh 1.0.0\ncontract App2 {\n    include \"Pxy.fitsh\"\n}\n",
        );
        let src = std::fs::read_to_string(&entry).unwrap();
        let (out, _) = expand_includes(&entry, &src, &crate::test_address_policy()).unwrap();
        assert!(out.contains("pragmaXYZ"), "{out}");
    }

    #[test]
    fn reports_cycle() {
        let dir = tmp("cycle");
        write(&dir, "A.fitsh", "include \"B.fitsh\"\n");
        write(&dir, "B.fitsh", "include \"A.fitsh\"\n");
        let a = dir.join("A.fitsh");
        let src = std::fs::read_to_string(&a).unwrap();
        let err = expand_includes(&a, &src, &crate::test_address_policy()).unwrap_err();
        assert!(err.contains("include cycle"), "{err}");
        assert!(err.contains("A.fitsh"), "{err}");
        assert!(err.contains("B.fitsh"), "{err}");
    }

    /// Golden T7  (load-face proof): an `include` inside a function body
    /// (depth ≥ 2) is NOT expanded and NO directed error fires at load time —
    /// the tokens survive verbatim into the spliced stream (now as the hard
    /// keyword plus its path string).
    #[test]
    fn t7_c10_function_body_include_stays_unexpanded_at_load() {
        let dir = tmp("t7c10-load");
        write(
            &dir,
            "frag.fitsh",
            "function injected() -> u64 { return 1 }\n",
        );
        let entry = write(
            &dir,
            "App.fitsh",
            "pragma fitsh 1.0.0\ncontract App {\n    function f() -> u64 {\n        include \"frag.fitsh\"\n        return 2\n    }\n}\n",
        );
        let src = std::fs::read_to_string(&entry).unwrap();
        let loaded = load_source(&entry, &src, &crate::test_address_policy())
            .expect("a function-body include must not error at load");
        assert!(
            loaded.text.contains("include \"frag.fitsh\""),
            "the include must stay unexpanded: {}",
            loaded.text
        );
        assert!(
            !loaded.text.contains("function injected"),
            "the fragment must not splice in: {}",
            loaded.text
        );
        assert!(
            loaded.includes.is_empty(),
            "no file loads for an unexpanded include"
        );
    }

    /// Golden T7  (compile-face proof): with `include` a hard keyword, the
    /// unexpanded function-body include fails the compile deterministically
    /// as a keyword-misuse diagnostic — the function body's expression parser
    /// answers `unsupported token 'include'` (the old unknown-function
    /// wording answered only while `include` was an ordinary identifier).
    #[test]
    fn t7_c10_unexpanded_include_fails_as_keyword_misuse() {
        let dir = tmp("t7c10-compile");
        write(
            &dir,
            "frag.fitsh",
            "function injected() -> u64 { return 1 }\n",
        );
        let entry = write(
            &dir,
            "App.fitsh",
            "pragma fitsh 1.0.0\ncontract App {\n    function f() -> u64 {\n        include \"frag.fitsh\"\n        return 2\n    }\n}\n",
        );
        let src = std::fs::read_to_string(&entry).unwrap();
        let loaded = load_source(&entry, &src, &crate::test_address_policy()).expect("load face");
        let err = match crate::vm::fitshc::compile_with_names(
            &loaded.text,
            &[],
            &crate::test_address_policy(),
        ) {
            Ok(_) => panic!("an unexpanded function-body include must fail the compile"),
            Err(e) => e.to_string(),
        };
        assert!(err.contains("unsupported token 'include'"), "{err}");
    }

    /// Golden T7  (raw-bytecode face, audit §6b): an unexpanded include in
    /// a `function bytecode` body rides the assembler, which reads the
    /// keyword as the mnemonic word `include` and answers its deterministic
    /// unknown-word error (never a splice, never a silent pass).
    #[test]
    fn t7_c10_bytecode_body_include_fails_as_unknown_mnemonic() {
        let dir = tmp("t7c10-bytecode");
        write(
            &dir,
            "frag.fitsh",
            "function injected() -> u64 { return 1 }\n",
        );
        let entry = write(
            &dir,
            "App.fitsh",
            "pragma fitsh 1.0.0\ncontract App {\n    function bytecode f() {\n        include \"frag.fitsh\"\n    }\n}\n",
        );
        let src = std::fs::read_to_string(&entry).unwrap();
        let loaded = load_source(&entry, &src, &crate::test_address_policy()).expect("load face");
        let err = match crate::vm::fitshc::compile_with_names(
            &loaded.text,
            &[],
            &crate::test_address_policy(),
        ) {
            Ok(_) => panic!("a bytecode-body include must fail the compile"),
            Err(e) => e.to_string(),
        };
        // asm_pretty: the keyword renders as the mnemonic word `include`,
        // which no Bytecode::parse_intro matches.
        assert!(err.contains("bytecode include not found"), "{err}");
    }

    // ------------------------------------------------------------------
    // Per-scope dedup
    // ------------------------------------------------------------------

    /// Same file, one debug section, twice: the second include is a no-op —
    /// the fragment splices once.
    #[test]
    fn repeat_include_in_one_scope_is_a_noop() {
        let dir = tmp("dedup-repeat");
        write(&dir, "frag.fitsh", "const FROM_FRAG = 1\n");
        let entry = write(
            &dir,
            "t.test.fitsh",
            "pragma fitsh 1.0.0\ndebug S {\n    include \"frag.fitsh\"\n    include \"frag.fitsh\"\n}\n",
        );
        let src = std::fs::read_to_string(&entry).unwrap();
        let loaded = load_source(&entry, &src, &crate::test_address_policy()).unwrap();
        assert_eq!(
            loaded.text.matches("FROM_FRAG").count(),
            1,
            "the fragment splices exactly once: {}",
            loaded.text
        );
        assert_eq!(loaded.includes.len(), 1, "one load");
    }

    /// Two debug sections each including the same fragment: the scopes are
    /// independent — each section gets its own splice.
    #[test]
    fn two_sections_each_get_the_fragment() {
        let dir = tmp("dedup-two-segments");
        write(&dir, "frag.fitsh", "function shared() { }\n");
        let entry = write(
            &dir,
            "t.test.fitsh",
            "pragma fitsh 1.0.0\ndebug S1 {\n    include \"frag.fitsh\"\n}\ndebug S2 {\n    include \"frag.fitsh\"\n}\n",
        );
        let src = std::fs::read_to_string(&entry).unwrap();
        let loaded = load_source(&entry, &src, &crate::test_address_policy()).unwrap();
        assert_eq!(
            loaded.text.matches("function shared").count(),
            2,
            "each section splices the fragment: {}",
            loaded.text
        );
    }

    /// Diamond inside ONE scope: the section includes B and C, and B and C
    /// each include D — D splices once (all of it is the section's scope).
    #[test]
    fn diamond_inside_one_scope_merges_once() {
        let dir = tmp("dedup-diamond-one-scope");
        write(&dir, "d.frag", "const FROM_D = 1\n");
        write(&dir, "b.frag", "include \"d.frag\"\nconst FROM_B = 1\n");
        write(&dir, "c.frag", "include \"d.frag\"\nconst FROM_C = 1\n");
        let entry = write(
            &dir,
            "t.test.fitsh",
            "pragma fitsh 1.0.0\ndebug S {\n    include \"b.frag\"\n    include \"c.frag\"\n}\n",
        );
        let src = std::fs::read_to_string(&entry).unwrap();
        let loaded = load_source(&entry, &src, &crate::test_address_policy()).unwrap();
        assert_eq!(
            loaded.text.matches("FROM_D").count(),
            1,
            "D merges once through the diamond: {}",
            loaded.text
        );
        assert!(loaded.text.contains("FROM_B"));
        assert!(loaded.text.contains("FROM_C"));
    }

    /// Diamond across DIFFERENT scopes: two sections sharing the same B/C/D
    /// fragments each assemble their own copy — fine, not a cycle.
    #[test]
    fn diamond_across_scopes_is_fine() {
        let dir = tmp("dedup-diamond-two-scopes");
        write(&dir, "d.frag", "const FROM_D = 1\n");
        write(&dir, "b.frag", "include \"d.frag\"\nconst FROM_B = 1\n");
        write(&dir, "c.frag", "include \"d.frag\"\nconst FROM_C = 1\n");
        let entry = write(
            &dir,
            "t.test.fitsh",
            "pragma fitsh 1.0.0\ndebug S1 {\n    include \"b.frag\"\n}\ndebug S2 {\n    include \"c.frag\"\n}\n",
        );
        let src = std::fs::read_to_string(&entry).unwrap();
        let loaded = load_source(&entry, &src, &crate::test_address_policy()).unwrap();
        assert!(loaded.text.contains("FROM_B"), "{}", loaded.text);
        assert!(loaded.text.contains("FROM_C"), "{}", loaded.text);
        assert_eq!(
            loaded.text.matches("FROM_D").count(),
            2,
            "each scope assembles its own D: {}",
            loaded.text
        );
    }

    /// A back-edge inside one scope (A → B → A) is a cycle, reported
    /// `A -> B -> A`.
    #[test]
    fn back_edge_inside_one_scope_is_a_cycle() {
        let dir = tmp("dedup-cycle");
        write(
            &dir,
            "t.test.fitsh",
            "pragma fitsh 1.0.0\ndebug S {\n    include \"b.frag\"\n}\n",
        );
        write(&dir, "b.frag", "include \"t.test.fitsh\"\n");
        let entry = dir.join("t.test.fitsh");
        let src = std::fs::read_to_string(&entry).unwrap();
        let err = load_source(&entry, &src, &crate::test_address_policy()).unwrap_err();
        assert!(err.contains("include cycle"), "{err}");
        assert!(err.contains("->"), "{err}");
    }

    /// A two-file back-edge INSIDE one debug-section scope (A → B → A, the
    /// corpus `cyc.test.fitsh` shape) is a cycle: the expansion-stack check
    /// runs before the per-scope dedup, so the scope set must not absorb the
    /// closing edge as a no-op (that used to compile green).
    #[test]
    fn two_file_cycle_inside_one_scope_errors() {
        let dir = tmp("dedup-cycle-two-file");
        write(&dir, "frag_a.frag", "include \"frag_b.frag\"\n");
        write(&dir, "frag_b.frag", "include \"frag_a.frag\"\n");
        let entry = write(
            &dir,
            "t.test.fitsh",
            "pragma fitsh 1.0.0\ndebug S {\n    include \"frag_a.frag\"\n    function root_y() { }\n}\n",
        );
        let src = std::fs::read_to_string(&entry).unwrap();
        let err = load_source(&entry, &src, &crate::test_address_policy()).unwrap_err();
        assert!(err.contains("include cycle"), "{err}");
        assert!(err.contains("frag_a"), "{err}");
        assert!(err.contains("frag_b"), "{err}");
        assert!(err.contains("->"), "{err}");
    }

    /// The same shape WITHOUT the closing back-edge is still per-scope
    /// dedup: the section includes A (which splices B), then includes B
    /// directly — B merges once and no cycle fires (B is no longer on the
    /// expansion stack when the repeat arrives).
    #[test]
    fn repeat_after_chain_without_back_edge_still_dedups() {
        let dir = tmp("dedup-chain-repeat");
        write(
            &dir,
            "frag_a.frag",
            "include \"frag_b.frag\"\nconst FROM_A = 1\n",
        );
        write(&dir, "frag_b.frag", "const FROM_B = 1\n");
        let entry = write(
            &dir,
            "t.test.fitsh",
            "pragma fitsh 1.0.0\ndebug S {\n    include \"frag_a.frag\"\n    include \"frag_b.frag\"\n    function root_y() { }\n}\n",
        );
        let src = std::fs::read_to_string(&entry).unwrap();
        let loaded = load_source(&entry, &src, &crate::test_address_policy()).unwrap();
        assert_eq!(
            loaded.text.matches("FROM_B").count(),
            1,
            "B merges once: {}",
            loaded.text
        );
        assert!(loaded.text.contains("FROM_A"), "{}", loaded.text);
    }

    /// The same fragment under two contract blocks: each block is its own
    /// scope and gets the splice; a repeat within ONE block is a no-op.
    #[test]
    fn contract_block_scopes_are_independent() {
        let dir = tmp("dedup-blocks");
        write(
            &dir,
            "frag.fitsh",
            "function helper() -> u64 { return 1 }\n",
        );
        let entry = write(
            &dir,
            "App.fitsh",
            "pragma fitsh 1.0.0\ncontract A {\n    include \"frag.fitsh\"\n}\ncontract B {\n    include \"frag.fitsh\"\n    include \"frag.fitsh\"\n}\n",
        );
        let src = std::fs::read_to_string(&entry).unwrap();
        let loaded = load_source(&entry, &src, &crate::test_address_policy()).unwrap();
        assert_eq!(
            loaded.text.matches("function helper").count(),
            2,
            "each block splices the fragment once: {}",
            loaded.text
        );
    }

    /// File-top dedup: the whole top level of the compilation is one scope —
    /// a file reached through two different top-level chains merges once
    /// (the file-level diamond).
    #[test]
    fn file_top_diamond_merges_once() {
        let dir = tmp("dedup-top-diamond");
        write(&dir, "d.frag", "function d() { }\n");
        write(&dir, "b.frag", "include \"d.frag\"\nfunction b() { }\n");
        write(&dir, "c.frag", "include \"d.frag\"\nfunction c() { }\n");
        let entry = write(
            &dir,
            "App.fitsh",
            "pragma fitsh 1.0.0\ninclude \"b.frag\"\ninclude \"c.frag\"\ncontract App {\n    function f() -> u64 { return 1 }\n}\n",
        );
        let src = std::fs::read_to_string(&entry).unwrap();
        let loaded = load_source(&entry, &src, &crate::test_address_policy()).unwrap();
        assert_eq!(
            loaded.text.matches("function d").count(),
            1,
            "the file-top diamond merges D once: {}",
            loaded.text
        );
        assert!(loaded.text.contains("function b"));
        assert!(loaded.text.contains("function c"));
    }

    /// A fragment included at file top AND inside a debug section: different
    /// scopes — both splices happen.
    #[test]
    fn file_top_and_section_scopes_are_independent() {
        let dir = tmp("dedup-top-vs-section");
        write(&dir, "frag.fitsh", "function shared() { }\n");
        let entry = write(
            &dir,
            "t.test.fitsh",
            "pragma fitsh 1.0.0\ninclude \"frag.fitsh\"\ndebug S {\n    include \"frag.fitsh\"\n}\n",
        );
        let src = std::fs::read_to_string(&entry).unwrap();
        let loaded = load_source(&entry, &src, &crate::test_address_policy()).unwrap();
        assert_eq!(
            loaded.text.matches("function shared").count(),
            2,
            "{}",
            loaded.text
        );
    }

    // ------------------------------------------------------------------
    // Splice span sidecar vs section body bounds (corpus C2a BUG-2)
    // ------------------------------------------------------------------

    /// A debug segment that SPLICES a fragment and then fails a
    /// declaration-area check reports the DIRECTED error — the missing
    /// `lib test = 254` slot — never a bogus bounds diagnostic. Spliced
    /// tokens keep their original per-file spans, so the vm's bounds
    /// extraction must not derive them by mapping those spans through the
    /// spliced text's line starts: on a net line delta (here the comment-only
    /// fragment plus the blank line shrink the body by one line, so the
    /// body's first entry-owned token and the closing brace land out of
    /// order) the old derivation failed the whole compile with `section body
    /// bounds inverted` / `end position out of range` and masked the real
    /// error.
    #[test]
    #[cfg(feature = "simulation")]
    fn spliced_segment_missing_lib_slot_reports_the_directed_error() {
        let dir = tmp("splice-missing-lib");
        write(&dir, "frag.frag", "// segment prelude comment\n");
        let entry = write(
            &dir,
            "t.test.fitsh",
            "pragma fitsh 1.0.0\ndebug S {\n    include \"frag.frag\"\n\n    function root_y() { test.height() }\n}\n",
        );
        let err =
            match crate::testrt_front::prepare_file(&entry, "{}", &crate::test_address_policy()) {
                Ok(_) => panic!("a segment using `test.` without `lib test = 254` must fail"),
                Err(e) => e,
            };
        assert!(
            !err.contains("bounds inverted"),
            "the splice must not invert the section bounds: {err}"
        );
        assert!(
            !err.contains("out of range"),
            "the splice must not misplace the section bounds: {err}"
        );
        assert!(err.contains("lib test = 254"), "{err}");
    }

    /// The law that stays: a spliced segment WITH the `lib main` / `lib test`
    /// pair present still prepares green (the splice itself never breaks a
    /// valid section), on the same line-delta shape as the directed-error
    /// pin above.
    #[test]
    #[cfg(feature = "simulation")]
    fn spliced_segment_with_lib_pair_prepares_green() {
        let dir = tmp("splice-with-lib-pair");
        write(&dir, "frag.frag", "// segment prelude comment\n");
        let entry = write(
            &dir,
            "t.test.fitsh",
            "pragma fitsh 1.0.0\ndebug S {\n    lib main = 255\n    lib test = 254\n    include \"frag.frag\"\n\n    function root_y() { test.height() }\n}\n",
        );
        let pf = crate::testrt_front::prepare_file(&entry, "{}", &crate::test_address_policy())
            .unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(pf.sections.len(), 1);
        assert_eq!(pf.sections[0].section, "S");
    }
}
