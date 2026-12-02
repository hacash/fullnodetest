use crate::testing::*;

fn value_edge_contract() -> String {
    r#"
pragma fitsh 1.0.0

contract ValueEdgeTest {
    // --- Nil to list conversion ---
    function external ircode test_nil_is_list() -> u64 {
        if (nil is list) { return 0 }
        return 1
    }

    // --- Nil to map conversion ---
    function external ircode test_nil_is_map() -> u64 {
        if (nil is map) { return 0 }
        return 1
    }

    // --- Nil check with TNIL ---
    function external ircode test_tnil_returns_true() -> u64 {
        var v = nil
        if v is nil { return 1 }
        return 0
    }

    // --- Large list single function ---
    function external ircode test_large_list_20() -> u64 {
        var li = [1,2,3,4,5,6,7,8,9,10,11,12,13,14,15,16,17,18,19,20]
        return length(li) as u64
    }

    // --- Large map single function ---
    function external ircode test_large_map_10() -> u64 {
        var mp = map { "a":1, "b":2, "c":3, "d":4, "e":5, "f":6, "g":7, "h":8, "i":9, "j":10 }
        return length(keys(mp)) as u64
    }

    // --- Zero-size bytes ---
    function external ircode test_empty_bytes() -> u64 {
        var b = "" as bytes
        if size(b) as u64 != 0 { return 1 }
        return 0
    }

    // --- u64 MAX boundary ---
    function external ircode test_u64_max() -> u64 {
        var v = 18446744073709551615 as u64
        return v
    }

    // --- Concatenation of empty and non-empty ---
    function external ircode test_concat_empty() -> u64 {
        var a = "" as bytes
        var b = 0x01 as bytes
        var c = a ++ b
        if size(c) as u64 != 1 { return 1 }
        if c != b { return 2 }
        return 0
    }

    // --- Multiple concat chain ---
    function external ircode test_concat_chain() -> u64 {
        var a = 0x01 as bytes
        var b = 0x02 as bytes
        var c = 0x03 as bytes
        var r = a ++ b ++ c
        if size(r) as u64 != 3 { return 1 }
        return 0
    }

    // --- Bool NOT on true/false ---
    function external ircode test_bool_not() -> u64 {
        var t = true
        var f = false
        if not t { return 1 }
        if (not (not t)) == false { return 2 }
        if (not f) == false { return 3 }
        return 0
    }
}
"#
    .to_string()
}

pub fn register(registry: &mut TestRegistry) {
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "VALUE.1",
            "Nil type checks",
            "Test nil is list/map returns false, nil is nil returns true",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P2,
        ),
        contracts: vec![make_contract_source(
            "ValueEdgeTest",
            &value_edge_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "ValueEdgeTest".to_string(),
                description: "Deploy".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint".to_string(),
            },
            TestStep::SandboxCall {
                description: "nil is list -> false".to_string(),
                contract_key: "ValueEdgeTest".to_string(),
                function: "test_nil_is_list".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "nil is not list (1)".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "1".to_string(),
                },
            },
            TestStep::SandboxCall {
                description: "nil is map -> false".to_string(),
                contract_key: "ValueEdgeTest".to_string(),
                function: "test_nil_is_map".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "nil is not map (1)".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "1".to_string(),
                },
            },
            TestStep::SandboxCall {
                description: "nil is nil -> true".to_string(),
                contract_key: "ValueEdgeTest".to_string(),
                function: "test_tnil_returns_true".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "nil is nil (1)".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "1".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "VALUE.2",
            "Large collection sizes",
            "Return length of 20-element list and 10-key map",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P2,
        ),
        contracts: vec![make_contract_source(
            "ValueEdgeTest",
            &value_edge_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "ValueEdgeTest".to_string(),
                description: "Deploy".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint".to_string(),
            },
            TestStep::SandboxCall {
                description: "list20 length=20".to_string(),
                contract_key: "ValueEdgeTest".to_string(),
                function: "test_large_list_20".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "20 elements".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "20".to_string(),
                },
            },
            TestStep::SandboxCall {
                description: "map10 keys=10".to_string(),
                contract_key: "ValueEdgeTest".to_string(),
                function: "test_large_map_10".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "10 keys".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "10".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "VALUE.3",
            "Empty bytes and u64 MAX",
            "Test empty bytes size=0, u64 MAX value preservation",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P2,
        ),
        contracts: vec![make_contract_source(
            "ValueEdgeTest",
            &value_edge_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "ValueEdgeTest".to_string(),
                description: "Deploy".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint".to_string(),
            },
            TestStep::SandboxCall {
                description: "empty bytes = 0".to_string(),
                contract_key: "ValueEdgeTest".to_string(),
                function: "test_empty_bytes".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "0".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "0".to_string(),
                },
            },
            TestStep::SandboxCall {
                description: "u64 max".to_string(),
                contract_key: "ValueEdgeTest".to_string(),
                function: "test_u64_max".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "MAX".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "18446744073709551615".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "VALUE.4",
            "Bytes concat edge cases",
            "Test empty+bytes concat, multi-chain concat",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P2,
        ),
        contracts: vec![make_contract_source(
            "ValueEdgeTest",
            &value_edge_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "ValueEdgeTest".to_string(),
                description: "Deploy".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint".to_string(),
            },
            TestStep::SandboxCall {
                description: "concat empty".to_string(),
                contract_key: "ValueEdgeTest".to_string(),
                function: "test_concat_empty".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "0".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "0".to_string(),
                },
            },
            TestStep::SandboxCall {
                description: "concat chain".to_string(),
                contract_key: "ValueEdgeTest".to_string(),
                function: "test_concat_chain".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "0".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "0".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "VALUE.5",
            "Bool NOT edge cases",
            "Test NOT on true and false values",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P2,
        ),
        contracts: vec![make_contract_source(
            "ValueEdgeTest",
            &value_edge_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "ValueEdgeTest".to_string(),
                description: "Deploy".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint".to_string(),
            },
            TestStep::SandboxCall {
                description: "bool not".to_string(),
                contract_key: "ValueEdgeTest".to_string(),
                function: "test_bool_not".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "0".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "0".to_string(),
                },
            },
        ],
    }));
}
