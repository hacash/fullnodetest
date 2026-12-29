#[cfg(test)]
mod update_tests {
    use super::*;

    fn args(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    fn scratch(tag: &str) -> PathBuf {
        let d =
            std::env::temp_dir().join(format!("fitshc-update-tests-{}-{tag}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    /// U7 parse faces: `--old` is REQUIRED (the edit is a delta against the
    /// on-chain contract), the debug/release spellings exclude each other,
    /// unknown flags and double units are directed errors.
    #[test]
    fn update_parse_faces_are_directed() {
        let tgt = scratch("parse").join("tgt");
        let t = tgt.display().to_string();
        let err = cmd_update(
            &args(&["--unit", "App", "--target", &t]),
            &crate::test_address_policy(),
        )
        .unwrap_err();
        assert!(
            err.contains("--old") && err.contains("delta"),
            "the missing --old error must carry the protocol reason: {err}"
        );
        let err = cmd_update(
            &args(&["--old", "x.code", "--debug", "--release", "--target", &t]),
            &crate::test_address_policy(),
        )
        .unwrap_err();
        assert!(err.contains("mutually exclusive"), "{err}");
        let err = cmd_update(
            &args(&["--old", "x.code", "--wat", "--target", &t]),
            &crate::test_address_policy(),
        )
        .unwrap_err();
        assert!(err.contains("unknown flag '--wat'"), "{err}");
        let err = cmd_update(
            &args(&[
                "--unit", "A", "--unit", "B", "--old", "x.code", "--target", &t,
            ]),
            &crate::test_address_policy(),
        )
        .unwrap_err();
        assert!(err.contains("update takes one unit"), "{err}");
    }

    /// U7 default flavor: the new `.code` lookup reads the RELEASE
    /// artifact, and a missing `--old` file names its path directly.
    #[test]
    fn update_defaults_to_the_release_artifact() {
        let dir = scratch("flavor");
        let tgt = dir.join("tgt");
        let t = tgt.display().to_string();
        let old = dir.join("old.code");
        fs::write(&old, b"").unwrap();
        let err = cmd_update(
            &args(&[
                "--unit",
                "Nope",
                "--old",
                &old.display().to_string(),
                "--target",
                &t,
            ]),
            &crate::test_address_policy(),
        )
        .unwrap_err();
        assert!(
            err.contains(&tgt.join("release").join("Nope.code").display().to_string())
                && err.contains("run `fitshc build` first"),
            "default must read the release artifact: {err}"
        );
        // The `--old` read happens after the new-artifact read: a present
        // (dummy) release artifact lets the missing --old name its path.
        let rel = tgt.join("release");
        fs::create_dir_all(&rel).unwrap();
        fs::write(rel.join("Nope.code"), b"").unwrap();
        let err = cmd_update(
            &args(&[
                "--unit",
                "Nope",
                "--old",
                &dir.join("ghost.code").display().to_string(),
                "--target",
                &t,
            ]),
            &crate::test_address_policy(),
        )
        .unwrap_err();
        assert!(err.contains("reading --old"), "{err}");
    }
}
