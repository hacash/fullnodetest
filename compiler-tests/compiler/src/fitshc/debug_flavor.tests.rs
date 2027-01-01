#[cfg(test)]
mod flavor_tests {
    use super::*;
    use crate::lang::Tokenizer;

    fn strip(src: &str, flavor: Flavor) -> Ret<(Vec<Token>, FlavorInfo)> {
        let (tokens, spans) =
            Tokenizer::new(src.as_bytes(), crate::test_address_policy()).parse_with_spans()?;
        let (out, _, info) = strip_for_flavor(tokens, spans, flavor, Some("t.fitsh"))?;
        Ok((out, info))
    }

    fn tokenize(src: &str) -> Vec<Token> {
        Tokenizer::new(src.as_bytes(), crate::test_address_policy())
            .parse()
            .unwrap()
    }

    /// Soft separators (`,`) are normalized by the tokenizer, so expected
    /// sources may not carry stray commas.
    fn assert_tokens_eq(got: &[Token], want_src: &str) {
        let want = tokenize(want_src);
        assert_eq!(
            got, want,
            "\ngot:  {got:?}\nwant: {want:?}\nwant src: {want_src}"
        );
    }

    #[test]
    fn no_markers_pass_through_identically() {
        let src = "pragma fitsh 1.0.0\ncontract C {\n    function f() -> u64 { return 1 }\n}\ndebug sec { test t { call { } } }\n";
        for flavor in [Flavor::Debug, Flavor::Release] {
            let (tokens, spans) = Tokenizer::new(src.as_bytes(), crate::test_address_policy())
                .parse_with_spans()
                .unwrap();
            let (out, out_spans, info) = strip_for_flavor(tokens, spans, flavor, None).unwrap();
            let (want, want_spans) = Tokenizer::new(src.as_bytes(), crate::test_address_policy())
                .parse_with_spans()
                .unwrap();
            assert_eq!(out, want, "{flavor:?}");
            assert_eq!(out_spans, want_spans);
            assert!(!info.markers_present);
        }
    }

    const BASE: &str = "pragma fitsh 1.0.0\ncontract C {\n    function f(x: u64) -> u64 {\n        var a = 0\n        debug a = a + 2\n        release a = a + 1\n        release {\n            a += 3\n        }\n        debug {\n            log('d', [a, a * 2])\n        }\n        log('a', a)\n        return a\n    }\n}\n";

    #[test]
    fn statements_and_blocks_split_by_flavor() {
        let (rel, info) = strip(BASE, Flavor::Release).unwrap();
        assert!(info.markers_present);
        // 'a' is a single character, so it keeps the Character token form
        assert_tokens_eq(
            &rel,
            "pragma fitsh 1.0.0 contract C { function f ( x : u64 ) -> u64 { var a = 0 a = a + 1 a += 3 log ( 'a' , a ) return a } }",
        );
        let (dbg, _) = strip(BASE, Flavor::Debug).unwrap();
        assert_tokens_eq(
            &dbg,
            "pragma fitsh 1.0.0 contract C { function f ( x : u64 ) -> u64 { var a = 0 a = a + 2 log ( 'd' , [ a , a * 2 ] ) log ( 'a' , a ) return a } }",
        );
    }

    /// `print` is no longer a keyword. Every occurrence is generic
    /// unknown syntax — a deterministic compile failure in plain code,
    /// inside debug code, and inside a macro body (the body expands
    /// unprocessed), in both flavors. No print-specific diagnostic remains.
    #[test]
    fn print_is_not_a_keyword_fails_everywhere() {
        let sources = [
            // plain code
            "pragma fitsh 1.0.0\ncontract C {\n    function f() { print 1 }\n}\n",
            // inside a debug statement
            "pragma fitsh 1.0.0\ncontract C {\n    function f() { debug print 1 }\n}\n",
            // inside a debug block
            "pragma fitsh 1.0.0\ncontract C {\n    function f() { debug { print 1 } }\n}\n",
            // inside a `function debug` half
            "pragma fitsh 1.0.0\ncontract C {\n    function debug f() { print 1 }\n}\n",
            // inside a macro body (only expands — and fails — when called)
            "pragma fitsh 1.0.0\ncontract C {\n    define m($v) {\n        print $v\n    }\n    function f() { m(1) }\n}\n",
        ];
        for src in sources {
            let err =
                match crate::fitshc::compile_with_rv64im(src, &[], &crate::test_address_policy()) {
                    Ok(_) => panic!("'print' must fail as unknown syntax: {src}"),
                    Err(e) => e.to_string(),
                };
            assert!(
                !err.contains("'print' is only legal"),
                "print-specific legality diagnostic survived: {err}"
            );
            assert!(
                !err.contains("'print' is not legal inside a macro body"),
                "print-specific macro diagnostic survived: {err}"
            );
        }
    }

    /// A macro body with a nested composite literal must close on
    /// ITS OWN brace, not the literal's.  The old first-`}` law ended the
    /// scan mid-body, the macro's closing brace then closed the contract
    /// early, and the `function debug` after the define was recorded with
    /// contract `""` instead of `C`. (T11: the inner literal is written in
    /// the spaced form — the tight `1:2` spelling is now an amount literal.)
    #[test]
    fn macro_body_brace_depth_keeps_contract_attribution() {
        let src = "pragma fitsh 1.0.0\ncontract C {\n    define m($o) {\n        bind $o = { 1 : 2 }\n    }\n    function debug x() { }\n}\n";
        let want_debug_only = vec![("C".to_string(), "x".to_string())];
        let (dbg, info) = strip(src, Flavor::Debug).unwrap();
        assert_eq!(info.debug_only_funcs, want_debug_only);
        let (rel, info2) = strip(src, Flavor::Release).unwrap();
        assert_eq!(info2.debug_only_funcs, want_debug_only);
        // Kept artifact: the define passes through opaquely, inner braces
        // intact; the marker is stripped from the kept half.
        assert_tokens_eq(
            &dbg,
            "pragma fitsh 1.0.0 contract C { define m ( $o ) { bind $o = { 1 : 2 } } function x ( ) { } }",
        );
        assert_tokens_eq(
            &rel,
            "pragma fitsh 1.0.0 contract C { define m ( $o ) { bind $o = { 1 : 2 } } }",
        );
    }

