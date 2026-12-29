#[cfg(test)]
mod parse_call_args_tests {
    use super::*;
    use fitshc::vm::fitshc::ConstOverride;

    fn args(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn call_and_gas_parse_addr_const_and_help_flags() {
        for gas_mode in [false, true] {
            let parsed = parse_call_args(
                &args(&[
                    "App.fitsh",
                    "run",
                    "--addr",
                    "Lib=d6xDeezwCY8JnoVtLDME15NJFKCM3deja",
                    "--const",
                    "K=0x01",
                    "--const",
                    "B=true",
                    "--const",
                    "B=false",
                ]),
                gas_mode,
                &crate::test_address_policy(),
            )
            .unwrap();
            assert!(!parsed.help);
            assert!(parsed.cli.addrs.contains_key("Lib"));
            assert_eq!(parsed.cli.consts.len(), 2);
            assert_eq!(
                parsed
                    .cli
                    .consts
                    .iter()
                    .find(|(n, _)| n == "B")
                    .map(|(_, v)| v.clone()),
                Some(ConstOverride::Bool(false))
            );

            // --help succeeds without file/func positionals.
            let help = parse_call_args(&args(&["--help"]), gas_mode, &crate::test_address_policy())
                .unwrap();
            assert!(help.help);

            // Non-contract --addr is rejected identically to `fitshc test`.
            let err = parse_call_args(
                &args(&[
                    "App.fitsh",
                    "run",
                    "--addr",
                    "X=1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9",
                ]),
                gas_mode,
                &crate::test_address_policy(),
            )
            .err()
            .unwrap();
            assert!(err.contains("must be CONTRACT type"), "{err}");

            // Missing `=` and invalid const value error.
            assert!(
                parse_call_args(
                    &args(&["App.fitsh", "run", "--addr", "Lib"]),
                    gas_mode,
                    &crate::test_address_policy()
                )
                .is_err()
            );
            assert!(
                parse_call_args(
                    &args(&["App.fitsh", "run", "--const", "X=nope"]),
                    gas_mode,
                    &crate::test_address_policy()
                )
                .is_err()
            );
        }
    }
}

#[cfg(test)]
mod resolve_call_code_tests {
    use super::*;

    fn scratch(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!(
            "fitshc-call-code-tests-{}-{tag}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn base_args() -> CallArgs {
        parse_call_args(
            &["App.fitsh".to_string(), "run".to_string()],
            false,
            &crate::test_address_policy(),
        )
        .unwrap()
    }

    fn set_mtime(path: &Path, secs: u64) {
        let f = std::fs::OpenOptions::new().append(true).open(path).unwrap();
        f.set_times(
            std::fs::FileTimes::new()
                .set_modified(std::time::UNIX_EPOCH + std::time::Duration::from_secs(secs)),
        )
        .unwrap();
    }

    /// U2 `--code` faces: a full `.code` path passes through, a stem
    /// resolves to `<stem>.code` when that exists, a `.lockscript` target
    /// is a directed error, a missing file is a directed error.
    #[test]
    fn code_flag_faces_pass_stem_lockscript_and_missing() {
        let dir = scratch("code-faces");
        let entry = dir.join("App.fitsh");
        std::fs::write(&entry, b"").unwrap();
        let art = dir.join("App.code");
        std::fs::write(&art, b"ARTEXE").unwrap();

        // Full path.
        let mut a = base_args();
        a.code = Some(art.clone());
        assert_eq!(
            resolve_call_code(&a, &entry, &crate::test_address_policy()).unwrap(),
            Some(art.clone()),
            "a full .code path passes through"
        );

        // Stem form resolves to the sibling .code.
        let mut a = base_args();
        a.code = Some(dir.join("App"));
        assert_eq!(
            resolve_call_code(&a, &entry, &crate::test_address_policy()).unwrap(),
            Some(art.clone())
        );

        // .lockscript is a directed error (unlock --simulate owns those).
        let lock = dir.join("Mini.lockscript");
        std::fs::write(&lock, b"").unwrap();
        let mut a = base_args();
        a.code = Some(lock.clone());
        let err = match resolve_call_code(&a, &entry, &crate::test_address_policy()) {
            Ok(_) => panic!("a .lockscript --code must be a directed error"),
            Err(e) => e,
        };
        assert!(err.contains("unlock --simulate"), "{err}");

        // Missing file is a directed error.
        let mut a = base_args();
        a.code = Some(dir.join("Ghost.code"));
        let err = match resolve_call_code(&a, &entry, &crate::test_address_policy()) {
            Ok(_) => panic!("a missing --code must be a directed error"),
            Err(e) => e,
        };
        assert!(err.contains("file not found"), "{err}");
    }

    /// `--prefer-artifact` mtime rule (A2 matrix cell 8): the sibling
    /// `target/release/<stem>.code` wins only when it is at least as new
    /// as the entry source; an older artifact (and the flag omitted — the
    /// default) recompiles.
    #[test]
    fn prefer_artifact_mtime_rule() {
        let dir = scratch("mtime");
        let entry = dir.join("App.fitsh");
        std::fs::write(&entry, b"").unwrap();
        let art = dir.join("target").join("release").join("App.code");
        std::fs::create_dir_all(art.parent().unwrap()).unwrap();
        std::fs::write(&art, b"ARTEXE").unwrap();

        // (a) artifact newer than the source → the artifact wins.
        set_mtime(&entry, 1_000);
        set_mtime(&art, 2_000);
        let mut a = base_args();
        a.prefer_artifact = true;
        assert_eq!(
            resolve_call_code(&a, &entry, &crate::test_address_policy()).unwrap(),
            Some(art.clone()),
            "a newer artifact must be preferred"
        );

        // (b) artifact older than the source → recompile (None).
        set_mtime(&entry, 3_000);
        assert_eq!(
            resolve_call_code(&a, &entry, &crate::test_address_policy()).unwrap(),
            None,
            "an older artifact must not be preferred"
        );

        // (c) equal mtimes count as fresh enough (the `>=` law).
        set_mtime(&entry, 4_000);
        set_mtime(&art, 4_000);
        assert_eq!(
            resolve_call_code(&a, &entry, &crate::test_address_policy()).unwrap(),
            Some(art.clone()),
            "an equally fresh artifact must be preferred"
        );

        // (d) the flag omitted (default) recompiles even with a fresh
        // artifact.
        let a = base_args();
        assert_eq!(
            resolve_call_code(&a, &entry, &crate::test_address_policy()).unwrap(),
            None,
            "the default must recompile (no --prefer-artifact)"
        );
    }
}
