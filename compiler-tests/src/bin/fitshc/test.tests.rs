/// C4 / C7: the run's guard level — CLI `--guard-level` >
/// fitsh.toml `[test] guard_level` > the compiler default L2 (the same
/// priority shape as `require_as_assert`). The level applies to EVERY
/// compile the run does and the lock header pins it.
///
/// Resolution itself now lives in the shared `resolve_run_policy`;
/// this local face survives only for the unit tests below.
#[cfg(test)]
fn resolve_guard_level(
    entry: &Path,
    cli: Option<fitshc::vm::lang::syntax::GuardLevel>,
    flavor: fitshcfg::TomlFlavor,
) -> Result<fitshc::vm::lang::syntax::GuardLevel, String> {
    if let Some(l) = cli {
        return Ok(l);
    }
    let fcfg = fitshcfg::load_for_entry_flavor(entry, flavor, &crate::test_address_policy())?;
    Ok(fcfg
        .test_guard_level
        .unwrap_or(fitshc::vm::lang::syntax::GuardLevel::L2))
}

#[cfg(test)]
mod parse_test_args_tests {
    use super::*;

    fn args(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn sandbox_gas_accepts_values_within_i64() {
        let a = parse_test_args(
            &args(&["--sandbox-gas", "5000"]),
            &crate::test_address_policy(),
        )
        .unwrap();
        assert_eq!(a.guards.gas_budget, 5000);
        let a = parse_test_args(
            &args(&["--sandbox-gas", "9223372036854775807"]),
            &crate::test_address_policy(),
        )
        .unwrap();
        assert_eq!(a.guards.gas_budget, i64::MAX);
    }

    /// Regression: `--sandbox-gas` parsed a u64 and cast it to the i64
    /// budget, so u64::MAX silently wrapped to -1 and the orchestration VM
    /// reported `sandbox budget exhausted (guard: -1)`. Values past i64::MAX
    /// are now rejected at the parse surface.
    #[test]
    fn sandbox_gas_rejects_values_beyond_i64() {
        for bad in ["18446744073709551615", "9223372036854775808"] {
            let err = parse_test_args(
                &args(&["--sandbox-gas", bad]),
                &crate::test_address_policy(),
            )
            .unwrap_err();
            assert!(err.contains("--sandbox-gas"), "{bad}: {err}");
        }
    }

    /// Negative, non-numeric, empty and missing values keep their old
    /// "missing/invalid value" rejection.
    #[test]
    fn sandbox_gas_still_rejects_negative_junk_and_missing() {
        for bad in ["-1", "abc", ""] {
            assert!(
                parse_test_args(
                    &args(&["--sandbox-gas", bad]),
                    &crate::test_address_policy()
                )
                .is_err(),
                "{bad:?} must stay rejected"
            );
        }
        assert!(parse_test_args(&args(&["--sandbox-gas"]), &crate::test_address_policy()).is_err());
    }

    /// C4 / C7: `--guard-level` accepts both spellings (0-3 /
    /// L0-L3), defaults to `None` (the toml layer / L2 decide below it) and
    /// rejects junk with the same directed text `build` uses.
    #[test]
    fn guard_level_flag_parses_both_spellings_and_defaults_to_none() {
        assert_eq!(
            parse_test_args(&args(&[]), &crate::test_address_policy())
                .unwrap()
                .guard_level,
            None
        );
        for (raw, want) in [
            ("0", fitshc::vm::lang::syntax::GuardLevel::L0),
            ("3", fitshc::vm::lang::syntax::GuardLevel::L3),
            ("L1", fitshc::vm::lang::syntax::GuardLevel::L1),
            ("l2", fitshc::vm::lang::syntax::GuardLevel::L2),
        ] {
            let a = parse_test_args(
                &args(&["--guard-level", raw]),
                &crate::test_address_policy(),
            )
            .unwrap();
            assert_eq!(a.guard_level, Some(want), "flag {raw}");
        }
        for bad in ["L9", "4", "nope", ""] {
            let err = parse_test_args(
                &args(&["--guard-level", bad]),
                &crate::test_address_policy(),
            )
            .unwrap_err();
            assert!(
                err.contains("--guard-level expects 0-3 or L0-L3"),
                "{bad:?}: {err}"
            );
        }
        assert!(parse_test_args(&args(&["--guard-level"]), &crate::test_address_policy()).is_err());
    }

    /// The resolution chain: CLI wins over the fitsh.toml `[test]
    /// guard_level` layer, which wins over the compiler default L2.
    #[test]
    fn guard_level_resolution_cli_beats_toml_beats_default() {
        let dir = std::env::temp_dir().join(format!(
            "fitshc-test-guard-level-resolve-{}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let entry = dir.join("g.test.fitsh");
        std::fs::write(&entry, "pragma fitsh 1.0.0\n").unwrap();
        std::fs::write(dir.join("fitsh.toml"), "[test]\nguard_level = \"L1\"\n").unwrap();
        let flavor = fitshcfg::TomlFlavor::Debug;
        // The toml layer alone.
        assert_eq!(
            resolve_guard_level(&entry, None, flavor).unwrap(),
            fitshc::vm::lang::syntax::GuardLevel::L1
        );
        // CLI wins.
        assert_eq!(
            resolve_guard_level(
                &entry,
                Some(fitshc::vm::lang::syntax::GuardLevel::L3),
                flavor
            )
            .unwrap(),
            fitshc::vm::lang::syntax::GuardLevel::L3
        );
        // No toml, no CLI → L2 (a dir OUTSIDE the toml-carrying one — the
        // discovery walks upward).
        let bare = std::env::temp_dir().join(format!(
            "fitshc-test-guard-level-bare-{}",
            std::process::id()
        ));
        std::fs::create_dir_all(&bare).unwrap();
        let bare_entry = bare.join("g.test.fitsh");
        std::fs::write(&bare_entry, "pragma fitsh 1.0.0\n").unwrap();
        assert_eq!(
            resolve_guard_level(&bare_entry, None, flavor).unwrap(),
            fitshc::vm::lang::syntax::GuardLevel::L2
        );
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::remove_dir_all(&bare);
    }
}

/// PLAN §value: `test --addr` / `--const` parse through the same laws as
/// build (`--addr` CONTRACT-only; `--const` through the ONE literal
/// grammar; a repeated `--const` replaces by name).
#[cfg(test)]
#[test]
fn test_addr_and_const_flags_parse_with_contract_check() {
    use fitshc::vm::fitshc::ConstOverride;
    let a = parse_test_args(
        &targs(&[
            "--addr",
            "Lib=d6xDeezwCY8JnoVtLDME15NJFKCM3deja",
            "--const",
            "K=0x01",
            "--const",
            "B=true",
            "--const",
            "B=false",
        ]),
        &crate::test_address_policy(),
    )
    .unwrap();
    assert!(a.cli.addrs.contains_key("Lib"));
    assert_eq!(a.cli.consts.len(), 2, "repeated --const replaces by name");
    assert_eq!(
        a.cli
            .consts
            .iter()
            .find(|(n, _)| n == "B")
            .map(|(_, v)| v.clone()),
        Some(ConstOverride::Bool(false))
    );
    // A non-contract address stays rejected (library/inherit anchors only).
    let err = parse_test_args(
        &targs(&["--addr", "X=1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9"]),
        &crate::test_address_policy(),
    )
    .unwrap_err();
    assert!(err.contains("must be CONTRACT type"), "{err}");
    // Missing `=` and junk values error.
    assert!(parse_test_args(&targs(&["--addr", "Lib"]), &crate::test_address_policy()).is_err());
    assert!(
        parse_test_args(
            &targs(&["--const", "X=nope"]),
            &crate::test_address_policy()
        )
        .is_err()
    );
}

#[cfg(test)]
fn targs(list: &[&str]) -> Vec<String> {
    list.iter().map(|s| s.to_string()).collect()
}