    /// Regression: a brace composite used as a call argument (`f(Point { x: 1 })`)
    /// sits at bracket depth > 0. The old depth-0-only rule ended the extent at
    /// the literal's `{`; the statement scanner then met the stranded `)` at
    /// depth 0 and returned without advancing — an infinite compile loop. The
    /// flavor strip must terminate and pass the tokens through unchanged.
    #[test]
    fn composite_literal_call_arg_terminates_scan() {
        let src = "pragma fitsh 1.0.0\ncontract C {\n    function g() -> u64 {\n        var p = f(Point { x: 0, y: 1 })\n        return scale(b as Point, 1) as bytes\n    }\n}\n";
        for flavor in [Flavor::Debug, Flavor::Release] {
            let (out, _) = strip(src, flavor).unwrap();
            assert_tokens_eq(
                &out,
                "pragma fitsh 1.0.0 contract C { function g ( ) -> u64 { var p = f ( Point { x : 0 , y : 1 } ) return scale ( b as Point , 1 ) as bytes } }",
            );
        }
    }

    #[test]
    fn nested_value_blocks_stay_in_one_statement() {
        // The canonical body of an inlined early return may have several
        // statements inside an argument, followed by another field.
        let statement = "var p = Pair { left: ({ var x = 1 if x == 1 { ir_leave(2, { x += 1 x }) } x }), right: 2 }";
        let start = "pragma fitsh 1.0.0 contract C { function f() {";
        let end = "return 9 } }";
        let plain = format!("{start} {statement} {end}");
        for flavor in [Flavor::Debug, Flavor::Release] {
            assert_tokens_eq(&strip(&plain, flavor).unwrap().0, &plain);
            let marked = format!("{start} debug {statement} release log(3) {end}");
            let expected = match flavor {
                Flavor::Debug => plain.clone(),
                Flavor::Release => format!("{start} log(3) {end}"),
            };
            assert_tokens_eq(&strip(&marked, flavor).unwrap().0, &expected);
        }
    }

    /// the marked-function name extraction skips the `inline`
    /// modifier — `function inline debug a()` records the name `a` (the old
    /// first-identifier law recorded the modifier `inline`).
    #[test]
    fn inline_modifier_skipped_in_marked_name_extraction() {
        let src = "pragma fitsh 1.0.0\ncontract C {\n    function inline debug a() { }\n}\n";
        let want = vec![("C".to_string(), "a".to_string())];
        let (dbg, info) = strip(src, Flavor::Debug).unwrap();
        assert_eq!(
            info.debug_only_funcs, want,
            "debug half keeps the real name"
        );
        let (rel, info2) = strip(src, Flavor::Release).unwrap();
        assert_eq!(info2.debug_only_funcs, want);
        assert_tokens_eq(
            &dbg,
            "pragma fitsh 1.0.0 contract C { function inline a ( ) { } }",
        );
        assert_tokens_eq(&rel, "pragma fitsh 1.0.0 contract C { }");
    }

    const PAIR: &str = "pragma fitsh 1.0.0\ncontract C {\n    function external debug tag(v: u64) { log('d', v) }\n    function external release tag(v: u64) { log('r', v) }\n    function debug only() { }\n    function plain() { }\n}\n";

    #[test]
    fn function_pairs_keep_one_half_each() {
        let (rel, info) = strip(PAIR, Flavor::Release).unwrap();
        assert_eq!(
            info.debug_only_funcs,
            vec![("C".to_string(), "only".to_string())]
        );
        assert!(info.release_only_funcs.is_empty());
        assert_tokens_eq(
            &rel,
            "pragma fitsh 1.0.0 contract C { function external tag ( v : u64 ) { log ( 'r' , v ) } function plain ( ) { } }",
        );

        let (dbg, info2) = strip(PAIR, Flavor::Debug).unwrap();
        assert_eq!(
            info2.debug_only_funcs,
            vec![("C".to_string(), "only".to_string())]
        );
        assert_tokens_eq(
            &dbg,
            "pragma fitsh 1.0.0 contract C { function external tag ( v : u64 ) { log ( 'd' , v ) } function only ( ) { } function plain ( ) { } }",
        );
    }

    #[test]
    fn pair_signature_mismatch_is_an_error() {
        let src = "pragma fitsh 1.0.0\ncontract C {\n    function debug tag(v: u64) { }\n    function release tag(v: u32) { }\n}\n";
        for flavor in [Flavor::Debug, Flavor::Release] {
            let err = match strip(src, flavor) {
                Ok(_) => panic!("expected pair mismatch ({flavor:?})"),
                Err(e) => e.to_string(),
            };
            assert!(err.contains("signatures differ"), "{err}");
            assert!(err.contains("'tag'"), "{err}");
        }
    }

    #[test]
    fn variables_named_debug_still_work() {
        let src = "pragma fitsh 1.0.0\ncontract C {\n    function f() -> u64 {\n        var debug = 3\n        debug = debug + 1\n        return debug(debug)\n    }\n}\n";
        for flavor in [Flavor::Debug, Flavor::Release] {
            let (out, info) = strip(src, flavor).unwrap();
            assert!(!info.markers_present, "{flavor:?}");
            assert_eq!(out, tokenize(src), "{flavor:?}");
        }
    }

    #[test]
    fn markers_inside_if_and_while_blocks() {
        let src = "pragma fitsh 1.0.0\ncontract C {\n    function f(x: u64) {\n        if x > 0 {\n            debug log(\"pos\", x)\n        } else if x < 0 {\n            release log(\"neg\", x)\n        } else {\n            log(\"zero\", x)\n        }\n        while x > 0 { debug x = x - 1 }\n    }\n}\n";
        let (rel, _) = strip(src, Flavor::Release).unwrap();
        assert_tokens_eq(
            &rel,
            "pragma fitsh 1.0.0 contract C { function f ( x : u64 ) { if x > 0 { } else if x < 0 { log ( \"neg\" , x ) } else { log ( \"zero\" , x ) } while x > 0 { } } }",
        );
        let (dbg, _) = strip(src, Flavor::Debug).unwrap();
        assert_tokens_eq(
            &dbg,
            "pragma fitsh 1.0.0 contract C { function f ( x : u64 ) { if x > 0 { log ( \"pos\" , x ) } else if x < 0 { } else { log ( \"zero\" , x ) } while x > 0 { x = x - 1 } } }",
        );
    }

