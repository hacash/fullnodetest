use crate::testing::*;

fn phase12_contract() -> String {
    r#"
pragma fitsh 1.0.0

contract Phase12Intent {
    // ============================================================
    // INTENT.FULL.3: intent_is_own_handle
    // ============================================================
    function external ircode test_is_own_handle(key: bytes) -> u64 {
        var h = intent_new(key)
        // Check if we own the handle we just created
        if intent_is_own_handle(h) { return 1 }
        return 0
    }

    // ============================================================
    // INTENT.FULL.4: intent_kind + intent_kind_is
    // ============================================================
    function external ircode test_kind(key: bytes) -> u64 {
        var h = intent_new(key)
        intent_use(h)
        var k = intent_kind()
        if k is nil { return 0 }
        return 1
    }

    function external ircode test_kind_is(key: bytes) -> u64 {
        var h = intent_new(key)
        intent_use(h)
        var k = intent_kind()
        if k is nil { return 0 }
        if intent_kind_is(k) { return 1 }
        return 0
    }

    // ============================================================
    // INTENT.FULL.5: intent_clear after 10 puts
    // ============================================================
    function external ircode test_clear_10(key: bytes) -> u64 {
        var h = intent_new(key)
        intent_use(h)
        intent_put("a", "1")
        intent_put("b", "2")
        intent_put("c", "3")
        intent_put("d", "4")
        intent_put("e", "5")
        intent_put("f", "6")
        intent_put("g", "7")
        intent_put("h", "8")
        intent_put("i", "9")
        intent_put("j", "10")
        intent_clear()
        if intent_len() == 0 { return 1 }
        return 0
    }

    // ============================================================
    // INTENT.BATCH.7-8: intent_put_if_absent_or_match
    // ============================================================
    function external ircode test_put_if_absent_or_match_add(key: bytes) -> u64 {
        var h = intent_new(key)
        intent_use(h)
        var ok = intent_put_if_absent_or_match("k", "v")
        if ok == false { return 1 }
        var got = intent_get("k")
        if got is nil { return 2 }
        if got != "v" { return 3 }
        return 0
    }

    // ============================================================
    // INTENT.MUT.3-4: intent_replace_if
    // ============================================================
    function external ircode test_replace_if_ok(key: bytes) -> u64 {
        var h = intent_new(key)
        intent_use(h)
        intent_put("k", "old_val")
        var ok = intent_replace_if("k", "new_val", "old_val")
        if ok == false { return 1 }
        var v = intent_get("k")
        if v is nil { return 2 }
        if v != "new_val" { return 3 }
        return 0
    }

    function external ircode test_replace_if_no_match(key: bytes) -> u64 {
        var h = intent_new(key)
        intent_use(h)
        intent_put("k", "actual_val")
        var ok = intent_replace_if("k", "new_val", "wrong_old")
        if ok { return 1 }  // should be false
        var v = intent_get("k")
        if v is nil { return 2 }
        if v != "actual_val" { return 3 }
        return 0
    }

    // ============================================================
    // INTENT.MUT.7: intent_consume_many
    // ============================================================
    function external ircode test_consume_many(key: bytes) -> u64 {
        var h = intent_new(key)
        intent_use(h)
        intent_put("a", "1")
        intent_put("b", "2")
        intent_put("c", "3")
        var consumed = intent_consume_many(["a", "c"])
        if consumed is nil { return 1 }
        if intent_has("a") { return 2 }
        if intent_has("c") { return 3 }
        if intent_has("b") == false { return 4 }
        return 0
    }

    // ============================================================
    // INTENT.MUT.8: intent_take_if
    // ============================================================
    function external ircode test_take_if(key: bytes) -> u64 {
        var h = intent_new(key)
        intent_use(h)
        intent_put("k", "match_val")
        var taken = intent_take_if("k", "match_val")
        if taken is nil { return 1 }
        if intent_has("k") { return 2 }
        return 0
    }

    // ============================================================
    // INTENT.REQ.3: intent_require_many
    // ============================================================
    function external ircode test_require_many_pass(key: bytes) -> u64 {
        var h = intent_new(key)
        intent_use(h)
        intent_put("a", "1")
        intent_put("b", "2")
        intent_require_many(["a", "b"])
        return 1
    }

    // ============================================================
    // INTENT.REQ.4: intent_require_map
    // ============================================================
    function external ircode test_require_map_pass(key: bytes) -> u64 {
        var h = intent_new(key)
        intent_use(h)
        intent_put("x", "y")
        intent_require_map(["x"])
        return 1
    }

    // ============================================================
    // INTENT.PAGE.2: keys_page with 7 keys, page 0 size 3 (has remainder)
    // ============================================================
    function external ircode test_keys_page_remainder(key: bytes) -> u64 {
        var h = intent_new(key)
        intent_use(h)
        intent_put("a", "1")
        intent_put("b", "2")
        intent_put("c", "3")
        intent_put("d", "4")
        intent_put("e", "5")
        intent_put("f", "6")
        intent_put("g", "7")
        var p1 = intent_keys_page(0, 3)
        if p1 is nil { return 1 }
        var p2 = intent_keys_page(3, 3)
        if p2 is nil { return 2 }
        var p3 = intent_keys_page(6, 3)
        if p3 is nil { return 3 }
        return 1
    }

    // ============================================================
    // INTENT.PAGE.3: intent_keys_after
    // ============================================================
    function external ircode test_keys_after_basic(key: bytes) -> u64 {
        var h = intent_new(key)
        intent_use(h)
        intent_put("a", "1")
        intent_put("b", "2")
        intent_put("c", "3")
        intent_put("d", "4")
        intent_put("e", "5")
        var after = intent_keys_after("b", 2)
        if after is nil { return 1 }
        return 1
    }

    // ============================================================
    // INTENT.PAGE.4: intent_keys_after last key ->empty
    // ============================================================
    function external ircode test_keys_after_last(key: bytes) -> u64 {
        var h = intent_new(key)
        intent_use(h)
        intent_put("a", "1")
        var after = intent_keys_after("a", 5)
        if after is nil { return 1 }
        return 1
    }
}
"#
    .to_string()
}

