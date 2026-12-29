#[cfg(all(test, feature = "compiler"))]
mod test_vm;

#[cfg(test)]
pub(crate) fn test_address_policy() -> chain_policy::ChainPolicy {
    hvm_address::VmPolicy::bind_versions(
        chain_policy::ChainPolicy::from_bits(35, chain_policy::Signer::ReservedLow32(0)).unwrap(),
        1,
        5,
    )
    .unwrap()
}

// Exercise the same examples published as the compiler's crate documentation.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct CompilerExamples;
