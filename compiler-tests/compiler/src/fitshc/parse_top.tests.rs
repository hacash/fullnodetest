#[cfg(test)]
mod struct_decl_tests {
    //! D-S20 declaration-position tests: file-level + block-level tables,
    //! duplicates, no-shadow, shape errors (item 1 / §8.11).

    use super::*;
    use crate::lang::Tokenizer;

    fn compile_src(src: &str) -> Result<(), String> {
        let (tokens, spans) = Tokenizer::new(src.as_bytes(), crate::test_address_policy())
            .parse_with_spans()
            .map_err(|e| e.to_string())?;
        let mut state = ParseState::with_spans(tokens, spans, None);
        parse_top_level(&mut state, &crate::test_address_policy()).map_err(|e| e.to_string())
    }

    #[test]
    fn block_struct_declaration_parses_and_registers() {
        let src = r#"
pragma fitsh 1.0.0
contract C {
    struct Point {
        x: u64,
        y: u64,
    }
    function external f() -> u64 { return 1 }
}
"#;
        compile_src(src).unwrap();
        // Schemas surface through a re-parse of the same source.
        let (tokens, spans) = Tokenizer::new(src.as_bytes(), crate::test_address_policy())
            .parse_with_spans()
            .unwrap();
        let mut state = ParseState::with_spans(tokens, spans, None);
        parse_top_level(&mut state, &crate::test_address_policy()).unwrap();
        let schema = state.struct_schemas_block.get("Point").expect("registered");
        assert_eq!(schema.fixed_size(), Some(16));
        assert_eq!(schema.fields.len(), 2);
    }

    #[test]
    fn nested_and_varlen_layouts_register() {
        let src = r#"
pragma fitsh 1.0.0
contract C {
    struct Point { x: u64, y: u64 }
    struct Rect { a: Point, b: Point }
    struct Token { id: u64, name: bytes, meta: bytes }
    function external f() -> u64 { return 1 }
}
"#;
        let (tokens, spans) = Tokenizer::new(src.as_bytes(), crate::test_address_policy())
            .parse_with_spans()
            .unwrap();
        let mut state = ParseState::with_spans(tokens, spans, None);
        parse_top_level(&mut state, &crate::test_address_policy()).unwrap();
        assert_eq!(state.struct_schemas_block["Rect"].fixed_size(), Some(32));
        assert_eq!(state.struct_schemas_block["Token"].fixed_size(), None);
    }

    #[test]
    fn file_level_struct_table_is_shared_across_blocks() {
        let src = r#"
pragma fitsh 1.0.0
struct Point { x: u64, y: u64 }
contract A {
    function external f() -> u64 { return 1 }
}
contract B {
    function external g() -> u64 { return 2 }
}
"#;
        let (tokens, spans) = Tokenizer::new(src.as_bytes(), crate::test_address_policy())
            .parse_with_spans()
            .unwrap();
        let mut state = ParseState::with_spans(tokens, spans, None);
        parse_top_level(&mut state, &crate::test_address_policy()).unwrap();
        assert!(state.struct_schemas_file.contains_key("Point"));
    }

    #[test]
    fn file_struct_after_block_still_resolves_forward() {
        let src = r#"
pragma fitsh 1.0.0
contract A {
    function external f() -> u64 { return 1 }
}
struct Point { x: u64, y: u64 }
"#;
        let (tokens, spans) = Tokenizer::new(src.as_bytes(), crate::test_address_policy())
            .parse_with_spans()
            .unwrap();
        let mut state = ParseState::with_spans(tokens, spans, None);
        parse_top_level(&mut state, &crate::test_address_policy()).unwrap();
        assert!(state.struct_schemas_file.contains_key("Point"));
    }

    #[test]
    fn duplicate_declaration_in_one_block_is_an_error() {
        let src = r#"
pragma fitsh 1.0.0
contract C {
    struct Point { x: u64 }
    struct Point { y: u64 }
    function external f() -> u64 { return 1 }
}
"#;
        let e = compile_src(src).unwrap_err();
        assert!(e.contains("duplicate struct 'Point'"), "{e}");
    }

    #[test]
    fn block_declaration_never_shadows_the_file_table() {
        let src = r#"
pragma fitsh 1.0.0
struct Point { x: u64 }
contract C {
    struct Point { y: u64 }
    function external f() -> u64 { return 1 }
}
"#;
        let e = compile_src(src).unwrap_err();
        assert!(e.contains("never shadows the file-level table"), "{e}");
    }

    #[test]
    fn same_name_in_two_blocks_is_legal() {
        let src = r#"
pragma fitsh 1.0.0
contract A {
    struct Point { x: u64 }
    function external f() -> u64 { return 1 }
}
contract B {
    struct Point { k: bytes }
    function external g() -> u64 { return 2 }
}
"#;
        let (tokens, spans) = Tokenizer::new(src.as_bytes(), crate::test_address_policy())
            .parse_with_spans()
            .unwrap();
        let mut state = ParseState::with_spans(tokens, spans, None);
        parse_top_level(&mut state, &crate::test_address_policy()).unwrap();
        // Last block wins the visible block table.
        assert!(state.struct_schemas_block["Point"].fixed_size().is_none());
    }

    #[test]
    fn shape_errors_are_directed() {
        let empty = compile_src(
            "pragma fitsh 1.0.0
contract C { struct E { } function external f() -> u64 { return 1 } }
",
        )
        .unwrap_err();
        assert!(empty.contains("cannot be empty"), "{empty}");

        let rec = compile_src(
            "pragma fitsh 1.0.0
contract C { struct A { a: A } function external f() -> u64 { return 1 } }
",
        )
        .unwrap_err();
        assert!(rec.contains("recursive"), "{rec}");

        let ref_field = compile_src(
            "pragma fitsh 1.0.0
contract C { struct O { q: ref I } struct I { v: u64 } function external f() -> u64 { return 1 } }
",
        )
        .unwrap_err();
        assert!(ref_field.contains("never nests"), "{ref_field}");

        let container = compile_src(
            "pragma fitsh 1.0.0
contract C { struct Bad { items: list } function external f() -> u64 { return 1 } }
",
        )
        .unwrap_err();
        assert!(container.contains("container"), "{container}");
    }

