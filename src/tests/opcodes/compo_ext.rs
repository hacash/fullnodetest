use crate::testing::*;

fn compo_ext_contract() -> String {
    r#"
pragma fitsh 1.0.0

contract CompoExtTest {
    // --- INSERT / REMOVE on map ---
    function external ircode test_insert_remove_map() -> u64 {
        var mp = map { }
        mp = insert(mp, "a", 1)
        mp = insert(mp, "b", 2)
        if has_key(mp, "b") == false { return 1 }
        if item_get(mp, "b") as u64 != 2 { return 2 }
        mp = remove(mp, "b")
        if has_key(mp, "b") { return 3 }
        return 0
    }

    // --- CLEAR on list ---
    function external ircode test_clear_list() -> u64 {
        var li = [1, 2, 3]
        li = clear(li)
        if length(li) as u64 != 0 { return 1 }
        return 0
    }

    // --- CLEAR on map ---
    function external ircode test_clear_map() -> u64 {
        var mp = map { "a": 1, "b": 2 }
        mp = clear(mp)
        if length(keys(mp)) as u64 != 0 { return 1 }
        return 0
    }

    // --- MERGE two maps ---
    function external ircode test_merge_maps() -> u64 {
        var a = map { "x": 1, "y": 2 }
        var b = map { "z": 3 }
        a = merge(a, b)
        if has_key(a, "z") == false { return 1 }
        if item_get(a, "z") as u64 != 3 { return 2 }
        return 0
    }

    // --- VALUES on map ---
    function external ircode test_values_map() -> u64 {
        var mp = map { "a": 10, "b": 20, "c": 30 }
        var vals = values(mp)
        if vals is nil { return 1 }
        if length(vals) as u64 != 3 { return 2 }
        return 0
    }

    // --- TAKEFIRST on list ---
    function external ircode test_take_first() -> u64 {
        var li = [100, 200, 300]
        var picked = take_first(li)
        if picked is nil { return 1 }
        if picked as u64 != 100 { return 2 }
        return 0
    }

    // --- TAKELAST on list ---
    function external ircode test_take_last() -> u64 {
        var li = [100, 200, 300]
        var picked = take_last(li)
        if picked is nil { return 1 }
        if picked as u64 != 300 { return 2 }
        return 0
    }

    // --- TUPLE2LIST conversion ---
    function external ircode test_tuple_to_list() -> u64 {
        var t = tuple { 5 as u64, 6 as u64 }
        var li = tuple_to_list(t)
        if li is nil { return 1 }
        if length(li) as u64 != 2 { return 2 }
        return 0
    }

    // --- CLONE on list then modify original ---
    function external ircode test_clone_independence() -> u64 {
        var li = [1, 2, 3]
        var c = clone(li)
        c = append(c, 100)
        if length(li) as u64 != 3 { return 1 }
        if length(c) as u64 != 4 { return 2 }
        return 0
    }

    // --- Nested item_get ---
    function external ircode test_nested_item_get() -> u64 {
        var nested_li = [10, 20]
        var outer = [nested_li, 30]
        var first_item = item_get(outer, 0)
        return item_get(first_item, 1) as u64
    }

    // --- INSERT into list by index ---
    function external ircode test_insert_list() -> u64 {
        var li = [1, 3]
        li = insert(li, 1, 2)
        if length(li) as u64 != 3 { return 1 }
        if item_get(li, 1) as u64 != 2 { return 2 }
        return 0
    }
}
"#
    .to_string()
}

pub fn register(registry: &mut TestRegistry) {
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "COMPO.1",
            "INSERT/REMOVE map",
            "Insert and remove keys from a map",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("CompoExtTest", &compo_ext_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "CompoExtTest".to_string(),
                description: "Deploy compo ext".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint".to_string(),
            },
            TestStep::SandboxCall {
                description: "INSERT/REMOVE".to_string(),
                contract_key: "CompoExtTest".to_string(),
                function: "test_insert_remove_map".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "returns 0".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "0".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "COMPO.2",
            "CLEAR list and map",
            "Clear elements from list and map",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("CompoExtTest", &compo_ext_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "CompoExtTest".to_string(),
                description: "Deploy compo ext".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint".to_string(),
            },
            TestStep::SandboxCall {
                description: "clear_list".to_string(),
                contract_key: "CompoExtTest".to_string(),
                function: "test_clear_list".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "0".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "0".to_string(),
                },
            },
            TestStep::SandboxCall {
                description: "clear_map".to_string(),
                contract_key: "CompoExtTest".to_string(),
                function: "test_clear_map".to_string(),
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
            "COMPO.3",
            "MERGE maps",
            "Merge keys between maps",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("CompoExtTest", &compo_ext_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "CompoExtTest".to_string(),
                description: "Deploy compo ext".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint".to_string(),
            },
            TestStep::SandboxCall {
                description: "merge_maps".to_string(),
                contract_key: "CompoExtTest".to_string(),
                function: "test_merge_maps".to_string(),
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
            "COMPO.4",
            "VALUES/TAKEFIRST/TAKELAST",
            "Extract values, first and last from collections",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P2,
        ),
        contracts: vec![make_contract_source("CompoExtTest", &compo_ext_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "CompoExtTest".to_string(),
                description: "Deploy compo ext".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint".to_string(),
            },
            TestStep::SandboxCall {
                description: "values_map".to_string(),
                contract_key: "CompoExtTest".to_string(),
                function: "test_values_map".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "0".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "0".to_string(),
                },
            },
            TestStep::SandboxCall {
                description: "take_first".to_string(),
                contract_key: "CompoExtTest".to_string(),
                function: "test_take_first".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "0".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "0".to_string(),
                },
            },
            TestStep::SandboxCall {
                description: "take_last".to_string(),
                contract_key: "CompoExtTest".to_string(),
                function: "test_take_last".to_string(),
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
            "COMPO.5",
            "TUPLE2LIST/CLONE/INSERT list",
            "Tuple-to-list, clone independence, list insert",
            TestCategory::Opcode,
            ExpectedOutcome::Success,
            TestPriority::P2,
        ),
        contracts: vec![make_contract_source("CompoExtTest", &compo_ext_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "CompoExtTest".to_string(),
                description: "Deploy compo ext".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint".to_string(),
            },
            TestStep::SandboxCall {
                description: "tuple_to_list".to_string(),
                contract_key: "CompoExtTest".to_string(),
                function: "test_tuple_to_list".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "0".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "0".to_string(),
                },
            },
            TestStep::SandboxCall {
                description: "clone_independence".to_string(),
                contract_key: "CompoExtTest".to_string(),
                function: "test_clone_independence".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "0".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "0".to_string(),
                },
            },
            TestStep::SandboxCall {
                description: "insert_list".to_string(),
                contract_key: "CompoExtTest".to_string(),
                function: "test_insert_list".to_string(),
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
            "COMPO.6",
            "Nested item_get",
            "Nested list elements are rejected by current fullnodedev compo rules",
            TestCategory::Opcode,
            ExpectedOutcome::Failure,
            TestPriority::P2,
        ),
        contracts: vec![make_contract_source("CompoExtTest", &compo_ext_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "CompoExtTest".to_string(),
                description: "Deploy compo ext".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint".to_string(),
            },
            TestStep::SandboxCall {
                description: "nested_item_get".to_string(),
                contract_key: "CompoExtTest".to_string(),
                function: "test_nested_item_get".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Nested item_get is rejected with CastBeValueFail".to_string(),
                assertion: Assertion::TxFailure {
                    error_contains: Some("CastBeValueFail".to_string()),
                },
            },
        ],
    }));
}
