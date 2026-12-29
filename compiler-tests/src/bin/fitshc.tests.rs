#[cfg(test)]
mod common_args_tests {
    use super::*;

    fn args(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    /// PLAN §value: `build --const NAME=VAL` parses every literal form of
    /// the ONE override grammar, bare `0x` included.
    #[test]
    fn build_const_parses_all_literal_forms() {
        use fitshc::vm::fitshc::ConstOverride;
        let c = CommonArgs::parse(
            &args(&[
                "--const",
                "FLAG=true",
                "--const",
                "N=42",
                "--const",
                "O=1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9",
                "--const",
                "K=0x0a0b",
                "--const",
                "E=0x",
                "c.fitsh",
            ]),
            "build",
            &crate::test_address_policy(),
        )
        .unwrap();
        assert_eq!(c.consts.get("FLAG"), Some(&ConstOverride::Bool(true)));
        assert_eq!(c.consts.get("N"), Some(&ConstOverride::Int(42)));
        assert!(matches!(c.consts.get("O"), Some(ConstOverride::Address(_))));
        assert_eq!(
            c.consts.get("K"),
            Some(&ConstOverride::Bytes(vec![0x0a, 0x0b]))
        );
        assert_eq!(c.consts.get("E"), Some(&ConstOverride::Bytes(Vec::new())));
    }

    /// `--const` is valid for the binding lanes (build/burn/verify and the
    /// test front); other subcommands reject it. An unparsable value is a
    /// directed error.
    #[test]
    fn const_rejected_outside_build_and_bad_values_error() {
        // D6 ruling (2026-12-07): verify accepts --const (it reproduces a
        // burned instance from its `.burn.json` / flags).
        assert!(
            CommonArgs::parse(
                &args(&["--const", "X=1"]),
                "verify",
                &crate::test_address_policy()
            )
            .is_ok()
        );
        let err = match CommonArgs::parse(
            &args(&["--const", "X=1"]),
            "deploy",
            &crate::test_address_policy(),
        ) {
            Err(e) => e,
            Ok(_) => panic!("--const must stay off the deploy lane"),
        };
        assert!(err.contains("--const is not valid for `deploy`"), "{err}");
        let err = match CommonArgs::parse(
            &args(&["--const", "X=nope"]),
            "build",
            &crate::test_address_policy(),
        ) {
            Err(e) => e,
            Ok(_) => panic!("junk const value must be rejected"),
        };
        assert!(err.contains("is not a bool"), "{err}");
        let err = match CommonArgs::parse(
            &args(&["--const", "X"]),
            "build",
            &crate::test_address_policy(),
        ) {
            Err(e) => e,
            Ok(_) => panic!("a bare --const NAME must be rejected"),
        };
        assert!(err.contains("NAME=VAL"), "{err}");
        // Odd hex and address junk stay rejected.
        assert!(
            CommonArgs::parse(
                &args(&["--const", "X=0x1"]),
                "build",
                &crate::test_address_policy()
            )
            .is_err()
        );
    }

    /// fsr/c9d review D5: `--require-burn` (alias `--no-fallback`) is
    /// build/burn only; both spellings arm the same switch.
    #[test]
    fn require_burn_is_build_and_burn_only() {
        for spelling in ["--require-burn", "--no-fallback"] {
            let err = match CommonArgs::parse(
                &args(&[spelling]),
                "verify",
                &crate::test_address_policy(),
            ) {
                Err(e) => e,
                Ok(_) => panic!("{spelling} must stay build/burn-only"),
            };
            assert!(err.contains("--require-burn is not valid"), "{err}");
            assert!(
                CommonArgs::parse(&args(&[spelling]), "build", &crate::test_address_policy())
                    .unwrap()
                    .require_burn,
                "{spelling} arms the switch on build"
            );
            assert!(
                CommonArgs::parse(&args(&[spelling]), "burn", &crate::test_address_policy())
                    .unwrap()
                    .require_burn,
                "{spelling} arms the switch on burn"
            );
        }
    }
}

#[cfg(test)]
pub(crate) fn test_address_policy() -> chain_policy::ChainPolicy {
    hvm_address::VmPolicy::bind_versions(
        chain_policy::ChainPolicy::from_bits(35, chain_policy::Signer::ReservedLow32(0)).unwrap(),
        1,
        5,
    )
    .unwrap()
}
