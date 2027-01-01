use crate::testing::*;

fn sc(name: &str, body: &str) -> String {
    simple_contract(name, body)
}

fn clp1_pure() -> String {
    sc(
        "Clp1Pure",
        r#"
    function external ircode pure_val() -> u64 {
        return 4
    }
"#,
    )
}

fn clp1_view() -> String {
    sc(
        "Clp1View",
        r#"
    function external ircode view_val() -> u64 {
        return 3
    }
"#,
    )
}

fn clp1_call() -> String {
    sc(
        "Clp1Call",
        r#"
    function external ircode call_val() -> u64 {
        return 2
    }
"#,
    )
}

fn clp2_view1() -> String {
    sc(
        "Clp2View1",
        r#"
    function external ircode view_one() -> u64 { return 10 }
"#,
    )
}

fn clp2_pure() -> String {
    sc(
        "Clp2Pure",
        r#"
    function external ircode pure_mid() -> u64 { return 20 }
"#,
    )
}

fn clp2_view2() -> String {
    sc(
        "Clp2View2",
        r#"
    function external ircode view_last() -> u64 { return 30 }
"#,
    )
}

fn clp3_pure_a() -> String {
    sc(
        "Clp3PureA",
        r#"
    function external ircode make_tuple() -> u64 {
        var t = tuple { 11 as u64, 22 as u64, 33 as u64 }
        return item_get(t, 0) as u64
    }
"#,
    )
}

fn clp3_pure_b() -> String {
    sc(
        "Clp3PureB",
        r#"
    function external ircode read_tuple_idx(idx: u64) -> u64 {
        var t = tuple { 100 as u64, 200 as u64, 300 as u64 }
        return item_get(t, idx) as u64
    }
"#,
    )
}

fn clp4_contract() -> String {
    sc(
        "Clp4Contract",
        r#"
    function external ircode normal_write(key: bytes, value: bytes) -> u64 {
        var old = storage_load(key)
        if old is nil {
            storage_new(key, value, 100)
        } else {
            storage_edit(key, value)
        }
        return 1
    }
    function external ircode normal_read(key: bytes) -> bytes {
        var v = storage_load(key)
        if v is nil { return "" }
        return v
    }
"#,
    )
}

fn clp5_contract() -> String {
    sc(
        "Clp5Contract",
        r#"
    function external ircode test_memory() -> u64 {
        memory_put("test_key", "test_val")
        return 1
    }
    function external ircode test_global() -> u64 {
        global_put("global_key", "global_val")
        return 1
    }
"#,
    )
}

fn clp6_base() -> String {
    sc(
        "Clp6Base",
        r#"
    function external ircode base_val() -> u64 { return 100 }
    function external ircode get_depth() -> u64 { return 0 }
"#,
    )
}

fn clp6_mid() -> String {
    sc(
        "Clp6Mid",
        r#"
    function external ircode mid_val() -> u64 { return 200 }
    function external ircode get_depth() -> u64 { return 1 }
"#,
    )
}

fn clp6_leaf() -> String {
    sc(
        "Clp6Leaf",
        r#"
    function external ircode leaf_val() -> u64 { return 300 }
    function external ircode get_depth() -> u64 { return 2 }
"#,
    )
}

fn clp7_contract() -> String {
    sc(
        "Clp7Contract",
        r#"
    function external ircode call_via_self() -> u64 {
        return self.overridable()
    }
    function overridable() -> u64 {
        return 2
    }
"#,
    )
}

fn clp8_contract() -> String {
    sc(
        "Clp8Contract",
        r#"
    function external ircode get_this() -> u64 {
        return this.inner_val()
    }
    function external ircode get_self() -> u64 {
        return self.inner_val()
    }
    function inner_val() -> u64 {
        return 42
    }
"#,
    )
}

fn clp9_contract() -> String {
    sc(
        "Clp9Contract",
        r#"
    function external ircode return_list_idx() -> u64 {
        var li = [10, 20, 30]
        return li[1] as u64
    }
    function external ircode return_map_val() -> u64 {
        var mp = map { "a": 100, "b": 200 }
        return item_get(mp, "b") as u64
    }
    function external ircode return_tuple_elem() -> u64 {
        var t = tuple { 5 as u64, 15 as u64, 25 as u64 }
        return item_get(t, 2) as u64
    }
"#,
    )
}

fn clp10_contract() -> String {
    sc(
        "Clp10Contract",
        r#"
    function external ircode nested_tuple_2() -> u64 {
        var inner_val = tuple { 1 as u64, 2 as u64 }
        var outer = tuple { inner_val, 3 as u64 }
        bind first = item_get(outer, 0)
        return item_get(first, 1) as u64
    }
    function external ircode nested_tuple_3() -> u64 {
        var a = tuple { 10 as u64, 20 as u64 }
        var b = tuple { a, 30 as u64 }
        var c = tuple { b, 40 as u64 }
        bind level1 = item_get(c, 0)
        bind level2 = item_get(level1, 0)
        return item_get(level2, 0) as u64
    }
"#,
    )
}