    #[test]
    fn struct_inside_a_function_body_is_not_a_declaration() {
        // The pre-scan skips function bodies; the expression parser is the
        // error authority there.
        let src = r#"
pragma fitsh 1.0.0
contract C {
    function external f() -> u64 {
        var s = struct X { a: u64 }
        return 1
    }
}
"#;
        let e = compile_src(src).unwrap_err();
        assert!(!e.is_empty());
    }
}

#[cfg(test)]
mod addr_list_inline_tests {
    //! task 11 (first item): inline address slots in `library` /
    //! `inherit` lists — `Name: <contract address>` mixes freely with
    //! name-only entries. Compile-time checks: the inline address must be a
    //! contract-type address, and one address table must not bind the same
    //! address twice (inline vs inline, inline vs an override resolving to
    //! the same address — both flow through the call-site `*_addrs` sets).

    use super::*;
    // The seed-offset-9 `readable_addr` face of this suite (tests_common's
    // default seeds byte 4 — different addresses for the same arguments).
    use crate::fitshc::tests_common::readable_addr_seed_at_9 as readable_addr;
    use crate::lang::Tokenizer;

    fn parse_src(src: &str, addr_overrides: &[(String, field::Address)]) -> ParseState {
        let (tokens, spans) = Tokenizer::new(src.as_bytes(), crate::test_address_policy())
            .parse_with_spans()
            .unwrap_or_else(|e| panic!("{e}"));
        let mut state = ParseState::with_spans(tokens, spans, None);
        state.addr_overrides = addr_overrides.to_vec();
        if let Err(e) = parse_top_level(&mut state, &crate::test_address_policy()) {
            panic!("{e}");
        }
        state
    }

    fn parse_err(src: &str, addr_overrides: &[(String, field::Address)]) -> String {
        let (tokens, spans) = Tokenizer::new(src.as_bytes(), crate::test_address_policy())
            .parse_with_spans()
            .unwrap_or_else(|e| panic!("{e}"));
        let mut state = ParseState::with_spans(tokens, spans, None);
        state.addr_overrides = addr_overrides.to_vec();
        parse_top_level(&mut state, &crate::test_address_policy())
            .unwrap_err()
            .to_string()
    }

    #[test]
    fn inline_library_address_compiles() {
        let (siglib, siglib_txt) = readable_addr(1u8, 1);
        let src = format!(
            "pragma fitsh 1.0.0\ncontract C {{\n    library [SigLib: {siglib_txt}]\n    \
             function external f() -> u64 {{ return 1 }}\n}}\n"
        );
        let state = parse_src(&src, &[]);
        // unit bucketing: the finished block's table lives in the
        // per-unit sidecar (keyed by the contract name).
        assert_eq!(
            state.unit_libs,
            vec![("C".to_string(), vec![("SigLib".to_string(), siglib)])]
        );
        // The inline address is a concrete source-level default: nothing is
        // left unresolved for the sim runner to fill in.
        assert!(state.unresolved_addr_names.is_empty());
    }

    #[test]
    fn inline_inherit_address_compiles() {
        let (base, base_txt) = readable_addr(1u8, 2);
        let src = format!(
            "pragma fitsh 1.0.0\ncontract C {{\n    inherit [Base: {base_txt}]\n    \
             function external f() -> u64 {{ return 1 }}\n}}\n"
        );
        let state = parse_src(&src, &[]);
        assert!(state.inherit_addrs.contains(&base));
        assert!(state.unresolved_addr_names.is_empty());
    }

    #[test]
    fn inline_and_name_only_entries_mix() {
        let (siglib, siglib_txt) = readable_addr(1u8, 3);
        let (bare, _) = readable_addr(1u8, 4);
        let (base, base_txt) = readable_addr(1u8, 5);
        let (parent, _) = readable_addr(1u8, 6);
        let src = format!(
            "pragma fitsh 1.0.0\ncontract C {{\n    library [SigLib: {siglib_txt}, Bare]\n    \
             inherit [Base: {base_txt}, Parent]\n    \
             function external f() -> u64 {{ return 1 }}\n}}\n"
        );
        let overrides = [("Bare".to_string(), bare), ("Parent".to_string(), parent)];
        let state = parse_src(&src, &overrides);
        // List order follows source order: inline first, override-resolved
        // name second. unit bucketing: read through the per-unit sidecar.
        assert_eq!(
            state.unit_libs,
            vec![(
                "C".to_string(),
                vec![("SigLib".to_string(), siglib), ("Bare".to_string(), bare)]
            )]
        );
        assert!(state.inherit_addrs.contains(&base));
        assert!(state.inherit_addrs.contains(&parent));
        assert!(state.unresolved_addr_names.is_empty());
    }

    #[test]
    fn inline_address_must_be_contract_type() {
        for version in [0u8, 5u8] {
            let (_, txt) = readable_addr(version, 7);
            let src = format!(
                "pragma fitsh 1.0.0\ncontract C {{\n    library [Sig: {txt}]\n    \
                 function external f() -> u64 {{ return 1 }}\n}}\n"
            );
            let e = parse_err(&src, &[]);
            assert!(e.contains("is not a contract address"), "v{version}: {e}");
        }
    }

    #[test]
    fn colon_without_address_is_directed_error() {
        let src = "pragma fitsh 1.0.0\ncontract C {\n    library [Sig: ]\n    \
                   function external f() -> u64 { return 1 }\n}\n";
        let e = parse_err(src, &[]);
        assert!(e.contains("expected a contract address after"), "{e}");
    }

    #[test]
    fn duplicate_inline_address_in_library_table_is_error() {
        let (_, txt) = readable_addr(1u8, 8);
        let src = format!(
            "pragma fitsh 1.0.0\ncontract C {{\n    library [A: {txt}, B: {txt}]\n    \
             function external f() -> u64 {{ return 1 }}\n}}\n"
        );
        let e = parse_err(&src, &[]);
        assert!(e.contains("duplicate library address"), "{e}");
    }

