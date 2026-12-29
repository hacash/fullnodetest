#[cfg(test)]
mod hygiene_keep_t {
    use super::*;

    /// Token helper: `i("x")` identifier, `r("x")` raw identifier, `k(":")`
    /// keyword by source spelling, `p('{')` partition.
    fn i(name: &str) -> Token {
        Token::Identifier(name.into())
    }
    fn r(name: &str) -> Token {
        Token::RawIdentifier(name.into())
    }
    fn k(spelling: &str) -> Token {
        Token::Keyword(KwTy::build(spelling).expect("kw"))
    }
    fn p(c: char) -> Token {
        Token::Partition(c)
    }
    fn o(sym: &str) -> Token {
        Token::Operator(OpTy::build(sym).expect("op"))
    }
    fn keeps(tokens: &[Token]) -> Vec<String> {
        let keep = hygienic_keep_positions(tokens);
        tokens
            .iter()
            .enumerate()
            .filter(|(i, t)| {
                matches!(t, Token::Identifier(_) | Token::RawIdentifier(_)) && keep.contains(i)
            })
            .map(|(_, t)| t.ident_text().unwrap().to_string())
            .collect()
    }
    fn kept_tokens(tokens: &[Token], map: &[(&str, &str)]) -> Vec<Token> {
        let map = map
            .iter()
            .map(|(a, b)| ((*a).to_string(), (*b).to_string()))
            .collect();
        rename_tokens(tokens, &map)
    }

    /// constructor field names keep; the value position renames; map
    /// keys rename (D-S10: keys are variable references).
    #[test]
    fn constructor_field_names_keep_values_and_map_keys_rename() {
        let toks = vec![i("Point"), p('{'), i("x"), k(":"), i("x"), p('}')];
        assert_eq!(keeps(&toks), vec!["x".to_string()], "{toks:?}");
        // `Point` above is the ctor head (kept as a field head), the first
        // `x` is the field name, the second `x` renames.
        let out = kept_tokens(&toks, &[("x", "__f_x_0")]);
        assert_eq!(
            out,
            vec![i("Point"), p('{'), i("x"), k(":"), i("__f_x_0"), p('}')]
        );

        // Map keys are variable references: both rename.
        let map_toks = vec![k("map"), p('{'), i("k"), k(":"), i("v"), p('}')];
        assert!(keeps(&map_toks).is_empty(), "{:?}", keeps(&map_toks));
    }

    /// raw field names keep raw; raw variable references rename to the
    /// fresh plain name.
    #[test]
    fn raw_field_keeps_raw_reference_renames_plain() {
        let toks = vec![i("Point"), p('{'), i("x"), k(":"), r("x"), p('}')];
        let out = kept_tokens(&toks, &[("x", "__f_x_0")]);
        assert_eq!(
            out,
            vec![i("Point"), p('{'), i("x"), k(":"), i("__f_x_0"), p('}')]
        );
    }

    /// type positions keep — `as`/`is` targets, `-> T`, annotation and
    /// parameter-list annotations, `ref` heads and `<...>` parameters.
    /// Everything variable-position (including the binding names before the
    /// annotation colons) stays renameable.
    #[test]
    fn type_positions_keep() {
        let cases: Vec<(Vec<Token>, Vec<&str>)> = vec![
            (vec![i("x"), k("as"), i("Point")], vec!["Point"]),
            (vec![i("l"), k("as"), k("ref"), i("Point")], vec!["Point"]),
            (vec![i("q"), k("is"), i("Point")], vec!["Point"]),
            (
                vec![k("var"), i("p"), k(":"), i("Point"), k("="), i("p")],
                vec!["Point"],
            ),
            (
                vec![
                    k("let"),
                    i("q"),
                    k(":"),
                    k("ref"),
                    i("Token"),
                    k("="),
                    i("q"),
                ],
                vec!["Token"],
            ),
            (
                vec![
                    k("function"),
                    i("f"),
                    p('('),
                    i("t"),
                    k(":"),
                    k("ref"),
                    i("Token"),
                    p(','),
                    i("n"),
                    k(":"),
                    k("u64"),
                    p(')'),
                    p('{'),
                    i("n"),
                    p('}'),
                ],
                vec!["Token"],
            ),
            (
                vec![i("f"), k("->"), i("Point"), p('{'), i("e"), p('}')],
                vec!["Point"],
            ),
            (
                vec![
                    k("var"),
                    i("m"),
                    k(":"),
                    k("map"),
                    o("<"),
                    k("u64"),
                    p(','),
                    i("Point"),
                    o(">"),
                    k("="),
                    i("m"),
                ],
                vec!["Point"],
            ),
        ];
        for (toks, expect) in &cases {
            assert_eq!(
                keeps(toks),
                expect.iter().map(|s| s.to_string()).collect::<Vec<_>>(),
                "tokens {toks:?}"
            );
        }
    }

    /// ternary resistance — a brace a condition identifier opened
    /// (`if x { .. }`) must not leak the field-name keep onto a ternary's
    /// branches, and ternary colons never start a type tail.
    #[test]
    fn ternary_branches_keep_renaming() {
        let toks = vec![
            k("if"),
            i("flag"),
            p('{'),
            i("a"),
            p('?'),
            i("a"),
            k(":"),
            i("b"),
            p('}'),
        ];
        assert!(
            keeps(&toks).is_empty(),
            "condition and branches rename: {toks:?}"
        );
        let toks = vec![
            k("var"),
            i("c"),
            k("="),
            i("x"),
            p('?'),
            i("a"),
            k(":"),
            i("b"),
        ];
        assert!(keeps(&toks).is_empty(), "no keeps: {toks:?}");
    }

    /// declaration braces (`struct P { x: u64 }`) keep field names and
    /// their types; constructor values still rename.
    #[test]
    fn struct_declaration_fields_and_types_keep() {
        let decl = vec![
            k("struct"),
            i("Pair"),
            p('{'),
            i("left"),
            k(":"),
            i("Point"),
            p(','),
            i("right"),
            k(":"),
            k("ref"),
            i("Token"),
            p('}'),
        ];
        assert_eq!(
            keeps(&decl),
            vec![
                "left".to_string(),
                "Point".to_string(),
                "right".to_string(),
                "Token".to_string()
            ],
            "field names and field types keep: {decl:?}"
        );
    }

    /// Existing behavior: selectors after `.` keep; `$` slot aliases and
    /// plain references rename as before.
    #[test]
    fn selectors_keep_references_rename() {
        let toks = vec![
            i("Core"),
            k("."),
            i("c"),
            p('('),
            p(')'),
            i("c"),
            k("="),
            i("c"),
        ];
        let out = kept_tokens(&toks, &[("c", "__m_c_0")]);
        assert_eq!(
            out,
            vec![
                i("Core"),
                k("."),
                i("c"),
                p('('),
                p(')'),
                i("__m_c_0"),
                k("="),
                i("__m_c_0")
            ]
        );
    }
}