    /// WA defect 1: a BARE type test in front of a block — `if a is u8 {` —
    /// must end its condition at the type name. The scanner used to keep
    /// waiting for an operand after `is`, so the block's `{` was read as a
    /// MAP LITERAL: the function body drifted and the whole file failed with
    /// `if statement missing '{' block`. `is`, `is not` and `as` all take a
    /// type name, so all three end the operand here.
    #[test]
    fn bare_is_type_condition_keeps_the_block_brace() {
        let src = "pragma fitsh 1.0.0\ncontract C {\n    function external ircode t(a: u64) -> u64 {\n        if a is u8 {\n            return 1\n        }\n        return 0\n    }\n}\n";
        for flavor in [Flavor::Debug, Flavor::Release] {
            let (out, _) = strip(src, flavor).unwrap();
            // No markers: the artifact is the input token stream verbatim.
            assert_eq!(out, tokenize(src), "{flavor:?}");
        }
    }

    /// The `is not <type>` short form and a cast condition (`as <type>`)
    /// carry the same operator/type tail — pin both spellings.
    #[test]
    fn bare_is_not_type_and_as_cast_conditions_keep_the_block_brace() {
        let src = "pragma fitsh 1.0.0\ncontract C {\n    function external ircode t(a: u64) -> u64 {\n        if a is not u8 {\n            return 1\n        }\n        if a as u8 == 1 {\n            return 2\n        }\n        while a as u8 > 0 {\n            a = a - 1\n        }\n        return 0\n    }\n}\n";
        for flavor in [Flavor::Debug, Flavor::Release] {
            let (out, _) = strip(src, flavor).unwrap();
            assert_eq!(out, tokenize(src), "{flavor:?}");
        }
    }

    /// The composite spellings (`is list`/`is map`/`is nil`, and the
    /// identifier-shaped `is compo`) and a test inside a marked statement
    /// keep working — the type-name fix must not regress the operand
    /// keywords that were already complete.
    #[test]
    fn is_composite_types_still_end_the_operand() {
        let src = "pragma fitsh 1.0.0\ncontract C {\n    function external t(a: bytes, b: u64) -> u64 {\n        if a is bytes {\n            debug log('b', b)\n        }\n        if b is nil {\n            return 0\n        }\n        if b is not nil {\n            return 1\n        }\n        if a is compo {\n            return 3\n        }\n        return 2\n    }\n}\n";
        let (rel, _) = strip(src, Flavor::Release).unwrap();
        assert_tokens_eq(
            &rel,
            "pragma fitsh 1.0.0 contract C { function external t ( a : bytes , b : u64 ) -> u64 { if a is bytes { } if b is nil { return 0 } if b is not nil { return 1 } if a is compo { return 3 } return 2 } }",
        );
        let (dbg, _) = strip(src, Flavor::Debug).unwrap();
        assert_tokens_eq(
            &dbg,
            "pragma fitsh 1.0.0 contract C { function external t ( a : bytes , b : u64 ) -> u64 { if a is bytes { log ( 'b' , b ) } if b is nil { return 0 } if b is not nil { return 1 } if a is compo { return 3 } return 2 } }",
        );
    }

    /// The pinning acceptance: the bare form and the parenthesized form are
    /// the SAME program — the whole-file compile yields identical contract
    /// bytes (the corpus worked around the defect by adding the parens).
    #[test]
    fn bare_and_parenthesized_is_type_compile_identically() {
        let bare = "pragma fitsh 1.0.0\ncontract C {\n    function external ircode t(a: u64) -> u64 {\n        if a is u8 {\n            return 1\n        }\n        return 0\n    }\n}\n";
        let parenthesized = "pragma fitsh 1.0.0\ncontract C {\n    function external ircode t(a: u64) -> u64 {\n        if (a is u8) {\n            return 1\n        }\n        return 0\n    }\n}\n";
        let bare_out = crate::fitshc::compile(bare, &crate::test_address_policy())
            .expect("bare `is <type>` form compiles");
        let paren_out = crate::fitshc::compile(parenthesized, &crate::test_address_policy())
            .expect("parenthesized form compiles");
        assert_eq!(
            bare_out.0.into_sto(),
            paren_out.0.into_sto(),
            "bare and parenthesized `is <type>` must compile to the same bytes"
        );
    }

    #[test]
    fn debug_code_errors_surface_in_both_flavors() {
        // A syntax error inside debug code must fail the compile in every
        // mode: pass 1 is the full debug compile, and the release artifact is
        // only built after it succeeded (so release can never hide debug
        // errors).
        let unclosed =
            "pragma fitsh 1.0.0\ncontract C {\n    function f() { debug { log('x', 1) }\n}\n";
        let err = match crate::fitshc::compile_with_rv64im(
            unclosed,
            &[],
            &crate::test_address_policy(),
        ) {
            Ok(_) => panic!("expected compile error for unclosed debug block"),
            Err(e) => e.to_string(),
        };
        assert!(err.contains("closed"), "{err}");
        let bad_stmt = "pragma fitsh 1.0.0\ncontract C {\n    function f() { debug var 3 }\n}\n";
        let err2 = match crate::fitshc::compile_with_rv64im(
            bad_stmt,
            &[],
            &crate::test_address_policy(),
        ) {
            Ok(_) => panic!("expected compile error for broken debug statement"),
            Err(e) => e.to_string(),
        };
        assert!(err2.contains("format invalid"), "{err2}");
    }

