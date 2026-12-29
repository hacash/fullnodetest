//! Reference bytes produced with fitshc 1.0.0 build --release --guard-level L2.
//! The metadata in the source makes the CLI use the library's default kernel
//! input and output bounds. These tests use only the public compiler API.
use field::Encode;
use fitsh_compiler::action::calc_scriptmh_from_lockbox;
use fitsh_compiler::fitshc::{
    compile, compile_with_rv64im_flavor_at, lockscript::encode_lockscript_bytes,
};

#[test]
fn mixed_contract_matches_reference_wire() {
    let src = r#"pragma fitsh 1.0.0
contract Compat {
    function external current() -> u64 { return block_height() }
    function ircode incr(n: u64) -> u64 { return n + 1 }
    function bytecode raw() { P0 RET }
    function rv64im copy(data: bytes) -> bytes {
        // fitshc: input_max = 5120
        // fitshc: output_max = 1280
        return data
    }
}
"#;
    let (contract, _, name) = compile(src, &test_address_policy()).unwrap();
    assert_eq!(name, "Compat");
    let expected = concat!(
        "000000000000000000000000000004f9b91bf90000008050000004420701eec0",
        "db808b0000000051500100097f017c0044eeb0802506c0110600000000000000",
        "0224eeae94a70c00000000818002007848434631010202000000004014000500",
        "00001000000010000000004400000044050000000000500000000000000096e2",
        "060000003289b6892a8aae8a9564130401ff63e45903814263fc5201b30f5a00",
        "83cf0f00330f59002300ff018502edb7568582801305a00521a01305700409a0",
        "814581487300000000000000000000000000",
    );
    assert_eq!(hex::encode(contract.into_sto().encode()), expected);
}

#[test]
fn odd_lockscript_keeps_source_order_and_proofs() {
    let src = r#"pragma fitsh 1.0.0
lockscript Script {
    function first() { require 1, block_height() >= 10 }
    function second() { require 2, block_height() >= 20 }
    function third() { require 3, block_height() >= 30 }
}
"#;
    let out =
        compile_with_rv64im_flavor_at(None, src, &[], &[], &[], false, &[], &test_address_policy())
            .unwrap();
    let [script] = out.tests_release.lockscripts.as_slice() else {
        panic!("expected one script")
    };
    let expected = concat!(
        "0000000942250701200aa7eaef00000009422607012014a7eaef000000094227",
        "0701201ea7eaef",
    );
    assert_eq!(hex::encode(encode_lockscript_bytes(script)), expected);
    assert_eq!(
        script.address.to_readable(),
        "3PLjVBr4va6P9MK9yA6aMhNbMoNovHcgoy"
    );
    for leaf in &script.leaves {
        let calc = calc_scriptmh_from_lockbox(
            &script.tree.leaves()[leaf.index].spec.adrlibs,
            leaf.codeconf,
            &leaf.lockbox,
            &leaf.proof,
            &test_address_policy(),
        )
        .unwrap();
        assert_eq!(calc.address, script.address);
        assert_eq!(calc.sha3_path[0], leaf.leaf_hash);
    }
}

#[test]
fn library_roles_follow_each_compilation_not_the_version_set() {
    use field::Address;
    let a = hvm_address::VmPolicy::bind_versions(
        chain_policy::ChainPolicy::from_bits(0x380, chain_policy::Signer::ReservedLow32(7))
            .unwrap(),
        8,
        9,
    )
    .unwrap();
    let b = hvm_address::VmPolicy::bind_versions(
        chain_policy::ChainPolicy::from_bits(0x380, chain_policy::Signer::ReservedLow32(7))
            .unwrap(),
        9,
        8,
    )
    .unwrap();
    let library = Address::from([8; 21]).to_readable();
    let source = format!(
        "pragma fitsh 1.0.0\ncontract C {{\n library [Sig: {library}]\n function external f() -> u64 {{ return 1 }}\n}}\n"
    );
    assert!(compile(&source, &a).is_ok());
    assert!(compile(&source, &b).is_err());
    assert!(compile(&source, &a).is_ok());
}

fn test_address_policy() -> chain_policy::ChainPolicy {
    hvm_address::VmPolicy::bind_versions(
        chain_policy::ChainPolicy::from_bits(35, chain_policy::Signer::ReservedLow32(0)).unwrap(),
        1,
        5,
    )
    .unwrap()
}

#[test]
fn compiler_uses_payload_rules_even_when_all_addresses_share_a_version() {
    use chain_policy::{ChainPolicy, Signer};
    use field::Address;
    use hvm_address::{VmAddressPolicy, VmPolicy};

    struct ByTag;
    impl VmAddressPolicy for ByTag {
        fn identity(&self) -> [u8; 32] {
            [81; 32]
        }
        fn is_contract(&self, a: &Address) -> bool {
            a.as_array()[1] & 1 == 0
        }
        fn is_scriptmh(&self, a: &Address) -> bool {
            a.as_array()[1] & 1 != 0
        }
        fn derive_contract(&self, body: [u8; 20]) -> Address {
            let mut raw = [8; 21];
            raw[1..].copy_from_slice(&body);
            raw[1] &= !1;
            Address::from(raw)
        }
        fn derive_script(&self, body: [u8; 20]) -> Address {
            let mut raw = *self.derive_contract(body).as_array();
            raw[1] |= 1;
            Address::from(raw)
        }
    }
    let vm = VmPolicy::Custom(std::sync::Arc::new(ByTag));
    let leaf = ChainPolicy::from_bits(1 << 8, Signer::Version(8)).unwrap();
    let configured = vm.clone().bind(leaf.clone()).unwrap();
    let source = |library: Address| {
        format!(
            "pragma fitsh 1.0.0\ncontract C {{\n library [Sig: {}]\n function external f() -> u64 {{ return 1 }}\n}}\n",
            library.to_readable()
        )
    };
    let contract = source(ByTag.derive_contract([3; 20]));
    let script = source(ByTag.derive_script([3; 20]));
    assert!(compile(&contract, &configured).is_ok());
    assert!(compile(&script, &configured).is_err());
    assert!(compile(&contract, &leaf).is_err());
}
