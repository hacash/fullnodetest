#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn private_local_renaming_preserves_member_names() {
        let mut tokens = vec![
            Keyword(crate::rt::KwTy::Var),
            Identifier("c".into()),
            Keyword(crate::rt::KwTy::Assign),
            Integer(1),
            Identifier("Core".into()),
            Keyword(crate::rt::KwTy::Dot),
            Identifier("c".into()),
            Partition('('),
            Partition(')'),
        ];
        let mut occupied = HashSet::from(["c".to_owned(), "Core".to_owned()]);

        hygienize_locals(&mut tokens, 4, &mut occupied);

        assert_eq!(tokens[1], Identifier("c__macro_4".into()));
        assert_eq!(tokens[6], Identifier("c".into()));
    }

    /// Invocation-shape helper: `macro name(args..)` as a token vector.
    fn call(name: &str, args: &[&str]) -> Vec<Token> {
        let mut t = vec![
            Keyword(crate::rt::KwTy::Macro),
            Identifier(name.to_string()),
            Partition('('),
        ];
        for (i, a) in args.iter().enumerate() {
            if i > 0 {
                t.push(Partition(','));
            }
            t.push(Identifier((*a).to_string()));
        }
        t.push(Partition(')'));
        t
    }

    /// an expansion result may carry further macro calls; they
    /// expand recursively — a finite chain (`a` → `b` → plain body) fully
    /// resolves.
    #[test]
    fn finite_macro_chain_expands_recursively() {
        let macros = vec![
            MacroDef {
                name: "a".into(),
                params: vec!["$x".into()],
                body: {
                    let mut t = vec![
                        Keyword(crate::rt::KwTy::Var),
                        Identifier("y".into()),
                        Keyword(crate::rt::KwTy::Assign),
                        Integer(1),
                    ];
                    t.extend(call("b", &["y"]));
                    t
                },
            },
            MacroDef {
                name: "b".into(),
                params: vec!["$y".into()],
                body: vec![Keyword(crate::rt::KwTy::Log), Identifier("$y".into())],
            },
        ];
        let (out, _) = expand_macros_with_spans(call("a", &["x"]), &[], &macros, &[]).unwrap();
        assert!(
            !out.iter()
                .any(|t| matches!(t, Keyword(crate::rt::KwTy::Macro))),
            "the chained call must be fully expanded: {out:?}"
        );
        assert!(
            out.contains(&Keyword(crate::rt::KwTy::Log)),
            "b's body landed: {out:?}"
        );
        // Hygiene rides the chain: a's `var y` became `y__macro_0`, and the
        // chained `macro b(y)` argument — renamed with it — substitutes into
        // b's `$y` as the same hygienized name.
        assert!(
            out.ends_with(&[
                Keyword(crate::rt::KwTy::Log),
                Identifier("y__macro_0".to_string())
            ]),
            "b's body landed with its substituted argument: {out:?}"
        );
    }

    /// recursive expansion is depth-bounded — a self-recursive
    /// macro errors past the 32-deep cap (not the total-expansion cap).
    #[test]
    fn recursive_expansion_hits_the_depth_cap() {
        let macros = vec![MacroDef {
            name: "r".into(),
            params: vec![],
            body: call("r", &[]),
        }];
        let err = expand_macros_with_spans(call("r", &[]), &[], &macros, &[])
            .unwrap_err()
            .to_string();
        assert!(
            err.contains("macro expansion depth limit exceeded"),
            "{err}"
        );
        assert!(err.contains("recursive macro 'r'"), "{err}");
    }

    /// Mutually recursive macros are equally bounded.
    #[test]
    fn mutually_recursive_expansion_is_bounded() {
        let macros = vec![
            MacroDef {
                name: "p".into(),
                params: vec![],
                body: call("q", &[]),
            },
            MacroDef {
                name: "q".into(),
                params: vec![],
                body: call("p", &[]),
            },
        ];
        let err = expand_macros_with_spans(call("p", &[]), &[], &macros, &[])
            .unwrap_err()
            .to_string();
        assert!(
            err.contains("macro expansion depth limit exceeded"),
            "{err}"
        );
    }
}
