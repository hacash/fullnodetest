#[cfg(test)]
mod init_tests {
    use super::*;

    fn scratch(tag: &str) -> PathBuf {
        let d =
            std::env::temp_dir().join(format!("fitshc-init-tests-{}-{tag}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    fn args(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    /// `init` scaffolds a buildable/testable contract project and
    /// blesses the smoke test's DEBUG lock (the default `fitshc test`
    /// flavor — no `.release.lock` is written). A re-run over a non-empty
    /// directory is a directed error without `--force` and green with it.
    #[test]
    fn init_contract_scaffold_blesses_the_debug_lock() {
        let root = scratch("contract");
        cmd_init(
            &args(&["--kind", "contract", &root.display().to_string()]),
            &crate::test_address_policy(),
        )
        .unwrap_or_else(|e| panic!("contract init must succeed: {e}"));
        for name in [
            "fitsh.toml",
            "App.fitsh",
            "App.test.fitsh",
            "state.json",
            "README.md",
        ] {
            assert!(root.join(name).is_file(), "{name} must exist");
        }
        // The smoke bless aligns with the default `fitshc test` (debug).
        assert!(
            root.join("App.test.fitsh.lock").is_file(),
            "the smoke bless writes the debug lock"
        );
        assert!(
            !root.join("App.test.fitsh.release.lock").exists(),
            "no release lock is written"
        );
        // Non-empty directory: directed error naming --force; then green.
        let err = match cmd_init(
            &args(&[&root.display().to_string()]),
            &crate::test_address_policy(),
        ) {
            Err(e) => e,
            Ok(_) => panic!("a second init over a non-empty dir must fail"),
        };
        assert!(err.contains("--force"), "{err}");
        cmd_init(
            &args(&["--force", &root.display().to_string()]),
            &crate::test_address_policy(),
        )
        .unwrap_or_else(|e| panic!("--force re-init must succeed: {e}"));
    }

    /// U1/U5: the lockscript scaffold serves `unlock --simulate` flows —
    /// the smoke test carries a `test.unlock` and blesses its debug lock.
    #[test]
    fn init_lockscript_scaffold_blesses_its_debug_lock() {
        let root = scratch("lockscript");
        cmd_init(
            &args(&["--kind", "lockscript", &root.display().to_string()]),
            &crate::test_address_policy(),
        )
        .unwrap_or_else(|e| panic!("lockscript init must succeed: {e}"));
        for name in [
            "fitsh.toml",
            "Mini.fitsh",
            "Mini.test.fitsh",
            "state.json",
            "README.md",
        ] {
            assert!(root.join(name).is_file(), "{name} must exist");
        }
        assert!(root.join("Mini.test.fitsh.lock").is_file());
        assert!(
            !root.join("Mini.test.fitsh.release.lock").exists(),
            "no release lock is written"
        );
        // The scaffold's smoke test exercises test.unlock + test.submit().
        let smoke = fs::read_to_string(root.join("Mini.test.fitsh")).unwrap();
        assert!(
            smoke.contains("test.unlock"),
            "the smoke test drives an unlock"
        );
        assert!(
            smoke.contains("test.submit()"),
            "the smoke test submits the envelope"
        );
    }

    /// Parse faces: unknown `--kind`, unknown flags and double positionals
    /// are all directed errors.
    #[test]
    fn init_parse_faces_are_directed() {
        let root = scratch("parse");
        let err = cmd_init(
            &args(&["--kind", "both", &root.display().to_string()]),
            &crate::test_address_policy(),
        )
        .unwrap_err();
        assert!(err.contains("--kind expects contract|lockscript"), "{err}");
        let err = cmd_init(
            &args(&["--wat", &root.display().to_string()]),
            &crate::test_address_policy(),
        )
        .unwrap_err();
        assert!(err.contains("unknown flag '--wat'"), "{err}");
        let err = cmd_init(
            &args(&[&root.display().to_string(), "extra"]),
            &crate::test_address_policy(),
        )
        .unwrap_err();
        assert!(err.contains("unexpected argument 'extra'"), "{err}");
    }
}