    #[test]
    fn release_artifact_matches_handwritten_stripped_source() {
        let with_markers = r##"pragma fitsh 1.0.0
contract C {
    function load(k: bytes) -> u64 {
        var v = storage_load(k)
        if v is nil {
            debug log("miss", k)
            return 0
        }
        debug log('v', v)
        release v = v + 1
        return v
    }
}
"##;
        // Note: only the `debug log(..)` statements are debug-marked; the
        // `return 0` below it stays unmarked (both flavors).
        let handwritten_release = r#"pragma fitsh 1.0.0
contract C {
    function load(k: bytes) -> u64 {
        var v = storage_load(k)
        if v is nil {
            return 0
        }
        v = v + 1
        return v
    }
}
"#;
        let handwritten_debug = r##"pragma fitsh 1.0.0
contract C {
    function load(k: bytes) -> u64 {
        var v = storage_load(k)
        if v is nil {
            log("miss", k)
            return 0
        }
        log('v', v)
        return v
    }
}
"##;
        let (rel, _) = strip(with_markers, Flavor::Release).unwrap();
        assert_tokens_eq(&rel, handwritten_release);
        let (dbg, _) = strip(with_markers, Flavor::Debug).unwrap();
        assert_tokens_eq(&dbg, handwritten_debug);
    }

    /// acceptance: the release artifact is byte-identical to compiling a
    /// source where debug statements/blocks, the debug-half function and the
    /// top-level debug section were deleted by hand (and the release-half
    /// bodies' markers removed).
    #[test]
    fn release_artifact_bytes_match_hand_stripped_compile() {
        let with_markers = r##"pragma fitsh 1.0.0
contract C {
    const RENT = 100

    function debug probe() { log('d', 1) }

    function external impl(n: u64) -> u64 {
        debug log("enter", n)
        var v = n
        debug {
            log("vv", [v, v * 2])
        }
        release v = v + 1
        release {
            v += 3
        }
        log('a', v)
        return v
    }

    function release probe() { log('r', 1) }
}

debug tests {
    test t { call { } }
}
"##;
        let hand_stripped = r#"pragma fitsh 1.0.0
contract C {
    const RENT = 100

    function external impl(n: u64) -> u64 {
        var v = n
        v = v + 1
        v += 3
        log('a', v)
        return v
    }

    function probe() { log('r', 1) }
}
"#;
        let a =
            crate::fitshc::compile_with_rv64im(with_markers, &[], &crate::test_address_policy())
                .unwrap_or_else(|e| panic!("with markers: {e}"))
                .0
                .into_sto();
        let b =
            crate::fitshc::compile_with_rv64im(hand_stripped, &[], &crate::test_address_policy())
                .unwrap_or_else(|e| panic!("hand stripped: {e}"))
                .0
                .into_sto();
        assert_eq!(
            field::Encode::encode(&a),
            field::Encode::encode(&b),
            "release artifact must equal the hand-stripped compile byte for byte"
        );
    }

    /// Function pairs: each artifact keeps exactly one half under the same
    /// selector, the debug-only function exists only in the debug artifact,
    /// and the two artifacts differ.
    #[test]
    fn pair_halves_index_per_artifact() {
        let src = r#"pragma fitsh 1.0.0
contract C {
    function external debug impl(n: u64) -> u64 { return n + 1 }
    function external release impl(n: u64) -> u64 { return n + 2 }
    function debug only() { log('d', 0) }
    function external stable() -> u64 { return 7 }
}
"#;
        let fc = super::super::compiler::compile_with_rv64im_flavor_at(
            Some("t.fitsh"),
            src,
            &[],
            &[],
            &[],
            false,
            &[],
            &crate::test_address_policy(),
        )
        .unwrap_or_else(|e| panic!("{e}"));
        let debug_sto = fc.debug.0.into_sto();
        let release_sto = fc.release.0.into_sto();
        assert_ne!(
            field::Encode::encode(&debug_sto),
            field::Encode::encode(&release_sto)
        );
        let impl_sign = crate::rt::calc_func_sign("impl");
        let stable_sign = crate::rt::calc_func_sign("stable");
        let only_sign = crate::rt::calc_func_sign("only");
        let find = |sto: &crate::contract::ContractSto, sign: [u8; 4]| {
            sto.userfuncs
                .iter()
                .find(|f| f.sign.0 == sign)
                .map(|f| f.code_stuff.data.clone())
        };
        let d_impl = find(&debug_sto, impl_sign).expect("debug artifact keeps the debug half");
        let r_impl =
            find(&release_sto, impl_sign).expect("release artifact keeps the release half");
        assert!(find(&debug_sto, stable_sign).is_some());
        assert!(find(&release_sto, stable_sign).is_some());
        // The debug-only function exists only in the debug artifact.
        assert!(find(&debug_sto, only_sign).is_some());
        assert!(find(&release_sto, only_sign).is_none());
        // The halves really are the two different bodies (n+1 vs n+2), seen
        // through the compiled bytecode, not just the table layout.
        assert_ne!(d_impl, r_impl);
        assert_eq!(
            fc.info.debug_only_funcs,
            vec![("C".to_string(), "only".to_string())]
        );
    }

