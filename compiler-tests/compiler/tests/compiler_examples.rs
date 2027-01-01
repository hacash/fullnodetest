//! Public API examples exercised independently of the documentation files.
use fitsh_compiler::{FitIR, VmIR, ir};

#[cfg(feature = "syntax")]
fn policy() -> chain_policy::ChainPolicy {
    let chain =
        chain_policy::ChainPolicy::from_bits(896, chain_policy::Signer::Version(7)).unwrap();
    hvm_address::VmPolicy::bind_versions(chain, 8, 9).unwrap()
}

#[cfg(feature = "compiler")]
#[test]
fn compile_and_encode_contract() {
    use field::Encode;
    let source =
        "pragma fitsh 1.0.0\ncontract Example { function external answer() -> u64 { return 42 } }";
    let (contract, _, name) = fitsh_compiler::fitshc::compile(source, &policy()).unwrap();
    assert_eq!(name, "Example");
    assert!(!contract.into_sto().encode().is_empty());
}

#[cfg(feature = "syntax")]
#[test]
fn encoded_body_matches_direct_emission() {
    let (body, origins) =
        fitsh_compiler::lang::lang_to_irnode_with_sourcemap("return 42", &policy()).unwrap();
    let (bytes, _) = ir::emit_with_map(&body, &origins).unwrap();
    let encoded = ir::encode_body(&body).unwrap();
    assert_eq!(
        bytes,
        fitsh_compiler::convert_ir_to_runtime_bytecode(&encoded).unwrap()
    );
}

#[test]
fn lifting_then_lowering_preserves_encoding() {
    let vm: VmIR = ir::lower(&ir::push_num(42)).unwrap();
    let fit: FitIR = vm.lift();
    assert_eq!(
        ir::lower(&fit).unwrap().serialize().unwrap(),
        vm.serialize().unwrap()
    );
}