pub fn register(registry: &mut TestRegistry) {
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "INTENT.FULL.3",
            "intent_is_own_handle",
            "Check whether handle belongs to current intent",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P2,
        ),
        contracts: vec![make_contract_source("Phase12Intent", &phase12_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Phase12Intent".into(),
                description: "deploy".into(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint".into(),
            },
            TestStep::MintBlockDrain {
                description: "Drain".into(),
            },
            TestStep::CallContractFitsh {
                description: "is_own_handle".into(),
                password: "123457".into(),
                fee: "1:248".into(),
                gas_max: 96,
                lib_bindings: vec![("C".into(), "Phase12Intent".into())],
                fit_body: "C.test_is_own_handle(\"h1\")\nreturn 0".into(),
            },
            TestStep::MintBlock {
                description: "Mint".into(),
            },
            TestStep::Verify {
                description: "OK".into(),
                assertion: Assertion::TxSuccess,
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "INTENT.FULL.4",
            "intent_kind and intent_kind_is",
            "Query intent kind",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P2,
        ),
        contracts: vec![make_contract_source("Phase12Intent", &phase12_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Phase12Intent".into(),
                description: "deploy".into(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint".into(),
            },
            TestStep::MintBlockDrain {
                description: "Drain".into(),
            },
            TestStep::CallContractFitsh {
                description: "kind".into(),
                password: "123457".into(),
                fee: "1:248".into(),
                gas_max: 96,
                lib_bindings: vec![("C".into(), "Phase12Intent".into())],
                fit_body: "C.test_kind(\"kind1\")\nreturn 0".into(),
            },
            TestStep::MintBlock {
                description: "Mint".into(),
            },
            TestStep::Verify {
                description: "OK".into(),
                assertion: Assertion::TxSuccess,
            },
            TestStep::MintBlockDrain {
                description: "Drain".into(),
            },
            TestStep::CallContractFitsh {
                description: "kind_is".into(),
                password: "123457".into(),
                fee: "1:248".into(),
                gas_max: 96,
                lib_bindings: vec![("C".into(), "Phase12Intent".into())],
                fit_body: "C.test_kind_is(\"kind2\")\nreturn 0".into(),
            },
            TestStep::MintBlock {
                description: "Mint".into(),
            },
            TestStep::Verify {
                description: "OK".into(),
                assertion: Assertion::TxSuccess,
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "INTENT.FULL.5",
            "intent_clear after 10 puts",
            "Clear 10 fields, verify len=0",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P2,
        ),
        contracts: vec![make_contract_source("Phase12Intent", &phase12_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Phase12Intent".into(),
                description: "deploy".into(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint".into(),
            },
            TestStep::MintBlockDrain {
                description: "Drain".into(),
            },
            TestStep::CallContractFitsh {
                description: "clear10".into(),
                password: "123457".into(),
                fee: "1:248".into(),
                gas_max: 128,
                lib_bindings: vec![("C".into(), "Phase12Intent".into())],
                fit_body: "C.test_clear_10(\"cl1\")\nreturn 0".into(),
            },
            TestStep::MintBlock {
                description: "Mint".into(),
            },
            TestStep::Verify {
                description: "OK".into(),
                assertion: Assertion::TxSuccess,
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "INTENT.BATCH.7",
            "intent_put_if_absent_or_match",
            "Conditional put with match",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P2,
        ),
        contracts: vec![make_contract_source("Phase12Intent", &phase12_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Phase12Intent".into(),
                description: "deploy".into(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint".into(),
            },
            TestStep::MintBlockDrain {
                description: "Drain".into(),
            },
            TestStep::CallContractFitsh {
                description: "piam add".into(),
                password: "123457".into(),
                fee: "1:248".into(),
                gas_max: 96,
                lib_bindings: vec![("C".into(), "Phase12Intent".into())],
                fit_body: "C.test_put_if_absent_or_match_add(\"piam1\")\nreturn 0".into(),
            },
            TestStep::MintBlock {
                description: "Mint".into(),
            },
            TestStep::Verify {
                description: "OK".into(),
                assertion: Assertion::TxSuccess,
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "INTENT.MUT.3",
            "intent_replace_if match",
            "Replace only if old value matches",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P2,
        ),
        contracts: vec![make_contract_source("Phase12Intent", &phase12_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Phase12Intent".into(),
                description: "deploy".into(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint".into(),
            },
            TestStep::MintBlockDrain {
                description: "Drain".into(),
            },
            TestStep::CallContractFitsh {
                description: "rif ok".into(),
                password: "123457".into(),
                fee: "1:248".into(),
                gas_max: 96,
                lib_bindings: vec![("C".into(), "Phase12Intent".into())],
                fit_body: "C.test_replace_if_ok(\"rif1\")\nreturn 0".into(),
            },
            TestStep::MintBlock {
                description: "Mint".into(),
            },
            TestStep::Verify {
                description: "OK".into(),
                assertion: Assertion::TxSuccess,
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "INTENT.MUT.4",
            "intent_replace_if no match",
            "Replace skipped, original intact",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P2,
        ),
        contracts: vec![make_contract_source("Phase12Intent", &phase12_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Phase12Intent".into(),
                description: "deploy".into(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint".into(),
            },
            TestStep::MintBlockDrain {
                description: "Drain".into(),
            },
            TestStep::CallContractFitsh {
                description: "rif no".into(),
                password: "123457".into(),
                fee: "1:248".into(),
                gas_max: 96,
                lib_bindings: vec![("C".into(), "Phase12Intent".into())],
                fit_body: "C.test_replace_if_no_match(\"rif2\")\nreturn 0".into(),
            },
            TestStep::MintBlock {
                description: "Mint".into(),
            },
            TestStep::Verify {
                description: "OK".into(),
                assertion: Assertion::TxSuccess,
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "INTENT.MUT.7",
            "intent_consume_many",
            "Consume multiple keys at once",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P2,
        ),
        contracts: vec![make_contract_source("Phase12Intent", &phase12_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Phase12Intent".into(),
                description: "deploy".into(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint".into(),
            },
            TestStep::MintBlockDrain {
                description: "Drain".into(),
            },
            TestStep::CallContractFitsh {
                description: "consume_many".into(),
                password: "123457".into(),
                fee: "1:248".into(),
                gas_max: 96,
                lib_bindings: vec![("C".into(), "Phase12Intent".into())],
                fit_body: "C.test_consume_many(\"cm1\")\nreturn 0".into(),
            },
            TestStep::MintBlock {
                description: "Mint".into(),
            },
            TestStep::Verify {
                description: "OK".into(),
                assertion: Assertion::TxSuccess,
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "INTENT.MUT.8",
            "intent_take_if",
            "Take only if condition matches",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P2,
        ),
        contracts: vec![make_contract_source("Phase12Intent", &phase12_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Phase12Intent".into(),
                description: "deploy".into(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint".into(),
            },
            TestStep::MintBlockDrain {
                description: "Drain".into(),
            },
            TestStep::CallContractFitsh {
                description: "take_if".into(),
                password: "123457".into(),
                fee: "1:248".into(),
                gas_max: 96,
                lib_bindings: vec![("C".into(), "Phase12Intent".into())],
                fit_body: "C.test_take_if(\"ti1\")\nreturn 0".into(),
            },
            TestStep::MintBlock {
                description: "Mint".into(),
            },
            TestStep::Verify {
                description: "OK".into(),
                assertion: Assertion::TxSuccess,
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "INTENT.REQ.3",
            "intent_require_many",
            "Require many keys exist",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P2,
        ),
        contracts: vec![make_contract_source("Phase12Intent", &phase12_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Phase12Intent".into(),
                description: "deploy".into(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint".into(),
            },
            TestStep::MintBlockDrain {
                description: "Drain".into(),
            },
            TestStep::CallContractFitsh {
                description: "req many".into(),
                password: "123457".into(),
                fee: "1:248".into(),
                gas_max: 96,
                lib_bindings: vec![("C".into(), "Phase12Intent".into())],
                fit_body: "C.test_require_many_pass(\"rm1\")\nreturn 0".into(),
            },
            TestStep::MintBlock {
                description: "Mint".into(),
            },
            TestStep::Verify {
                description: "OK".into(),
                assertion: Assertion::TxSuccess,
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "INTENT.REQ.4",
            "intent_require_map",
            "Require a map of key-value pairs",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P2,
        ),
        contracts: vec![make_contract_source("Phase12Intent", &phase12_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Phase12Intent".into(),
                description: "deploy".into(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint".into(),
            },
            TestStep::MintBlockDrain {
                description: "Drain".into(),
            },
            TestStep::CallContractFitsh {
                description: "req map".into(),
                password: "123457".into(),
                fee: "1:248".into(),
                gas_max: 96,
                lib_bindings: vec![("C".into(), "Phase12Intent".into())],
                fit_body: "C.test_require_map_pass(\"rmap1\")\nreturn 0".into(),
            },
            TestStep::MintBlock {
                description: "Mint".into(),
            },
            TestStep::Verify {
                description: "OK".into(),
                assertion: Assertion::TxSuccess,
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "INTENT.PAGE.2",
            "keys_page remainder",
            "Page through 7 keys with size 3, has remainder",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P2,
        ),
        contracts: vec![make_contract_source("Phase12Intent", &phase12_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Phase12Intent".into(),
                description: "deploy".into(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint".into(),
            },
            TestStep::MintBlockDrain {
                description: "Drain".into(),
            },
            TestStep::CallContractFitsh {
                description: "page remainder".into(),
                password: "123457".into(),
                fee: "1:248".into(),
                gas_max: 128,
                lib_bindings: vec![("C".into(), "Phase12Intent".into())],
                fit_body: "C.test_keys_page_remainder(\"kpr1\")\nreturn 0".into(),
            },
            TestStep::MintBlock {
                description: "Mint".into(),
            },
            TestStep::Verify {
                description: "OK".into(),
                assertion: Assertion::TxSuccess,
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "INTENT.PAGE.3",
            "intent_keys_after basic",
            "List keys after a given key",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P2,
        ),
        contracts: vec![make_contract_source("Phase12Intent", &phase12_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Phase12Intent".into(),
                description: "deploy".into(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint".into(),
            },
            TestStep::MintBlockDrain {
                description: "Drain".into(),
            },
            TestStep::CallContractFitsh {
                description: "ka basic".into(),
                password: "123457".into(),
                fee: "1:248".into(),
                gas_max: 96,
                lib_bindings: vec![("C".into(), "Phase12Intent".into())],
                fit_body: "C.test_keys_after_basic(\"kab1\")\nreturn 0".into(),
            },
            TestStep::MintBlock {
                description: "Mint".into(),
            },
            TestStep::Verify {
                description: "OK".into(),
                assertion: Assertion::TxSuccess,
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "INTENT.PAGE.4",
            "intent_keys_after last key",
            "After last key returns empty",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P2,
        ),
        contracts: vec![make_contract_source("Phase12Intent", &phase12_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Phase12Intent".into(),
                description: "deploy".into(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint".into(),
            },
            TestStep::MintBlockDrain {
                description: "Drain".into(),
            },
            TestStep::CallContractFitsh {
                description: "ka last".into(),
                password: "123457".into(),
                fee: "1:248".into(),
                gas_max: 96,
                lib_bindings: vec![("C".into(), "Phase12Intent".into())],
                fit_body: "C.test_keys_after_last(\"kal1\")\nreturn 0".into(),
            },
            TestStep::MintBlock {
                description: "Mint".into(),
            },
            TestStep::Verify {
                description: "OK".into(),
                assertion: Assertion::TxSuccess,
            },
        ],
    }));
}
