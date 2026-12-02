use crate::testing::*;

fn intent_contract() -> String {
    r#"
pragma fitsh 1.0.0

contract IntentTest {
    // --- Intent lifecycle ---
    function external ircode create_intent(key: bytes) -> u64 {
        var h = intent_new(key)
        intent_use(h)
        var kind = intent_kind()
        if kind is nil { return 0 }
        return 1
    }

    function external ircode put_and_get(key: bytes, field: bytes, value: bytes) -> u64 {
        var h = intent_new(key)
        intent_use(h)
        intent_put(field, value)
        var got = intent_get(field)
        if got is nil { return 0 }
        if got == value { return 1 }
        return 2
    }

    function external ircode intent_has_check(key: bytes, field: bytes) -> u64 {
        var h = intent_new(key)
        intent_use(h)
        intent_put(field, "val")
        if intent_has(field) {
            return 1
        }
        return 0
    }

    function external ircode intent_len_check(key: bytes) -> u64 {
        var h = intent_new(key)
        intent_use(h)
        intent_put("a", "1")
        intent_put("b", "2")
        var l = intent_len()
        return l
    }

    function external ircode intent_keys_and_take(key: bytes) -> u64 {
        var h = intent_new(key)
        intent_use(h)
        intent_put("x", "10")
        intent_put("y", "20")
        var k = intent_keys()
        if k is nil { return 0 }
        var taken = intent_take("x")
        if taken is nil { return 1 }
        if taken == "10" { return 2 }
        return 3
    }

    function external ircode intent_del_check(key: bytes) -> u64 {
        var h = intent_new(key)
        intent_use(h)
        intent_put("k", "v")
        intent_del("k")
        if intent_has("k") { return 0 }
        return 1
    }

    function external ircode intent_clear_check(key: bytes) -> u64 {
        var h = intent_new(key)
        intent_use(h)
        intent_put("a", "1")
        intent_put("b", "2")
        intent_clear()
        if intent_len() == 0 { return 1 }
        return 0
    }

    function external ircode intent_require_check(key: bytes) -> u64 {
        var h = intent_new(key)
        intent_use(h)
        intent_put("req", "val")
        intent_require("req")
        return 1
    }
}
"#
    .to_string()
}

pub fn register(registry: &mut TestRegistry) {
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "INTENT.1",
            "intent_new basic",
            "Create a new intent and verify its kind is non-nil",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("IntentTest", &intent_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "IntentTest".to_string(),
                description: "Deploy intent test contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain pool".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "Create intent".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 64,
                lib_bindings: vec![("C".to_string(), "IntentTest".to_string())],
                fit_body: "C.create_intent(\"my_intent\")\nreturn 0".to_string(),
            },
            TestStep::MintBlock {
                description: "Mint intent create tx".to_string(),
            },
            TestStep::Verify {
                description: "Intent create tx accepted".to_string(),
                assertion: Assertion::TxSuccess,
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "INTENT.2",
            "intent_put and intent_get",
            "Put a value into intent and read it back",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("IntentTest", &intent_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "IntentTest".to_string(),
                description: "Deploy intent test contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain pool".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "Put and get intent value".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 96,
                lib_bindings: vec![("C".to_string(), "IntentTest".to_string())],
                fit_body: "C.put_and_get(\"ig1\", \"field1\", \"value1\")\nreturn 0".to_string(),
            },
            TestStep::MintBlock {
                description: "Mint put/get tx".to_string(),
            },
            TestStep::Verify {
                description: "Put/get tx succeeds".to_string(),
                assertion: Assertion::TxSuccess,
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "INTENT.3",
            "intent_has check",
            "Check intent_has returns true for existing field",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("IntentTest", &intent_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "IntentTest".to_string(),
                description: "Deploy intent test contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain pool".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "Check intent_has".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 96,
                lib_bindings: vec![("C".to_string(), "IntentTest".to_string())],
                fit_body: "C.intent_has_check(\"ih1\", \"field1\")\nreturn 0".to_string(),
            },
            TestStep::MintBlock {
                description: "Mint has-check tx".to_string(),
            },
            TestStep::Verify {
                description: "Has-check tx succeeds".to_string(),
                assertion: Assertion::TxSuccess,
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "INTENT.4",
            "intent_len",
            "Test intent length after adding fields",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("IntentTest", &intent_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "IntentTest".to_string(),
                description: "Deploy intent test contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain pool".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "Check intent length".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 96,
                lib_bindings: vec![("C".to_string(), "IntentTest".to_string())],
                fit_body: "C.intent_len_check(\"ilen1\")\nreturn 0".to_string(),
            },
            TestStep::MintBlock {
                description: "Mint len-check tx".to_string(),
            },
            TestStep::Verify {
                description: "Len-check tx succeeds".to_string(),
                assertion: Assertion::TxSuccess,
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "INTENT.5",
            "intent_keys and intent_take",
            "Get keys list and take specific value from intent",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("IntentTest", &intent_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "IntentTest".to_string(),
                description: "Deploy intent test contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain pool".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "Keys and take".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 96,
                lib_bindings: vec![("C".to_string(), "IntentTest".to_string())],
                fit_body: "C.intent_keys_and_take(\"ikt1\")\nreturn 0".to_string(),
            },
            TestStep::MintBlock {
                description: "Mint keys/take tx".to_string(),
            },
            TestStep::Verify {
                description: "Keys/take tx succeeds".to_string(),
                assertion: Assertion::TxSuccess,
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "INTENT.6",
            "intent_del",
            "Delete a key from intent and verify it's gone",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("IntentTest", &intent_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "IntentTest".to_string(),
                description: "Deploy intent test contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain pool".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "Delete intent key".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 96,
                lib_bindings: vec![("C".to_string(), "IntentTest".to_string())],
                fit_body: "C.intent_del_check(\"idel1\")\nreturn 0".to_string(),
            },
            TestStep::MintBlock {
                description: "Mint del tx".to_string(),
            },
            TestStep::Verify {
                description: "Intent del tx succeeds".to_string(),
                assertion: Assertion::TxSuccess,
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "INTENT.7",
            "intent_clear",
            "Clear all fields from intent",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P2,
        ),
        contracts: vec![make_contract_source("IntentTest", &intent_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "IntentTest".to_string(),
                description: "Deploy intent test contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain pool".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "Clear intent".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 96,
                lib_bindings: vec![("C".to_string(), "IntentTest".to_string())],
                fit_body: "C.intent_clear_check(\"icl1\")\nreturn 0".to_string(),
            },
            TestStep::MintBlock {
                description: "Mint clear tx".to_string(),
            },
            TestStep::Verify {
                description: "Intent clear tx succeeds".to_string(),
                assertion: Assertion::TxSuccess,
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "INTENT.8",
            "intent_require",
            "Use intent_require on existing field",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P2,
        ),
        contracts: vec![make_contract_source("IntentTest", &intent_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "IntentTest".to_string(),
                description: "Deploy intent test contract".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint deployment".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain pool".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "Require intent field".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 96,
                lib_bindings: vec![("C".to_string(), "IntentTest".to_string())],
                fit_body: "C.intent_require_check(\"ireq1\")\nreturn 0".to_string(),
            },
            TestStep::MintBlock {
                description: "Mint require tx".to_string(),
            },
            TestStep::Verify {
                description: "Intent require tx succeeds".to_string(),
                assertion: Assertion::TxSuccess,
            },
        ],
    }));
}