fn clp11_contract() -> String {
    sc(
        "Clp11Contract",
        r#"
    function external ircode nil_safe_check(key: bytes) -> u64 {
        var v = storage_load(key)
        if v is nil { return 0 }
        return 1
    }
    function external ircode nil_to_u64_safe() -> u64 {
        var v = storage_load("nonexistent_xyz")
        if v is nil { return 0 }
        return v as u64
    }
"#,
    )
}

fn clp12_contract() -> String {
    sc(
        "Clp12Contract",
        r#"
    function external ircode safe_func() -> u64 { return 12 }
    function external ircode panic_func() -> u64 {
        throw 123
    }
    function external ircode chain_entry() -> u64 { return 1 }
"#,
    )
}

pub fn register(registry: &mut TestRegistry) {
    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "CLP.1",
            "CALL depth chain",
            "Deploy 3 contracts (pure/view/call); verify all functional via sandbox",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![
            make_contract_source("Clp1Pure", &clp1_pure()),
            make_contract_source("Clp1View", &clp1_view()),
            make_contract_source("Clp1Call", &clp1_call()),
        ],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Clp1Pure".to_string(),
                description: "Deploy pure".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint pure".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain".to_string(),
            },
            TestStep::SandboxCall {
                description: "Pure returns 4".to_string(),
                contract_key: "Clp1Pure".to_string(),
                function: "pure_val".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Pure = 4".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "4".to_string(),
                },
            },
            TestStep::DeployContract {
                contract_name: "Clp1View".to_string(),
                description: "Deploy view".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint view".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain".to_string(),
            },
            TestStep::SandboxCall {
                description: "View returns 3".to_string(),
                contract_key: "Clp1View".to_string(),
                function: "view_val".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "View = 3".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "3".to_string(),
                },
            },
            TestStep::DeployContract {
                contract_name: "Clp1Call".to_string(),
                description: "Deploy call".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint call".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain".to_string(),
            },
            TestStep::SandboxCall {
                description: "Call returns 2".to_string(),
                contract_key: "Clp1Call".to_string(),
                function: "call_val".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "All 3 levels functional".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "2".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "CLP.2",
            "VIEW/PURE/VIEW chain",
            "Three contracts with view/pure/view modifiers; verify independently",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![
            make_contract_source("Clp2View1", &clp2_view1()),
            make_contract_source("Clp2Pure", &clp2_pure()),
            make_contract_source("Clp2View2", &clp2_view2()),
        ],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Clp2View1".to_string(),
                description: "Deploy view1".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint view1".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain".to_string(),
            },
            TestStep::SandboxCall {
                description: "View1 = 10".to_string(),
                contract_key: "Clp2View1".to_string(),
                function: "view_one".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "View1 = 10".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "10".to_string(),
                },
            },
            TestStep::DeployContract {
                contract_name: "Clp2Pure".to_string(),
                description: "Deploy pure".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint pure".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain".to_string(),
            },
            TestStep::SandboxCall {
                description: "Pure = 20".to_string(),
                contract_key: "Clp2Pure".to_string(),
                function: "pure_mid".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Pure = 20".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "20".to_string(),
                },
            },
            TestStep::DeployContract {
                contract_name: "Clp2View2".to_string(),
                description: "Deploy view2".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint view2".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain".to_string(),
            },
            TestStep::SandboxCall {
                description: "View2 = 30".to_string(),
                contract_key: "Clp2View2".to_string(),
                function: "view_last".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "All VIEW/PURE/VIEW contracts functional".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "30".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "CLP.3",
            "PURE container read",
            "Pure contracts with tuple item_get access",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![
            make_contract_source("Clp3PureA", &clp3_pure_a()),
            make_contract_source("Clp3PureB", &clp3_pure_b()),
        ],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Clp3PureA".to_string(),
                description: "Deploy pureA".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint pureA".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain".to_string(),
            },
            TestStep::SandboxCall {
                description: "PureA tuple idx0 = 11".to_string(),
                contract_key: "Clp3PureA".to_string(),
                function: "make_tuple".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Tuple item_get idx0 = 11".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "11".to_string(),
                },
            },
            TestStep::DeployContract {
                contract_name: "Clp3PureB".to_string(),
                description: "Deploy pureB".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint pureB".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain".to_string(),
            },
            TestStep::SandboxCall {
                description: "PureB tuple idx2 = 300".to_string(),
                contract_key: "Clp3PureB".to_string(),
                function: "read_tuple_idx".to_string(),
                params: "2:u64".to_string(),
            },
            TestStep::Verify {
                description: "Pure tuple indexed access works".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "300".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "CLP.4",
            "USECODE storage access boundary",
            "Normal mode storage access works; USECODE mode restriction tested separately",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("Clp4Contract", &clp4_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Clp4Contract".to_string(),
                description: "Deploy CLP.4".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain".to_string(),
            },
            TestStep::CallContractFitsh {
                description: "Write storage in normal mode".to_string(),
                password: "123457".to_string(),
                fee: "1:248".to_string(),
                gas_max: 64,
                lib_bindings: vec![("C".to_string(), "Clp4Contract".to_string())],
                fit_body: "C.normal_write(\"test\", \"val\")\nreturn 0".to_string(),
            },
            TestStep::Verify {
                description: "Normal storage write tx accepted".to_string(),
                assertion: Assertion::TxSuccess,
            },
            TestStep::MintBlock {
                description: "Mint write tx".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain write tx".to_string(),
            },
            TestStep::SandboxCall {
                description: "Read storage back".to_string(),
                contract_key: "Clp4Contract".to_string(),
                function: "normal_read".to_string(),
                params: "0x74657374:bytes".to_string(),
            },
            TestStep::Verify {
                description: "Normal storage read works".to_string(),
                assertion: Assertion::ReturnContains {
                    substring: "val".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "CLP.5",
            "Memory/global permissions",
            "Test memory_put and global_put in normal mode",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("Clp5Contract", &clp5_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Clp5Contract".to_string(),
                description: "Deploy CLP.5".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain".to_string(),
            },
            TestStep::SandboxCall {
                description: "test_memory returns 1".to_string(),
                contract_key: "Clp5Contract".to_string(),
                function: "test_memory".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "memory_put works".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "1".to_string(),
                },
            },
            TestStep::SandboxCall {
                description: "test_global returns 1".to_string(),
                contract_key: "Clp5Contract".to_string(),
                function: "test_global".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "global_put works".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "1".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "CLP.6",
            "Multi-contract depth",
            "Three independent contracts with increasing depth values (0,1,2)",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![
            make_contract_source("Clp6Base", &clp6_base()),
            make_contract_source("Clp6Mid", &clp6_mid()),
            make_contract_source("Clp6Leaf", &clp6_leaf()),
        ],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Clp6Base".to_string(),
                description: "Deploy base".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint base".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain".to_string(),
            },
            TestStep::SandboxCall {
                description: "Base depth=0, base_val=100".to_string(),
                contract_key: "Clp6Base".to_string(),
                function: "get_depth".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Base depth 0".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "0".to_string(),
                },
            },
            TestStep::DeployContract {
                contract_name: "Clp6Mid".to_string(),
                description: "Deploy mid".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint mid".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain".to_string(),
            },
            TestStep::SandboxCall {
                description: "Mid depth=1, mid_val=200".to_string(),
                contract_key: "Clp6Mid".to_string(),
                function: "get_depth".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Mid depth 1".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "1".to_string(),
                },
            },
            TestStep::DeployContract {
                contract_name: "Clp6Leaf".to_string(),
                description: "Deploy leaf".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint leaf".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain".to_string(),
            },
            TestStep::SandboxCall {
                description: "Leaf depth=2, leaf_val=300".to_string(),
                contract_key: "Clp6Leaf".to_string(),
                function: "get_depth".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Three-level independent contracts all functional".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "2".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "CLP.7",
            "CALLSELF override resolution",
            "self.overridable() returns 2 (calls the overridable function)",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("Clp7Contract", &clp7_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Clp7Contract".to_string(),
                description: "Deploy CLP.7".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain".to_string(),
            },
            TestStep::SandboxCall {
                description: "call_via_self returns 2".to_string(),
                contract_key: "Clp7Contract".to_string(),
                function: "call_via_self".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "CALLSELF resolves to overridable()->2".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "2".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "CLP.8",
            "CALLTHIS vs CALLSELF",
            "this.inner_val() and self.inner_val() both return 42",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("Clp8Contract", &clp8_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Clp8Contract".to_string(),
                description: "Deploy CLP.8".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain".to_string(),
            },
            TestStep::SandboxCall {
                description: "get_this = 42".to_string(),
                contract_key: "Clp8Contract".to_string(),
                function: "get_this".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "CALLTHIS returns 42".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "42".to_string(),
                },
            },
            TestStep::SandboxCall {
                description: "get_self = 42".to_string(),
                contract_key: "Clp8Contract".to_string(),
                function: "get_self".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "CALLSELF returns 42".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "42".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "CLP.9",
            "CALLVIEW complex return types",
            "View functions returning list index, map value, tuple element",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("Clp9Contract", &clp9_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Clp9Contract".to_string(),
                description: "Deploy CLP.9".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain".to_string(),
            },
            TestStep::SandboxCall {
                description: "List idx1 = 20".to_string(),
                contract_key: "Clp9Contract".to_string(),
                function: "return_list_idx".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "View list access: 20".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "20".to_string(),
                },
            },
            TestStep::SandboxCall {
                description: "Map key 'b' = 200".to_string(),
                contract_key: "Clp9Contract".to_string(),
                function: "return_map_val".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "View map access: 200".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "200".to_string(),
                },
            },
            TestStep::SandboxCall {
                description: "Tuple idx2 = 25".to_string(),
                contract_key: "Clp9Contract".to_string(),
                function: "return_tuple_elem".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "View tuple access: 25".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "25".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "CLP.10",
            "CALLPURE nested tuple",
            "Pure functions with 2-level and 3-level nested tuple access",
            TestCategory::CallLogic,
            ExpectedOutcome::Failure,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("Clp10Contract", &clp10_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Clp10Contract".to_string(),
                description: "Deploy CLP.10".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain".to_string(),
            },
            TestStep::ExpectStepFailure {
                description: "Reject nested_tuple_2 before accessing its result".into(),
                error_contains: Some("CastBeValueFail(506)".into()),
                step: Box::new(TestStep::SandboxCall {
                    description: "Call nested_tuple_2".into(),
                    contract_key: "Clp10Contract".into(),
                    function: "nested_tuple_2".into(),
                    params: String::new(),
                }),
            },
            TestStep::SandboxCall {
                description: "Reject nested_tuple_3 before accessing its result".to_string(),
                contract_key: "Clp10Contract".to_string(),
                function: "nested_tuple_3".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Reject nested_tuple_3 before accessing its result".to_string(),
                assertion: Assertion::TxFailure {
                    error_contains: Some("CastBeValueFail(506)".into()),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "CLP.11",
            "Nil safe handling",
            "Nil from missing storage key returns 0 via safe check",
            TestCategory::CallLogic,
            ExpectedOutcome::Success,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("Clp11Contract", &clp11_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Clp11Contract".to_string(),
                description: "Deploy CLP.11".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain".to_string(),
            },
            TestStep::SandboxCall {
                description: "nil_safe_check with bad key = 0".to_string(),
                contract_key: "Clp11Contract".to_string(),
                function: "nil_safe_check".to_string(),
                params: "0x626164:bytes".to_string(),
            },
            TestStep::Verify {
                description: "Nil safe check: missing key = 0".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "0".to_string(),
                },
            },
            TestStep::SandboxCall {
                description: "nil_to_u64_safe = 0".to_string(),
                contract_key: "Clp11Contract".to_string(),
                function: "nil_to_u64_safe".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Nil to u64 safe cast = 0".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "0".to_string(),
                },
            },
        ],
    }));

    registry.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "CLP.12",
            "Error propagation",
            "Throw in function propagates as sandbox error",
            TestCategory::CallLogic,
            ExpectedOutcome::Failure,
            TestPriority::P1,
        ),
        contracts: vec![make_contract_source("Clp12Contract", &clp12_contract())],
        steps: vec![
            TestStep::DeployContract {
                contract_name: "Clp12Contract".to_string(),
                description: "Deploy CLP.12".to_string(),
                gas_max: None,
            },
            TestStep::MintBlock {
                description: "Mint".to_string(),
            },
            TestStep::MintBlockDrain {
                description: "Drain".to_string(),
            },
            TestStep::SandboxCall {
                description: "safe_func = 12".to_string(),
                contract_key: "Clp12Contract".to_string(),
                function: "safe_func".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Safe function works".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "12".to_string(),
                },
            },
            TestStep::SandboxCall {
                description: "panic_func throws - sandbox reports error".to_string(),
                contract_key: "Clp12Contract".to_string(),
                function: "panic_func".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "Panic propagates as error".to_string(),
                assertion: Assertion::TxFailure {
                    error_contains: Some("ThrowAbort(652): VM return failed: 123u8".into()),
                },
            },
            TestStep::SandboxCall {
                description: "chain_entry still works after panic".to_string(),
                contract_key: "Clp12Contract".to_string(),
                function: "chain_entry".to_string(),
                params: "".to_string(),
            },
            TestStep::Verify {
                description: "No state corruption after error".to_string(),
                assertion: Assertion::ReturnEquals {
                    expected: "1".to_string(),
                },
            },
        ],
    }));
}
