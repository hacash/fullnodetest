#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("fitshc-toml-{}-{tag}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn write(dir: &Path, name: &str, text: &str) -> PathBuf {
        let p = dir.join(name);
        std::fs::write(&p, text).unwrap();
        p
    }

    /// IA-TESTFR-07: the toml crate renders a duplicate `[table]` header as
    /// a two-line message ("invalid table header" + a spanless-looking
    /// "duplicate key `test` in document root" line), so the actionable
    /// part surfaced without a usable position. `serde_err` now pre-scans
    /// for the repeated header and emits ONE line naming it with the
    /// SECOND definition's line (and the first's).
    #[test]
    fn duplicate_table_header_error_carries_the_line() {
        let dir = tmp("dup-header");
        write(
            &dir,
            FITSH_TOML,
            "[test]\nstate = \"s.json\"\n\n[test]\nfiles = [\"a.test.fitsh\"]\n",
        );
        let err = match load(&dir, &crate::test_address_policy()) {
            Err(e) => e,
            Ok(_) => panic!("a duplicated [test] header must be rejected"),
        };
        assert!(err.contains(":4:"), "the second header's line: {err}");
        assert!(err.contains("duplicate table header '[test]'"), "{err}");
    }

    #[test]
    fn discover_walks_upward_and_takes_the_first() {
        let root = tmp("discover");
        std::fs::create_dir_all(root.join("a/b/c")).unwrap();
        let top = write(&root, FITSH_TOML, "[project]\nmain = \"x.fitsh\"\n");
        // First found from a/b/c is the root one; a nearer one wins.
        assert_eq!(discover(&root.join("a/b/c")), Some(top.clone()));
        let near = write(
            &root.join("a/b"),
            FITSH_TOML,
            "[project]\nmain = \"y.fitsh\"\n",
        );
        assert_eq!(discover(&root.join("a/b/c")), Some(near.clone()));
        assert_eq!(discover(&root.join("a/b")), Some(near));
        assert_eq!(discover(&root.join("a")), Some(top));
    }

    #[test]
    fn no_toml_yields_defaults() {
        let dir = tmp("none");
        let cfg = load(&dir, &crate::test_address_policy()).unwrap();
        assert!(cfg.path.is_none());
        assert!(cfg.main.is_none());
        assert!(cfg.rustc.is_none());
        assert!(cfg.target.is_none());
        assert_eq!(cfg.base_dir, dir);
    }

    #[test]
    fn parses_every_section_and_resolves_paths_against_the_toml_dir() {
        let dir = tmp("sections");
        write(
            &dir,
            FITSH_TOML,
            "[project]\nmain = \"contract.fitsh\"\n\
             entries = [\"App.fitsh\", \"MultiAddrCtrl.fitsh\"]\n\
             \n[toolchain]\nrustc = \"1.85.0\"\n\
             \n[body]\nfoo = \"src/foo_alt.fi\"\nbar = \"/abs/bar.fi\"\n\
             \n[build]\ntarget = \"out\"\nrequire_as_assert = false\n\
             \n[test]\nstate = \"tests/state.json\"\n\
             files = [\"a.test.fitsh\", \"b.test.fitsh\"]\n",
        );
        let cfg = load(&dir, &crate::test_address_policy()).unwrap();
        assert_eq!(
            cfg.main.as_deref(),
            Some(dir.join("contract.fitsh").as_path())
        );
        assert_eq!(
            cfg.entries,
            vec![
                BuildTarget {
                    file: dir.join("App.fitsh"),
                    unit: None
                },
                BuildTarget {
                    file: dir.join("MultiAddrCtrl.fitsh"),
                    unit: None
                },
            ]
        );
        assert_eq!(
            cfg.test_files,
            vec![dir.join("a.test.fitsh"), dir.join("b.test.fitsh")]
        );
        assert_eq!(cfg.rustc.as_deref(), Some("1.85.0"));
        assert_eq!(cfg.build_require_as_assert, Some(false));
        assert_eq!(cfg.body.get("foo").unwrap(), &dir.join("src/foo_alt.fi"));
        assert_eq!(cfg.body.get("bar").unwrap(), &PathBuf::from("/abs/bar.fi"));
        assert_eq!(
            cfg.test_state.as_deref(),
            Some(dir.join("tests/state.json").as_path())
        );
        assert_eq!(cfg.target.as_deref(), Some(dir.join("out").as_path()));
    }

    /// C4 / C7: `[test] guard_level` parses through the ONE level
    /// grammar (`0`-`3` / `L0`-`L3`); absence stays `None` (the caller's CLI
    /// layer wins, then the compiler default L2).
    #[test]
    fn test_guard_level_key_parses_both_spellings() {
        let dir = tmp("guard_level");
        write(&dir, FITSH_TOML, "[test]\nguard_level = \"0\"\n");
        assert_eq!(
            load(&dir, &crate::test_address_policy())
                .unwrap()
                .test_guard_level,
            Some(crate::vm::lang::syntax::GuardLevel::L0)
        );
        write(&dir, FITSH_TOML, "[test]\nguard_level = \"L3\"\n");
        assert_eq!(
            load(&dir, &crate::test_address_policy())
                .unwrap()
                .test_guard_level,
            Some(crate::vm::lang::syntax::GuardLevel::L3)
        );
        write(&dir, FITSH_TOML, "[test]\nstate = \"s.json\"\n");
        assert_eq!(
            load(&dir, &crate::test_address_policy())
                .unwrap()
                .test_guard_level,
            None
        );
    }

    /// A bad `[test] guard_level` value is a directed error (section + key +
    /// the accepted spellings), never a silent L2 fallthrough.
    #[test]
    fn test_guard_level_bad_value_is_directed() {
        let dir = tmp("guard_level_bad");
        write(&dir, FITSH_TOML, "[test]\nguard_level = \"L9\"\n");
        let err = load(&dir, &crate::test_address_policy()).unwrap_err();
        assert!(err.contains("guard_level expects 0-3 or L0-L3"), "{err}");
        assert!(err.contains("got \"L9\""), "{err}");
    }

    #[test]
    fn unknown_section_and_unknown_key_carry_line_numbers() {
        let dir = tmp("unknown");
        write(
            &dir,
            FITSH_TOML,
            "[project]\nmain = \"c.fitsh\"\n\n[deploys]\nfee = \"1:248\"\n",
        );
        let err = load(&dir, &crate::test_address_policy()).unwrap_err();
        assert!(err.contains("unknown field"), "{err}");
        assert!(err.contains(":4:"), "line number missing: {err}");

        write(&dir, FITSH_TOML, "[build]\ntarget = \"out\"\nmaks = true\n");
        let err = load(&dir, &crate::test_address_policy()).unwrap_err();
        assert!(err.contains("unknown field"), "{err}");
        assert!(err.contains(":3:"), "line number missing: {err}");
    }

    #[test]
    fn semantic_errors_carry_line_numbers() {
        let dir = tmp("semantic");
        write(&dir, FITSH_TOML, "[const]\nOWNER = \"not-an-address\"\n");
        let err = load(&dir, &crate::test_address_policy()).unwrap_err();
        assert!(err.contains("not a bool"), "{err}");

        write(&dir, FITSH_TOML, "[toolchain]\nrustc = \"1.85\"\n");
        let err = load(&dir, &crate::test_address_policy()).unwrap_err();
        assert!(err.contains("major.minor.patch"), "{err}");
        assert!(err.contains(":2:"), "line number missing: {err}");

        write(&dir, FITSH_TOML, "[const]\nN = true\n");
        assert!(load(&dir, &crate::test_address_policy()).is_ok());

        write(&dir, FITSH_TOML, "[test]\nassert_lines = true\n");
        let err = load(&dir, &crate::test_address_policy()).unwrap_err();
        assert!(err.contains("unknown field"), "{err}");
    }

    #[test]
    fn merge_bodies_cli_wins_by_name() {
        let toml = BTreeMap::from([
            ("foo".to_string(), PathBuf::from("/t/foo.fi")),
            ("bar".to_string(), PathBuf::from("/t/bar.fi")),
        ]);
        let cli = BTreeMap::from([("foo".to_string(), PathBuf::from("/c/foo_alt.fi"))]);
        let merged = merge_bodies(cli, &toml);
        assert_eq!(merged.get("foo").unwrap(), &PathBuf::from("/c/foo_alt.fi"));
        assert_eq!(merged.get("bar").unwrap(), &PathBuf::from("/t/bar.fi"));
        assert_eq!(merged.len(), 2);
    }

    #[test]
    fn overlay_unlock_payments_append_deduped() {
        // An overlay repeating a base payment must not silently double the
        // spend: every other list merged here (entries, test_files,
        // header_paths, signers) dedupes, and the lockscript pays each
        // entry, so a repeated entry would pay twice.
        let dir = tmp("overlay-unlock");
        write(
            &dir,
            FITSH_TOML,
            "[unlock]\n\
             hac = [{ to = \"1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9\", amount = 5 }]\n\
             sat = [{ to = \"1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9\", amount = 6 }]\n\
             asset = [{ to = \"1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9\", serial = 1, amount = 2 }]\n\
             diamond = [{ to = \"1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9\", names = [\"WTYUIA\"] }]\n",
        );
        write(
            &dir,
            "fitsh.debug.toml",
            "[unlock]\n\
             hac = [{ to = \"1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9\", amount = 5 }, \
                    { to = \"QLbz7JHiBTtN3dkzAjuaRhnUFLgybGJom\", amount = 7 }]\n\
             sat = [{ to = \"1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9\", amount = 6 }]\n\
             asset = [{ to = \"1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9\", serial = 1, amount = 2 }]\n\
             diamond = [{ to = \"1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9\", names = [\"WTYUIA\"] }]\n",
        );
        let cfg = load_flavored(&dir, TomlFlavor::Debug, &crate::test_address_policy()).unwrap();
        assert_eq!(
            cfg.unlock_hac,
            vec![
                UnlockPay {
                    to: "1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9".into(),
                    amount: "5".into()
                },
                UnlockPay {
                    to: "QLbz7JHiBTtN3dkzAjuaRhnUFLgybGJom".into(),
                    amount: "7".into()
                },
            ]
        );
        assert_eq!(cfg.unlock_sat.len(), 1, "{:?}", cfg.unlock_sat);
        assert_eq!(cfg.unlock_asset.len(), 1, "{:?}", cfg.unlock_asset);
        assert_eq!(cfg.unlock_diamond.len(), 1, "{:?}", cfg.unlock_diamond);
    }

    #[test]
    fn exact_version_check() {
        assert!(is_exact_version("1.85.0"));
        assert!(is_exact_version("0.0.0"));
        assert!(!is_exact_version("1.85"));
        assert!(!is_exact_version("1.85.0.1"));
        assert!(!is_exact_version("1.85.x"));
        assert!(!is_exact_version("1.85.0-beta"));
        assert!(!is_exact_version(""));
    }

    #[test]
    fn empty_toml_is_all_defaults_but_anchored() {
        let dir = tmp("empty");
        write(&dir, FITSH_TOML, "# nothing configured\n");
        let cfg = load(&dir, &crate::test_address_policy()).unwrap();
        assert!(cfg.path.is_some());
        assert!(cfg.main.is_none());
        assert!(cfg.target.is_none());
        assert_eq!(cfg.base_dir, dir);
    }

    #[test]
    fn debug_overlay_overrides_scalars_and_maps_and_appends_lists() {
        let dir = tmp("overlay");
        write(
            &dir,
            FITSH_TOML,
            "[project]\nmain = \"App.fitsh\"\nentries = [\"App.fitsh\"]\n\
             [build]\nrequire_as_assert = false\n\
             [test]\nfiles = [\"a.test.fitsh\"]\n\
             [addr]\nLibMath = \"d6xDeezwCY8JnoVtLDME15NJFKCM3deja\"\n\
             [src]\nLibMath = \"libs/LibMath.fitsh\"\n\
             [const]\nOWNER_A = \"1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9\"\n",
        );
        write(
            &dir,
            "fitsh.debug.toml",
            "[build]\nrequire_as_assert = true\n\
             [test]\nfiles = [\"b.test.fitsh\"]\n\
             [addr]\nSigLib = \"QLbz7JHiBTtN3dkzAjuaRhnUFLgybGJom\"\n\
             [src]\nSigLib = \"SigLib.fitsh\"\n\
             [const]\nOWNER_B = 7\n",
        );
        let release =
            load_flavored(&dir, TomlFlavor::Release, &crate::test_address_policy()).unwrap();
        assert_eq!(release.build_require_as_assert, Some(false));
        assert_eq!(release.test_files, vec![dir.join("a.test.fitsh")]);
        assert_eq!(release.addr.len(), 1);
        assert!(release.addr.contains_key("LibMath"));
        assert!(!release.addr.contains_key("SigLib"));
        assert!(release.overlay_path.is_none());

        let debug = load_flavored(&dir, TomlFlavor::Debug, &crate::test_address_policy()).unwrap();
        assert_eq!(debug.build_require_as_assert, Some(true));
        assert_eq!(
            debug.test_files,
            vec![dir.join("a.test.fitsh"), dir.join("b.test.fitsh")]
        );
        assert!(debug.addr.contains_key("LibMath"));
        assert!(debug.addr.contains_key("SigLib"));
        assert_eq!(
            debug.src.get("LibMath").unwrap(),
            &dir.join("libs/LibMath.fitsh")
        );
        assert_eq!(debug.src.get("SigLib").unwrap(), &dir.join("SigLib.fitsh"));
        assert_eq!(
            debug.consts.get("OWNER_A").map(String::as_str),
            Some("1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9")
        );
        assert_eq!(debug.consts.get("OWNER_B").map(String::as_str), Some("7"));
        assert!(
            debug
                .overlay_path
                .as_ref()
                .is_some_and(|p| p.ends_with("fitsh.debug.toml"))
        );
    }

    #[test]
    fn node_api_https_is_rejected_as_unsupported() {
        // IA-DEPLOY-01: the quote fetch (`deploy::http_get`) speaks plain
        // HTTP only, so an `https://` api used to load fine here and was
        // guaranteed to fail at deploy time. The config layer now rejects
        // the scheme it cannot honor.
        let dir = tmp("api-https");
        write(
            &dir,
            FITSH_TOML,
            "[node]\napi = \"https://node.example:9334\"\n",
        );
        let err = load(&dir, &crate::test_address_policy()).unwrap_err();
        assert!(
            err.contains("api quotes only support http:// URLs"),
            "{err}"
        );
        assert!(err.contains("\"https://node.example:9334\""), "{err}");
        assert!(err.contains(": [node] "), "{err}");
        assert!(err.contains(":2:"), "the api line: {err}");
    }

    #[test]
    fn node_api_http_is_kept_with_trailing_slash_trimmed() {
        let dir = tmp("api-http");
        write(
            &dir,
            FITSH_TOML,
            "[node]\napi = \"http://127.0.0.1:9334/\"\n",
        );
        let cfg = load(&dir, &crate::test_address_policy()).unwrap();
        assert_eq!(cfg.node_api.as_deref(), Some("http://127.0.0.1:9334"));
    }
}
