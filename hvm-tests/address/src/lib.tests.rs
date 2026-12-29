/// ```compile_fail,E0308
/// fn borrowed(p: &dyn hvm_address::VmAddressPolicy) {
///     let _ = hvm_address::VmPolicy::Custom(p);
/// }
/// ```
#[allow(dead_code)]
struct DocExample0;

/// ```compile_fail,E0599
/// use hvm_address::VmPolicyExt;
/// field::AddressPolicy::new(35).unwrap().vm();
/// ```
#[allow(dead_code)]
struct DocExample1;

/// ```compile_fail,E0308
/// let chain = chain_policy::ChainPolicy::from_bits(1,chain_policy::Signer::Version(0)).unwrap();
/// hvm_address::VmPolicy::bind_versions(chain, 0, chain_policy::Signer::Version(0));
/// ```
#[allow(dead_code)]
struct DocExample2;
