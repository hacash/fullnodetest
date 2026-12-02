use crate::testing::*;

pub fn register(registry: &mut TestRegistry) {
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "8.1.1",
            "SHA2 hash function",
            "Test sha2() returns 32-byte SHA-256 hash",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("HashTest", &hash_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "HashTest".to_string(),
                description: "Deploy hash test contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment transaction".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "Call test_sha2 on the abc message and check the digest".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 0,
                lib_bindings: vec![("HashTest".to_string(), "HashTest".to_string())],
                fit_body: r#"var h = HashTest.test_sha2("abc")
assert size(h) == 32
assert h == "\xba\x78\x16\xbf\x8f\x01\xcf\xea\x41\x41\x40\xde\x5d\xae\x22\x23\xb0\x03\x61\xa3\x96\x17\x7a\x9c\xb4\x10\xff\x61\xf2\x00\x15\xad"
return 0
"#
                    .to_string(),
            },
            TestStep::MintBlock {
                description: "Mint the HashTest call".to_string(),
            },
            TestStep::Verify {
                description: "Verify sha2 returns 32 bytes".to_string(),
                assertion: Assertion::TxSuccess,
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "8.1.2",
            "SHA3 hash function",
            "Test sha3() returns 32-byte SHA-3 hash",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("HashTest", &hash_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "HashTest".to_string(),
                description: "Deploy hash test contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment transaction".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "Call test_sha3 on the abc message and check the digest size".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 0,
                lib_bindings: vec![("HashTest".to_string(), "HashTest".to_string())],
                fit_body: r#"var h = HashTest.test_sha3("abc")
assert size(h) == 32
assert h == "\x3a\x98\x5d\xa7\x4f\xe2\x25\xb2\x04\x5c\x17\x2d\x6b\xd3\x90\xbd\x85\x5f\x08\x6e\x3e\x9d\x52\x5b\x46\xbf\xe2\x45\x11\x43\x15\x32"
assert h != HashTest.test_sha2("abc")
return 0
"#
                    .to_string(),
            },
            TestStep::MintBlock {
                description: "Mint the HashTest call".to_string(),
            },
            TestStep::Verify {
                description: "Verify sha3 returns 32 bytes".to_string(),
                assertion: Assertion::TxSuccess,
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "8.1.3",
            "RIPEMD160 hash function",
            "Test ripemd160() returns 20-byte hash",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("HashTest", &hash_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "HashTest".to_string(),
                description: "Deploy hash test contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment transaction".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "Call test_ripemd160 on the abc message and check the digest"
                    .to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 0,
                lib_bindings: vec![("HashTest".to_string(), "HashTest".to_string())],
                fit_body: r#"var h = HashTest.test_ripemd160("abc")
assert size(h) == 20
assert h == "\x8e\xb2\x08\xf7\xe0\x5d\x98\x7a\x9b\x04\x4a\x8e\x98\xc6\xb0\x87\xf1\x5a\x0b\xfc"
return 0
"#
                .to_string(),
            },
            TestStep::MintBlock {
                description: "Mint the HashTest call".to_string(),
            },
            TestStep::Verify {
                description: "Verify ripemd160 returns 20 bytes".to_string(),
                assertion: Assertion::TxSuccess,
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "8.2.1",
            "context_address function",
            "Test get current context address",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("CallTest", &call_test_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "CallTest".to_string(),
                description: "Deploy call test contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment transaction".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "Call test_context_address() and compare with the deployed address"
                    .to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 0,
                lib_bindings: vec![("CallTest".to_string(), "CallTest".to_string())],
                fit_body: r#"var me = CallTest.test_context_address()
assert me == {{CallTest}}
assert is_contract(me)
return 0
"#
                .to_string(),
            },
            TestStep::MintBlock {
                description: "Mint the CallTest call".to_string(),
            },
            TestStep::Verify {
                description: "Verify get context address".to_string(),
                assertion: Assertion::TxSuccess,
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "8.3.1",
            "block_height function",
            "Test get current block height",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("CallTest", &call_test_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "CallTest".to_string(),
                description: "Deploy call test contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment transaction".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "Call test_block_height()".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 0,
                lib_bindings: vec![("CallTest".to_string(), "CallTest".to_string())],
                fit_body: r#"var h = CallTest.test_block_height()
assert h > 0
return 0
"#
                .to_string(),
            },
            TestStep::MintBlock {
                description: "Mint the CallTest call".to_string(),
            },
            TestStep::Verify {
                description: "Verify get block height".to_string(),
                assertion: Assertion::TxSuccess,
            },
        ],
    }));
}
