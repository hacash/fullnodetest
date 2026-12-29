#[cfg(test)]
pub mod testutil;

#[cfg(test)]
fn test_policy() -> chain_policy::ChainPolicy {
    chain_policy::ChainPolicy::from_bits(
        (1 << 0) | (1 << 1) | (1 << 5),
        chain_policy::Signer::ReservedLow32(0),
    )
    .unwrap()
}
