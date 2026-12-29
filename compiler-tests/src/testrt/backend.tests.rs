#[cfg(test)]
pub(super) use super::argv_abi::{codegen_nodes, value_ir_nodes};

#[test]
fn compiler_cache_is_scoped_to_the_full_address_policy() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("Roles.fitsh");
    let cfg = crate::BuildConfig::default();
    let source =
        "pragma fitsh 1.0.0\ncontract Roles { function external f() -> u64 { return 1 } }\n";
    std::fs::write(&path, source).unwrap();
    let compile = |policy| compile_fitsh_tests_cached(source, &path, &cfg, &[], policy).unwrap();
    let a = hvm_address::VmPolicy::bind_versions(
        chain_policy::ChainPolicy::from_bits(896, chain_policy::Signer::ReservedLow32(7)).unwrap(),
        8,
        9,
    )
    .unwrap();
    let b = hvm_address::VmPolicy::bind_versions(
        chain_policy::ChainPolicy::from_bits(896, chain_policy::Signer::ReservedLow32(7)).unwrap(),
        9,
        8,
    )
    .unwrap();
    let cached = compile(&a);
    assert!(!Arc::ptr_eq(&cached, &compile(&b)));
    assert!(Arc::ptr_eq(&cached, &compile(&a)));
}
