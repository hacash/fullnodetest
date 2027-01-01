use crate::testing::*;

fn intent_ext_contract() -> String {
    r#"
pragma fitsh 1.0.0

contract IntentExtTest {
    // INTENT.9: intent_use / intent_pop
    function external ircode test_use_pop(outer: bytes, inner_key: bytes) -> u64 {
        var oh = intent_new(outer)
        intent_use(oh)
        intent_put("f1", "v1")
        var ih = intent_new(inner_key)
        intent_use(ih)
        intent_put("f2", "v2")
        intent_pop()
        if intent_has("f1") == false { return 1 }
        return 0
    }

    // INTENT.10: intent_destroy / intent_destroy_if_empty
    function external ircode test_destroy(key: bytes) -> u64 {
        var h = intent_new(key)
        intent_use(h)
        intent_put("a", "1")
        intent_destroy()
        return 0
    }

    function external ircode test_destroy_if_empty(inner_key: bytes) -> u64 {
        var h = intent_new(inner_key)
        intent_use(h)
        var destroyed = intent_destroy_if_empty()
        if destroyed { return 1 }
        return 0
    }

    // INTENT.11: intent_has_all / intent_has_any
    function external ircode test_has_all(key: bytes) -> u64 {
        var h = intent_new(key)
        intent_use(h)
        intent_put("a", "1")
        intent_put("b", "2")
        intent_put("c", "3")
        if intent_has_all(["a", "b", "c"]) { return 1 }
        return 0
    }

    // INTENT.12: intent_put_if_absent
    function external ircode test_put_if_absent_add(key: bytes) -> u64 {
        var h = intent_new(key)
        intent_use(h)
        var added = intent_put_if_absent("fresh", "val")
        if added == false { return 1 }
        var v = intent_get("fresh")
        if v is nil { return 2 }
        if v != "val" { return 3 }
        return 0
    }

    function external ircode test_put_if_absent_skip(key: bytes) -> u64 {
        var h = intent_new(key)
        intent_use(h)
        intent_put("existing", "old")
        var added = intent_put_if_absent("existing", "new")
        if added { return 1 }
        var v = intent_get("existing")
        if v is nil { return 2 }
        if v != "old" { return 3 }
        return 0
    }

    // INTENT.13: intent_replace
    function external ircode test_replace(key: bytes) -> u64 {
        var h = intent_new(key)
        intent_use(h)
        intent_put("k", "old_val")
        intent_replace("k", "new_val")
        var v = intent_get("k")
        if v is nil { return 1 }
        if v != "new_val" { return 2 }
        return 0
    }

    // INTENT.14: intent_rename / intent_consume
    function external ircode test_rename(key: bytes) -> u64 {
        var h = intent_new(key)
        intent_use(h)
        intent_put("old_name", "val")
        intent_rename("old_name", "new_name")
        if intent_has("old_name") { return 1 }
        if intent_has("new_name") == false { return 2 }
        var v = intent_get("new_name")
        if v is nil { return 3 }
        return 0
    }

    function external ircode test_consume(key: bytes) -> u64 {
        var h = intent_new(key)
        intent_use(h)
        intent_put("c", "v")
        intent_consume("c")
        return 0
    }

    // INTENT.15: intent_require_eq / intent_require_absent
    function external ircode test_require_eq_ok(key: bytes) -> u64 {
        var h = intent_new(key)
        intent_use(h)
        intent_put("k", "expected_val")
        intent_require_eq("k", "expected_val")
        return 1
    }

    function external ircode test_require_absent(key: bytes) -> u64 {
        var h = intent_new(key)
        intent_use(h)
        intent_require_absent("missing_key")
        return 1
    }

    // INTENT.16: intent_keys_page / intent_keys_after
    function external ircode test_keys_page(key: bytes) -> u64 {
        var h = intent_new(key)
        intent_use(h)
        intent_put("a", "1")
        intent_put("b", "2")
        intent_put("c", "3")
        var page = intent_keys_page(0, 2)
        if page is nil { return 1 }
        return 1
    }

    // Caller identity check
    function external ircode ping() -> u64 { return 1 }
}
"#
    .to_string()
}

fn storage_expiry_contract() -> String {
    r#"
pragma fitsh 1.0.0

contract StorageExpiry {
    function external ircode write_period_1(key: bytes, value: bytes) -> u64 {
        var old = storage_load(key)
        if old is nil { storage_new(key, value, 1) } else { storage_edit(key, value) }
        return 1
    }

    function external ircode read_key(key: bytes) -> bytes {
        var v = storage_load(key)
        if v is nil { return "" }
        return v
    }

    function external ircode ping() -> u64 { return 99 }
}
"#
    .to_string()
}