    /// A debug/release marker inside an external (`.fi`) body file is
    /// stripped with the compile's flavor; the signature comparison sees the
    /// marker-free form on both sides, and a marked bodyless declaration
    /// pairs with a marked body file.
    #[test]
    fn external_body_file_carries_markers() {
        use super::super::state::{ExternalBody, ExternalHeader};
        let entry = r#"pragma fitsh 1.0.0
contract C {
    function debug probe()
    function external impl(n: u64) -> u64
}
"#;
        let probe_body = r#"function probe() {
    log('d', 0)
}
"#;
        let impl_body = r##"function external impl(n: u64) -> u64 {
    debug log("dbg", n)
    release log("rel", n)
    return n
}
"##;
        let bodies = [
            ExternalBody {
                name: "probe".to_string(),
                file: "probe.fi".to_string(),
                text: probe_body.to_string(),
            },
            ExternalBody {
                name: "impl".to_string(),
                file: "impl.fi".to_string(),
                text: impl_body.to_string(),
            },
        ];
        let fc = super::super::compiler::compile_with_rv64im_flavor_at(
            Some("t.fitsh"),
            entry,
            &[],
            &bodies,
            &[] as &[ExternalHeader],
            false,
            &[],
            &crate::test_address_policy(),
        )
        .unwrap_or_else(|e| panic!("{e}"));
        let debug_sto = fc.debug.0.into_sto();
        let release_sto = fc.release.0.into_sto();
        let sign = crate::rt::calc_func_sign("impl");
        let d = debug_sto
            .userfuncs
            .iter()
            .find(|f| f.sign.0 == sign)
            .expect("debug half");
        let r = release_sto
            .userfuncs
            .iter()
            .find(|f| f.sign.0 == sign)
            .expect("release half");
        assert_ne!(d.code_stuff.data, r.code_stuff.data);
    }

    // Regression (audit): statement-level markers carried ONLY by a .fi body
    // — the entry token stream reports `markers_present == false`, and the
    // two-pass shortcut must not reuse pass 1 (debug statements) as the
    // release artifact.
    #[test]
    fn external_body_markers_force_release_pass() {
        use super::super::state::{ExternalBody, ExternalHeader};
        use field::Encode as _;
        let entry = r#"pragma fitsh 1.0.0
contract C {
    function external check() -> u64
}
"#;
        let body = r##"function external check() -> u64 {
    debug log("dbg", 1)
    return 7
}
"##;
        let stripped = r#"function external check() -> u64 {
    return 7
}
"#;
        let mk = |file: &str, text: &str| {
            vec![ExternalBody {
                name: "check".to_string(),
                file: file.to_string(),
                text: text.to_string(),
            }]
        };
        let fc = super::super::compiler::compile_with_rv64im_flavor_at(
            Some("t.fitsh"),
            entry,
            &[],
            &mk("check.fi", body),
            &[] as &[ExternalHeader],
            false,
            &[],
            &crate::test_address_policy(),
        )
        .unwrap_or_else(|e| panic!("{e}"));
        assert!(
            fc.info.markers_present,
            "body-only markers must surface in FlavorInfo"
        );
        // The release artifact compiles the hand-stripped body: the debug
        // statement must be gone (byte-identical sto).
        let fc_ref = super::super::compiler::compile_with_rv64im_flavor_at(
            Some("t.fitsh"),
            entry,
            &[],
            &mk("check.fi", stripped),
            &[] as &[ExternalHeader],
            false,
            &[],
            &crate::test_address_policy(),
        )
        .unwrap_or_else(|e| panic!("{e}"));
        let rel = fc.release.0.into_sto().encode();
        let rel_ref = fc_ref.release.0.into_sto().encode();
        assert_eq!(rel, rel_ref, "release must match the hand-stripped body");
        // The debug artifact keeps the debug statement (differs from release).
        let dbg = fc.debug.0.into_sto().encode();
        assert_ne!(dbg, rel, "debug artifact must keep the debug statement");
    }

    // ---------------- HVM: multi-argument abstract hooks ----------------

    /// A multi-argument hook must not interrupt the scan: marked functions
    /// *after* the hook keep their contract attribution (the pair works and
    /// the debug-only half is reported under "C"), and the hook bodies'
    /// markers are stripped like any function body's. Hooks both before and
    /// after the marked functions are covered (the pre-fix workaround
    /// layout — every marker before any hook — must stay green too).
    const MULTI_HOOK: &str = r##"pragma fitsh 1.0.0
