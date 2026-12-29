/// Inline fixture material for unit tests (see module docs); compiled only in test builds.
#[cfg(all(feature = "simulation", test))]
pub mod testdata;

#[cfg(all(feature = "simulation", test))]
mod include_props_tests;

#[cfg(all(feature = "simulation", test))]
mod burn_wire_tests;

#[cfg(test)]
pub(crate) fn test_address_policy() -> chain_policy::ChainPolicy {
    hvm_address::VmPolicy::bind_versions(
        chain_policy::ChainPolicy::from_bits(35, chain_policy::Signer::ReservedLow32(0)).unwrap(),
        1,
        5,
    )
    .unwrap()
}
