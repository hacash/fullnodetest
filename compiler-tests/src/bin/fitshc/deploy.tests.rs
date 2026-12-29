#[cfg(test)]
mod deploy_tests {
    use super::*;

    fn args(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    fn scratch(tag: &str) -> PathBuf {
        let d =
            std::env::temp_dir().join(format!("fitshc-deploy-tests-{}-{tag}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    /// A2 matrix cell 4: `deploy` defaults to the release flavor — the
    /// artifact lookup reads `target/release/<unit>.code` (the missing-file
    /// error names the release path and the bare build hint), `--debug`
    /// flips it to `target/debug/…` with the `build --debug` hint, and the
    /// two spellings exclude each other.
    #[test]
    fn deploy_defaults_to_release_artifact_lookup() {
        let dir = scratch("flavor");
        let tgt = dir.join("tgt");
        let err = cmd_deploy(
            &args(&["--unit", "Nope", "--target", &tgt.display().to_string()]),
            &crate::test_address_policy(),
        )
        .unwrap_err();
        assert!(
            err.contains(&tgt.join("release").join("Nope.code").display().to_string())
                && err.contains("run `fitshc build` first"),
            "default must read the release artifact: {err}"
        );
        let err = cmd_deploy(
            &args(&[
                "--unit",
                "Nope",
                "--target",
                &tgt.display().to_string(),
                "--debug",
            ]),
            &crate::test_address_policy(),
        )
        .unwrap_err();
        assert!(
            err.contains(&tgt.join("debug").join("Nope.code").display().to_string())
                && err.contains("run `fitshc build --debug` first"),
            "--debug must read the debug artifact: {err}"
        );
        let err = cmd_deploy(
            &args(&[
                "--unit",
                "Nope",
                "--target",
                &tgt.display().to_string(),
                "--release",
                "--debug",
            ]),
            &crate::test_address_policy(),
        )
        .unwrap_err();
        assert!(err.contains("mutually exclusive"), "{err}");
    }
}
