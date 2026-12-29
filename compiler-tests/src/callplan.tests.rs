#[cfg(test)]
mod imp2_call_override_tests {
    use super::*;

    fn scratch_dir(tag: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("fitshc-imp2-call-{}-{tag}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn run_prepared(prepared: &CallRun, state_text: &str) -> Vec<String> {
        let mut exec = crate::simexec::SimExec::from_state_json(
            Some(state_text),
            &prepared.state_names,
            &crate::test_address_policy(),
        )
        .expect("simexec");
        testrt_front::execute_prelude(
            &mut exec,
            &prepared.steps,
            &prepared.names,
            &prepared.fee,
            false,
        )
        .expect("execute_prelude");
        let tx = crate::txbuild::build_call_tx(
            &prepared.names,
            &prepared.by,
            &[],
            prepared.gas_max,
            &prepared.fee,
            &prepared.messages,
            &prepared.blobs,
            &[],
            &[],
            &[],
            prepared.codes.clone(),
            prepared.addrlist.clone(),
            exec.alloc_timestamp(),
        )
        .expect("build_call_tx");
        let receipt = crate::runner::ExecChain::execute_tx(&mut exec, tx);
        assert!(receipt.ok, "call tx failed: {:?}", receipt.error);
        receipt
            .logs
            .iter()
            .filter_map(|l| format_driver_log(&l.parts))
            .collect()
    }

    /// `fitshc call` with `--const` feeds a value-less contract const
    /// end-to-end, honors CLI > state.json > fitsh.toml priority, and never
    /// serves stale COMPILE_CACHE entries across distinct `--const` values.
    #[test]
    fn call_const_feeds_valueless_const_and_keys_cache() {
        let dir = scratch_dir("const");
        let entry = dir.join("VConst.fitsh");
        std::fs::write(
            &entry,
            r#"pragma fitsh 1.0.0
contract VConst {
    const X: u64
    function external get_x() -> u64 {
        return X
    }
}
"#,
        )
        .unwrap();

        let state_empty = r#"{
  "height": 100000,
  "author": "1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9",
  "balances": { "caller": { "hac": "100:248" } }
}"#;

        // Without any const value, prepare_call fails at compile time.
        let err = prepare_call(
            &entry,
            state_empty,
            "get_x",
            "",
            &[],
            Some(99),
            false,
            &[],
            &[],
            &testrt_front::RunOverrides::default(),
            &crate::test_address_policy(),
        )
        .err()
        .expect("missing const value must error");
        assert!(err.contains("no initial value"), "{err}");

        // `--const X=42` supplies the value end-to-end.
        let mut cli42 = testrt_front::RunOverrides::default();
        cli42
            .parse_const_arg("X=42", &crate::test_address_policy())
            .unwrap();
        let run42 = prepare_call(
            &entry,
            state_empty,
            "get_x",
            "",
            &[],
            Some(99),
            false,
            &[],
            &[],
            &cli42,
            &crate::test_address_policy(),
        )
        .expect("prepare_call with X=42");
        let logs42 = run_prepared(&run42, state_empty);
        assert!(
            logs42.iter().any(|l| l == "return 42"),
            "expected return 42, got {logs42:?}"
        );

        // Same file path, same thread, `--const X=99` beats state.json (55) and
        // does NOT hit a stale COMPILE_CACHE entry from X=42.
        let state_55 = r#"{
  "height": 100000,
  "author": "1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9",
  "const": { "X": "55" },
  "balances": { "caller": { "hac": "100:248" } }
}"#;
        let mut cli99 = testrt_front::RunOverrides::default();
        cli99
            .parse_const_arg("X=99", &crate::test_address_policy())
            .unwrap();
        let run99 = prepare_call(
            &entry,
            state_55,
            "get_x",
            "",
            &[],
            Some(99),
            false,
            &[],
            &[],
            &cli99,
            &crate::test_address_policy(),
        )
        .expect("prepare_call with X=99");
        let logs99 = run_prepared(&run99, state_55);
        assert!(
            logs99.iter().any(|l| l == "return 99"),
            "CLI --const must beat state.json and miss X=42 cache, got {logs99:?}"
        );
    }

    /// `fitshc gas` / `fitshc call` with `--addr` redirects a `library [LibA]`
    /// reference away from the sibling `LibA.fitsh` to a different deployed
    /// library contract (`LibB`).
    #[test]
    fn gas_addr_redirects_library_name_end_to_end() {
        let dir = scratch_dir("addr");
        let lib_a = dir.join("LibA.fitsh");
        let lib_b = dir.join("LibB.fitsh");
        let entry = dir.join("App.fitsh");
        std::fs::write(
            &lib_a,
            "pragma fitsh 1.0.0\ncontract LibA {\n    function external val() -> u64 { return 11 }\n}\n",
        )
        .unwrap();
        std::fs::write(
            &lib_b,
            "pragma fitsh 1.0.0\ncontract LibB {\n    function external val() -> u64 { return 77 }\n}\n",
        )
        .unwrap();
        std::fs::write(
            &entry,
            "pragma fitsh 1.0.0\ncontract App {\n    library [LibA]\n    function external run() -> u64 { return LibA.val() }\n}\n",
        )
        .unwrap();

        let state = r#"{
  "height": 100000,
  "author": "1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9",
  "balances": { "caller": { "hac": "100:248" } }
}"#;

        // Baseline without `--addr`: implicit deploy of sibling LibA.fitsh -> returns 11.
        let base = prepare_call(
            &entry,
            state,
            "run",
            "",
            &[],
            Some(99),
            false,
            &[],
            &[],
            &testrt_front::RunOverrides::default(),
            &crate::test_address_policy(),
        )
        .expect("baseline prepare_call");
        let base_logs = run_prepared(&base, state);
        assert!(
            base_logs.iter().any(|l| l == "return 11"),
            "baseline must return 11, got {base_logs:?}"
        );

        // Redirect `LibA` via `--addr` to `LibB`'s deterministic address
        // (`--deploy LibB=LibB.fitsh` lands at caller's nonce 1).
        let caller = Names::with_caller(&crate::test_address_policy())
            .unwrap()
            .addr_of(crate::txbuild::CALLER_NAME)
            .unwrap();
        let lib_b_addr = crate::vm::ContractAddress::calculate(
            &caller,
            &field::Uint4::from(1u32),
            &crate::test_address_policy(),
        )
        .unwrap()
        .to_addr();
        let mut cli = testrt_front::RunOverrides::default();
        cli.parse_addr_arg(
            &format!("LibA={}", lib_b_addr.to_readable()),
            &crate::test_address_policy(),
        )
        .unwrap();

        let redirected = prepare_call(
            &entry,
            state,
            "run",
            "",
            &[("LibB".to_string(), lib_b)],
            Some(99),
            false,
            &[],
            &[],
            &cli,
            &crate::test_address_policy(),
        )
        .expect("redirected prepare_call");
        assert_eq!(
            redirected.deploy_order,
            vec!["LibB".to_string(), "App".to_string()],
            "LibA must NOT be implicitly deployed when pinned by --addr"
        );
        let redir_logs = run_prepared(&redirected, state);
        assert!(
            redir_logs.iter().any(|l| l == "return 77"),
            "--addr redirect must route LibA to LibB (77), got {redir_logs:?}"
        );
    }
}
