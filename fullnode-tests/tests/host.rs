mod host {
    mod cli;
    mod services;
}
mod identity_tests {
    #[test]
    fn pinned_mainnet_identity() {
        assert_eq!(fullnode::MAINNET_CHAIN_ID, 0);
        assert_eq!(
            fullnode::mainnet_genesis_hex(),
            "000000077790ba2fcdeaef4a4299d9b667135bac577ce204dee8388f1b97f7e6"
        );
    }
}