    #[test]
    fn inline_and_override_same_address_is_duplicate() {
        let (a, txt) = readable_addr(1u8, 9);
        let src = format!(
            "pragma fitsh 1.0.0\ncontract C {{\n    library [A: {txt}, B]\n    \
             function external f() -> u64 {{ return 1 }}\n}}\n"
        );
        let overrides = [("B".to_string(), a)];
        let e = parse_err(&src, &overrides);
        assert!(e.contains("duplicate library address"), "{e}");
    }

    #[test]
    fn duplicate_inline_address_in_inherit_table_is_error() {
        let (_, txt) = readable_addr(1u8, 10);
        let src = format!(
            "pragma fitsh 1.0.0\ncontract C {{\n    inherit [P: {txt}, Q: {txt}]\n    \
             function external f() -> u64 {{ return 1 }}\n}}\n"
        );
        let e = parse_err(&src, &[]);
        assert!(e.contains("duplicate inherit address"), "{e}");
    }

    #[test]
    fn addr_override_beats_inline_default() {
        let (_, inline_txt) = readable_addr(1u8, 11);
        let (over, _) = readable_addr(1u8, 12);
        let src = format!(
            "pragma fitsh 1.0.0\ncontract C {{\n    library [Sig: {inline_txt}]\n    \
             function external f() -> u64 {{ return 1 }}\n}}\n"
        );
        let overrides = [("Sig".to_string(), over)];
        let state = parse_src(&src, &overrides);
        // Burn binding precedence: fitsh.toml/CLI overrides
        // sit above the source-level inline default. unit bucketing: read
        // through the per-unit sidecar.
        assert_eq!(
            state.unit_libs,
            vec![("C".to_string(), vec![("Sig".to_string(), over)])]
        );
    }

    #[test]
    fn no_address_error_mentions_inline_syntax() {
        let src = "pragma fitsh 1.0.0\ncontract C {\n    library [Sig]\n    \
                   function external f() -> u64 { return 1 }\n}\n";
        let e = parse_err(src, &[]);
        assert!(e.contains("no address for library 'Sig'"), "{e}");
        assert!(
            e.contains("write inline library [Sig: <contract address>]"),
            "{e}"
        );
    }
}

#[cfg(test)]
mod parse_top_defensive_tests {
    //! F2.11 defensive-package checks.

    use super::*;
    use crate::fitshc::state::ConstOverride;
    use crate::lang::Tokenizer;

    /// F2.11-1: the unit-function pre-scan slices the span table through
    /// `.get()` — a span table shorter than the token stream (synthesized
    /// streams) degrades to "no positions" instead of panicking on the
    /// slice index.  Pre-fix this panicked with "range end index out of
    /// range".
    #[test]
    fn truncated_span_table_does_not_panic() {
        let src = "pragma fitsh 1.0.0\ncontract C {\n    function f() -> u64 { return 1 }\n}\n";
        let (tokens, spans) = Tokenizer::new(src.as_bytes(), crate::test_address_policy())
            .parse_with_spans()
            .unwrap();
        assert!(spans.len() > 5);
        let mut state = ParseState::with_spans(tokens, spans[..5].to_vec(), None);
        parse_top_level(&mut state, &crate::test_address_policy())
            .expect("truncated spans must not break the parse");
    }

    /// F2.11-5: a same-name second `library` binding is a compile error in
    /// pass 1 (the debug pass, which always runs) — pre-fix the two entries
    /// coexisted under one name and the binding lookup silently picked one.
    #[test]
    fn same_name_library_binding_is_an_error() {
        let mut bytes = [0u8; field::Address::SIZE];
        bytes[0] = 1u8;
        bytes[1] = 1;
        let addr = field::Address::from(bytes);
        let src = "pragma fitsh 1.0.0\ncontract C {\n    library [A]\n    library [A]\n    function f() -> u64 { return 1 }\n}\n";
        let err = match crate::fitshc::compile_with_names(
            src,
            &[("A".into(), addr)],
            &crate::test_address_policy(),
        ) {
            Ok(_) => panic!("same-name library binding must fail"),
            Err(e) => e.to_string(),
        };
        assert!(err.contains("duplicate library 'A'"), "{err}");
    }

    /// Golden C4 helpers: parse one contract source with a `[const]`
    /// override armed, through the same ParseState path the flavor compile
    /// uses.
    fn parse_with_override(src: &str, over: (&str, ConstOverride)) -> Result<(), String> {
        let (tokens, spans) =
            crate::lang::Tokenizer::new(src.as_bytes(), crate::test_address_policy())
                .parse_with_spans()
                .unwrap();
        let mut state = ParseState::with_spans(tokens, spans, None);
        state.const_overrides = vec![(over.0.to_string(), over.1)];
        match parse_top_level(&mut state, &crate::test_address_policy()) {
            Ok(()) => Ok(()),
            Err(e) => Err(e.to_string()),
        }
    }

    /// Golden C4 (misuse proof): an integer override wider than the
    /// declared const type answers the GENERIC overflow error of the
    /// ordinary literal law — the override-specific "does not fit" wording
    /// is gone.
    #[test]
    fn t7_c4_int_override_overflow_is_the_generic_overflow_error() {
        let src = "pragma fitsh 1.0.0\ncontract C {\n    const X: u8 = 5\n    function f() -> u64 { return X }\n}\n";
        let err = parse_with_override(src, ("X", ConstOverride::Int(300)))
            .expect_err("300 must not fit a u8 const");
        assert!(
            err.contains("integer 300 overflows u8"),
            "generic overflow error expected, got: {err}"
        );
        assert!(
            !err.contains("override"),
            "no override-specific wording may remain: {err}"
        );
    }