contract C {
    abstract PermitHACD(to: address, count: u32, names: bytes) {
        debug log("permit", count)
        release {
            log("permit-rel", count)
        }
        if count > 0 {
            debug log("small", count)
        }
        require 1501, count > 0
    }
    function external debug impl(n: u64) -> u64 { return n + 1 }
    function external release impl(n: u64) -> u64 { return n + 2 }
    function debug only() { log('d', 0) }
    abstract PayableAsset(from: address, serial: u64, units: u64) {
        debug log("pay", serial)
        release log("pay-rel", units)
    }
}
"##;

    #[test]
    fn multi_arg_hook_keeps_scope_and_strips_body_markers() {
        let (rel, info) = strip(MULTI_HOOK, Flavor::Release).unwrap();
        assert!(info.markers_present);
        assert_eq!(
            info.debug_only_funcs,
            vec![("C".to_string(), "only".to_string())],
            "the debug-only half after the hook must carry the contract name"
        );
        assert!(info.release_only_funcs.is_empty());
        assert_tokens_eq(
            &rel,
            "pragma fitsh 1.0.0 contract C { abstract PermitHACD ( to : address , count : u32 , names : bytes ) { log ( \"permit-rel\" , count ) if count > 0 { } require 1501 , count > 0 } function external impl ( n : u64 ) -> u64 { return n + 2 } abstract PayableAsset ( from : address , serial : u64 , units : u64 ) { log ( \"pay-rel\" , units ) } }",
        );

        let (dbg, info2) = strip(MULTI_HOOK, Flavor::Debug).unwrap();
        assert_eq!(
            info2.debug_only_funcs,
            vec![("C".to_string(), "only".to_string())]
        );
        assert_tokens_eq(
            &dbg,
            "pragma fitsh 1.0.0 contract C { abstract PermitHACD ( to : address , count : u32 , names : bytes ) { log ( \"permit\" , count ) if count > 0 { log ( \"small\" , count ) } require 1501 , count > 0 } function external impl ( n : u64 ) -> u64 { return n + 1 } function only ( ) { log ( 'd' , 0 ) } abstract PayableAsset ( from : address , serial : u64 , units : u64 ) { log ( \"pay\" , serial ) } }",
        );
    }

    /// End to end: marked halves around multi-argument hooks compile per
    /// artifact — each keeps exactly one `impl` half under the same selector
    /// with different bodies, the debug-only function exists only in the
    /// debug artifact, and the info carries the real contract name.
    #[test]
    fn multi_arg_hook_pair_halves_compile_per_artifact() {
        let src = r##"pragma fitsh 1.0.0
contract C {
    abstract PermitHACD(to: address, count: u32, names: bytes) {
        debug log("permit-dbg", count)
        require 1501, count > 0
    }
    function external debug impl(n: u64) -> u64 { return n + 1 }
    function external release impl(n: u64) -> u64 { return n + 2 }
    function debug only() { log('d', 0) }
    function external stable() -> u64 { return 7 }
    abstract Construct(data: bytes) {
        debug log("ctor", data)
        release log("ctor-rel", data)
    }
}
"##;
        let fc = super::super::compiler::compile_with_rv64im_flavor_at(
            Some("t.fitsh"),
            src,
            &[],
            &[],
            &[],
            false,
            &[],
            &crate::test_address_policy(),
        )
        .unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(
            fc.info.debug_only_funcs,
            vec![("C".to_string(), "only".to_string())]
        );
        let debug_sto = fc.debug.0.into_sto();
        let release_sto = fc.release.0.into_sto();
        let impl_sign = crate::rt::calc_func_sign("impl");
        let stable_sign = crate::rt::calc_func_sign("stable");
        let only_sign = crate::rt::calc_func_sign("only");
        let find = |sto: &crate::contract::ContractSto, sign: [u8; 4]| {
            sto.userfuncs
                .iter()
                .find(|f| f.sign.0 == sign)
                .map(|f| f.code_stuff.data.clone())
        };
        let d_impl = find(&debug_sto, impl_sign).expect("debug artifact keeps the debug half");
        let r_impl =
            find(&release_sto, impl_sign).expect("release artifact keeps the release half");
        assert_ne!(d_impl, r_impl);
        assert!(find(&debug_sto, stable_sign).is_some());
        assert!(find(&release_sto, stable_sign).is_some());
        assert!(find(&debug_sto, only_sign).is_some());
        assert!(find(&release_sto, only_sign).is_none());
        // The hook bodies really were flavor-processed: the Construct hook's
        // compiled code differs between the artifacts (debug log kept vs the
        // release log kept).
        let hook_of = |sto: &crate::contract::ContractSto| {
            sto.abstcalls
                .as_list()
                .iter()
                .find(|a| a.sign[0] == crate::rt::AbstCall::Construct.as_u8())
                .map(|a| a.code_stuff.data.clone())
        };
        let d_hook = hook_of(&debug_sto).expect("Construct hook in debug artifact");
        let r_hook = hook_of(&release_sto).expect("Construct hook in release artifact");
        assert_ne!(d_hook, r_hook);
    }

    /// acceptance for the hook path: the release artifact is byte-for-byte
    /// the compile of the hand-stripped source (hook-body markers deleted or
    /// unmarked, marked halves resolved, debug-only half and its section gone
    /// is *not* required here — the top-level debug section stays in both).
    #[test]
    fn multi_arg_hook_release_bytes_match_hand_stripped_compile() {
        let with_markers = r##"pragma fitsh 1.0.0
contract C {
    abstract PermitHACD(to: address, count: u32, names: bytes) {
        debug log("permit", count)
        release log("permit-rel", count)
        require 1501, count > 0
    }
    function external debug probe() { log('d', 1) }
    function external impl(n: u64) -> u64 {
        debug log("enter", n)
        var v = n
        release v = v + 1
        log('a', v)
        return v
    }
    function external release probe() { log('r', 1) }
    abstract Construct(data: bytes) {
        debug log("ctor", data)
        release log("ctor-rel", data)
    }
}

debug tests {
    test t { call { } }
}
"##;
        let hand_stripped = r##"pragma fitsh 1.0.0
contract C {
    abstract PermitHACD(to: address, count: u32, names: bytes) {
        log("permit-rel", count)
        require 1501, count > 0
    }
    function external impl(n: u64) -> u64 {
        var v = n
        v = v + 1
        log('a', v)
        return v
    }
    function external probe() { log('r', 1) }
    abstract Construct(data: bytes) {
        log("ctor-rel", data)
    }
}

debug tests {
    test t { call { } }
}
"##;
        let a = super::super::compiler::compile_with_rv64im(
            with_markers,
            &[],
            &crate::test_address_policy(),
        )
        .unwrap_or_else(|e| panic!("with markers: {e}"))
        .0
        .into_sto();
        let b = super::super::compiler::compile_with_rv64im(
            hand_stripped,
            &[],
            &crate::test_address_policy(),
        )
        .unwrap_or_else(|e| panic!("hand stripped: {e}"))
        .0
        .into_sto();
        assert_eq!(
            field::Encode::encode(&a),
            field::Encode::encode(&b),
            "release artifact must equal the hand-stripped compile byte for byte"
        );
    }

    /// A bodyless multi-argument hook (external body) must not break the
    /// scan either: the marked functions after it keep their contract scope.
    #[test]
    fn multi_arg_bodyless_hook_keeps_pair_scope() {
        let src = r#"pragma fitsh 1.0.0
contract C {
    abstract PermitHACD(to: address, count: u32, names: bytes)
    function external debug probe() { log('d', 0) }
    function external release probe() { log('r', 0) }
    function debug only() { log('d', 1) }
}
"#;
        let (rel, info) = strip(src, Flavor::Release).unwrap();
        assert_eq!(
            info.debug_only_funcs,
            vec![("C".to_string(), "only".to_string())],
            "the debug-only half after the bodyless hook must carry the contract name"
        );
        assert!(info.release_only_funcs.is_empty());
        assert_tokens_eq(
            &rel,
            "pragma fitsh 1.0.0 contract C { abstract PermitHACD ( to : address , count : u32 , names : bytes ) function external probe ( ) { log ( 'r' , 0 ) } }",
        );
        let (dbg, _) = strip(src, Flavor::Debug).unwrap();
        assert_tokens_eq(
            &dbg,
            "pragma fitsh 1.0.0 contract C { abstract PermitHACD ( to : address , count : u32 , names : bytes ) function external probe ( ) { log ( 'd' , 0 ) } function only ( ) { log ( 'd' , 1 ) } }",
        );
    }

    // ---------- depth-0 composite literals (plan D7/C) ----------

    /// Depth-0 struct composite literals as full statements: `var p = Point
    /// { x: 1 }` and the reference form `var q = ref Point { .. }` (the
    /// `ref`-prefixed head is recognized because the token before the `{` is
    /// the struct NAME). The marked pair exercises BOTH the keep side (the
    /// literal must scan as one statement) and the drop side — before the
    /// fix the dropped half ended its extent at the literal's `{` and the
    /// `{ x: 3, y: 4 }` tail leaked into the other artifact as stray
    /// statements.
    #[test]
    fn depth0_composite_literals_split_by_flavor() {
        let src = "pragma fitsh 1.0.0\ncontract C {\n    function f() -> u64 {\n        var p = Point { x: 1, y: 2 }\n        debug var q = ref Point { x: p.x, y: 2 }\n        release var q = ref Point { x: 3, y: 4 }\n        log('p', p)\n        return p.x\n    }\n}\n";
        let (rel, info) = strip(src, Flavor::Release).unwrap();
        assert!(info.markers_present);
        assert_tokens_eq(
            &rel,
            "pragma fitsh 1.0.0 contract C { function f ( ) -> u64 { var p = Point { x : 1 , y : 2 } var q = ref Point { x : 3 , y : 4 } log ( 'p' , p ) return p . x } }",
        );
        let (dbg, _) = strip(src, Flavor::Debug).unwrap();
        assert_tokens_eq(
            &dbg,
            "pragma fitsh 1.0.0 contract C { function f ( ) -> u64 { var p = Point { x : 1 , y : 2 } var q = ref Point { x : p . x , y : 2 } log ( 'p' , p ) return p . x } }",
        );
    }

    /// Unmarked depth-0 literals in every statement head position keep
    /// passing through token-identically in both flavors (the extent fix
    /// must not rewrite anything on its own): plain `var`, re-assignment,
    /// `return`, and a literal nested in a call (`depth > 0`, pre-existing).
    #[test]
    fn depth0_composite_literal_statement_forms_pass_through() {
        let src = "pragma fitsh 1.0.0\ncontract C {\n    function f() -> u64 {\n        var p = Point { x: 1, y: 2 }\n        p = Point { x: 3, y: 4 }\n        var r = wrap(ref Point { x: 5, y: 6 })\n        return dist(Point { x: 7, y: 8 })\n    }\n}\n";
        for flavor in [Flavor::Debug, Flavor::Release] {
            let (out, info) = strip(src, flavor).unwrap();
            assert!(!info.markers_present, "{flavor:?}");
            assert_eq!(out, tokenize(src), "{flavor:?}");
        }
    }

    /// The plan's tie-break for the genuine lexical ambiguity: `if x {` /
    /// `while x {` with a bare-identifier condition keep the BLOCK reading
    /// because the if/while-head context routes the post-operand `{` to the
    /// block, while the very same token shape in a plain statement is the
    /// literal. Before the fix the statement context did not exist and the
    /// literal form broke instead; after it both spellings hold.
    #[test]
    fn if_head_bare_identifier_condition_keeps_block_reading() {
        let src = "pragma fitsh 1.0.0\ncontract C {\n    function f(flag: bool) -> u64 {\n        if flag { return 1 }\n        while flag { return 2 }\n        if flag { debug log('d', 1) } else { release log('r', 2) }\n        var p = Point { x: 1, y: 2 }\n        return p.x\n    }\n}\n";
        let (rel, _) = strip(src, Flavor::Release).unwrap();
        assert_tokens_eq(
            &rel,
            "pragma fitsh 1.0.0 contract C { function f ( flag : bool ) -> u64 { if flag { return 1 } while flag { return 2 } if flag { } else { log ( 'r' , 2 ) } var p = Point { x : 1 , y : 2 } return p . x } }",
        );
        let (dbg, _) = strip(src, Flavor::Debug).unwrap();
        assert_tokens_eq(
            &dbg,
            "pragma fitsh 1.0.0 contract C { function f ( flag : bool ) -> u64 { if flag { return 1 } while flag { return 2 } if flag { log ( 'd' , 1 ) } else { } var p = Point { x : 1 , y : 2 } return p . x } }",
        );
    }

    // ---------- `as` / `is` consume the double token `ref Name` ----------

    /// `l as ref Point` / `l as ref Token` — the reference-form
    /// conversion tail is TWO tokens. Before the fix only `ref` could end
    /// the extent: the dropped half leaked the stray `Token` name into the
    /// other artifact, and the if/while-head form `if l as ref Point is not
    /// nil {` failed outright with `if statement missing '{' block` (the
    /// condition ended at the unconsumed `ref`).
    #[test]
    fn as_ref_struct_conversion_scans_whole() {
        let src = "pragma fitsh 1.0.0\ncontract C {\n    function g(l: list) -> u64 {\n        var q = l as ref Point\n        debug log('q', q)\n        if l as ref Point is not nil { return 1 }\n        while l as ref Token is nil { return 2 }\n        release log('r', q)\n        return keep(l as ref Point, 1)\n    }\n}\n";
        let (rel, info) = strip(src, Flavor::Release).unwrap();
        assert!(info.markers_present);
        assert_tokens_eq(
            &rel,
            "pragma fitsh 1.0.0 contract C { function g ( l : list ) -> u64 { var q = l as ref Point if l as ref Point is not nil { return 1 } while l as ref Token is nil { return 2 } log ( 'r' , q ) return keep ( l as ref Point , 1 ) } }",
        );
        let (dbg, _) = strip(src, Flavor::Debug).unwrap();
        assert_tokens_eq(
            &dbg,
            "pragma fitsh 1.0.0 contract C { function g ( l : list ) -> u64 { var q = l as ref Point log ( 'q' , q ) if l as ref Point is not nil { return 1 } while l as ref Token is nil { return 2 } return keep ( l as ref Point , 1 ) } }",
        );
    }

    /// The dropped-flavor marker statement holding an `as ref` conversion
    /// (plan R4's truncation case): the extent must cover `l as ref Token`
    /// WHOLE so nothing leaks. Raw (escaped) struct names count too
    ///.
    #[test]
    fn dropped_as_ref_marker_statement_leaves_nothing_behind() {
        let src = "pragma fitsh 1.0.0\ncontract C {\n    function g(l: list) {\n        release var t = l as ref Token\n        release var u = l as ref `Point`\n        return\n    }\n}\n";
        let (dbg, _) = strip(src, Flavor::Debug).unwrap();
        assert_tokens_eq(
            &dbg,
            "pragma fitsh 1.0.0 contract C { function g ( l : list ) { return } }",
        );
        let (rel, _) = strip(src, Flavor::Release).unwrap();
        assert_tokens_eq(
            &rel,
            "pragma fitsh 1.0.0 contract C { function g ( l : list ) { var t = l as ref Token var u = l as ref `Point` return } }",
        );
    }

    // ---------- `upper` joins the complete-value keyword list ----------

    /// `upper` is a complete value (the parser builds an identifier
    /// expression from it — `lang/syntax/expr.rs`). Before it joined the
    /// list, the flavor scan kept waiting for an operand after it and
    /// swallowed the FOLLOWING marker statement into the `var` extent — the
    /// debug statement survived the release artifact untouched.
    #[test]
    fn upper_value_keyword_keeps_marker_bounds() {
        let src = "pragma fitsh 1.0.0\ncontract C {\n    function f() -> u64 {\n        var r = upper\n        debug log('d', r)\n        release log('r', r)\n        return r\n    }\n}\n";
        let (rel, info) = strip(src, Flavor::Release).unwrap();
        assert!(info.markers_present);
        assert_tokens_eq(
            &rel,
            "pragma fitsh 1.0.0 contract C { function f ( ) -> u64 { var r = upper log ( 'r' , r ) return r } }",
        );
        let (dbg, _) = strip(src, Flavor::Debug).unwrap();
        assert_tokens_eq(
            &dbg,
            "pragma fitsh 1.0.0 contract C { function f ( ) -> u64 { var r = upper log ( 'd' , r ) return r } }",
        );
    }

    // ---------- cast/is tails: comparison `<` is not an annotation ----------

    /// Regression (the defi flashloan/cpmm deploy-time compile hang): a
    /// scalar cast followed by a comparison (`assert 1 as u64 < 2`) used to
    /// read the `<` as a container-annotation tail. skip_angle_group then
    /// swallowed ahead for a `>` that never comes, stranded the NEXT
    /// statement's `)` as a zero-extent statement, and the body loop spun
    /// forever. The parse (`lang/syntax/expr.rs` cast arm) takes a `<...>`
    /// tail only for list/map/tuple heads; this source must strip to itself
    /// in both flavors, and fast — a gate regression now trips the
    /// zero-extent guard below instead of hanging.
    #[test]
    fn cast_scalar_comparison_keeps_statement_bounds() {
        let src = "pragma fitsh 1.0.0\ncontract C {\n    function g() -> u64 { return 7 }\n    function f() {\n        assert 1 as u64 < 2\n        var y = g()\n        assert y > 0\n    }\n}\n";
        for flavor in [Flavor::Debug, Flavor::Release] {
            let (tokens, spans) = Tokenizer::new(src.as_bytes(), crate::test_address_policy())
                .parse_with_spans()
                .unwrap();
            let (out, out_spans, info) = strip_for_flavor(tokens, spans, flavor, None).unwrap();
            let (want, want_spans) = Tokenizer::new(src.as_bytes(), crate::test_address_policy())
                .parse_with_spans()
                .unwrap();
            assert_eq!(out, want, "{flavor:?}");
            assert_eq!(out_spans, want_spans, "{flavor:?}");
            assert!(!info.markers_present);
        }
    }

    /// Same shape at the `is` tail: `x is u64 < 3` — the parse's `is` arm
    /// never accepts a parameterized container at all (D9, directed
    /// error), so the flavor scan must never consume a `<...>` group there
    /// either. The comparison stays inside the statement extent and the
    /// following marker statements keep their exact bounds.
    #[test]
    fn is_type_comparison_keeps_marker_bounds() {
        let src = "pragma fitsh 1.0.0\ncontract C {\n    function f(x: u64) {\n        assert x is u64 < 3\n        debug log('d', x)\n        release log('r', x)\n        return x\n    }\n}\n";
        let (rel, info) = strip(src, Flavor::Release).unwrap();
        assert!(info.markers_present);
        assert_tokens_eq(
            &rel,
            "pragma fitsh 1.0.0 contract C { function f ( x : u64 ) { assert x is u64 < 3 log ( 'r' , x ) return x } }",
        );
        let (dbg, _) = strip(src, Flavor::Debug).unwrap();
        assert_tokens_eq(
            &dbg,
            "pragma fitsh 1.0.0 contract C { function f ( x : u64 ) { assert x is u64 < 3 log ( 'd' , x ) return x } }",
        );
    }

    /// The legal container cast keeps consuming its annotation tail
    /// (`xs as list<u64>` — the compile-side retype of plan §3.7): the extent
    /// must stay WHOLE so the marker statements after it keep their bounds
    /// (the painpoints g11a / guard-matrix matrix2 corpus shape).
    #[test]
    fn container_cast_tail_still_consumed_before_markers() {
        let src = "pragma fitsh 1.0.0\ncontract C {\n    function f(xs: list) {\n        var v = xs as list<u64>\n        debug log('d', v)\n        release log('r', v)\n        return v\n    }\n}\n";
        let (rel, info) = strip(src, Flavor::Release).unwrap();
        assert!(info.markers_present);
        assert_tokens_eq(
            &rel,
            "pragma fitsh 1.0.0 contract C { function f ( xs : list ) { var v = xs as list < u64 > log ( 'r' , v ) return v } }",
        );
        let (dbg, _) = strip(src, Flavor::Debug).unwrap();
        assert_tokens_eq(
            &dbg,
            "pragma fitsh 1.0.0 contract C { function f ( xs : list ) { var v = xs as list < u64 > log ( 'd' , v ) return v } }",
        );
    }

    #[test]
    fn revert_is_a_complete_flavor_statement() {
        let src =
            "pragma fitsh 1.0.0 contract C { function f() { debug revert release return false } }";
        for (flavor, body) in [(Flavor::Debug, "revert"), (Flavor::Release, "return false")] {
            let (tokens, _) = strip(src, flavor).unwrap();
            assert_tokens_eq(
                &tokens,
                &format!("pragma fitsh 1.0.0 contract C {{ function f() {{ {body} }} }}"),
            );
        }
    }

    /// The zero-extent belt: a boundary partition at statement position (the
    /// stranded-`)` shape any future extent desync would produce) must fail
    /// the strip with a directed error instead of spinning the body loop
    /// forever.
    #[test]
    fn zero_extent_statement_is_a_directed_error_not_a_hang() {
        let src = "pragma fitsh 1.0.0\ncontract C {\n    function f() {\n        )\n    }\n}\n";
        let err = strip(src, Flavor::Release).unwrap_err();
        assert!(
            err.to_string().contains("did not advance"),
            "unexpected error: {err}"
        );
    }
}

#[cfg(test)]
#[path = "diagnostics/flavor.rs"]
mod diagnostic_tests;
