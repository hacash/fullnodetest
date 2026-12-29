#[cfg(test)]
mod tests {
    use super::*;

    /// The family windows are the EXACT table (the survey finding: the E-T5
    /// verify accepted any sub <= 15 per family).
    #[test]
    fn fin_windows_are_the_exact_table() {
        for id in 0u8..=10 {
            assert!(
                verify_fin_runtime_supported(Bytecode::FIN2, id).is_ok(),
                "FIN2/{id}"
            );
            assert!(verify_fin_runtime_supported(Bytecode::FIN2, id + 11).is_err());
        }
        for id in 0u8..=22 {
            assert!(
                verify_fin_runtime_supported(Bytecode::FIN3, id).is_ok(),
                "FIN3/{id}"
            );
        }
        assert!(verify_fin_runtime_supported(Bytecode::FIN3, 23).is_err());
        for id in 0u8..=24 {
            assert!(
                verify_fin_runtime_supported(Bytecode::FIN4, id).is_ok(),
                "FIN4/{id}"
            );
        }
        assert!(verify_fin_runtime_supported(Bytecode::FIN4, 25).is_err());
        assert!(verify_fin_runtime_supported(Bytecode::FINP3, 0).is_ok());
        assert!(verify_fin_runtime_supported(Bytecode::FINP3, 1).is_err());
        for id in 0u8..=3 {
            assert!(
                verify_fin_runtime_supported(Bytecode::FINP4, id).is_ok(),
                "FINP4/{id}"
            );
        }
        assert!(verify_fin_runtime_supported(Bytecode::FINP4, 4).is_err());
        assert!(verify_fin_runtime_supported(Bytecode::FINPOW3, 0).is_ok());
        assert!(verify_fin_runtime_supported(Bytecode::FINPOW3, 1).is_err());
        // argc faces.
        assert_eq!(
            fin_spec_lookup(Bytecode::FIN2, 0).unwrap().argc().unwrap(),
            2
        );
        assert_eq!(
            fin_spec_lookup(Bytecode::FIN3, 22).unwrap().argc().unwrap(),
            3
        );
        assert_eq!(
            fin_spec_lookup(Bytecode::FIN4, 24).unwrap().argc().unwrap(),
            4
        );
        assert_eq!(
            fin_spec_lookup(Bytecode::FINPOW3, 0).unwrap().round,
            Some(HalfUp)
        );
        // DIVEXACT's sibling: FIN2/0 is the Exact rounding policy.
        assert_eq!(
            fin_spec_lookup(Bytecode::FIN2, 0).unwrap().round_or_exact(),
            Exact
        );
    }
}
