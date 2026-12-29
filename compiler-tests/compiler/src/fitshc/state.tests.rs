#[cfg(test)]
mod contract_last_wins_tests {
    /// Decision C-9: a source with several `contract` blocks keeps the
    /// **last** block in the legacy single-contract output
    /// (`contract` / `contract_name`). Each block reassigns those fields
    /// while it is parsed and nothing restores earlier ones. Pinned so the
    /// last-wins semantics cannot drift silently.
    #[test]
    fn contract_multi_block_legacy_output_is_last_wins() {
        let src = "pragma fitsh 1.0.0\n\
                   contract Alpha {\n\
                       function external alpha_fn() -> u8 {\n\
                           return 1\n\
                       }\n\
                   }\n\
                   contract Beta {\n\
                       function external beta_fn() -> u8 {\n\
                           return 2\n\
                       }\n\
                   }\n";
        let (contract, _, contract_name) =
            crate::fitshc::compile(src, &crate::test_address_policy()).expect("compile");
        assert_eq!(contract_name, "Beta", "legacy name must be the last block");
        let sto = contract.into_sto();
        let beta = crate::rt::calc_func_sign("beta_fn");
        let alpha = crate::rt::calc_func_sign("alpha_fn");
        assert!(
            sto.userfuncs.iter().any(|f| f.sign.0 == beta),
            "legacy output must carry the last block's function"
        );
        assert!(
            !sto.userfuncs.iter().any(|f| f.sign.0 == alpha),
            "legacy output must not carry an earlier block's function"
        );
    }
}
