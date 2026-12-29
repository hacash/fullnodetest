#[cfg(test)]
mod check_tests {
    use super::*;

    fn args(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    fn scratch(tag: &str) -> PathBuf {
        let d =
            std::env::temp_dir().join(format!("fitshc-check-tests-{}-{tag}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    /// U8 parse faces: the `--flavor` closed set, the debug/release mutual
    /// exclusion and the one-unit rule are directed compile-style errors.
    #[test]
    fn check_parse_faces_are_directed() {
        let tgt = scratch("parse").join("tgt");
        let t = tgt.display().to_string();
        let err = cmd_check(
            &args(&["--flavor", "both", "--target", &t]),
            &crate::test_address_policy(),
        )
        .unwrap_err();
        assert!(err.contains("--flavor expects release|debug"), "{err}");
        let err = cmd_check(
            &args(&["--debug", "--release", "--target", &t]),
            &crate::test_address_policy(),
        )
        .unwrap_err();
        assert!(err.contains("mutually exclusive"), "{err}");
        let err = cmd_check(
            &args(&["--unit", "A", "--unit", "B", "--target", &t]),
            &crate::test_address_policy(),
        )
        .unwrap_err();
        assert!(err.contains("check takes one unit"), "{err}");
        let err = cmd_check(
            &args(&["--wat", "--target", &t]),
            &crate::test_address_policy(),
        )
        .unwrap_err();
        assert!(err.contains("unknown flag '--wat'"), "{err}");
    }

    /// U8 default flavor: the preflight reads the RELEASE artifact unless
    /// told otherwise — the missing-file error names
    /// `target/release/<unit>.code` (and `--flavor debug` the debug one).
    #[test]
    fn check_defaults_to_the_release_artifact() {
        let dir = scratch("flavor");
        let tgt = dir.join("tgt");
        let t = tgt.display().to_string();
        let err = cmd_check(
            &args(&["--unit", "Nope", "--target", &t]),
            &crate::test_address_policy(),
        )
        .unwrap_err();
        assert!(
            err.contains(&tgt.join("release").join("Nope.code").display().to_string())
                && err.contains("run `fitshc build` first"),
            "default must read the release artifact: {err}"
        );
        let err = cmd_check(
            &args(&["--unit", "Nope", "--target", &t, "--flavor", "debug"]),
            &crate::test_address_policy(),
        )
        .unwrap_err();
        assert!(
            err.contains(&tgt.join("debug").join("Nope.code").display().to_string()),
            "--flavor debug must read the debug artifact: {err}"
        );
    }
}
