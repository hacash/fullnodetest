#[test]
fn standard_execution_profile() {
    let policy = crate::test_address_policy();
    let digest = params_digest(&policy);
    let swapped = hvm_address::VmPolicy::bind_versions(
        chain_policy::ChainPolicy::from_bits(35, chain_policy::Signer::ReservedLow32(0)).unwrap(),
        5,
        1,
    )
    .unwrap();
    assert_ne!(params_digest(&swapped), digest);
    let mut mint = mint_params();
    assert_ne!(profile_digest(42, mint, &policy), digest);
    mint.max_tx_size += 1;
    assert_ne!(profile_digest(MAINNET_CHAIN_ID, mint, &policy), digest);
}