    /// Plan §3.3 / D5 / item 7 / Golden C4 (law equivalence):
    /// `const` annotation casts are tightened to the same-cluster domain
    /// (`uint <-> uint`, `Address <-> Bytes`, `T -> T`). Both ordinary source
    /// literals and overrides ride that EXACT same law:
    /// - `const X: u64 = true` (plain) and `ConstOverride::Bool(true)` on
    ///   `const X: u64` (override, with or without default) fail with the same
    ///   cross-cluster error (no override-specific wording, no wider override
    ///   domain);
    /// - same-cluster conversions (`uint -> uint` within range, `Address <->
    ///   Bytes` with valid 21B address, `Bool -> Bool`) pass identically on
    ///   both paths.
    #[test]
    fn t7_c4_override_rides_the_plain_const_cast_law() {
        // Cross-cluster plain literal is now a compile error (§3.3 / §8.12-7).
        let plain = "pragma fitsh 1.0.0\ncontract C {\n    const X: u64 = true\n    function f() -> u64 { return X }\n}\n";
        let err_plain = parse_with_override(plain, ("OTHER", ConstOverride::Int(1)))
            .expect_err("cross-cluster plain const must fail");
        assert!(
            err_plain.contains("same-cluster"),
            "expected same-cluster error, got: {err_plain}"
        );
        // Even if an override is provided, an ill-typed written default fails.
        let err_plain_with_over = parse_with_override(plain, ("X", ConstOverride::Int(1)))
            .expect_err("ill-typed written default must fail even with an override");
        assert!(
            err_plain_with_over.contains("same-cluster"),
            "{err_plain_with_over}"
        );

        // Cross-cluster override fails with the exact same law (no wider domain,
        // no override-specific wording).
        for src in [
            "pragma fitsh 1.0.0\ncontract C {\n    const X: u64 = 5\n    function f() -> u64 { return X }\n}\n",
            "pragma fitsh 1.0.0\ncontract C {\n    const X: u64\n    function f() -> u64 { return X }\n}\n",
        ] {
            let err_over = parse_with_override(src, ("X", ConstOverride::Bool(true)))
                .expect_err("cross-cluster override must fail");
            assert!(
                err_over.contains("same-cluster"),
                "expected same-cluster error, got: {err_over}"
            );
            assert!(
                !err_over.contains("override"),
                "no override-specific wording may remain: {err_over}"
            );
            assert_eq!(
                err_over, err_plain,
                "override must produce the exact same diagnostic as the plain literal"
            );
        }

        // Same-cluster Address <-> Bytes works identically for plain and override.
        let mut raw = [0u8; field::Address::SIZE];
        raw[0] = 1u8;
        raw[field::Address::SIZE - 1] = 0x2a;
        let addr = field::Address::from(raw);
        let addr_text = addr.to_readable();
        let addr_hex = format!("0x{}", hex::encode(addr.as_bytes()));

        let plain_addr_to_bytes = format!(
            "pragma fitsh 1.0.0\ncontract C {{\n    const B: bytes = {addr_text}\n    function f() -> bytes {{ return B }}\n}}\n"
        );
        parse_with_override(&plain_addr_to_bytes, ("OTHER", ConstOverride::Int(1)))
            .unwrap_or_else(|e| panic!("plain Address->Bytes const must compile: {e}"));
        let over_addr_to_bytes = "pragma fitsh 1.0.0\ncontract C {\n    const B: bytes\n    function f() -> bytes { return B }\n}\n";
        parse_with_override(over_addr_to_bytes, ("B", ConstOverride::Address(addr)))
            .unwrap_or_else(|e| panic!("override Address->Bytes const must compile: {e}"));

        let plain_bytes_to_addr = format!(
            "pragma fitsh 1.0.0\ncontract C {{\n    const A: address = {addr_hex}\n    function f() -> address {{ return A }}\n}}\n"
        );
        parse_with_override(&plain_bytes_to_addr, ("OTHER", ConstOverride::Int(1)))
            .unwrap_or_else(|e| panic!("plain valid Bytes->Address const must compile: {e}"));
        let over_bytes_to_addr = "pragma fitsh 1.0.0\ncontract C {\n    const A: address\n    function f() -> address { return A }\n}\n";
        parse_with_override(
            over_bytes_to_addr,
            ("A", ConstOverride::Bytes(addr.as_bytes().to_vec())),
        )
        .unwrap_or_else(|e| panic!("override valid Bytes->Address const must compile: {e}"));
    }

    /// Golden C4 (positive guard): well-typed overrides still apply —
    /// an in-range integer override on a narrower const compiles, and the
    /// cast to the declared width stays in the node.
    #[test]
    fn t7_c4_well_typed_override_still_applies() {
        let src = "pragma fitsh 1.0.0\ncontract C {\n    const X: u8 = 5\n    function f() -> u64 { return X }\n}\n";
        parse_with_override(src, ("X", ConstOverride::Int(200)))
            .unwrap_or_else(|e| panic!("in-range override must compile: {e}"));
    }

    /// PLAN §value: the initial value is OPTIONAL — `const NAME: ty` takes its
    /// value from the override chain. With an override armed the value-less
    /// form compiles; without one the parse fails with the directed
    /// "no override provides one" error.
    #[test]
    fn valueless_const_takes_the_override_or_errors() {
        let src = "pragma fitsh 1.0.0\ncontract C {\n    const X: u8\n    function f() -> u64 { return X }\n}\n";
        parse_with_override(src, ("X", ConstOverride::Int(200)))
            .unwrap_or_else(|e| panic!("value-less const with override must compile: {e}"));
        let err = parse_with_override(src, ("Y", ConstOverride::Int(1)))
            .expect_err("a value-less const without any override must fail");
        assert!(
            err.contains("no initial value") && err.contains("no override provides one"),
            "{err}"
        );
        assert!(err.contains("'X'"), "{err}");
    }

