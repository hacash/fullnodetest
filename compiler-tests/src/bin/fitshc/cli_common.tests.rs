#[cfg(test)]
mod run_policy_tests {
    use super::*;
    use std::fs;
    use std::path::PathBuf;

    fn scratch(tag: &str) -> PathBuf {
        let d =
            std::env::temp_dir().join(format!("fitshc-run-policy-{}-{tag}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    /// matrix: test defaults Debug overlay + L2; call/gas default
    /// Release/L2/no assert-lines; `--guard-level L1` agrees across commands.
    #[test]
    fn resolve_run_policy_matrix_test_vs_call_defaults_and_guard() {
        let dir = scratch("matrix");
        let entry = dir.join("x.test.fitsh");
        fs::write(&entry, "pragma fitsh 1.0.0\n").unwrap();
        fs::write(dir.join("fitsh.toml"), "[test]\nguard_level = \"L3\"\n").unwrap();
        fs::write(
            dir.join("fitsh.release.toml"),
            "[test]\nguard_level = \"L0\"\n",
        )
        .unwrap();

        // test, no flags: Debug toml → L3; overlay_debug true → assert_lines
        let t = resolve_run_policy(
            &entry,
            None,
            true,
            None,
            None,
            None,
            &crate::test_address_policy(),
        )
        .unwrap();
        assert!(t.overlay_debug);
        assert_eq!(t.guard_level, fitshc::vm::lang::syntax::GuardLevel::L3);
        assert!(t.assert_lines);
        assert!(!t.require_as_assert);

        // test --release: still Debug toml (IA-TESTRT-01) → L3; assert off
        let t_rel = resolve_run_policy(
            &entry,
            Some(false),
            true,
            None,
            None,
            None,
            &crate::test_address_policy(),
        )
        .unwrap();
        assert!(!t_rel.overlay_debug);
        assert_eq!(t_rel.guard_level, fitshc::vm::lang::syntax::GuardLevel::L3);
        assert!(!t_rel.assert_lines);

        // call/gas, no flags: Release toml → L0; Release overlay; no assert
        let c = resolve_run_policy(
            &entry,
            None,
            false,
            None,
            None,
            None,
            &crate::test_address_policy(),
        )
        .unwrap();
        assert!(!c.overlay_debug);
        assert_eq!(c.guard_level, fitshc::vm::lang::syntax::GuardLevel::L0);
        assert!(!c.assert_lines);

        // call --guard-level L1 == test --guard-level L1 (CLI wins)
        let g = fitshc::vm::lang::syntax::GuardLevel::L1;
        let t_g = resolve_run_policy(
            &entry,
            None,
            true,
            Some(g),
            None,
            None,
            &crate::test_address_policy(),
        )
        .unwrap();
        let c_g = resolve_run_policy(
            &entry,
            None,
            false,
            Some(g),
            None,
            None,
            &crate::test_address_policy(),
        )
        .unwrap();
        assert_eq!(t_g.guard_level, g);
        assert_eq!(c_g.guard_level, g);
    }
}

#[cfg(test)]
mod common_args_flag_tests {
    use super::*;

    fn args(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    /// Parse helpers: `CommonArgs` carries no `Debug`, so the faces go
    /// through matches instead of `unwrap`/`unwrap_err`.
    fn ok(list: &[&str], sub: &str) -> CommonArgs {
        match CommonArgs::parse(&args(list), sub, &crate::test_address_policy()) {
            Ok(c) => c,
            Err(e) => panic!("parse {sub} {list:?} must succeed: {e}"),
        }
    }

    fn err_of(list: &[&str], sub: &str) -> String {
        match CommonArgs::parse(&args(list), sub, &crate::test_address_policy()) {
            Ok(_) => panic!("parse {sub} {list:?} must fail"),
            Err(e) => e,
        }
    }

    /// B2 flag surface: `--prefer-artifacts` (build/verify) and its
    /// deprecated `--use-cache` alias map to the same flag; every other
    /// CommonArgs channel rejects both spellings with the directed
    /// not-valid error.
    #[test]
    fn prefer_artifacts_channel_is_build_verify_and_use_cache_alias_maps() {
        for sub in ["build", "verify"] {
            assert!(ok(&["--prefer-artifacts"], sub).prefer_artifacts);
            assert!(
                ok(&["--use-cache"], sub).prefer_artifacts,
                "{sub}: the deprecated alias must set the same flag"
            );
            assert!(!ok(&[], sub).prefer_artifacts, "{sub}: default stays off");
        }
        for sub in ["burn", "image", "run"] {
            for spelling in ["--prefer-artifacts", "--use-cache"] {
                let err = err_of(&[spelling], sub);
                let want = format!("not valid for `{sub}`");
                assert!(err.contains(&want), "{sub} {spelling}: {err}");
            }
        }
    }

    /// B1 flag surface: `--no-cache` is the build/image/run/burn channel
    /// only — verify rejects it (a verification hard-codes no_cache).
    #[test]
    fn no_cache_channel_is_build_image_run_burn() {
        for sub in ["build", "image", "run", "burn"] {
            assert!(
                ok(&["--no-cache"], sub).no_cache,
                "{sub}: flag sets no_cache"
            );
            assert!(!ok(&[], sub).no_cache, "{sub}: default stays off");
        }
        for sub in ["verify", "test", "call"] {
            let err = err_of(&["--no-cache"], sub);
            let want = format!("not valid for `{sub}`");
            assert!(err.contains(&want), "{sub}: {err}");
        }
    }

    /// build/deploy default-release (A2 matrix cell 3): the parse surface
    /// carries no flavor flag unless spelled — `flavor_debug` stays `None`
    /// (build.rs's `unwrap_or(false)` then means release), and the two
    /// spellings are mutually exclusive.
    #[test]
    fn flavor_flags_default_to_none_and_debug_release_exclude() {
        assert_eq!(
            ok(&[], "build").flavor_debug,
            None,
            "no flag = subcommand default"
        );
        assert_eq!(ok(&["--release"], "build").flavor_debug, Some(false));
        assert_eq!(ok(&["--debug"], "build").flavor_debug, Some(true));
        for order in [vec!["--release", "--debug"], vec!["--debug", "--release"]] {
            let err = err_of(&order, "build");
            assert!(err.contains("mutually exclusive"), "{order:?}: {err}");
        }
    }
}
