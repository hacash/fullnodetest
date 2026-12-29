#[cfg(test)]
mod lib_tests {
    #[test]
    fn reuse_distinguishes_kernel_entry_points_and_abi() {
        let d = tempfile::tempdir().unwrap();
        let path = d.path().join("kernels.rs");
        std::fs::write(&path, "fn foo() {}").unwrap();
        let meta = crate::meta::KernelMeta::default();
        let cap = format_space_cap();
        let key = |name, has_input| {
            KernelBuildRequest {
                name,
                source_path: &path,
                meta: &meta,
                has_input,
                cap: &cap,
                strict: false,
                cache_root: None,
                no_cache: true,
                rustc_pin: None,
                versions: Some(("rustc".into(), "cargo".into())),
            }
            .prepare()
            .unwrap()
            .key
        };
        let before = key("foo", false);
        std::fs::write(&path, "fn foo() { return; }").unwrap();
        assert_ne!(before, key("foo", false));
        assert_ne!(key("foo", false), key("bar", false));
        assert_ne!(key("foo", false), key("foo", true));
    }

    use super::*;

    #[test]
    fn build_mode_does_not_depend_on_bindings() {
        let cfg = BuildConfig::default();
        assert_eq!(BuildPlan::contract(&cfg).only(), Some(Flavor::Release));
        assert_eq!(BuildPlan::simulation(&cfg, &[]).only(), None);
        let template = BuildConfig {
            placeholder_missing_consts: true,
            debug_flavor: true,
            ..cfg
        };
        assert_eq!(BuildPlan::contract(&template).only(), Some(Flavor::Debug));
        assert_eq!(
            BuildPlan::contract(&template).purpose,
            Purpose::ContractTemplate
        );
        assert_eq!(
            BuildPlan::simulation(&template, &[]).purpose,
            Purpose::Template
        );
        let source = "pragma fitsh 1.0.0\ncontract A { const LIMIT: u64 function external f() -> u64 { return LIMIT } }";
        let path = Path::new("A.fitsh");
        let plain = BuildConfig::default();
        assert!(
            compile_fitsh_with_calcs(source, path, &plain, &crate::test_address_policy()).is_err()
        );
        let both = compile_template(source, path, &plain, &crate::test_address_policy()).unwrap();
        assert_eq!(both.release.2, "A");
        assert_eq!(both.debug.2, "A");
    }

    #[test]
    fn inline_only_contract_builds_without_any_files() {
        // No requests → identical to plain compile_with_rv64im.
        let src = "pragma fitsh 1.0.0\ncontract D {\n    function external f(x: bytes) -> bytes { return x }\n}\n";
        let cfg = BuildConfig::default();
        let (out, artifacts, _, _, _) = compile_fitsh_with_calcs(
            src,
            Path::new("/tmp/none.fitsh"),
            &cfg,
            &crate::test_address_policy(),
        )
        .unwrap();
        assert!(artifacts.is_empty());
        assert_eq!(out.2, "D");
    }

    #[test]
    #[cfg(feature = "simulation")]
    fn run_abort_decode_pins_exit_code_messages() {
        use vm::calc::CalcAbortKind;
        let m = describe_run_abort(&CalcAbortKind::Trap, 90);
        assert!(m.contains("arithmetic fault") && m.contains("90"), "{m}");
        let m = describe_run_abort(&CalcAbortKind::Trap, 71);
        assert!(m.contains("cast failure") && m.contains("71"), "{m}");
        let m = describe_run_abort(&CalcAbortKind::Trap, 5);
        assert!(m.contains("kernel exited with code 5"), "{m}");
        let m = describe_run_abort(&CalcAbortKind::Trap, 0);
        assert!(m.contains("machine trap"), "{m}");
        let m = describe_run_abort(&CalcAbortKind::OutOfGas, 0);
        assert!(m.contains("out of gas"), "{m}");
        let m = describe_run_abort(&CalcAbortKind::Deadline, 0);
        assert!(m.contains("deadline"), "{m}");
        let m = describe_run_abort(&CalcAbortKind::OutOfResource, 0);
        assert!(m.contains("resource budget"), "{m}");
        let m = describe_run_abort(&CalcAbortKind::EngineMismatch, 0);
        assert!(m.contains("engine mismatch"), "{m}");
    }

    #[test]
    fn missing_kernel_error_lists_paths() {
        let src =
            "pragma fitsh 1.0.0\ncontract D {\n    function rv64im hash(data: bytes) -> bytes\n}\n";
        let cfg = BuildConfig::default();
        let err = match compile_fitsh_with_calcs(
            src,
            Path::new("/tmp/definitely-missing-dir/c.fitsh"),
            &cfg,
            &crate::test_address_policy(),
        ) {
            Ok(_) => panic!("expected resolution failure"),
            Err(e) => e,
        };
        assert!(err.contains("hash.rs"), "{err}");
    }
}