    /// PLAN §value: the override chain carries `bytes` (`0x`-hex literal text,
    /// bare `0x` = the empty byte string) on top of bool / integer / address.
    #[test]
    fn bytes_override_compiles_including_empty() {
        let src = "pragma fitsh 1.0.0\ncontract C {\n    const K: bytes\n    function f() -> bytes { return K }\n}\n";
        parse_with_override(src, ("K", ConstOverride::Bytes(vec![1, 2, 3])))
            .unwrap_or_else(|e| panic!("bytes override must compile: {e}"));
        parse_with_override(src, ("K", ConstOverride::Bytes(Vec::new())))
            .unwrap_or_else(|e| panic!("bare-0x (empty bytes) override must compile: {e}"));
        // A written initial value stays valid as the lowest-priority default.
        let with_value = "pragma fitsh 1.0.0\ncontract C {\n    const K: bytes = 0x09\n    function f() -> bytes { return K }\n}\n";
        parse_with_override(with_value, ("K", ConstOverride::Bytes(vec![7])))
            .unwrap_or_else(|e| panic!("default-value const with override must compile: {e}"));
    }

    /// plan §domain-table: `lib <name> = <slot>` declarations are a debug-segment
    /// grammar — contract top level gets the directed rejection.
    #[test]
    fn lib_slot_declaration_is_rejected_at_contract_top_level() {
        let src = "pragma fitsh 1.0.0\ncontract C {\n    lib main = 255\n    function f() -> u64 { return 1 }\n}\n";
        let err = match crate::fitshc::compile_with_names(src, &[], &crate::test_address_policy()) {
            Ok(_) => panic!("contract-top lib = slot must be rejected"),
            Err(e) => e.to_string(),
        };
        assert!(err.contains("belong to debug segments only"), "{err}");
    }

    /// plan §domain-table: the projected contract lib table tops at 200 user slots
    /// (0..=199) — a compile error beyond the cap.
    #[test]
    fn contract_library_cap_is_two_hundred_user_slots() {
        let addrs: Vec<(String, field::Address)> = (0..201)
            .map(|i| {
                let mut bytes = [0u8; field::Address::SIZE];
                bytes[0] = 1u8;
                bytes[1] = (i / 256) as u8;
                bytes[2] = (i % 256) as u8;
                (format!("L{i}"), field::Address::from(bytes))
            })
            .collect();
        let src = format!(
            "pragma fitsh 1.0.0\ncontract C {{\n{}    function f() -> u64 {{ return 1 }}\n}}\n",
            addrs
                .iter()
                .map(|(n, _)| format!("    library [{n}]\n"))
                .collect::<String>()
        );
        let err =
            match crate::fitshc::compile_with_names(&src, &addrs, &crate::test_address_policy()) {
                Ok(_) => panic!("library #201 must exceed the 200-slot cap"),
                Err(e) => e.to_string(),
            };
        assert!(err.contains("tops at 200 user slots"), "{err}");
        // 200 libraries (the full user band) still compile.
        let addrs: Vec<(String, field::Address)> = (0..200)
            .map(|i| {
                let mut bytes = [0u8; field::Address::SIZE];
                bytes[0] = 1u8;
                bytes[1] = (i / 256) as u8;
                bytes[2] = (i % 256) as u8;
                (format!("L{i}"), field::Address::from(bytes))
            })
            .collect();
        let src = format!(
            "pragma fitsh 1.0.0\ncontract C {{\n{}    function f() -> u64 {{ return 1 }}\n}}\n",
            addrs
                .iter()
                .map(|(n, _)| format!("    library [{n}]\n"))
                .collect::<String>()
        );
        crate::fitshc::compile_with_names(&src, &addrs, &crate::test_address_policy())
            .unwrap_or_else(|e| panic!("200 libraries sit inside the user band: {e}"));
    }

    /// plan §7.1 (M1 slot decontrol) — function-body `lib` slot law after
    /// decontrol: every u8 slot 0..=255 may be hand-declared (`lib X = 0`,
    /// `lib X = 255` included — the pre-emptive band rejection is gone);
    /// conflicts are exactly the `bind_lib` duplicate-name / duplicate-slot
    /// checks; above u8 is the only range error left. The band conventions
    /// (slot 0 = main-call signer signalling, 200..=255 the injected band
    /// with 254/255 the harness `test`/`main` pair) live in the language
    /// documentation, not in the parser. Slot 0 with an explicit contract
    /// address (the standalone P2SH lockbox link, whose adrlibs table starts
    /// at 0 and has no signer) also still compiles.
    #[test]
    fn body_lib_statement_slot_law() {
        let compile = |body: &str| {
            let src = format!(
                "pragma fitsh 1.0.0\ncontract C {{\n    function f() -> u64 {{\n{body}\n        return 1\n    }}\n}}\n"
            );
            match crate::fitshc::compile_with_names(&src, &[], &crate::test_address_policy()) {
                Ok(_) => None,
                Err(e) => Some(e.to_string()),
            }
        };
        // every band compiles, including the previously rejected ones.
        assert!(
            compile("        lib X = 0").is_none(),
            "bare slot 0 compiles"
        );
        for slot in [1u8, 199, 200, 250, 253, 254, 255] {
            assert!(
                compile(&format!("        lib X = {slot}")).is_none(),
                "slot {slot} compiles"
            );
        }
        // Slot 0 with an explicit contract address is the standalone P2SH
        // lockbox link: no main-call signer exists on that path.
        let mut bytes = [0u8; field::Address::SIZE];
        bytes[0] = 1u8;
        bytes[1] = 0x42;
        let addr_lit = field::Address::from(bytes).to_readable();
        assert!(
            compile(&format!("        lib X = 0: {addr_lit}")).is_none(),
            "a slot-0 link line with an explicit contract address compiles"
        );
        // The only range law left: u8.
        let err = compile("        lib X = 256").expect("slot 256 must be rejected");
        assert!(err.contains("overflow"), "{err}");
        // duplicate name and duplicate slot are binding conflicts.
        let err = compile("        lib X = 1\n        lib X = 2")
            .expect("duplicate lib name must be rejected");
        assert!(err.contains("lib 'X' already bound"), "{err}");
        let err = compile("        lib X = 5\n        lib Y = 5")
            .expect("duplicate lib slot must be rejected");
        assert!(err.contains("lib index 5 binding already exists"), "{err}");
    }

