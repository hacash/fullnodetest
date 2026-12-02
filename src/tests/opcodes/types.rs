use crate::testing::*;

fn nil_probe_contract() -> String {
    r#"
use pragma 0.1.0

contract NilProbeTest {
    function external ircode nil_from_missing_key() -> u64 {
        var v = storage_load("__nil_probe_absent__")
        if v is nil {
            return 1
        }
        return 0
    }
}
"#
    .to_string()
}

pub fn register(registry: &mut TestRegistry) {
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "1.4.1",
            "CU8 convert to u8",
            "Test integer conversion to u8 type",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("TypeCastTest", &type_cast_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "TypeCastTest".to_string(),
                description: "Deploy type cast test contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment transaction".to_string(),
            },
            TestStep::SandboxCall {
                description: "Call test_u8(255)".to_string(),
                contract_key: "TypeCastTest".to_string(),
                function: "test_u8".to_string(),
                params: "255:u64".to_string(),
            },
            TestStep::Verify {
                description: "Verify 255 as u8 = 255".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "255".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "1.4.3",
            "CU16 convert to u16",
            "Test integer conversion to u16 type",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("TypeCastTest", &type_cast_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "TypeCastTest".to_string(),
                description: "Deploy type cast test contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment transaction".to_string(),
            },
            TestStep::SandboxCall {
                description: "Call test_u16(65535)".to_string(),
                contract_key: "TypeCastTest".to_string(),
                function: "test_u16".to_string(),
                params: "65535:u64".to_string(),
            },
            TestStep::Verify {
                description: "Verify 65535 as u16".to_string(),
                assertion: Assertion::TxSuccess,
            },
            TestStep::Verify {
                description: "Verify the u16 conversion preserves the value 65535".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "65535".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "1.4.4",
            "CU32 convert to u32",
            "Test integer conversion to u32 type",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("TypeCastTest", &type_cast_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "TypeCastTest".to_string(),
                description: "Deploy type cast test contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment transaction".to_string(),
            },
            TestStep::SandboxCall {
                description: "Call test_u32(4294967295)".to_string(),
                contract_key: "TypeCastTest".to_string(),
                function: "test_u32".to_string(),
                params: "4294967295:u64".to_string(),
            },
            TestStep::Verify {
                description: "Verify as u32 conversion".to_string(),
                assertion: Assertion::TxSuccess,
            },
            TestStep::Verify {
                description: "Verify the u32 conversion preserves the u32 max value 4294967295"
                    .to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "4294967295".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "1.4.5",
            "CU128 convert to u128",
            "Test integer conversion to u128 type",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("TypeCastTest", &type_cast_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "TypeCastTest".to_string(),
                description: "Deploy type cast test contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment transaction".to_string(),
            },
            TestStep::SandboxCall {
                description: "Call test_u128(18446744073709551615)".to_string(),
                contract_key: "TypeCastTest".to_string(),
                function: "test_u128".to_string(),
                params: "18446744073709551615:u64".to_string(),
            },
            TestStep::Verify {
                description: "Verify as u128 conversion".to_string(),
                assertion: Assertion::TxSuccess,
            },
            TestStep::Verify {
                description: "Verify a 64-bit max value survives the u128 conversion".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "18446744073709551615".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "1.4.9",
            "TNIL check nil",
            "Test is nil type check",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![
            make_contract_source("TypeCastTest", &type_cast_contract()),
            make_contract_source("NilProbeTest", &nil_probe_contract()),
        ],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "TypeCastTest".to_string(),
                description: "Deploy type cast test contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment transaction".to_string(),
            },
            TestStep::SandboxCall {
                description: "Call test_is_nil(aabb) on a non-nil bytes value".to_string(),
                contract_key: "TypeCastTest".to_string(),
                function: "test_is_nil".to_string(),
                params: "aabb:bytes".to_string(),
            },
            TestStep::Verify {
                description: "Verify is nil check".to_string(),
                assertion: Assertion::TxSuccess,
            },
            TestStep::Verify {
                description: "Verify two bytes are not nil: test_is_nil returns 0".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "0".to_string(),
                },
            },
            TestStep::DeployContract {
                contract_name: "NilProbeTest".to_string(),
                description: "Deploy the nil-source probe contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint probe deployment transaction".to_string(),
            },
            TestStep::SandboxCall {
                description: "Call nil_from_missing_key() where the loaded value is nil"
                    .to_string(),
                contract_key: "NilProbeTest".to_string(),
                function: "nil_from_missing_key".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Verify an absent storage value is nil: is nil returns 1".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "1".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "1.4.12",
            "TIS type check",
            "Test is type check operation",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("TypeCastTest", &type_cast_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "TypeCastTest".to_string(),
                description: "Deploy type cast test contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment transaction".to_string(),
            },
            TestStep::SandboxCall {
                description: "Call test_is_u64(42)".to_string(),
                contract_key: "TypeCastTest".to_string(),
                function: "test_is_u64".to_string(),
                params: "42:u64".to_string(),
            },
            TestStep::Verify {
                description: "Verify value is u64 returns 1".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "1".to_string(),
                },
            },
        ],
    }));
}
