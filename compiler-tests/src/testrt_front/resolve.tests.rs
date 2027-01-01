// ---------------------------------------------------------------------------
// PLAN §deploy-and-world tests: the full deploy-source resolution order and
// the bare-name (library/inherit) address priority chain.
// ---------------------------------------------------------------------------
#[cfg(test)]
mod b2_deploy_order_tests {
    use super::*;

    fn tmp(tag: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("fitshc-b2-deploy-{}-{tag}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn write(dir: &Path, name: &str, text: &str) -> PathBuf {
        let p = dir.join(name);
        std::fs::write(&p, text).unwrap();
        p
    }

    fn contract_addr(seed: u8) -> Address {
        let mut b = [0u8; Address::SIZE];
        b[0] = 1;
        b[1] = seed;
        Address::from(b)
    }

    /// Explicit `src` beats everything (C6: through the three legal
    /// spellings — the old "exact existing spelling wins, any extension"
    /// law is retired, so a `.txt` spelling is a directed error even when
    /// the file exists).
    #[test]
    fn explicit_src_wins_over_same_file_src_table_and_siblings() {
        let dir = tmp("order1");
        let _exact_txt = write(&dir, "C.txt", "x");
        let stem_fitsh = write(&dir, "C.fitsh", "x");
        let entry = write(&dir, "entry.test.fitsh", "x");
        let mut src_map = BTreeMap::new();
        src_map.insert("C".to_string(), stem_fitsh.clone());
        // 1. C6: a non-.fitsh/.code extension is a directed error — even
        //    when that exact file exists (the retired exact-path law).
        let err = resolve_deploy_path_rt(
            "C",
            Some("C.txt"),
            &dir,
            1,
            &src_map,
            Some(&entry),
            &["C".to_string()],
        )
        .unwrap_err();
        assert!(
            err.contains("line 1") && err.contains("'.txt'") && err.contains("stem"),
            "{err}"
        );
        // 2. the explicit stem falls to `{stem}.fitsh` — still above the
        //    same-file contract and the `[src]` table.
        let got = resolve_deploy_path_rt(
            "C",
            Some("C"),
            &dir,
            1,
            &src_map,
            Some(&entry),
            &["C".to_string()],
        )
        .unwrap();
        assert_eq!(got, stem_fitsh);
    }

    /// the three legal `src` spellings and the directed not-found
    /// errors — an exact `.fitsh` compiles from source, an exact `.code`
    /// loads the artifact, a stem tries `{stem}.fitsh` then `{stem}.code`;
    /// a missing exact spelling names its single path, a missing stem
    /// lists both searched paths.
    #[test]
    fn src_three_spellings_and_directed_not_found_errors() {
        let dir = tmp("order1b");
        let stem_fitsh = write(&dir, "S.fitsh", "x");
        let stem_code = write(&dir, "S.code", "x");
        let entry = write(&dir, "entry.test.fitsh", "x");
        // Exact `.fitsh` spelling: the source file, verbatim.
        let got = resolve_deploy_path_rt(
            "S",
            Some("S.fitsh"),
            &dir,
            1,
            &BTreeMap::new(),
            Some(&entry),
            &[],
        )
        .unwrap();
        assert_eq!(got, stem_fitsh);
        // Exact `.code` spelling: the artifact, verbatim (even though the
        // sibling `.fitsh` exists — no fallback inside an exact spelling).
        let got = resolve_deploy_path_rt(
            "S",
            Some("S.code"),
            &dir,
            1,
            &BTreeMap::new(),
            Some(&entry),
            &[],
        )
        .unwrap();
        assert_eq!(got, stem_code);
        // Stem: `.fitsh` wins while both spellings exist.
        let got =
            resolve_deploy_path_rt("S", Some("S"), &dir, 1, &BTreeMap::new(), Some(&entry), &[])
                .unwrap();
        assert_eq!(got, stem_fitsh);
        // Stem with only the artifact left: falls to `.code`.
        std::fs::remove_file(&stem_fitsh).unwrap();
        let got =
            resolve_deploy_path_rt("S", Some("S"), &dir, 1, &BTreeMap::new(), Some(&entry), &[])
                .unwrap();
        assert_eq!(got, stem_code);
        // Missing exact `.fitsh`: the error names the single searched path.
        let err = resolve_deploy_path_rt(
            "S",
            Some("Missing.fitsh"),
            &dir,
            2,
            &BTreeMap::new(),
            Some(&entry),
            &[],
        )
        .unwrap_err();
        assert!(
            err.contains("line 2")
                && err.contains("no source file")
                && err.contains("Missing.fitsh"),
            "{err}"
        );
        // Missing exact `.code`: named as the precompiled artifact.
        let err = resolve_deploy_path_rt(
            "S",
            Some("Missing.code"),
            &dir,
            3,
            &BTreeMap::new(),
            Some(&entry),
            &[],
        )
        .unwrap_err();
        assert!(
            err.contains("line 3")
                && err.contains("no precompiled artifact")
                && err.contains("Missing.code"),
            "{err}"
        );
        // Missing stem: the error lists BOTH searched paths.
        let err = resolve_deploy_path_rt(
            "S",
            Some("Nope"),
            &dir,
            4,
            &BTreeMap::new(),
            Some(&entry),
            &[],
        )
        .unwrap_err();
        assert!(
            err.contains("line 4") && err.contains("Nope.fitsh") && err.contains("Nope.code"),
            "{err}"
        );
    }

    /// Same-file contract block (priority 2) outranks the `[src]` table (3)
    /// and the same-directory siblings (4).
    #[test]
    fn same_file_contract_beats_src_table_and_siblings() {
        let dir = tmp("order2");
        let sibling = write(&dir, "C.fitsh", "x");
        let entry = write(&dir, "entry.test.fitsh", "x");
        let mut src_map = BTreeMap::new();
        src_map.insert("C".to_string(), sibling.clone());
        let got = resolve_deploy_path_rt(
            "C",
            None,
            &dir,
            1,
            &src_map,
            Some(&entry),
            &["C".to_string()],
        )
        .unwrap();
        assert_eq!(
            got, entry,
            "same-file contract block outranks [src] and siblings"
        );
    }

    /// `[src]` (existing path) outranks the sibling `<Name>.fitsh`, which
    /// outranks `<Name>.code`; a NON-existing `[src]` path falls through.
    #[test]
    fn src_table_beats_sibling_fitsh_which_beats_code() {
        let dir = tmp("order3");
        let sibling_fitsh = write(&dir, "C.fitsh", "x");
        let sibling_code = write(&dir, "C.code", "x");
        let entry = write(&dir, "entry.test.fitsh", "x");
        // No [src], no same-file: the sibling .fitsh wins over .code.
        let got = resolve_deploy_path_rt("C", None, &dir, 1, &BTreeMap::new(), Some(&entry), &[])
            .unwrap();
        assert_eq!(got, sibling_fitsh);
        // .code when no .fitsh exists.
        std::fs::remove_file(&sibling_fitsh).unwrap();
        let got = resolve_deploy_path_rt("C", None, &dir, 1, &BTreeMap::new(), Some(&entry), &[])
            .unwrap();
        assert_eq!(got, sibling_code);
        // A NON-existing [src] path is skipped (falls back to the sibling).
        let mut broken = BTreeMap::new();
        broken.insert("C".to_string(), dir.join("missing.fitsh"));
        std::fs::write(&sibling_fitsh, b"x").unwrap();
        let got = resolve_deploy_path_rt("C", None, &dir, 1, &broken, Some(&entry), &[]).unwrap();
        assert_eq!(got, sibling_fitsh);
        // An existing [src] path beats both siblings.
        let src_path = write(&dir, "elsewhere.fitsh", "x");
        let mut src_map = BTreeMap::new();
        src_map.insert("C".to_string(), src_path.clone());
        let got = resolve_deploy_path_rt("C", None, &dir, 1, &src_map, Some(&entry), &[]).unwrap();
        assert_eq!(got, src_path);
    }

    /// No source at all: the error names the line and the searched shapes.
    #[test]
    fn no_source_at_all_errors_with_candidates() {
        let dir = tmp("order4");
        let entry = write(&dir, "entry.test.fitsh", "x");
        let err =
            resolve_deploy_path_rt("Nope", None, &dir, 3, &BTreeMap::new(), Some(&entry), &[])
                .unwrap_err();
        assert!(
            err.contains("line 3") && err.contains("Nope") && err.contains("Nope.fitsh"),
            "{err}"
        );
    }

    /// The bare-name (library/inherit) address priority chain (PLAN §value):
    /// this-run bindings > CLI --addr > state.json `addr` contract anchor >
    /// fitsh.toml `[addr]`; a state.json `{"pass": ..}` entry or a
    /// NON-contract anchor is a directed non-contract-address error.
    #[test]
    fn resolve_dep_priority_cli_over_state_over_toml_with_non_contract_errors() {
        let dir = tmp("depprio");
        let toml_addr = contract_addr(9);
        write(
            &dir,
            "fitsh.toml",
            &format!("[addr]\nTo = \"{}\"\n", toml_addr.to_readable()),
        );
        let entry = write(
            &dir,
            "e.test.fitsh",
            "pragma fitsh 1.0.0\ncontract Q {\n    function external noop() {\n    }\n}\n",
        );
        let cli_addr = contract_addr(1);
        let state_addr = contract_addr(2);
        let non_contract = {
            let mut b = [0u8; Address::SIZE];
            b[0] = 0u8;
            b[1] = 3;
            Address::from(b)
        };
        let world = vec![
            crate::teststate::WorldAddrEntry {
                name: "X".to_string(),
                line: 1,
                form: crate::teststate::WorldAddrForm::Anchor(state_addr),
            },
            crate::teststate::WorldAddrEntry {
                name: "P".to_string(),
                line: 2,
                form: crate::teststate::WorldAddrForm::Pass("p".to_string()),
            },
            crate::teststate::WorldAddrEntry {
                name: "N".to_string(),
                line: 3,
                form: crate::teststate::WorldAddrForm::Anchor(non_contract),
            },
        ];
        let mut ctx = PreludeCtx::new(
            &entry,
            &[],
            &world,
            false,
            false,
            false,
            crate::vm::lang::syntax::GuardLevel::L2,
            Overlay::Debug,
            false,
            BTreeMap::from([("X".to_string(), cli_addr)]),
            Vec::new(),
            crate::test_address_policy(),
        )
        .unwrap();
        // CLI (4) beats the state.json contract anchor (3).
        assert_eq!(
            ctx.resolve_dep("X", "caller", 1, 0, &crate::test_address_policy())
                .unwrap(),
            cli_addr
        );
        // Without the CLI entry, the state anchor (3) beats the toml [addr]
        // and note X never reached the toml layer even though [addr] could
        // have carried it.
        ctx.addr_cli.remove("X");
        assert_eq!(
            ctx.resolve_dep("X", "caller", 1, 0, &crate::test_address_policy())
                .unwrap(),
            state_addr
        );
        // The toml layer answers a name neither CLI nor state carries.
        assert_eq!(
            ctx.resolve_dep("To", "caller", 2, 0, &crate::test_address_policy())
                .unwrap(),
            toml_addr
        );
        // A pass entry is a directed non-contract error — never an implicit
        // deploy of a same-named source.
        let err = ctx
            .resolve_dep("P", "caller", 6, 0, &crate::test_address_policy())
            .unwrap_err();
        assert!(
            err.contains("pass entry") && err.contains("not a contract address"),
            "{err}"
        );
        // A non-contract anchor ditto.
        let err = ctx
            .resolve_dep("N", "caller", 7, 0, &crate::test_address_policy())
            .unwrap_err();
        assert!(err.contains("not a CONTRACT address"), "{err}");
    }
}

#[cfg(test)]
#[path = "maincall_arity.rs"]
mod maincall_arity;