    /// Golden C7 (misuse → no error): a source without any `pragma fitsh`
    /// compiles like any other — the directive is optional comment-grade.
    #[test]
    fn t7_c7_missing_pragma_compiles() {
        let src = "contract C {\n    function f() -> u64 { return 1 }\n}\n";
        let (tokens, spans) = Tokenizer::new(src.as_bytes(), crate::test_address_policy())
            .parse_with_spans()
            .unwrap();
        let mut state = ParseState::with_spans(tokens, spans, None);
        parse_top_level(&mut state, &crate::test_address_policy())
            .unwrap_or_else(|e| panic!("missing pragma must compile: {e}"));
        assert_eq!(state.version, None, "no pragma records no version");
    }

    /// Golden C7 (present → unchanged): when the pragma IS present it
    /// still parses and stays version-checked (minimal change: only the
    /// mandatory-presence rule retired, not the directive's checks).
    #[test]
    fn t7_c7_present_pragma_still_checked() {
        let good = "pragma fitsh 1.0.0\ncontract C {\n    function f() -> u64 { return 1 }\n}\n";
        let (tokens, spans) = Tokenizer::new(good.as_bytes(), crate::test_address_policy())
            .parse_with_spans()
            .unwrap();
        let mut state = ParseState::with_spans(tokens, spans, None);
        parse_top_level(&mut state, &crate::test_address_policy())
            .expect("present pragma compiles");
        assert!(state.version.is_some(), "the pragma records its version");

        let bad = "pragma fitsh 9.0.0\ncontract C {\n    function f() -> u64 { return 1 }\n}\n";
        let (tokens, spans) = Tokenizer::new(bad.as_bytes(), crate::test_address_policy())
            .parse_with_spans()
            .unwrap();
        let mut state = ParseState::with_spans(tokens, spans, None);
        let err = match parse_top_level(&mut state, &crate::test_address_policy()) {
            Err(e) => e.to_string(),
            Ok(_) => panic!("an unsupported pragma major version must still fail"),
        };
        assert!(err.contains("unsupported fitsh major version"), "{err}");
    }
}

#[cfg(test)]
mod const_same_cluster_tests {
    //! Plan §3.3 / D5 / A3 / R1 unit tests: same-cluster const domain,
    //! range validation, unannotated const effective width (`ir_node_effective_ty`),
    //! override parity, and 1-to-1 binding against runtime `Value::cast_param`.

    use super::*;
    use crate::fitshc::state::ConstOverride;
    use crate::lang::Tokenizer;

    fn parse_state_with_overrides(
        src: &str,
        overrides: Vec<(String, ConstOverride)>,
    ) -> Result<ParseState, String> {
        let (tokens, spans) = Tokenizer::new(src.as_bytes(), crate::test_address_policy())
            .parse_with_spans()
            .map_err(|e| e.to_string())?;
        let mut state = ParseState::with_spans(tokens, spans, None);
        state.const_overrides = overrides;
        parse_top_level(&mut state, &crate::test_address_policy()).map_err(|e| e.to_string())?;
        Ok(state)
    }

    fn parse_ok(src: &str) -> ParseState {
        parse_state_with_overrides(src, Vec::new())
            .unwrap_or_else(|e| panic!("expected compile success, got: {e}\nsrc:\n{src}"))
    }

    fn parse_err(src: &str) -> String {
        parse_state_with_overrides(src, Vec::new())
            .err()
            .unwrap_or_else(|| panic!("expected compile error, but succeeded\nsrc:\n{src}"))
    }

    fn sample_contract_addr(tail: u8) -> field::Address {
        let mut raw = [0u8; field::Address::SIZE];
        raw[0] = 1;
        raw[field::Address::SIZE - 1] = tail;
        field::Address::from(raw)
    }

    /// A3 sentences 1–3:
    /// - `const X: u64 = 1` compiles and produces effective type `U64`
    /// - `const X: u8 = 300` fails with range overflow
    /// - `const X: u64 = true` fails with cross-cluster error
    /// - `const X: u128 = 1` compiles and produces effective type `U128`
    #[test]
    fn a3_const_typed_pass_overflow_and_cross_cluster() {
        let st = parse_ok(
            "pragma fitsh 1.0.0\ncontract C {\n    const X: u64 = 1\n    const W: u128 = 1\n    function f() -> u64 { return X }\n}\n",
        );
        let x_node = &st.consts.iter().find(|(n, _)| n == "X").unwrap().1;
        assert_eq!(
            crate::lang::ir_node_effective_ty(x_node.as_ref()),
            Some(ValueTy::U64)
        );
        let w_node = &st.consts.iter().find(|(n, _)| n == "W").unwrap().1;
        assert_eq!(
            crate::lang::ir_node_effective_ty(w_node.as_ref()),
            Some(ValueTy::U128)
        );

        let err_overflow = parse_err(
            "pragma fitsh 1.0.0\ncontract C {\n    const X: u8 = 300\n    function f() -> u64 { return X }\n}\n",
        );
        assert!(
            err_overflow.contains("integer 300 overflows u8"),
            "{err_overflow}"
        );

        let err_cross = parse_err(
            "pragma fitsh 1.0.0\ncontract C {\n    const X: u64 = true\n    function f() -> u64 { return X }\n}\n",
        );
        assert!(err_cross.contains("same-cluster"), "{err_cross}");
        assert!(err_cross.contains("true"), "{err_cross}");
        assert!(err_cross.contains("u64"), "{err_cross}");
    }