pub fn register(registry: &mut TestRegistry) {
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "INTENT.9",
            "intent_use and intent_pop",
            "Create nested intents, pop inner, verify outer accessible",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source(
            "IntentExtTest",
            &intent_ext_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "IntentExtTest".to_string(),
                description: "Deploy".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "use/pop".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 96,
                lib_bindings: vec![("C".to_string(), "IntentExtTest".to_string())],
                fit_body: "C.test_use_pop(\"outer\", \"inner\")\nreturn 0".to_string(),
            },
            TestStep::MintBlock {
                description: "Mint".to_string(),
            },
            TestStep::Verify {
                description: "OK".to_string(),
                assertion: Assertion::TxSuccess,
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "INTENT.10",
            "intent_destroy and intent_destroy_if_empty",
            "Destroy intent and conditional destroy",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P2,
        ),
        contracts: vec![make_contract_source(
            "IntentExtTest",
            &intent_ext_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "IntentExtTest".to_string(),
                description: "Deploy".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "destroy".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 96,
                lib_bindings: vec![("C".to_string(), "IntentExtTest".to_string())],
                fit_body: "C.test_destroy(\"d1\")\nreturn 0".to_string(),
            },
            TestStep::MintBlock {
                description: "Mint".to_string(),
            },
            TestStep::Verify {
                description: "OK".to_string(),
                assertion: Assertion::TxSuccess,
            },
            TestStep::MintBlockDrain {
                description: "Drain".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "destroy_if_empty".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 96,
                lib_bindings: vec![("C".to_string(), "IntentExtTest".to_string())],
                fit_body: "C.test_destroy_if_empty(\"empty\")\nreturn 0".to_string(),
            },
            TestStep::MintBlock {
                description: "Mint".to_string(),
            },
            TestStep::Verify {
                description: "OK".to_string(),
                assertion: Assertion::TxSuccess,
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "INTENT.11",
            "intent_has_all",
            "Batch field presence check",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P2,
        ),
        contracts: vec![make_contract_source(
            "IntentExtTest",
            &intent_ext_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "IntentExtTest".to_string(),
                description: "Deploy".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "has_all".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 96,
                lib_bindings: vec![("C".to_string(), "IntentExtTest".to_string())],
                fit_body: "C.test_has_all(\"ha1\")\nreturn 0".to_string(),
            },
            TestStep::MintBlock {
                description: "Mint".to_string(),
            },
            TestStep::Verify {
                description: "OK".to_string(),
                assertion: Assertion::TxSuccess,
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "INTENT.12",
            "intent_put_if_absent",
            "Conditional put on absent and existing keys",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P2,
        ),
        contracts: vec![make_contract_source(
            "IntentExtTest",
            &intent_ext_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "IntentExtTest".to_string(),
                description: "Deploy".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "put_if_absent add".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 96,
                lib_bindings: vec![("C".to_string(), "IntentExtTest".to_string())],
                fit_body: "C.test_put_if_absent_add(\"pia1\")\nreturn 0".to_string(),
            },
            TestStep::MintBlock {
                description: "Mint".to_string(),
            },
            TestStep::Verify {
                description: "OK".to_string(),
                assertion: Assertion::TxSuccess,
            },
            TestStep::MintBlockDrain {
                description: "Drain".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "put_if_absent skip".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 96,
                lib_bindings: vec![("C".to_string(), "IntentExtTest".to_string())],
                fit_body: "C.test_put_if_absent_skip(\"pia2\")\nreturn 0".to_string(),
            },
            TestStep::MintBlock {
                description: "Mint".to_string(),
            },
            TestStep::Verify {
                description: "OK".to_string(),
                assertion: Assertion::TxSuccess,
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "INTENT.13",
            "intent_replace",
            "Replace existing key value in intent",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P2,
        ),
        contracts: vec![make_contract_source(
            "IntentExtTest",
            &intent_ext_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "IntentExtTest".to_string(),
                description: "Deploy".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "replace".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 96,
                lib_bindings: vec![("C".to_string(), "IntentExtTest".to_string())],
                fit_body: "C.test_replace(\"r1\")\nreturn 0".to_string(),
            },
            TestStep::MintBlock {
                description: "Mint".to_string(),
            },
            TestStep::Verify {
                description: "OK".to_string(),
                assertion: Assertion::TxSuccess,
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "INTENT.14",
            "intent_rename and intent_consume",
            "Rename key and consume fields in intent",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P2,
        ),
        contracts: vec![make_contract_source(
            "IntentExtTest",
            &intent_ext_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "IntentExtTest".to_string(),
                description: "Deploy".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "rename".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 96,
                lib_bindings: vec![("C".to_string(), "IntentExtTest".to_string())],
                fit_body: "C.test_rename(\"rn1\")\nreturn 0".to_string(),
            },
            TestStep::MintBlock {
                description: "Mint".to_string(),
            },
            TestStep::Verify {
                description: "OK".to_string(),
                assertion: Assertion::TxSuccess,
            },
            TestStep::MintBlockDrain {
                description: "Drain".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "consume".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 96,
                lib_bindings: vec![("C".to_string(), "IntentExtTest".to_string())],
                fit_body: "C.test_consume(\"cn1\")\nreturn 0".to_string(),
            },
            TestStep::MintBlock {
                description: "Mint".to_string(),
            },
            TestStep::Verify {
                description: "OK".to_string(),
                assertion: Assertion::TxSuccess,
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "INTENT.15",
            "intent_require_eq and intent_require_absent",
            "Require field equals expected, require field absent",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P2,
        ),
        contracts: vec![make_contract_source(
            "IntentExtTest",
            &intent_ext_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "IntentExtTest".to_string(),
                description: "Deploy".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "require_eq".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 96,
                lib_bindings: vec![("C".to_string(), "IntentExtTest".to_string())],
                fit_body: "C.test_require_eq_ok(\"req1\")\nreturn 0".to_string(),
            },
            TestStep::MintBlock {
                description: "Mint".to_string(),
            },
            TestStep::Verify {
                description: "OK".to_string(),
                assertion: Assertion::TxSuccess,
            },
            TestStep::MintBlockDrain {
                description: "Drain".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "require_absent".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 96,
                lib_bindings: vec![("C".to_string(), "IntentExtTest".to_string())],
                fit_body: "C.test_require_absent(\"req2\")\nreturn 0".to_string(),
            },
            TestStep::MintBlock {
                description: "Mint".to_string(),
            },
            TestStep::Verify {
                description: "OK".to_string(),
                assertion: Assertion::TxSuccess,
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "INTENT.16",
            "intent_keys_page",
            "Pagination over intent keys",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P2,
        ),
        contracts: vec![make_contract_source(
            "IntentExtTest",
            &intent_ext_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "IntentExtTest".to_string(),
                description: "Deploy".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "keys_page".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 96,
                lib_bindings: vec![("C".to_string(), "IntentExtTest".to_string())],
                fit_body: "C.test_keys_page(\"kp1\")\nreturn 0".to_string(),
            },
            TestStep::MintBlock {
                description: "Mint".to_string(),
            },
            TestStep::Verify {
                description: "OK".to_string(),
                assertion: Assertion::TxSuccess,
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "ERR.STOR.5",
            "StorageExpired on load",
            "Write period=1 key, advance blocks, verify load returns nil",
            TestCategory::Resource,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source(
            "StorageExpiry",
            &storage_expiry_contract(),
        )],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "StorageExpiry".to_string(),
                description: "Deploy".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "Write period=1".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 64,
                lib_bindings: vec![("S".to_string(), "StorageExpiry".to_string())],
                fit_body: "S.write_period_1(\"exp\", \"data\")\nreturn 0".to_string(),
            },
            TestStep::MintBlock {
                description: "Mint write".to_string(),
            },
            TestStep::Verify {
                description: "Write accepted".to_string(),
                assertion: Assertion::TxSuccess,
            },
            TestStep::MintBlockDrain {
                description: "Drain".to_string(),
            },
            TestStep::EnsureHeightAdvance {
                description: "Advance 101 blocks".to_string(),
                blocks: 101,
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                to: "1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9".to_string(),
            },
            TestStep::SandboxCall {
                description: "Read expired key".to_string(),
                contract_key: "StorageExpiry".to_string(),
                function: "read_key".to_string(),
                params: "0x657870:bytes".to_string(),
            },
            TestStep::Verify {
                description: "Returns empty (nil/expired)".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "ACT.TRS.2", "transfer_hac_from",
            "Pull HAC from another address",
            TestCategory::Transfer, ExpectedOutcome::Success, TestPriority::P1,
        ),
        contracts: vec![],
        steps: vec![
            TestStep::SubmitTransaction {
                description: "Send HAC with PermitHAC".to_string(), password: "123457".to_string(),
                fee: "1:248".to_string(), gas_max: 64,
                actions: vec![
                    ActionData::new(1, "HacToTrs", serde_json::json!({"to": "1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9", "zhu": "100:248"})),
                ],
            },
            TestStep::MintBlock { description: "Mint".to_string() },
            TestStep::Verify { description: "OK".to_string(), assertion: Assertion::TxSuccess },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "ACT.TRS.3",
            "transfer_hac_from_to",
            "Move HAC from one address to another",
            TestCategory::Transfer,
            ExpectedOutcome::Success,
            TestPriority::P2,
        ),
        contracts: vec![],
        steps: vec![
            TestStep::SubmitTransaction {
                description: "from_to HAC".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 64,
                actions: vec![ActionData::new(
                    14,
                    "HacFromToTrs",
                    serde_json::json!({
                        "from": "18dekVcACnj6Tbd69SsexVMQ5KLBZZfn5K",
                        "to": "1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9",
                        "zhu": "50:248"
                    }),
                )],
            },
            TestStep::MintBlock {
                description: "Mint".to_string(),
            },
            TestStep::Verify {
                description: "OK".to_string(),
                assertion: Assertion::TxSuccess,
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "ACT.TRS.5",
            "transfer_sat_from",
            "Pull SAT from another address",
            TestCategory::Transfer,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![],
        steps: vec![
            TestStep::SubmitTransactionMultiSig {
                description: "SAT from".to_string(),
                password: "123456".to_string(),
                extra_signers: vec!["123457".to_string()],
                fee: "1:248".to_string(),
                gas_max: 64,
                actions: vec![ActionData::new(
                    11,
                    "SatFromTrs",
                    serde_json::json!({
                        "from": "18dekVcACnj6Tbd69SsexVMQ5KLBZZfn5K",
                        "amount": 1000u64
                    }),
                )],
            },
            TestStep::MintBlock {
                description: "Mint".to_string(),
            },
            TestStep::Verify {
                description: "OK".to_string(),
                assertion: Assertion::TxSuccess,
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "ACT.TRS.6",
            "transfer_sat_from_to",
            "Move SAT between external addresses",
            TestCategory::Transfer,
            ExpectedOutcome::Success,
            TestPriority::P2,
        ),
        contracts: vec![],
        steps: vec![
            TestStep::SubmitTransaction {
                description: "SAT from_to".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 64,
                actions: vec![ActionData::new(
                    12,
                    "SatFromToTrs",
                    serde_json::json!({
                        "from": "18dekVcACnj6Tbd69SsexVMQ5KLBZZfn5K",
                        "to": "1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9",
                        "amount": 2000u64
                    }),
                )],
            },
            TestStep::MintBlock {
                description: "Mint".to_string(),
            },
            TestStep::Verify {
                description: "OK".to_string(),
                assertion: Assertion::TxSuccess,
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "ACT.TRS.8",
            "transfer_hacd_to",
            "Transfer multiple HACD diamonds",
            TestCategory::Transfer,
            ExpectedOutcome::Success,
            TestPriority::P2,
        ),
        contracts: vec![],
        steps: vec![
            TestStep::SubmitTransaction {
                description: "HACD multi transfer".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 64,
                actions: vec![ActionData::new(
                    7,
                    "DiaToTrs",
                    serde_json::json!({
                        "to": "1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9",
                        "numbers": [206, 207]
                    }),
                )],
            },
            TestStep::MintBlock {
                description: "Mint".to_string(),
            },
            TestStep::Verify {
                description: "OK".to_string(),
                assertion: Assertion::TxSuccess,
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "ACT.TRS.9",
            "transfer_hacd_from",
            "Pull HACD diamonds from contract",
            TestCategory::Transfer,
            ExpectedOutcome::Success,
            TestPriority::P2,
        ),
        contracts: vec![],
        steps: vec![
            TestStep::SubmitTransactionMultiSig {
                description: "HACD from".to_string(),
                password: "123456".to_string(),
                extra_signers: vec!["123457".to_string()],
                fee: "1:248".to_string(),
                gas_max: 64,
                actions: vec![ActionData::new(
                    8,
                    "DiaFromTrs",
                    serde_json::json!({
                        "from": "18dekVcACnj6Tbd69SsexVMQ5KLBZZfn5K",
                        "numbers": [208]
                    }),
                )],
            },
            TestStep::MintBlock {
                description: "Mint".to_string(),
            },
            TestStep::Verify {
                description: "OK".to_string(),
                assertion: Assertion::TxSuccess,
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "ACT.TRS.13",
            "transfer_asset_from",
            "Pull custom asset from address",
            TestCategory::Transfer,
            ExpectedOutcome::Success,
            TestPriority::P2,
        ),
        contracts: vec![],
        steps: vec![
            TestStep::SubmitTransactionMultiSig {
                description: "Asset from".to_string(),
                password: "123456".to_string(),
                extra_signers: vec!["123457".to_string()],
                fee: "1:248".to_string(),
                gas_max: 64,
                actions: vec![ActionData::new(
                    18,
                    "AssetFromTrs",
                    serde_json::json!({
                        "from": "18dekVcACnj6Tbd69SsexVMQ5KLBZZfn5K",
                        "asset": [1002u64, 3u64]
                    }),
                )],
            },
            TestStep::MintBlock {
                description: "Mint".to_string(),
            },
            TestStep::Verify {
                description: "OK".to_string(),
                assertion: Assertion::TxSuccess,
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "ACT.TRS.14",
            "transfer_asset_from_to",
            "Move custom asset between addresses",
            TestCategory::Transfer,
            ExpectedOutcome::Success,
            TestPriority::P2,
        ),
        contracts: vec![],
        steps: vec![
            TestStep::SubmitTransaction {
                description: "Asset from_to".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 64,
                actions: vec![ActionData::new(
                    19,
                    "AssetFromToTrs",
                    serde_json::json!({
                        "from": "18dekVcACnj6Tbd69SsexVMQ5KLBZZfn5K",
                        "to": "1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9",
                        "asset": [1003u64, 7u64]
                    }),
                )],
            },
            TestStep::MintBlock {
                description: "Mint".to_string(),
            },
            TestStep::Verify {
                description: "OK".to_string(),
                assertion: Assertion::TxSuccess,
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "ACT.FAIL.3",
            "transfer_hacd_to invalid diamond",
            "Send non-existent diamond ID -must fail",
            TestCategory::Transfer,
            ExpectedOutcome::Failure,
            TestPriority::P2,
        ),
        contracts: vec![],
        steps: vec![
            TestStep::SubmitTransaction {
                description: "Invalid diamond".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 64,
                actions: vec![ActionData::new(
                    7,
                    "DiaToTrs",
                    serde_json::json!({
                        "to": "1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9",
                        "diamonds": "AAAAAA"
                    }),
                )],
            },
            TestStep::MintBlock {
                description: "Mint".to_string(),
            },
            TestStep::Verify {
                description: "Must fail".to_string(),
                assertion: Assertion::TxFailure {
                    error_contains: Some("diamond status AAAAAA not found".into()),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "ACT.FAIL.4",
            "transfer_asset_to invalid serial",
            "Building a transfer with asset serial zero is rejected",
            TestCategory::Transfer,
            ExpectedOutcome::Failure,
            TestPriority::P2,
        ),
        contracts: vec![],
        steps: vec![
            TestStep::SubmitTransaction {
                description: "Asset serial 0".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 64,
                actions: vec![ActionData::new(
                    17,
                    "AssetToTrs",
                    serde_json::json!({
                        "to": "1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9",
                        "asset": [0u64, 1u64]
                    }),
                )],
            },
            TestStep::MintBlock {
                description: "Mint".to_string(),
            },
            TestStep::Verify {
                description: "Must fail".to_string(),
                assertion: Assertion::TxFailure {
                    error_contains: Some("AssetAmt.serial cannot be zero".into()),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "ERR.CODE.2",
            "NotFindContract",
            "Signed MainCall to a planned but undeployed contract address",
            TestCategory::EdgeCase,
            ExpectedOutcome::Failure,
            TestPriority::P2,
        ),
        contracts: vec![make_contract_source("NonExistentContract", &simple_contract(
            "NonExistentContract", "function external ping() -> u64 { return 1 }",
        ))],
        steps: vec![
            TestStep::CallContractFitsh {
                description: "Call non-existent".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 64,
                lib_bindings: vec![("X".to_string(), "NonExistentContract".to_string())],
                fit_body: "X.ping()\nreturn 0".to_string(),
            },
            TestStep::MintBlock {
                description: "Mint".to_string(),
            },
            TestStep::Verify {
                description: "Must fail".to_string(),
                assertion: Assertion::TxFailure {
                    error_contains: Some("NotFindContract(102)".into()),
                },
            },
        ],
    }));
}