    /// A3 sentence 3: unannotated `const X = 1` carries the node's real output
    /// width (`ir_node_effective_ty` == `U8`, NOT `U128`), and flows into L1
    /// exact-width checks (struct field write `p.x = X` rejects `U8` on a `u64`
    /// field, while `const Y: u64 = 1` and `const Z = 1u64` pass).
    #[test]
    fn a3_unannotated_const_effective_width_is_node_output_width() {
        let st = parse_ok(
            r#"pragma fitsh 1.0.0
contract C {
    const A = 1
    const B = 300
    const C32 = 70000
    const D64 = 5000000000
    const E128 = 18446744073709551616
    const SUF = 1u64
    const CH = 'k'
    const FL = true
    const BY = "hi"
    const EM = 0x
    function f() -> u64 { return A }
}
"#,
        );
        let eff = |name: &str| {
            let node = &st.consts.iter().find(|(n, _)| n == name).unwrap().1;
            crate::lang::ir_node_effective_ty(node.as_ref())
        };
        assert_eq!(
            eff("A"),
            Some(ValueTy::U8),
            "const A = 1 must be U8, not U128"
        );
        assert_eq!(eff("B"), Some(ValueTy::U16));
        assert_eq!(eff("C32"), Some(ValueTy::U32));
        assert_eq!(eff("D64"), Some(ValueTy::U64));
        assert_eq!(eff("E128"), Some(ValueTy::U128));
        assert_eq!(eff("SUF"), Some(ValueTy::U64));
        assert_eq!(eff("CH"), Some(ValueTy::U8));
        assert_eq!(eff("FL"), Some(ValueTy::Bool));
        assert_eq!(eff("BY"), Some(ValueTy::Bytes));
        assert_eq!(eff("EM"), Some(ValueTy::Bytes));

        // Unannotated `const X = 1` (U8) must be rejected on an exact u64 field write.
        let err = parse_err(
            r#"pragma fitsh 1.0.0
contract C {
    struct Point { x: u64, y: u64 }
    const X = 1
    function f() -> u64 {
        var p = Point { x: 1, y: 2 }
        p.x = X
        return p.x
    }
}
"#,
        );
        assert!(err.contains("u8") && err.contains("u64"), "{err}");

        // Explicitly annotated `const X: u64 = 1`, suffixed `const Y = 1u64`,
        // and `const Z: u128 = 1` carry their declared widths into exact writes.
        parse_ok(
            r#"pragma fitsh 1.0.0
contract C {
    struct Point { x: u64, y: u64 }
    struct Wide { v: u128 }
    const X: u64 = 1
    const Y = 1u64
    const Z: u128 = 1
    function f() -> u128 {
        var p = Point { x: 1, y: 2 }
        p.x = X
        p.y = Y
        var w = Wide { v: 0 }
        w.v = Z
        return w.v
    }
}
"#,
        );
    }

    /// boundary cases for source literals and function-body `const` statements:
    /// - `const B: bool = true` / `false` (same type) pass
    /// - `'k'` is U8: `const C: u8 = 'k'` and `const C64: u64 = 'k'` pass;
    ///   `const S: bytes = 'k'` is cross-cluster (`u8 -> bytes`) and rejected
    /// - `Address <-> Bytes` pass (with 21B + supported-version check for `Bytes -> Address`)
    /// - All cross-cluster scalar pairs (`bool <-> uint/bytes/address`,
    ///   `uint <-> bytes/address`) are rejected both at contract top level and
    ///   inside function bodies.
    #[test]
    fn const_same_cluster_boundary_cases() {
        let addr = sample_contract_addr(0x11);
        let addr_text = addr.to_readable();
        let addr_hex = format!("0x{}", hex::encode(addr.as_bytes()));

        // Valid same-cluster forms.
        let st = parse_ok(&format!(
            r#"pragma fitsh 1.0.0
contract C {{
    const B1: bool = true
    const B2: bool = false
    const C8: u8 = 'k'
    const C64: u64 = 'k'
    const N8: u8 = 1u64
    const AB: bytes = {addr_text}
    const BA: address = {addr_hex}
    function f() -> u64 {{
        const LOCAL_OK: u64 = 7
        const LOCAL_BOOL: bool = false
        return LOCAL_OK
    }}
}}
"#
        ));
        let eff = |name: &str| {
            let node = &st.consts.iter().find(|(n, _)| n == name).unwrap().1;
            crate::lang::ir_node_effective_ty(node.as_ref())
        };
        assert_eq!(eff("B1"), Some(ValueTy::Bool));
        assert_eq!(eff("C8"), Some(ValueTy::U8));
        assert_eq!(eff("C64"), Some(ValueTy::U64));
        assert_eq!(eff("N8"), Some(ValueTy::U8));
        assert_eq!(eff("AB"), Some(ValueTy::Bytes));
        assert_eq!(eff("BA"), Some(ValueTy::Address));

        // Cross-cluster forms that MUST fail.
        for decl in [
            "const X: u8 = false".to_string(),
            "const X: u128 = true".to_string(),
            "const X: bool = 1".to_string(),
            "const X: bool = 0".to_string(),
            "const X: bool = \"a\"".to_string(),
            format!("const X: bool = {addr_text}"),
            "const X: bytes = true".to_string(),
            "const X: bytes = 'k'".to_string(),
            "const X: bytes = 1".to_string(),
            "const X: u64 = \"a\"".to_string(),
            "const X: u64 = 0x01".to_string(),
            format!("const X: u64 = {addr_text}"),
            "const X: address = true".to_string(),
            "const X: address = 1".to_string(),
            "const X: address = 'k'".to_string(),
        ] {
            let src = format!(
                "pragma fitsh 1.0.0\ncontract C {{\n    {decl}\n    function f() -> u64 {{ return 1 }}\n}}\n"
            );
            let err = parse_err(&src);
            assert!(
                err.contains("same-cluster"),
                "decl `{decl}` should fail with same-cluster error, got: {err}"
            );
        }

        // Bytes -> Address value-domain checks (wrong length & invalid version).
        let bad_len = parse_err(
            "pragma fitsh 1.0.0\ncontract C {\n    const A: address = 0x0102\n    function f() -> u64 { return 1 }\n}\n",
        );
        assert!(!bad_len.contains("same-cluster"), "{bad_len}");
        let mut bad_ver_raw = [0u8; field::Address::SIZE];
        bad_ver_raw[0] = 0x02;
        bad_ver_raw[20] = 1;
        let bad_ver = parse_err(&format!(
            "pragma fitsh 1.0.0\ncontract C {{\n    const A: address = 0x{}\n    function f() -> u64 {{ return 1 }}\n}}\n",
            hex::encode(bad_ver_raw)
        ));
        assert!(!bad_ver.contains("same-cluster"), "{bad_ver}");

        // Function-body `const` statements share the exact same law.
        let body_cross = parse_err(
            "pragma fitsh 1.0.0\ncontract C {\n    function f() -> u64 {\n        const X: u64 = true\n        return X\n    }\n}\n",
        );
        assert!(body_cross.contains("same-cluster"), "{body_cross}");
        let body_overflow = parse_err(
            "pragma fitsh 1.0.0\ncontract C {\n    function f() -> u64 {\n        const X: u8 = 300\n        return X\n    }\n}\n",
        );
        assert!(
            body_overflow.contains("integer 300 overflows u8"),
            "{body_overflow}"
        );
    }

    /// Override path parity across all clusters, including unannotated defaults.
    #[test]
    fn const_override_same_cluster_enforcement() {
        let addr = sample_contract_addr(0x33);

        // Cross-cluster overrides rejected across all pairs.
        let cases: &[(&str, ConstOverride)] = &[
            ("const X: u64 = 5", ConstOverride::Bool(true)),
            ("const X: u64", ConstOverride::Bytes(vec![1])),
            ("const X: u64", ConstOverride::Address(addr)),
            ("const X: bool = true", ConstOverride::Int(1)),
            ("const X: bool", ConstOverride::Bytes(vec![1])),
            ("const X: bytes = 0x01", ConstOverride::Int(1)),
            ("const X: bytes", ConstOverride::Bool(false)),
            ("const X: address", ConstOverride::Int(1)),
            ("const X: address", ConstOverride::Bool(true)),
            // Unannotated defaults still enforce their inferred cluster.
            ("const X = 5", ConstOverride::Bool(true)),
            ("const X = 5", ConstOverride::Bytes(vec![1])),
            ("const X = true", ConstOverride::Int(1)),
        ];
        for (decl, over) in cases {
            let src = format!(
                "pragma fitsh 1.0.0\ncontract C {{\n    {decl}\n    function f() -> u64 {{ return 1 }}\n}}\n"
            );
            let err = parse_state_with_overrides(&src, vec![("X".to_string(), over.clone())])
                .err()
                .unwrap_or_else(|| panic!("expected cross-cluster error for `{decl}` + {over:?}"));
            assert!(
                err.contains("same-cluster"),
                "`{decl}` + {over:?} expected same-cluster error, got: {err}"
            );
        }

        // Unannotated `const X = 5` overridden with `Int(300)` stays natural U16
        // (neither falsely overflows u8 nor bloats to u128).
        let st = parse_state_with_overrides(
            "pragma fitsh 1.0.0\ncontract C {\n    const X = 5\n    function f() -> u64 { return X }\n}\n",
            vec![("X".to_string(), ConstOverride::Int(300))],
        )
        .unwrap();
        let x_node = &st.consts.iter().find(|(n, _)| n == "X").unwrap().1;
        assert_eq!(
            crate::lang::ir_node_effective_ty(x_node.as_ref()),
            Some(ValueTy::U16)
        );

        // Explicit `const X: u128` overridden with `Int(7)` produces effective U128.
        let st = parse_state_with_overrides(
            "pragma fitsh 1.0.0\ncontract C {\n    const X: u128\n    function f() -> u128 { return X }\n}\n",
            vec![("X".to_string(), ConstOverride::Int(7))],
        )
        .unwrap();
        let x_node = &st.consts.iter().find(|(n, _)| n == "X").unwrap().1;
        assert_eq!(
            crate::lang::ir_node_effective_ty(x_node.as_ref()),
            Some(ValueTy::U128)
        );

        // Bad Bytes -> Address override fails value-domain check.
        let err = parse_state_with_overrides(
            "pragma fitsh 1.0.0\ncontract C {\n    const A: address\n    function f() -> address { return A }\n}\n",
            vec![("A".to_string(), ConstOverride::Bytes(vec![0u8; 20]))],
        )
        .err()
        .expect("20-byte Bytes override on address const must fail");
        assert!(!err.contains("same-cluster"), "{err}");
    }

    /// Plan R1 regression: exhaustively cross-check the compile-time const
    /// same-cluster predicate against VM runtime `Value::check_param_type`
    /// across every scalar `(src, dst)` pair so the two tables can never drift.
    #[test]
    fn r1_const_same_cluster_matches_vm_cast_param_exhaustively() {
        use crate::value::Value;
        let addr = sample_contract_addr(0x77);
        let samples: &[(ValueTy, Value)] = &[
            (ValueTy::Nil, Value::Nil),
            (ValueTy::Bool, Value::Bool(true)),
            (ValueTy::U8, Value::U8(1)),
            (ValueTy::U16, Value::U16(1)),
            (ValueTy::U32, Value::U32(1)),
            (ValueTy::U64, Value::U64(1)),
            (ValueTy::U128, Value::U128(1)),
            (ValueTy::Bytes, Value::Bytes(addr.as_bytes().to_vec())),
            (ValueTy::Address, Value::Address(addr)),
        ];
        for (src_ty, sample) in samples {
            assert_eq!(sample.ty(), *src_ty);
            for (dst_ty, _) in samples {
                let compile_ok = crate::lang::is_const_same_cluster(*src_ty, *dst_ty);
                let runtime_ok = sample
                    .check_param_type(*dst_ty, &crate::test_address_policy())
                    .is_ok();
                assert_eq!(
                    compile_ok, runtime_ok,
                    "drift between const same-cluster table and VM cast_param for {src_ty:?} -> {dst_ty:?}"
                );
                let check_ok = crate::lang::check_const_value_same_cluster(
                    sample,
                    *dst_ty,
                    &crate::test_address_policy(),
                )
                .is_ok();
                assert_eq!(
                    check_ok, runtime_ok,
                    "drift between check_const_value_same_cluster and VM cast_param for {src_ty:?} -> {dst_ty:?}"
                );
            }
        }
    }
}

#[cfg(test)]
#[path = "diagnostics/parse_top.rs"]
mod diagnostic_tests;
